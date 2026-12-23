use super::Publication;
use chrono::{Datelike, NaiveDate};
use md5::{Digest, Md5};
use openjwl_jwpub::reader::{plain, Block, Book, Chapter, Citations, Reference};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};
pub type Res<T> = Result<T, String>;
pub fn dir() -> PathBuf {
    directories::ProjectDirs::from("org", "OpenJWL", "OpenJWL")
        .map(|d| d.data_local_dir().to_owned())
        .unwrap_or_else(|| PathBuf::from(".openjwl"))
}
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Item {
    pub path: PathBuf,
    pub title: String,
    pub code: String,
    pub bible: bool,
    pub uses: u64,
}
impl Item {
    pub fn from(book: &Book, path: PathBuf) -> Self {
        Self {
            path,
            title: book.title.clone(),
            code: book.symbol(),
            bible: !book.bible_books().is_empty(),
            uses: 0,
        }
    }
    pub fn daily(&self) -> bool {
        self.code.starts_with("es") && self.code[2..].parse::<i32>().is_ok()
    }
}
#[derive(Clone, Default)]
pub struct Day {
    pub heading: String,
    pub title: String,
    pub path: PathBuf,
    pub section: Option<usize>,
    pub source: Option<(String, Option<i64>)>,
    pub verse: String,
    pub comment: String,
    pub refs: Citations,
    pub links: Citations,
}
fn line(b: &Block) -> (String, Citations) {
    (
        plain(std::slice::from_ref(b)),
        match b {
            Block::Cited(_, r) => r.clone(),
            _ => vec![],
        },
    )
}
pub fn daily(day: NaiveDate, lang: String, local: Option<PathBuf>, refresh: bool) -> Res<Day> {
    let code = format!("es{:02}", day.year().rem_euclid(100));
    let path = match local.filter(|p| p.exists() && !refresh) {
        Some(p) => p,
        None => download(&code, &lang, refresh)?,
    };
    let book = Book::open(&path).map_err(|e| e.to_string())?;
    let date = day.year() as i64 * 10000 + day.month() as i64 * 100 + day.day() as i64;
    let entry = book
        .daily_entry(date)
        .map_err(|_| format!("No entry for {day} in this edition."))?;
    let mut parts = entry
        .blocks
        .iter()
        .filter(|b| !matches!(b, Block::Heading(_) | Block::Picture(_)));
    let (verse, refs) = line(parts.next().ok_or("Missing daily verse")?);
    let mut result = Day {
        heading: entry
            .blocks
            .iter()
            .find_map(|b| {
                if let Block::Heading(t) = b {
                    Some(t.clone())
                } else {
                    None
                }
            })
            .unwrap_or_else(|| day.to_string()),
        title: book.title,
        path,
        section: entry.section,
        source: entry.source.map(|(label, id)| (label, Some(id))),
        verse,
        refs,
        ..Day::default()
    };
    for p in parts {
        let (t, r) = line(p);
        if !result.comment.is_empty() {
            result.comment.push_str("\n\n")
        }
        result.comment.push_str(&t);
        result.links.extend(r)
    }
    if result.source.is_none() {
        result.source = issue_label(&result.comment).map(|label| (label.to_owned(), None));
    }
    Ok(result)
}
// Some editions print wYY.MM without an article anchor.
fn issue_label(text: &str) -> Option<&str> {
    let (i, _) = text
        .rmatch_indices(['w', 'W'])
        .find(|(i, _)| text[*i..].get(..6).and_then(issue_code).is_some())?;
    Some(&text[i..])
}
pub fn issue_code(label: &str) -> Option<String> {
    let b = label.as_bytes().get(..6)?;
    if !matches!(b[0], b'w' | b'W')
        || b[3] != b'.'
        || !b[1..3].iter().all(u8::is_ascii_digit)
        || !b[4..].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    let month = label[4..6].parse::<u8>().ok()?;
    (1..=12)
        .contains(&month)
        .then(|| format!("w-20{}{}", &label[1..3], &label[4..6]))
}
#[derive(Deserialize, Clone)]
pub struct Asset {
    pub(crate) url: String,
    pub(crate) checksum: String,
}
#[derive(Deserialize)]
struct Entry {
    file: Asset,
    title: String,
    #[serde(default)]
    filesize: u64,
}
#[derive(Deserialize)]
struct Catalog {
    files: std::collections::HashMap<String, std::collections::HashMap<String, Vec<Entry>>>,
}
fn catalog(code: &str, lang: &str, format: &str, chapter: Option<i64>) -> Res<Vec<Entry>> {
    if ![code, lang].iter().all(|s| {
        !s.is_empty() && s.len() < 32 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    }) {
        return Err("Use a publication symbol and a language code.".into());
    }
    let publication = match code.split_once('-') {
        Some(("nwt", num))
            if format == "MP3" && num.parse::<u8>().is_ok_and(|n| (1..=66).contains(&n)) =>
        {
            format!("nwt&booknum={num}")
        }
        Some((base, issue)) if issue.len() == 6 && issue.chars().all(|c| c.is_ascii_digit()) => {
            format!("{base}&issue={issue}")
        }
        _ => code.to_owned(),
    };
    let track = chapter.map(|n| format!("&track={n}")).unwrap_or_default();
    let url=format!("https://b.jw-cdn.org/apis/pub-media/GETPUBMEDIALINKS?output=json&pub={publication}&fileformat={format}&alllangs=0&langwritten={lang}{track}");
    if super::offline() {
        return Err("Offline mode".into());
    }
    let response = ureq::get(&url)
        .timeout(Duration::from_secs(50))
        .call()
        .map_err(|e| e.to_string())?;
    // Ignore markers and transcript metadata instead of building a JSON tree.
    let mut data: Catalog = serde_json::from_reader(response.into_reader().take(64 << 20))
        .map_err(|e| e.to_string())?;
    data.files
        .get_mut(lang)
        .and_then(|f| f.remove(format))
        .filter(|items| !items.is_empty())
        .ok_or("Edition unavailable for this language.".into())
}
#[derive(Clone)]
pub struct Track {
    pub title: String,
    pub name: String,
    pub(crate) asset: Asset,
}
pub fn tracks(code: String, lang: String, fmt: &str) -> Res<Vec<Track>> {
    media_tracks(code, lang, fmt, None)
}
fn media_tracks(code: String, lang: String, fmt: &str, chapter: Option<i64>) -> Res<Vec<Track>> {
    let mut titles = std::collections::HashSet::new();
    Ok(catalog(&code, &lang, fmt, chapter)?
        .into_iter()
        .filter_map(|entry| {
            let name = entry.file.url.rsplit('/').next()?.to_string();
            if !name
                .to_ascii_lowercase()
                .ends_with(&format!(".{}", fmt.to_ascii_lowercase()))
                || !name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
                || !titles.insert(entry.title.clone())
            {
                return None;
            }
            Some(Track {
                title: format!(
                    "{}   ·   {:.1} MB",
                    entry.title,
                    entry.filesize as f64 / 1e6
                ),
                name,
                asset: entry.file,
            })
        })
        .collect())
}
// The CDN pads most chapter numbers to two digits and Psalms to three.
fn matches_chapter(name: &str, lang: &str, book: i64, chapter: i64) -> bool {
    let Some(stem) = name.strip_suffix(".mp3") else {
        return false;
    };
    let mut fields = stem.split('_');
    fields.next() == Some("nwt")
        && fields.next().and_then(|v| v.parse().ok()) == Some(book)
        && fields.next().is_some_and(|s| !s.is_empty())
        && fields.next() == Some(lang)
        && fields.next().and_then(|v| v.parse().ok()) == Some(chapter)
        && fields.next().is_none()
}
pub fn saved_chapter(lang: &str, book: i64, chapter: i64) -> Option<PathBuf> {
    std::fs::read_dir(super::media_dir())
        .ok()?
        .flatten()
        .find(|e| {
            e.file_name()
                .to_str()
                .is_some_and(|n| matches_chapter(n, lang, book, chapter))
                && e.file_type().is_ok_and(|t| t.is_file())
        })
        .map(|e| e.path())
}
pub fn chapter_track(lang: String, book: i64, chapter: i64) -> Res<Track> {
    media_tracks(format!("nwt-{book}"), lang.clone(), "MP3", Some(chapter))?
        .into_iter()
        .find(|t| matches_chapter(&t.name, &lang, book, chapter))
        .ok_or_else(|| "No recording is available for this chapter.".into())
}
#[test]
fn chapter_audio_identity() {
    assert!(matches_chapter("nwt_01_Ge_O_01.mp3", "O", 1, 1));
    assert!(matches_chapter("nwt_19_Ps_O_001.mp3", "O", 19, 1));
    for (lang, book, chapter) in [("O", 40, 24), ("E", 41, 24), ("E", 40, 2)] {
        assert!(!matches_chapter("nwt_40_Mt_E_24.mp3", lang, book, chapter));
    }
}
#[test]
#[ignore = "online Bible audio metadata"]
fn online_chapter_audio() {
    assert_eq!(
        chapter_track("E".into(), 40, 24).unwrap().name,
        "nwt_40_Mt_E_24.mp3"
    );
    assert_eq!(
        chapter_track("O".into(), 19, 1).unwrap().name,
        "nwt_19_Ps_O_001.mp3"
    );
}
pub fn media(track: Track) -> Res<PathBuf> {
    let dest = super::media_dir().join(track.name);
    if dest.exists() {
        return Ok(dest);
    }
    install(track.asset, dest, false)
}
fn publication(code: &str, lang: &str) -> Res<Asset> {
    catalog(code, lang, "JWPUB", None)?
        .into_iter()
        .next()
        .map(|e| e.file)
        .ok_or("No edition".into())
}
pub fn updates(lang: String) -> Res<(Vec<String>, usize)> {
    let mut found = vec![];
    let mut failed = 0;
    let ending = format!("_{lang}.jwpub");
    let folder = dir().join("publications");
    if !folder.exists() {
        return Ok((found, failed));
    }
    for file in fs::read_dir(folder).map_err(|e| e.to_string())?.flatten() {
        let name = file.file_name();
        let Some(code) = name.to_str().and_then(|s| s.strip_suffix(&ending)) else {
            continue;
        };
        let Ok(asset) = publication(code, &lang) else {
            failed += 1;
            continue;
        };
        let mut digest = Md5::new();
        let mut input = fs::File::open(file.path()).map_err(|e| e.to_string())?;
        std::io::copy(&mut input, &mut digest).map_err(|e| e.to_string())?;
        if !format!("{:x}", digest.finalize()).eq_ignore_ascii_case(&asset.checksum) {
            found.push(code.to_owned())
        }
    }
    Ok((found, failed))
}
pub fn download(code: &str, lang: &str, refresh: bool) -> Res<PathBuf> {
    if ![code, lang].iter().all(|s| {
        !s.is_empty() && s.len() < 32 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    }) {
        return Err("Enter a publication symbol and a language code.".into());
    }
    let dest = dir()
        .join("publications")
        .join(format!("{code}_{lang}.jwpub"));
    if dest.is_file() && !refresh {
        return Ok(dest);
    }
    install(publication(code, lang)?, dest, true)
}
fn install(asset: Asset, dest: PathBuf, is_book: bool) -> Res<PathBuf> {
    let folder = dest.parent().ok_or("Invalid path")?;
    let url = &asset.url;
    let sum = &asset.checksum;
    if super::offline() {
        return Err("Offline mode".into());
    }
    if super::blocked_cell() {
        return Err("Cellular downloads are disabled".into());
    }
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(180))
        .build();
    let host = url
        .strip_prefix("https://")
        .and_then(|u| u.split('/').next())
        .unwrap_or("");
    if !host.ends_with(".jw-cdn.org")
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return Err("Unexpected download location".into());
    }
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let scratch = openjwl_jwpub::scratch::ScratchDir::in_base(&folder, "install")
        .map_err(|e| e.to_string())?;
    let tmp = scratch.path().join("download");
    let mut input = agent
        .get(url)
        .call()
        .map_err(|e| e.to_string())?
        .into_reader();
    let mut out = fs::File::create(&tmp).map_err(|e| e.to_string())?;
    let mut hash = Md5::new();
    let mut buf = [0; 32768];
    let mut bytes = 0;
    loop {
        let n = input.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        bytes += n;
        if bytes > 512 << 20 {
            return Err("Publication exceeds 512 MiB".into());
        }
        hash.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?
    }
    drop(out);
    if !format!("{:x}", hash.finalize()).eq_ignore_ascii_case(sum) {
        return Err("Download checksum mismatch".into());
    }
    if is_book {
        Book::open(&tmp).map_err(|e| e.to_string())?;
    }
    fs::rename(tmp, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

#[derive(Default, Clone)]
pub struct Passage {
    pub source: Option<Arc<Publication>>,
    pub symbol: String,
    pub annotated: Vec<i64>,
    pub commentary: Vec<String>,
    pub tabs: Vec<(String, Vec<(usize, String)>)>,
    pub path: PathBuf,
    pub books: Vec<(i64, String, i64)>,
    pub book: i64,
    pub chapter: i64,
    pub verses: Chapter,
    pub layout: std::collections::BTreeMap<i64, openjwl_jwpub::reader::VerseLayout>,
    pub selected: Option<i64>,
    pub notes: Vec<String>,
    pub refs: Vec<(String, Reference)>,
    pub parallel: Vec<(String, String)>,
}
#[test]
fn chapter_heading_uses_the_selected_book() {
    let passage = Passage {
        books: vec![(1, "Genesis".into(), 50), (9, "1 Samuel".into(), 31)],
        book: 9,
        chapter: 12,
        ..Default::default()
    };
    assert_eq!(passage.chapter_heading(), "1 Samuel 12");
}

impl Passage {
    pub fn chapter_heading(&self) -> String {
        format!("{} {}", self.name(), self.chapter)
    }

    pub fn name(&self) -> &str {
        self.books
            .iter()
            .find(|x| x.0 == self.book)
            .map(|x| x.1.as_str())
            .unwrap_or("")
    }
}
pub const BOOKS: usize = 1;
fn tabs(book: &Book) -> Vec<(String, Vec<(usize, String)>)> {
    let mut sections = vec![
        ("INTRODUCTION".to_owned(), vec![]),
        ("BOOKS".to_owned(), vec![]),
        ("INDEX".to_owned(), vec![]),
    ];
    for (i, class, title) in book.bible_documents() {
        let group = match class {
            11 | 18 | 117 => 0,
            12 | 116 => 2,
            125 => {
                sections.push((title.to_uppercase(), vec![]));
                sections.len() - 1
            }
            14 if sections.len() > 3 => sections.len() - 1,
            _ => continue,
        };
        sections[group].1.push((i, title))
    }
    sections
}
#[cfg(test)]
fn bible(path: PathBuf, r: Reference, items: Vec<Item>) -> Res<Passage> {
    bible_from(Publication::load(path)?, r, items)
}
pub fn bible_from(source: Arc<Publication>, r: Reference, items: Vec<Item>) -> Res<Passage> {
    let path = source.path.clone();
    let Reference(b, c, v) = r;
    let book = source.source.lock().map_err(|_| "Bible unavailable")?;
    let mut result = Passage {
        source: Some(source.clone()),
        symbol: book.symbol(),
        annotated: book.annotated_books(),
        tabs: tabs(&book),
        path: path.clone(),
        books: book.bible_books(),
        book: b,
        chapter: c,
        ..Default::default()
    };
    if c > 0 {
        result.verses = book.chapter(b, c).map_err(|e| e.to_string())?;
        result.layout = book.verse_layout(&result.verses);
        if v >= 0 {
            let v = if v == 0 { result.verses[0].number } else { v };
            let verse = result
                .verses
                .iter()
                .find(|x| x.number == v)
                .ok_or("Verse unavailable in this translation")?;
            result.selected = Some(v);
            result.commentary = book.study_notes(verse.id).unwrap_or_default();
            result.notes = book.footnotes(verse.id).unwrap_or_default();
            result.refs = book.cross_refs(verse.id).unwrap_or_default();
            for other in items.iter().filter(|i| i.bible && i.path != path) {
                if let Ok(other_book) = Book::open(&other.path) {
                    if let Ok(ch) = other_book.chapter(b, c) {
                        if let Some(row) = ch.iter().find(|x| x.number == v) {
                            result
                                .parallel
                                .push((other.title.clone(), row.body.clone()))
                        }
                    }
                }
            }
        }
    }
    Ok(result)
}
#[derive(Clone)]
pub struct Hit {
    pub path: PathBuf,
    pub section: usize,
    pub verse: Option<Reference>,
    pub label: String,
}
pub fn search(items: Vec<Item>, query: String) -> Vec<Hit> {
    let mut results = vec![];
    let needle = query.trim().to_lowercase();
    for item in items {
        let Ok(book) = Book::open(&item.path) else {
            continue;
        };
        if item.bible {
            for (b, name, last) in book.bible_books() {
                for c in 1..=last {
                    if let Ok(ch) = book.chapter(b, c) {
                        for v in ch {
                            let location = format!("{name} {c}:{}", v.number);
                            if location.to_lowercase().contains(&needle)
                                || v.body.to_lowercase().contains(&needle)
                            {
                                results.push(Hit {
                                    path: item.path.clone(),
                                    section: 0,
                                    verse: Some(Reference(b, c, v.number)),
                                    label: format!(
                                        "{location}   {}",
                                        v.body.chars().take(105).collect::<String>()
                                    ),
                                });
                                if results.len() >= 100 {
                                    return results;
                                }
                            }
                        }
                    }
                }
            }
        } else {
            for (i, s) in book.sections.iter().enumerate() {
                if s.title.to_lowercase().contains(&needle)
                    || book
                        .read(i)
                        .is_ok_and(|parts| plain(&parts).to_lowercase().contains(&needle))
                {
                    results.push(Hit {
                        path: item.path.clone(),
                        section: i,
                        verse: None,
                        label: format!("{}   ·   {}", item.title, s.title),
                    });
                    if results.len() >= 100 {
                        return results;
                    }
                }
            }
        }
    }
    results
}
#[cfg(target_os = "android")]
pub fn open_external(p: &Path) -> Res<()> {
    crate::android::open(p)
}
#[cfg(not(target_os = "android"))]
pub fn open_external(p: &Path) -> Res<()> {
    #[cfg(target_os = "linux")]
    let mut command = std::process::Command::new("xdg-open");
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(target_os = "windows")]
    let mut command = std::process::Command::new("explorer.exe");
    command
        .arg(p)
        .spawn()
        .map_err(|e| e.to_string())
        .map(|mut child| {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "uses the official English 2026 yearbook download"]
    fn get_text() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        let day = daily(d, "E".into(), None, false).unwrap();
        assert!(day.verse.contains("73:24"));
        assert_eq!(day.refs[0].1, Reference(19, 73, 24));
        assert!(day.comment.len() > 200);
        let book = Book::open(&dir().join("publications/es26_E.jwpub")).unwrap();
        for i in 1..=365 {
            let date = NaiveDate::from_yo_opt(2026, i).unwrap();
            let key = date.format("%Y%m%d").to_string().parse::<i64>().unwrap();
            let parts = book.daily(key).unwrap();
            assert!(parts.len() >= 3, "{date}");
        }
    }
    #[test]
    #[ignore = "uses the official feed and publication index"]
    fn current_editions() {
        assert!(!crate::catalog::releases("E", false).unwrap().0.is_empty());
        let _ = updates("E".into()).unwrap();
        assert!(!tracks("sjjm".into(), "E".into(), "MP3").unwrap().is_empty());
        assert!(!tracks("pk".into(), "E".into(), "MP4").unwrap().is_empty());
        assert!(publication("mwb-202611", "E").is_ok());
    }
    #[test]
    #[ignore = "OPENJWL_STUDY must point to an English Study Bible"]
    fn study_layout() {
        let path = PathBuf::from(std::env::var_os("OPENJWL_STUDY").unwrap());
        let bible = bible(path, Reference(40, 1, 1), vec![]).unwrap();
        assert_eq!(bible.books.partition_point(|b| b.0 < 40), 39);
        assert_eq!(bible.books.len(), 66);
        assert!(bible.annotated.contains(&40));
        assert!(!bible.commentary.is_empty());
        assert_eq!(
            bible.tabs.iter().map(|t| t.0.as_str()).collect::<Vec<_>>(),
            [
                "INTRODUCTION",
                "BOOKS",
                "INDEX",
                "APPENDIX A",
                "APPENDIX B",
                "APPENDIX C"
            ]
        );
        let source = bible.source.unwrap();
        for (i, (_, pages)) in bible.tabs.iter().enumerate() {
            if i != BOOKS {
                assert!(!pages.is_empty());
                assert!(!source.article(pages[0].0).unwrap().is_empty())
            }
        }
    }
    #[test]
    #[ignore = "OPENJWL_BIBLE must point to an English NWT JWPUB"]
    fn scripture() {
        let p = PathBuf::from(std::env::var_os("OPENJWL_BIBLE").unwrap());
        let chapter = bible(p.clone(), Reference(19, 73, 24), vec![]).unwrap();
        assert_eq!(chapter.verses[0].number, 0);
        assert_eq!(chapter.books.len(), 66);
        assert_eq!(chapter.books[8].1, "1 Samuel");
        assert_eq!(chapter.books[39].1, "Matthew");
        assert_eq!(chapter.tabs.len(), 5);

        let genesis = bible(p.clone(), Reference(1, 1, 1), vec![]).unwrap();
        assert_eq!(genesis.chapter_heading(), "Genesis 1");
        let plugin = crate::extensions::Extensions::select("teal", "verse-count");
        assert_eq!(plugin.plugins[0](&genesis).as_deref(), Some("31 verses"));
        assert!(!genesis.refs.is_empty());
        let second = bible(p, Reference(1, 1, 2), vec![]).unwrap();
        assert_eq!(second.notes.len(), 3);
        assert!(genesis.verses[0].body.contains("beginning"));
    }
}

#[test]
#[ignore = "installed Dutch and English daily editions"]
fn localized_daily() {
    for lang in ["O", "E"] {
        let d = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        let entry = daily(d, lang.into(), None, false).unwrap();
        println!(
            "{} {} {:?} {:?}",
            entry.heading, entry.title, entry.section, entry.source
        );
        assert!(entry.heading.to_lowercase().contains(if lang == "O" {
            "dinsdag"
        } else {
            "tuesday"
        }));
        assert!(entry.section.is_some());
        let (label, id) = entry.source.unwrap();
        assert!(entry.comment.contains(&label));
        assert_eq!(id, Some(2024441));
        let book = Book::open(&entry.path).unwrap();
        for i in 1..=365 {
            let date = NaiveDate::from_yo_opt(2026, i).unwrap();
            let e = book
                .daily_entry(date.format("%Y%m%d").to_string().parse().unwrap())
                .unwrap();
            assert!(e.section.is_some(), "{date}");
            assert!(
                e.blocks.iter().any(|b| matches!(b, Block::Heading(_))),
                "{date}"
            );
            if e.source.is_none() {
                assert_eq!(
                    issue_label(&plain(&e.blocks))
                        .and_then(issue_code)
                        .as_deref(),
                    Some("w-202408"),
                    "{date}"
                );
            }
        }
    }
}

#[test]
fn printed_watchtower_reference() {
    assert_eq!(
        issue_label("Text. W24.08 17-18 ¶12-13")
            .and_then(issue_code)
            .as_deref(),
        Some("w-202408")
    );
    assert!(issue_label("Wrong w24.13").is_none());
}
