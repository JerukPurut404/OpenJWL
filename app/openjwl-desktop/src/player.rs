#[cfg(not(target_os = "android"))]
mod engine;
#[cfg(target_os = "android")]
#[path = "../../android/media.rs"]
mod engine;
use super::*;
use catalog::Card;
use engine::{Bounds, Command};
#[cfg(not(target_os = "android"))]
use engine::{Engine, Source};
#[cfg(not(target_os = "android"))]
use iced::widget::container;
use iced::window;
use raw_window_handle::RawWindowHandle;
use std::time::{Duration, Instant};

#[derive(Clone)]
pub enum Control {
    Stream(Arc<Card>),
    Local(PathBuf),
    Save(Arc<Card>),
    Saved(Res<PathBuf>),
    Ready(
        Res<(PathBuf, Vec<Card>, usize)>,
        Option<String>,
        Option<PathBuf>,
    ),
    Mount(window::Id, Option<u32>, f32),
    #[cfg(not(target_os = "android"))]
    Layout(Option<iced::Rectangle>),
    Tick,
    Toggle,
    Click(bool),
    Pointer(f32),
    Chapter(f32),
    StartClip,
    EndClip,
    ClearClip,
    Skip(f32),
    Scrub(f32),
    Resume,
    Speed(f32),
    Quality(usize),
    Volume(f32),
    Mute,
    Repeat,
    CC,
    Settings,
    Fullscreen,
    Mini,
    Close,
    Retry,
    Queue(Vec<PathBuf>, usize),
    Next(i32),
    Shuffle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Clip {
    pub start: f32,
    pub end: Option<f32>,
}
impl Clip {
    fn valid(self, duration: f32) -> bool {
        let end = self.end.unwrap_or(duration);
        self.start >= 0. && self.start + 0.5 <= end && end <= duration
    }
}
#[derive(Default)]
pub struct Player {
    pub path: PathBuf,
    pub variants: Vec<Card>,
    pub index: usize,
    pub duration: f32,
    pub pos: f32,
    pub repeat: bool,
    pub cc: bool,
    pub paused: bool,
    pub rate: f32,
    pub volume: f32,
    pub muted: bool,
    pub fullscreen: bool,
    pub mini: bool,
    pub settings: bool,
    pub buffering: bool,
    pub ahead: f32,
    pub failed: bool,
    pub ended: bool,
    pub has_subs: bool,
    pub queue: Vec<PathBuf>,
    pub clip: Clip,
    pub cursor: usize,
    pub shuffle: bool,
    pub repeat_all: bool,
    scrubbing: bool,
    pub chapters: Arc<Vec<(String, f32)>>,
    last_click: Option<(Instant, bool)>,
    controls_visible: bool,
    #[cfg(not(target_os = "android"))]
    engine: Option<Engine>,
    id: Option<window::Id>,
    scale: f32,
    bounds: Option<Bounds>,
    #[cfg(target_os = "linux")]
    projection: Option<presentation::Target>,
}

pub fn playable(path: &std::path::Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        matches!(
            e.to_ascii_lowercase().as_str(),
            "jpg"
                | "jpeg"
                | "png"
                | "m4v"
                | "mp4"
                | "webm"
                | "mkv"
                | "mp3"
                | "m4a"
                | "ogg"
                | "wav"
                | "flac"
                | "opus"
                | "mov"
        )
    })
}

fn mount() -> Task<Msg> {
    window::get_latest().and_then(|id| {
        window::get_scale_factor(id).then(move |scale| {
            window::run_with_handle(id, move |handle| {
                let parent = match handle.as_raw() {
                    RawWindowHandle::Xlib(h) => Some(h.window as u32),
                    RawWindowHandle::Xcb(h) => Some(h.window.get()),
                    _ => None,
                };
                Msg::Video(Control::Mount(id, parent, scale))
            })
        })
    })
}

impl Player {
    pub fn projecting(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            self.projection.is_some()
        }
        #[cfg(not(target_os = "linux"))]
        {
            false
        }
    }
    #[cfg(target_os = "linux")]
    fn route(&mut self, screen: Option<presentation::Target>) {
        let target = screen.filter(|_| !self.audio_only() && !self.ended && !self.failed);
        if self.projection != target {
            self.send(Command::Project(target));
            self.projection = target;
            self.bounds = None;
        }
    }
    pub fn streaming(&self) -> bool {
        self.path
            .to_str()
            .is_some_and(|s| s.starts_with("https://"))
    }
    pub fn audio_only(&self) -> bool {
        self.path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|e| {
                matches!(
                    e.to_ascii_lowercase().as_str(),
                    "mp3" | "m4a" | "ogg" | "wav" | "flac" | "opus"
                )
            })
    }
    #[cfg(not(target_os = "android"))]
    fn subtitles(&self) -> PathBuf {
        if self.streaming() {
            self.variants
                .get(self.index)
                .and_then(|c| c.path(""))
                .unwrap_or_default()
                .with_extension("vtt")
        } else {
            self.path.with_extension("vtt")
        }
    }
    #[cfg(not(target_os = "android"))]
    fn start(&mut self, parent: Option<u32>) {
        #[cfg(target_os = "linux")]
        {
            self.projection = None;
        }
        self.bounds = None;
        self.buffering = true;
        self.failed = false;
        self.engine = Some(Engine::spawn(Source {
            path: self.path.clone(),
            subtitles: self.subtitles(),
            parent,
            paused: self.paused,
            position: self.pos.max(self.clip.start),
            end: self.clip.end,
            speed: self.rate,
            volume: if self.muted { 0. } else { self.volume },
            repeat: self.repeat,
            cc: self.cc,
            audio: self.audio_only(),
            #[cfg(test)]
            silent: true,
        }));
        if self.mini && !self.audio_only() {
            self.send(Command::Mini(true));
        }
    }
    fn send(&self, c: Command) {
        #[cfg(target_os = "android")]
        let _ = c;
        #[cfg(not(target_os = "android"))]
        if let Some(engine) = &self.engine {
            engine.send(c)
        }
    }
    pub fn restore_window(&self) -> Task<Msg> {
        if let Some(id) = self.id {
            if self.fullscreen {
                return window::change_mode(id, window::Mode::Windowed);
            }
        }
        Task::none()
    }
    fn seek(&mut self, t: f32) {
        let end = self.clip.end.unwrap_or(self.duration);
        self.pos = t.clamp(self.clip.start, (end - 0.05).max(self.clip.start));
        self.send(Command::Seek(self.pos));
        self.ended = false;
    }
    fn layout(&mut self, bounds: Option<iced::Rectangle>) {
        if self.projecting() {
            return;
        }
        let s = self.scale;
        let next = bounds.filter(|b| b.width > 1. && b.height > 1.).map(|b| {
            Bounds(
                (b.x * s).round() as i32,
                (b.y * s).round() as i32,
                (b.width * s).round() as u32,
                (b.height * s).round() as u32,
            )
        });
        if next != self.bounds {
            self.send(Command::Place(next));
            self.bounds = next
        }
    }
    pub fn hide_controls(&self) -> bool {
        self.fullscreen
            && !self.settings
            && !self.failed
            && !self.scrubbing
            && !self.audio_only()
            && !self.controls_visible
    }
    fn next(&self, delta: i32) -> Option<usize> {
        let len = self.queue.len();
        if len <= 1 {
            return None;
        }
        if self.shuffle && delta > 0 {
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .subsec_nanos() as usize;
            return Some((self.cursor + 1 + seed % (len - 1)) % len);
        }
        let i = self.cursor as i32 + delta;
        if self.repeat_all {
            Some(i.rem_euclid(len as i32) as usize)
        } else {
            (i >= 0 && (i as usize) < len).then_some(i as usize)
        }
    }
}

impl App {
    pub fn local_video(&mut self, p: PathBuf) -> Task<Msg> {
        if !p.is_file() {
            self.error = Some("The local media file is unavailable.".into());
            return Task::none();
        }
        let variants = catalog::stored(&p).into_iter().collect();
        self.video_event(Control::Ready(Ok((p, variants, 0)), None, None))
    }
    pub fn video_open(&mut self, c: Arc<Card>, list: Option<String>) -> Task<Msg> {
        self.open_source(c, list, false)
    }
    pub fn open_source(&mut self, c: Arc<Card>, list: Option<String>, stream: bool) -> Task<Msg> {
        if self.transfer {
            return Task::none();
        }
        let replacing = self.player.as_ref().map(|p| p.path.clone());
        let no_cell = self.hub.store.no_stream_cell;
        self.transfer = true;
        Task::perform(
            smol::unblock(move || {
                if stream && (offline() || no_cell && cellular()) {
                    return Err("Streaming is disabled for this connection.".into());
                }
                let variants = if c.track().is_some_and(|t| t.name.ends_with(".mp3"))
                    || c.media_key.is_empty()
                {
                    vec![(*c).clone()]
                } else {
                    catalog::qualities(&c).or_else(|e| {
                        if c.track().is_some() {
                            Ok(vec![(*c).clone()])
                        } else {
                            Err(e)
                        }
                    })?
                };
                let index = variants
                    .iter()
                    .position(|v| v.path("") == c.path(""))
                    .or_else(|| variants.iter().position(|v| v.detail.ends_with("480p")))
                    .unwrap_or(0);
                let selected = &variants[index];
                let t = selected.track().ok_or("Media unavailable")?;
                let p = if stream {
                    let url = t.asset.url;
                    let host = url
                        .strip_prefix("https://")
                        .and_then(|s| s.split('/').next())
                        .unwrap_or("");
                    if !host.ends_with(".jw-cdn.org")
                        || !host
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
                    {
                        return Err("Unsupported streaming location".into());
                    }
                    if !selected.caption.is_empty() {
                        let card = selected.clone();
                        std::thread::spawn(move || {
                            catalog::captions(&card, &super::media_dir().join(t.name))
                        });
                    }
                    PathBuf::from(url)
                } else {
                    let path = media(t)?;
                    catalog::remember(selected, &path);
                    catalog::captions(selected, &path);
                    path
                };
                Ok((p, variants, index))
            }),
            move |r| Msg::Video(Control::Ready(r, list.clone(), replacing.clone())),
        )
    }
    pub fn video_event(&mut self, control: Control) -> Task<Msg> {
        use Control::*;
        match control {
            Local(p) => {
                self.dashboard.dialog = None;
                return self.local_video(p);
            }
            Stream(c) => {
                self.dashboard.dialog = None;
                self.error = None;
                return self.open_source(c, None, true);
            }
            Save(c) => {
                self.dashboard.dialog = None;
                if self.transfer {
                    return Task::none();
                }
                self.transfer = true;
                return Task::perform(
                    smol::unblock(move || {
                        let selected = if c.track().is_none() {
                            catalog::translate(&c)?
                        } else {
                            (*c).clone()
                        };
                        let path = media(selected.track().ok_or("Unavailable")?)?;
                        catalog::remember(&selected, &path);
                        catalog::captions(&selected, &path);
                        Ok(path)
                    }),
                    |r| Msg::Video(Saved(r)),
                );
            }
            Saved(r) => {
                self.transfer = false;
                match r {
                    Ok(_) => self.dashboard.notice = "Saved to Library · Downloaded".into(),
                    Err(e) => self.error = Some(e),
                }
                return Task::none();
            }
            _ => {}
        }
        if let Ready(result, list, replacing) = control {
            self.transfer = false;
            if list.is_none()
                && replacing.is_some_and(|path| self.player.as_ref().is_none_or(|p| p.path != path))
            {
                return Task::none();
            }
            match result {
                Err(e) => self.error = Some(e),
                Ok((path, variants, index)) => {
                    if let Some(name) = list {
                        let paths = self.hub.store.lists.entry(name.clone()).or_default();
                        if !paths.contains(&path) {
                            paths.push(path)
                        }
                        self.dashboard.notice = format!("Saved to {name}");
                        self.save();
                        return Task::none();
                    }
                    if cfg!(target_os = "android") {
                        if let Err(message) = open_external(&path) {
                            self.error = Some(message);
                        }
                        return Task::none();
                    }
                    let mut p = Player {
                        path,
                        variants,
                        index,
                        volume: 100.,
                        rate: 1.,
                        paused: self.hub.store.start_paused,
                        repeat: self.hub.store.repeat,
                        buffering: true,
                        ..Default::default()
                    };
                    if let Some(old) = self.player.take() {
                        let same = old.variants.get(old.index).is_some_and(|c| {
                            !c.media_key.is_empty()
                                && p.variants
                                    .get(index)
                                    .is_some_and(|v| v.media_key == c.media_key)
                        });
                        if same {
                            p.pos = old.pos;
                            p.paused = old.paused;
                            p.cc = old.cc;
                        } else {
                            p.paused = false;
                        }
                        p.fullscreen = old.fullscreen;
                        p.mini = old.mini && (same || old.queue.contains(&p.path));
                        p.id = old.id;
                        p.rate = old.rate;
                        p.volume = old.volume;
                        p.muted = old.muted;
                        p.repeat = old.repeat;
                        p.repeat_all = old.repeat_all;
                        p.shuffle = old.shuffle;
                        if let Some(i) = old.queue.iter().position(|v| *v == p.path) {
                            p.queue = old.queue;
                            p.cursor = i;
                            p.clip = self
                                .hub
                                .store
                                .trims
                                .get(&self.hub.playlist)
                                .and_then(|trims| trims.get(&p.path))
                                .copied()
                                .unwrap_or_default();
                        }
                    }
                    self.error = None;
                    self.player = Some(p);
                    return mount();
                }
            }
            return Task::none();
        }
        if let Queue(files, index) = control {
            if let Some(path) = files.get(index).cloned() {
                let task = self.local_video(path);
                if let Some(p) = &mut self.player {
                    p.queue = files;
                    p.cursor = index;
                    p.clip = self
                        .hub
                        .store
                        .trims
                        .get(&self.hub.playlist)
                        .and_then(|trims| trims.get(&p.path))
                        .copied()
                        .unwrap_or_default();
                }
                return task;
            }
            return Task::none();
        }
        let Some(p) = self.player.as_mut() else {
            return Task::none();
        };
        match control {
            Pointer(y) if p.fullscreen => {
                // Use window coordinates so resizing the video cannot retrigger the menu.
                let bottom = self.window_height - y;
                p.controls_visible = bottom <= if p.controls_visible { 155. } else { 52. };
            }
            Click(right) => {
                if p.last_click.take().is_some_and(|(t, side)| {
                    side == right && t.elapsed() < Duration::from_millis(330)
                }) {
                    return self.video_event(Skip(if right { 15. } else { -5. }));
                }
                p.last_click = Some((Instant::now(), right));
            }
            StartClip | EndClip | ClearClip if !p.queue.is_empty() => {
                let clip = match control {
                    StartClip => Clip {
                        start: p.pos,
                        ..p.clip
                    },
                    EndClip => Clip {
                        end: Some(p.pos),
                        ..p.clip
                    },
                    _ => Clip::default(),
                };
                if !matches!(control, ClearClip) && !clip.valid(p.duration) {
                    self.error = Some("Choose a clip at least half a second long.".into());
                    return Task::none();
                }
                let name = self.hub.playlist.clone();
                let ranges = self.hub.store.trims.entry(name.clone()).or_default();
                let previous = ranges.remove(&p.path);
                if clip != Clip::default() {
                    ranges.insert(p.path.clone(), clip);
                }
                if let Err(e) = self.hub.store.save() {
                    let ranges = self.hub.store.trims.entry(name).or_default();
                    ranges.remove(&p.path);
                    if let Some(old) = previous {
                        ranges.insert(p.path.clone(), old);
                    }
                    self.error = Some(e);
                    return Task::none();
                }
                self.error = None;
                p.clip = clip;
                p.pos = clip.start;
                p.ended = false;
                #[cfg(not(target_os = "android"))]
                {
                    p.engine = None;
                }
                return mount();
            }
            Chapter(time) => {
                p.settings = false;
                p.seek(time);
            }
            Mount(id, parent, scale) => {
                #[cfg(target_os = "android")]
                let _ = parent;
                p.id = Some(id);
                p.scale = scale;
                #[cfg(not(target_os = "android"))]
                p.start(parent);
                #[cfg(target_os = "linux")]
                p.route(self.presentation.target);
            }
            #[cfg(not(target_os = "android"))]
            Layout(bounds) => p.layout(if p.mini || self.dashboard.dialog.is_some() {
                None
            } else {
                bounds
            }),
            Tick => {
                if p.last_click
                    .is_some_and(|(t, _)| t.elapsed() >= Duration::from_millis(330))
                {
                    p.last_click = None;
                    return self.video_event(Toggle);
                }
                #[cfg(not(target_os = "android"))]
                if let Some(engine) = &p.engine {
                    let state = engine.state();
                    if let Some(e) = state.error {
                        p.failed = true;
                        p.buffering = false;
                        p.engine = None;
                        self.error = Some(e);
                        return Task::none();
                    }
                    if state.loaded {
                        p.chapters = state.chapters;
                        p.duration = state.duration;
                        if !p.scrubbing {
                            p.pos = state.seconds;
                            p.paused = state.paused;
                        }
                        p.buffering = state.buffering;
                        p.ahead = state.ahead;
                        p.has_subs = state.has_subs;
                        let finished = state.ended && !p.ended;
                        p.ended = state.ended;
                        if finished && !p.repeat && p.next(1).is_some() {
                            return self.video_event(Next(1));
                        }
                    }
                    #[cfg(target_os = "linux")]
                    p.route(
                        self.presentation
                            .target
                            .filter(|_| self.hub.photo.is_none()),
                    );
                    if !p.audio_only() && !p.projecting() && !p.ended {
                        if p.mini || self.dashboard.dialog.is_some() {
                            p.layout(None)
                        } else {
                            return container::visible_bounds(container::Id::new("video-surface"))
                                .map(|b| Msg::Video(Layout(b)));
                        }
                    }
                }
            }
            Close => {
                let task = p.restore_window();
                self.player = None;
                self.error = None;
                return task;
            }
            Retry => {
                self.error = None;
                return mount();
            }
            Toggle => {
                if p.ended {
                    p.seek(0.);
                    p.paused = false;
                } else {
                    p.paused = !p.paused;
                }
                p.send(Command::Pause(p.paused));
            }
            Skip(delta) => p.seek(p.pos + delta),
            Scrub(t) => {
                if !p.scrubbing {
                    p.send(Command::Pause(true));
                }
                p.scrubbing = true;
                p.pos = t;
            }
            Resume => {
                p.scrubbing = false;
                p.seek(p.pos);
                p.send(Command::Pause(p.paused));
            }
            Speed(rate) => {
                p.rate = rate;
                p.send(Command::Speed(rate));
            }
            Volume(volume) => {
                p.volume = volume;
                p.muted = false;
                p.send(Command::Volume(volume));
            }
            Mute => {
                p.muted = !p.muted;
                p.send(Command::Volume(if p.muted { 0. } else { p.volume }));
            }
            Repeat => {
                (p.repeat, p.repeat_all) = match (p.repeat, p.repeat_all) {
                    (false, false) => (true, false),
                    (true, _) if p.queue.len() > 1 => (false, true),
                    _ => (false, false),
                };
                p.send(Command::Repeat(p.repeat));
            }
            Shuffle => p.shuffle = !p.shuffle,
            CC => {
                p.cc = !p.cc;
                p.send(Command::Captions(p.cc));
            }
            Settings => p.settings = !p.settings,
            Quality(i) => {
                if i != p.index {
                    if let Some(card) = p.variants.get(i).cloned() {
                        let stream = p.streaming();
                        p.settings = false;
                        return self.open_source(Arc::new(card), None, stream);
                    }
                }
            }
            Next(delta) => {
                if let Some(i) = p.next(delta) {
                    let path = p.queue[i].clone();
                    return self.local_video(path);
                }
            }
            Fullscreen if !p.mini => {
                p.controls_visible = false;
                p.settings = false;
                p.fullscreen = !p.fullscreen;
                if let Some(id) = p.id {
                    return window::change_mode(
                        id,
                        if p.fullscreen {
                            window::Mode::Fullscreen
                        } else {
                            window::Mode::Windowed
                        },
                    );
                }
            }
            Mini => {
                let task = p.restore_window();
                p.fullscreen = false;
                p.settings = false;
                p.last_click = None;
                p.mini = !p.mini;
                if p.mini {
                    p.layout(None);
                }
                if !p.audio_only() {
                    p.send(Command::Mini(p.mini));
                }
                return task;
            }
            _ => {}
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn playlist_navigation_and_seek_bounds() {
        let mut p = Player {
            queue: vec!["a.mp4".into(), "b.mp4".into()],
            duration: 35.,
            ..Default::default()
        };
        assert_eq!(p.next(-1), None);
        assert_eq!(p.next(1), Some(1));
        p.cursor = 1;
        assert_eq!(p.next(1), None);
        p.repeat_all = true;
        assert_eq!(p.next(1), Some(0));
        assert!(!Clip {
            start: 9.,
            end: Some(8.)
        }
        .valid(p.duration));
        p.clip = Clip {
            start: 4.,
            end: Some(12.),
        };
        assert!(p.clip.valid(p.duration));
        p.seek(0.);
        assert_eq!(p.pos, 4.);
        p.seek(15.);
        assert!(p.pos < 12.);
        p.clip = Clip::default();
        p.seek(-5.);
        assert_eq!(p.pos, 0.);
        p.seek(50.);
        assert!(p.pos < 35. && p.pos > 34.);
    }
    #[test]
    fn desktop_gestures_and_fullscreen() {
        let mut app = App::new(Prefs::default());
        app.player = Some(Player {
            duration: 60.,
            pos: 10.,
            ..Default::default()
        });
        for side in [true, true, false, false] {
            let _ = app.video_event(Control::Click(side));
        }
        assert_eq!(app.player.as_ref().unwrap().pos, 20.);
        let _ = app.video_event(Control::Fullscreen);
        app.window_height = 720.;
        for (y, hidden) in [(300., true), (690., false), (600., false), (350., true)] {
            let _ = app.video_event(Control::Pointer(y));
            for _ in 0..3 {
                let _ = app.video_event(Control::Layout(None));
                let _ = app.video_event(Control::Tick);
                assert_eq!(app.player.as_ref().unwrap().hide_controls(), hidden);
            }
        }
        let _ = app.update(Msg::Escape);
        assert!(!app.player.as_ref().unwrap().fullscreen);
    }

    #[test]
    fn mini_keeps_reader_navigation() {
        let mut app = App::new(Prefs::default());
        app.player = Some(Player {
            path: "test.mp4".into(),
            fullscreen: true,
            pos: 12.,
            ..Default::default()
        });
        let _ = app.video_event(Control::Mini);
        let _ = app.update(Msg::Go(Screen::Daily));
        let _ = app.video_event(Control::Layout(Some(iced::Rectangle::with_size(
            Size::new(700., 500.),
        ))));
        let p = app.player.as_ref().unwrap();
        assert!(p.mini && !p.fullscreen && p.bounds.is_none());
        assert_eq!(app.screen, Screen::Daily);
        let _ = app.video_event(Control::Mini);
        let p = app.player.as_ref().unwrap();
        assert!(!p.mini);
        assert_eq!(p.pos, 12.);
    }

    #[test]
    fn audio_and_video_paths() {
        for name in ["movie.mp4", "MUSIC.MP3", "clip.webm"] {
            assert!(playable(std::path::Path::new(name)));
        }
        assert!(!playable(std::path::Path::new("book.jwpub")));
    }
}
