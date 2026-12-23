#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used)]

use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use openjwl_jwpub::inspect::{extract_first_database, inspect_file, InspectOptions, InspectReport};
use openjwl_jwpub::scratch::ScratchDir;

const USAGE: &str = "\
usage:
  openjwl read <file.jwpub> [section-number]
  openjwl inspect <file.jwpub> [--no-counts] [--blobs] [--raw-manifest]
  openjwl audit-v2 <file.jwpub>
  openjwl help
inspect dumps the ZIP tree, manifest summary, and SQLite schemas.
audit-v2 is a read-only diagnostic on the search-index tables.
--blobs samples the first non-empty BLOB per BLOB column (head bytes and a
guessed format). It never extracts media and never decrypts anything.";

fn main() -> ExitCode {
    std::panic::set_hook(Box::new(|info| {
        eprintln!("openjwl: internal error (this is a bug): {info}");
    }));

    // Lossy conversion so non-UTF-8 arguments cannot panic.
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();

    match run(&args) {
        Ok(code) => code,
        Err(msg) => {
            eprintln!("openjwl: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<ExitCode, String> {
    match args.first().map(String::as_str) {
        Some("read") => cmd_read(&args[1..]),
        Some("inspect") => cmd_inspect(&args[1..]),
        None | Some("help" | "--help" | "-h") => {
            println!("{USAGE}");
            Ok(ExitCode::SUCCESS)
        }
        Some("audit-v2") => cmd_audit_v2(&args[1..]),
        Some(other) => Err(format!("unknown command {other:?}\n{USAGE}")),
    }
}

fn cmd_audit_v2(args: &[String]) -> Result<ExitCode, String> {
    let [file] = args else {
        return Err("usage: openjwl audit-v2 <file.jwpub>".to_owned());
    };
    let input = PathBuf::from(file);
    let scratch = ScratchDir::new("openjwl-audit-v2").map_err(|e| format!("scratch: {e}"))?;
    let db = extract_first_database(&input, scratch.path())
        .map_err(|e| format!("{}: {e}", input.display()))?
        .ok_or_else(|| "no plaintext SQLite database found in archive".to_owned())?;
    let report = openjwl_jwpub::search_model::audit_file(&db)
        .map_err(|e| format!("{}: {e}", db.display()))?;
    print!("{}", report.render());
    Ok(ExitCode::SUCCESS)
}

fn cmd_inspect(args: &[String]) -> Result<ExitCode, String> {
    let mut opts = InspectOptions::default();
    let mut raw_manifest = false;
    let mut input: Option<PathBuf> = None;

    for arg in args {
        match arg.as_str() {
            "--no-counts" => opts.row_counts = false,
            "--blobs" => opts.blob_samples = true,
            "--raw-manifest" => raw_manifest = true,
            flag if flag.starts_with("--") => return Err(format!("unknown flag {flag}")),
            path => {
                if input.is_some() {
                    return Err("expected exactly one input file".to_owned());
                }
                input = Some(PathBuf::from(path));
            }
        }
    }

    let input = input.ok_or_else(|| format!("missing input file\n{USAGE}"))?;
    let report = inspect_file(&input, &opts).map_err(|e| format!("{}: {e}", input.display()))?;
    print_report(&input, &report, raw_manifest);
    Ok(ExitCode::SUCCESS)
}

fn or_dash<T: Display>(v: Option<T>) -> String {
    v.map_or_else(|| "-".to_owned(), |n| n.to_string())
}

fn print_report(path: &Path, r: &InspectReport, raw_manifest: bool) {
    println!("== {} ==", path.display());

    println!("\n[zip] {} file entries", r.entries.len());
    for e in &r.entries {
        println!(
            "  {:<56} {:>12} {:>12}  {:?}",
            e.path, e.compressed, e.uncompressed, e.kind
        );
    }

    println!("\n[manifest]");
    match &r.manifest {
        None => println!("  (no usable manifest parsed)"),
        Some(m) => {
            println!("  title:            {}", or_dash(m.title.as_deref()));
            println!(
                "  reference title:  {}",
                or_dash(m.reference_title.as_deref())
            );
            println!("  symbol:           {}", or_dash(m.symbol.as_deref()));
            println!(
                "  undated symbol:   {}",
                or_dash(m.undated_symbol.as_deref())
            );
            println!("  language (MEPS):  {}", or_dash(m.language));
            println!("  year:             {}", or_dash(m.year));
            println!("  issue number:     {}", or_dash(m.issue_number));
            println!(
                "  type:             {} (code {})",
                or_dash(m.publication_type.as_deref()),
                or_dash(m.type_code)
            );
            println!("  schema version:   {}", or_dash(m.schema_version));
            println!("  format version:   {}", or_dash(m.format_version));
            println!(
                "  content format:   {}",
                or_dash(m.content_format.as_deref())
            );
            println!(
                "  database file:    {}",
                or_dash(m.database_file.as_deref())
            );
            println!("  expanded size:    {}", or_dash(m.expanded_size));
            println!("  meps build:       {}", or_dash(m.meps_build));
        }
    }
    if raw_manifest {
        if let Some(v) = &r.manifest_raw {
            println!("{v:#}");
        }
    }

    for db in &r.databases {
        let d = &db.report;
        println!(
            "\n[sqlite] {}  page_size={}  user_version={}  indexes={}  views={}",
            db.path,
            or_dash(db.page_size),
            d.user_version,
            d.index_count,
            d.view_count
        );
        for t in &d.tables {
            println!("  table {}  rows={}", t.name, or_dash(t.rows));
            if let Some(sql) = &t.create_sql {
                for line in sql.lines() {
                    println!("      | {line}");
                }
            }
            for b in &t.blob_samples {
                println!(
                    "      blob {}  stored_as={} len={}  guess: {}",
                    b.column, b.stored_as, b.byte_len, b.guess
                );
                println!("           head: {}", b.head_hex);
            }
        }
    }

    if !r.warnings.is_empty() {
        println!("\n[warnings]");
        for w in &r.warnings {
            println!("  - {w}");
        }
    }
}

fn cmd_read(args: &[String]) -> Result<ExitCode, String> {
    use openjwl_jwpub::reader::{Block, Book};
    if !(1..=2).contains(&args.len()) {
        return Err("usage: openjwl read <file.jwpub> [section-number]".into());
    }
    let book = Book::open(Path::new(&args[0])).map_err(|e| e.to_string())?;
    println!("{}", book.title);
    if let Some(number) = args.get(1) {
        let index = number
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .ok_or("expected a section number starting at 1")?;
        for block in book.read(index).map_err(|e| e.to_string())? {
            match block {
                Block::Cited(t, _) | Block::Text(t) | Block::Heading(t) | Block::Link(t, _) => {
                    println!("\n{t}")
                }
                Block::Picture(name) => println!("[Image: {name}]"),
            }
        }
    } else {
        for (i, section) in book.sections.iter().enumerate() {
            println!("{}. {}", i + 1, section.title);
        }
    }
    Ok(ExitCode::SUCCESS)
}
