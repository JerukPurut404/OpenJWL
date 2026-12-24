//! One media clock, decoder and read-ahead cache per player. The UI never waits
//! for network reads or copies decoded frames through its message queue.
use super::*;
use libmpv2::{events::Event, Mpv};
use std::sync::{
    mpsc::{self, RecvTimeoutError},
    Mutex,
};
use std::time::Duration;
use x11rb::protocol::{shape, xproto::ClipOrdering};
use x11rb::{
    connection::Connection,
    protocol::xproto::{ConfigureWindowAux, ConnectionExt, CreateWindowAux, WindowClass},
    rust_connection::RustConnection,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

include!("types.rs");
struct Surface {
    connection: RustConnection,
    id: u32,
    #[cfg(target_os = "linux")]
    parent: u32,
    bounds: Option<Bounds>,
}
impl Surface {
    fn new(parent: u32) -> Result<Self> {
        let (connection, _) = x11rb::connect(None)?;
        let id = connection.generate_id()?;
        connection
            .create_window(
                0,
                id,
                parent,
                0,
                0,
                1,
                1,
                0,
                WindowClass::INPUT_OUTPUT,
                0,
                &CreateWindowAux::new().background_pixel(0),
            )?
            .check()?;
        // Let the Iced page below the native surface receive pointer gestures.
        if let Ok(cookie) = shape::rectangles(
            &connection,
            shape::SO::SET,
            shape::SK::INPUT,
            ClipOrdering::UNSORTED,
            id,
            0,
            0,
            &[],
        ) {
            let _ = cookie.check();
        }
        Ok(Self {
            connection,
            #[cfg(target_os = "linux")]
            parent,
            id,
            bounds: None,
        })
    }
    #[cfg(target_os = "linux")]
    fn project(&mut self, target: Option<crate::presentation::Target>) -> Result<()> {
        self.place(None)?;
        let parent = target.map_or(self.parent, |t| t.0);
        self.connection
            .reparent_window(self.id, parent, 0, 0)?
            .check()?;
        if let Some((_, w, h)) = target {
            self.place(Some(Bounds(0, 0, w, h)))?;
        }
        Ok(())
    }
    fn place(&mut self, bounds: Option<Bounds>) -> Result<()> {
        if self.bounds == bounds {
            return Ok(());
        }
        if let Some(Bounds(x, y, w, h)) = bounds {
            self.connection.configure_window(
                self.id,
                &ConfigureWindowAux::new().x(x).y(y).width(w).height(h),
            )?;
            if self.bounds.is_none() {
                self.connection.map_window(self.id)?;
            }
        } else {
            self.connection.unmap_window(self.id)?;
        }
        self.connection.flush()?;
        self.bounds = bounds;
        Ok(())
    }
}

pub struct Engine {
    commands: mpsc::Sender<Command>,
    state: Arc<Mutex<State>>,
}
impl Engine {
    pub fn spawn(source: Source) -> Self {
        let (commands, rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(State::default()));
        let latest = state.clone();
        std::thread::spawn(move || {
            if let Err(e) = run(source, rx, &latest) {
                latest.lock().unwrap().error = Some(format!("Playback failed. {e}"));
            }
        });
        Self { commands, state }
    }
    pub fn send(&self, c: Command) {
        let _ = self.commands.send(c);
    }
    pub fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }
}

fn run(source: Source, rx: mpsc::Receiver<Command>, latest: &Mutex<State>) -> Result<()> {
    let mut surface = if source.audio {
        None
    } else {
        source.parent.map(Surface::new).transpose()?
    };
    let mpv = Mpv::with_initializer(|init| {
        for (key, value) in [
            ("config", "no"),
            ("load-scripts", "no"),
            ("ytdl", "no"),
            ("osc", "no"),
            ("keep-open", "yes"),
            ("image-display-duration", "4"),
            ("input-default-bindings", "no"),
            ("sub-auto", "no"),
            ("audio-file-auto", "no"),
            ("cache", "yes"),
            ("cache-pause", "yes"),
            ("cache-pause-wait", "2"),
            ("demuxer-readahead-secs", "20"),
            ("demuxer-max-bytes", "24MiB"),
            ("demuxer-max-back-bytes", "4MiB"),
            ("network-timeout", "15"),
            // Do not probe CUDA on systems without an NVIDIA driver.
            (
                "hwdec",
                if std::path::Path::new("/dev/nvidiactl").exists() {
                    "auto-safe"
                } else if std::path::Path::new("/dev/dri/renderD128").exists() {
                    "vaapi"
                } else {
                    "no"
                },
            ),
            ("framedrop", "vo"),
        ] {
            init.set_property(key, value)?;
        }
        if let Some(s) = &surface {
            init.set_property("wid", i64::from(s.id))?;
            init.set_property("vo", "gpu,x11")?;
        } else if source.audio {
            init.set_property("vid", "no")?;
        } else {
            init.set_property("vo", "gpu,x11")?;
        }
        #[cfg(test)]
        if source.silent {
            init.set_property("ao", "null")?;
            if surface.is_none() {
                init.set_property("vo", "null")?;
            }
        }
        init.set_property("pause", source.paused)?;
        init.set_property("speed", source.speed as f64)?;
        init.set_property("volume", source.volume as f64)?;
        init.set_property("sub-visibility", source.cc)?;
        init.set_property("loop-file", if source.repeat { "inf" } else { "no" })?;
        if let Some(end) = source.end {
            init.set_property("end", end.to_string())?;
        }
        if source.position > 0. {
            init.set_property("start", source.position.to_string())?;
        }
        Ok(())
    })?;
    mpv.command(
        "loadfile",
        &[
            source.path.to_str().ok_or("Unsupported media path")?,
            "replace",
        ],
    )?;
    let mut state = State::default();
    let mut cc = source.cc;
    let mut attached = false;
    let mut mini = false;
    let mut hidden_track = None;
    loop {
        match rx.recv_timeout(Duration::from_millis(80)) {
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(cmd) => match cmd {
                #[cfg(target_os = "linux")]
                Command::Project(target) => {
                    if let Some(s) = &mut surface {
                        s.project(target)?;
                    }
                }
                Command::Place(bounds) => {
                    if let Some(s) = &mut surface {
                        s.place(bounds)?
                    }
                }
                Command::Mini(value) => mini = value,
                Command::Pause(value) => mpv.set_property("pause", value)?,
                Command::Volume(v) => mpv.set_property("volume", v as f64)?,
                Command::Speed(v) => mpv.set_property("speed", v as f64)?,
                Command::Repeat(v) => {
                    mpv.set_property("loop-file", if v { "inf" } else { "no" })?
                }
                Command::Captions(v) => {
                    cc = v;
                    mpv.set_property("sub-visibility", v)?;
                }
                Command::Seek(v) => {
                    if state.loaded {
                        mpv.command("seek", &[&v.to_string(), "absolute+exact"])?;
                    }
                }
            },
        }
        while let Some(event) = mpv.wait_event(0.) {
            match event? {
                Event::FileLoaded => {
                    state.loaded = true;
                    let count = mpv.get_property::<i64>("chapter-list/count").unwrap_or(0);
                    state.chapters = Arc::new(
                        (0..count.min(1000))
                            .filter_map(|i| {
                                let time = mpv
                                    .get_property::<f64>(&format!("chapter-list/{i}/time"))
                                    .ok()?;
                                let title = mpv
                                    .get_property::<String>(&format!("chapter-list/{i}/title"))
                                    .unwrap_or_else(|_| format!("Chapter {}", i + 1));
                                Some((title, time as f32))
                            })
                            .collect(),
                    );
                    let count = mpv.get_property::<i64>("track-list/count").unwrap_or(0);
                    state.has_subs = (0..count).any(|n| {
                        mpv.get_property::<String>(&format!("track-list/{n}/type"))
                            .is_ok_and(|s| s == "sub")
                    });
                }
                Event::EndFile(libmpv2::mpv_end_file_reason::Error) => {
                    return Err("Unable to load media".into())
                }
                Event::Shutdown => return Err("Playback engine stopped".into()),
                _ => {}
            }
        }
        if state.loaded {
            // Embedded Mini hides the X11 surface via Place(None). Keep the decoder
            // attached so Restore can display the next frame even on a live stream.
            // Only a separate mpv window needs its video track switched off.
            if surface.is_none()
                && mini
                && hidden_track.is_none()
                && mpv.get_property::<i64>("aid").is_ok_and(|id| id > 0)
            {
                if let Ok(id) = mpv.get_property::<i64>("vid") {
                    if id > 0 && mpv.set_property("vid", "no").is_ok() {
                        hidden_track = Some(id);
                    }
                }
            } else if !mini {
                if let Some(id) = hidden_track.take() {
                    mpv.set_property("vid", id)?;
                }
            }
            if cc && !attached && source.subtitles.is_file() {
                attached = true;
                if let Some(path) = source.subtitles.to_str() {
                    let _ = mpv.command("sub-add", &[path, "select"]);
                }
            }
            state.has_subs |= source.subtitles.is_file();
            #[cfg(test)]
            {
                state.tracks = (
                    mpv.get_property::<i64>("aid").is_ok_and(|id| id > 0),
                    mpv.get_property::<i64>("vid").is_ok_and(|id| id > 0),
                );
                state.active_subs = mpv.get_property::<i64>("sid").is_ok_and(|id| id > 0)
                    && mpv.get_property("sub-visibility").unwrap_or(false);
            }
            state.duration = mpv.get_property::<f64>("duration").unwrap_or_default() as f32;
            state.seconds = mpv
                .get_property::<f64>("time-pos")
                .unwrap_or(state.seconds as f64) as f32;
            state.ahead = mpv
                .get_property::<f64>("demuxer-cache-duration")
                .unwrap_or_default() as f32;
            state.paused = mpv.get_property("pause").unwrap_or(false);
            state.buffering = mpv.get_property("paused-for-cache").unwrap_or(false);
            state.ended = mpv.get_property("eof-reached").unwrap_or(false);
            state.dropped = mpv.get_property("frame-drop-count").unwrap_or(0);
        }
        *latest.lock().unwrap() = state.clone();
    }
    if let Some(s) = &mut surface {
        let _ = s.place(None);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn wait(engine: &Engine, predicate: impl Fn(&State) -> bool) -> State {
        let start = Instant::now();
        loop {
            let s = engine.state();
            assert!(s.error.is_none(), "{s:?}");
            if predicate(&s) {
                return s;
            }
            assert!(start.elapsed() < Duration::from_secs(24), "Timeout: {s:?}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    #[test]
    #[ignore = "set OPENJWL_TEST_MEDIA to a local clip or public JW CDN stream over 12 seconds"]
    fn playback_session() {
        let path = PathBuf::from(std::env::var_os("OPENJWL_TEST_MEDIA").unwrap());
        let streaming = path.to_string_lossy().starts_with("https://");
        let captions = path.with_extension("vtt");
        let sidecar = captions.is_file();
        let display = std::env::var_os("OPENJWL_TEST_DISPLAY").map(|_| {
            let (c, screen) = x11rb::connect(None).unwrap();
            let id = c.generate_id().unwrap();
            let root = c.setup().roots[screen].root;
            c.create_window(
                0,
                id,
                root,
                0,
                0,
                640,
                360,
                0,
                WindowClass::INPUT_OUTPUT,
                0,
                &CreateWindowAux::new(),
            )
            .unwrap()
            .check()
            .unwrap();
            c.map_window(id).unwrap().check().unwrap();
            (c, id)
        });
        let start = Instant::now();
        let engine = Engine::spawn(Source {
            audio: path.extension().is_some_and(|e| e == "mp3"),
            path,
            subtitles: captions,
            parent: display.as_ref().map(|(_, id)| *id),
            paused: false,
            position: 0.,
            end: None,
            speed: 1.,
            volume: 0.,
            repeat: false,
            cc: false,
            silent: true,
        });
        if display.is_some() {
            engine.send(Command::Place(Some(Bounds(0, 0, 640, 360))))
        }
        let playing = wait(&engine, |s| s.loaded && s.seconds > 0.25 && !s.buffering);
        println!("Playing after {:?}: {playing:?}", start.elapsed());
        assert!(playing.duration > 12.);
        if playing.tracks == (true, true) {
            let mut position = playing.seconds;
            for _ in 0..2 {
                engine.send(Command::Place(None));
                engine.send(Command::Mini(true));
                let mini = wait(&engine, |s| {
                    s.tracks == (true, display.is_some()) && s.seconds > position + 0.4
                });
                if let Some((c, parent)) = &display {
                    let child = c.query_tree(*parent).unwrap().reply().unwrap().children[0];
                    assert_eq!(
                        c.get_window_attributes(child)
                            .unwrap()
                            .reply()
                            .unwrap()
                            .map_state,
                        x11rb::protocol::xproto::MapState::UNMAPPED
                    );
                }
                engine.send(Command::Mini(false));
                engine.send(Command::Place(Some(Bounds(0, 0, 640, 360))));
                let restored = wait(&engine, |s| {
                    s.tracks == (true, true) && s.seconds > mini.seconds + 0.4
                });
                position = restored.seconds;
                if let Some((c, parent)) = &display {
                    let child = c.query_tree(*parent).unwrap().reply().unwrap().children[0];
                    assert_eq!(
                        c.get_window_attributes(child)
                            .unwrap()
                            .reply()
                            .unwrap()
                            .map_state,
                        x11rb::protocol::xproto::MapState::VIEWABLE
                    );
                    if std::env::var_os("OPENJWL_TEST_MOTION").is_some() {
                        let frame = || {
                            c.get_image(
                                x11rb::protocol::xproto::ImageFormat::Z_PIXMAP,
                                child,
                                0,
                                0,
                                640,
                                360,
                                u32::MAX,
                            )
                            .unwrap()
                            .reply()
                            .unwrap()
                            .data
                        };
                        let first = frame();
                        wait(&engine, |s| s.seconds > position + 0.3);
                        assert!(first != frame(), "Restored picture is frozen");
                    }
                }
            }
        }
        if streaming {
            wait(&engine, |s| s.ahead > 0.5);
        }
        engine.send(Command::Pause(true));
        let paused = wait(&engine, |s| s.paused);
        std::thread::sleep(Duration::from_millis(320));
        assert!((paused.seconds - engine.state().seconds).abs() < 0.1);
        engine.send(Command::Speed(1.4));
        engine.send(Command::Volume(25.));
        engine.send(Command::Repeat(true));
        if sidecar {
            engine.send(Command::Captions(true));
            wait(&engine, |s| s.active_subs);
        }
        engine.send(Command::Seek(8.));
        wait(&engine, |s| s.paused && (s.seconds - 8.).abs() < 0.3);
        engine.send(Command::Pause(false));
        let resumed = wait(&engine, |s| !s.paused && s.seconds > 9.);
        println!("Resumed: {resumed:?}");
        if let Some((connection, parent)) = display {
            let surface = connection
                .query_tree(parent)
                .unwrap()
                .reply()
                .unwrap()
                .children[0];
            let geometry = connection.get_geometry(surface).unwrap().reply().unwrap();
            assert_eq!((geometry.width, geometry.height), (640, 360));
            let final_state = wait(&engine, |s| s.seconds > 12. && !s.buffering);
            println!("Embedded output: {final_state:?}");
            engine.send(Command::Place(None));
            std::thread::sleep(Duration::from_millis(150));
            assert_eq!(
                connection
                    .get_window_attributes(surface)
                    .unwrap()
                    .reply()
                    .unwrap()
                    .map_state,
                x11rb::protocol::xproto::MapState::UNMAPPED
            );
            drop(engine);
            std::thread::sleep(Duration::from_millis(300));
        }
    }

    #[test]
    #[ignore = "requires OPENJWL_TEST_MEDIA with a local clip"]
    fn playlist_range() {
        let path = PathBuf::from(std::env::var_os("OPENJWL_TEST_MEDIA").unwrap());
        assert!(path.is_file());
        let engine = Engine::spawn(Source {
            path,
            subtitles: PathBuf::new(),
            parent: None,
            paused: false,
            position: 3.,
            end: Some(5.),
            speed: 1.,
            volume: 0.,
            repeat: false,
            cc: false,
            audio: false,
            silent: true,
        });
        let playing = wait(&engine, |s| s.loaded && s.seconds >= 3.);
        assert!(playing.seconds < 4.);
        let stopped = wait(&engine, |s| s.ended);
        assert!((stopped.seconds - 5.).abs() < 0.3, "{stopped:?}");
    }
}
