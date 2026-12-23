use super::*;
use catalog::{Listing, Tab, Target};
use iced::widget::image::Handle;
use std::collections::HashMap;
pub const PAGE: usize = 24;
#[derive(Default)]
pub struct Shelf {
    pub tab: Tab,
    pub trail: Vec<(String, String)>,
    pub list: Arc<Listing>,
    pub loading: bool,
    pub images: HashMap<usize, Handle>,
    pub sorted: bool,
    pub offset: usize,
    pub generation: u64,
}
#[derive(Clone)]
pub enum Action {
    Saved(u64, Res<PathBuf>),
    Select(Tab),
    Open(usize),
    Back,
    Refresh,
    Sort,
    Page(usize),
    Loaded(u64, Arc<Listing>),
    Image(u64, usize, Option<Handle>),
}
impl Shelf {
    fn image(&self, i: usize) -> Task<Msg> {
        if i >= self.offset + PAGE {
            return Task::none();
        }
        let Some(c) = self.list.rows.get(i).cloned() else {
            return Task::none();
        };
        let id = self.generation;
        let wide = self.tab == Tab::Video && matches!(c.target, Target::Group(_));
        Task::perform(
            smol::unblock(move || catalog::shelf_artwork(c, wide)),
            move |img| Msg::Shelf(Action::Image(id, i, img)),
        )
    }
    fn page(&mut self, offset: usize) -> Task<Msg> {
        self.offset = offset;
        self.generation += 1;
        self.images.clear();
        Task::batch((offset..offset + 3).map(|i| self.image(i)).chain([reset()]))
    }
}
impl App {
    pub fn load_shelf(&mut self, fresh: bool) -> Task<Msg> {
        let s = &mut self.shelf;
        s.generation += 1;
        s.images.clear();
        s.offset = 0;
        let id = s.generation;
        let tab = s.tab;
        let lang = self.hub.store.lang.clone();
        let key = s.trail.last().map(|(k, _)| k.clone()).unwrap_or_default();
        let sorted = s.sorted;
        let root = tab == Tab::Publications && key.is_empty();
        s.loading = !root;
        s.list = Arc::new(Listing {
            rows: if root {
                catalog::categories(&lang, "")
            } else {
                vec![]
            },
            status: String::new(),
        });
        let local = matches!(tab, Tab::Downloaded | Tab::Updates);
        let (items, paths) = if local {
            (
                self.hub.store.items.clone(),
                self.hub.store.lists.values().flatten().cloned().collect(),
            )
        } else {
            Default::default()
        };
        Task::batch([
            reset(),
            Task::perform(
                smol::unblock(move || {
                    let result = if local {
                        catalog::local(items, paths, tab, lang, sorted)
                    } else {
                        catalog::remote(tab, &lang, &key, fresh)
                    };
                    Arc::new(result.unwrap_or_else(|status| Listing {
                        rows: vec![],
                        status,
                    }))
                }),
                move |l| Msg::Shelf(Action::Loaded(id, l)),
            ),
        ])
    }
    pub fn shelf_action(&mut self, a: Action) -> Task<Msg> {
        use Action::*;
        let s = &mut self.shelf;
        match a {
            Saved(id, result) => {
                self.transfer = false;
                match result {
                    Err(e) => self.error = Some(e),
                    Ok(p) if self.screen == Screen::Publications && !self.busy => {
                        if matches!(s.tab, Tab::Downloaded | Tab::Updates) {
                            return self.load_shelf(false);
                        }
                        if s.generation == id && p.extension().is_some_and(|ext| ext == "jwpub") {
                            return self.update(Msg::File(Some(p), None));
                        }
                    }
                    _ => {}
                }
            }
            Loaded(id, l) => {
                if s.generation == id {
                    s.loading = false;
                    s.list = l;
                    return s.page(0);
                }
            }
            Image(id, i, img) => {
                if s.generation == id {
                    if let Some(h) = img {
                        s.images.insert(i, h);
                    }
                    return s.image(i + 3);
                }
            }
            Select(t) => {
                s.tab = t;
                s.trail.clear();
                let pos = catalog::TABS
                    .iter()
                    .position(|(tab, _)| *tab == t)
                    .unwrap_or_default();
                return Task::batch([
                    self.load_shelf(false),
                    scrollable::snap_to(
                        scrollable::Id::new("tabs"),
                        scrollable::RelativeOffset {
                            x: pos as f32 / 4.,
                            y: 0.,
                        },
                    ),
                ]);
            }
            Back => {
                s.trail.pop();
                return self.load_shelf(false);
            }
            Refresh => return self.load_shelf(true),
            Sort => {
                s.sorted = !s.sorted;
                return self.load_shelf(false);
            }
            Page(n) => return s.page(n),
            Open(i) => {
                let Some(c) = s.list.rows.get(i) else {
                    return Task::none();
                };
                let msg = match &c.target {
                    Target::Group(key) => {
                        s.trail.push((key.clone(), c.title.clone()));
                        return self.load_shelf(false);
                    }
                    Target::Play(_) if !c.media_key.is_empty() => {
                        dashboard::event(dashboard::Event::Choice(Arc::new(c.clone())))
                    }
                    Target::Play(p) => Msg::Launch(p.clone()),
                    Target::Local(p) => Msg::File(Some(p.clone()), None),
                    Target::Update(code) => Msg::Download(code.clone()),
                    Target::Edition(code) => {
                        match c.path(&self.hub.store.lang).filter(|p| p.is_file()) {
                            Some(p) => Msg::File(Some(p), None),
                            None => Msg::Download(code.clone()),
                        }
                    }
                    Target::Recording { .. } => {
                        dashboard::event(dashboard::Event::Choice(Arc::new(c.clone())))
                    }
                };
                if let Msg::Download(code) = msg {
                    if self.transfer {
                        self.error = Some("A download is already in progress.".into());
                        return Task::none();
                    }
                    self.transfer = true;
                    let id = s.generation;
                    let lang = self.hub.store.lang.clone();
                    return Task::perform(
                        smol::unblock(move || download(&code, &lang, true)),
                        move |result| Msg::Shelf(Saved(id, result)),
                    );
                }
                return self.update(msg);
            }
        }
        Task::none()
    }
}
