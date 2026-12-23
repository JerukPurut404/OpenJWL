//! Schema 16 study exchanges. Only generated names are used on disk.
use super::*;
use rusqlite::{Connection, OpenFlags};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};
use tempfile::TempDir;
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const DB_LIMIT: u64 = 64 << 20;
const TOTAL: u64 = 8 << 30;
const TICKS: f64 = 10_000_000.;
const FORMATS: &[(&str, &str)] = &[
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("png", "image/png"),
    ("mp4", "video/mp4"),
    ("m4v", "video/mp4"),
    ("mov", "video/quicktime"),
    ("webm", "video/webm"),
    ("mkv", "video/x-matroska"),
    ("mp3", "audio/mpeg"),
    ("m4a", "audio/mp4"),
    ("flac", "audio/flac"),
    ("wav", "audio/wav"),
    ("ogg", "audio/ogg"),
    ("opus", "audio/opus"),
];
fn format(path: &Path) -> Result<(&'static str, &'static str)> {
    let ext = path.extension().and_then(|v| v.to_str()).unwrap_or("");
    FORMATS
        .iter()
        .copied()
        .find(|(e, _)| ext.eq_ignore_ascii_case(e))
        .ok_or_else(|| format!("Unsupported media extension {ext}").into())
}
fn stream(input: impl Read, mut out: impl Write, limit: u64) -> Result<(String, u64)> {
    let mut hash = Sha256::new();
    let mut buf = [0; 65536];
    let mut len = 0;
    let mut input = input;
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        len += n as u64;
        if len > limit {
            return Err("File exceeds import limit".into());
        }
        hash.update(&buf[..n]);
        out.write_all(&buf[..n])?;
    }
    Ok((format!("{:x}", hash.finalize()), len))
}
#[derive(Default)]
pub struct Data {
    answers: BTreeMap<String, String>,
    marks: Vec<Mark>,
    tags: BTreeSet<String>,
    lists: BTreeMap<String, Vec<TrackData>>,
}
struct TrackData {
    path: PathBuf,
    label: String,
    clip: player::Clip,
    duration: i64,
    thumb: Option<PathBuf>,
}
impl Data {
    pub fn capture(store: &Store, only: Option<&str>) -> Self {
        let mut data = Self::default();
        if only.is_none() {
            data.answers = store.answers.clone();
            data.marks = store.marks.clone();
            for m in &mut data.marks {
                m.path = m.path.file_name().map(PathBuf::from).unwrap_or_default();
            }
            data.tags = store.saved_tags.clone();
        }
        for (name, items) in &store.lists {
            if only.is_some_and(|s| s != name) {
                continue;
            }
            data.lists.insert(
                name.clone(),
                items
                    .iter()
                    .map(|p| TrackData {
                        path: p.clone(),
                        thumb: store.thumbnails.get(p).cloned(),
                        label: store.track_label(p).into(),
                        clip: store
                            .trims
                            .get(name)
                            .and_then(|m| m.get(p))
                            .copied()
                            .unwrap_or_default(),
                        duration: store.durations.get(p).copied().unwrap_or_default(),
                    })
                    .collect(),
            );
        }
        data
    }
}
pub struct Preview {
    _tmp: TempDir,
    data: Data,
    pub summary: String,
    pub playlist: bool,
}
impl Preview {
    pub fn apply(&self, store: &mut Store) -> Res<Option<String>> {
        self.merge(store).map_err(|e| e.to_string())
    }
    fn merge(&self, store: &mut Store) -> Result<Option<String>> {
        let mut next = store.clone();
        for (k, v) in &self.data.answers {
            next.answers.entry(k.clone()).or_insert_with(|| v.clone());
        }
        let mut id = next
            .marks
            .iter()
            .filter_map(|m| m.standalone)
            .max()
            .unwrap_or(0);
        for original in &self.data.marks {
            let mut m = original.clone();
            if m.standalone.is_none() {
                if let Some(item) = store
                    .items
                    .iter()
                    .find(|item| item.path.file_name() == Some(m.path.as_os_str()))
                {
                    m.path = item.path.clone()
                } else {
                    m.standalone = Some(0)
                }
            }
            if store.marks.iter().any(|v| {
                v.label == m.label
                    && v.title == m.title
                    && v.note == m.note
                    && v.tags == m.tags
                    && v.color == m.color
                    && v.bookmark == m.bookmark
                    && (v.same(&m) || v.standalone.is_some() && m.standalone.is_some())
            }) {
                continue;
            }
            if m.standalone.is_some() || next.marks.iter().any(|v| v.same(&m)) {
                id += 1;
                m.standalone = Some(id);
                m.path.clear();
                m.verse = None;
            }
            next.marks.push(m);
        }
        next.saved_tags.extend(self.data.tags.iter().cloned());
        let mut opened = None;
        for (base, items) in &self.data.lists {
            let mut name = base.clone();
            let mut n = 1;
            while next.lists.contains_key(&name) {
                n += 1;
                name = format!("{base} ({n})");
            }
            let mut paths = Vec::new();
            for item in items {
                let dest = dir().join("imported").join(item.path.file_name().unwrap());
                fs::create_dir_all(dest.parent().unwrap())?;
                if !dest.exists() {
                    fs::hard_link(&item.path, &dest)?;
                }
                if let Some(thumb) = &item.thumb {
                    let preview = dest.with_extension("thumb.jpg");
                    if !preview.exists() {
                        fs::hard_link(thumb, &preview)?;
                    }
                    next.thumbnails.insert(dest.clone(), preview);
                }
                next.labels
                    .entry(dest.clone())
                    .or_insert_with(|| item.label.clone());
                next.durations.insert(dest.clone(), item.duration);
                if item.clip != player::Clip::default() {
                    next.trims
                        .entry(name.clone())
                        .or_default()
                        .insert(dest.clone(), item.clip);
                }
                paths.push(dest);
            }
            next.lists.insert(name.clone(), paths);
            opened = Some(name);
        }
        next.save()?;
        *store = next;
        Ok(opened)
    }
}
pub fn read(path: &Path) -> Res<Arc<Preview>> {
    parse(path).map(Arc::new).map_err(|e| e.to_string())
}
fn parse(path: &Path) -> Result<Preview> {
    fs::create_dir_all(dir())?;
    parse_in(path, &dir())
}
fn parse_in(path: &Path, root: &Path) -> Result<Preview> {
    let tmp = tempfile::tempdir_in(root)?;
    let mut z = ZipArchive::new(File::open(path)?)?;
    if z.len() > 20000 {
        return Err("Too many files".into());
    }
    let meta: serde_json::Value = serde_json::from_reader(z.by_name("manifest.json")?.take(65536))?;
    let info = &meta["userDataBackup"];
    let playlist = meta["type"] == 1;
    if !(playlist || meta["type"] == 0)
        || meta["version"] != 1
        || info["schemaVersion"] != 16
        || info["databaseName"] != "userData.db"
    {
        return Err("Expected a version 1 JW Library study file with database schema 16".into());
    }
    let dbpath = tmp.path().join("userData.db");
    let (hash, _) = stream(z.by_name("userData.db")?, File::create(&dbpath)?, DB_LIMIT)?;
    if info["hash"] != hash {
        return Err("Database checksum mismatch".into());
    }
    let db = Connection::open_with_flags(dbpath, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;")?;
    if db.query_row("pragma user_version", [], |r| r.get::<_, i64>(0))? != 16
        || db.query_row(
            "select count(*) from sqlite_master where type='view' or sql like 'CREATE VIRTUAL%'",
            [],
            |r| r.get::<_, i64>(0),
        )? != 0
    {
        return Err("Unsupported database".into());
    }
    let mut data = Data::default();
    if !playlist {
        let mut fields=db.prepare("SELECT coalesce(MepsLanguage,-1),coalesce(KeySymbol,''),IssueTagNumber,DocumentId,TextTag,Value FROM InputField JOIN Location USING(LocationId) WHERE DocumentId IS NOT NULL")?;
        let mut rows = fields.query([])?;
        while let Some(r) = rows.next()? {
            let doc: i64 = r.get(3)?;
            let lang = if doc > 0 { -1 } else { r.get::<_, i64>(0)? };
            let key = serde_json::to_string(&(
                lang,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                doc,
                r.get::<_, String>(4)?,
            ))?;
            data.answers.insert(key, r.get(5)?);
        }
        let mut tags = db.prepare("SELECT Name FROM Tag WHERE Type=1")?;
        for tag in tags.query_map([], |r| r.get::<_, String>(0))? {
            data.tags.insert(tag?);
        }
        let mut q = db.prepare(
            "SELECT n.NoteId,ifnull(n.Title,''),ifnull(n.Content,''),
        coalesce(nullif(l.Title,''),l.KeySymbol,'Personal note') ||
        CASE WHEN n.BlockIdentifier IS NULL THEN '' ELSE ' · ' || n.BlockIdentifier END
        FROM Note n LEFT JOIN Location l ON n.LocationId=l.LocationId ORDER BY n.LastModified DESC",
        )?;
        let mut t =
            db.prepare("SELECT Name FROM TagMap JOIN Tag USING(TagId) WHERE NoteId=? AND Type=1")?;
        let mut rows = q.query([])?;
        while let Some(r) = rows.next()? {
            let id = r.get::<_, i64>(0)?;
            let tags = t
                .query_map([id], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            data.marks.push(Mark {
                standalone: Some(0),
                title: r.get(1)?,
                note: r.get(2)?,
                label: r.get(3)?,
                tags: tags.join(", "),
                ..Default::default()
            });
        }
        if let Ok(side) = z.by_name("openjwl-marks.json") {
            let marks: Vec<Mark> = serde_json::from_reader(side.take(DB_LIMIT))?;
            if marks
                .iter()
                .filter(|m| !m.note.is_empty() || !m.title.is_empty())
                .count()
                == data.marks.len()
                && marks
                    .iter()
                    .all(|m| m.color < 5 && m.paragraph < 1000000 && m.section < 100000)
            {
                data.marks = marks;
            }
        }
    }
    let mut left = TOTAL;
    let mut total = 0;
    let mut skipped = 0;
    let mut names = db.prepare("SELECT TagId,Name FROM Tag WHERE Type=2")?;
    let mut items=db.prepare("SELECT p.Label,m.FilePath,m.Hash,a.DurationTicks,p.StartTrimOffsetTicks,p.EndTrimOffsetTicks,p.ThumbnailFilePath FROM TagMap t JOIN PlaylistItem p USING(PlaylistItemId) LEFT JOIN PlaylistItemIndependentMediaMap a USING(PlaylistItemId) LEFT JOIN IndependentMedia m USING(IndependentMediaId) WHERE t.TagId=? ORDER BY t.Position")?;
    let mut lists = names.query([])?;
    while let Some(row) = lists.next()? {
        let name: String = row.get(1)?;
        let list = data.lists.entry(name).or_default();
        let mut tracks = items.query([row.get::<_, i64>(0)?])?;
        while let Some(r) = tracks.next()? {
            let Some(file) = r.get::<_, Option<String>>(1)? else {
                skipped += 1;
                continue;
            };
            let (ext, _) = format(Path::new(&file))?;
            let expected: String = r.get(2)?;
            if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("Invalid media hash".into());
            }
            total += 1;
            if total > 20000 {
                return Err("Too many tracks".into());
            }
            let path = tmp.path().join(format!("{expected}-{total}.{ext}"));
            let (actual, size) = stream(z.by_name(&file)?, File::create(&path)?, left)?;
            if actual != expected {
                return Err("Media checksum mismatch".into());
            }
            left -= size;
            let duration: i64 = r.get(3)?;
            let start = r.get::<_, Option<i64>>(4)?.unwrap_or(0).max(0);
            let end = r
                .get::<_, Option<i64>>(5)?
                .filter(|v| *v > 0 && *v < duration)
                .map(|v| ((duration - v) as f64 / TICKS) as f32);
            let thumb = r.get::<_, Option<String>>(6)?.and_then(|member| {
                let mut src = z.by_name(&member).ok()?;
                if src.size() > 2 << 20 {
                    return None;
                }
                let mut bytes = Vec::new();
                stream(&mut src, &mut bytes, 2 << 20).ok()?;
                let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
                    .with_guessed_format()
                    .ok()?;
                let mut limits = image::Limits::default();
                limits.max_image_width = Some(2048);
                limits.max_image_height = Some(2048);
                limits.max_alloc = Some(16 << 20);
                reader.limits(limits);
                let pic = reader.decode().ok()?.thumbnail(152, 96).to_rgb8();
                let file = path.with_extension("thumb.jpg");
                pic.save(&file).ok()?;
                Some(file)
            });
            list.push(TrackData {
                thumb,
                label: r.get(0)?,
                path,
                duration,
                clip: player::Clip {
                    start: (start as f64 / TICKS) as f32,
                    end,
                },
            });
        }
    }
    if playlist && data.lists.len() != 1 {
        return Err("Expected one playlist".into());
    }
    let excluded: i64 = db.query_row(
        "SELECT (SELECT count(*) FROM UserMark)+(SELECT count(*) FROM Bookmark)",
        [],
        |r| r.get(0),
    )?;
    let mut summary = format!(
        "{} · {}\n{} notes and marks · {} answers · {} playlists · {} media files · {} unavailable links\n{}",
        info["deviceName"].as_str().unwrap_or("Unknown device"),
        meta["creationDate"].as_str().unwrap_or(""),
        data.marks.len(),
        data.answers.len(),
        data.lists.len(),
        total,
        skipped,
        data.lists
            .keys()
            .take(5)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    );
    if excluded > 0 {
        summary.push_str(&format!(
            "\n{excluded} Android highlights or bookmarks will stay in the original file."
        ));
    }
    Ok(Preview {
        _tmp: tmp,
        data,
        summary,
        playlist,
    })
}

fn tag(db: &Connection, kind: i32, name: &str) -> Result<i64> {
    db.execute(
        "INSERT OR IGNORE INTO Tag(Type,Name) VALUES(?,?)",
        (kind, name),
    )?;
    Ok(db.query_row(
        "SELECT TagId FROM Tag WHERE Type=? AND Name=?",
        (kind, name),
        |r| r.get(0),
    )?)
}
fn duration(path: &Path, mime: &str) -> Result<i64> {
    if mime.starts_with("image/") {
        return Ok(40000000);
    }
    let output = std::process::Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-protocol_whitelist",
            "file",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
        ])
        .arg(path)
        .output()?;
    let seconds = std::str::from_utf8(&output.stdout)?.trim().parse::<f64>()?;
    if !seconds.is_finite() || seconds <= 0. {
        return Err("Unknown playback duration".into());
    }
    Ok((seconds * TICKS).round() as i64)
}
pub fn write(path: &Path, data: Data, playlist: bool) -> Res<String> {
    encode(path, data, playlist)
        .map(|_| format!("Saved {}", path.display()))
        .map_err(|e| e.to_string())
}
fn encode(path: &Path, data: Data, playlist: bool) -> Result<()> {
    if playlist && data.lists.len() != 1 {
        return Err("Select one playlist".into());
    }
    let tmp = tempfile::tempdir()?;
    let database = tmp.path().join("userData.db");
    let db = Connection::open(&database)?;
    db.execute_batch(include_str!("study16.sql"))?;
    db.execute_batch("PRAGMA foreign_keys=ON;BEGIN;")?;
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    let mut out = ZipWriter::new(file.as_file_mut());
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    if !playlist {
        out.start_file("openjwl-marks.json", options)?;
        serde_json::to_writer(&mut out, &data.marks)?;
        let mut locations = BTreeMap::new();
        for (key, value) in data.answers {
            let (lang, symbol, issue, doc, tag): (i64, String, i64, i64, String) =
                serde_json::from_str(&key)?;
            let location = (lang, symbol, issue, doc);
            let id = if let Some(id) = locations.get(&location) {
                *id
            } else {
                db.execute("INSERT INTO Location(MepsLanguage,KeySymbol,IssueTagNumber,DocumentId,Type) VALUES(?,?,?,?,0)",((lang>=0).then_some(lang),&location.1,issue,doc))?;
                let id = db.last_insert_rowid();
                locations.insert(location, id);
                id
            };
            db.execute(
                "INSERT INTO InputField(LocationId,TextTag,Value) VALUES(?,?,?)",
                (id, tag, value),
            )?;
        }
        for t in data.tags {
            tag(&db, 1, &t)?;
        }
        for m in data.marks {
            if m.note.is_empty() && m.title.is_empty() {
                continue;
            }
            db.execute("INSERT INTO Note(Guid,Title,Content) VALUES(lower(hex(randomblob(4))||'-'||hex(randomblob(2))||'-4'||substr(hex(randomblob(2)),2)||'-8'||substr(hex(randomblob(2)),2)||'-'||hex(randomblob(6))),?,?)",(&m.title,&m.note))?;
            let note = db.last_insert_rowid();
            for t in m.tag_names() {
                let tid = tag(&db, 1, t)?;
                db.execute("INSERT OR IGNORE INTO TagMap(NoteId,TagId,Position) SELECT ?,?,count(*) FROM TagMap WHERE TagId=?",(note,tid,tid))?;
            }
        }
    }
    let mut left = TOTAL;
    let mut seq = 0;
    for (name, items) in data.lists {
        let tid = tag(&db, 2, &name)?;
        for (pos, t) in items.into_iter().enumerate() {
            let (ext, mime) = format(&t.path)?;
            let duration = if t.duration > 0 {
                t.duration
            } else {
                duration(&t.path, mime)?
            };
            seq += 1;
            let member = format!("media-{seq}.{ext}");
            out.start_file(&member, options)?;
            let (hash, size) = stream(File::open(&t.path)?, &mut out, left)?;
            left -= size;
            db.execute("INSERT INTO IndependentMedia(OriginalFilename,FilePath,MimeType,Hash) VALUES(?,?,?,?)",(&t.label,&member,mime,hash))?;
            let media = db.last_insert_rowid();
            let thumb = if let Some(path) = t.thumb.filter(|p| p.is_file()) {
                let thumbnail = format!("thumb-{seq}.jpg");
                out.start_file(&thumbnail, options)?;
                let (hash, size) = stream(File::open(path)?, &mut out, left)?;
                left -= size;
                db.execute("INSERT INTO IndependentMedia(OriginalFilename,FilePath,MimeType,Hash) VALUES(?,?,'image/jpeg',?)",(&thumbnail,&thumbnail,hash))?;
                Some(thumbnail)
            } else {
                None
            };
            let start = (t.clip.start > 0.).then_some((t.clip.start as f64 * TICKS) as i64);
            let end = t
                .clip
                .end
                .map(|e| duration.saturating_sub((e as f64 * TICKS) as i64))
                .filter(|n| *n > 0);
            db.execute("INSERT INTO PlaylistItem(Label,StartTrimOffsetTicks,EndTrimOffsetTicks,Accuracy,EndAction,ThumbnailFilePath) VALUES(?,?,?,1,0,?)",(&t.label,start,end,thumb))?;
            let id = db.last_insert_rowid();
            db.execute(
                "INSERT INTO PlaylistItemIndependentMediaMap VALUES(?,?,?)",
                (id, media, duration),
            )?;
            db.execute(
                "INSERT INTO TagMap(PlaylistItemId,TagId,Position) VALUES(?,?,?)",
                (id, tid, pos),
            )?;
        }
    }
    db.execute_batch("COMMIT;")?;
    let modified: String =
        db.query_row("SELECT LastModified FROM LastModified", [], |r| r.get(0))?;
    drop(db);
    out.start_file("userData.db", options)?;
    let (hash, _) = stream(File::open(database)?, &mut out, DB_LIMIT)?;
    out.start_file("manifest.json", options)?;
    serde_json::to_writer(
        &mut out,
        &serde_json::json!({"name":path.file_name().unwrap().to_string_lossy(),"creationDate":chrono::Utc::now().format("%Y-%m-%d").to_string(),"version":1,"type":u8::from(playlist),"userDataBackup":{"databaseName":"userData.db","deviceName":"OpenJWL","lastModifiedDate":modified,"schemaVersion":16,"hash":hash}}),
    )?;
    out.finish()?.sync_all()?;
    file.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(())
}

#[test]
#[ignore = "uses the two local Android exports and isolated XDG data"]
fn android_exchange() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(dir().starts_with(std::env::temp_dir()) && !dir().exists());
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut store = Store::default();
    let p = read(&base.join("Test.jwlplaylist")).unwrap();
    assert!(p.playlist);
    let mut app = App::new(Prefs::default());
    let _ = app.update(Msg::Exchange(Action::Ready(Ok(p.clone()))));
    assert!(app.preview.is_some());
    let _ = app.update(Msg::Exchange(Action::Cancel));
    assert!(app.preview.is_none() && app.hub.store.lists.is_empty());
    assert!(!dir().join("study.json").exists());
    p.apply(&mut store).unwrap();
    assert_eq!(store.lists["Test"].len(), 3);
    assert!(!store.thumbnails.is_empty());
    for item in &store.lists["Test"] {
        assert!(item.is_file());
    }
    let b = read(Path::new(&std::env::var_os("OPENJWL_BACKUP").unwrap())).unwrap();
    assert!(!b.playlist);
    b.apply(&mut store).unwrap();
    assert_eq!(store.lists["Test (2)"].len(), 3);
    assert_eq!(store.marks.len(), 2);
    assert_eq!(store.answers.len(), 18);
    assert!(store.marks.iter().all(|m| !m.tags.is_empty()));
    for only in [Some("Test"), None] {
        let path = tmp.path().join(if only.is_some() {
            "copy.jwlplaylist"
        } else {
            "copy.jwlibrary"
        });
        write(&path, Data::capture(&store, only), only.is_some()).unwrap();
        let copy = read(&path).unwrap();
        assert_eq!(copy.data.lists["Test"].len(), 3);
        if only.is_none() {
            assert_eq!(copy.data.answers, store.answers);
        } else {
            assert!(copy.data.answers.is_empty());
        }
        assert_eq!(copy.data.marks.len(), if only.is_some() { 0 } else { 2 });
        assert_eq!(copy.data.lists["Test"][1].duration, 104000000);
        assert!(write(&path, Data::capture(&store, only), only.is_some()).is_err());
    }
}

#[derive(Clone)]
pub enum Action {
    Pick(bool),
    Inspect(PathBuf),
    Ready(Res<Arc<Preview>>),
    Cancel,
    Confirm,
    Export(Option<String>),
    Saved(Res<String>),
    Play(bool),
}
impl App {
    pub fn exchange(&mut self, action: Action) -> Task<Msg> {
        use Action::*;
        match action {
            Pick(playlist) => {
                let ext = if playlist { "jwlplaylist" } else { "jwlibrary" };
                return Task::perform(
                    async move {
                        rfd::AsyncFileDialog::new()
                            .add_filter("JW Library", &[ext])
                            .pick_file()
                            .await
                    },
                    |f| Msg::Exchange(f.map_or(Cancel, |f| Inspect(f.path().to_owned()))),
                );
            }
            Inspect(path) => {
                self.hub.working = Some("Checking study file and media…");
                return Task::perform(smol::unblock(move || read(&path)), |r| {
                    Msg::Exchange(Ready(r))
                });
            }
            Ready(result) => {
                self.hub.working = None;
                match result {
                    Ok(preview) => {
                        self.preview = Some(preview);
                        return self.update(Msg::Go(Screen::Study));
                    }
                    Err(e) => self.error = Some(format!("Import failed. {e}")),
                }
            }
            Cancel => self.preview = None,
            Confirm => {
                if let Some(preview) = self.preview.take() {
                    match preview.apply(&mut self.hub.store) {
                        Ok(name) => {
                            if preview.playlist {
                                if let Some(name) = name {
                                    return self.update(Msg::OpenPlaylist(name));
                                }
                            }
                            self.hub.list = StudyList::Overview;
                            self.hub.tag = None;
                            self.hub.filter.clear();
                            self.dashboard.notice = "Backup merged into Personal Study.".into();
                        }
                        Err(e) => self.error = Some(e),
                    }
                }
            }
            Export(only) => {
                let data = Data::capture(&self.hub.store, only.as_deref());
                self.hub.working = Some("Preparing export…");
                return Task::perform(
                    async move {
                        let playlist = only.is_some();
                        let ext = if playlist { "jwlplaylist" } else { "jwlibrary" };
                        let name = only
                            .unwrap_or_else(|| {
                                format!(
                                    "OpenJWL-{}",
                                    chrono::Local::now().format("%Y-%m-%d-%H%M%S")
                                )
                            })
                            .replace(['/', '\\'], "_");
                        let Some(selected) = rfd::AsyncFileDialog::new()
                            .add_filter("JW Library", &[ext])
                            .set_file_name(format!("{name}.{ext}"))
                            .save_file()
                            .await
                        else {
                            return Ok(String::new());
                        };
                        let path = selected.path().with_extension(ext);
                        smol::unblock(move || write(&path, data, playlist)).await
                    },
                    |r| Msg::Exchange(Saved(r)),
                );
            }
            Saved(result) => {
                self.hub.working = None;
                match result {
                    Ok(s) => self.dashboard.notice = s,
                    Err(e) => {
                        self.error = Some(format!(
                            "Export failed. Choose a new filename and check the media files. {e}"
                        ))
                    }
                }
            }
            Play(shuffle) => {
                let mut files = self
                    .hub
                    .store
                    .lists
                    .get(&self.hub.playlist)
                    .cloned()
                    .unwrap_or_default();
                files.retain(|p| player::playable(p) && p.is_file());
                if files.is_empty() {
                    self.error = Some("No playable files in this playlist.".into());
                    return Task::none();
                }
                if shuffle {
                    let mut seed = chrono::Utc::now().timestamp_micros() as u64;
                    for i in (1..files.len()).rev() {
                        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                        files.swap(i, (seed >> 32) as usize % (i + 1));
                    }
                }
                return self.video_event(player::Control::Queue(files, 0));
            }
        }
        Task::none()
    }
}

#[test]
fn rejects_bad_hash_and_does_not_write_past_limit() {
    let mut buf = Vec::new();
    assert!(stream(&b"abcd"[..], &mut buf, 3).is_err());
    assert!(buf.len() <= 3);
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("sample.jwlibrary");
    let mut out = ZipWriter::new(File::create(&path).unwrap());
    let options = SimpleFileOptions::default();
    out.start_file("manifest.json", options).unwrap();
    out.write_all(br#"{"version":1,"type":0,"userDataBackup":{"databaseName":"userData.db","schemaVersion":16,"hash":"invalid"}}"#).unwrap();
    out.start_file("userData.db", options).unwrap();
    out.write_all(b"bad database").unwrap();
    out.finish().unwrap();
    assert!(matches!(parse_in(&path,tmp.path()),Err(e) if e.to_string().contains("checksum")));
}
