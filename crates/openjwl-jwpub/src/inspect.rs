//! Walks a container and produces a report.
//!
//! Each entry is classified from its first 100 bytes. Only SQLite databases,
//! the top-level manifest, and nested archives are extracted, always to a
//! scratch file under budget. Media is listed but never extracted.
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use zip::ZipArchive;

use crate::container::{copy_entry_capped, read_up_to, validate_entry_name, Budget};
use crate::error::{Error, Result};
use crate::limits::Limits;
use crate::manifest::{parse_manifest, ManifestSummary};
use crate::probe::{classify_head, sqlite_page_size, BlobKind};
use crate::scratch::ScratchDir;

type Archive = ZipArchive<BufReader<File>>;
const HEAD_LEN: usize = 100;

#[derive(Debug, Clone, Copy)]
pub struct InspectOptions {
    pub limits: Limits,
    pub row_counts: bool,
    /// Sample the first non-empty row of each BLOB column (head bytes + guessed format).
    pub blob_samples: bool,
}

impl Default for InspectOptions {
    fn default() -> Self {
        Self {
            limits: Limits::default(),
            row_counts: true,
            blob_samples: false,
        }
    }
}

#[derive(Debug, Default)]
pub struct InspectReport {
    pub entries: Vec<EntryReport>,
    pub manifest: Option<ManifestSummary>,
    pub manifest_raw: Option<serde_json::Value>,
    pub databases: Vec<DatabaseEntry>,
    pub warnings: Vec<String>,
}

#[derive(Debug)]
pub struct EntryReport {
    /// Path including nesting, e.g. `contents!/pub.db`.
    pub path: String,
    pub compressed: u64,
    pub uncompressed: u64,
    pub kind: BlobKind,
}

#[derive(Debug)]
pub struct DatabaseEntry {
    pub path: String,
    pub page_size: Option<u32>,
    pub report: DatabaseReport,
}

#[derive(Debug)]
pub struct DatabaseReport {
    pub user_version: i64,
    pub tables: Vec<TableReport>,
    pub index_count: usize,
    pub view_count: usize,
}

#[derive(Debug)]
pub struct TableReport {
    pub name: String,
    pub columns: Vec<(String, String)>,
    pub rows: Option<i64>,
    pub create_sql: Option<String>,
    pub blob_samples: Vec<BlobSample>,
}

#[derive(Debug)]
pub struct BlobSample {
    pub column: String,
    /// SQLite storage class of the sampled value: "blob" or "text".
    pub stored_as: String,
    pub byte_len: i64,
    pub head_hex: String,
    pub guess: &'static str,
}

pub fn inspect_file(path: &Path, opts: &InspectOptions) -> Result<InspectReport> {
    let file = File::open(path)?;
    let mut archive: Archive = ZipArchive::new(BufReader::new(file))?;
    let mut walker = Walker {
        opts,
        budget: Budget::new(opts.limits.max_total_extract_bytes),
        scratch: None,
        seq: 0,
        report: InspectReport::default(),
    };
    walker.walk(&mut archive, "", 0)?;
    Ok(walker.report)
}

struct Meta {
    index: usize,
    name: String,
    compressed: u64,
    uncompressed: u64,
}

struct Walker<'a> {
    opts: &'a InspectOptions,
    budget: Budget,
    scratch: Option<ScratchDir>,
    seq: u32,
    report: InspectReport,
}

impl Walker<'_> {
    fn walk(&mut self, archive: &mut Archive, prefix: &str, depth: u32) -> Result<()> {
        let limits = self.opts.limits;
        let count = archive.len();
        if count > limits.max_entries {
            return Err(Error::LimitExceeded {
                what: "entry count",
                limit: limits.max_entries as u64,
                actual: count as u64,
            });
        }

        // Pass 1: validate every name and collect metadata. No payload is touched.
        let mut metas = Vec::with_capacity(count);
        for index in 0..count {
            let f = archive.by_index_raw(index)?;
            let name = validate_entry_name(f.name(), limits.max_entry_name_len)?.to_owned();
            if f.is_dir() {
                continue;
            }
            metas.push(Meta {
                index,
                name,
                compressed: f.compressed_size(),
                uncompressed: f.size(),
            });
        }

        // Pass 2: classify by magic bytes and act on the kind.
        for meta in metas {
            let path = format!("{prefix}{}", meta.name);
            let Some((kind, page_size)) = self.soften(&path, Self::peek(archive, meta.index))?
            else {
                continue;
            };
            self.report.entries.push(EntryReport {
                path: path.clone(),
                compressed: meta.compressed,
                uncompressed: meta.uncompressed,
                kind,
            });

            match kind {
                BlobKind::Zip if depth < limits.max_nesting_depth => {
                    let r = self.extract(archive, meta.index, limits.max_db_bytes);
                    let Some(dest) = self.soften(&path, r)? else {
                        continue;
                    };
                    let r = self.walk_nested(&dest, &path, depth + 1);
                    let _ = fs::remove_file(&dest);
                    self.soften(&path, r)?;
                }
                BlobKind::Zip => {
                    self.warn(format!(
                        "{path}: nested archive beyond depth limit; not descended"
                    ));
                }
                BlobKind::Sqlite => {
                    let r = self.extract(archive, meta.index, limits.max_db_bytes);
                    let Some(dest) = self.soften(&path, r)? else {
                        continue;
                    };
                    self.inspect_db(&dest, &path, page_size);
                    let _ = fs::remove_file(&dest);
                }
                BlobKind::Json if depth == 0 && meta.name.eq_ignore_ascii_case("manifest.json") => {
                    self.read_manifest(archive, meta.index, &path)?;
                }
                BlobKind::Unknown if looks_like_db_name(&meta.name) && meta.uncompressed > 0 => {
                    self.warn(format!(
                        "{path}: unrecognised header ({} bytes); likely SQLCipher-encrypted or corrupt. Not decrypted.",
                        meta.uncompressed
                    ));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Reads just enough bytes to classify the entry.
    fn peek(archive: &mut Archive, index: usize) -> Result<(BlobKind, Option<u32>)> {
        let mut entry = archive.by_index(index)?;
        let mut head = [0u8; HEAD_LEN];
        let n = read_up_to(&mut entry, &mut head)?;
        let head = &head[..n];
        let kind = classify_head(head);
        let page_size = if kind == BlobKind::Sqlite {
            sqlite_page_size(head)
        } else {
            None
        };
        Ok((kind, page_size))
    }

    /// Streams an entry to a scratch file under budget.
    fn extract(&mut self, archive: &mut Archive, index: usize, cap: u64) -> Result<PathBuf> {
        let dir = self.scratch_dir()?;
        self.seq += 1;
        let dest = dir.join(format!("blob-{:06}.bin", self.seq));
        let mut out = BufWriter::new(File::create_new(&dest)?);
        copy_entry_capped(
            archive,
            index,
            cap,
            &self.opts.limits,
            &mut self.budget,
            &mut out,
        )?;
        out.flush()?;
        Ok(dest)
    }

    fn scratch_dir(&mut self) -> Result<PathBuf> {
        if self.scratch.is_none() {
            self.scratch = Some(ScratchDir::new("openjwl-inspect")?);
        }
        match &self.scratch {
            Some(s) => Ok(s.path().to_path_buf()),
            None => Err(Error::Io(io::Error::other("scratch directory unavailable"))),
        }
    }

    fn walk_nested(&mut self, dest: &Path, path: &str, depth: u32) -> Result<()> {
        let file = File::open(dest)?;
        let mut archive: Archive = ZipArchive::new(BufReader::new(file))?;
        let child_prefix = format!("{path}!/");
        self.walk(&mut archive, &child_prefix, depth)
    }

    fn read_manifest(&mut self, archive: &mut Archive, index: usize, path: &str) -> Result<()> {
        let mut buf = Vec::new();
        let r = copy_entry_capped(
            archive,
            index,
            self.opts.limits.max_manifest_bytes,
            &self.opts.limits,
            &mut self.budget,
            &mut buf,
        );
        if self.soften(path, r)?.is_none() {
            return Ok(());
        }
        let r = parse_manifest(&buf);
        if let Some((raw, summary)) = self.soften(path, r)? {
            self.report.manifest = Some(summary);
            self.report.manifest_raw = Some(raw);
        }
        Ok(())
    }

    fn inspect_db(&mut self, dest: &Path, path: &str, page_size: Option<u32>) {
        match describe_db(dest, self.opts.row_counts, self.opts.blob_samples) {
            Ok(report) => self.report.databases.push(DatabaseEntry {
                path: path.to_owned(),
                page_size,
                report,
            }),
            Err(e) => self.warn(format!("{path}: {e}")),
        }
    }

    /// Per-entry corruption becomes a warning so one bad member does not
    /// abort the whole report. Limit violations stay fatal: they signal hostile input.
    fn soften<T>(&mut self, what: &str, r: Result<T>) -> Result<Option<T>> {
        match r {
            Ok(v) => Ok(Some(v)),
            Err(e @ Error::LimitExceeded { .. }) => Err(e),
            Err(e) => {
                self.warn(format!("{what}: {e}"));
                Ok(None)
            }
        }
    }

    fn warn(&mut self, msg: String) {
        self.report.warnings.push(msg);
    }
}

#[cfg(feature = "sqlite")]
fn describe_db(path: &Path, row_counts: bool, blob_samples: bool) -> Result<DatabaseReport> {
    crate::schema::describe(path, row_counts, blob_samples)
}

#[cfg(not(feature = "sqlite"))]
fn describe_db(_path: &Path, _row_counts: bool, _blob_samples: bool) -> Result<DatabaseReport> {
    Err(Error::Unsupported(
        "built without SQLite support; schema not inspected",
    ))
}

fn looks_like_db_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".db") || lower.ends_with(".sqlite") || !lower.contains('.')
}

/// Extracts the first plaintext SQLite database in the archive (nested
/// archives included) into `dest_dir`. The caller owns `dest_dir` and must
/// keep it alive while the returned path is in use.
pub fn extract_first_database(path: &Path, dest_dir: &Path) -> Result<Option<PathBuf>> {
    let file = File::open(path)?;
    let mut archive: Archive = ZipArchive::new(BufReader::new(file))?;
    let limits = Limits::default();
    let mut state = ExtractState {
        limits,
        budget: Budget::new(limits.max_total_extract_bytes),
        seq: 0,
    };
    extract_recursive(&mut archive, "", 0, dest_dir, &mut state)
}

struct ExtractState {
    limits: Limits,
    budget: Budget,
    seq: u32,
}

fn extract_recursive(
    archive: &mut Archive,
    prefix: &str,
    depth: u32,
    dest_dir: &Path,
    st: &mut ExtractState,
) -> Result<Option<PathBuf>> {
    let limits = st.limits;
    let count = archive.len();
    if count > limits.max_entries {
        return Err(Error::LimitExceeded {
            what: "entry count",
            limit: limits.max_entries as u64,
            actual: count as u64,
        });
    }

    let mut files: Vec<(usize, String)> = Vec::with_capacity(count);
    for i in 0..count {
        let f = archive.by_index_raw(i)?;
        let name = validate_entry_name(f.name(), limits.max_entry_name_len)?.to_owned();
        if !f.is_dir() {
            files.push((i, name));
        }
    }

    for (i, name) in files {
        let kind = {
            let mut e = archive.by_index(i)?;
            let mut head = [0u8; HEAD_LEN];
            let n = read_up_to(&mut e, &mut head)?;
            classify_head(&head[..n])
        };
        match kind {
            BlobKind::Sqlite => {
                st.seq += 1;
                let dest = dest_dir.join(format!("db-{:04}.sqlite", st.seq));
                let mut out = BufWriter::new(File::create_new(&dest)?);
                copy_entry_capped(
                    archive,
                    i,
                    limits.max_db_bytes,
                    &limits,
                    &mut st.budget,
                    &mut out,
                )?;
                out.flush()?;
                return Ok(Some(dest));
            }
            BlobKind::Zip if depth < limits.max_nesting_depth => {
                st.seq += 1;
                let dest = dest_dir.join(format!("nested-{:04}.zip", st.seq));
                {
                    let mut out = BufWriter::new(File::create_new(&dest)?);
                    copy_entry_capped(
                        archive,
                        i,
                        limits.max_db_bytes,
                        &limits,
                        &mut st.budget,
                        &mut out,
                    )?;
                    out.flush()?;
                }
                let mut nested: Archive = ZipArchive::new(BufReader::new(File::open(&dest)?))?;
                let child_prefix = format!("{prefix}{name}!/");
                if let Some(found) =
                    extract_recursive(&mut nested, &child_prefix, depth + 1, dest_dir, st)?
                {
                    return Ok(Some(found));
                }
            }
            _ => {}
        }
    }
    Ok(None)
}
