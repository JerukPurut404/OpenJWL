//! Dedicated X11 audience surface. The desktop window keeps keyboard focus,
//! controls and private study content. Only a slide or the mpv child is shown.
use super::*;
use chrono::Datelike;
use iced::{
    widget::{container, image, text},
    window, Color, Font, Pixels, Rectangle, Renderer,
};
use raw_window_handle::RawWindowHandle;
use std::sync::{Arc, Mutex};
use x11rb::{
    connection::Connection,
    protocol::{
        randr::{self, MonitorInfo},
        xproto::*,
    },
    rust_connection::RustConnection,
};
type ResultX<T> = Result<T, Box<dyn std::error::Error>>;
pub type Target = (u32, u32, u32);

#[derive(Clone)]
pub enum Event {
    Refresh,
    Done(Result<Option<Target>, String>),
}
#[derive(Default)]
pub struct Presentation {
    display: Arc<Mutex<Option<Display>>>,
    busy: bool,
    pending: bool,
    pub target: Option<Target>,
    error: Option<String>,
}
impl Presentation {
    pub fn description(&self, on: bool) -> &str {
        if !on {
            "Show the year text, pictures and video fullscreen on another monitor"
        } else if let Some(e) = &self.error {
            e
        } else if self.target.is_some() {
            "Connected · Show the year text when media closes"
        } else {
            "Waiting for a second monitor in extended desktop mode"
        }
    }
}
impl App {
    pub fn present(&mut self, event: Event) -> Task<Msg> {
        let state = &mut self.presentation;
        let enabled = self.hub.store.second_screen;
        if let Event::Done(result) = event {
            state.busy = false;
            state.error = result.as_ref().err().cloned();
            state.target = result.ok().flatten().filter(|_| enabled);
            if !std::mem::take(&mut state.pending) {
                return Task::none();
            }
        }
        if state.busy {
            state.pending = true;
            return Task::none();
        }
        state.busy = true;
        let display = state.display.clone();
        let year = self.hub.today.year();
        let lang = self.hub.store.lang.clone();
        let key = format!("es{:02}_{lang}", year.rem_euclid(100));
        let path = self
            .hub
            .store
            .local_days
            .get(&key)
            .cloned()
            .unwrap_or_else(|| dir().join("publications").join(format!("{key}.jwpub")));
        let slide = Slide {
            year,
            path,
            lang,
            photo: self.hub.photo.clone(),
        };
        window::get_oldest()
            .and_then(|id| {
                window::run_with_handle(id, |h| match h.as_raw() {
                    RawWindowHandle::Xlib(w) => Some(w.window as u32),
                    RawWindowHandle::Xcb(w) => Some(w.window.get()),
                    _ => None,
                })
            })
            .then(move |main| {
                let display = display.clone();
                let slide = slide.clone();
                Task::perform(
                    smol::unblock(move || {
                        let Some(main) = main else {
                            return Err("Second screen requires an X11 desktop session".into());
                        };
                        let mut guard = display
                            .lock()
                            .map_err(|_| "Presentation unavailable".to_string())?;
                        if guard.is_none() {
                            *guard = Some(Display::new().map_err(|e| e.to_string())?)
                        }
                        let d = guard.as_mut().unwrap();
                        let result = d.refresh(main, enabled, slide);
                        if result.is_err() {
                            let _ = d.hide();
                        }
                        result.map_err(|e| format!("Second screen unavailable · {e}"))
                    }),
                    |r| Msg::Present(Event::Done(r)),
                )
            })
    }
}

#[derive(Clone)]
struct Slide {
    year: i32,
    lang: String,
    path: PathBuf,
    photo: Option<image::Handle>,
}
// Editions use different labels and opening quotation marks.
fn without_label(line: &str) -> &str {
    let line = line.trim();
    if let Some(i) = line.find(['“', '‘', '”', '„', '«', '»', '「', '『', '"', '‚', '‹', '›'])
    {
        return &line[i..];
    }
    for label in ["Yeartext", "Year text", "Jaartekst", "Ayat Tahunan"] {
        if let Some(rest) = line.strip_prefix(label) {
            return rest.trim_start_matches([':', '：']).trim_start();
        }
    }
    line
}

impl Slide {
    fn year_text(&self) -> String {
        use openjwl_jwpub::reader::{Block, Book};
        if let Ok(book) = Book::open(&self.path) {
            // The title page's first scripture citation is the localized year text.
            if let Ok(blocks) = book.read(1) {
                if let Some(line) = blocks.into_iter().find_map(|b| match b {
                    Block::Cited(t, refs) if !refs.is_empty() => Some(t),
                    _ => None,
                }) {
                    return without_label(&line.replace('\u{200b}', "")).to_owned();
                }
            }
        }
        match (self.year,self.lang.as_str()) {
            (2026,"O")=>"‘Gelukkig zijn degenen die zich bewust zijn van hun geestelijke behoeften.’ — Mattheüs 5:3.".into(),
            (2026,_)=>"“Happy are those conscious of their spiritual need.” — Matthew 5:3.".into(),
            _=>String::new(),
        }
    }
}

fn other(monitors: &[MonitorInfo], x: i32, y: i32) -> Option<&MonitorInfo> {
    let main = monitors
        .iter()
        .find(|m| {
            (0..i32::from(m.width)).contains(&(x - i32::from(m.x)))
                && (0..i32::from(m.height)).contains(&(y - i32::from(m.y)))
        })
        .or_else(|| monitors.iter().find(|m| m.primary))
        .or_else(|| monitors.first())?;
    monitors
        .iter()
        .filter(|m| m.width > 0 && m.height > 0)
        .find(|m| {
            i32::from(m.x) + i32::from(m.width) <= i32::from(main.x)
                || i32::from(main.x) + i32::from(main.width) <= i32::from(m.x)
                || i32::from(m.y) + i32::from(m.height) <= i32::from(main.y)
                || i32::from(main.y) + i32::from(main.height) <= i32::from(m.y)
        })
}

struct Display {
    conn: RustConnection,
    root: u32,
    window: u32,
    gc: u32,
    last: Option<(MonitorInfo, Slide, Option<std::time::SystemTime>)>,
}
impl Display {
    fn new() -> ResultX<Self> {
        let (conn, index) = x11rb::connect(None)?;
        let screen = &conn.setup().roots[index];
        let root = screen.root;
        if screen.root_depth != 24
            || !conn
                .setup()
                .pixmap_formats
                .iter()
                .any(|f| f.depth == 24 && f.bits_per_pixel == 32)
        {
            return Err("A 24-bit X11 display is required".into());
        }
        let window = conn.generate_id()?;
        conn.create_window(
            0,
            window,
            root,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_OUTPUT,
            0,
            &CreateWindowAux::new()
                .override_redirect(1)
                .background_pixel(0),
        )?
        .check()?;
        let gc = conn.generate_id()?;
        conn.create_gc(gc, window, &CreateGCAux::new())?.check()?;
        Ok(Self {
            conn,
            root,
            window,
            gc,
            last: None,
        })
    }
    fn hide(&mut self) -> ResultX<Option<Target>> {
        self.last = None;
        self.conn.unmap_window(self.window)?;
        self.conn.change_window_attributes(
            self.window,
            &ChangeWindowAttributesAux::new().background_pixel(0),
        )?;
        self.conn.flush()?;
        Ok(None)
    }
    fn refresh(&mut self, main: u32, enabled: bool, slide: Slide) -> ResultX<Option<Target>> {
        if !enabled {
            return self.hide();
        }
        let monitors = randr::get_monitors(&self.conn, self.root, true)?
            .reply()?
            .monitors;
        if monitors.len() < 2 {
            return if self.last.is_some() {
                self.hide()
            } else {
                Ok(None)
            };
        }
        let g = self.conn.get_geometry(main)?.reply()?;
        let center = self
            .conn
            .translate_coordinates(main, self.root, (g.width / 2) as i16, (g.height / 2) as i16)?
            .reply()?;
        let Some(m) = other(&monitors, center.dst_x.into(), center.dst_y.into()) else {
            return self.hide();
        };
        self.show(m, slide).map(Some)
    }
    fn show(&mut self, m: &MonitorInfo, slide: Slide) -> ResultX<Target> {
        let stamp = slide.path.metadata().and_then(|v| v.modified()).ok();
        let target = (self.window, u32::from(m.width), u32::from(m.height));
        if self.last.as_ref().is_some_and(|(prev, s, modified)| {
            (prev.x, prev.y, prev.width, prev.height) == (m.x, m.y, m.width, m.height)
                && s.year == slide.year
                && s.lang == slide.lang
                && s.path == slide.path
                && *modified == stamp
                && s.photo.as_ref().map(image::Handle::id)
                    == slide.photo.as_ref().map(image::Handle::id)
        }) {
            return Ok(target);
        }
        let c = &self.conn;
        let (w, h) = (m.width, m.height);
        let pixels = render(&slide, w, h)?;
        let pix = c.generate_id()?;
        c.create_pixmap(24, pix, self.window, w, h)?.check()?;
        let result = (|| -> ResultX<()> {
            let stride = w as usize * 4;
            let rows = (240 * 1024 / stride).max(1);
            for (i, chunk) in pixels.data().chunks(rows * stride).enumerate() {
                c.put_image(
                    ImageFormat::Z_PIXMAP,
                    pix,
                    self.gc,
                    w,
                    (chunk.len() / stride) as u16,
                    0,
                    (i * rows) as i16,
                    0,
                    24,
                    chunk,
                )?;
            }
            c.change_window_attributes(
                self.window,
                &ChangeWindowAttributesAux::new().background_pixmap(pix),
            )?;
            c.configure_window(
                self.window,
                &ConfigureWindowAux::new()
                    .x(i32::from(m.x))
                    .y(i32::from(m.y))
                    .width(u32::from(w))
                    .height(u32::from(h))
                    .stack_mode(StackMode::ABOVE),
            )?;
            c.clear_area(false, self.window, 0, 0, 0, 0)?;
            c.map_window(self.window)?.check()?;
            Ok(())
        })();
        c.free_pixmap(pix)?;
        c.flush()?;
        result?;
        self.last = Some((m.clone(), slide, stamp));
        Ok(target)
    }
}

// Tiny-skia aligns a paragraph as a unit. Balance long quotations and
// center each measured line separately, including the citation.
fn slide_lines<'a>(line: &'a str, font: f32, lines: &mut Vec<&'a str>) {
    use iced::advanced::{graphics::text::Paragraph, text::Paragraph as _, Text};
    let width = Paragraph::with_text(Text {
        content: line,
        bounds: Size::INFINITY,
        size: font.into(),
        font: Font::DEFAULT,
        line_height: Default::default(),
        horizontal_alignment: iced::alignment::Horizontal::Left,
        vertical_alignment: iced::alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    })
    .min_width();
    if width > 1550. {
        let middle = line.chars().count() / 2;
        let split = line
            .char_indices()
            .enumerate()
            .filter(|(i, (_, c))| *i > 0 && c.is_whitespace())
            .min_by_key(|(i, _)| i.abs_diff(middle))
            .map(|(_, (byte, _))| byte)
            .or_else(|| line.char_indices().nth(middle).map(|(byte, _)| byte));
        if let Some(i) = split.filter(|i| *i > 0) {
            slide_lines(line[..i].trim_end(), font, lines);
            slide_lines(line[i..].trim_start(), font, lines);
            return;
        }
    }
    lines.push(line);
}

// Render only when the slide or monitor changes. X11 retains the background.
fn render(slide: &Slide, w: u16, h: u16) -> ResultX<tiny_skia::Pixmap> {
    let scale = (f32::from(w) / 1920.).min(f32::from(h) / 1080.).max(0.1);
    let dimensions = Size::new(u32::from(w), u32::from(h));
    let viewport = iced_graphics::Viewport::with_physical_size(dimensions, scale as f64);
    let size = viewport.logical_size();
    let mut renderer = Renderer::new(Font::DEFAULT, Pixels(16.));
    let mut pix = tiny_skia::Pixmap::new(dimensions.width, dimensions.height)
        .ok_or("Unsupported screen size")?;
    let mut mask = tiny_skia::Mask::new(dimensions.width, dimensions.height)
        .ok_or("Unsupported screen size")?;
    let page: iced::Element<'_, ()> = if let Some(photo) = &slide.photo {
        container(
            image(photo.clone())
                .width(iced::Fill)
                .height(iced::Fill)
                .content_fit(iced::ContentFit::Contain),
        )
        .center(iced::Fill)
        .into()
    } else {
        let quote = slide.year_text();
        let font = (1000. / (quote.chars().count().max(1) as f32).sqrt()).clamp(36., 82.);
        let (body, citation) = quote
            .rsplit_once('—')
            .map_or((quote.as_str(), None), |(body, reference)| {
                (body.trim(), Some(reference.trim()))
            });
        let mut lines = Vec::new();
        slide_lines(body, font, &mut lines);
        let mut layout = iced::widget::Column::new()
            .align_x(iced::Center)
            .spacing(10);
        let white = |line: &str| {
            text(line.to_owned())
                .size(font)
                .shaping(text::Shaping::Advanced)
                .color(Color::WHITE)
        };
        for line in lines {
            layout = layout.push(white(line));
        }
        if let Some(reference) = citation {
            layout =
                layout.push(container(white(reference)).padding(iced::Padding::default().top(28)));
        }
        container(layout).center(iced::Fill).into()
    };
    let mut ui = iced_runtime::UserInterface::build(page, size, Default::default(), &mut renderer);
    ui.draw(
        &mut renderer,
        &Theme::Light,
        &Default::default(),
        iced::mouse::Cursor::Unavailable,
    );
    renderer.draw::<&str>(
        &mut pix.as_mut(),
        &mut mask,
        &viewport,
        &[Rectangle::with_size(size)],
        Color::BLACK,
        &[],
    );
    Ok(pix)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn monitor(x: i16) -> MonitorInfo {
        MonitorInfo {
            x,
            width: 640,
            height: 480,
            ..Default::default()
        }
    }
    #[test]
    fn only_a_separate_monitor_is_eligible() {
        assert!(other(&[monitor(0)], 1, 1).is_none());
        assert!(other(&[monitor(0), monitor(0)], 1, 1).is_none());
        assert_eq!(other(&[monitor(0), monitor(640)], 320, 240).unwrap().x, 640);
        assert_eq!(other(&[monitor(-640), monitor(0)], 1, 1).unwrap().x, -640);
        assert_eq!(other(&[monitor(0), monitor(640)], 960, 240).unwrap().x, 0);
    }

    #[test]
    #[ignore = "requires isolated Xephyr with two 640x480 monitors, a Dutch 2026 daily edition and a clip"]
    fn audience_output() {
        use player::Control;
        use std::time::{Duration, Instant};
        assert_eq!(
            std::env::var("OPENJWL_TEST_DISPLAY").unwrap(),
            std::env::var("DISPLAY").unwrap()
        );
        let mut d = Display::new().unwrap();
        let c = &d.conn;
        let main = c.generate_id().unwrap();
        c.create_window(
            0,
            main,
            d.root,
            0,
            0,
            600,
            400,
            0,
            WindowClass::INPUT_OUTPUT,
            0,
            &CreateWindowAux::new(),
        )
        .unwrap()
        .check()
        .unwrap();
        c.map_window(main).unwrap().check().unwrap();
        let mut slide = Slide {
            year: 2026,
            lang: "O".into(),
            path: std::env::var_os("OPENJWL_DAILY").unwrap().into(),
            photo: None,
        };
        assert!(slide.year_text().starts_with("‘Gelukkig"));
        let target = d.refresh(main, true, slide.clone()).unwrap().unwrap();
        let g = d.conn.get_geometry(d.window).unwrap().reply().unwrap();
        assert_eq!((g.x, g.y, g.width, g.height), (640, 0, 640, 480));
        let capture = |d: &Display| {
            d.conn
                .get_image(ImageFormat::Z_PIXMAP, d.window, 0, 0, 640, 480, u32::MAX)
                .unwrap()
                .reply()
                .unwrap()
                .data
        };
        let idle = capture(&d);
        assert!(idle.chunks_exact(4).filter(|p| p[0] > 180).count() > 150);
        slide.photo = Some(image::Handle::from_rgba(1, 1, vec![255, 0, 0, 255]));
        d.refresh(main, true, slide.clone()).unwrap();
        let photo = capture(&d);
        assert_eq!(&photo[(240 * 640 + 320) * 4..][..3], &[0, 0, 255]);
        slide.photo = None;
        d.refresh(main, true, slide.clone()).unwrap();
        assert_eq!(idle, capture(&d));
        let mut app = App::new(Prefs::default());
        app.presentation.target = Some(target);
        let mut player = player::Player::default();
        player.path = std::env::var_os("OPENJWL_TEST_MEDIA").unwrap().into();
        player.rate = 1.;
        app.player = Some(player);
        let _ = app.video_event(Control::Mount(window::Id::unique(), Some(main), 1.));
        let wait = |app: &mut App, seconds: f32| {
            let start = Instant::now();
            loop {
                let _ = app.video_event(Control::Tick);
                assert!(app.error.is_none(), "{:?}", app.error);
                if app.player.as_ref().unwrap().pos > seconds {
                    break;
                }
                assert!(start.elapsed() < Duration::from_secs(8));
                std::thread::sleep(Duration::from_millis(60));
            }
        };
        wait(&mut app, 0.5);
        let child = d
            .conn
            .query_tree(d.window)
            .unwrap()
            .reply()
            .unwrap()
            .children[0];
        let first = capture(&d);
        wait(&mut app, 1.3);
        assert!(first != capture(&d), "projected video did not advance");
        app.presentation.target = d.refresh(main, false, slide).unwrap();
        let _ = app.video_event(Control::Tick);
        let _ = app.video_event(Control::Layout(Some(Rectangle::with_size(Size::new(
            500., 300.,
        )))));
        wait(&mut app, 2.);
        assert_eq!(
            d.conn.query_tree(child).unwrap().reply().unwrap().parent,
            main
        );
        assert_eq!(
            d.conn
                .get_window_attributes(d.window)
                .unwrap()
                .reply()
                .unwrap()
                .map_state,
            MapState::UNMAPPED
        );
    }
}

#[test]
fn localized_slide_labels() {
    for (line, expected) in [
        ("Yeartext “Happy…”—Matthew 5:3.", "“Happy…”—Matthew 5:3."),
        (
            "Jaartekst ‘Gelukkig…’ — Mattheüs 5:3.",
            "‘Gelukkig…’ — Mattheüs 5:3.",
        ),
        ("Ayat Tahunan: ”Bahagialah…”", "”Bahagialah…”"),
        ("Year text: Happy…", "Happy…"),
        ("‘Gelukkig…’", "‘Gelukkig…’"),
    ] {
        assert_eq!(without_label(line), expected);
    }
}

#[test]
#[ignore = "requires OPENJWL_DAILY and OPENJWL_PREVIEWS"]
fn slide_preview() {
    let slide = Slide {
        year: 2026,
        lang: "E".into(),
        path: std::env::var_os("OPENJWL_DAILY").unwrap().into(),
        photo: None,
    };
    let frame = render(&slide, 960, 540).unwrap();
    let mut bounds = (960, 540, 0, 0);
    for (i, p) in frame.pixels().iter().enumerate() {
        assert_eq!((p.red(), p.green()), (p.blue(), p.blue()));
        if p.red() > 180 {
            bounds.0 = bounds.0.min(i % 960);
            bounds.1 = bounds.1.min(i / 960);
            bounds.2 = bounds.2.max(i % 960);
            bounds.3 = bounds.3.max(i / 960);
        }
    }
    frame
        .save_png(PathBuf::from(std::env::var_os("OPENJWL_PREVIEWS").unwrap()).join("slide.png"))
        .unwrap();
    assert!(bounds.0 > 0 && bounds.0 < bounds.2 && bounds.1 > 0 && bounds.1 < bounds.3);
    assert!(
        (bounds.0 + bounds.2).abs_diff(960) < 24 && (bounds.1 + bounds.3).abs_diff(540) < 32,
        "{bounds:?}"
    );
}
