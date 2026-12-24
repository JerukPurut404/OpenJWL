//! Navigation shared by the reader buttons and keyboard.
use super::*;

impl Passage {
    fn adjacent(&self, delta: i32) -> Option<Reference> {
        if self.chapter < 1 || !matches!(delta, -1 | 1) {
            return None;
        }
        let pos = self.books.iter().position(|b| b.0 == self.book)?;
        let next = self.chapter + i64::from(delta);
        if (1..=self.books[pos].2).contains(&next) {
            return Some(Reference(self.book, next, -1));
        }
        let (book, _, count) = self.books.get(pos.checked_add_signed(delta as isize)?)?;
        (*count > 0).then_some(Reference(*book, if delta > 0 { 1 } else { *count }, -1))
    }
}

impl App {
    pub fn reading(&self) -> bool {
        self.screen == Screen::Read
            || self.screen == Screen::Bible
                && (self.hub.supplement.is_some()
                    || self.hub.tab == BOOKS && self.hub.passage.chapter > 0)
    }
    pub fn adjacent_page(&self, delta: i32) -> Option<Msg> {
        if !self.reading() {
            return None;
        }
        if self.screen == Screen::Read {
            let i = self.index.checked_add_signed(delta as isize)?;
            return self.book.as_ref()?.titles.get(i).map(|_| Msg::Read(i));
        }
        let p = &self.hub.passage;
        if let Some(i) = self.hub.supplement {
            let sections = &p.tabs.get(self.hub.tab)?.1;
            let pos = sections.iter().position(|s| s.0 == i)?;
            return sections
                .get(pos.checked_add_signed(delta as isize)?)
                .map(|s| Msg::Supplement(s.0));
        }
        p.adjacent(delta).map(|r| Msg::Bible(p.path.clone(), r))
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum StudyList {
    #[default]
    Overview,
    All,
    Notes,
    Bookmarks,
}
impl Mark {
    pub fn has_study_content(&self) -> bool {
        self.standalone.is_some()
            || self.bookmark
            || !self.note.is_empty()
            || !self.title.is_empty()
            || !self.tags.is_empty()
    }
    pub fn tag_names(&self) -> impl Iterator<Item = &str> {
        self.tags
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }
    pub fn visible(&self, group: StudyList, tag: Option<&str>, query: &str) -> bool {
        let included = match group {
            StudyList::All => self.has_study_content(),
            StudyList::Overview | StudyList::Notes => {
                !self.note.is_empty() || !self.title.is_empty()
            }
            StudyList::Bookmarks => self.bookmark,
        };
        included
            && tag.is_none_or(|t| {
                if t.is_empty() {
                    self.tag_names().next().is_none()
                } else {
                    self.tag_names().any(|s| s == t)
                }
            })
            && (query.is_empty()
                || [&self.label, &self.title, &self.note, &self.tags]
                    .iter()
                    .any(|s| s.to_lowercase().contains(query)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moves_between_available_books() {
        let mut p = Passage {
            books: vec![(1, "Genesis".into(), 50), (3, "Leviticus".into(), 27)],
            book: 1,
            chapter: 1,
            ..Default::default()
        };
        assert!(p.adjacent(-1).is_none());
        assert!(matches!(p.adjacent(1), Some(Reference(1, 2, -1))));
        p.chapter = 50;
        assert!(matches!(p.adjacent(1), Some(Reference(3, 1, -1))));
        p.book = 3;
        p.chapter = 1;
        assert!(matches!(p.adjacent(-1), Some(Reference(1, 50, -1))));
        p.chapter = 27;
        assert!(p.adjacent(1).is_none());
    }
    #[test]
    fn previous_marks_keep_their_location_and_tags() {
        let original = Mark {
            tags: "Bible, Study notes".into(),
            bookmark: true,
            note: "first\nsecond".into(),
            ..Default::default()
        };
        let mut old = serde_json::to_value(&original).unwrap();
        old.as_object_mut().unwrap().remove("title");
        let mut m: Mark = serde_json::from_value(old).unwrap();
        assert!(m.same(&original));
        assert!(m.visible(StudyList::Bookmarks, Some("Study notes"), "second"));

        assert!(!m.visible(StudyList::All, Some("Study"), ""));
        m.title = "Reading".into();
        assert!(m.visible(StudyList::Notes, None, "reading"));
    }
}

#[cfg(test)]
mod previews {
    use super::*;
    use iced::{Color, Font, Pixels, Rectangle, Renderer};
    use iced_graphics::Viewport;
    use iced_runtime::UserInterface;

    use iced::{
        mouse::{Button, Cursor, Event::*},
        Point,
    };
    fn touch(app: &App, start: Point, end: Point) -> Vec<Msg> {
        use iced::touch::{Event::*, Finger};
        let mut renderer = Renderer::new(Font::DEFAULT, Pixels(16.));
        let mut ui = UserInterface::build(
            app.view(),
            Size::new(1067., 720.),
            Default::default(),
            &mut renderer,
        );
        let id = Finger(1);
        let mut msgs = vec![];
        for (event, position) in [
            (
                FingerPressed {
                    id,
                    position: start,
                },
                start,
            ),
            (FingerMoved { id, position: end }, end),
            (FingerLifted { id, position: end }, end),
        ] {
            let _ = ui.update(
                &[iced::Event::Touch(event)],
                Cursor::Available(position),
                &mut renderer,
                &mut iced::advanced::clipboard::Null,
                &mut msgs,
            );
        }
        msgs
    }
    fn drag(app: &App, x: f32, y: f32, end: f32) -> Msg {
        let mut renderer = Renderer::new(Font::DEFAULT, Pixels(16.));
        let mut ui = UserInterface::build(
            app.view(),
            Size::new(1067., 720.),
            Default::default(),
            &mut renderer,
        );
        let mut msgs = vec![];
        for (event, px) in [
            (ButtonPressed(Button::Left), x),
            (
                CursorMoved {
                    position: Point::new(end, y),
                },
                end,
            ),
            (ButtonReleased(Button::Left), end),
        ] {
            let _ = ui.update(
                &[iced::Event::Mouse(event)],
                Cursor::Available(Point::new(px, y)),
                &mut renderer,
                &mut iced::advanced::clipboard::Null,
                &mut msgs,
            );
        }
        assert_eq!(msgs.len(), 1);
        msgs.pop().unwrap()
    }
    #[test]
    #[ignore = "requires Dutch October 2026 Watchtower, desktop fonts and isolated XDG_DATA_HOME"]
    fn highlight_reader() {
        let root = PathBuf::from(std::env::var_os("XDG_DATA_HOME").unwrap())
            .canonicalize()
            .unwrap();
        assert!(
            root.starts_with(std::env::temp_dir()) && dir().starts_with(&root) && !dir().exists()
        );
        let book = Publication::load(std::env::var_os("OPENJWL_MAGAZINE").unwrap().into()).unwrap();
        let open = || {
            let mut app = App::new(Prefs {
                size: 19,
                ..Default::default()
            });
            app.window_width = 1067.;
            app.screen = Screen::Read;
            app.book = Some(book.clone());
            app.index = 3;
            app.display_article(book.article(3).unwrap());
            app
        };
        let mut app = open();
        let click = drag(&app, 300., 513., 300.);
        assert!(matches!(click, Msg::Highlight(_)));
        let _ = app.update(click);
        assert!(app.hub.draft.is_none() && app.hub.highlight.is_some());
        let _ = app.update(Msg::Paint(2));
        let msg = drag(&app, 450., 635., 278.);
        assert!(matches!(msg, Msg::SelectText(..)));
        let _ = app.update(msg);
        assert!(app.hub.draft.is_none() && app.hub.highlight.is_some());
        render(&mut app, 1067, "picker");
        let _ = app.update(Msg::Paint(3));
        let mut app = open();
        let marks = &app.hub.store.marks;
        assert_eq!(marks.len(), 2);
        assert!(marks.iter().all(|m| !m.visible(StudyList::All, None, "")));
        assert_eq!(marks[1].color, 2);
        let (a, z, c) = marks[0].ranges[0];
        assert_eq!(c, 3);
        let Piece::Rich(p) = &app.article.as_ref().unwrap()[marks[0].paragraph] else {
            panic!()
        };
        assert!(p.plain()[a..z].contains("95"));
        render(&mut app, 1067, "highlight");
        let click = drag(&app, 350., 635., 350.);
        assert!(matches!(click, Msg::SelectText(..)));
        let _ = app.update(click);
        let _ = app.update(Msg::Paint(4));
        let mut app = open();
        assert_eq!(app.hub.store.marks[0].ranges, [(a, z, 4)]);
        render(&mut app, 820, "highlight-narrow");
        let mark = app.hub.store.marks[0].clone();
        let _ = app.update(Msg::Edit(mark.clone()));
        let _ = app.update(Msg::NoteTitle("Temporary note".into()));
        let _ = app.update(Msg::Save);
        let _ = app.update(Msg::Edit(mark.clone()));
        let _ = app.update(Msg::ConfirmRemove(true));
        let _ = app.update(Msg::Remove);
        let mut app = open();
        assert_eq!(app.hub.store.marks[0].ranges, [(a, z, 4)]);
        assert!(!app.hub.store.marks[0].has_study_content());
        let _ = app.update(Msg::Highlight(mark.clone()));
        let _ = app.update(Msg::Paint(0));
        assert!(!open().hub.store.marks.iter().any(|m| m.same(&mark)));
    }

    #[test]
    #[ignore = "requires isolated profile and desktop fonts"]
    fn daily_toolbar() {
        use dashboard::{Dialog, Event};
        let mut app = App::new(Prefs {
            size: 19,
            ..Default::default()
        });
        app.screen = Screen::Daily;
        app.hub.day = Some(Ok(Day {
            heading: "Friday, December 18".into(),
            verse: "Daily verse".into(),
            comment: "Daily commentary".into(),
            ..Default::default()
        }));
        for w in [320, 960] {
            let _ = app.dashboard_event(Event::DailyMenu);
            render_at(
                &mut app,
                w,
                if w == 320 { 240 } else { 540 },
                &format!("menu-{w}"),
            );
            let _ = app.dashboard_event(Event::DailyTextSettings);
            render_at(
                &mut app,
                w,
                if w == 320 { 240 } else { 540 },
                &format!("size-{w}"),
            );
            let _ = app.update(Msg::Escape);
            assert!(app.dashboard.dialog.is_none());
            assert_eq!(app.screen, Screen::Daily);
        }
        let _ = app.dashboard_event(Event::ShareDaily);
        assert!(app.dashboard.notice.contains("clipboard"));
        let _ = app.dashboard_event(Event::History);
        assert!(matches!(app.dashboard.dialog, Some(Dialog::History)));
        let _ = app.dashboard_event(Event::Languages(None));
        assert!(matches!(
            app.dashboard.dialog,
            Some(Dialog::Languages(None))
        ));
    }
    #[test]
    #[ignore = "requires desktop fonts and isolated profile"]
    fn playback_layouts() {
        use player::Control;
        let mut app = App::new(Prefs {
            size: 19,
            ..Default::default()
        });
        app.screen = Screen::Daily;
        app.hub.day = Some(Ok(Day {
            heading: "Friday, December 18".into(),
            verse: "Daily verse".into(),
            comment: "Daily commentary".into(),
            ..Default::default()
        }));
        let mut p = player::Player::default();
        p.path = "Sample.mp4".into();
        p.duration = 120.;
        p.pos = 42.;
        app.player = Some(p);
        for (w, h) in [(320, 240), (960, 540)] {
            let _ = app.video_event(Control::Fullscreen);
            render_at(&mut app, w, h, &format!("video-{w}"));
            let _ = app.video_event(Control::Pointer(h as f32 - 5.));
            render_at(&mut app, w, h, &format!("controls-{w}"));
            let _ = app.video_event(Control::Mini);
            render_at(&mut app, w, h, &format!("mini-{w}"));
            let _ = app.video_event(Control::Mini);
        }
    }
    fn render(app: &mut App, width: u32, name: &str) {
        render_at(app, width, 720, name)
    }
    fn render_at(app: &mut App, width: u32, height: u32, name: &str) {
        let size = Size::new(width as f32, height as f32);
        let _ = app.update(Msg::Resized(size));
        assert_eq!(
            (app.window_width, app.window_height),
            (size.width, size.height)
        );
        let mut renderer = Renderer::new(Font::DEFAULT, Pixels(16.));
        let mut ui = UserInterface::build(app.view(), size, Default::default(), &mut renderer);
        ui.draw(
            &mut renderer,
            &Theme::Light,
            &Default::default(),
            iced::mouse::Cursor::Unavailable,
        );
        let mut pixels = tiny_skia::Pixmap::new(width, height).unwrap();
        let mut mask = tiny_skia::Mask::new(width, height).unwrap();
        renderer.draw::<&str>(
            &mut pixels.as_mut(),
            &mut mask,
            &Viewport::with_physical_size(Size::new(width, height), 1.),
            &[Rectangle::with_size(size)],
            Color::WHITE,
            &[],
        );
        assert!(pixels.pixels().iter().filter(|p| p.red() < 180).count() > 1500);
        if let Some(dir) = std::env::var_os("OPENJWL_PREVIEWS") {
            // The desktop backend renders BGRA. PNG expects RGBA.
            for pixel in pixels.data_mut().chunks_exact_mut(4) {
                pixel.swap(0, 2);
            }
            pixels
                .save_png(PathBuf::from(dir).join(format!("{name}.png")))
                .unwrap();
        }
    }

    #[test]
    #[ignore = "online Dutch reference and workbook media, requires empty isolated profile"]
    fn reference_popup() {
        use dashboard::{Dialog, Event};
        use reference::{resolve, Link, ResultLink};
        let mut app = App::new(Prefs {
            size: 19,
            ..Default::default()
        });
        assert!(!dir().join("publications").exists());
        let config = PathBuf::from(std::env::var_os("XDG_CONFIG_HOME").unwrap());
        assert!(
            config.is_absolute() && config.starts_with(std::env::temp_dir()) && !config.exists()
        );
        app.prefs.recent.push("mwb-202611_O.jwpub".into());
        app.prefs.recent.push("es26_O.jwpub".into());
        let _ = app.dashboard_event(Event::History);
        render_at(&mut app, 390, 540, "history");
        let _ = app.dashboard_event(Event::Forget(Some("es26_O.jwpub".into())));
        assert_eq!(Prefs::load().recent, [PathBuf::from("mwb-202611_O.jwpub")]);
        let _ = app.dashboard_event(Event::ClearHistory);
        assert!(matches!(app.dashboard.dialog, Some(Dialog::ClearHistory)));
        let _ = app.dashboard_event(Event::Forget(None));
        assert!(Prefs::load().recent.is_empty());
        let mut download = None;
        for (link, name) in [
            (Link::daily(Some(2024441), "w24.06"), "daily"),
            (Link::Document(1200003551, "O".into()), "book"),
            (Link::daily(None, "w24.08 17"), "issue"),
        ] {
            let ResultLink::Article(preview) = resolve(&link, "O", None).unwrap() else {
                panic!()
            };
            let rows = &preview.rows;
            assert!(rows.len() > 3);
            if name == "daily" {
                assert!(rows.iter().any(|r| r.plain().contains("levende God")));
                assert_eq!(preview.target.code, "w-202406");
                assert!(preview.target.local.is_none());
                download = Some(preview.target.clone());
                let mut c = catalog::Card::new(
                    String::new(),
                    preview.art.clone(),
                    catalog::Target::Edition(preview.target.code.clone()),
                );
                c.lang = "O".into();
                app.dashboard.reference_art = catalog::shelf_artwork(c, false);
            }
            if name == "issue" {
                assert!(rows[0].runs[0].link.is_some());
            }
            app.dashboard.dialog = Some(Dialog::Reference(preview));
            render_at(&mut app, 390, 540, name);
            if name == "daily" {
                let _ = app.dashboard_event(Event::ReferenceBanner);
                render_at(&mut app, 1067, 720, "confirm-reference");
                render_at(&mut app, 320, 240, "small-reference");
                let _ = app.dashboard_event(Event::ReferenceCancel);
            }
            app.dashboard.reference_art = None;
        }
        let ResultLink::Media(c) = resolve(
            &Link::Media("pub-jwb-107_7_VIDEO".into(), "O".into()),
            "E",
            None,
        )
        .unwrap() else {
            panic!()
        };
        assert!(c.track().is_some());
        app.dashboard.dialog = Some(Dialog::MediaChoice(c));
        render_at(&mut app, 390, 540, "linked-media");
        assert!(!dir().join("publications").exists());
        if std::env::var_os("OPENJWL_TEST_REFERENCE_DOWNLOAD").is_some() {
            assert!(dir().starts_with(std::env::temp_dir()));
            let (book, index) = download.unwrap().open().unwrap();
            let index = index.unwrap();
            assert_eq!(book.source.lock().unwrap().sections[index].meps, 2024441);
            let ResultLink::Article(local) =
                resolve(&Link::daily(Some(2024441), "w24.06"), "O", None).unwrap()
            else {
                panic!()
            };
            assert_eq!(local.target.local.as_ref(), Some(&book.path));
            app.dashboard.dialog = None;
            let _ = app.update(Msg::Loaded(Ok(book.clone()), Some(index)));
            assert!(app.busy);
            let _ = app.update(Msg::Ready(book.article(index), index));
            assert_eq!(app.screen, Screen::Read);
            render_at(&mut app, 1067, 720, "downloaded-reference");
        }
    }
    #[test]
    #[ignore = "requires desktop fonts and isolated profile"]
    fn drawer_layout() {
        let mut app = App::new(Prefs {
            size: 19,
            ..Default::default()
        });
        for screen in [Screen::Home, Screen::Publications, Screen::Meetings] {
            app.screen = screen;
            render_at(&mut app, 780, 520, &format!("header-{screen:?}"));
            let _ = app.dashboard_event(dashboard::Event::Drawer);
            render_at(&mut app, 390, 540, &format!("drawer-{screen:?}"));
            let _ = app.update(Msg::Escape);
            assert!(!app.dashboard.drawer);
        }
    }
    #[test]
    #[ignore = "requires a long OPENJWL_MAGAZINE article and isolated profile"]
    fn scripture_preserves_reader_scroll() {
        use iced_runtime::core::{
            widget::{operation::Scrollable, Id, Operation},
            Vector,
        };
        struct Offset(f32);
        impl Operation for Offset {
            fn container(
                &mut self,
                _: Option<&Id>,
                _: Rectangle,
                children: &mut dyn FnMut(&mut dyn Operation),
            ) {
                children(self)
            }
            fn scrollable(
                &mut self,
                _: &mut dyn Scrollable,
                id: Option<&Id>,
                _: Rectangle,
                _: Rectangle,
                translation: Vector,
            ) {
                if id == Some(&Id::new("body")) {
                    self.0 = translation.y;
                }
            }
        }
        let mut app = App::new(Prefs {
            size: 19,
            ..Default::default()
        });
        let book = Publication::load(std::env::var_os("OPENJWL_MAGAZINE").unwrap().into()).unwrap();
        app.book = Some(book.clone());
        app.index = 3;
        app.display_article(book.article(3).unwrap());
        app.screen = Screen::Read;
        let size = Size::new(1067., 720.);
        let _ = app.update(Msg::Resized(size));
        let mut renderer = Renderer::new(Font::DEFAULT, Pixels(16.));
        let mut ui = UserInterface::build(app.view(), size, Default::default(), &mut renderer);
        ui.operate(
            &renderer,
            &mut iced_runtime::core::widget::operation::scrollable::scroll_to(
                Id::new("body"),
                scrollable::AbsoluteOffset { x: 0., y: 900. },
            ),
        );
        let mut cache = ui.into_cache();
        for loading in [true, false] {
            app.hub.study = true;
            app.hub.working = loading.then_some("Opening scripture…");
            app.hub.pending = loading.then_some(Reference(1, 1, 1));
            let mut ui = UserInterface::build(app.view(), size, cache, &mut renderer);
            let mut offset = Offset(-1.);
            ui.operate(&renderer, &mut offset);
            assert_eq!(offset.0, 900.);
            cache = ui.into_cache();
        }
    }
    #[test]
    #[ignore = "requires OPENJWL_MAGAZINE and isolated profile"]
    fn responsive_layouts() {
        let mut app = App::new(Prefs {
            size: 19,
            ..Default::default()
        });
        let book = Publication::load(std::env::var_os("OPENJWL_MAGAZINE").unwrap().into()).unwrap();
        app.book = Some(book.clone());
        app.index = 3;
        app.display_article(book.article(3).unwrap());
        for title in [
            "Our Christian Life and Ministry — Meeting Workbook",
            "Showing Gratitude in Everyday Life",
            "Other meeting material",
        ] {
            let card = catalog::Card::new(
                title.into(),
                String::new(),
                catalog::Target::Edition("example".into()),
            );
            app.week.rows.push(meetings::Row {
                card: Arc::new(card),
                section: None,
                picture: None,
            });
        }
        app.hub.store.marks.push(Mark {
            standalone: Some(1),
            title: "Study notes".into(),
            note: "An example note in the study library".into(),
            ..Default::default()
        });
        for screen in [
            Screen::Read,
            Screen::Meetings,
            Screen::Study,
            Screen::Settings,
        ] {
            app.screen = screen;
            for (w, h) in [(320, 240), (390, 640), (780, 320), (1920, 1080)] {
                render_at(&mut app, w, h, &format!("{screen:?}-{w}"));
            }
        }
    }

    #[test]
    #[ignore = "requires isolated profile and desktop fonts"]
    fn empty_bible_picker() {
        use dashboard::Dialog;
        assert!(dir().starts_with(std::env::temp_dir()));
        let mut app = App::new(Prefs::default());
        app.hub.store.items.clear();
        let _ = app.update(Msg::Go(Screen::Bible));
        assert!(matches!(
            app.dashboard.dialog,
            Some(Dialog::BibleLanguages(_))
        ));
        render_at(&mut app, 390, 640, "empty-bible-picker");
        let _ = app.update(Msg::Escape);
        assert!(app.dashboard.dialog.is_none());
        render_at(&mut app, 390, 640, "empty-bible");
        app.hub.store.items.push(Item {
            bible: true,
            path: dir().join("missing.jwpub"),
            ..Default::default()
        });
        let _ = app.update(Msg::Go(Screen::Bible));
        assert!(matches!(
            app.dashboard.dialog,
            Some(Dialog::BibleLanguages(_))
        ));
    }
    #[test]
    #[ignore = "requires isolated profile, online Bible catalog and OPENJWL_BIBLE"]
    fn bible_translations() {
        use dashboard::{Dialog, Event};
        use iced::futures::StreamExt;
        fn complete(app: &mut App, event: Event) {
            let mut stream = iced_runtime::task::into_stream(app.dashboard_event(event)).unwrap();
            let Some(iced_runtime::Action::Output(msg)) = smol::block_on(stream.next()) else {
                panic!("missing picker result")
            };
            let _ = app.update(msg);
            if let Some(Dialog::Failure(e)) = &app.dashboard.dialog {
                panic!("{e}")
            }
        }
        assert!(dir().starts_with(std::env::temp_dir()) && !dir().exists());
        let mut app = App::new(Prefs {
            size: 19,
            ..Default::default()
        });
        let path = PathBuf::from(std::env::var_os("OPENJWL_BIBLE").unwrap());
        let bible = Publication::load(path.clone()).unwrap();
        app.hub
            .store
            .register(Item::from(&bible.source.lock().unwrap(), path));
        app.hub.store.lang = "O".into();
        app.hub.passage = Arc::new(bible_from(bible, Reference(40, 24, -1), vec![]).unwrap());
        app.screen = Screen::Bible;
        complete(&mut app, Event::BibleLanguages);
        render_at(&mut app, 390, 640, "bible-languages");
        let _ = app.dashboard_event(Event::BibleLanguage("E".into()));
        let Some(Dialog::Translations(options, _)) = &app.dashboard.dialog else {
            panic!("expected multiple translations")
        };
        let english = &options.by_language["E"];
        assert!(english
            .iter()
            .any(|c| matches!(c.target, catalog::Target::Local(_))));
        let king = english.iter().find(|c| c.code() == "bi10").unwrap().clone();
        assert!(options.by_language["O"].len() >= 2);
        render_at(&mut app, 420, 680, "bible-translations");
        complete(&mut app, Event::SelectBible(Arc::new(king)));
        assert_eq!(app.hub.store.lang, "O");
        assert_eq!(app.hub.passage.chapter, 24);
        assert!(app.hub.passage.path.ends_with("bi10_E.jwpub"));
        assert!(app.hub.passage.path.is_file());
        assert_eq!(app.bible_language(), "E");
        OFFLINE.store(true, std::sync::atomic::Ordering::Relaxed);
        complete(&mut app, Event::BibleLanguages);
        let _ = app.dashboard_event(Event::BibleLanguage("E".into()));
        let Some(Dialog::Translations(options, _)) = &app.dashboard.dialog else {
            panic!("expected local translations")
        };
        assert_eq!(options.by_language["E"].len(), 2);
        OFFLINE.store(false, std::sync::atomic::Ordering::Relaxed);
    }
    #[test]
    #[ignore = "requires OPENJWL_BIBLE pointing to nwt_E.jwpub and desktop fonts"]
    fn bible_toolbar() {
        use dashboard::{Dialog, Event};
        let mut app = App::new(Prefs {
            size: 19,
            ..Default::default()
        });
        let bible = Publication::load(std::env::var_os("OPENJWL_BIBLE").unwrap().into()).unwrap();
        app.screen = Screen::Bible;
        app.hub.passage =
            Arc::new(bible_from(bible.clone(), Reference(40, 24, 14), vec![]).unwrap());
        assert_eq!(
            app.bible_link(),
            "https://www.jw.org/finder?wtlocale=E&bible=40024014"
        );
        render_at(&mut app, 320, 240, "toolbar");
        let _ = app.dashboard_event(Event::ChapterAudio);
        assert!(matches!(
            app.dashboard.dialog,
            Some(Dialog::ChapterAudio(_))
        ));
        render_at(&mut app, 390, 640, "chapter-audio");
        let results = Arc::new(bible_search::find(&bible, "God").unwrap());
        let index = results.tabs[2][0];
        app.dashboard.dialog = Some(Dialog::BibleSearch(bible_search::Search {
            query: "God".into(),
            results: Some(results),
            ..Default::default()
        }));
        for tab in 0..3 {
            let _ = app.dashboard_event(Event::BiblePage(tab, 0));
            render_at(&mut app, 390, 540, &format!("search-{tab}"));
        }
        let _ = app.dashboard_event(Event::BibleHit(index));
        assert!(app.dashboard.dialog.is_none() && app.busy);
    }
    #[test]
    #[ignore = "requires OPENJWL_BIBLE and OPENJWL_MAGAZINE JWPUB paths"]
    fn reader_layouts() {
        let mut app = App::new(Prefs {
            size: 19,
            ..Default::default()
        });
        app.hub.store = Store::default();
        app.screen = Screen::Settings;
        render(&mut app, 420, "settings");
        let book = Publication::load(std::env::var_os("OPENJWL_MAGAZINE").unwrap().into()).unwrap();
        app.screen = Screen::Contents;
        app.book = Some(book.clone());
        render(&mut app, 1067, "contents");
        app.index = 3.min(book.titles.len() - 1);
        app.display_article(book.article(app.index).unwrap());
        app.screen = Screen::Read;
        render(&mut app, 1067, "magazine");
        let _ = app.update(Msg::StudyPane);
        render(&mut app, 1067, "references");
        app.hub.close();
        app.article = None;
        let bible = Publication::load(std::env::var_os("OPENJWL_BIBLE").unwrap().into()).unwrap();
        app.hub.store.items.push(Item {
            path: bible.path.clone(),
            bible: true,
            ..Default::default()
        });
        app.hub.passage = Arc::new(bible_from(bible.clone(), Reference(1, 1, -1), vec![]).unwrap());
        app.screen = Screen::Bible;
        render(&mut app, 1067, "chapter");
        if app.hub.passage.symbol == "nwt" && bible.path.ends_with("nwt_E.jwpub") {
            let p = &app.hub.passage;
            assert!(p.layout[&p.verses[0].id].reference);
            assert!(p.layout[&p.verses[1].id].footnote);
            assert_eq!(
                p.layout[&p.verses[2].id].paragraph,
                p.layout[&p.verses[3].id].paragraph
            );
            assert!(matches!(
                drag(&app, 619., 244., 619.),
                Msg::Cite(Reference(1, 1, 4))
            ));
            let tap = Point::new(619., 244.);
            assert!(matches!(
                touch(&app, tap, tap).as_slice(),
                [Msg::Cite(Reference(1, 1, 4))]
            ));
            assert!(touch(&app, tap, Point::new(619., 154.))
                .iter()
                .all(|m| !matches!(m, Msg::Cite(_) | Msg::Highlight(_) | Msg::SelectText(..))));
            let Msg::SelectText(m, a, z, total) = drag(&app, 655., 244., 735.) else {
                panic!("Expected verse text selection")
            };
            assert_eq!(m.verse, Some((1, 1, 4)));
            assert_eq!(total, p.verses[3].body.len());
            assert!(a < z && p.verses[3].body.get(a..z).is_some());
        }
        let genesis = app.hub.passage.clone();
        app.hub.passage =
            Arc::new(bible_from(bible.clone(), Reference(19, 23, -1), vec![]).unwrap());
        render(&mut app, 420, "psalm");
        app.hub.passage = Arc::new(bible_from(bible.clone(), Reference(1, 0, -1), vec![]).unwrap());
        render(&mut app, 420, "chapters");
        app.hub.passage = Arc::new(bible_from(bible.clone(), Reference(0, 0, -1), vec![]).unwrap());
        render(&mut app, 1067, "books");
        app.hub.passage = genesis;
        render(&mut app, 420, "compact");
        app.hub.scripture = Some(Arc::new(
            bible_from(bible, Reference(1, 1, 1), vec![]).unwrap(),
        ));
        app.hub.study = true;
        render(&mut app, 1067, "bible");
        render(&mut app, 420, "compact-pane");
        let _ = app.update(Msg::BackReference);
        assert!(app.hub.study && app.hub.scripture.is_none());
        render_at(&mut app, 390, 540, "study-chapter");
        let _ = app.update(Msg::Close);
        assert!(!app.hub.study);
        let mut mark = app.verse_mark(&app.hub.passage, 1);
        mark.title = "Reading notes".into();
        mark.note = "First paragraph\nSecond paragraph".into();
        mark.tags = "Creation, Study".into();
        mark.color = 1;
        mark.bookmark = true;
        app.hub.store.marks.push(mark.clone());
        let _ = app.update(Msg::Edit(mark));
        render(&mut app, 1067, "edit");
        app.hub.close();
        app.screen = Screen::Study;
        render(&mut app, 1067, "study");
        if let Some(path) = std::env::var_os("OPENJWL_PLAYLIST") {
            let preview = exchange::read(&PathBuf::from(path)).unwrap();
            app.preview = Some(preview.clone());
            render(&mut app, 420, "import");
            app.preview = None;
            app.screen = Screen::Music;
            app.hub.playlist.clear();
            app.hub.creating_list = true;
            render(&mut app, 420, "create");
            app.hub.creating_list = false;
            app.hub.playlist = "Sample".into();
            app.hub.store.lists.insert(
                "Sample".into(),
                vec![
                    "Photo.jpg".into(),
                    "Example video.mp4".into(),
                    "Music.mp3".into(),
                ],
            );
            render(&mut app, 420, "playlist");
            app.screen = Screen::Study;
        }
        let _ = app.update(Msg::StudyTag(Some("Study".into())));
        render(&mut app, 420, "tag");
        if let Some(path) = std::env::var_os("OPENJWL_DAILY") {
            app.screen = Screen::Daily;
            app.hub.date = chrono::NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
            app.hub.day = Some(daily(app.hub.date, "O".into(), Some(path.into()), false));
            render(&mut app, 1067, "daily");
        }
        if let Some(path) = std::env::var_os("OPENJWL_BOOK") {
            let book = Publication::load(path.into()).unwrap();
            app.index = 3.min(book.titles.len() - 1);
            app.display_article(book.article(app.index).unwrap());
            app.book = Some(book);
            app.screen = Screen::Read;
            app.hub.text_size = true;
            render(&mut app, 820, "book");
        }
    }
}

#[test]
#[ignore = "requires an empty temporary XDG_DATA_HOME for isolated note storage"]
fn study_round_trip() {
    let root = PathBuf::from(std::env::var_os("XDG_DATA_HOME").unwrap())
        .canonicalize()
        .unwrap();
    assert!(root.starts_with(std::env::temp_dir()) && dir().starts_with(&root) && !dir().exists());
    let mut app = App::new(Prefs::default());
    app.screen = Screen::Study;
    let _ = app.update(Msg::TagName("Reading".into()));
    let _ = app.update(Msg::CreateTag);
    let _ = app.update(Msg::NewNote);
    let _ = app.update(Msg::NoteTitle("First note".into()));
    assert_eq!(app.hub.draft.as_ref().unwrap().tags, "Reading");
    app.hub.editor = iced::widget::text_editor::Content::with_text("first\nsecond");
    let _ = app.update(Msg::Save);
    let mut app = App::new(Prefs::default());
    let mark = app.hub.store.marks[0].clone();
    assert_eq!(mark.note, "first\nsecond");
    assert_eq!(mark.title, "First note");
    assert!(mark.standalone.is_some());
    let _ = app.update(Msg::NewNote);
    let _ = app.update(Msg::NoteTitle("Second note".into()));
    let _ = app.update(Msg::Save);
    assert_eq!(app.hub.store.marks.len(), 2);
    let _ = app.update(Msg::Edit(mark));
    let _ = app.update(Msg::Remove);
    assert_eq!(app.hub.store.marks.len(), 2);
    let _ = app.update(Msg::ConfirmRemove(true));
    let _ = app.update(Msg::Remove);
    let _ = app.update(Msg::OpenPlaylist(String::new()));
    let _ = app.update(Msg::Playlist(" Week ".into()));
    let _ = app.update(Msg::CreatePlaylist);
    let _ = app.update(Msg::ReaderTheme("indigo".into()));
    let _ = app.update(Msg::ReaderPlugin("chapter-progress".into(), true));
    let restored = Hub::new();
    assert_eq!(restored.store.reader_theme, "indigo");
    assert!(restored.store.reader_plugins.contains("chapter-progress"));
    assert!(restored.store.lists["Week"].is_empty());
    assert_eq!(restored.store.marks.len(), 1);
    assert_eq!(restored.store.marks[0].title, "Second note");
    assert!(restored.store.tags().contains("Reading"));
}

#[test]
#[ignore = "manual Iced software-rendering scroll benchmark"]
fn scroll_benchmark() {
    use catalog::{Card, Language, Tab, Target};
    use dashboard::{Dialog, Event};
    use iced::{mouse, Color, Font, Pixels, Rectangle, Renderer};
    use iced_graphics::Viewport;
    use iced_runtime::{core::clipboard, UserInterface};
    let mut app = App::new(Prefs::default());
    app.screen = Screen::Publications;
    let reader = std::env::var_os("OPENJWL_READER_BENCH").is_some();
    let modes: &[&str] = if reader {
        &["reader"]
    } else {
        &["video", "audio", "languages"]
    };
    for &mode in modes {
        if reader {
            app.prefs.size = 19;
            let book =
                Publication::load(std::env::var_os("OPENJWL_MAGAZINE").unwrap().into()).unwrap();
            app.index = 3;
            app.screen = Screen::Read;
            app.display_article(book.article(3).unwrap());
            app.book = Some(book);
        } else {
            let s = &mut app.shelf;
            s.images.clear();
            s.tab = if mode == "video" {
                Tab::Video
            } else {
                Tab::Audio
            };
            let mut rows = vec![];
            for i in 0..shelf::PAGE {
                rows.push(Card::new(
                    format!("Category {i} • Sample media title"),
                    String::new(),
                    Target::Group(format!("Group{i}")),
                ));
                let (w, h) = if mode == "video" { (324, 90) } else { (90, 90) };
                s.images.insert(
                    i,
                    iced::widget::image::Handle::from_rgba(w, h, vec![170; (w * h * 4) as usize]),
                );
            }
            s.list = Arc::new(catalog::Listing {
                rows,
                status: String::new(),
            });
            if mode == "languages" {
                app.dashboard.dialog = Some(Dialog::Languages(None));
                let choices = (0..2000)
                    .map(|i| Language {
                        code: format!("L{i}"),
                        name: format!("Language {i}").into(),
                        native: format!("Taal {i}"),
                    })
                    .collect();
                let _ = app.dashboard_event(Event::Choices(0, Ok(choices)));
                let _ = app.dashboard_event(Event::Filter("Taal".into()));
            }
        }
        let size = Size::new(1067., 720.);
        let mut renderer = Renderer::new(Font::DEFAULT, Pixels(16.));
        let mut pixels = tiny_skia::Pixmap::new(1067, 720).unwrap();
        let mut mask = tiny_skia::Mask::new(1067, 720).unwrap();
        let mut cache = Default::default();
        let clock = std::time::Instant::now();
        let cursor = mouse::Cursor::Available(iced::Point::new(500., 400.));
        let mut ui = UserInterface::build(app.view(), size, cache, &mut renderer);
        let mut frames = Vec::new();
        for i in 0..62 {
            let start = std::time::Instant::now();
            if i == 60 {
                frames.sort();
                println!("median {:?}, p95 {:?}", frames[30], frames[57]);
                println!("{mode}: {:?} per frame", clock.elapsed() / 60);
            }
            let mut messages = vec![];
            let wheel = mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Pixels {
                    x: 0.,
                    y: match i {
                        60 => -150_000.,
                        61 => 150_000.,
                        0..30 => -56.,
                        _ => 56.,
                    },
                },
            };
            let _ = ui.update(
                &[iced::Event::Mouse(wheel)],
                cursor,
                &mut renderer,
                &mut clipboard::Null,
                &mut messages,
            );
            if mode == "languages" && i >= 60 {
                let Some(offset) = messages.iter().find_map(|msg| match msg {
                    Msg::Dashboard(Event::Scroll(n)) => Some(*n),
                    _ => None,
                }) else {
                    panic!("missing scroll notification")
                };
                if i == 60 {
                    assert!(offset > 1985, "{offset}");
                } else {
                    assert_eq!(offset, 0);
                }
            }
            if !messages.is_empty() {
                cache = ui.into_cache();
                for msg in messages {
                    let _ = app.update(msg);
                }
                ui = UserInterface::build(app.view(), size, cache, &mut renderer);
            }
            ui.draw(&mut renderer, &Theme::Light, &Default::default(), cursor);
            renderer.draw::<&str>(
                &mut pixels.as_mut(),
                &mut mask,
                &Viewport::with_physical_size(Size::new(1067, 720), 1.),
                &[Rectangle::with_size(size)],
                Color::WHITE,
                &[],
            );
            frames.push(start.elapsed());
        }
    }
}

#[test]
#[ignore = "requires Dutch October 2026 Watchtower and an empty temporary XDG_DATA_HOME"]
fn watchtower_answers() {
    use iced::widget::text_editor::{Action, Edit};
    let root = PathBuf::from(std::env::var_os("XDG_DATA_HOME").unwrap())
        .canonicalize()
        .unwrap();
    assert!(root.starts_with(std::env::temp_dir()) && dir().starts_with(&root) && !dir().exists());
    let mut app = App::new(Prefs::default());
    let book = Publication::load(std::env::var_os("OPENJWL_MAGAZINE").unwrap().into()).unwrap();
    let article = book.article(3).unwrap();
    app.book = Some(book);
    app.index = 3;
    app.screen = Screen::Read;
    app.display_article(article.clone());
    assert_eq!(app.answers.len(), 19);
    let key = app.answers.keys().next().unwrap().clone();
    let _ = app.update(Msg::Answer(key.clone(), Action::Edit(Edit::Insert('X'))));
    let _ = app.update(Msg::ReaderPlugin("reading-goal".into(), true));
    let option = "plugin.reading-goal.goal";
    let _ = app.update(Msg::ExtensionChoice(option.into(), "10".into()));
    let _ = app.update(Msg::RunPlugin("reading-goal".into(), "Add chapter".into()));
    let mut reopened = App::new(Prefs::default());
    reopened.display_article(article);
    assert_eq!(reopened.answers[&key].text().trim(), "X");
    assert_eq!(reopened.hub.store.answers.len(), 1);
    assert_eq!(reopened.hub.store.plugin_state["reading-goal"], "1");
    assert_eq!(reopened.hub.store.extension_options[option], "10");
}
