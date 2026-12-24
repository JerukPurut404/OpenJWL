use super::*;
use catalog::{Tab, Target, TABS};
use iced::widget::column;
use iced::widget::stack;
use shelf::{Action as A, PAGE};
const PAPER: Color = WHITE;
const BLACK: Color = Color::BLACK;
const ACCENT: Color = PURPLE;
const DIM: Color = iced::color!(0x616066);
fn face(c: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, state| button::Style {
        background: Some(
            if matches!(state, button::Status::Hovered | button::Status::Pressed) {
                LIGHT
            } else {
                c
            }
            .into(),
        ),
        text_color: INK,
        ..Default::default()
    }
}
fn panel(c: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style::default().color(INK).background(c)
}
fn control(name: &'static str, msg: Msg) -> El<'static> {
    tooltip(
        button(container(tinted(name, 1.05, "#604187")).center(42))
            .padding(0)
            .style(face(PAPER))
            .on_press(msg),
        text(name).size(13).color(INK),
        tooltip::Position::Bottom,
    )
    .style(panel(PAPER))
    .into()
}
fn action(title: &str, m: Msg) -> El<'_> {
    button(text(title).color(ACCENT).size(15))
        .padding([9, 12])
        .style(face(PAPER))
        .on_press(m)
        .into()
}
fn msg(a: A) -> Msg {
    Msg::Shelf(a)
}
impl App {
    pub(super) fn library_view(&self) -> El<'_> {
        let s = &self.shelf;
        let narrow = self.window_width < 800.;

        let header_action = |name, msg| self.toolbar_action(name, msg, 1.);
        let mut header = row![
            column![
                text("Library").size(21),
                text(self.language_name()).size(14)
            ]
            .width(Fill),
            header_action("Search", Msg::Go(Screen::Search))
        ]
        .align_y(Center);
        header = header
            .push(match s.tab {
                Tab::Downloaded => header_action("Sort", msg(A::Sort)),
                Tab::Updates => header_action("Reload", msg(A::Refresh)),
                _ => header_action(
                    "Translations",
                    dashboard::event(dashboard::Event::Languages(None)),
                ),
            })
            .push(header_action(
                "History",
                dashboard::event(dashboard::Event::History),
            ));
        let mut body = column![container(header)
            .padding([7, 14])
            .style(|_| self.toolbar_style())]
        .width(Fill)
        .height(Fill);
        let mut tabs = Row::new();
        for (t, label) in TABS {
            let active = t == s.tab;
            let caption = container(
                text(label)
                    .size(if narrow { 15 } else { 16 })
                    .color(if active { ACCENT } else { INK })
                    .font(if active { BOLD } else { Font::DEFAULT }),
            )
            .center_x(match t {
                Tab::Publications => 154,
                Tab::Video | Tab::Audio => 96,
                Tab::Downloaded => 150,
                Tab::Updates => 190,
            })
            .height(44)
            .align_y(Center);
            tabs = tabs.push(
                button(column![
                    caption,
                    container(text(""))
                        .width(match t {
                            Tab::Publications => 154,
                            Tab::Video | Tab::Audio => 96,
                            Tab::Downloaded => 150,
                            Tab::Updates => 190,
                        })
                        .height(3)
                        .style(panel(if active { ACCENT } else { GRAY }))
                ])
                .padding(0)
                .on_press(msg(A::Select(t)))
                .style(face(WHITE)),
            )
        }
        let mut bar = row![scrollable(tabs)
            .id(scrollable::Id::new("tabs"))
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(2).scroller_width(2)
            ))
            .width(Fill)]
        .align_y(Center);
        if narrow {
            let pos = TABS
                .iter()
                .position(|(t, _)| *t == s.tab)
                .unwrap_or_default();
            bar = bar.push(control("Next", msg(A::Select(TABS[(pos + 1) % 5].0))))
        }
        body = body.push(container(bar).style(panel(WHITE)));
        if let Some((_, title)) = s.trail.last() {
            body = body.push(
                container(
                    row![
                        control("Previous", msg(A::Back)),
                        text(title).size(18).width(Fill),
                        control("Reload", msg(A::Refresh))
                    ]
                    .align_y(Center),
                )
                .style(panel(PAPER)),
            )
        }
        if let Some(e) = &self.error {
            body = body.push(row![
                text(e).color(ACCENT).width(Fill),
                action("Dismiss", Msg::Dismiss)
            ])
        }
        if let Some(status) = self
            .hub
            .working
            .or(self.busy.then_some("Opening…"))
            .or(self.transfer.then_some("Loading…"))
        {
            body = body.push(container(text(status).color(ACCENT)).padding(10))
        }
        let mut list = Column::new().spacing(2).width(Fill);
        if s.loading {
            list = list.push(
                container(
                    text(if s.tab == Tab::Updates {
                        "Checking downloaded publications…"
                    } else {
                        "Loading…"
                    })
                    .color(DIM),
                )
                .padding(14),
            )
        }
        if !s.list.status.is_empty() {
            list = list.push(
                row![
                    container(text(&s.list.status).size(15).color(DIM))
                        .padding(12)
                        .width(Fill),
                    action("Refresh", msg(A::Refresh))
                ]
                .align_y(Center),
            )
        }
        let mut i = s.offset;
        let end = (i + PAGE).min(s.list.rows.len());
        let mut last = "";
        while i < end {
            let section = &s.list.rows[i].section;
            if !section.is_empty() && last != section {
                list = list.push(container(text(section).font(BOLD).size(23)).padding([10, 0]));
                last = section
            }
            let mut pair = row![self.library_card(i)];
            i += 1;
            if self.window_width >= 1000. {
                if i < end && s.list.rows[i].section == *section {
                    pair = pair.push(self.library_card(i));
                    i += 1
                } else {
                    pair = pair.push(horizontal_space())
                }
            }
            list = list.push(pair.spacing(3))
        }
        if s.list.rows.len() > PAGE {
            let mut pages = Row::new().align_y(Center);
            if s.offset > 0 {
                pages = pages.push(action("Previous", msg(A::Page(s.offset - PAGE))))
            }
            pages = pages
                .push(horizontal_space())
                .push(text(format!("{}–{} of {}", s.offset + 1, end, s.list.rows.len())).color(DIM))
                .push(horizontal_space());
            if end < s.list.rows.len() {
                pages = pages.push(action("Next", msg(A::Page(end))))
            }
            list = list.push(pages)
        }
        body = body.push(
            scrollable(container(list).padding(if narrow { 8 } else { 14 }))
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new().width(4).scroller_width(4),
                ))
                .id(scrollable::Id::new("body"))
                .height(Fill)
                .width(Fill),
        );
        container(body)
            .style(panel(GRAY))
            .width(Fill)
            .height(Fill)
            .into()
    }
    fn library_card(&self, i: usize) -> El<'_> {
        let s = &self.shelf;
        let c = &s.list.rows[i];
        let art = s.images.get(&i);
        let open = msg(A::Open(i));
        let group = matches!(c.target, Target::Group(_));
        let h = if self.window_width < 600. { 80. } else { 90. };
        if group && s.tab == Tab::Video {
            // Keep the image inside its row. Nested Cover clipping layers can
            // paint across the footer in Iced 0.13's software renderer.
            let photo: El = match art {
                Some(pic) => image(pic.clone())
                    .filter_method(iced::widget::image::FilterMethod::Nearest)
                    .width(Fill)
                    .height(h)
                    .content_fit(ContentFit::Fill)
                    .into(),
                None => container(tinted("Publications", 1.8, "#aaaaaa"))
                    .center_y(h)
                    .center_x(Fill)
                    .into(),
            };
            let backdrop = container(container(photo).max_width(h * 3.6)).align_right(Fill);
            let title = container(text(&c.title).size(17).color(WHITE))
                .padding([0, 10])
                .width(Fill)
                .height(h)
                .align_y(Center);
            return button(stack![backdrop, title])
                .width(Fill)
                .style(face(BLACK))
                .padding(0)
                .on_press(open)
                .into();
        }
        let icon = match &c.target {
            Target::Group(k) => match k.as_str() {
                "books" | "brochures" | "tracts" | "series" | "watch" | "awake" | "workbook" => {
                    k.as_str()
                }
                "programs" => "Meetings",
                "indexes" => "Search",
                "guides" => "Contents",
                "ConvReleases" => "Meetings",
                _ => "Publications",
            },
            Target::Recording { .. } | Target::Play(_) => "Music",
            _ if c.section == "Bibles" => "Bible",
            _ => "books",
        };
        let picture: El = if let Some(pic) = art {
            image(pic.clone())
                .filter_method(iced::widget::image::FilterMethod::Nearest)
                .content_fit(ContentFit::Fill)
                .width(h)
                .height(h)
                .into()
        } else {
            container(tinted(icon, 1.95, "#686670")).center(h).into()
        };
        let mut info = column![text(&c.title).size(if self.window_width < 520. { 16 } else { 17 })]
            .width(Fill)
            .spacing(8);
        if !c.detail.is_empty() {
            info = info.push(text(&c.detail).size(13).color(DIM))
        }
        let mut content = row![picture, info].spacing(9).align_y(Center);
        let local = matches!(c.target, Target::Local(_));
        if !group && !local {
            let mut right = Column::new().align_x(Center).spacing(5);
            let icon = if matches!(c.target, Target::Update(_)) {
                "Reload"
            } else if matches!(c.target, Target::Recording { .. } | Target::Edition(_))
                && !c.path(&self.hub.store.lang).is_some_and(|p| p.is_file())
            {
                "Downloads"
            } else if local {
                "Options"
            } else {
                "Next"
            };
            right = right.push(tinted(icon, 0.92, "#686670"));
            if c.size > 0 {
                right = right.push(
                    text(if c.size >= 1_000_000 {
                        format!("{:.0} MB", c.size as f64 / 1e6)
                    } else {
                        format!("{} KB", c.size / 1000)
                    })
                    .size(12)
                    .color(DIM),
                )
            }
            content = content.push(right)
        }
        let mut line = row![button(content)
            .width(Fill)
            .padding(iced::Padding {
                right: 10.,
                ..Default::default()
            })
            .style(on_white)
            .on_press(open.clone())]
        .align_y(Center);
        if !group {
            let mut options = column![tinted("Options", 0.92, "#604187")]
                .align_x(Center)
                .spacing(10);
            if local {
                options = options.push(
                    text(format!("{:.1} MB", c.size as f64 / 1e6))
                        .size(12)
                        .color(DIM),
                )
            }
            line = line.push(
                button(
                    container(options)
                        .center_x(if local { 61 } else { 42 })
                        .center_y(h),
                )
                .style(on_white)
                .padding(0)
                .on_press(dashboard::event(dashboard::Event::Menu(Arc::new(
                    c.clone(),
                )))),
            )
        }
        container(line).width(Fill).style(panel(WHITE)).into()
    }
}
