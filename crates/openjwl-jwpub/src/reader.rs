//! Offline publication reader. The archive and SQLite database stay on disk.
use crate::{
    container::{copy_entry_capped, validate_entry_name, Budget},
    error::{Error, Result},
    limits::Limits,
    scratch::ScratchDir,
};
use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, KeyIvInit};
use flate2::read::ZlibDecoder;
use quick_xml::{events::Event, Reader};
use rusqlite::{Connection, OpenFlags};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{BufReader, Read},
    path::Path,
};
use zip::ZipArchive;

#[path = "study.rs"]
mod study;
pub use study::*;
const MAX_BODY: u64 = 8 << 20;
const MAX_MEDIA: u64 = 12 << 20;
type Archive = ZipArchive<BufReader<File>>;
#[derive(Debug)]
pub struct Section {
    pub id: i64,
    pub meps: i64,
    pub title: String,
}
#[derive(Debug, PartialEq)]
pub enum Block {
    Text(String),
    Heading(String),
    Link(String, i64),
    Picture(String),
    Cited(String, Citations),
}
pub struct Book {
    pub title: String,
    pub sections: Vec<Section>,
    db: Connection,
    media: Archive,
    keys: [[u8; 32]; 2],
    // Drop handles before removing scratch files on Windows.
    _scratch: ScratchDir,
}

fn archive(file: File, limits: &Limits) -> Result<Archive> {
    let z = ZipArchive::new(BufReader::new(file))?;
    if z.len() > limits.max_entries {
        return Err(Error::Unsupported("too many publication files"));
    }
    for n in z.file_names() {
        validate_entry_name(n, limits.max_entry_name_len)?;
    }
    Ok(z)
}

impl Book {
    pub fn open(path: &Path) -> Result<Self> {
        let l = Limits::default();
        let mut budget = Budget::new(l.max_total_extract_bytes);
        let scratch = ScratchDir::new("openjwl-reader")?;
        let mut outer = archive(File::open(path)?, &l)?;
        let contents = scratch.path().join("contents");
        let i = outer
            .index_for_name("contents")
            .ok_or(Error::Unsupported("missing JWPUB contents"))?;
        copy_entry_capped(
            &mut outer,
            i,
            l.max_total_extract_bytes,
            &l,
            &mut budget,
            &mut File::create_new(&contents)?,
        )?;
        drop(outer);
        let mut media = archive(File::open(contents)?, &l)?;
        let db_path = scratch.path().join("publication.db");
        let i = media
            .file_names()
            .find(|n| n.to_ascii_lowercase().ends_with(".db"))
            .and_then(|n| media.index_for_name(n))
            .ok_or(Error::Unsupported("missing publication database"))?;
        copy_entry_capped(
            &mut media,
            i,
            l.max_db_bytes,
            &l,
            &mut budget,
            &mut File::create_new(&db_path)?,
        )?;
        let db = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        db.execute_batch("PRAGMA query_only=ON;PRAGMA trusted_schema=OFF;PRAGMA cache_size=-1024;PRAGMA temp_store=FILE;")?;
        let (title,base,issue):(String,String,String)=db.query_row("SELECT substr(Title,1,512),MepsLanguageIndex||'_'||Symbol||'_'||Year,cast(ifnull(IssueTagNumber,0) as text) FROM Publication LIMIT 1",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
        let mut keys = [key(&base), key(&format!("{base}_{issue}"))];
        if issue != "0" && !issue.is_empty() {
            keys.swap(0, 1)
        }
        let meps = if db.prepare("SELECT MepsDocumentId FROM Document").is_ok() {
            "MepsDocumentId"
        } else {
            "NULL"
        };
        let sections=db.prepare(&format!("SELECT DocumentId,coalesce({meps},-1),substr(coalesce(Title,'Untitled'),1,512) FROM Document WHERE length(Content)>0 ORDER BY DocumentId LIMIT 20001"))?
 .query_map([],|r|Ok(Section{id:r.get(0)?,meps:r.get(1)?,title:r.get(2)?}))?.collect::<rusqlite::Result<Vec<_>>>()?;
        if sections.len() > 20000 {
            return Err(Error::Unsupported("too many publication documents"));
        }
        let book = Self {
            title,
            sections,
            db,
            media,
            keys,
            _scratch: scratch,
        };
        // Some translations (including bi10) contain only BibleVerse text.
        // Confirm a readable chapter before accepting a document-free archive.
        if book.sections.is_empty() {
            let Some((number, _, _)) = book.bible_books().into_iter().next() else {
                return Err(Error::Unsupported("no readable documents or Bible books"));
            };
            book.chapter(number, 1)?;
        }
        Ok(book)
    }
    pub fn read(&self, index: usize) -> Result<Vec<Block>> {
        parse(&self.markup(index)?)
    }
    pub fn publication_id(&self) -> Result<(i64, String, i64)> {
        Ok(self.db.query_row("SELECT cast(MepsLanguageIndex as integer),Symbol,cast(coalesce(IssueTagNumber,0) as integer) FROM Publication LIMIT 1",[],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?)))?)
    }
    pub fn markup(&self, index: usize) -> Result<String> {
        let id = self
            .sections
            .get(index)
            .ok_or(Error::Unsupported("unknown section"))?
            .id;
        let data:Vec<u8>=self.db.query_row("SELECT CAST(Content AS BLOB) FROM Document WHERE DocumentId=?1 AND length(CAST(Content AS BLOB))<=?2",(id,MAX_BODY),|r|r.get(0))?;
        decode(&data, &self.keys)
    }
    pub fn picture(&mut self, name: &str) -> Result<Vec<u8>> {
        let i = self
            .media
            .index_for_name(name)
            .ok_or(Error::Unsupported("missing image"))?;
        let mut data = Vec::new();
        copy_entry_capped(
            &mut self.media,
            i,
            MAX_MEDIA,
            &Limits::default(),
            &mut Budget::new(MAX_MEDIA),
            &mut data,
        )?;
        Ok(data)
    }
}
fn key(card: &str) -> [u8; 32] {
    let mut hash: [u8; 32] = Sha256::digest(card.as_bytes()).into();
    let mask = [
        0x11, 0xcb, 0xb5, 0x58, 0x7e, 0x32, 0x84, 0x6d, 0x4c, 0x26, 0x79, 0x0c, 0x63, 0x3d, 0xa2,
        0x89, 0xf6, 0x6f, 0xe5, 0x84, 0x2a, 0x3a, 0x58, 0x5c, 0xe1, 0xbc, 0x3a, 0x29, 0x4a, 0xf5,
        0xad, 0xa7,
    ];
    for (a, b) in hash.iter_mut().zip(mask) {
        *a ^= b
    }
    hash
}
fn inflate(data: &[u8]) -> Option<String> {
    let mut body = String::new();
    ZlibDecoder::new(data)
        .take(MAX_BODY + 1)
        .read_to_string(&mut body)
        .ok()?;
    (!body.is_empty() && body.len() <= MAX_BODY as usize).then_some(body)
}
fn decode(data: &[u8], keys: &[[u8; 32]; 2]) -> Result<String> {
    for k in keys {
        let mut buf = data.to_vec();
        let cipher = cbc::Decryptor::<aes::Aes128>::new_from_slices(&k[..16], &k[16..])
            .map_err(|_| Error::Unsupported("publication key"))?;
        if let Ok(bytes) = cipher.decrypt_padded_mut::<Pkcs7>(&mut buf) {
            if let Some(s) = inflate(bytes) {
                return Ok(s);
            }
        }
    }
    if let Some(s) = inflate(data) {
        return Ok(s);
    }
    if let Ok(s) = std::str::from_utf8(data) {
        if s.trim_start().starts_with('<') {
            return Ok(s.to_owned());
        }
    }
    Err(Error::Unsupported("cannot decode this section"))
}

// Tokenize the publication's stored markup directly into native widgets' data.
fn parse(s: &str) -> Result<Vec<Block>> {
    parse_links(s, None)
}
fn parse_links(s: &str, mut source: Option<&mut Option<(String, i64)>>) -> Result<Vec<Block>> {
    let mut publication_start = None;
    let mut reader = Reader::from_str(s);
    reader.config_mut().check_end_names = false;
    let mut blocks = Vec::new();
    let mut buf = String::new();
    let mut heading = false;
    let mut target = None;
    let mut citations = Citations::new();
    let mut anchor = None;
    fn flush(
        blocks: &mut Vec<Block>,
        buf: &mut String,
        heading: bool,
        target: &mut Option<i64>,
        citations: &mut Citations,
    ) {
        let text = buf.split_whitespace().collect::<Vec<_>>().join(" ");
        buf.clear();
        let link = target.take();
        if !text.is_empty() {
            blocks.push(match link {
                _ if !citations.is_empty() => Block::Cited(text, std::mem::take(citations)),
                Some(id) => Block::Link(text, id),
                None if heading => Block::Heading(text),
                _ => Block::Text(text),
            })
        }
    }
    loop {
        if blocks.len() > 10000 {
            return Err(Error::Unsupported("section has too many elements"));
        }
        match reader
            .read_event()
            .map_err(|_| Error::Unsupported("invalid document markup"))?
        {
            Event::Eof => break,
            Event::Text(t) => buf.push_str(
                &t.unescape()
                    .unwrap_or_else(|_| String::from_utf8_lossy(t.as_ref())),
            ),
            Event::Start(e) | Event::Empty(e) => match e.name().as_ref() {
                b"p" | b"h1" | b"h2" | b"h3" | b"h4" | b"li" | b"div" | b"br" | b"td"
                | b"figcaption" => {
                    flush(&mut blocks, &mut buf, heading, &mut target, &mut citations);
                    heading = e.name().as_ref().starts_with(b"h");
                }
                b"img" | b"a" => {
                    for a in e.attributes().flatten() {
                        let Ok(value) = a.unescape_value() else {
                            continue;
                        };
                        if a.key.as_ref() == b"src" {
                            if let Some(name) = value.strip_prefix("jwpub-media://") {
                                flush(&mut blocks, &mut buf, heading, &mut target, &mut citations);
                                blocks.push(Block::Picture(name.to_owned()))
                            }
                        } else if a.key.as_ref() == b"href" && value.starts_with("jwpub://b/") {
                            anchor = Reference::parse(&value).map(|r| {
                                let last = value
                                    .rsplit_once('-')
                                    .and_then(|(_, end)| {
                                        Reference::parse(&format!("jwpub://b/_/{end}"))
                                    })
                                    .filter(|end| end.0 == r.0 && end.1 == r.1)
                                    .map(|end| end.2)
                                    .unwrap_or(r.2);
                                (buf.len(), r, last)
                            });
                        } else if a.key.as_ref() == b"href" && value.starts_with("jwpub://p/") {
                            publication_start = Some(buf.len());
                            target = value
                                .strip_prefix("jwpub://p/")
                                .and_then(|s| s.split('/').next())
                                .and_then(|s| s.split_once(':'))
                                .map(|(_, id)| id)
                                .and_then(|x| x.parse().ok());
                        }
                    }
                }
                _ => {}
            },
            Event::End(e) if e.name().as_ref() == b"a" => {
                if let (Some(out), Some(start), Some(id)) =
                    (source.as_deref_mut(), publication_start.take(), target)
                {
                    if let Some(label) = buf.get(start..) {
                        let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
                        if !label.is_empty() {
                            *out = Some((label, id));
                        }
                    }
                }
                if let Some((start, r, last)) = anchor.take() {
                    if let Some(t) = buf.get(start..) {
                        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
                        if !t.is_empty() {
                            citations.push((t, r, last))
                        }
                    }
                }
            }
            Event::End(e)
                if matches!(
                    e.name().as_ref(),
                    b"p" | b"div" | b"h1" | b"h2" | b"h3" | b"h4" | b"li" | b"td" | b"figcaption"
                ) =>
            {
                flush(&mut blocks, &mut buf, heading, &mut target, &mut citations);
                heading = false;
            }
            _ => {}
        }
    }
    flush(&mut blocks, &mut buf, heading, &mut target, &mut citations);
    if blocks.is_empty() {
        return Err(Error::Unsupported("empty document"));
    }
    Ok(blocks)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_blocks() {
        assert_eq!(parse(r#"<h1>One &amp; Two</h1><p>Go <a href="jwpub://p/E:12/">here</a></p><img src="jwpub-media://pic.jpg"/>"#).unwrap(),vec![Block::Heading("One & Two".into()),Block::Link("Go here".into(),12),Block::Picture("pic.jpg".into())]);
    }
    #[test]
    fn malformed_body() {
        assert!(decode(b"<\xff", &[[0; 32]; 2]).is_err());
    }
}

impl Book {
    /// Prefer the publisher's square thumbnails, without decoding article bodies.
    pub fn illustrations(&self) -> Vec<(usize, String)> {
        let Ok(mut query) = self.db.prepare("SELECT d.DocumentId,m.FilePath FROM DocumentMultimedia d JOIN Multimedia m ON d.MultimediaId=m.MultimediaId WHERE m.FilePath LIKE '%.jpg' OR m.FilePath LIKE '%.png' ORDER BY d.DocumentId,d.DocumentMultimediaId LIMIT 48") else { return vec![] };
        let Ok(rows) = query.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        else {
            return vec![];
        };
        rows.flatten()
            .filter_map(|(id, name)| {
                self.sections
                    .binary_search_by_key(&id, |s| s.id)
                    .ok()
                    .map(|i| (i, name))
            })
            .collect()
    }
}

#[test]
fn mixed_daily_links() {
    let mut source = None;
    let blocks=parse_links(r#"<p>Read <a href="jwpub://b/NWTR/19:73:24">Ps. 73:24</a>. <a href="jwpub://p/O:2024441/25-26"><em>w24.06</em> 25 ¶16-17</a></p>"#,Some(&mut source)).unwrap();
    assert_eq!(source, Some(("w24.06 25 ¶16-17".into(), 2024441)));
    assert!(matches!(&blocks[0],Block::Cited(_,refs) if refs.len()==1));
}
