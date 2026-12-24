use super::*;
use chrono::{Datelike, Days, Local, NaiveDate};
use openjwl_jwpub::reader::Reference;
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Mark {
    #[serde(default)]
    pub standalone: Option<u64>,
    pub path: PathBuf,
    pub section: usize,
    pub paragraph: usize,
    pub verse: Option<(i64, i64, i64)>,
    pub label: String,
    pub color: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ranges: Vec<(usize, usize, usize)>,
    #[serde(skip)]
    pub selection: Option<(usize, usize, usize)>,
    #[serde(default)]
    pub title: String,
    pub note: String,
    pub tags: String,
    pub bookmark: bool,
}
impl Mark {
    pub fn paint(&mut self, color: usize) {
        if let Some((a, z, total)) = self.selection {
            if a >= z || z > total {
                return;
            }
            if self.ranges.is_empty() && self.color > 0 {
                self.ranges.push((0, total, self.color))
            }
            let mut pieces = vec![];
            for (start, end, pen) in self.ranges.drain(..) {
                if start < a {
                    pieces.push((start, end.min(a), pen))
                }
                if end > z {
                    pieces.push((start.max(z), end, pen))
                }
            }
            if color != 0 {
                pieces.push((a, z, color))
            }
            pieces.sort_unstable();
            for (start, end, pen) in pieces {
                if let Some((_, last, c)) = self.ranges.last_mut() {
                    if *last == start && *c == pen {
                        *last = end;
                        continue;
                    }
                }
                self.ranges.push((start, end, pen));
            }
        } else {
            self.ranges.clear()
        }
        self.color = color;
    }
    pub fn finish_selection(&mut self) {
        if self.selection.take().is_some() {
            self.color = self.ranges.first().map_or(0, |r| r.2);
        }
    }

    pub fn same(&self, m: &Mark) -> bool {
        if self.standalone.is_some() || m.standalone.is_some() {
            return self.standalone == m.standalone;
        }
        self.path == m.path
            && self.section == m.section
            && self.paragraph == m.paragraph
            && self.verse == m.verse
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    pub answers: std::collections::BTreeMap<String, String>,
    pub thumbnails: std::collections::BTreeMap<PathBuf, PathBuf>,
    pub labels: std::collections::BTreeMap<PathBuf, String>,
    pub durations: std::collections::BTreeMap<PathBuf, i64>,
    pub extension_options: extensions::Options,
    pub plugin_state: extensions::Options,
    pub reader_theme: String,
    pub reader_plugins: String,
    pub no_stream_cell: bool,
    pub media_dir: Option<PathBuf>,
    pub block_cell: bool,
    pub offline: bool,
    #[cfg(target_os = "linux")]
    pub second_screen: bool,
    pub start_paused: bool,
    pub repeat: bool,
    pub favorites: Vec<catalog::Card>,
    pub language_name: String,
    pub local_days: std::collections::BTreeMap<String, PathBuf>,
    pub items: Vec<Item>,
    pub marks: Vec<Mark>,
    pub saved_tags: std::collections::BTreeSet<String>,
    pub lists: std::collections::BTreeMap<String, Vec<PathBuf>>,
    pub trims:
        std::collections::BTreeMap<String, std::collections::BTreeMap<PathBuf, player::Clip>>,
    pub lang: String,
    pub meetings: Vec<PathBuf>,
    pub preferred: PathBuf,
}
impl Store {
    pub fn track_label<'a>(&'a self, p: &'a std::path::Path) -> &'a str {
        self.labels
            .get(p)
            .map(String::as_str)
            .or_else(|| p.file_name()?.to_str())
            .unwrap_or("Media")
    }
    pub fn tags(&self) -> std::collections::BTreeSet<&str> {
        self.saved_tags
            .iter()
            .map(String::as_str)
            .chain(self.marks.iter().flat_map(Mark::tag_names))
            .collect()
    }
    pub fn save(&self) -> Res<()> {
        let path = dir();
        fs::create_dir_all(&path).map_err(|e| e.to_string())?;
        let tmp = path.join("study.tmp");
        fs::write(&tmp, serde_json::to_vec(self).map_err(|e| e.to_string())?)
            .and_then(|_| fs::rename(tmp, path.join("study.json")))
            .map_err(|e| e.to_string())
    }
    pub fn save_mark(&mut self, mut m: Mark) -> Res<()> {
        m.finish_selection();
        let old = self
            .marks
            .iter()
            .position(|x| x.same(&m))
            .map(|i| (i, self.marks.remove(i)));
        let keep = m.bookmark
            || !m.title.is_empty()
            || !m.tags.is_empty()
            || !m.note.is_empty()
            || m.color != 0;
        if keep {
            self.marks.insert(0, m);
        }
        if let Err(e) = self.save() {
            if keep {
                self.marks.remove(0);
            }
            if let Some((i, mark)) = old {
                self.marks.insert(i, mark);
            }
            return Err(e);
        }
        Ok(())
    }
    pub fn register(&mut self, mut item: Item) {
        if let Some(ix) = self.items.iter().position(|i| i.path == item.path) {
            item.uses = self.items.remove(ix).uses;
        }
        item.uses += 1;
        if item.bible {
            self.preferred = item.path.clone()
        }
        if (item.code.starts_with("mwb") || item.code == "w") && !self.meetings.contains(&item.path)
        {
            self.meetings.push(item.path.clone())
        }
        self.items.insert(0, item);
    }
}
pub struct Hub {
    pub tab: usize,
    pub supplement: Option<usize>,
    pub audio_book: Option<String>,
    pub range_end: i64,
    pub tracks: Vec<Track>,
    pub focus: Option<usize>,
    pub scripture: Option<Arc<Passage>>,
    pub store: Store,
    pub date: NaiveDate,
    pub today: NaiveDate,
    pub day: Option<Res<Day>>,
    pub serial: u64,
    pub passage: Arc<Passage>,
    pub study: bool,
    pub photo: Option<iced::widget::image::Handle>,
    pub trail: Vec<(Reference, i64)>,
    pub pending: Option<Reference>,
    pub draft: Option<Mark>,
    pub highlight: Option<Mark>,
    pub editor: iced::widget::text_editor::Content,
    pub list: StudyList,
    pub tag: Option<String>,
    pub creating_tag: bool,
    pub new_tag: String,
    pub confirm_remove: bool,
    pub text_size: bool,
    pub locate: Option<usize>,
    pub query: String,
    pub filter: String,
    pub code: String,
    pub lang: String,
    pub hits: Vec<Hit>,
    pub searched: bool,
    pub creating_list: bool,
    pub playlist: String,
    pub working: Option<&'static str>,
}
impl Hub {
    pub fn new() -> Self {
        let mut store: Store = fs::read(dir().join("study.json"))
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default();
        if store.lang.is_empty() {
            store.lang = "E".into()
        }
        let today = Local::now().date_naive();
        Self {
            lang: store.lang.clone(),
            tab: BOOKS,
            supplement: None,
            audio_book: None,
            range_end: -1,
            store,
            date: today,
            today,
            day: None,
            serial: 0,
            passage: Arc::default(),
            study: false,
            photo: None,
            trail: vec![],
            pending: None,
            draft: None,
            highlight: None,
            editor: Default::default(),
            list: StudyList::Overview,
            creating_tag: false,
            tag: None,
            new_tag: String::new(),
            confirm_remove: false,
            text_size: false,
            locate: None,
            query: String::new(),
            filter: String::new(),
            code: String::new(),
            hits: vec![],
            searched: false,
            creating_list: false,
            playlist: "Meeting".into(),
            working: None,
            tracks: vec![],
            focus: None,
            scripture: None,
        }
    }
    pub fn finish_edit(&mut self) {
        self.draft = None;
        self.confirm_remove = false;
        self.editor = Default::default();
    }
    pub fn close(&mut self) {
        self.highlight = None;
        self.finish_edit();
        self.text_size = false;
        self.scripture = None;
        self.range_end = -1;
        self.study = false;
        self.photo = None;
        self.trail.clear();
        self.pending = None
    }
    pub fn load_day(&mut self, refresh: bool) -> Task<Msg> {
        let day = self.date;
        let lang = self.store.lang.clone();
        let code = format!("es{:02}", day.year().rem_euclid(100));
        let file = self
            .store
            .local_days
            .get(&format!("{code}_{lang}"))
            .cloned();
        self.serial += 1;
        let serial = self.serial;
        self.day = None;
        Task::perform(
            smol::unblock(move || daily(day, lang, file, refresh)),
            move |d| Msg::Day(serial, d),
        )
    }
    pub fn preferred(&self) -> Option<PathBuf> {
        self.store
            .items
            .iter()
            .find(|i| i.bible && i.path == self.store.preferred && i.path.is_file())
            .or_else(|| {
                self.store
                    .items
                    .iter()
                    .find(|i| i.bible && i.path.is_file())
            })
            .map(|i| i.path.clone())
    }
    pub fn fetch(&mut self, path: PathBuf, r: Reference, pane: bool) -> Task<Msg> {
        let cached = self.passage.source.clone().filter(|s| s.path == path);
        self.open_bible(path, r, pane, cached)
    }
    pub fn open_bible(
        &mut self,
        path: PathBuf,
        r: Reference,
        pane: bool,
        source: Option<Arc<Publication>>,
    ) -> Task<Msg> {
        self.working = Some("Opening scripture…");
        let items = self.store.items.clone();
        Task::perform(
            smol::unblock(move || {
                let source = match source {
                    Some(s) => s,
                    None => Publication::load(path)?,
                };
                bible_from(source, r, items).map(Arc::new)
            }),
            move |v| Msg::Passage(v, pane),
        )
    }
    pub fn change_day(&mut self, n: i32) -> Task<Msg> {
        self.close();
        self.date = match n {
            0 => self.today,
            1 => self
                .date
                .checked_add_days(Days::new(1))
                .unwrap_or(self.date),
            _ => self
                .date
                .checked_sub_days(Days::new(1))
                .unwrap_or(self.date),
        };
        self.load_day(false)
    }
}
impl App {
    pub fn paragraph(&self, index: usize, t: &str) -> Mark {
        if let (Screen::Bible, Some(i), Some(b)) = (
            self.screen,
            self.hub.supplement,
            self.hub.passage.source.as_ref(),
        ) {
            return Mark {
                label: format!(
                    "{} · {}",
                    b.titles[i],
                    t.chars().take(85).collect::<String>()
                ),
                path: b.path.clone(),
                section: i,
                paragraph: index,
                ..Default::default()
            };
        }
        let Some(b) = self.book.as_ref() else {
            return Mark::default();
        };
        Mark {
            label: format!(
                "{} · {}",
                b.titles[self.index],
                t.chars().take(85).collect::<String>()
            ),
            path: b.path.clone(),
            section: self.index,
            paragraph: index,
            ..Default::default()
        }
    }
    pub fn verse_mark(&self, p: &Passage, n: i64) -> Mark {
        Mark {
            label: format!("{} {}:{n}", p.name(), p.chapter),
            path: p.path.clone(),
            verse: Some((p.book, p.chapter, n)),
            ..Default::default()
        }
    }
    pub fn save(&mut self) {
        if let Err(e) = self.hub.store.save() {
            self.error = Some(format!("Could not save your library. {e}"))
        }
    }
}

#[test]
fn layer_and_erase_highlights() {
    let mut m = Mark {
        color: 1,
        note: "keep".into(),
        bookmark: true,
        ..Default::default()
    };
    m.selection = Some((2, 6, 10));
    m.paint(3);
    m.finish_selection();
    assert_eq!(m.ranges, [(0, 2, 1), (2, 6, 3), (6, 10, 1)]);
    m.selection = Some((4, 8, 10));
    m.paint(0);
    m.finish_selection();
    assert_eq!(m.ranges, [(0, 2, 1), (2, 4, 3), (8, 10, 1)]);
    m.paint(0);
    assert_eq!(m.color, 0);
    assert!(m.ranges.is_empty() && m.bookmark && m.note == "keep");
}
