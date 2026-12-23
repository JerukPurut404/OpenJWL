use super::*;
use catalog::bibles::Editions;
use catalog::{Card, Language, Target};
use iced::widget::image::Handle;
use std::collections::HashMap;
#[derive(Default)]
pub struct Dashboard {
    pub drawer: bool,
    pub reference_art: Option<Handle>,
    pub reference_state: ReferenceState,
    pub rows: [Vec<Card>; 4],
    pub images: HashMap<String, Handle>,
    pub alert: Option<(String, String)>,
    pub dialog: Option<Dialog>,
    pub scroll: usize,
    pub filter: String,
    pub languages: Vec<Language>,
    pub language_groups: [Vec<usize>; 2],
    pub chosen: String,
    pub notice: String,
    pub status: [String; 4],
    id: u64,
    request: u64,
}
#[derive(Default)]
pub enum ReferenceState {
    #[default]
    Ready,
    Confirm,
    Opening,
    Error(String),
}
#[derive(Clone, Copy)]
pub enum AudioAction {
    Play,
    Download,
}
pub enum Dialog {
    BibleLanguages(Arc<Editions>),
    Translations(Arc<Editions>, String),
    OpeningBible(String),
    ChapterAudio(Option<PathBuf>),
    BibleSearch(bible_search::Search),
    DailyMenu,
    DailyTextSettings,
    History,
    ClearHistory,
    Loading,
    Failure(String),
    Reference(Arc<reference::Preview>),
    RemoveDownload(Arc<Card>, PathBuf),
    MediaChoice(Arc<Card>),
    Menu(Arc<Card>),
    List(Arc<Card>),
    Languages(Option<Arc<Card>>),
}
type ResultRow = Res<(Vec<Card>, Option<(String, String)>)>;
#[derive(Clone)]
pub enum Event {
    BibleLanguages,
    BibleOptions(u64, Res<(Vec<Language>, Arc<Editions>)>),
    BibleLanguage(String),
    BibleBack,
    SelectBible(Arc<Card>),
    BibleOpened(u64, Res<(Item, Arc<Passage>)>),
    Drawer,
    ReferenceArt(u64, Option<Handle>),
    ReferenceBanner,
    ReferenceCancel,
    ReferenceOpen,
    ReferenceReady(u64, Res<(Arc<Publication>, Option<usize>)>),
    ReferenceVerse(Reference, i64),
    ChapterAudio,
    ChapterAction(AudioAction),
    ChapterReady(u64, AudioAction, Res<Track>),
    BibleSearch,
    ShareBible,
    BibleQuery(String),
    BibleSubmit,
    BibleFound(u64, Res<Arc<bible_search::Results>>),
    BiblePage(usize, usize),
    BibleHit(usize),
    DailyMenu,
    DailyTextSettings,
    ShareDaily,
    History,
    ClearHistory,
    Forget(Option<PathBuf>),
    Resume(PathBuf),
    Follow(Arc<reference::Link>),
    Resolved(u64, Res<reference::ResultLink>),
    AskRemove,
    RemoveDownload,
    Choice(Arc<Card>),
    Refresh,
    Alert(u64, Option<(String, String)>),
    Row(u64, usize, ResultRow),
    Pic(u64, usize, usize, String, Option<Handle>),
    Menu(Arc<Card>),
    List(Arc<Card>),
    Share(Arc<Card>),
    Favorite(Arc<Card>),
    Close,
    Languages(Option<Arc<Card>>),
    Choices(u64, Res<Vec<Language>>),
    Scroll(usize),
    Filter(String),
    Choose(String),
    Done,
    Translated(Res<Card>),
    Open(Arc<Card>, Option<String>),
    Finished(Res<PathBuf>, Option<String>, bool, Screen),
    Media,
}
pub fn event(e: Event) -> Msg {
    Msg::Dashboard(e)
}
pub fn key(c: &Card) -> String {
    if !c.art.is_empty() {
        c.art.clone()
    } else {
        c.path(&c.lang)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default()
    }
}
fn same(a: &Card, b: &Card) -> bool {
    if !a.code().is_empty() && !b.code().is_empty() {
        return a.code() == b.code() && a.lang == b.lang;
    }
    let link = a.link();
    if !link.is_empty() {
        link == b.link()
    } else {
        a.path(&a.lang) == b.path(&b.lang)
    }
}
impl Dashboard {
    // Rebuild only on data or query changes. Scrolling slices the indices.
    fn index_languages(&mut self, current: &str) {
        self.scroll = 0;
        for g in &mut self.language_groups {
            g.clear();
        }
        let item = match &self.dialog {
            Some(Dialog::Languages(Some(c))) => Some(c.lang.as_str()),
            Some(Dialog::BibleLanguages(_)) => Some(self.chosen.as_str()),
            _ => None,
        };
        let query = self.filter.to_lowercase();
        for (i, l) in self.languages.iter().enumerate() {
            if !query.is_empty()
                && !format!("{} {} {}", l.title(), l.native, l.code)
                    .to_lowercase()
                    .contains(&query)
            {
                continue;
            }
            let fav = matches!(l.code.as_str(), "E" | "O" | "IN" | "YW")
                || l.code == current
                || item == Some(l.code.as_str());
            self.language_groups[usize::from(!fav)].push(i);
        }
    }

    fn picture(&self, r: usize, i: usize) -> Task<Msg> {
        let Some(c) = self.rows[r].get(i).cloned() else {
            return Task::none();
        };
        let id = self.id;
        let image_key = key(&c);
        Task::perform(
            smol::unblock(move || catalog::artwork(c, r == 3)),
            move |img| event(Event::Pic(id, r, i, image_key.clone(), img)),
        )
    }
    pub fn favorite(&self, c: &Card) -> bool {
        self.rows[0].iter().any(|f| same(c, f))
    }
}
impl App {
    pub fn feeds(&mut self, fresh: bool) -> Task<Msg> {
        let d = &mut self.dashboard;
        d.id += 1;
        let id = d.id;
        d.images.clear();
        d.rows = Default::default();
        d.alert = None;
        d.rows[0] = self.hub.store.favorites.clone();
        let lang = self.hub.store.lang.clone();
        let mut tasks = vec![
            d.picture(0, 0),
            Task::perform(smol::unblock(move || catalog::alert(&lang)), move |a| {
                event(Event::Alert(id, a))
            }),
        ];
        for r in 1..4 {
            let l = self.hub.store.lang.clone();
            d.status[r] = "Loading…".into();
            tasks.push(Task::perform(
                smol::unblock(move || match r {
                    1 => catalog::toolbox(&l, fresh).map(|v| (v, None)),
                    2 => catalog::releases(&l, fresh),
                    _ => catalog::latest_media(&l, fresh).map(|v| (v, None)),
                }),
                move |result| event(Event::Row(id, r, result)),
            ))
        }
        Task::batch(tasks)
    }
    pub fn dashboard_event(&mut self, e: Event) -> Task<Msg> {
        use Event::*;
        let d = &mut self.dashboard;
        match e {
            Drawer => d.drawer = !d.drawer,
            BibleSearch => {
                if self.hub.passage.source.is_none() {
                    d.dialog = Some(Dialog::Failure("Open a Bible before searching.".into()))
                } else {
                    d.dialog = Some(Dialog::BibleSearch(Default::default()))
                }
            }
            BibleQuery(q) => {
                if let Some(Dialog::BibleSearch(s)) = &mut d.dialog {
                    if s.loading {
                        d.request += 1;
                    }
                    s.loading = false;
                    s.results = None;
                    s.query = q;
                }
            }
            BibleSubmit => {
                if let Some(Dialog::BibleSearch(s)) = &mut d.dialog {
                    let Some(source) = self.hub.passage.source.clone() else {
                        return Task::none();
                    };
                    let q = s.query.trim().to_owned();
                    if q.is_empty() || s.loading {
                        return Task::none();
                    }
                    d.request += 1;
                    let id = d.request;
                    s.loading = true;
                    s.page = 0;
                    s.results = None;
                    return Task::perform(
                        smol::unblock(move || bible_search::find(&source, &q).map(Arc::new)),
                        move |r| event(BibleFound(id, r)),
                    );
                }
            }
            BibleFound(id, result) if id == d.request => {
                if let Some(Dialog::BibleSearch(s)) = &mut d.dialog {
                    s.loading = false;
                    match result {
                        Ok(r) => s.results = Some(r),
                        Err(e) => d.dialog = Some(Dialog::Failure(e)),
                    }
                }
            }
            BiblePage(tab, page) => {
                if let Some(Dialog::BibleSearch(s)) = &mut d.dialog {
                    s.tab = tab;
                    s.page = page;
                    return scrollable::snap_to(
                        scrollable::Id::new("bible-results"),
                        scrollable::RelativeOffset::START,
                    );
                }
            }
            BibleHit(index) => {
                if let Some(Dialog::BibleSearch(s)) = &d.dialog {
                    if let Some(hit) = s.results.as_ref().and_then(|r| r.hits.get(index)) {
                        let msg = if let Some(r) = hit.verse {
                            Msg::Bible(self.hub.passage.path.clone(), r)
                        } else {
                            Msg::Supplement(hit.section)
                        };
                        d.dialog = None;
                        return self.update(msg);
                    }
                }
            }
            ChapterAudio => {
                if self.screen == Screen::Bible && self.reading() && self.hub.supplement.is_none() {
                    let p = &self.hub.passage;
                    self.dashboard.dialog = Some(Dialog::ChapterAudio(saved_chapter(
                        self.bible_language(),
                        p.book,
                        p.chapter,
                    )));
                }
            }
            ChapterAction(action) if matches!(d.dialog, Some(Dialog::ChapterAudio(_))) => {
                d.request += 1;
                let id = d.request;
                d.dialog = Some(Dialog::Loading);
                let lang = self.bible_language().to_owned();
                let (book, chapter) = (self.hub.passage.book, self.hub.passage.chapter);
                return Task::perform(
                    smol::unblock(move || chapter_track(lang, book, chapter)),
                    move |r| event(ChapterReady(id, action, r)),
                );
            }
            ChapterReady(id, action, result)
                if id == d.request && matches!(d.dialog, Some(Dialog::Loading)) =>
            {
                match result {
                    Ok(track) => {
                        let card = Arc::new(Card::new(
                            track.title,
                            String::new(),
                            Target::Recording {
                                url: track.asset.url,
                                name: track.name,
                                checksum: track.asset.checksum,
                            },
                        ));
                        return self.video_event(match action {
                            AudioAction::Play => player::Control::Stream(card),
                            AudioAction::Download => player::Control::Save(card),
                        });
                    }
                    Err(e) => d.dialog = Some(Dialog::Failure(e)),
                }
            }
            ShareBible => {
                d.notice = "Link copied to clipboard".into();
                return iced::clipboard::write(self.bible_link());
            }
            DailyMenu => d.dialog = Some(Dialog::DailyMenu),
            DailyTextSettings => d.dialog = Some(Dialog::DailyTextSettings),
            ShareDaily => {
                d.dialog = None;
                d.notice = "Link copied to clipboard".into();
                return iced::clipboard::write(format!(
                    "https://www.jw.org/finder?wtlocale={}&alias=daily-text&date={}",
                    self.hub.store.lang, self.hub.date
                ));
            }
            History => d.dialog = Some(Dialog::History),
            ClearHistory => d.dialog = Some(Dialog::ClearHistory),
            Forget(path) => {
                self.prefs.forget(path.as_ref());
                self.prefs.save();
                d.dialog = Some(Dialog::History)
            }
            Resume(path) => {
                d.dialog = None;
                let pos = self
                    .prefs
                    .positions
                    .iter()
                    .find(|(p, _)| p == &path)
                    .map(|(_, i)| *i);
                return self.update(Msg::File(Some(path), pos));
            }
            ReferenceArt(id, art)
                if id == d.request && matches!(d.dialog, Some(Dialog::Reference(_))) =>
            {
                d.reference_art = art
            }
            ReferenceBanner => {
                if let Some(Dialog::Reference(p)) = &d.dialog {
                    if p.target.local.is_some() {
                        return self.dashboard_event(ReferenceOpen);
                    }
                    d.reference_state = ReferenceState::Confirm;
                }
            }
            ReferenceCancel => d.reference_state = ReferenceState::Ready,
            ReferenceVerse(r, end) => {
                d.dialog = None;
                return self.update(Msg::Range(r, end));
            }
            ReferenceOpen => {
                let Some(Dialog::Reference(p)) = &d.dialog else {
                    return Task::none();
                };
                if matches!(d.reference_state, ReferenceState::Opening) {
                    return Task::none();
                }
                let target = p.target.clone();
                d.reference_state = ReferenceState::Opening;
                d.request += 1;
                let id = d.request;
                return Task::perform(smol::unblock(move || target.open()), move |r| {
                    event(ReferenceReady(id, r))
                });
            }
            ReferenceReady(id, result)
                if id == d.request && matches!(d.dialog, Some(Dialog::Reference(_))) =>
            {
                match result {
                    Ok((book, index)) => {
                        d.dialog = None;
                        d.reference_art = None;
                        self.open_contents = true;
                        return self.update(Msg::Loaded(Ok(book), index));
                    }
                    Err(e) => d.reference_state = ReferenceState::Error(e),
                }
            }
            Follow(link) => {
                d.reference_art = None;
                d.reference_state = ReferenceState::Ready;
                d.request += 1;
                let id = d.request;
                d.dialog = Some(Dialog::Loading);
                let lang = self.hub.store.lang.clone();
                let book = if self.screen == Screen::Read {
                    self.book.clone()
                } else {
                    None
                };
                return Task::perform(
                    smol::unblock(move || reference::resolve(&link, &lang, book)),
                    move |r| event(Resolved(id, r)),
                );
            }
            Resolved(id, result)
                if id == d.request && matches!(d.dialog, Some(Dialog::Loading)) =>
            {
                d.dialog = Some(match result {
                    Ok(reference::ResultLink::Article(p)) => {
                        let card = Card::new(
                            p.title.clone(),
                            p.art.clone(),
                            p.target
                                .local
                                .clone()
                                .map(Target::Local)
                                .unwrap_or_else(|| Target::Edition(p.target.code.clone())),
                        );
                        d.dialog = Some(Dialog::Reference(p));
                        return Task::perform(
                            smol::unblock(move || catalog::shelf_artwork(card, false)),
                            move |img| event(ReferenceArt(id, img)),
                        );
                    }
                    Ok(reference::ResultLink::Media(c)) => Dialog::MediaChoice(c),
                    Err(e) => Dialog::Failure(e),
                })
            }
            Alert(id, a) if id == d.id => d.alert = a,
            Refresh => return self.feeds(true),
            Row(id, r, result) if id == d.id => match result {
                Ok((v, _)) => {
                    d.status[r] = if v.is_empty() {
                        "No recent items in this language.".into()
                    } else {
                        String::new()
                    };
                    d.rows[r] = v;

                    return d.picture(r, 0);
                }
                Err(_) => d.status[r] = "Unavailable. Use Refresh to try again.".into(),
            },
            Pic(id, r, i, image_key, pic) if id == d.id => {
                if let (Some(img), Some(c)) = (pic, d.rows[r].get(i)) {
                    if key(c) != image_key {
                        return Task::none();
                    }
                    d.images.insert(image_key, img);
                }
                return d.picture(r, i + 1);
            }
            Choice(c) => {
                d.dialog = Some(Dialog::MediaChoice(c));
                d.notice.clear()
            }
            AskRemove => {
                if let Some(Dialog::Menu(c)) = &d.dialog {
                    if let Some(path) = c.downloaded(&self.hub.store.lang) {
                        d.dialog = Some(Dialog::RemoveDownload(c.clone(), path));
                    } else {
                        d.notice = "Download unavailable.".into()
                    }
                }
            }
            RemoveDownload => {
                let Some(Dialog::RemoveDownload(c, path)) = &d.dialog else {
                    return Task::none();
                };
                let path = path.clone();
                if self.transfer
                    || self.busy
                    || c.downloaded(&self.hub.store.lang).as_ref() != Some(&path)
                {
                    d.dialog = None;
                    self.error = Some("Download unavailable or busy. Please try again.".into());
                    return Task::none();
                }
                d.dialog = None;
                if let Err(e) = std::fs::remove_file(&path) {
                    self.error = Some(format!("Could not remove download. {e}"));
                    return Task::none();
                }
                let store = &mut self.hub.store;
                store.items.retain(|i| i.path != path);
                store.meetings.retain(|p| p != &path);
                store.local_days.retain(|_, p| p != &path);
                store
                    .favorites
                    .retain(|c| !matches!(&c.target,Target::Local(p)|Target::Play(p) if p==&path));
                if store.preferred == path {
                    store.preferred.clear()
                }
                if self.hub.passage.path == path {
                    self.hub.passage = Default::default();
                }
                let reading = self.book.as_ref().is_some_and(|b| b.path == path);
                if reading {
                    self.book = None;
                    self.article = None;
                    self.answers.clear();
                }
                d.notice = "Download removed from this device.".into();
                self.save();
                if reading
                    && matches!(
                        self.screen,
                        Screen::Read | Screen::Gallery | Screen::Contents
                    )
                {
                    self.screen = Screen::Publications;
                    self.shelf.tab = catalog::Tab::Downloaded;
                    self.shelf.trail.clear();
                }
                if self.screen == Screen::Publications
                    && matches!(
                        self.shelf.tab,
                        catalog::Tab::Downloaded | catalog::Tab::Updates
                    )
                {
                    return self.load_shelf(false);
                }
            }
            Menu(c) => {
                d.notice.clear();
                d.dialog = Some(Dialog::Menu(c))
            }
            List(c) => d.dialog = Some(Dialog::List(c)),
            Close => {
                d.reference_art = None;
                d.dialog = None;
                d.notice.clear()
            }
            Share(c) => {
                let url = c.link();
                if !url.is_empty() {
                    d.notice = "Link copied to clipboard".into();
                    return iced::clipboard::write(url);
                }
            }
            Favorite(c) => {
                d.notice.clear();
                let f = &mut self.hub.store.favorites;
                if let Some(i) = f.iter().position(|v| same(v, &c)) {
                    f.remove(i);
                } else {
                    f.insert(0, (*c).clone())
                }
                d.dialog = None;
                d.rows[0] = f.clone();
                let task = d.picture(0, 0);
                self.save();
                return task;
            }
            BibleLanguages => {
                let lang = self.bible_language().to_owned();
                let d = &mut self.dashboard;
                d.request += 1;
                let id = d.request;
                d.chosen = lang;
                d.scroll = 0;
                d.filter.clear();
                d.notice = "Loading Bible languages…".into();
                d.languages.clear();
                d.language_groups = Default::default();
                d.dialog = Some(Dialog::BibleLanguages(Default::default()));
                let items = self
                    .hub
                    .store
                    .items
                    .iter()
                    .filter(|i| i.bible)
                    .cloned()
                    .collect();
                return Task::perform(
                    smol::unblock(move || {
                        catalog::bibles::load(items)
                            .map(|(list, options)| (list, Arc::new(options)))
                    }),
                    move |result| event(BibleOptions(id, result)),
                );
            }
            BibleOptions(id, result)
                if id == d.request && matches!(d.dialog, Some(Dialog::BibleLanguages(_))) =>
            {
                d.notice.clear();
                match result {
                    Ok((list, options)) => {
                        d.languages = list;
                        d.dialog = Some(Dialog::BibleLanguages(options));
                        d.index_languages(&self.hub.store.lang);
                    }
                    Err(e) => d.dialog = Some(Dialog::Failure(e)),
                }
            }
            BibleLanguage(code) => {
                if let Some(Dialog::BibleLanguages(options)) = &d.dialog {
                    if let Some(rows) = options.by_language.get(&code) {
                        if let [only] = rows.as_slice() {
                            let card = Arc::new(only.clone());
                            return self.dashboard_event(SelectBible(card));
                        }
                        d.dialog = Some(Dialog::Translations(options.clone(), code));
                    }
                }
            }
            BibleBack => {
                if let Some(Dialog::Translations(options, _)) = &d.dialog {
                    d.dialog = Some(Dialog::BibleLanguages(options.clone()));
                    d.scroll = 0;
                }
            }
            SelectBible(card) => {
                if self.transfer || self.busy {
                    d.dialog = Some(Dialog::Failure("Another item is loading.".into()));
                    return Task::none();
                }
                let p = &self.hub.passage;
                let reference = if self.hub.supplement.is_none() && p.chapter > 0 {
                    Reference(p.book, p.chapter, p.selected.unwrap_or(-1))
                } else {
                    Reference(0, 0, 0)
                };
                let items = self.hub.store.items.clone();
                d.request += 1;
                let id = d.request;
                self.transfer = true;
                d.dialog = Some(Dialog::OpeningBible(format!(
                    "{}…",
                    if matches!(card.target, Target::Local(_)) {
                        "Opening Bible"
                    } else {
                        "Downloading Bible"
                    }
                )));
                return Task::perform(
                    smol::unblock(move || {
                        let path = match &card.target {
                            Target::Local(path) => path.clone(),
                            _ => download(card.code(), &card.lang, false)?,
                        };
                        let source = Publication::load(path.clone())?;
                        let item = {
                            let book = source.source.lock().map_err(|_| "Bible unavailable")?;
                            Item::from(&book, path)
                        };
                        if !item.bible {
                            return Err("This publication has no Bible text.".into());
                        }
                        let passage = bible_from(source.clone(), reference, items)
                            .or_else(|_| bible_from(source, Reference(0, 0, 0), vec![]))?;
                        Ok((item, Arc::new(passage)))
                    }),
                    move |r| event(BibleOpened(id, r)),
                );
            }
            BibleOpened(id, result) => {
                self.transfer = false;
                if d.request != id || !matches!(d.dialog, Some(Dialog::OpeningBible(_))) {
                    return Task::none();
                }
                match result {
                    Ok((item, passage)) => {
                        d.dialog = None;
                        self.hub.close();
                        self.pending_section = None;
                        self.hub.store.register(item);
                        self.save();
                        return self.update(Msg::Passage(Ok(passage), false));
                    }
                    Err(e) => d.dialog = Some(Dialog::Failure(e)),
                }
            }
            Languages(c) => {
                d.request += 1;
                let id = d.request;
                d.chosen = c
                    .as_ref()
                    .map(|c| c.lang.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| self.hub.store.lang.clone());
                d.scroll = 0;
                d.filter.clear();
                d.notice = "Loading languages…".into();
                d.languages.clear();
                d.language_groups = Default::default();
                d.dialog = Some(Dialog::Languages(c.clone()));
                return Task::perform(
                    smol::unblock(move || catalog::languages(c.map(|v| (*v).clone()))),
                    move |res| event(Choices(id, res)),
                );
            }
            Choices(id, res)
                if d.request == id && matches!(d.dialog, Some(Dialog::Languages(_))) =>
            {
                match res {
                    Ok(v) => {
                        d.languages = v;
                        d.index_languages(&self.hub.store.lang);
                        d.notice.clear()
                    }
                    Err(e) => d.notice = e,
                }
            }
            Scroll(i) => d.scroll = i,
            Filter(q) => {
                d.filter = q;
                d.index_languages(&self.hub.store.lang);
                return scrollable::snap_to(
                    scrollable::Id::new("languages"),
                    scrollable::RelativeOffset::START,
                );
            }
            Choose(code) => d.chosen = code,
            Done if matches!(d.dialog, Some(Dialog::BibleLanguages(_))) => {
                if let Some(&i) = d.language_groups.iter().flatten().next() {
                    let code = d.languages[i].code.clone();
                    return self.dashboard_event(BibleLanguage(code));
                }
            }
            Done => {
                let code = d.chosen.clone();
                if !d.languages.iter().any(|l| l.code == code) {
                    return Task::none();
                }
                let Some(Dialog::Languages(item)) = d.dialog.take() else {
                    return Task::none();
                };
                d.notice.clear();
                if let Some(c) = item {
                    let mut copy = (*c).clone();
                    if copy.lang != code {
                        if !copy.code().is_empty() {
                            copy.target = Target::Edition(copy.code().to_string())
                        }
                        copy.lang = code;
                        if !copy.media_key.is_empty() {
                            if self.transfer {
                                return Task::none();
                            }
                            self.transfer = true;
                            return Task::perform(
                                smol::unblock(move || catalog::translate(&copy)),
                                |result| event(Translated(result)),
                            );
                        }
                        copy.link.clear();
                    }
                    return self.dashboard_event(Open(Arc::new(copy), None));
                }
                if let Some(l) = d.languages.iter().find(|l| l.code == code) {
                    self.hub.store.language_name = l.title().to_string()
                }
                self.hub.lang = code;
                self.shelf.trail.clear();
                let task = self.update(Msg::Apply);
                if self.screen == Screen::Meetings {
                    return Task::batch([task, self.week_event(meetings::Action::Move(0))]);
                }
                if self.screen == Screen::Publications {
                    return Task::batch([task, self.load_shelf(false)]);
                }
                return task;
            }
            Translated(result) => {
                self.transfer = false;
                match result {
                    Ok(c) if self.player_open() => {
                        let stream = self.player.as_ref().unwrap().streaming();
                        return self.open_source(Arc::new(c), None, stream);
                    }
                    Ok(c) => return self.dashboard_event(Open(Arc::new(c), None)),
                    Err(e) => self.error = Some(e),
                }
            }
            Open(c, list) => {
                d.dialog = None;
                d.notice.clear();
                if !c.media_key.is_empty() || c.track().is_some() {
                    if list.is_none() {
                        return self.dashboard_event(Choice(c));
                    }
                    if c.track().is_none() || c.track().is_some_and(|t| t.name.ends_with(".mp4")) {
                        return self.video_open(c, list);
                    }
                }
                if self.transfer || self.busy {
                    self.error = Some("Another item is loading.".into());
                    return Task::none();
                }
                self.transfer = true;
                let screen = self.screen;
                let video = c.track().is_some() || matches!(c.target, Target::Play(_));
                return Task::perform(
                    smol::unblock(move || {
                        if let Some(p) = c.path(&c.lang).filter(|p| p.is_file()) {
                            return Ok(p);
                        }
                        if let Some(track) = c.track() {
                            let path = media(track)?;
                            catalog::remember(&c, &path);
                            return Ok(path);
                        }
                        download(c.code(), &c.lang, false)
                    }),
                    move |result| event(Finished(result, list.clone(), video, screen)),
                );
            }
            Finished(result, list, video, screen) => {
                self.transfer = false;
                match result {
                    Err(e) => self.error = Some(e),
                    Ok(p) => {
                        if let Some(name) = list {
                            let paths = self.hub.store.lists.entry(name.clone()).or_default();
                            if !paths.contains(&p) {
                                paths.push(p)
                            }
                            d.notice = format!("Saved to {name}");
                            self.save()
                        } else if self.screen == screen && !self.busy {
                            if video {
                                return self.update(Msg::Launch(p));
                            }

                            return self.update(Msg::File(Some(p), None));
                        }
                    }
                }
            }
            Media => {
                self.shelf.tab = catalog::Tab::Video;
                self.shelf.trail.clear();
                return self.update(Msg::Go(Screen::Publications));
            }
            _ => {}
        }
        Task::none()
    }
}

#[test]
fn language_index_groups_and_filters_without_changing_selection() {
    let mut d = Dashboard {
        chosen: "O".into(),
        scroll: 240,
        languages: ["G", "O", "E", "F"]
            .into_iter()
            .map(|code| Language {
                code: code.into(),
                name: code.into(),
                native: if code == "O" {
                    "Nederlands".into()
                } else {
                    "".into()
                },
            })
            .collect(),
        ..Default::default()
    };
    d.index_languages("F");
    assert_eq!(d.language_groups, [vec![1, 2, 3], vec![0]]);
    d.filter = "NEDER".into();
    d.index_languages("F");
    assert_eq!(d.language_groups, [vec![1], vec![]]);
    assert_eq!(d.scroll, 0);
    assert_eq!(d.chosen, "O");
}

#[test]
#[ignore = "requires an empty temporary XDG_DATA_HOME"]
fn download_controls() {
    use std::fs;
    let root = PathBuf::from(std::env::var_os("XDG_DATA_HOME").unwrap())
        .canonicalize()
        .unwrap();
    assert!(root.starts_with(std::env::temp_dir()) && dir().starts_with(&root) && !dir().exists());
    let mut app = App::new(Prefs::default());
    app.screen = Screen::Meetings;
    let mut issue = Card::new(
        "Study".into(),
        String::new(),
        Target::Edition("w-202610".into()),
    );
    issue.lang = "O".into();
    let issue = Arc::new(issue);
    app.week.rows.push(meetings::Row {
        card: issue.clone(),
        section: None,
        picture: None,
    });
    let _ = app.week_event(meetings::Action::Open(0));
    assert!(!app.transfer);
    let path = issue.path("O").unwrap();
    app.hub.store.items.push(Item {
        path: path.clone(),
        ..Default::default()
    });
    app.hub.store.answers.insert("test".into(), "note".into());
    let audio = dir().join("media/test.mp3");
    let video = dir().join("media/test.mp4");
    for (c, file) in [
        (issue, path.clone()),
        (
            Arc::new(Card::new(
                String::new(),
                String::new(),
                Target::Play(audio.clone()),
            )),
            audio,
        ),
        (
            Arc::new(Card::new(
                String::new(),
                String::new(),
                Target::Play(video.clone()),
            )),
            video,
        ),
    ] {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, b"test").unwrap();
        for confirm in [false, true] {
            let _ = app.dashboard_event(Event::Menu(c.clone()));
            let _ = app.dashboard_event(Event::AskRemove);
            assert!(matches!(
                app.dashboard.dialog,
                Some(Dialog::RemoveDownload(..))
            ));
            let _ = app.dashboard_event(if confirm {
                Event::RemoveDownload
            } else {
                Event::Close
            });
            assert_eq!(file.exists(), !confirm);
        }
    }
    assert!(app.hub.store.items.is_empty());
    assert_eq!(app.hub.store.answers["test"], "note");
    let external = root.join("external.jwpub");
    fs::write(&external, b"test").unwrap();
    assert!(
        Card::new(String::new(), String::new(), Target::Local(external))
            .downloaded("O")
            .is_none()
    );
}
