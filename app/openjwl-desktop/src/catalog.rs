//! Compact, offline-readable library listings. Publication indexes point to
//! publication API symbols. The mediator provides the media hierarchy.
pub mod bibles;
mod whats_new;
use super::content::{dir, Asset, Res, Track};
use iced::widget::image::Handle;
use image::{ImageReader, Limits};
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{BufReader, Cursor, Read},
    path::{Path, PathBuf},
    time::Duration,
};
use zip::ZipArchive;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Publications,
    Video,
    Audio,
    Downloaded,
    Updates,
}
pub const TABS: [(Tab, &str); 5] = [
    (Tab::Publications, "PUBLICATIONS"),
    (Tab::Video, "VIDEO"),
    (Tab::Audio, "AUDIO"),
    (Tab::Downloaded, "DOWNLOADED"),
    (Tab::Updates, "PENDING UPDATES"),
];
#[derive(Clone, Serialize, Deserialize)]
pub enum Target {
    Group(String),
    Edition(String),
    Recording {
        url: String,
        checksum: String,
        name: String,
    },
    Local(PathBuf),
    Play(PathBuf),
    Update(String),
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Card {
    #[serde(default)]
    pub caption: String,
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub symbol: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub media_key: String,
    #[serde(default)]
    pub source: String,

    pub title: String,
    pub art: String,
    pub target: Target,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub section: String,
    #[serde(default)]
    pub size: u64,
}
impl Card {
    pub fn new(title: String, art: String, target: Target) -> Self {
        Self {
            caption: String::new(),
            lang: String::new(),
            symbol: String::new(),
            date: String::new(),
            link: String::new(),
            media_key: String::new(),
            source: String::new(),
            title,
            art,
            target,
            detail: String::new(),
            section: String::new(),
            size: 0,
        }
    }
    // External files opened by the user and playlist attachments are not downloads.
    pub fn downloaded(&self, fallback: &str) -> Option<PathBuf> {
        let lang = if self.lang.is_empty() {
            fallback
        } else {
            &self.lang
        };
        let path = self.path(lang)?;
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        let folder = path.parent()?;
        let managed = if ext == "jwpub" {
            folder == dir().join("publications")
        } else {
            matches!(
                ext.as_str(),
                "mp3" | "mp4" | "webm" | "mkv" | "m4a" | "wav" | "flac" | "ogg" | "opus" | "aac"
            ) && (folder == dir().join("media")
                || (folder == super::media_dir()
                    && cache(&format!("video:{}", path.display())).is_file()))
        };
        (managed && path.symlink_metadata().ok()?.is_file()).then_some(path)
    }
    pub fn path(&self, lang: &str) -> Option<PathBuf> {
        match &self.target {
            Target::Edition(code) | Target::Update(code) => Some(
                dir()
                    .join("publications")
                    .join(format!("{code}_{lang}.jwpub")),
            ),
            Target::Recording { name, .. } => Some(super::media_dir().join(name)),
            Target::Local(p) | Target::Play(p) => Some(p.clone()),
            _ => None,
        }
    }
    pub fn track(&self) -> Option<Track> {
        if let Target::Recording {
            url,
            checksum,
            name,
        } = &self.target
        {
            if valid_name(name) {
                return Some(Track {
                    title: self.title.clone(),
                    name: name.clone(),
                    asset: Asset {
                        url: url.clone(),
                        checksum: checksum.clone(),
                    },
                });
            }
        }
        None
    }
}
#[derive(Default, Serialize, Deserialize)]
pub struct Listing {
    pub rows: Vec<Card>,
    pub status: String,
}
pub fn language(s: &str) -> &str {
    match s {
        "O" => "Dutch",
        "E" => "English",
        "S" => "Spanish",
        "F" => "French",
        "I" => "Italian",
        "G" => "German",
        "P" => "Portuguese",
        "IN" => "Indonesian",
        "J" => "Japanese",
        "ASL" => "American Sign Language",
        _ => s,
    }
}
pub(crate) fn valid(s: &str) -> bool {
    !s.is_empty()
        && s.len() < 110
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
}
fn valid_name(s: &str) -> bool {
    s.len() < 230
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
        && (s.ends_with(".mp3") || s.ends_with(".mp4"))
}
fn cache(key: &str) -> PathBuf {
    dir()
        .join("catalog")
        .join(format!("{:x}", Md5::digest(key.as_bytes())))
}
fn save(path: &Path, data: &[u8]) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
        if let Ok(tmp) = openjwl_jwpub::scratch::ScratchDir::in_base(parent, "cache") {
            let f = tmp.path().join("data");
            if fs::write(&f, data).is_ok() {
                let _ = fs::rename(f, path);
            }
        }
    }
}
pub(crate) fn read_url(url: &str, limit: u64) -> Res<Vec<u8>> {
    if super::offline() {
        return Err("Offline mode".into());
    }
    let host = url
        .strip_prefix("https://")
        .and_then(|u| u.split('/').next())
        .unwrap_or("");
    if !(host == "www.jw.org" || host == "wol.jw.org" || host.ends_with(".jw-cdn.org"))
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
    {
        return Err("Unsupported content URL".into());
    }
    let mut bytes = Vec::new();
    ureq::get(url)
        .timeout(Duration::from_secs(30))
        .call()
        .map_err(|e| e.to_string())?
        .into_reader()
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err("Response too large".into());
    }
    Ok(bytes)
}
pub(crate) fn cached(url: &str, fresh: bool) -> Res<String> {
    let path = cache(url);
    let old = fs::read_to_string(&path).ok();
    if !fresh
        && old.is_some()
        && fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|d| d.as_secs() < 86400)
    {
        return Ok(old.unwrap_or_default());
    }
    match read_url(url, 16 << 20) {
        Ok(data) => {
            let text = String::from_utf8(data).map_err(|e| e.to_string())?;
            save(&path, text.as_bytes());
            Ok(text)
        }
        Err(e) => old.ok_or(e),
    }
}
type Images = HashMap<String, HashMap<String, String>>;
fn art(images: &Images, video: bool) -> String {
    let keys = if video {
        ["pnr", "wss", "lsr", "sqr"]
    } else {
        ["sqr", "sqs", "lsr", "wss"]
    };
    for k in keys {
        if let Some(set) = images.get(k) {
            for sz in ["sm", "xs", "md", "lg"] {
                if let Some(s) = set.get(sz) {
                    return s.clone();
                }
            }
        }
    }
    String::new()
}
#[derive(Deserialize)]
struct Response {
    category: Category,
}
#[derive(Deserialize)]
struct Category {
    key: String,
    name: String,
    #[serde(default)]
    images: Images,
    #[serde(default)]
    subcategories: Vec<Category>,
    #[serde(default)]
    media: Vec<Recording>,
}
#[derive(Clone, Deserialize)]
struct Recording {
    #[serde(default, rename = "firstPublished")]
    date: String,
    #[serde(default, rename = "languageAgnosticNaturalKey")]
    key: String,

    title: String,
    #[serde(default)]
    images: Images,
    #[serde(default)]
    files: Vec<MediaFile>,
    #[serde(default, rename = "durationFormattedHHMM")]
    duration: Option<String>,
}
#[derive(Clone, Deserialize)]
struct Subtitle {
    url: String,
}
#[derive(Clone, Deserialize)]
struct MediaFile {
    subtitles: Option<Subtitle>,
    #[serde(rename = "progressiveDownloadURL")]
    url: Option<String>,
    checksum: Option<String>,
    filesize: Option<u64>,
    label: Option<String>,
}
pub(crate) fn mediator(lang: &str, key: &str, video: bool, fresh: bool) -> Res<Vec<Card>> {
    if !valid(key) {
        return Err("Invalid media category".into());
    }
    let url = format!("https://b.jw-cdn.org/apis/mediator/v1/categories/{lang}/{key}?detailed=1");
    let data = cached(&url, fresh)?;
    let response: Response = serde_json::from_str(&data).map_err(|e| e.to_string())?;
    let mut rows = vec![];
    for child in response.category.subcategories {
        let mut img = art(&child.images, video);
        if img.is_empty() {
            if let Some(m) = child.media.first() {
                img = art(&m.images, video)
            }
        }
        rows.push(Card::new(child.name, img, Target::Group(child.key)));
    }
    rows.extend(recordings(response.category.media, lang, key, video));
    Ok(rows)
}
fn recordings(media: Vec<Recording>, lang: &str, key: &str, video: bool) -> Vec<Card> {
    let mut rows = vec![];
    for m in media {
        let mut files = m
            .files
            .into_iter()
            .filter(|f| {
                f.url
                    .as_ref()
                    .is_some_and(|s| s.ends_with(if video { ".mp4" } else { ".mp3" }))
                    && f.checksum.is_some()
            })
            .collect::<Vec<_>>();
        files.sort_by_key(|f| match f.label.as_deref() {
            Some("480p") => 0,
            Some("360p") => 1,
            _ => 2,
        });
        if let Some(f) = files.into_iter().next() {
            let url = f.url.unwrap_or_default();
            let name = url.rsplit('/').next().unwrap_or("").to_string();
            if !valid_name(&name) {
                continue;
            }
            let mut card = Card::new(
                m.title,
                art(
                    &m.images,
                    matches!(key, "LatestVideos" | "LatestAudioVideo"),
                ),
                Target::Recording {
                    url,
                    name,
                    checksum: f.checksum.unwrap_or_default(),
                },
            );
            card.lang = lang.into();
            card.caption = f.subtitles.map(|s| s.url).unwrap_or_default();
            card.media_key = m.key;
            card.source = key.into();
            card.date = m.date.chars().take(10).collect();
            card.size = f.filesize.unwrap_or(0);
            card.detail = [m.duration, f.label]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ");
            rows.push(card)
        }
    }
    rows
}
fn item_url(lang: &str, key: &str) -> String {
    format!("https://b.jw-cdn.org/apis/mediator/v1/media-items/{lang}/{key}?detailed=1")
}
pub fn translate(c: &Card) -> Res<Card> {
    #[derive(Deserialize)]
    struct Items {
        media: Vec<Recording>,
    }
    let data: Items = serde_json::from_str(&cached(&item_url(&c.lang, &c.media_key), false)?)
        .map_err(|e| e.to_string())?;
    let video =
        c.media_key.ends_with("_VIDEO") || c.track().is_some_and(|t| t.name.ends_with(".mp4"));
    recordings(data.media, &c.lang, &c.source, video)
        .into_iter()
        .find(|row| row.media_key == c.media_key)
        .ok_or("Recording unavailable in this language.".into())
}

const SECTIONS: [(&str, &str, &str, &str); 11] = [
    ("books", "1011210", "Books", "Boeken"),
    (
        "brochures",
        "1011756",
        "Brochures and Booklets",
        "Brochures",
    ),
    (
        "tracts",
        "1011759",
        "Tracts and Invitations",
        "Folders en uitnodigingen",
    ),
    ("series", "1011678", "Article Series", "Artikelenseries"),
    ("watch", "1011209", "The Watchtower", "Wachttoren"),
    ("awake", "1011209", "Awake!", "Ontwaakt!"),
    (
        "workbook",
        "1011529",
        "Meeting Workbooks",
        "Werkboek voor vergaderingen",
    ),
    ("programs", "1011758", "Programs", "Programma’s"),
    ("indexes", "1011757", "Indexes", "Indexen"),
    ("guides", "1011752", "Guidelines", "Richtlijnen"),
    (
        "ConvReleases",
        "",
        "Convention Releases",
        "Nieuwe publicaties congres",
    ),
];
pub fn between<'a>(s: &'a str, left: &str, right: &str) -> Option<&'a str> {
    s.split_once(left)?.1.split_once(right).map(|p| p.0)
}
fn clean(s: &str) -> String {
    quick_xml::escape::unescape(s)
        .map(|s| s.into_owned())
        .unwrap_or_else(|_| s.to_string())
        .replace("&nbsp;", " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn navigation(lang: &str, fresh: bool) -> Res<String> {
    let url = match lang {
        "O" => "https://www.jw.org/nl/bibliotheek/boeken/".to_owned(),
        "E" => "https://www.jw.org/en/library/books/".to_owned(),
        _ => format!("https://www.jw.org/finder?wtlocale={lang}&docid=1011210"),
    };
    cached(&url, fresh)
}
fn nav<'a>(index: &'a str, id: &str) -> Option<(&'a str, String)> {
    let (prev, rest) = index.split_once(&format!("class=\"jwIcon mid{id}\""))?;
    let path = prev
        .rsplit_once("navTitleWrapper\" href=\"")?
        .1
        .split('"')
        .next()?;
    if !path.starts_with('/') || path.starts_with("//") {
        return None;
    }
    Some((
        path,
        clean(between(rest, "class=\"navTitle\">", "</span>")?),
    ))
}
pub fn categories(lang: &str, index: &str) -> Vec<Card> {
    SECTIONS
        .iter()
        .map(|(key, id, en, nl)| {
            let fallback = if lang == "O" { *nl } else { *en };
            let title = if matches!(*key, "watch" | "awake" | "guides" | "ConvReleases") {
                fallback.into()
            } else {
                nav(index, id)
                    .map(|x| x.1)
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| fallback.into())
            };
            Card::new(title, String::new(), Target::Group(key.to_string()))
        })
        .collect()
}
fn publications(lang: &str, key: &str, fresh: bool) -> Res<Vec<Card>> {
    if key == "ConvReleases" || key.starts_with("ConvDay") {
        return media_catalog(lang, fresh, "ConvReleases", key);
    }
    if key == "guides" {
        if let Ok(rows) = whats_new::guides(lang) {
            if !rows.is_empty() {
                return Ok(rows);
            }
        }
    }
    let index = navigation(lang, fresh)?;
    let (kind, start) = key.split_once(':').unwrap_or((key, "0"));
    let start = start.parse::<usize>().unwrap_or(0);
    let (_, id, _, _) = SECTIONS
        .iter()
        .find(|x| x.0 == kind)
        .ok_or("Unknown publication category")?;
    let (path, _) = nav(&index, id).ok_or("Category unavailable in this language")?;
    let suffix = if start > 0 {
        format!("?start={start}")
    } else {
        String::new()
    };
    let s = if kind == "books" && start == 0 {
        index
    } else {
        cached(&format!("https://www.jw.org{path}{suffix}"), fresh)?
    };
    let mut result = vec![];
    let mut seen = HashSet::new();
    for block in s.split("class=\"synopsis ").skip(1) {
        let Some(link) = block
            .split("data-jsonurl=\"")
            .skip(1)
            .filter_map(|s| s.split('"').next())
            .find(|s| s.contains("JWPUB"))
        else {
            continue;
        };
        let params = link.replace("&amp;", "&");
        let field = |k: &str| params.split(['?', '&']).find_map(|s| s.strip_prefix(k));
        let Some(code) = field("pub=") else { continue };
        if !valid(code)
            || match kind {
                "watch" => !matches!(code, "w" | "wp"),
                "awake" => code != "g",
                _ => false,
            }
        {
            continue;
        }
        let issue = field("issue=").unwrap_or("");
        let symbol = if issue.is_empty() || issue == "0" {
            code.to_string()
        } else {
            format!("{code}-{issue}")
        };
        if !seen.insert(symbol.clone()) {
            continue;
        }
        let title =
            clean(between(block, "class=\"onPageTitle hideObj\">", "</div>").unwrap_or(code));
        let img = between(block, "data-img-size-xs='", "'")
            .or_else(|| between(block, "data-src=\"", "\""))
            .unwrap_or("")
            .to_string();
        let mut card = Card::new(title, img, Target::Edition(symbol));
        card.lang = lang.into();
        card.detail = language(lang).into();
        result.push(card)
    }
    if let Some(n) = s
        .split("?start=")
        .skip(1)
        .filter_map(|p| p.split('"').next()?.parse::<usize>().ok())
        .filter(|n| *n > start)
        .min()
    {
        result.push(Card::new(
            "More publications".into(),
            String::new(),
            Target::Group(format!("{kind}:{n}")),
        ))
    }
    Ok(result)
}
pub fn remote(tab: Tab, lang: &str, key: &str, fresh: bool) -> Res<Listing> {
    if !valid(lang) {
        return Err("Check your language code.".into());
    }
    let rows = match tab {
        Tab::Publications if key.is_empty() => {
            categories(lang, &navigation(lang, fresh).unwrap_or_default())
        }
        Tab::Publications => publications(lang, key, fresh)?,
        Tab::Audio => media_catalog(
            lang,
            fresh,
            "Audio",
            if key.is_empty() { "Audio" } else { key },
        )?,
        Tab::Video => mediator(
            lang,
            if key.is_empty() { "VideoOnDemand" } else { key },
            true,
            fresh,
        )?,
        _ => vec![],
    };
    if rows.is_empty() {
        return Err("No downloadable items found for this category and language.".into());
    }
    Ok(Listing {
        rows,
        status: String::new(),
    })
}

fn manifest(path: &Path) -> Option<serde_json::Value> {
    let mut archive = ZipArchive::new(BufReader::new(fs::File::open(path).ok()?)).ok()?;
    let entry = archive.by_name("manifest.json").ok()?;
    serde_json::from_reader(entry.take(1 << 20)).ok()
}
pub fn remember(c: &Card, path: &Path) {
    if let Ok(data) = serde_json::to_vec(c) {
        save(&cache(&format!("video:{}", path.display())), &data)
    }
    if let Ok(data) = serde_json::to_vec(&(&c.title, &c.art, &c.detail)) {
        save(&cache(&path.to_string_lossy()), &data)
    }
}
pub fn local_card(path: PathBuf, item: Option<&super::Item>) -> Option<Card> {
    let size = fs::metadata(&path).ok()?.len();
    let name = path.file_stem()?.to_string_lossy().to_string();
    let book = path.extension()?.eq_ignore_ascii_case("jwpub");
    let mut c = Card::new(
        name.clone(),
        String::new(),
        if book {
            Target::Local(path.clone())
        } else {
            Target::Play(path.clone())
        },
    );
    c.size = size;
    if !book {
        if let Ok(data) = fs::read(cache(&path.to_string_lossy())) {
            if let Ok((title, art, detail)) =
                serde_json::from_slice::<(String, String, String)>(&data)
            {
                c.title = title;
                c.detail = detail;
                if cache(&art).exists() {
                    c.art = art
                }
            }
        }
        c.section = match path.extension()?.to_str()? {
            "mp3" | "wav" | "flac" | "m4a" => "Audio",
            "mp4" | "webm" | "mkv" => "Video",
            _ => "Media",
        }
        .into();
        return Some(c);
    }
    let m = manifest(&path).unwrap_or_default();
    let p = &m["publication"];
    let lang = m["name"]
        .as_str()
        .and_then(|n| n.split(['_', '.']).nth(1))
        .unwrap_or("");
    c.lang = lang.into();
    if let Some(name) = m["name"].as_str() {
        let mut parts = name.trim_end_matches(".jwpub").split('_');
        let sym = parts.next().unwrap_or("");
        let issue = parts.nth(1).unwrap_or("");
        if valid(sym) {
            c.symbol = if issue.len() == 6 && issue.bytes().all(|b| b.is_ascii_digit()) {
                format!("{sym}-{issue}")
            } else {
                sym.into()
            };
        }
    }
    c.title = p["title"]
        .as_str()
        .or_else(|| item.map(|i| i.title.as_str()))
        .unwrap_or(&name)
        .to_string();
    c.detail = [
        p["year"].as_u64().filter(|y| *y > 0).map(|y| y.to_string()),
        (!lang.is_empty()).then(|| language(lang).to_owned()),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    c.section = if item.is_some_and(|i| i.bible) {
        "Bibles"
    } else {
        match p["publicationType"].as_str().unwrap_or("") {
            "Bible" => "Bibles",
            "Brochure" | "Booklet" => "Brochures and Booklets",
            "Watchtower" | "The Watchtower" => "The Watchtower",
            "Awake!" | "Awake" => "Awake!",
            "Meeting Workbook" | "Workbook" => "Meeting Workbooks",
            "Tract" => "Tracts and Invitations",
            "Book" => "Books",
            "" => "Publications",
            s => s,
        }
    }
    .into();
    Some(c)
}
pub fn local(
    items: Vec<super::Item>,
    media: Vec<PathBuf>,
    tab: Tab,
    lang: String,
    sorted: bool,
) -> Res<Listing> {
    let mut list = Listing::default();
    let folder = dir().join("publications");
    if tab == Tab::Updates {
        let (codes, failed) = super::updates(lang.clone())?;
        for code in codes {
            if let Some(mut c) = local_card(folder.join(format!("{code}_{lang}.jwpub")), None) {
                c.target = Target::Update(code);
                c.section.clear();
                list.rows.push(c)
            }
        }
        list.status = if failed > 0 {
            format!("{failed} publication checks unavailable. Try again when online.")
        } else if list.rows.is_empty() {
            format!(
                "No pending updates for managed {} publications.",
                language(&lang)
            )
        } else {
            "Select a publication to update it.".into()
        };
    } else {
        let mut files = HashSet::new();
        for path in [folder, dir().join("media"), super::media_dir()] {
            for entry in fs::read_dir(path).into_iter().flatten().flatten() {
                if entry.path().is_file()
                    && !entry
                        .path()
                        .extension()
                        .is_some_and(|x| x.eq_ignore_ascii_case("vtt"))
                {
                    files.insert(entry.path());
                }
            }
        }
        files.extend(items.iter().map(|i| i.path.clone()));
        files.extend(media);
        for path in files {
            let item = items.iter().find(|i| i.path == path);
            if let Some(c) = local_card(path, item) {
                list.rows.push(c)
            }
        }
        if list.rows.is_empty() {
            list.status = "Open a JWPUB or download an item to read or play it offline.".into()
        }
    }
    list.rows.sort_by(|a, b| {
        a.section.cmp(&b.section).then_with(|| {
            if sorted {
                b.size.cmp(&a.size)
            } else {
                a.title.cmp(&b.title)
            }
        })
    });
    Ok(list)
}
pub fn artwork(card: Card, wide: bool) -> Option<Handle> {
    decode_art(card, wide, None)
}
pub fn shelf_artwork(card: Card, banner: bool) -> Option<Handle> {
    decode_art(card, banner, Some(90))
}
fn decode_art(card: Card, wide: bool, shelf_height: Option<u32>) -> Option<Handle> {
    if card.art.is_empty() {
        if let Target::Local(p) = card.target {
            if card.section == "Bibles" || card.size > 24 << 20 {
                return None;
            }
            let mut book = openjwl_jwpub::reader::Book::open(&p).ok()?;
            let images = book.illustrations();
            let (_, name) = images
                .iter()
                .find(|(_, s)| s.contains("_sqr."))
                .or_else(|| images.first())?;
            let side = shelf_height.unwrap_or(160);
            return super::library::photo(&mut book, name, side, side);
        }
        return None;
    }
    let path = cache(&card.art);
    let bytes = fs::read(&path)
        .ok()
        .or_else(|| read_url(&card.art, 3 << 20).ok())?;
    let mut reader = ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(3000);
    limits.max_image_height = Some(3000);
    limits.max_alloc = Some(24 << 20);
    reader.limits(limits);
    let pic = reader.decode().ok()?;
    if !path.exists() {
        save(&path, &bytes)
    }
    let (w, h) = if let Some(h) = shelf_height {
        (if wide { h * 18 / 5 } else { h }, h)
    } else if wide && matches!(card.source.as_str(), "LatestVideos" | "LatestAudioVideo") {
        (320, 180)
    } else if wide {
        (576, 160)
    } else {
        (160, 160)
    };
    let mut img = pic
        .resize_to_fill(w, h, image::imageops::FilterType::Triangle)
        .into_rgba8();
    if wide && shelf_height.is_some() {
        // Bake the black title gradient into each banner once on the worker.
        for (x, _, pixel) in img.enumerate_pixels_mut() {
            let light = 0.93 * (x as f32 / (0.82 * w as f32)).min(1.);
            for channel in &mut pixel.0[..3] {
                *channel = (*channel as f32 * light).round() as u8;
            }
        }
    }
    Some(Handle::from_rgba(img.width(), img.height(), img.into_raw()))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn symbols_and_names() {
        assert!(valid("w-202610"));
        assert!(!valid("../bad"));
        assert!(!valid_name("../test.mp3"));
        assert_eq!(categories("O", "")[0].title, "Boeken");
    }
    #[test]
    #[ignore = "live JW.org catalog"]
    fn live_library() {
        for lang in ["O", "E"] {
            for (tab, key) in [
                (Tab::Audio, ""),
                (Tab::Video, ""),
                (Tab::Audio, "AudioOriginalSongs"),
                (Tab::Video, "ChildrenSongs"),
                (Tab::Publications, "books"),
            ] {
                let l = remote(tab, lang, key, true).unwrap();
                let c = &l.rows[0];
                println!("{lang} {key} {} {} {}", l.rows.len(), c.title, c.art);
                assert!(l.rows.len() > 2);
            }
        }
    }

    #[test]
    #[ignore = "live JW.org publication sections"]
    fn dutch_sections() {
        let mut failed = vec![];
        for (key, _, _, _) in SECTIONS {
            match publications("O", key, false) {
                Ok(rows) if !rows.is_empty() => println!("{key} {} {}", rows.len(), rows[0].title),
                other => {
                    println!("{key} {:?}", other.err());
                    failed.push(key)
                }
            }
        }
        assert!(failed.is_empty(), "{failed:?}");
    }
}

impl Card {
    pub fn code(&self) -> &str {
        match &self.target {
            Target::Edition(k) | Target::Update(k) => k,
            _ => &self.symbol,
        }
    }
    pub fn link(&self) -> String {
        if self.link.starts_with("https://www.jw.org/") {
            return self.link.clone();
        }
        let base = format!("https://www.jw.org/finder?wtlocale={}", self.lang);
        if !self.media_key.is_empty() {
            return format!("{base}&lank={}", self.media_key);
        }
        if !self.code().is_empty() {
            return format!("{base}&{}", query(self.code()));
        }
        if let Target::Recording { url, .. } = &self.target {
            return url.clone();
        }
        String::new()
    }
}
fn query(code: &str) -> String {
    if let Some((sym, issue)) = code.rsplit_once('-') {
        if issue.len() == 6 && issue.bytes().all(|b| b.is_ascii_digit()) {
            return format!("pub={sym}&issue={issue}");
        }
    }
    format!("pub={code}")
}
#[derive(Deserialize, Clone)]
pub struct Language {
    #[serde(rename = "langcode")]
    pub code: String,
    pub name: serde_json::Value,
    #[serde(rename = "vernacularName")]
    pub native: String,
}
impl Language {
    pub fn title(&self) -> &str {
        self.name.as_str().unwrap_or(&self.native)
    }
}
pub fn languages(card: Option<Card>) -> Res<Vec<Language>> {
    #[derive(Deserialize)]
    struct All {
        languages: Vec<Language>,
    }
    let json = cached("https://www.jw.org/en/languages/", false)?;
    let mut list = serde_json::from_str::<All>(&json)
        .map_err(|e| e.to_string())?
        .languages;
    let mut seen = HashSet::new();
    list.retain(|l| valid(&l.code) && l.name.is_string() && seen.insert(l.code.clone()));
    if let Some(c) = card {
        let available: HashSet<String> = if !c.media_key.is_empty() {
            let url = item_url(&c.lang, &c.media_key);
            #[derive(Deserialize)]
            struct Media {
                #[serde(rename = "languageAgnosticNaturalKey")]
                key: String,
                #[serde(default, rename = "availableLanguages")]
                langs: Vec<String>,
            }
            #[derive(Deserialize)]
            struct Cat {
                media: Vec<Media>,
            }
            serde_json::from_str::<Cat>(&cached(&url, false)?)
                .map_err(|e| e.to_string())?
                .media
                .into_iter()
                .find(|m| m.key == c.media_key)
                .ok_or("Video unavailable")?
                .langs
                .into_iter()
                .collect()
        } else {
            let url=format!("https://b.jw-cdn.org/apis/pub-media/GETPUBMEDIALINKS?output=json&{}&fileformat=JWPUB&alllangs=1&langwritten=E",query(c.code()));
            #[derive(Deserialize)]
            struct Data {
                languages: HashMap<String, serde::de::IgnoredAny>,
            }
            serde_json::from_str::<Data>(&cached(&url, false)?)
                .map_err(|e| e.to_string())?
                .languages
                .into_keys()
                .collect()
        };
        list.retain(|l| available.contains(&l.code))
    }
    list.sort_by(|a, b| a.title().cmp(b.title()));
    if list.is_empty() {
        return Err("No languages available for this item.".into());
    }
    Ok(list)
}
pub fn plain_title(block: &str) -> String {
    let mut in_tag = false;
    clean(
        &block
            .chars()
            .filter(|c| match c {
                '<' => {
                    in_tag = true;
                    false
                }
                '>' => {
                    in_tag = false;
                    false
                }
                _ => !in_tag,
            })
            .collect::<String>(),
    )
}
pub fn releases(lang: &str, fresh: bool) -> Res<(Vec<Card>, Option<(String, String)>)> {
    if !valid(lang) {
        return Err("Invalid language".into());
    }
    if let Ok(cards) = whats_new::publications(lang, fresh) {
        return Ok((cards, None));
    }
    // Keep the website fallback for unmapped languages or a failed first download.
    let page = cached(
        &format!("https://www.jw.org/finder?wtlocale={lang}&docid=1011267"),
        fresh,
    )?;
    let news = None;
    let mut cards = vec![];
    let mut seen = HashSet::new();
    for b in page.split("class=\"synopsis ").skip(1) {
        let class = b.split('"').next().unwrap_or("");
        if !class.contains("pub-") || !class.contains("borderDotted") {
            continue;
        }
        let Some(path) =
            between(b, "href=\"", "\"").filter(|p| p.starts_with('/') && !p.starts_with("//"))
        else {
            continue;
        };
        let link = format!("https://www.jw.org{path}");
        let title = plain_title(between(b, "<h3>", "</h3>").unwrap_or(""));
        if title.is_empty() {
            continue;
        }
        if class.contains(" news ") {
            continue;
        }
        if !class.contains(" publications ") {
            continue;
        }
        let prop = |prefix: &str| {
            class
                .split_whitespace()
                .find_map(|k| k.strip_prefix(prefix))
        };
        let Some(sym) = prop("pub-").filter(|s| valid(s)) else {
            continue;
        };
        let code = if let Some(issue) = prop("iss-") {
            format!("{sym}-{issue}")
        } else {
            sym.into()
        };
        if !seen.insert(code.clone()) {
            if class.contains("PublicationIssue") {
                cards.retain(|c: &Card| c.code() != code);
            } else {
                continue;
            }
        }
        let img = between(b, "data-img-size-xs='", "'").unwrap_or("");
        let mut c = Card::new(title, img.into(), Target::Edition(code));
        c.link = link;
        c.lang = lang.into();
        c.date = clean(between(b, "class=\"meta pubDate\">", "</p>").unwrap_or(""));
        c.section =
            plain_title(between(b, "class=\"contextTitle\">", "</p>").unwrap_or("Publication"));
        if recent(&c.date) {
            cards.push(c);
        }
    }
    cards.sort_by(|a, b| b.date.cmp(&a.date));
    Ok((cards, news))
}
pub fn toolbox(lang: &str, fresh: bool) -> Res<Vec<Card>> {
    let mut list = mediator(lang, "VODMinistryTools", true, fresh).unwrap_or_default();
    list.retain(|c| matches!(c.target, Target::Recording { .. }));
    list.truncate(5);
    for group in ["brochures", "tracts"] {
        if let Ok(rows) = publications(lang, group, fresh) {
            list.extend(rows.into_iter().filter(|c| {
                matches!(c.code(), "lffi" | "ll" | "jl" | "fg" | "lmd" | "wfg")
                    || c.code().starts_with("t-")
            }))
        }
    }
    if list.is_empty() {
        return Err("Teaching tools unavailable in this language.".into());
    }
    Ok(list)
}
#[cfg(test)]
mod feeds_test {
    use super::*;
    #[test]
    fn symbols() {
        assert_eq!(query("w-202702"), "pub=w&issue=202702");
        assert_eq!(query("s-478"), "pub=s-478");
    }
    #[test]
    #[ignore = "JW.org live catalogs"]
    fn live_home() {
        let langs = languages(None).unwrap();
        assert!(langs.len() > 1000);
        assert!(langs
            .iter()
            .any(|l| l.code == "O" && l.native == "Nederlands"));
        for lang in ["E", "O"] {
            let (p, n) = releases(lang, true).unwrap();
            let _ = n;
            assert!(!p.is_empty());
            let v = mediator(lang, "LatestVideos", true, true).unwrap();
            assert!(v.iter().any(|c| c.track().is_some()));
            let t = toolbox(lang, false).unwrap();
            println!(
                "{lang}: {} publications, {} videos, {} tools",
                p.len(),
                v.len(),
                t.len()
            );
            assert!(t.iter().any(|c| c.code().starts_with("t-")));
            let c = v.iter().find(|c| c.track().is_some()).unwrap();
            assert!(languages(Some(c.clone()))
                .unwrap()
                .iter()
                .any(|l| l.code == lang));
            assert_eq!(translate(c).unwrap().media_key, c.media_key);
        }
    }
}

fn recent(date: &str) -> bool {
    chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .is_ok_and(|d| (0..=45).contains(&(chrono::Utc::now().date_naive() - d).num_days()))
}
pub fn latest_media(lang: &str, fresh: bool) -> Res<Vec<Card>> {
    media_catalog(lang, fresh, "LatestAudioVideo", "LatestAudioVideo")
}
fn media_catalog(lang: &str, fresh: bool, root: &str, key: &str) -> Res<Vec<Card>> {
    if !valid(lang) {
        return Err("Invalid language".into());
    }
    let url = format!("https://app.jw-cdn.org/catalogs/media/{lang}.json.gz");
    let path = cache(&url);
    let load = |reader: &mut dyn Read| {
        let mut decoder = flate2::read::GzDecoder::new(reader).take(96 << 20);
        let rows = whats_new::category(BufReader::new(&mut decoder), lang, root, key)
            .map_err(|e| e.to_string())?;
        if decoder.limit() == 0 {
            return Err("Media catalog too large".to_owned());
        }
        Ok(rows)
    };
    if fresh
        || !path
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|d| d.as_secs() < 21600)
    {
        if let Ok(bytes) = read_url(&url, 16 << 20) {
            if let Ok(cards) = load(&mut bytes.as_slice()) {
                save(&path, &bytes);
                return Ok(cards);
            }
        }
    }
    if let Ok(mut file) = fs::File::open(path) {
        if let Ok(rows) = load(&mut file) {
            return Ok(rows);
        }
    }
    mediator(
        lang,
        if root == "LatestAudioVideo" {
            "LatestVideos"
        } else {
            key
        },
        root != "Audio",
        fresh,
    )
}
pub fn alert(lang: &str) -> Option<(String, String)> {
    if super::offline() {
        return None;
    }
    let get = |url: &str| ureq::get(url).timeout(Duration::from_secs(8));
    let url = format!("https://app.jw-cdn.org/apis/alerts/list?type=news&lang={lang}");
    let response = match get(&url).call() {
        Ok(r) => r,
        Err(ureq::Error::Status(401, _)) => {
            let token = get("https://app.jw-cdn.org/tokens/jwl-public.jwt")
                .call()
                .ok()?
                .into_string()
                .ok()?;
            get(&url)
                .set("Authorization", &format!("Bearer {}", token.trim()))
                .call()
                .ok()?
        }
        _ => return None,
    };
    let data: serde_json::Value = response.into_json().ok()?;
    let item = data["alerts"].as_array()?.first()?;
    let title = plain_title(item["title"].as_str()?);
    let body = item["body"].as_str()?;
    if title.is_empty()
        || item["type"] != "news"
        || (lang == "E" && !title.to_uppercase().contains("BREAKING NEWS"))
    {
        return None;
    }
    Some((title, plain_title(body)))
}
pub fn qualities(card: &Card) -> Res<Vec<Card>> {
    #[derive(Deserialize)]
    struct Items {
        media: Vec<Recording>,
    }
    let data: Items = serde_json::from_str(&cached(&item_url(&card.lang, &card.media_key), false)?)
        .map_err(|e| e.to_string())?;
    let mut out = vec![];
    for mut m in data.media {
        for f in std::mem::take(&mut m.files) {
            let mut copy = m.clone();
            copy.files.push(f);
            out.extend(recordings(
                vec![copy],
                &card.lang,
                &card.source,
                !card.media_key.ends_with("_AUDIO"),
            ))
        }
    }
    if out.is_empty() {
        return Err("No media files available.".into());
    }
    Ok(out)
}
pub fn captions(c: &Card, p: &Path) {
    if c.caption.is_empty() {
        return;
    }
    let path = p.with_extension("vtt");
    if !path.exists() {
        if let Ok(bytes) = read_url(&c.caption, 2 << 20) {
            save(&path, &bytes)
        }
    }
}
pub fn stored(p: &Path) -> Option<Card> {
    serde_json::from_slice(&fs::read(cache(&format!("video:{}", p.display()))).ok()?).ok()
}

pub fn catalog_date(lang: &str) -> String {
    fs::metadata(cache(&format!(
        "https://app.jw-cdn.org/catalogs/media/{lang}.json.gz"
    )))
    .and_then(|m| m.modified())
    .map(|t| {
        chrono::DateTime::<chrono::Local>::from(t)
            .format("%d %B %Y · %H:%M")
            .to_string()
    })
    .unwrap_or_else(|_| "Not downloaded".into())
}
#[cfg(test)]
mod recent_tests {
    use super::*;
    #[test]
    fn cutoff() {
        let today = chrono::Utc::now().date_naive();
        for n in [-1, 0, 45, 46] {
            assert_eq!(
                recent(&(today - chrono::Duration::days(n)).to_string()),
                (0..=45).contains(&n)
            )
        }
    }
    #[test]
    #[ignore = "live catalog"]
    fn ordered() {
        let v = latest_media("E", true).unwrap();
        assert!(!v.is_empty());
        assert!(v.windows(2).all(|p| p[0].date >= p[1].date));
        assert!(v.iter().all(|c| c.source == "LatestAudioVideo"));
        assert!(!qualities(&v[0]).unwrap().is_empty())
    }
}

pub fn document_code(lang: &str, id: i64) -> Option<String> {
    fs::read_to_string(cache(&format!("reference:{lang}:{id}")))
        .ok()
        .filter(|s| valid(s))
        .or_else(|| whats_new::document_code(lang, id))
}
pub fn remember_document(lang: &str, id: i64, code: &str) {
    if valid(code) {
        save(&cache(&format!("reference:{lang}:{id}")), code.as_bytes())
    }
}
#[test]
#[ignore = "uses the official Dutch catalog and article"]
fn dutch_sources() {
    assert!(matches!(
        crate::reference::resolve(
            &crate::reference::Link::Document(2024441, "O".into()),
            "E",
            None
        )
        .unwrap(),
        crate::reference::ResultLink::Article(_)
    ));
    assert!(!publications("O", "guides", false).unwrap().is_empty());
    let days = publications("O", "ConvReleases", false).unwrap();
    assert!(!days.is_empty());
    let Target::Group(key) = &days[0].target else {
        panic!()
    };
    let items = publications("O", key, false).unwrap();
    assert!(translate(&items[0]).is_ok());
    let audio = remote(Tab::Audio, "O", "AudioOriginalSongs", false).unwrap();
    assert!(translate(&audio.rows[0]).is_ok());
}
