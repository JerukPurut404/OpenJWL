#![cfg_attr(not(target_os = "android"), forbid(unsafe_code))]
#![deny(unsafe_op_in_unsafe_fn)]
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[cfg(target_os = "android")]
#[path = "../../android/platform.rs"]
mod android;
#[cfg(target_os = "android")]
use android as rfd;
mod exchange;
mod formatted;
mod meetings;
mod player;
#[cfg(target_os = "linux")]
mod presentation;
mod reading;
mod reference;
use reading::StudyList;
static MEDIA_DIR: std::sync::RwLock<Option<PathBuf>> = std::sync::RwLock::new(None);
fn set_media(folder: Option<PathBuf>) {
    *MEDIA_DIR.write().unwrap() = folder;
}
fn media_dir() -> PathBuf {
    MEDIA_DIR
        .read()
        .unwrap()
        .clone()
        .unwrap_or_else(|| dir().join("media"))
}
static BLOCK_CELL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn blocked_cell() -> bool {
    BLOCK_CELL.load(std::sync::atomic::Ordering::Relaxed) && cellular()
}
fn cellular() -> bool {
    std::process::Command::new("nmcli")
        .args(["-t", "-f", "TYPE", "connection", "show", "--active"])
        .output()
        .is_ok_and(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .any(|typ| matches!(typ, "gsm" | "cdma"))
        })
}
static OFFLINE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn offline() -> bool {
    OFFLINE.load(std::sync::atomic::Ordering::Relaxed)
}
mod bible_search;
mod catalog;
mod content;
mod dashboard;
mod extensions;
mod hub;
mod shelf;
use content::*;
use hub::*;
use openjwl_jwpub::reader::Reference;
mod library;
mod selectable;
mod view;
use iced::{
    keyboard::{self, key::Named, Key},
    widget::scrollable,
    Size, Task, Theme,
};
use library::*;
use std::{path::PathBuf, sync::Arc};
#[derive(Clone, Copy, Debug, PartialEq)]
enum Screen {
    Daily,
    Bible,
    Publications,
    Meetings,
    Music,
    Search,
    Online,
    Study,
    Home,
    Contents,
    Gallery,
    Stars,

    Settings,
    Read,
}
struct App {
    #[cfg(target_os = "linux")]
    presentation: presentation::Presentation,
    answers: std::collections::HashMap<String, iced::widget::text_editor::Content>,
    preview: Option<Arc<exchange::Preview>>,
    extensions: extensions::Extensions,
    week: meetings::Week,
    player: Option<player::Player>,
    dashboard: dashboard::Dashboard,
    open_contents: bool,
    transfer: bool,
    shelf: shelf::Shelf,
    pending_section: Option<usize>,
    window_width: f32,
    window_height: f32,
    more: bool,

    hub: Hub,
    book: Option<Arc<Publication>>,
    article: Option<Arc<Article>>,
    index: usize,
    screen: Screen,

    prefs: Prefs,
    busy: bool,
    error: Option<String>,
}
#[derive(Clone)]
enum Msg {
    #[cfg(target_os = "linux")]
    Present(presentation::Event),
    Choice(String, Option<String>),
    Answer(String, iced::widget::text_editor::Action),
    Exchange(exchange::Action),
    Week(meetings::Action),
    Video(player::Control),
    ImportExtension(&'static str),
    ExtensionFile(&'static str, Option<PathBuf>),
    ReaderTheme(String),
    ExtensionChoice(String, String),
    RunPlugin(String, String),
    ReloadExtensions,
    ReaderPlugin(String, bool),
    Setting(u8),
    Dashboard(dashboard::Event),
    Shelf(shelf::Action),
    Resized(Size),
    More,

    Tab(usize),
    Supplement(usize),
    SupplementReady(usize, Res<Arc<Article>>),
    Audio(i64, String),

    Range(Reference, i64),

    Tracks(Res<Vec<Track>>),

    Locate(Mark),
    Full,
    Tick,
    Day(u64, Res<Day>),

    Refresh,
    PickFolder,
    Folder(Option<PathBuf>),
    Apply,
    Code(String),
    Download(String),
    Downloaded(Res<PathBuf>),
    Bible(PathBuf, Reference),
    Cite(Reference),
    Passage(Res<Arc<Passage>>, bool),
    Close,
    Jump,
    Query(String),
    Search,
    Found(Vec<Hit>),
    Filter(String),
    Meeting(PathBuf),
    Edit(Mark),
    Highlight(Mark),
    Paint(usize),
    CancelHighlight,
    SelectText(Mark, usize, usize, usize),
    Note(iced::widget::text_editor::Action),
    NoteTitle(String),
    StudyList(StudyList),
    StudyTag(Option<String>),
    ConfirmRemove(bool),
    Escape,
    TextSize,
    Photo(Option<iced::widget::image::Handle>),
    StudyPane,
    BackReference,
    NewNote,
    ToggleTagForm,
    TagName(String),
    CreateTag,
    StudyOverview,
    CreatePlaylist,
    OpenPlaylist(String),
    Bookmarks,
    SetSize(u16),
    Tags(String),
    Color(usize),
    Bookmark,
    Save,
    Remove,
    Playlist(String),
    AddMedia,
    Media(Vec<PathBuf>),
    RemoveTrack(usize),
    Up(usize),
    Launch(PathBuf),
    Library,
    Go(Screen),
    Open,
    File(Option<PathBuf>, Option<usize>),
    Loaded(Result<Arc<Publication>, String>, Option<usize>),
    Read(usize),
    Ready(Result<Arc<Article>, String>, usize),
    Step(i32),
    Star,

    Reload,
    Dismiss,
}
impl std::fmt::Debug for Msg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::mem::discriminant(self).fmt(f)
    }
}
fn main() -> iced::Result {
    let application = iced::application("OpenJWL", App::update, App::view);
    // fontdb does not scan Android's system fonts. Load the common faces
    // directly, without copying fonts into the APK.
    #[cfg(target_os = "android")]
    let application = [
        "Roboto-Regular.ttf",
        "Roboto-Bold.ttf",
        "Roboto-Italic.ttf",
        "RobotoStatic-Regular.ttf",
        "RobotoStatic-Bold.ttf",
        "Roboto-Regular-VariableFont_wdth,wght.ttf",
        "NotoSerif-Regular.ttf",
        "NotoSerif-Bold.ttf",
        "NotoSansSymbols-Regular-Subsetted.ttf",
    ]
    .iter()
    .filter_map(|name| std::fs::read(std::path::Path::new("/system/fonts").join(name)).ok())
    .fold(
        application.default_font(iced::Font::with_name("Roboto")),
        |app, font| app.font(font),
    );
    application
        .theme(|app| app.extensions.theme.clone())
        .window(iced::window::Settings {
            size: Size::new(1067., 800.),
            min_size: Some(Size::new(320., 240.)),
            ..Default::default()
        })
        .subscription(|app| {
            iced::Subscription::batch([
                #[cfg(target_os = "linux")]
                if app.hub.store.second_screen {
                    iced::time::every(std::time::Duration::from_secs(1))
                        .map(|_| Msg::Present(presentation::Event::Refresh))
                } else {
                    iced::Subscription::none()
                },
                if app.player.is_some() {
                    iced::time::every(std::time::Duration::from_millis(150))
                        .map(|_| Msg::Video(player::Control::Tick))
                } else {
                    iced::Subscription::none()
                },
                iced::time::every(std::time::Duration::from_secs(30)).map(|_| Msg::Tick),
                iced::event::listen_with(|e, _, _| match e {
                    iced::Event::Window(
                        iced::window::Event::Opened { size, .. }
                        | iced::window::Event::Resized(size),
                    ) => Some(Msg::Resized(size)),
                    iced::Event::Window(iced::window::Event::FileDropped(p)) => {
                        Some(Msg::File(Some(p), None))
                    }
                    _ => None,
                }),
                if app.player.as_ref().is_some_and(|p| p.fullscreen)
                    && app.dashboard.dialog.is_none()
                {
                    iced::event::listen_with(|event, _, _| match event {
                        iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                            Some(Msg::Video(player::Control::Pointer(position.y)))
                        }
                        _ => None,
                    })
                } else {
                    iced::Subscription::none()
                },
                if app.player_open() && app.dashboard.dialog.is_none() {
                    keyboard::on_key_press(|key, _| {
                        use player::Control as C;
                        Some(Msg::Video(match key {
                            Key::Named(Named::Space) => C::Toggle,
                            Key::Character(c) if c == "f" => C::Fullscreen,
                            Key::Character(c) if c == "m" => C::Mute,
                            _ => return None,
                        }))
                    })
                } else {
                    iced::Subscription::none()
                },
                keyboard::on_key_press(|k, m| match k {
                    Key::Named(Named::ArrowRight) => Some(Msg::Step(1)),
                    Key::Named(Named::ArrowLeft) => Some(Msg::Step(-1)),
                    Key::Named(Named::Escape) => Some(Msg::Escape),
                    Key::Character(c) if c == "o" && m.command() => Some(Msg::Open),
                    _ => None,
                }),
            ])
        })
        .run_with(|| {
            let prefs = Prefs::load();
            let path = std::env::args_os()
                .nth(1)
                .map(PathBuf::from)
                .or_else(|| prefs.recent.iter().find(|p| p.is_file()).cloned());
            let mut app = App::new(prefs);
            set_media(app.hub.store.media_dir.clone());
            BLOCK_CELL.store(
                app.hub.store.block_cell,
                std::sync::atomic::Ordering::Relaxed,
            );
            OFFLINE.store(app.hub.store.offline, std::sync::atomic::Ordering::Relaxed);
            let task = if let Some(video) = path.as_ref().filter(|p| player::playable(p)) {
                app.local_video(video.clone())
            } else {
                app.update(Msg::File(path, None))
            };
            if !app.busy {
                app.open_contents = true;
            }
            let daily = app.hub.load_day(false);
            let feeds = app.feeds(false);
            (app, Task::batch([task, daily, feeds]))
        })
}
impl App {
    fn player_open(&self) -> bool {
        self.player.as_ref().is_some_and(|p| !p.mini)
    }
    fn new(prefs: Prefs) -> Self {
        let hub = Hub::new();
        Self {
            #[cfg(target_os = "linux")]
            presentation: Default::default(),
            answers: Default::default(),
            preview: None,
            extensions: extensions::Extensions::load(
                &hub.store.reader_theme,
                &hub.store.reader_plugins,
                &hub.store.extension_options,
            ),
            week: Default::default(),
            player: None,
            dashboard: Default::default(),
            open_contents: std::env::args_os().nth(1).is_some(),
            transfer: false,
            shelf: Default::default(),
            pending_section: None,
            window_width: 1067.,
            window_height: 800.,
            more: false,

            hub,
            prefs,
            article: None,
            index: 0,
            book: None,
            screen: Screen::Home,

            busy: false,
            error: None,
        }
    }
    fn display_article(&mut self, article: Arc<Article>) {
        self.answers.clear();
        for part in article.iter() {
            if let Piece::Answer(key, _) = part {
                self.answers.insert(
                    key.clone(),
                    iced::widget::text_editor::Content::with_text(
                        self.hub.store.answers.get(key).map_or("", String::as_str),
                    ),
                );
            }
        }
        self.article = Some(article);
    }
    fn reload_extensions(&mut self) {
        self.extensions = extensions::Extensions::configured(
            &self.extensions.theme_id,
            &self.extensions.enabled.join(","),
            &self.hub.store.extension_options,
        );
    }
    fn update(&mut self, msg: Msg) -> Task<Msg> {
        if self.dashboard.drawer {
            match &msg {
                Msg::Escape => {
                    self.dashboard.drawer = false;
                    return Task::none();
                }
                Msg::Go(_)
                | Msg::Dashboard(dashboard::Event::Media)
                | Msg::Shelf(shelf::Action::Refresh)
                | Msg::Open
                | Msg::Download(_)
                | Msg::StudyOverview => self.dashboard.drawer = false,
                _ => {}
            }
        }
        if matches!(
            msg,
            Msg::Edit(_)
                | Msg::Go(_)
                | Msg::Read(_)
                | Msg::StudyPane
                | Msg::Bible(..)
                | Msg::Supplement(_)
                | Msg::Tab(_)
                | Msg::File(..)
                | Msg::Cite(_)
                | Msg::Range(..)
                | Msg::NewNote
                | Msg::Locate(_)
        ) {
            self.hub.highlight = None;
        }
        if self.hub.draft.is_some()
            && matches!(
                msg,
                Msg::Edit(_)
                    | Msg::Highlight(_)
                    | Msg::SelectText(..)
                    | Msg::NewNote
                    | Msg::Exchange(_)
                    | Msg::StudyOverview
                    | Msg::OpenPlaylist(_)
                    | Msg::Dashboard(dashboard::Event::Media)
                    | Msg::Go(_)
                    | Msg::Jump
                    | Msg::Cite(_)
                    | Msg::Range(..)
                    | Msg::StudyPane
                    | Msg::Bookmarks
                    | Msg::Bible(..)
                    | Msg::Tab(_)
                    | Msg::Read(_)
                    | Msg::File(..)
                    | Msg::Photo(Some(_))
                    | Msg::Locate(_)
                    | Msg::Open
                    | Msg::Library
                    | Msg::Supplement(_)
            )
        {
            self.error = Some("Save or cancel the open note before moving on.".into());
            return Task::none();
        }
        match msg {
            #[cfg(target_os = "linux")]
            Msg::Present(event) => return self.present(event),
            Msg::Escape if self.dashboard.dialog.is_some() => {
                return self.dashboard_event(dashboard::Event::Close);
            }
            Msg::Escape if self.hub.highlight.is_some() => {
                self.hub.highlight = None;
                return Task::none();
            }
            Msg::Escape if self.preview.is_some() => {
                self.preview = None;
                return reset();
            }
            Msg::Escape if self.hub.photo.is_some() => {
                return self.update(Msg::Photo(None));
            }
            Msg::Escape if !self.hub.trail.is_empty() && self.hub.draft.is_none() => {
                return self.update(Msg::BackReference)
            }
            Msg::Escape if self.player_open() => {
                let p = self.player.as_ref().unwrap();
                return self.video_event(if p.settings {
                    player::Control::Settings
                } else if p.fullscreen {
                    player::Control::Fullscreen
                } else {
                    player::Control::Close
                });
            }
            Msg::Escape => {
                let action = if self.hub.draft.is_some() || self.hub.study {
                    Msg::Close
                } else if self.hub.text_size {
                    Msg::TextSize
                } else if self.screen == Screen::Read {
                    Msg::Go(Screen::Contents)
                } else if self.screen == Screen::Bible && self.hub.supplement.is_some() {
                    Msg::Tab(self.hub.tab)
                } else if self.screen == Screen::Bible && self.hub.passage.chapter > 0 {
                    Msg::Bible(
                        self.hub.passage.path.clone(),
                        Reference(self.hub.passage.book, 0, -1),
                    )
                } else {
                    Msg::Go(Screen::Home)
                };
                return self.update(action);
            }
            Msg::Week(a) => return self.week_event(a),
            Msg::Video(c) => return self.video_event(c),
            Msg::Step(n) if self.player_open() && self.dashboard.dialog.is_none() => {
                return self.video_event(player::Control::Skip(if n < 0 { -5. } else { 15. }))
            }
            Msg::File(Some(path), None) if player::playable(&path) => {
                return self.local_video(path)
            }
            Msg::Go(Screen::Home) if self.player_open() && self.dashboard.dialog.is_none() => {
                return self.video_event(player::Control::Close)
            }
            Msg::Go(_) | Msg::Library if self.player_open() => {
                let restore = self.video_event(player::Control::Close);
                return Task::batch([restore, self.update(msg)]);
            }
            Msg::Dashboard(e) => return self.dashboard_event(e),
            Msg::Step(_)
                if self.dashboard.dialog.is_some()
                    || self.hub.draft.is_some()
                    || self.hub.photo.is_some() =>
            {
                return Task::none()
            }
            Msg::Go(Screen::Home) if self.dashboard.dialog.is_some() => {
                return self.dashboard_event(dashboard::Event::Close)
            }
            Msg::Shelf(
                a @ (shelf::Action::Saved(..)
                | shelf::Action::Loaded(..)
                | shelf::Action::Image(..)),
            ) => return self.shelf_action(a),
            Msg::Resized(w) => {
                self.window_width = w.width;
                self.window_height = w.height;
                return Task::none();
            }
            Msg::Day(id, day) => {
                if id == self.hub.serial {
                    self.hub.day = Some(day)
                }
                return Task::none();
            }
            Msg::Tick => {
                let today = chrono::Local::now().date_naive();
                if self.hub.today != today {
                    let follow = self.hub.date == self.hub.today;
                    self.hub.today = today;
                    if follow {
                        return Task::batch([self.hub.change_day(0), self.feeds(true)]);
                    }
                }
                return Task::none();
            }
            _ => {}
        }
        if self.hub.working.is_some()
            && !matches!(
                msg,
                Msg::Exchange(exchange::Action::Ready(_) | exchange::Action::Saved(_))
                    | Msg::Downloaded(_)
                    | Msg::Passage(..)
                    | Msg::Found(_)
                    | Msg::Tracks(_)
            )
        {
            return Task::none();
        }
        if self.busy
            && !matches!(
                msg,
                Msg::Loaded(..) | Msg::SupplementReady(..) | Msg::Ready(..) | Msg::File(..)
            )
        {
            return Task::none();
        }
        if matches!(
            msg,
            Msg::Loaded(Err(_), _)
                | Msg::Ready(Err(_), _)
                | Msg::SupplementReady(_, Err(_))
                | Msg::Passage(Err(_), _)
        ) {
            self.hub.locate = None;
        }
        self.error = None;
        if !matches!(msg, Msg::More) {
            self.more = false
        }
        match msg {
            #[cfg(target_os = "linux")]
            Msg::Present(_) => unreachable!(),
            Msg::Exchange(a) => return self.exchange(a),
            Msg::Shelf(a) => return self.shelf_action(a),
            Msg::Week(_) | Msg::Video(_) => {}
            Msg::ImportExtension(kind) => {
                return Task::perform(
                    async move {
                        rfd::AsyncFileDialog::new()
                            .add_filter("OpenJWL JSON", &["json"])
                            .pick_file()
                            .await
                            .map(|p| p.path().to_owned())
                    },
                    move |p| Msg::ExtensionFile(kind, p),
                )
            }
            Msg::ExtensionFile(kind, file) => {
                if let Some(path) = file {
                    match extensions::install(&path, kind) {
                        Err(e) => self.error = Some(e),
                        Ok(name) => {
                            self.reload_extensions();
                            self.dashboard.notice =
                                format!("Imported {name}. Select it in Display to enable it.");
                        }
                    }
                }
            }
            Msg::RunPlugin(id, action) => {
                if let Some(plugin) = self.extensions.scripts.iter().find(|p| p.id == id) {
                    match plugin.run(self, &action) {
                        Ok((_, state)) => {
                            self.hub.store.plugin_state.insert(id, state);
                            self.save();
                        }
                        Err(e) => self.error = Some(e),
                    }
                }
            }
            Msg::ReloadExtensions => self.reload_extensions(),
            Msg::ExtensionChoice(key, value) => {
                self.hub.store.extension_options.insert(key, value);
                self.reload_extensions();
                self.save();
            }
            Msg::ReaderTheme(name) => {
                self.extensions.theme_id = name;
                self.reload_extensions();
                self.hub.store.reader_theme = self.extensions.theme_id.clone();
                self.save();
            }
            Msg::ReaderPlugin(id, on) => {
                self.extensions.enabled.retain(|v| v != &id);
                if on {
                    self.extensions.enabled.push(id);
                }
                self.reload_extensions();
                self.hub.store.reader_plugins = self.extensions.enabled.join(",");
                self.save();
            }
            Msg::Setting(i) => {
                let s = &mut self.hub.store;
                match i {
                    0 => {
                        s.offline = !s.offline;
                        OFFLINE.store(s.offline, std::sync::atomic::Ordering::Relaxed)
                    }
                    #[cfg(target_os = "linux")]
                    5 => s.second_screen = !s.second_screen,
                    1 => s.start_paused = !s.start_paused,
                    2 => s.repeat = !s.repeat,
                    4 => s.no_stream_cell = !s.no_stream_cell,
                    3 => {
                        s.block_cell = !s.block_cell;
                        BLOCK_CELL.store(s.block_cell, std::sync::atomic::Ordering::Relaxed)
                    }
                    _ => {}
                }
                self.save();
                #[cfg(target_os = "linux")]
                if i == 5 {
                    return self.present(presentation::Event::Refresh);
                }
                if i == 0 {
                    return Task::batch([self.feeds(false), self.hub.load_day(false)]);
                }
            }
            Msg::Dashboard(_) | Msg::Escape => {}
            Msg::Photo(photo) => {
                self.hub.photo = photo;
                #[cfg(target_os = "linux")]
                if self.hub.store.second_screen {
                    return self.present(presentation::Event::Refresh);
                }
            }
            Msg::StudyOverview => {
                self.hub.filter.clear();
                self.hub.tag = None;
                self.hub.list = StudyList::Overview;
                return self.update(Msg::Go(Screen::Study));
            }
            Msg::Bookmarks => {
                self.hub.filter.clear();
                self.hub.tag = None;
                self.hub.list = StudyList::Bookmarks;
                return self.update(Msg::Go(Screen::Study));
            }
            Msg::ToggleTagForm => self.hub.creating_tag = !self.hub.creating_tag,
            Msg::TagName(name) => self.hub.new_tag = name,
            Msg::CreatePlaylist => {
                let name = self.hub.playlist.trim().to_owned();
                if name.is_empty() {
                    return Task::none();
                }
                if self.hub.store.lists.contains_key(&name) {
                    self.error = Some("Choose a different playlist name.".into());
                    return Task::none();
                }
                self.hub.playlist = name.clone();
                self.hub.creating_list = false;
                {
                    self.hub.store.lists.insert(name.clone(), Vec::new());
                    if let Err(e) = self.hub.store.save() {
                        self.hub.store.lists.remove(&name);
                        self.error = Some(e);
                    }
                }
            }
            Msg::OpenPlaylist(name) => {
                self.hub.audio_book = None;
                self.hub.tracks.clear();
                self.hub.creating_list = name.is_empty();
                self.hub.playlist = name;
                return self.update(Msg::Go(Screen::Music));
            }
            Msg::CreateTag => {
                let name = self.hub.new_tag.trim().to_owned();
                if name.is_empty() || name.contains(',') {
                    self.error = Some("Enter one tag without commas.".into())
                } else {
                    let added = self.hub.store.saved_tags.insert(name.clone());
                    if let Err(e) = self.hub.store.save() {
                        if added {
                            self.hub.store.saved_tags.remove(&name);
                        }
                        self.error = Some(e);
                    } else {
                        self.hub.new_tag.clear();
                        self.hub.creating_tag = false;
                        self.hub.list = StudyList::Notes;
                        self.hub.filter.clear();
                        self.hub.tag = Some(name);
                    }
                }
            }
            Msg::NewNote => {
                let id = self
                    .hub
                    .store
                    .marks
                    .iter()
                    .filter_map(|m| m.standalone)
                    .max()
                    .unwrap_or(0)
                    .saturating_add(1);
                return self.update(Msg::Edit(Mark {
                    standalone: Some(id),
                    label: "Personal note".into(),
                    tags: self.hub.tag.clone().unwrap_or_default(),
                    ..Default::default()
                }));
            }
            Msg::StudyPane => {
                let open = !self.hub.study;
                self.hub.close();
                self.hub.study = open;
            }
            Msg::BackReference => {
                if let Some((r, end)) = self.hub.trail.pop() {
                    self.hub.scripture = None;
                    return self.update(Msg::Range(r, end));
                }
                let overview = self.reading() && self.hub.scripture.is_some();
                self.hub.close();
                self.hub.study = overview;
                return reset_pane();
            }
            Msg::TextSize => self.hub.text_size = !self.hub.text_size,
            Msg::SetSize(size) => {
                self.prefs.size = size.clamp(14, 32);
                self.prefs.save()
            }
            Msg::StudyList(group) => {
                if group == StudyList::Overview {
                    self.hub.tag = None;
                    self.hub.filter.clear();
                    self.hub.creating_tag = false;
                }
                self.hub.list = group;
                return reset();
            }
            Msg::StudyTag(tag) => {
                if self.hub.list == StudyList::Overview {
                    self.hub.list = StudyList::Notes;
                }
                self.hub.tag = tag;
                return reset();
            }
            Msg::ConfirmRemove(confirm) => self.hub.confirm_remove = confirm,
            Msg::More => self.more = !self.more,

            Msg::Resized(_) => {}
            Msg::Tab(tab) => {
                self.hub.close();
                self.hub.tab = tab;
                self.hub.supplement = None;
                self.article = None;
                self.hub.focus = None;
                if tab == BOOKS {
                    let p = Arc::make_mut(&mut self.hub.passage);
                    p.book = 0;
                    p.chapter = 0;
                    p.selected = None;
                    p.verses.clear();
                    p.layout.clear();
                }
                return reset();
            }
            Msg::Supplement(i) => {
                if let Some(b) = self.hub.passage.source.clone() {
                    self.busy = true;
                    self.hub.close();
                    self.hub.supplement = None;
                    self.article = None;
                    return Task::perform(smol::unblock(move || b.article(i)), move |r| {
                        Msg::SupplementReady(i, r)
                    });
                }
            }
            Msg::SupplementReady(i, r) => {
                self.busy = false;
                match r {
                    Ok(a) => {
                        self.hub.supplement = Some(i);
                        self.hub.focus = self.hub.locate.take();
                        self.display_article(a);
                        if let Some(t) = self
                            .hub
                            .passage
                            .tabs
                            .iter()
                            .position(|(_, items)| items.iter().any(|(n, _)| *n == i))
                        {
                            self.hub.tab = t;
                        }
                        return reset();
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            Msg::Audio(n, title) => {
                self.hub.close();
                self.screen = Screen::Music;
                self.article = None;
                self.hub.tracks.clear();
                self.hub.audio_book = Some(title);
                let lang = self.bible_language().to_owned();
                self.hub.working = Some("Loading chapter recordings…");
                return Task::batch([
                    reset(),
                    Task::perform(
                        smol::unblock(move || tracks(format!("nwt-{n}"), lang, "MP3")),
                        Msg::Tracks,
                    ),
                ]);
            }
            Msg::Day(..) | Msg::Tick => {}
            Msg::Range(r, end) => {
                let task = self.update(Msg::Cite(r));
                self.hub.range_end = end;
                return task;
            }
            Msg::Tracks(r) => {
                self.hub.working = None;
                self.hub.tracks.clear();
                match r {
                    Ok(t) => self.hub.tracks = t,
                    Err(e) => self.error = Some(e),
                }
            }
            Msg::Locate(m) => {
                self.hub.locate = Some(m.paragraph);
                return self.update(Msg::File(Some(m.path), Some(m.section)));
            }
            Msg::Full => {
                self.hub.focus = None;
                Arc::make_mut(&mut self.hub.passage).selected = None;
                return reset();
            }

            Msg::Refresh => {
                use chrono::Datelike;
                let key = format!(
                    "es{:02}_{}",
                    self.hub.date.year() % 100,
                    self.hub.store.lang
                );
                self.hub.store.local_days.remove(&key);
                self.save();
                return self.hub.load_day(true);
            }
            Msg::PickFolder => {
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .pick_folder()
                            .await
                            .map(|p| p.path().join("OpenJWL Media"))
                    },
                    Msg::Folder,
                )
            }
            Msg::Folder(Some(path)) => {
                if let Err(e) = std::fs::create_dir_all(&path) {
                    self.error = Some(e.to_string())
                } else {
                    self.hub.store.media_dir = Some(path.clone());
                    set_media(Some(path));
                    self.save()
                }
            }
            Msg::Folder(None) => {}
            Msg::Apply => {
                if self.hub.lang.is_empty()
                    || !self
                        .hub
                        .lang
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-')
                {
                    self.error = Some("Enter a language code such as E or S.".into())
                } else {
                    if self.hub.store.lang != self.hub.lang
                        && !self.dashboard.languages.iter().any(|l| {
                            l.code == self.hub.lang && l.title() == self.hub.store.language_name
                        })
                    {
                        self.hub.store.language_name.clear()
                    }
                    self.hub.store.lang = self.hub.lang.clone();
                    self.save();
                    return Task::batch([self.hub.load_day(false), self.feeds(false)]);
                }
            }
            Msg::Code(s) => self.hub.code = s,
            Msg::Download(code) => {
                let lang = self.hub.store.lang.clone();
                self.hub.working = Some("Checking and downloading the latest edition…");
                return Task::perform(
                    smol::unblock(move || download(&code, &lang, true)),
                    Msg::Downloaded,
                );
            }
            Msg::Downloaded(r) => {
                self.hub.working = None;
                match r {
                    Ok(path) => return self.update(Msg::File(Some(path), None)),
                    Err(e) => self.error = Some(e),
                }
            }
            Msg::Bible(path, r) => {
                self.hub.close();
                self.hub.store.preferred = path.clone();
                self.save();
                return self.hub.fetch(path, r, false);
            }
            Msg::Cite(r) => {
                if let Some(p) = self.hub.scripture.as_ref() {
                    if let Some(v) = p.selected {
                        if (p.book, p.chapter, v) != (r.0, r.1, r.2) {
                            self.hub
                                .trail
                                .push((Reference(p.book, p.chapter, v), self.hub.range_end));
                        }
                    }
                }
                self.hub.range_end = r.2;
                self.hub.draft = None;
                self.hub.pending = Some(r);
                self.hub.study = true;
                if self.screen == Screen::Bible
                    && self.hub.supplement.is_none()
                    && self.hub.passage.source.is_some()
                {
                    return self.hub.fetch(self.hub.passage.path.clone(), r, true);
                }
                if let Some(path) = self.hub.preferred() {
                    return self.hub.fetch(path, r, true);
                }
            }
            Msg::Passage(result, pane) => {
                let requested = self.pending_section.take();
                self.hub.working = None;
                match result {
                    Err(e) => {
                        self.hub.pending = None;
                        self.hub.study = self.hub.scripture.is_some();
                        self.error = Some(e)
                    }
                    Ok(p) => {
                        if pane {
                            self.hub.scripture = Some(p)
                        } else {
                            self.hub.tab = BOOKS;
                            self.hub.supplement = None;
                            self.hub.passage = p;
                        }
                        self.hub.study = pane;
                        self.hub.pending = None;
                        if !pane {
                            self.screen = Screen::Bible;
                            self.article = None;
                            if let Some(i) = requested {
                                return self.update(Msg::Supplement(i));
                            }
                            return reset();
                        }
                        return reset_pane();
                    }
                }
            }
            Msg::Close if self.hub.draft.is_some() => {
                self.hub.finish_edit();
                return reset_pane();
            }
            Msg::Close => self.hub.close(),
            Msg::Jump => {
                self.hub.tab = BOOKS;
                self.hub.supplement = None;
                if let Some(p) = self.hub.scripture.take() {
                    self.hub.passage = p
                }
                self.hub.close();
                self.screen = Screen::Bible;
                self.article = None;
                return reset();
            }
            Msg::Query(q) => self.hub.query = q,
            Msg::Filter(q) => self.hub.filter = q,
            Msg::Search => {
                let q = self.hub.query.clone();
                if !q.trim().is_empty() {
                    let items = self.hub.store.items.clone();
                    self.hub.working = Some("Searching local publications…");
                    return Task::perform(smol::unblock(move || search(items, q)), Msg::Found);
                }
            }
            Msg::Found(hits) => {
                self.hub.hits = hits;
                self.hub.working = None;
                self.hub.searched = true
            }
            Msg::Meeting(p) => {
                self.dashboard.dialog = None;
                let paths = &mut self.hub.store.meetings;
                if paths.contains(&p) {
                    paths.retain(|i| i != &p)
                } else {
                    paths.push(p)
                }
                self.save()
            }
            Msg::Highlight(m) => {
                self.hub.highlight = Some(
                    self.hub
                        .store
                        .marks
                        .iter()
                        .find(|x| x.same(&m))
                        .cloned()
                        .unwrap_or(m),
                );
            }
            Msg::SelectText(m, a, z, total) => {
                let mut mark = self
                    .hub
                    .store
                    .marks
                    .iter()
                    .find(|x| x.same(&m))
                    .cloned()
                    .unwrap_or(m);
                mark.selection = Some((a, z, total));
                let pen = mark
                    .ranges
                    .iter()
                    .find(|&&(start, end, _)| start == a && end == z)
                    .map_or(1, |r| r.2);
                mark.paint(pen);
                self.hub.highlight = Some(mark);
            }
            Msg::CancelHighlight => self.hub.highlight = None,
            Msg::Paint(color) => {
                if let Some(mut mark) = self.hub.highlight.take() {
                    mark.paint(color);
                    if let Err(e) = self.hub.store.save_mark(mark.clone()) {
                        self.hub.highlight = Some(mark);
                        self.error = Some(format!("Could not save highlight. {e}"));
                    }
                }
            }
            Msg::Edit(m) => {
                self.hub.confirm_remove = false;
                self.hub.text_size = false;
                let mark = self
                    .hub
                    .store
                    .marks
                    .iter()
                    .find(|x| x.same(&m))
                    .cloned()
                    .unwrap_or(m);
                self.hub.editor = iced::widget::text_editor::Content::with_text(&mark.note);
                self.hub.draft = Some(mark);
                return reset_pane();
            }
            Msg::Choice(key, value) => {
                if let Some(value) = value {
                    self.hub.store.answers.insert(key, value);
                } else {
                    self.hub.store.answers.remove(&key);
                }
                self.save();
            }
            Msg::Answer(key, a) => {
                if let Some(editor) = self.answers.get_mut(&key) {
                    let edit = matches!(a, iced::widget::text_editor::Action::Edit(_));
                    editor.perform(a);
                    if edit {
                        let value = editor
                            .lines()
                            .map(|l| l.to_string())
                            .collect::<Vec<_>>()
                            .join("\n");
                        if value.is_empty() {
                            self.hub.store.answers.remove(&key);
                        } else {
                            self.hub.store.answers.insert(key, value);
                        }
                        self.save();
                    }
                }
            }
            Msg::Note(a) => self.hub.editor.perform(a),
            Msg::NoteTitle(title) => {
                if let Some(m) = &mut self.hub.draft {
                    m.title = title
                }
            }
            Msg::Tags(s) => {
                if let Some(m) = &mut self.hub.draft {
                    m.tags = s
                }
            }
            Msg::Color(n) => {
                if let Some(m) = &mut self.hub.draft {
                    m.paint(n)
                }
            }
            Msg::Bookmark => {
                if let Some(m) = &mut self.hub.draft {
                    m.bookmark = !m.bookmark
                }
            }
            Msg::Save | Msg::Remove => {
                if let Some(mut m) = self.hub.draft.clone() {
                    if matches!(msg, Msg::Remove) && !self.hub.confirm_remove {
                        return Task::none();
                    }
                    m.note = self
                        .hub
                        .editor
                        .lines()
                        .map(|s| s.to_string())
                        .collect::<Vec<_>>()
                        .join("\n");
                    if matches!(msg, Msg::Save) && m.standalone.is_some() {
                        if m.title.trim().is_empty() && m.note.trim().is_empty() {
                            self.error = Some("Enter a title or note before saving.".into());
                            return Task::none();
                        }
                        self.hub.list = StudyList::Notes;
                        self.hub.filter.clear();
                        self.hub.tag = self
                            .hub
                            .tag
                            .take()
                            .filter(|t| m.visible(StudyList::All, Some(t), ""));
                    }
                    if matches!(msg, Msg::Remove) {
                        if m.standalone.is_some() {
                            m = Mark {
                                standalone: m.standalone,
                                ..Default::default()
                            };
                        }
                        m.title.clear();
                        m.tags.clear();
                        m.note.clear();
                        m.bookmark = false;
                    }
                    if let Err(e) = self.hub.store.save_mark(m) {
                        self.error = Some(format!("Could not save your library. {e}"));
                    } else {
                        self.hub.finish_edit();
                        if self.hub.tag.as_ref().is_some_and(|tag| {
                            !tag.is_empty() && !self.hub.store.tags().contains(tag.as_str())
                        }) {
                            self.hub.tag = None;
                        }
                        return reset_pane();
                    }
                }
            }
            Msg::Playlist(s) => self.hub.playlist = s,
            Msg::AddMedia => {
                self.hub.playlist = self.hub.playlist.trim().to_owned();
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .add_filter(
                                "Media",
                                &[
                                    "mp3", "mp4", "m4a", "m4v", "ogg", "wav", "webm", "mkv", "jpg",
                                    "jpeg", "png", "flac", "opus",
                                ],
                            )
                            .pick_files()
                            .await
                            .unwrap_or_default()
                            .into_iter()
                            .map(|p| p.path().to_owned())
                            .collect()
                    },
                    Msg::Media,
                );
            }
            Msg::Media(paths) => {
                if !paths.is_empty() {
                    self.hub
                        .store
                        .lists
                        .entry(self.hub.playlist.clone())
                        .or_default()
                        .extend(paths);
                    self.save()
                }
            }
            Msg::RemoveTrack(i) | Msg::Up(i) => {
                if let Some(list) = self.hub.store.lists.get_mut(&self.hub.playlist) {
                    if i < list.len() {
                        if matches!(msg, Msg::Up(_)) {
                            list.swap(i, i.saturating_sub(1))
                        } else {
                            let path = list.remove(i);
                            if let Some(trims) = self.hub.store.trims.get_mut(&self.hub.playlist) {
                                trims.remove(&path);
                            }
                        }
                    }
                }
                self.save()
            }
            Msg::Launch(p)
                if p.extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("jwpub")) =>
            {
                return self.update(Msg::File(Some(p), None))
            }
            Msg::Launch(p) if player::playable(&p) && !p.to_string_lossy().contains("://") => {
                if self.screen == Screen::Music {
                    if let Some(list) = self.hub.store.lists.get(&self.hub.playlist) {
                        let queue: Vec<_> = list
                            .iter()
                            .filter(|item| player::playable(item) && item.is_file())
                            .cloned()
                            .collect();
                        if let Some(i) = queue.iter().position(|v| v == &p) {
                            return self.video_event(player::Control::Queue(queue, i));
                        }
                    }
                }
                return self.local_video(p);
            }
            Msg::Launch(p) => {
                if offline() && p.to_string_lossy().starts_with("https://") {
                    self.error = Some("Offline mode".into());
                    return Task::none();
                }
                if let Err(e) = open_external(&p) {
                    self.error = Some(e)
                }
            }

            Msg::Dismiss => {}
            Msg::Library => {
                self.shelf.tab = catalog::Tab::Publications;
                self.shelf.trail.clear();
                return self.update(Msg::Go(Screen::Publications));
            }
            Msg::Go(screen) => {
                if screen == Screen::Settings {
                    self.reload_extensions();
                }
                if screen != Screen::Study {
                    self.preview = None;
                }
                self.hub.focus = None;
                self.hub.close();
                self.dashboard.notice.clear();
                self.screen = screen;
                if screen != Screen::Publications {
                    self.shelf = shelf::Shelf {
                        generation: self.shelf.generation + 1,
                        ..Default::default()
                    };
                }
                self.article = None;
                self.hub.supplement = None;
                if screen == Screen::Publications {
                    return self.load_shelf(false);
                }
                if screen == Screen::Meetings {
                    return self.week_event(meetings::Action::Move(0));
                }
                if screen == Screen::Bible {
                    let Some(path) = self.hub.preferred() else {
                        self.hub.passage = Default::default();
                        self.hub.tab = BOOKS;
                        return Task::batch([
                            reset(),
                            self.dashboard_event(dashboard::Event::BibleLanguages),
                        ]);
                    };
                    if self.hub.passage.path != path {
                        return self.hub.fetch(path, Reference(0, 0, 0), false);
                    }
                    return self.update(Msg::Tab(BOOKS));
                }
                return reset();
            }
            Msg::Open => {
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .add_filter(
                                "Publications and study files",
                                &["jwpub", "jwlplaylist", "jwlibrary"],
                            )
                            .pick_file()
                            .await
                            .map(|p| p.path().to_owned())
                    },
                    |p| Msg::File(p, None),
                )
            }
            Msg::File(Some(path), None)
                if path.extension().is_some_and(|e| {
                    e.eq_ignore_ascii_case("jwlibrary") || e.eq_ignore_ascii_case("jwlplaylist")
                }) =>
            {
                return self.exchange(exchange::Action::Inspect(path))
            }
            Msg::File(Some(path), target) if !self.busy => {
                let path = path.canonicalize().unwrap_or(path);
                if let Some(i) = target {
                    if self.book.as_ref().is_some_and(|b| b.path == path) {
                        return self.update(Msg::Read(i));
                    }
                }
                self.busy = true;
                return Task::perform(smol::unblock(move || Publication::load(path)), move |b| {
                    Msg::Loaded(b, target)
                });
            }
            Msg::File(..) => {}
            Msg::Loaded(result, target) => {
                self.busy = false;
                let show_contents = std::mem::replace(&mut self.open_contents, true);
                match result {
                    Err(e) => self.error = Some(format!("Could not open publication. {e}")),
                    Ok(book) => {
                        let from_library = show_contents;
                        if from_library {
                            self.shelf = shelf::Shelf {
                                generation: self.shelf.generation + 1,
                                ..Default::default()
                            };
                        }
                        let pending = self.hub.pending;
                        let end = self.hub.range_end;
                        self.hub.close();
                        let item = match book.source.lock() {
                            Ok(b) => Item::from(&b, book.path.clone()),
                            Err(_) => return Task::none(),
                        };
                        let bible = item.bible;
                        let daily = item.daily();
                        let path = item.path.clone();
                        if daily {
                            self.hub.store.local_days.insert(
                                format!("{}_{}", item.code, self.hub.store.lang),
                                path.clone(),
                            );
                        }
                        self.hub.store.register(item);
                        self.save();
                        if bible {
                            if let Some(r) = pending {
                                self.hub.range_end = end;
                                return self.hub.open_bible(path, r, true, Some(book));
                            }
                            self.screen = Screen::Bible;
                            self.article = None;
                            if let Some(i) = target {
                                if self.hub.passage.path == path {
                                    return self.update(Msg::Supplement(i));
                                }
                            }
                            self.pending_section = target;
                            return self.hub.open_bible(
                                path,
                                Reference(0, 0, 0),
                                false,
                                Some(book),
                            );
                        }
                        if daily && target.is_none() {
                            self.screen = Screen::Daily;
                            self.article = None;
                            return self.hub.load_day(false);
                        }
                        self.prefs.remember(&book.path);
                        self.index = self
                            .prefs
                            .positions
                            .iter()
                            .find(|(p, _)| p == &book.path)
                            .map(|(_, i)| *i)
                            .unwrap_or(0)
                            .min(book.titles.len() - 1);
                        self.book = Some(book);
                        self.article = None;
                        self.screen = if from_library {
                            Screen::Contents
                        } else {
                            Screen::Home
                        };
                        if let Some(i) = target {
                            return self.update(Msg::Read(i));
                        }
                        return reset();
                    }
                }
            }
            Msg::Reload => {
                if let Some(b) = &self.book {
                    return self.update(Msg::File(Some(b.path.clone()), None));
                } else {
                    return self.update(Msg::Open);
                }
            }
            Msg::Read(i) => {
                if self.screen != Screen::Home {
                    self.hub.focus = None;
                }
                self.hub.close();
                if let Some(book) = self.book.clone() {
                    if i >= book.titles.len() {
                        self.error = Some("Section unavailable".into());
                        return Task::none();
                    }
                    self.busy = true;
                    self.article = None;
                    return Task::perform(smol::unblock(move || book.article(i)), move |a| {
                        Msg::Ready(a, i)
                    });
                }
            }
            Msg::Ready(result, i) => {
                self.busy = false;
                match result {
                    Ok(article) => {
                        self.display_article(article);
                        self.index = i;
                        self.hub.focus = self.hub.locate.take();
                        self.screen = Screen::Read;
                        if let Some(b) = &self.book {
                            self.prefs.positions.retain(|(p, _)| p != &b.path);
                            self.prefs.positions.push((b.path.clone(), i));
                            self.prefs.save()
                        }
                        return reset();
                    }
                    Err(e) => {
                        self.error = Some(e);
                        self.screen = Screen::Contents
                    }
                }
            }
            Msg::Step(delta) if self.reading() => {
                if let Some(next) = self.adjacent_page(delta) {
                    return self.update(next);
                }
            }
            Msg::Step(n) if matches!(self.screen, Screen::Daily | Screen::Home) => {
                return self.hub.change_day(n)
            }
            Msg::Step(_) => {}
            Msg::Star => {
                if let Some(b) = &self.book {
                    if let Some(i) = self
                        .prefs
                        .stars
                        .iter()
                        .position(|(p, i, _)| p == &b.path && *i == self.index)
                    {
                        self.prefs.stars.remove(i);
                    } else {
                        self.prefs.stars.insert(
                            0,
                            (b.path.clone(), self.index, b.titles[self.index].clone()),
                        )
                    }
                    self.prefs.save()
                }
            }
        }
        Task::none()
    }
}
fn reset() -> Task<Msg> {
    scrollable::snap_to(
        scrollable::Id::new("body"),
        scrollable::RelativeOffset::START,
    )
}

fn reset_pane() -> Task<Msg> {
    scrollable::snap_to(
        scrollable::Id::new("study-pane"),
        scrollable::RelativeOffset::START,
    )
}
