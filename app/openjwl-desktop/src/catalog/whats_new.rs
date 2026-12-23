//! Home feed selection. Catalog data is independent of installed publications.
use super::*;
use openjwl_jwpub::scratch::ScratchDir;
use rusqlite::{Connection, OpenFlags};
use std::io::{self, BufRead};

const ROOT: &str = "https://app.jw-cdn.org/catalogs/publications/v5";
const MEDIA: &str = "LatestAudioVideo";
type Error = Box<dyn std::error::Error>;

fn language_id(code: &str) -> Option<i32> {
    Some(match code {
        "E" => 0,
        "S" => 1,
        "G" => 2,
        "F" => 3,
        "I" => 4,
        "P" => 5,
        "O" => 6,
        "J" => 7,
        "IN" => 99,
        _ => return None,
    })
}

pub(super) fn publications(lang: &str, fresh: bool) -> Result<Vec<Card>, Error> {
    let id = language_id(lang).ok_or("Unknown catalog language")?;
    let base = dir().join("catalog");
    let db = base.join("publications-v5.db");
    let version = db.with_extension("version");
    let _guard = CATALOG_LOCK
        .lock()
        .map_err(|_| "Catalog refresh interrupted")?;
    if !super::super::offline() {
        if let Ok(manifest) = cached(&format!("{ROOT}/manifest.json"), fresh) {
            let json: serde_json::Value = serde_json::from_str(&manifest).unwrap_or_default();
            if let Some(tag) = json["current"].as_str().filter(|s| valid(s)) {
                if !db.is_file() || fs::read_to_string(&version).ok().as_deref() != Some(tag) {
                    if let Ok(rows) = refresh(&base, &db, tag, lang, id) {
                        save(&version, tag.as_bytes());
                        return Ok(rows);
                    }
                }
            }
        }
    }
    query(&db, lang, id)
}

static CATALOG_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn refresh(base: &Path, db: &Path, tag: &str, lang: &str, id: i32) -> Result<Vec<Card>, Error> {
    fs::create_dir_all(base)?;
    let tmp = ScratchDir::in_base(base, "publication-feed")?;
    let download = tmp.path().join("download");
    let response = ureq::get(&format!("{ROOT}/{tag}/catalog.db.zip"))
        .timeout(Duration::from_secs(120))
        .call()?;
    const MAX: u64 = 128 << 20;
    if io::copy(
        &mut response.into_reader().take(MAX + 1),
        &mut fs::File::create(&download)?,
    )? > MAX
    {
        return Err("Publication catalog too large".into());
    }
    let mut archive = ZipArchive::new(fs::File::open(download)?)?;
    let mut member = archive.by_name("catalog.db")?;
    let path = tmp.path().join("catalog.db");
    let size = member.size();
    if size > 512 << 20
        || io::copy(
            &mut member.by_ref().take(size + 1),
            &mut fs::File::create(&path)?,
        )? != size
    {
        return Err("Invalid publication catalog".into());
    }
    let rows = query(&path, lang, id)?;
    fs::rename(path, db)?;
    Ok(rows)
}

fn query(path: &Path, lang: &str, id: i32) -> Result<Vec<Card>, Error> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    select(&db, lang, id)
}

fn select(db: &Connection, lang: &str, id: i32) -> Result<Vec<Card>, Error> {
    let mut stmt = db.prepare(
        "
    SELECT p.KeySymbol, p.IssueTagNumber, coalesce(nullif(p.IssueTitle,''),p.Title),
           p.Title, a.CatalogedOn, a.Size,
           (SELECT i.NameFragment FROM PublicationAssetImageMap m
            JOIN ImageAsset i ON i.Id=m.ImageAssetId
            WHERE m.PublicationAssetId=a.Id
            ORDER BY (i.Width=i.Height) DESC, abs(i.Width-270) LIMIT 1)
    FROM PublicationAsset a JOIN Publication p ON p.Id=a.PublicationId
    WHERE a.MepsLanguageId=?1 AND a.GenerallyAvailableDate IS NULL
      AND a.CatalogedOn >= date('now','-45 days')
      AND (p.PublicationTypeId != 31 OR p.Year >= strftime('%Y','now')-1)
      AND (p.PublicationTypeId NOT IN (7,13,14,30) OR p.IssueTagNumber != 0
           OR p.Year >= cast(strftime('%Y','now') as integer))
      AND NOT EXISTS (SELECT 1 FROM PublicationAttributeMap m
          JOIN PublicationAttribute attr ON attr.Id=m.PublicationAttributeId
          WHERE m.PublicationId=p.Id AND (attr.Name='Archive' OR
          (attr.Name IN ('Yearbook','Kingdom News','Examining the Scriptures')
          AND p.Year < strftime('%Y','now')-1)))
    ORDER BY a.CatalogedOn DESC,p.Title",
    )?;
    let mut rows = stmt.query([id])?;
    let mut cards = Vec::new();
    let mut seen = HashSet::new();
    while let Some(row) = rows.next()? {
        let symbol: String = row.get(0)?;
        let issue: i64 = row.get(1)?;
        let code = if issue >= 10000000 {
            format!("{symbol}-{}", issue / 100)
        } else {
            symbol
        };
        if !valid(&code) || !seen.insert(code.clone()) {
            continue;
        }
        let art = row
            .get::<_, Option<String>>(6)?
            .filter(|s| s.starts_with("images/"))
            .map(|s| format!("https://app.jw-cdn.org/catalogs/publications/{s}"))
            .unwrap_or_default();
        let mut card = Card::new(row.get(2)?, art, Target::Edition(code));
        card.section = if issue > 0 {
            row.get(3)?
        } else {
            "Publication".into()
        };
        card.lang = lang.into();
        card.date = row.get::<_, String>(4)?.chars().take(10).collect();
        card.size = row.get(5)?;
        cards.push(card);
    }
    Ok(cards)
}

#[cfg(test)]
fn media<R: BufRead>(reader: R, lang: &str) -> Result<Vec<Card>, Error> {
    category(reader, lang, MEDIA, MEDIA)
}
pub(super) fn category<R: BufRead>(
    reader: R,
    lang: &str,
    root: &str,
    group: &str,
) -> Result<Vec<Card>, Error> {
    let mut keys = HashMap::new();
    let mut found = false;
    let mut cards = Vec::new();
    for line in reader.lines() {
        let line = line?;
        if !found {
            if !line.contains(root) {
                continue;
            }
            let item: serde_json::Value = serde_json::from_str(&line)?;
            if item["type"] != "category" || item["o"]["key"] != root {
                continue;
            }
            let node = &item["o"];
            let node = if root == group {
                node
            } else {
                node["subcategories"]
                    .as_array()
                    .and_then(|v| v.iter().find(|c| c["key"] == group))
                    .ok_or("Category not found")?
            };
            if let Some(children) = node["subcategories"].as_array().filter(|v| !v.is_empty()) {
                let mut groups = Vec::new();
                for child in children {
                    let Some(key) = child["key"].as_str().filter(|k| valid(k)) else {
                        continue;
                    };
                    let images =
                        serde_json::from_value(child["images"].clone()).unwrap_or_default();
                    groups.push(Card::new(
                        child["name"].as_str().unwrap_or(key).into(),
                        art(&images, root != "Audio"),
                        Target::Group(key.into()),
                    ));
                }
                if root == "ConvReleases" {
                    groups.sort_by_key(|c| match &c.target {
                        Target::Group(k) => k.clone(),
                        _ => String::new(),
                    });
                }
                return Ok(groups);
            }
            let list = node["media"].as_array().ok_or("Missing media list")?;
            for (index, value) in list.iter().enumerate() {
                if let Some(key) = value.as_str() {
                    keys.entry(key.to_string()).or_insert(index);
                }
            }
            found = true;
            continue;
        }
        if keys.is_empty() {
            break;
        }
        if !line.contains("media-item") {
            continue;
        }
        #[derive(Deserialize)]
        struct MediaKey<'a> {
            #[serde(rename = "naturalKey")]
            key: &'a str,
        }
        #[derive(Deserialize)]
        struct Entry<'a> {
            #[serde(borrow)]
            o: MediaKey<'a>,
        }
        let Ok(entry) = serde_json::from_str::<Entry>(&line) else {
            continue;
        };
        let Some(index) = keys.remove(entry.o.key) else {
            continue;
        };
        let item: serde_json::Value = serde_json::from_str(&line)?;
        let o = &item["o"];
        let key = o["languageAgnosticNaturalKey"]
            .as_str()
            .ok_or("Missing recording key")?;
        if !valid(key) || !(key.ends_with("_VIDEO") || key.ends_with("_AUDIO")) {
            continue;
        }
        let stamp = o["firstPublished"].as_str().unwrap_or_default();
        let images = serde_json::from_value(o["images"].clone()).unwrap_or_default();
        let mut c = Card::new(
            o["title"].as_str().unwrap_or_default().into(),
            art(&images, root != "Audio"),
            Target::Play(PathBuf::new()),
        );
        c.lang = lang.into();
        c.source = group.into();
        c.media_key = key.into();
        c.date = stamp.chars().take(10).collect();
        let secs = o["duration"].as_f64().unwrap_or_default() as u64;
        c.detail = format!("{}:{:02}", secs / 60, secs % 60);
        cards.push((chrono::DateTime::parse_from_rfc3339(stamp).ok(), index, c));
    }
    if !found || (cards.is_empty() && !keys.is_empty()) {
        return Err("Missing latest media category or items".into());
    }
    if root == MEDIA {
        cards.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    } else {
        cards.sort_by_key(|c| c.1);
    }
    Ok(cards.into_iter().map(|(_, _, c)| c).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_curated_media_in_release_order() {
        let data = br#"{"type":"category","o":{"key":"LatestAudioVideo","media":["a","v","v"]}}
{"type":"media-item","o":{"naturalKey":"x","languageAgnosticNaturalKey":"x_VIDEO","firstPublished":"2026-01-03T00:00:00Z"}}
{"type":"media-item","o":{"naturalKey":"a","languageAgnosticNaturalKey":"a_AUDIO","firstPublished":"2020-01-01T04:00:00Z"}}
{"type":"media-item","o":{"naturalKey":"v","languageAgnosticNaturalKey":"v_VIDEO","firstPublished":"2020-01-01T05:00:00Z"}}
"#;
        let v = media(&data[..], "E").unwrap();
        assert_eq!(
            v.iter().map(|c| c.media_key.as_str()).collect::<Vec<_>>(),
            ["v_VIDEO", "a_AUDIO"]
        );
        assert!(media(&b"{}"[..], "E").is_err());
    }

    #[test]
    fn publication_window_language_and_attributes() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("
        CREATE TABLE Publication(Id,KeySymbol,IssueTagNumber,Title,IssueTitle,PublicationTypeId,Year INTEGER);
        CREATE TABLE PublicationAsset(Id,PublicationId,MepsLanguageId,CatalogedOn,GenerallyAvailableDate,Size);
        CREATE TABLE PublicationAttributeMap(PublicationId,PublicationAttributeId);
        CREATE TABLE PublicationAttribute(Id,Name);
        CREATE TABLE PublicationAssetImageMap(PublicationAssetId,ImageAssetId);
        CREATE TABLE ImageAsset(Id,NameFragment,Width,Height);
        INSERT INTO Publication VALUES(1,'w',20270300,'Study','March',14,2027),(2,'book',0,'Book',NULL,2,2026);
        INSERT INTO PublicationAsset VALUES (1,1,0,date('now','-45 days'),NULL,4),
            (2,2,0,date('now','-46 days'),NULL,1),(3,2,6,date('now'),NULL,1),
            (4,2,0,date('now'),date('now'),1);
        ").unwrap();
        let rows = select(&db, "E", 0).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].code(), "w-202703");
        assert_eq!(rows[0].title, "March");
        assert_eq!(select(&db, "O", 6).unwrap()[0].code(), "book");
        db.execute_batch("INSERT INTO PublicationAttribute VALUES(1,'Archive'); INSERT INTO PublicationAttributeMap VALUES(1,1);").unwrap();
        assert!(select(&db, "E", 0).unwrap().is_empty());
    }

    #[test]
    #[ignore = "run separately after live_whats_new has populated the local cache"]
    fn offline_whats_new() {
        let old = crate::OFFLINE.swap(true, std::sync::atomic::Ordering::Relaxed);
        let rows = ["E", "O"].map(|lang| (publications(lang, false), latest_media(lang, false)));
        crate::OFFLINE.store(old, std::sync::atomic::Ordering::Relaxed);
        for (books, media) in rows {
            assert!(!books.unwrap().is_empty());
            let items = media.unwrap();
            assert!(!items.is_empty() && items.iter().all(|c| c.source == MEDIA));
        }
    }

    #[test]
    #[ignore = "live publication and media catalogs"]
    fn live_whats_new() {
        for lang in ["E", "O"] {
            let pubs = publications(lang, true).unwrap();
            let items = latest_media(lang, true).unwrap();
            println!(
                "{lang} publications {:?}, media {:?}",
                pubs.iter().map(Card::code).collect::<Vec<_>>(),
                items.iter().map(|c| &c.media_key).collect::<Vec<_>>()
            );
            assert!(!pubs.is_empty() && !items.is_empty());
            assert!(artwork(pubs[0].clone(), false).is_some());
            assert!(items.iter().all(|c| c.source == MEDIA));
            for suffix in ["_VIDEO", "_AUDIO"] {
                if let Some(item) = items.iter().find(|c| c.media_key.ends_with(suffix)) {
                    let files = qualities(item).unwrap();
                    assert!(files[0]
                        .track()
                        .unwrap()
                        .name
                        .ends_with(if suffix == "_VIDEO" { ".mp4" } else { ".mp3" }));
                }
            }
        }
    }
}

pub(super) fn document_code(lang: &str, doc: i64) -> Option<String> {
    let db = Connection::open_with_flags(
        dir().join("catalog/publications-v5.db"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .ok()?;
    let (symbol, issue): (String, i64) = db
        .query_row(
            "SELECT p.KeySymbol,p.IssueTagNumber FROM PublicationDocument d
 JOIN Publication p ON p.Id=d.PublicationId WHERE d.DocumentId=? AND p.MepsLanguageId=?
 ORDER BY p.IssueTagNumber DESC LIMIT 1",
            (doc, language_id(lang)?),
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok()?;
    if !valid(&symbol) {
        return None;
    }
    Some(if issue >= 10000000 {
        format!("{symbol}-{}", issue / 100)
    } else {
        symbol
    })
}

pub(super) fn guides(lang: &str) -> Result<Vec<Card>, Error> {
    let db = Connection::open_with_flags(
        dir().join("catalog/publications-v5.db"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?;
    let mut stmt=db.prepare("SELECT Title,KeySymbol FROM Publication WHERE MepsLanguageId=? AND PublicationTypeId=17 ORDER BY Title")?;
    let rows = stmt.query_map([language_id(lang).ok_or("Unknown language")?], |r| {
        let mut c = Card::new(r.get(0)?, String::new(), Target::Edition(r.get(1)?));
        c.lang = lang.into();
        Ok(c)
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[test]
fn audio_uses_category_order() {
    let data=br#"{"type":"category","o":{"key":"Audio","subcategories":[{"key":"Songs","name":"Songs","media":["a","b"]}]}}
{"type":"media-item","o":{"naturalKey":"b","languageAgnosticNaturalKey":"second_AUDIO","firstPublished":"2026-01-02T00:00:00Z"}}
{"type":"media-item","o":{"naturalKey":"a","languageAgnosticNaturalKey":"first_AUDIO","firstPublished":"2026-01-01T00:00:00Z"}}"#;
    let rows = category(&data[..], "E", "Audio", "Songs").unwrap();
    assert_eq!(rows[0].media_key, "first_AUDIO");
    assert_eq!(rows[1].media_key, "second_AUDIO");
}
