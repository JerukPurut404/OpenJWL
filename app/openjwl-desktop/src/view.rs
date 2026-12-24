pub(crate) use panels::PENS;
#[path = "bible.rs"]
mod bible;
#[path = "home.rs"]
mod home;
#[path = "library_ui.rs"]
mod library_ui;
#[path = "panels.rs"]
mod panels;
use super::*;
use iced::{
    font::Weight,
    widget::{
        button, column, container, horizontal_space, image, row, scrollable, svg, text, tooltip,
        Column, Row,
    },
    Alignment::Center,
    Border, Color, ContentFit, Element, Font,
    Length::Fill,
};
type El<'a> = Element<'a, Msg>;
const PURPLE: Color = iced::color!(0x5b3c88);
const BLUE: Color = iced::color!(0x375d9a);
const INK: Color = iced::color!(0x222225);
const GRAY: Color = iced::color!(0xf1f1f1);
const RAIL: Color = iced::color!(0xdadada);
const WHITE: Color = Color::WHITE;
const LIGHT: Color = iced::color!(0xe6dff0);
const BOLD: Font = Font {
    weight: Weight::Bold,
    ..Font::DEFAULT
};
fn bg(c: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style::default().background(c).color(INK)
}
fn flat(c: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, s| button::Style {
        background: Some(
            if matches!(s, button::Status::Hovered | button::Status::Pressed) {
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
// Let the existing white surface show through until a button is highlighted.
fn on_white(_: &Theme, status: button::Status) -> button::Style {
    button::Style {
        background: matches!(status, button::Status::Hovered | button::Status::Pressed)
            .then_some(LIGHT.into()),
        text_color: INK,
        ..Default::default()
    }
}
fn label(t: &str, m: Msg) -> El<'_> {
    button(text(t).size(16).color(BLUE))
        .style(flat(Color::TRANSPARENT))
        .padding([6, 9])
        .on_press(m)
        .into()
}
fn heading(t: &str) -> El<'_> {
    text(t).size(22).font(BOLD).into()
}

fn icon(name: &str, purple: bool, scale: f32) -> El<'static> {
    tinted(name, scale, if purple { "#604187" } else { "#424247" })
}
fn tinted(name: &str, scale: f32, stroke: &str) -> El<'static> {
    let path=match name{
"books"=>"M3 2h15v20H3zM20 5h2v15h-2M8 7h6M8 10h6",
"brochures"=>"M3 2h15v20H3zM20 5h2v15h-2M6 5h9M6 7h6M7 16l2-6 2 6H7M9 16v3M6 19h8M12 12a2 2 0 1 0 4 0 2 2 0 1 0-4 0",
"tracts"=>"M5 4h10q2 0 2 2v13q0 2-2 2H5q-2 0-2-2V6q0-2 2-2M3 12h14M7 15h6M7 18h4M20 6q2 0 2 2v9q0 2-2 2",
"series"=>"M2 21V8h20v13M3 5h18M5 2h14M5 11h5v5H5zM13 11h6M13 14h4",
"watch"=>"M2 3h4v2h2V3h3v2h2V3h3v2h2V3h4v7h-2v2h-2v9H6v-9H4v-2H2z",
"awake"=>"M8 2h8l-2 13h-4zM10 18h4v4h-4z",
"workbook"=>"M3 2h15v20H3zM20 5h2v15h-2M7 13v-1l3-2a2 2 0 1 1 2 0l3 2v1M6 15h9M8 15l1 2M13 15l-1 2",
"Sort"=>"M6 22V2l-4 4M6 2l4 4M18 2v20l-4-4M18 22l4-4",
"Options"=>"M12 4v.5M12 12v.5M12 20v.5",

"Bible"=>"M2 14l5-10q5-1 8 3 3-2 8 0l-5 12q-5-2-8-1-3-3-8-2zM15 7l-4 9M2 18q5 0 8 2 4-1 8 1l4-9",
"Publications"=>"M2 7h15v12H2zM5 4h15v9M7 10l5 3-5 3zM22 14l-5 1v6M22 14v5M17 21q-5-1-2-2h2M22 19q-5-1-2-2h2",
"Translations" | "Language"=>"M2 3h12v10H8l-4 3v-3H2zM11 15v4h5l4 3v-3h2V8h-6M5 11l3-6 3 6M6 9h4M14 13h6M17 11v2M15 13l4 4M19 13l-4 4",
"Chapter audio"=>"M2 17v-5a10 10 0 0 1 20 0v5M2 13h5v8H5q-3 0-3-3zM22 13h-5v8h2q3 0 3-3z",
"Downloads"=>"M8 16H6a5 5 0 0 1-1-10 7 7 0 0 1 13 1 4.5 4.5 0 0 1 0 9h-2M12 11v11m-4-4 4 4 4-4",
"Bookmarks"=>"M6 2h12v20l-6-5-6 5z",
"More"=>"M3 12h1m7 0h1m7 0h1",
"Daily text"=>"M3 5h18v16H3zM7 2v6M17 2v6M3 10h18M8 15h8",
"Meetings"=>"M5 13v-2l5-2V7a3 3 0 1 1 4 0v2l5 2v2M2 16h20M6 16l2 6M18 16l-2 6",
"Wheat"=>"M12 22V7M12 8Q7 4 12 1Q17 4 12 8M12 13Q5 13 5 6Q12 7 12 13M12 13Q19 13 19 6Q12 7 12 13M12 19Q5 19 5 13Q12 14 12 19M12 19Q19 19 19 13Q12 14 12 19",
"Sheep"=>"M6 17Q1 16 3 11Q1 6 7 6Q10 1 14 5Q20 4 19 9M6 17H15M7 17V21M14 17V21M14 10Q18 7 22 10L20 16Q17 19 15 15ZM19 12h.2",
"Music"=>"M8 18V5l13-3v14M8 18a3 3 0 1 1-3-3h3M21 16a3 3 0 1 1-3-3h3",
"Search"=>"M17 10a7 7 0 1 0-14 0 7 7 0 1 0 14 0M15 15l7 7",
"Online"=>"M22 12a10 10 0 1 0-20 0 10 10 0 1 0 20 0M2 12h20M12 2q-9 10 0 20 9-10 0-20",
"Study"=>"M2 9l4-6h12l4 6-10 13zM2 9h20M8 9l4-6 4 6-4 13zM6 3l2 6M18 3l-2 6",

 "Menu"=>"M2 5h20M2 12h20M2 19h20",
 "Home"=>"M2 12L12 2l10 10M5 10v11h5v-7h4v7h5V10M17 7V3h3v7",
 "Contents"=>"M12 6Q7 3 2 4v15q5-1 10 2 5-3 10-2V4q-5-1-10 2v15",
 "Pictures"=>"M2 6h17v15H2zM5 3h17v15M2 18l6-6 4 4 3-3 4 4M13 10a1.5 1.5 0 1 1 3 0 1.5 1.5 0 1 1-3 0",
 "Favorites"=>"M2 9l4-6h12l4 6-10 13zM2 9h20M8 9l4-6 4 6-4 13zM6 3l2 6M18 3l-2 6",
 "Create backup"=>"M7 18H6a5 5 0 0 1-1-9.9A7 7 0 0 1 18.5 9a4.5 4.5 0 0 1-.5 9h-1M12 21V10m-4 4 4-4 4 4",
 "Restore backup"=>"M7 18H6a5 5 0 0 1-1-9.9A7 7 0 0 1 18.5 9a4.5 4.5 0 0 1-.5 9h-1M12 10v11m-4-4 4 4 4-4",
 "History"=>"M3 4v6h6M3 10a9 9 0 1 1 2 8M12 7v5l4 2",
 "Reload"=>"M2 10a10 10 0 0 1 18-3l2 3M22 5v5h-5M22 14a10 10 0 0 1-18 3l-2-3M2 19v-5h5",
 "Settings"=>"M9 2h6l.5 3 2 1 3-1 2 5-2.5 2 2.5 2-2 5-3-1-2 1-.5 3H9l-.5-3-2-1-3 1-2-5L4 12l-2.5-2 2-5 3 1 2-1zM8 12a4 4 0 1 0 8 0 4 4 0 1 0-8 0",
 "Open file"=>"M2 19V4h7l3 3h9v3M2 20l4-10h17l-4 10z",
 "Text size"=>"M2 19L8 4l6 15M4 14h8M15 19l4-10 4 10M16 16h6",
 "Close"=>"M5 5l14 14M19 5L5 19",
 "Previous"=>"M15 4l-8 8 8 8",
 "Share" | "Share link"=>"M3 19Q3 10 14 9V4l8 8-8 7v-5q-7-1-11 5z",
 "Next"=>"M9 4l8 8-8 8",
 _=>"M12 2l3 7 7 .5-5 5 1 7-6-3.5-6 3.5 1-7-5-5L9 9z"
 };

    let fill = if name == "Remove favorite" {
        "#604187"
    } else {
        "none"
    };
    let weight = if matches!(name, "More" | "Options") {
        3.0
    } else {
        1.35
    };
    let xml = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{path}" fill="{fill}" stroke="{stroke}" stroke-width="{weight}" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
    );
    svg(svg::Handle::from_memory(xml.into_bytes()))
        .width(21. * scale)
        .height(21. * scale)
        .into()
}
fn tool(name: &'static str, m: Msg) -> El<'static> {
    scaled_tool(name, m, 1.)
}
fn scaled_tool(name: &'static str, m: Msg, scale: f32) -> El<'static> {
    icon_tool(name, m, scale, "#604187", LIGHT)
}
fn icon_tool(name: &'static str, m: Msg, scale: f32, stroke: &str, hover: Color) -> El<'static> {
    tooltip(
        button(container(tinted(name, 1.05 * scale, stroke)).center(42. * scale))
            .padding(0)
            .style(move |_, state| button::Style {
                background: matches!(state, button::Status::Hovered | button::Status::Pressed)
                    .then_some(hover.into()),
                ..Default::default()
            })
            .on_press(m),
        text(name).size(13),
        tooltip::Position::Bottom,
    )
    .style(container::rounded_box)
    .into()
}
fn strip<'a>(items: Row<'a, Msg>) -> El<'a> {
    scrollable(items)
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new()
                .width(4)
                .scroller_width(4)
                .spacing(5),
        ))
        .width(Fill)
        .into()
}
impl App {
    fn short_window(&self) -> bool {
        self.window_height < 500.
    }
    fn narrow(&self) -> bool {
        self.window_width < 540.
    }
    fn gutter(&self) -> u16 {
        if self.narrow() {
            9
        } else if self.short_window() {
            12
        } else {
            20
        }
    }
    fn page_width(&self, base: f32) -> f32 {
        base + ((self.window_width - 1100.) * 0.32).clamp(0., 260.)
    }
    fn ui_scale(&self) -> f32 {
        if self.window_width < 400. {
            0.72
        } else if self.narrow() || self.short_window() {
            0.83
        } else {
            1.
        }
    }
    pub fn view(&self) -> El<'_> {
        let body = if let Some(p) = self.player.as_ref().filter(|p| !p.mini) {
            self.video_view(p)
        } else if self.screen == Screen::Publications {
            self.library_view()
        } else {
            self.page()
        };
        if self.player.as_ref().is_some_and(|p| p.fullscreen) && self.dashboard.dialog.is_none() {
            return container(body)
                .style(bg(WHITE))
                .width(Fill)
                .height(Fill)
                .into();
        }
        let body = if let Some(p) = self.player.as_ref().filter(|p| p.mini) {
            column![container(body).height(Fill), self.mini_bar(p)].into()
        } else {
            body
        };
        let frame = self.frame(body);
        if let Some(pic) = &self.hub.photo {
            let overlay = container(column![
                row![
                    text("Picture").size(18).width(Fill),
                    label("Close", Msg::Photo(None))
                ]
                .align_y(Center),
                iced::widget::image::viewer(pic.clone())
                    .width(Fill)
                    .height(Fill)
            ])
            .padding(16)
            .width(Fill)
            .height(Fill)
            .style(bg(WHITE));
            return iced::widget::stack![frame, iced::widget::opaque(overlay)].into();
        }
        frame
    }
    fn toolbar_height(&self) -> u16 {
        if self.short_window() {
            44
        } else {
            58
        }
    }
    fn toolbar_colors(&self) -> (Color, Color) {
        let background = self.extensions.heading.unwrap_or(PURPLE);
        let linear = background.into_linear();
        let luminance = linear[0] * 0.2126 + linear[1] * 0.7152 + linear[2] * 0.0722;
        (
            background,
            if luminance > 0.179 {
                Color::BLACK
            } else {
                WHITE
            },
        )
    }
    fn toolbar_style(&self) -> container::Style {
        let (background, foreground) = self.toolbar_colors();
        container::Style::default()
            .background(background)
            .color(foreground)
    }
    fn toolbar_action(&self, name: &'static str, message: Msg, scale: f32) -> El<'static> {
        let (_, color) = self.toolbar_colors();
        icon_tool(
            name,
            message,
            scale,
            if color == WHITE { "#ffffff" } else { "#000000" },
            Color { a: 0.14, ..color },
        )
    }
    fn page(&self) -> El<'_> {
        use Screen::*;
        let scale = self.ui_scale();
        let title = match self.screen {
            Home => "Home",
            Bible => {
                if self.hub.passage.symbol == "nwtsty" {
                    "Study Bible"
                } else {
                    "Bible"
                }
            }
            Publications => "Publications",
            Daily => "Daily text",
            Meetings => "Meetings",
            Music if self.hub.audio_book.is_some() => "Audio",
            Music => "Playlists",
            Search => "Search",
            Online => "Online",
            Study => "Personal Study",
            Contents => "Contents",
            Gallery => "Pictures",

            Stars => "Favorites",
            Settings => "Settings",
            Read => self
                .book
                .as_ref()
                .map(|b| b.title.as_str())
                .unwrap_or("Read"),
        };
        let action = |n, m| self.toolbar_action(n, m, scale);
        let bar_height = self.toolbar_height();
        let mut top = row![
            text(title)
                .font(BOLD)
                .size(if self.narrow() { 15 } else { 17 })
                .width(Fill),
            action("Search", Msg::Go(Search))
        ];
        if self.screen == Home {
            top = row![
                horizontal_space().width(if self.window_width >= 640. {
                    126. * scale
                } else {
                    0.
                }),
                text(title).font(BOLD).size(18).align_x(Center).width(Fill),
                action("Reload", dashboard::event(dashboard::Event::Refresh)),
                action("Settings", Msg::Go(Settings))
            ];
        } else if self.screen == Daily {
            top = row![
                text(title)
                    .font(BOLD)
                    .size(if self.narrow() { 15 } else { 18 })
                    .width(Fill),
                action(
                    "Translations",
                    dashboard::event(dashboard::Event::Languages(None))
                )
            ];
        } else if self.screen == Study {
            use exchange::Action;
            top = row![
                text(title)
                    .font(BOLD)
                    .size(if self.narrow() { 15 } else { 17 })
                    .width(Fill),
                action("Create backup", Msg::Exchange(Action::Export(None))),
                action("Restore backup", Msg::Exchange(Action::Pick(false)))
            ];
        } else if self.screen == Meetings {
            top = row![
                column![
                    text("Meetings").size(18),
                    text(self.language_name()).size(13)
                ]
                .width(Fill),
                action(
                    "Translations",
                    dashboard::event(dashboard::Event::Languages(None))
                ),
                action("Share", Msg::Week(meetings::Action::Share))
            ];
        } else if self.screen == Bible {
            use dashboard::{event, Event as E};
            let p = &self.hub.passage;
            let name = if self.reading() && self.hub.supplement.is_none() {
                p.chapter_heading()
            } else {
                title.to_owned()
            };
            top = row![
                text(name)
                    .font(BOLD)
                    .size(if self.narrow() { 14 } else { 17 })
                    .height(40)
                    .align_y(Center)
                    .width(Fill),
                action("Search", event(E::BibleSearch)),
                action("Bookmarks", Msg::Bookmarks)
            ];
            if self.reading() && self.hub.supplement.is_none() {
                top = top.push(action("Chapter audio", event(E::ChapterAudio)));
            }
            top = top.push(action("Language", event(E::BibleLanguages)));
        } else if self.reading() {
            let name = self
                .book
                .as_ref()
                .map(|b| b.title.as_str())
                .unwrap_or("Read");
            let toolbar_study = self.short_window() || self.narrow();
            let limit = ((self.window_width
                - if toolbar_study { 42. * scale } else { 0. }
                - 72.
                - 42. * scale * if self.window_width >= 640. { 7. } else { 6. })
                / 10.)
                .max(3.) as usize;
            let name = if name.chars().count() > limit {
                format!("{}…", name.chars().take(limit - 1).collect::<String>())
            } else {
                name.to_string()
            };
            let mut reader_top = row![
                action(
                    "Contents",
                    if self.screen == Read {
                        Msg::Go(Contents)
                    } else {
                        Msg::Tab(self.hub.tab)
                    }
                ),
                text(name)
                    .size(if self.narrow() { 14 } else { 17 })
                    .font(BOLD)
                    .width(Fill)
                    .height(42)
                    .align_y(Center)
            ];
            if self.window_width >= 640. {
                reader_top = reader_top.push(action("Search", Msg::Go(Search)));
            }
            if let Some(b) = &self.book {
                let starred = self
                    .prefs
                    .stars
                    .iter()
                    .any(|(p, i, _)| p == &b.path && *i == self.index);
                reader_top = reader_top.push(action(
                    if starred {
                        "Remove favorite"
                    } else {
                        "Add favorite"
                    },
                    Msg::Star,
                ));
            }
            if toolbar_study {
                reader_top = reader_top.push(action("Study", Msg::StudyPane));
            }
            top = reader_top
                .push(action("Text size", Msg::TextSize))
                .push(action("Bookmarks", Msg::Bookmarks));
        } else {
            top = top.push(action("Open file", Msg::Open))
        }
        let options = if self.screen == Daily {
            dashboard::event(dashboard::Event::DailyMenu)
        } else if matches!(self.screen, Read | Contents | Gallery) {
            self.book
                .as_ref()
                .and_then(|b| b.menu.clone())
                .map(|c| dashboard::event(dashboard::Event::Menu(c)))
                .unwrap_or(Msg::More)
        } else {
            Msg::More
        };
        let top = top.push(action(
            "History",
            dashboard::event(dashboard::Event::History),
        ));
        let top = if matches!(self.screen, Home | Meetings | Study) {
            top
        } else {
            top.push(if self.screen == Bible {
                action("Share link", dashboard::event(dashboard::Event::ShareBible))
            } else {
                action("More", options)
            })
        }
        .align_y(Center)
        .padding([0, if self.narrow() { 4 } else { 12 }])
        .height(bar_height);
        let mut main = column![
            container(top).width(Fill).style(|_| self.toolbar_style()),
            container("")
                .width(Fill)
                .height(1)
                .style(bg(iced::color!(0xc9c9c9)))
        ];
        if self.more && !matches!(self.screen, Home | Bible | Meetings | Study) {
            main = main.push(
                container(strip(
                    row![
                        label("Open file", Msg::Open),
                        label("Search", Msg::Go(Search)),
                        label("Contents", Msg::Go(Contents)),
                        label("Pictures", Msg::Go(Gallery)),
                        label("Daily text", Msg::Go(Daily)),
                        label("Favorites", Msg::Go(Stars)),
                        label("Playlists", Msg::StudyOverview),
                        label("Online", Msg::Go(Online)),
                        label("Settings", Msg::Go(Settings)),
                        label("Reload", Msg::Reload)
                    ]
                    .spacing(4),
                ))
                .width(Fill)
                .style(bg(WHITE)),
            );
        }
        if self.screen == Bible && !self.hub.passage.books.is_empty() && !self.reading() {
            main = main.push(self.bible_tabs())
        }
        // Keep the scrollable at a stable child index while a verse loads.
        let mut notices = Column::new();
        if let Some(status) = self.hub.working {
            notices = notices.push(container(text(status).color(PURPLE)).padding(8))
        }
        if self.busy {
            notices = notices
                .push(container(text("Loading publication…").size(14).color(PURPLE)).padding(8))
        }
        if let Some(e) = &self.error {
            notices = notices.push(
                row![text(e).width(Fill), label("Dismiss", Msg::Dismiss)]
                    .padding(10)
                    .align_y(Center),
            )
        }
        if self.reading() && self.hub.text_size {
            notices = notices.push(
                container(
                    row![
                        text("A").size(14),
                        iced::widget::slider(14..=32, self.prefs.size, Msg::SetSize).width(Fill),
                        text("A").size(28),
                        text(format!("{} px", self.prefs.size)).size(14),
                        label("Done", Msg::TextSize)
                    ]
                    .align_y(Center)
                    .spacing(if self.narrow() { 4 } else { 12 })
                    .padding([6, if self.narrow() { 4 } else { 14 }])
                    .width(Fill),
                )
                .center_x(Fill)
                .style(bg(GRAY)),
            );
        }
        main = main.push(notices);
        let body = match self.screen {
            Home => self.home(),
            Daily | Bible | Publications | Meetings | Music | Search | Online | Study => {
                self.panels()
            }
            Read => self.reader(),
            Settings => self.preferences(),
            Stars => self.list(),
            Contents | Gallery => self.contents(),
        };
        let inline_nav = self.reading() && self.narrow();
        let body: El = if inline_nav {
            let mut nav = Row::new().align_y(Center);
            if let Some(prev) = self.adjacent_page(-1) {
                nav = nav.push(label("‹ Previous", prev))
            }
            nav = nav.push(horizontal_space());
            if let Some(next) = self.adjacent_page(1) {
                nav = nav.push(label("Next ›", next))
            }
            column![nav, body].into()
        } else {
            body
        };
        let page = scrollable(container(body).width(Fill))
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new().width(4).scroller_width(4),
            ))
            .width(Fill)
            .id(scrollable::Id::new("body"))
            .height(Fill);
        let mut area = Row::new().height(Fill).width(Fill);
        if self.reading() && !inline_nav {
            let edge = |name, delta| {
                let mut arrow = container("").width(32).height(Fill);
                if self.adjacent_page(delta).is_some() {
                    arrow = container(scaled_tool(name, Msg::Step(delta), 0.75))
                        .center_y(Fill)
                        .width(32);
                }
                arrow
            };
            area = area
                .push(edge("Previous", -1))
                .push(page)
                .push(edge("Next", 1));
        } else {
            area = area.push(page)
        }
        let open = self.hub.study || self.hub.draft.is_some();
        let content: El = if self.window_width < 820. {
            let mut layers = iced::widget::Stack::new().push(area);
            if open {
                layers = layers.push(iced::widget::opaque(self.pane()))
            }
            layers.into()
        } else {
            if open {
                area = area
                    .push(container("").width(1).height(Fill).style(bg(RAIL)))
                    .push(self.pane())
            }
            area.into()
        };
        let mut layers = iced::widget::Stack::new().push(content);
        if let Some(mark) = self.hub.highlight.as_ref().filter(|_| self.reading()) {
            let tight = self.window_width < 400.;
            let mut tools = Row::new()
                .spacing(if tight { 2 } else { 5 })
                .align_y(Center);
            for (i, pen) in PENS.iter().enumerate().skip(1) {
                let swatch = button(
                    container(text(if mark.color == i { "✓" } else { "" }).color(INK))
                        .center(if tight { 25 } else { 32 }),
                )
                .padding(0)
                .style(flat(*pen))
                .on_press(Msg::Paint(i));
                tools = tools.push(swatch);
            }
            let mut location = mark.clone();
            location.selection = None;
            location.ranges.clear();
            location.color = 0;
            tools = tools
                .push(label("Erase", Msg::Paint(0)))
                .push(label("Note", Msg::Edit(location)))
                .push(label("×", Msg::CancelHighlight));
            let bar = container(tools.wrap())
                .padding(if tight { 4 } else { 8 })
                .style(|_| container::Style {
                    background: Some(WHITE.into()),
                    border: Border::default().color(PURPLE).width(1).rounded(9),
                    ..Default::default()
                });
            layers = layers.push(
                container(iced::widget::opaque(bar))
                    .padding(if tight { 4 } else { 12 })
                    .center_x(Fill)
                    .align_bottom(Fill),
            );
        } else if self.screen != Bible
            && self.reading()
            && !open
            && !self.short_window()
            && !self.narrow()
        {
            let toggle = button(container(tinted("Study", 1.1, "#ffffff")).center(48))
                .padding(0)
                .on_press(Msg::StudyPane)
                .style(|_, state| button::Style {
                    background: Some(
                        if state == button::Status::Hovered {
                            iced::color!(0x412766)
                        } else {
                            PURPLE
                        }
                        .into(),
                    ),
                    border: Border::default().rounded(24),
                    ..Default::default()
                });
            layers = layers.push(
                container(
                    tooltip(toggle, "Study Content", tooltip::Position::Left)
                        .style(container::rounded_box),
                )
                .padding(16)
                .align_right(Fill)
                .align_bottom(Fill),
            );
        }
        main = main.push(layers);
        container(main)
            .width(Fill)
            .height(Fill)
            .style(move |theme| {
                if self.reading() {
                    container::Style::default().color(INK)
                } else {
                    bg(WHITE)(theme)
                }
            })
            .into()
    }
    fn list(&self) -> El<'_> {
        let mut list = column![heading("Favorites")].padding(24).spacing(10);
        {
            for c in &self.dashboard.rows[0] {
                let item = Arc::new(c.clone());
                list = list.push(row![
                    container(label(
                        &c.title,
                        dashboard::event(dashboard::Event::Open(item.clone(), None))
                    ))
                    .width(Fill),
                    tool("More", dashboard::event(dashboard::Event::Menu(item)))
                ])
            }
            for (p, i, t) in &self.prefs.stars {
                list = list.push(label(t, Msg::File(Some(p.clone()), Some(*i))))
            }
            if self.prefs.stars.is_empty() && self.dashboard.rows[0].is_empty() {
                list = list.push(text("Select the star while reading to add a favorite."))
            }
        }
        list.into()
    }
    fn contents(&self) -> El<'_> {
        let Some(b) = &self.book else {
            return container(label("Open a JWPUB file", Msg::Open))
                .padding(25)
                .into();
        };
        let mut list = column![
            text(&b.title).font(BOLD).size(25),
            row![
                label("CONTENTS", Msg::Go(Screen::Contents)),
                label("PICTURES", Msg::Go(Screen::Gallery)),
                horizontal_space(),
                tool("Open file", Msg::Open)
            ]
            .align_y(Center),
            container("").height(1).width(Fill).style(bg(RAIL))
        ]
        .padding(self.gutter())
        .spacing(4);
        if self.screen == Screen::Gallery {
            for (i, pic) in &b.pictures {
                list = list.push(
                    button(
                        row![
                            image(pic.clone())
                                .width(if self.narrow() { 80 } else { 156 })
                                .height(if self.narrow() { 56 } else { 86 })
                                .content_fit(ContentFit::Cover),
                            text(&b.titles[*i]).width(Fill)
                        ]
                        .spacing(15)
                        .align_y(Center),
                    )
                    .width(Fill)
                    .style(flat(WHITE))
                    .on_press(Msg::Read(*i)),
                )
            }
            if b.pictures.is_empty() {
                list = list.push(text("No picture previews available."))
            }
        } else {
            for (i, t) in b.titles.iter().enumerate() {
                let current = i == self.index;
                let mut entry = Row::new().spacing(12).align_y(Center).padding([8, 10]);
                if let Some((_, pic)) = b.pictures.iter().find(|(section, _)| *section == i) {
                    entry = entry.push(
                        image(pic.clone())
                            .width(72)
                            .height(54)
                            .content_fit(ContentFit::Cover),
                    );
                }
                entry = entry.push(
                    text(t)
                        .shaping(text::Shaping::Advanced)
                        .size(17)
                        .color(if current { PURPLE } else { INK })
                        .width(Fill),
                );
                if current {
                    entry = entry.push(icon("Contents", true, 0.9))
                }
                list = list
                    .push(
                        button(entry)
                            .padding(0)
                            .width(Fill)
                            .style(flat(if current { LIGHT } else { WHITE }))
                            .on_press(Msg::Read(i)),
                    )
                    .push(container("").width(Fill).height(1).style(bg(RAIL)));
            }
        }
        container(list.max_width(self.page_width(900.)))
            .center_x(Fill)
            .into()
    }
    fn reader(&self) -> El<'_> {
        let mut page = Column::new()
            .spacing(0)
            .padding(if self.window_width < 600. { 6 } else { 22 })
            .max_width(self.page_width(780.).min(940.));
        let size = self.prefs.size;
        if let Some(article) = &self.article {
            let heading_index = article
                .iter()
                .position(|p| matches!(p, Piece::Rich(t) if t.style.heading>0));
            if self.screen == Screen::Read {
                if let Some(b) = &self.book {
                    page = page.push(
                        row![
                            label("Contents", Msg::Go(Screen::Contents)),
                            horizontal_space(),
                            text(format!("{} / {}", self.index + 1, b.titles.len()))
                                .color(PURPLE)
                                .size(14)
                        ]
                        .align_y(Center),
                    );
                    if heading_index.is_none() {
                        page = page.push(text(&b.titles[self.index]).font(BOLD).size(size + 12));
                    }
                }
            }
            if self.screen == Screen::Read {
                page = self.plugin_panels(page, "article");
            }
            let start = self.hub.focus.filter(|i| *i < article.len()).unwrap_or(0);
            if start > 0 {
                page = page.push(label("Show full article", Msg::Full))
            }
            let pane = if self.window_width >= 820. && (self.hub.study || self.hub.draft.is_some())
            {
                self.study_width() + 1.
            } else {
                0.
            };
            let viewport = self.window_width - 50. - 64. - pane;
            let mut previous = 0;
            for (i, part) in article.iter().enumerate().skip(start) {
                let metrics = match part {
                    Piece::Rich(p) => p.layout.at_width(viewport),
                    _ => formatted::BlockLayout::default(),
                };
                let gap = metrics.before.unwrap_or(size).max(previous);
                previous = metrics.after.unwrap_or(size);
                let elem: El = match part {
                    Piece::Rich(p) => {
                        let mark = self.paragraph(i, &p.plain());
                        let line = self.formatted_paragraph(
                            p,
                            metrics,
                            size,
                            Some(
                                self.current_mark(&mark)
                                    .cloned()
                                    .unwrap_or_else(|| mark.clone()),
                            ),
                        );
                        let line = self.marked(mark, line);
                        if let Some(field) = &p.choice {
                            let selected = self.hub.store.answers.get(&field.key);
                            let key = field.key.clone();
                            let control: El = if let Some(option) = &field.option {
                                iced::widget::radio(
                                    "",
                                    true,
                                    (selected == Some(option)).then_some(true),
                                    |_| Msg::Choice(key, Some(option.clone())),
                                )
                                .into()
                            } else {
                                iced::widget::checkbox("", selected.is_some())
                                    .on_toggle(move |on| {
                                        Msg::Choice(key.clone(), on.then(|| "1".into()))
                                    })
                                    .into()
                            };
                            row![control, line].align_y(Center).into()
                        } else {
                            line
                        }
                    }
                    Piece::Answer(key, label) => {
                        let Some(editor) = self.answers.get(key) else {
                            continue;
                        };
                        iced::widget::text_editor(editor)
                            .placeholder(label)
                            .padding(8)
                            .style(|theme, status| {
                                use iced::widget::text_editor;
                                let mut style = text_editor::default(theme, status);
                                style.border.radius = 4.into();
                                style.border.color =
                                    if matches!(status, text_editor::Status::Focused) {
                                        iced::color!(0x6385bf)
                                    } else {
                                        iced::color!(0xa7a7a7)
                                    };
                                style.value = iced::color!(0x4f4f4f);
                                style.placeholder = iced::color!(0x757575);
                                style
                            })
                            .size(size as f32 / 1.205)
                            .height((size as f32 * 3.1).max(54.))
                            .on_action(move |a| Msg::Answer(key.clone(), a))
                            .into()
                    }
                    Piece::Photo(p, link, divider) => with_divider(
                        button(
                            image(p.clone())
                                .width(Fill)
                                .height(iced::Length::Shrink)
                                .content_fit(ContentFit::Contain),
                        )
                        .padding(0)
                        .width(Fill)
                        .style(flat(WHITE))
                        .on_press(
                            link.as_ref()
                                .map(reference::Link::message)
                                .unwrap_or_else(|| Msg::Photo(Some(p.clone()))),
                        )
                        .into(),
                        *divider,
                    ),
                    Piece::Jump(t, i) => label(
                        t,
                        if self.screen == Screen::Bible {
                            Msg::Supplement(*i)
                        } else {
                            Msg::Read(*i)
                        },
                    ),
                    Piece::Missing => continue,
                };
                page = page.push(
                    container(elem)
                        .width(Fill)
                        .padding(iced::Padding::default().top(gap)),
                );
            }
            if self.screen == Screen::Read
                && self
                    .book
                    .as_ref()
                    .is_some_and(|b| self.index + 1 < b.titles.len())
            {
                page = page.push(label("Next section", Msg::Step(1)))
            }
        }
        // The window already clears to white. A document-sized background
        // would force a clipped fill on every scroll frame.
        container(page.push(iced::widget::vertical_space().height(64)))
            .center_x(Fill)
            .into()
    }
}
impl App {
    fn preferences(&self) -> El<'_> {
        let s = &self.hub.store;
        let mut list = column![]
            .width(Fill)
            .max_width(self.page_width(820.))
            .padding(self.gutter());
        let date = catalog::catalog_date(&s.lang);
        let folder = media_dir().display().to_string();
        list = list.push(
            row![
                text("EXTENSIONS")
                    .size(13)
                    .font(BOLD)
                    .color(PURPLE)
                    .width(Fill),
                label("Reload folders", Msg::ReloadExtensions)
            ]
            .align_y(Center),
        );
        for error in &self.extensions.errors {
            list = list.push(text(error).size(14).color(iced::color!(0xa63727)))
        }
        for (kind, title) in [("theme", "Reader themes"), ("plugin", "Plugins")] {
            list = list.push(
                row![
                    text(title)
                        .size(if self.window_width < 380. { 16 } else { 20 })
                        .font(BOLD)
                        .width(Fill),
                    label("Import JSON", Msg::ImportExtension(kind))
                ]
                .align_y(Center),
            );
            if kind == "theme" {
                list = list.push(text("Turn off the active theme to return to Light.").size(14));
            }
            for d in self
                .extensions
                .definitions
                .iter()
                .filter(|d| d.kind == kind)
            {
                let active = if kind == "theme" {
                    self.extensions.theme_id == d.id
                } else {
                    self.extensions.enabled.contains(&d.id)
                };
                let toggle = iced::widget::toggler(active).on_toggle(move |on| {
                    if kind == "theme" {
                        Msg::ReaderTheme(if on { d.id.clone() } else { String::new() })
                    } else {
                        Msg::ReaderPlugin(d.id.clone(), on)
                    }
                });
                list = list.push(
                    container(row![text(&d.name).size(17).width(Fill), toggle].align_y(Center))
                        .padding([10, 0]),
                );
                if active {
                    for option in &d.settings {
                        let current = d.choice(option, &s.extension_options);
                        let mut choices = Row::new().spacing(5);
                        for v in &option.choices {
                            choices = choices.push(
                                button(text(v).size(15))
                                    .padding([6, 10])
                                    .style(flat(if v == current { LIGHT } else { GRAY }))
                                    .on_press(Msg::ExtensionChoice(d.key(option), v.clone())),
                            );
                        }
                        list = list.push(
                            container(
                                column![text(&option.label).size(14).color(PURPLE), choices.wrap()]
                                    .spacing(6),
                            )
                            .padding([7, 12]),
                        );
                    }
                }
                list = list.push(iced::widget::horizontal_rule(1));
            }
        }
        for (group, name, detail, option) in [
            (
                "STREAMING AND DOWNLOADS",
                "Stream over cellular",
                "Allow streaming on detected mobile connections",
                Some((4, !s.no_stream_cell)),
            ),
            (
                "",
                "Download over cellular",
                "Applies to mobile connections detected by NetworkManager",
                Some((3, !s.block_cell)),
            ),
            (
                "",
                "Offline mode",
                "Use downloaded publications, media and cached listings",
                Some((0, s.offline)),
            ),
            ("", "Download media to", folder.as_str(), None),
            #[cfg(target_os = "linux")]
            (
                "PRESENTATION",
                "Second screen",
                self.presentation.description(s.second_screen),
                Some((5, s.second_screen)),
            ),
            (
                "PLAYLISTS",
                "Start paused",
                "Wait for Play when opening a video",
                Some((1, s.start_paused)),
            ),
            (
                "",
                "Repeat video",
                "Replay the video when it ends",
                Some((2, s.repeat)),
            ),
            ("ABOUT", "Version", env!("CARGO_PKG_VERSION"), None),
            ("", "Catalog date", date.as_str(), None),
            ("", "Support", "Open JW.org help for publications", None),
        ] {
            if !group.is_empty() {
                list = list
                    .push(container(text(group).color(PURPLE).size(13).font(BOLD)).padding([18, 0]))
            }
            let mut line = row![column![
                text(name).size(18),
                text(detail.to_owned())
                    .wrapping(text::Wrapping::WordOrGlyph)
                    .size(14)
                    .color(iced::color!(0x666666))
            ]
            .spacing(5)
            .width(Fill)]
            .align_y(Center);
            if let Some((i, on)) = option {
                line = line.push(iced::widget::toggler(on).on_toggle(move |_| Msg::Setting(i)))
            }
            let action = match name {
                "Download media to" => Some(Msg::PickFolder),
                "Support" => Some(Msg::Launch("https://www.jw.org/en/online-help/".into())),
                _ => None,
            };
            list = list
                .push(
                    button(line)
                        .on_press_maybe(action)
                        .padding([12, 0])
                        .style(flat(WHITE)),
                )
                .push(iced::widget::horizontal_rule(1))
        }
        container(list).center_x(Fill).into()
    }
    fn mini_bar<'a>(&'a self, p: &'a player::Player) -> El<'a> {
        use player::Control as C;
        let mut bar = Row::new().align_y(Center).spacing(4);
        if !self.narrow() {
            let name = p
                .variants
                .get(p.index)
                .map(|c| c.title.as_str())
                .or_else(|| p.path.file_name()?.to_str())
                .unwrap_or("Audio");
            bar = bar.push(text(name).size(14).width(Fill).height(22));
        }
        let toggle = if p.ended {
            "Replay"
        } else if p.paused {
            "Play"
        } else {
            "Pause"
        };
        bar = bar
            .push(label(toggle, Msg::Video(C::Toggle)))
            .push(
                iced::widget::slider(0.0..=p.duration.max(1.), p.pos.min(p.duration), |v| {
                    Msg::Video(C::Scrub(v))
                })
                .step(0.1_f32)
                .on_release(Msg::Video(C::Resume))
                .width(Fill),
            )
            .push(label("Restore", Msg::Video(C::Mini)))
            .push(label("Close", Msg::Video(C::Close)));
        container(bar)
            .padding([4, 6])
            .width(Fill)
            .style(bg(LIGHT))
            .into()
    }
    fn video_view<'a>(&'a self, p: &'a player::Player) -> El<'a> {
        use dashboard::{event, Event as E};
        use player::Control as C;
        let card = p.variants.get(p.index);
        let title = card
            .map(|v| v.title.as_str())
            .or_else(|| p.path.file_name()?.to_str())
            .unwrap_or("Media");
        let control = |name: &'static str, cmd| label(name, Msg::Video(cmd));

        let mut top = row![
            tool("Previous", Msg::Video(C::Close)),
            text(title)
                .font(BOLD)
                .size(16)
                .height(42)
                .align_y(Center)
                .width(Fill)
        ]
        .align_y(Center);
        top = top.push(control("Mini", C::Mini)).push(control(
            if p.fullscreen {
                "Exit full screen"
            } else {
                "Full screen"
            },
            C::Fullscreen,
        ));
        let time = |n: f32| {
            let s = n as u32;
            if s >= 3600 {
                format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
            } else {
                format!("{}:{:02}", s / 60, s % 60)
            }
        };
        let status = if p.failed {
            "Playback unavailable"
        } else if p.buffering {
            "Buffering…"
        } else if p.audio_only() {
            "Audio"
        } else if p.projecting() {
            "Playing on the second screen"
        } else {
            ""
        };
        let surface = container(text(status).color(WHITE))
            .center(Fill)
            .style(bg(Color::BLACK))
            .id(container::Id::new("video-surface"));
        let half = |right| {
            iced::widget::mouse_area(container("").width(Fill).height(Fill))
                .on_press(Msg::Video(C::Click(right)))
        };
        let surface = iced::widget::stack![
            surface,
            row![half(false), half(true)].width(Fill).height(Fill)
        ];
        if p.hide_controls() && self.error.is_none() {
            return surface.into();
        }
        let mut body = if p.fullscreen {
            column![surface, top]
        } else {
            column![top, surface]
        };
        body = body.spacing(5).padding([6, 10]);
        if let Some(e) = &self.error {
            let mut line = row![text(e).color(PURPLE).size(14).width(Fill)].align_y(Center);
            if p.failed {
                line = line.push(control("Retry", C::Retry))
            }
            body = body.push(line);
        }
        let position = p.pos.min(p.duration);
        body = body.push(
            row![
                text(time(position)).size(14),
                iced::widget::slider(0.0..=p.duration.max(1.), position, |v| Msg::Video(
                    C::Scrub(v)
                ))
                .step(0.1_f32)
                .on_release(Msg::Video(C::Resume)),
                text(time(p.duration)).size(14)
            ]
            .spacing(10)
            .align_y(Center),
        );
        let mut controls = Row::new().align_y(Center);
        if p.queue.len() > 1 {
            controls = controls.push(tool("Previous", Msg::Video(C::Next(-1))))
        }
        controls = controls
            .push(control("−5 s", C::Skip(-5.)))
            .push(
                button(
                    text(if p.ended {
                        "Replay"
                    } else if p.paused {
                        "Play"
                    } else {
                        "Pause"
                    })
                    .color(WHITE)
                    .size(15),
                )
                .padding([7, 14])
                .style(|_, _| button::Style {
                    background: Some(PURPLE.into()),
                    border: Border::default().rounded(18),
                    ..Default::default()
                })
                .on_press(Msg::Video(C::Toggle)),
            )
            .push(control("+15 s", C::Skip(15.)));
        if p.queue.len() > 1 {
            controls = controls.push(tool("Next", Msg::Video(C::Next(1))))
        }
        controls = controls.push(horizontal_space());
        if p.buffering {
            controls = controls.push(text("Buffering…").size(13).color(PURPLE))
        } else if p.streaming() && self.window_width >= 850. {
            controls = controls.push(
                text(format!("{:.0} s buffered", p.ahead))
                    .size(13)
                    .color(PURPLE),
            )
        }
        controls = controls.push(control(if p.muted { "Unmute" } else { "Mute" }, C::Mute));
        if self.window_width >= 600. {
            controls = controls.push(
                iced::widget::slider(0.0..=100., if p.muted { 0. } else { p.volume }, |v| {
                    Msg::Video(C::Volume(v))
                })
                .width(100),
            )
        }
        controls = controls.push(tool("Settings", Msg::Video(C::Settings)));
        body = body.push(controls);
        if p.settings {
            if !p.queue.is_empty() {
                body = body.push(strip(
                    row![
                        text(format!(
                            "Trim   {} – {}",
                            time(p.clip.start),
                            time(p.clip.end.unwrap_or(p.duration))
                        ))
                        .size(14),
                        control("Set start", C::StartClip),
                        control("Set end", C::EndClip),
                        control("Reset", C::ClearClip)
                    ]
                    .align_y(Center)
                    .spacing(4),
                ))
            }
            if !p.chapters.is_empty() {
                let mut markers = row![text("Chapters").size(14)].spacing(4).align_y(Center);
                for (title, t) in p.chapters.iter() {
                    markers = markers.push(
                        button(text(format!("{}  {}", time(*t), title)).size(14))
                            .on_press(Msg::Video(C::Chapter(*t)))
                            .style(flat(LIGHT)),
                    );
                }
                body = body.push(strip(markers));
            }
            let mut speeds = row![text("Speed").size(14)].align_y(Center).spacing(3);
            for speed in [0.6, 0.7, 0.8, 0.9, 1., 1.1, 1.2, 1.4, 1.6, 1.8, 2.] {
                speeds = speeds.push(
                    button(text(format!("{speed}×")).size(14))
                        .style(flat(if p.rate == speed { LIGHT } else { WHITE }))
                        .on_press(Msg::Video(C::Speed(speed))),
                );
            }
            body = body.push(strip(speeds));
            if p.variants.len() > 1 && !p.audio_only() {
                let mut quality = row![text("Quality").size(14)].align_y(Center).spacing(4);
                for (i, v) in p.variants.iter().enumerate() {
                    quality = quality.push(
                        button(text(v.detail.rsplit(" · ").next().unwrap_or("Video")).size(14))
                            .style(flat(if i == p.index { LIGHT } else { WHITE }))
                            .on_press(Msg::Video(C::Quality(i))),
                    );
                }
                body = body.push(strip(quality))
            }
            let mut bar = row![control(
                if p.repeat {
                    "Repeat one"
                } else if p.repeat_all {
                    "Repeat all"
                } else {
                    "Repeat off"
                },
                C::Repeat
            )]
            .align_y(Center);
            if p.queue.len() > 1 {
                bar = bar.push(control(
                    if p.shuffle {
                        "Shuffle on"
                    } else {
                        "Shuffle off"
                    },
                    C::Shuffle,
                ))
            }
            if p.has_subs {
                bar = bar.push(control(if p.cc { "CC on" } else { "CC off" }, C::CC))
            }
            if let Some(card) = card {
                let a = Arc::new(card.clone());
                if p.streaming() && !card.path("").is_some_and(|p| p.is_file()) {
                    bar = bar.push(control("Download", C::Save(a.clone())))
                }
                if !card.media_key.is_empty() {
                    bar = bar.push(label("Language", event(E::Languages(Some(a.clone())))))
                }
                bar = bar
                    .push(label("Share", event(E::Share(a.clone()))))
                    .push(label("Playlist", event(E::List(a))));
            } else {
                bar = bar.push(label("Add to playlist", Msg::Media(vec![p.path.clone()])))
            }
            body = body.push(strip(bar))
        }
        body.width(Fill).height(Fill).into()
    }
}

impl App {
    fn formatted_paragraph<'a>(
        &'a self,
        p: &'a formatted::Paragraph,
        m: formatted::BlockLayout,
        size: u16,
        mark: Option<Mark>,
    ) -> El<'a> {
        use iced::widget::span;
        let spacing = if p.style.heading > 0 { 1.25 } else { 1.5 };
        let link_color = iced::color!(0x4a6da7);
        let mut spans = Vec::new();
        if let Some(n) = &p.number {
            spans.push(
                span(format!("{n}  "))
                    .font(BOLD)
                    .size(size - 2)
                    .color(PURPLE),
            );
        }
        for run in &p.runs {
            let s = run.style;
            let mut font = if s.bold { BOLD } else { Font::DEFAULT };
            if s.italic {
                font.style = iced::font::Style::Italic;
            }
            if s.serif || self.extensions.serif && s.heading == 0 {
                font.family = iced::font::Family::Name("Noto Serif");
            } else {
                font.family = iced::font::Family::Name("Noto Sans");
            }
            let link_color = if s.color == Some(WHITE) {
                iced::color!(0x9fb9e3)
            } else {
                s.color.unwrap_or(link_color)
            };
            let mut part = span(run.value.as_str())
                .font(font)
                .size(size as f32 * s.scale)
                .underline(s.underline)
                .color(s.color.unwrap_or(if s.heading > 0 {
                    self.extensions.heading.unwrap_or(iced::color!(0x292929))
                } else {
                    self.extensions.ink.unwrap_or(iced::color!(0x292929))
                }));
            if let Some((r, end)) = s.scripture {
                part = part.color(link_color).link(if mark.is_some() {
                    Msg::Range(r, end)
                } else {
                    dashboard::event(dashboard::Event::ReferenceVerse(r, end))
                });
            } else if let Some(link) = &run.link {
                part = part.color(link_color).link(link.message());
            }
            spans.push(part)
        }
        let style = p.style;
        let line: El = if let Some(mark) = mark {
            selectable::element(selectable::Selectable {
                targets: vec![selectable::Target {
                    start: p.number.as_ref().map_or(0, |n| n.len() + 2),
                    end: spans.iter().map(|s| s.text.len()).sum(),
                    click: Msg::Highlight(mark.clone()),
                    mark,
                    selected: false,
                }],
                spans,
                size: size as f32 * style.scale,
                spacing,

                centered: style.center,
            })
        } else {
            let text = iced::widget::rich_text(spans)
                .size(size as f32 * style.scale)
                .line_height(text::LineHeight::Relative(spacing))
                .width(Fill);
            if style.center {
                text.align_x(Center).into()
            } else {
                text.into()
            }
        };
        let line: El = if let Some(name) = m.icon {
            let px = size as f32 * style.scale / 1.205;
            let badge = if let Some(color) = m.icon_bg {
                container(tinted(name, px / 21., "#ffffff"))
                    .padding(5)
                    .style(bg(color))
            } else {
                container(tinted(name, px / 21., "#4a6da7"))
            };
            row![badge, line].spacing(8).width(Fill).into()
        } else {
            line
        };
        let inset = if style.background.is_some() { 12 } else { 0 };
        let mut body = container(line).width(Fill).padding(
            iced::Padding::default()
                .top(m.top)
                .bottom(m.bottom)
                .left(inset + m.inset)
                .right(inset),
        );
        if let Some(background) = style.background {
            body = body.style(bg(background));
        }
        let mut result: El = body.into();
        if let Some(edge) = m.edge {
            let border = style.border.unwrap_or(iced::color!(0xa7a7a7));
            let width = m.thickness.max(1);
            let rule = || container("").width(Fill).height(width).style(bg(border));
            result = match edge {
                formatted::Edge::Start => iced::widget::stack![
                    container(result)
                        .width(Fill)
                        .padding(iced::Padding::default().left(width)),
                    container("").width(width).height(Fill).style(bg(border))
                ]
                .into(),
                formatted::Edge::Top => column![rule(), result].into(),
                formatted::Edge::Bottom => column![result, rule()].into(),
            };
        }
        with_divider(result, m.divider)
    }
}
fn with_divider(mut result: El<'_>, divider: Option<formatted::Divider>) -> El<'_> {
    if let Some((color, height, fraction)) = divider {
        let rule = container("")
            .height(height)
            .width(iced::Length::FillPortion(2))
            .style(bg(color));
        let side = || horizontal_space().width(iced::Length::FillPortion(fraction - 1));
        let bar: El = if fraction == 1 {
            rule.into()
        } else {
            row![side(), rule, side()].into()
        };
        result = column![result, bar].spacing(8).into();
    }
    result
}
impl App {
    fn plugin_panels<'a>(&'a self, mut col: Column<'a, Msg>, hook: &str) -> Column<'a, Msg> {
        for script in self.extensions.scripts.iter().filter(|s| s.hook == hook) {
            let output = match script.run(self, "") {
                Ok((s, _)) => s,
                Err(e) => format!("{} · {e}", script.id),
            };
            if output.is_empty() && script.buttons.is_empty() {
                continue;
            }
            let mut panel = column![text(output)
                .size(16)
                .color(self.extensions.heading.unwrap_or(PURPLE))]
            .spacing(5);
            if !script.buttons.is_empty() {
                let mut controls = Row::new().spacing(6);
                for name in &script.buttons {
                    controls =
                        controls.push(label(name, Msg::RunPlugin(script.id.clone(), name.clone())))
                }
                panel = panel.push(controls.wrap());
            }
            col = col.push(
                container(panel)
                    .padding([9, 14])
                    .style(bg(GRAY))
                    .width(Fill),
            );
        }
        col
    }
}
