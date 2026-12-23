use super::*;
use iced::widget::{column, stack};
use iced::Length::FillPortion;
pub(super) const VERSE_BLUE: Color = iced::color!(0x4a6da7);
const DARK: Color = iced::color!(0x3c3548);
const MEDIUM: Color = iced::color!(0x544c64);
const PALE: Color = iced::color!(0x746d85);

pub(super) fn shade(n: i64) -> Color {
    match n {
        1..=5 | 23..=44 | 66 => DARK,
        6..=17 => PALE,
        _ => MEDIUM,
    }
}
pub(super) fn tile(c: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, s| button::Style {
        background: Some(
            match s {
                button::Status::Hovered => iced::color!(0x65508a),
                button::Status::Pressed => PURPLE,
                _ => c,
            }
            .into(),
        ),
        text_color: WHITE,
        ..Default::default()
    }
}
fn badge(audio: bool, size: f32) -> El<'static> {
    let path = if audio {
        "M2 17v-5a10 10 0 0 1 20 0v5M2 13h5v8H5q-3 0-3-3zM22 13h-5v8h2q3 0 3-3z"
    } else {
        "M2 9l4-6h12l4 6-10 13zM2 9h20M8 9l4-6 4 6-4 13zM6 3l2 6M18 3l-2 6"
    };
    let s = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{path}" fill="none" stroke="#cbc5d6" stroke-width="1.25" stroke-linejoin="round"/></svg>"##
    );
    svg(svg::Handle::from_memory(s.into_bytes()))
        .width(size)
        .height(size)
        .into()
}
impl App {
    pub(super) fn bible_tabs(&self) -> El<'_> {
        let mut bar = Row::new().padding([0, 10]);
        let scale = self.ui_scale();
        for (i, (title, items)) in self.hub.passage.tabs.iter().enumerate() {
            if i != BOOKS && items.is_empty() {
                continue;
            }
            let active = i == self.hub.tab;
            let caption = text(title)
                .shaping(text::Shaping::Advanced)
                .size(15. * scale)
                .color(if active { PURPLE } else { INK })
                .font(if active { BOLD } else { Font::DEFAULT });
            let underline = container("")
                .width(Fill)
                .height(3. * scale)
                .style(bg(if active { PURPLE } else { WHITE }));
            let tab = iced::widget::stack![
                container(caption)
                    .center_y(46. * scale)
                    .padding([0., 10. * scale]),
                container(underline).align_bottom(46. * scale)
            ];
            bar = bar.push(
                button(tab)
                    .padding(0)
                    .style(flat(WHITE))
                    .on_press(Msg::Tab(i)),
            )
        }
        let area = column![
            container(strip(bar)).width(Fill).style(bg(WHITE)),
            container("").width(Fill).height(1).style(bg(RAIL))
        ];

        area.into()
    }
    pub(super) fn bible_library(&self) -> El<'_> {
        let p = &self.hub.passage;
        if p.books.is_empty() {
            return container(label(
                "Choose Bible language",
                dashboard::event(dashboard::Event::BibleLanguages),
            ))
            .center_x(Fill)
            .padding(18)
            .into();
        }
        if let Some(i) = self.hub.supplement {
            let tab = self.hub.tab;
            return column![
                label(
                    p.tabs.get(tab).map(|t| t.0.as_str()).unwrap_or("Back"),
                    Msg::Tab(tab)
                ),
                container(
                    text(
                        p.source
                            .as_ref()
                            .and_then(|b| b.titles.get(i))
                            .map(String::as_str)
                            .unwrap_or_default()
                    )
                    .font(BOLD)
                )
                .padding([6, 20]),
                self.reader()
            ]
            .into();
        }
        if self.hub.tab != BOOKS {
            let mut list = Column::new().spacing(2).padding(20);
            if let Some((_, sections)) = p.tabs.get(self.hub.tab) {
                for (i, t) in sections {
                    list = list.push(
                        button(text(t).size(17).shaping(text::Shaping::Advanced))
                            .width(Fill)
                            .style(flat(WHITE))
                            .padding(14)
                            .on_press(Msg::Supplement(*i)),
                    )
                }
            }
            return list.into();
        }
        let scale = self.ui_scale();
        let side_by_side = self.window_width >= 878.;
        let split = p.books.partition_point(|(id, _, _)| *id < 40);
        let left = self.scriptures(
            "HEBREW-ARAMAIC SCRIPTURES",
            &p.books[..split],
            4,
            side_by_side,
        );
        let right = self.scriptures(
            "CHRISTIAN GREEK SCRIPTURES",
            &p.books[split..],
            3,
            side_by_side,
        );
        let grids: El = if split == 0 {
            right
        } else if split == p.books.len() {
            left
        } else if side_by_side {
            row![left, right].spacing(23. * scale).width(Fill).into()
        } else {
            column![left, right].spacing(22).into()
        };
        container(grids).padding(22. * scale).width(Fill).into()
    }
    fn scriptures<'a>(
        &'a self,
        title: &'static str,
        books: &'a [(i64, String, i64)],
        cols: usize,
        paired: bool,
    ) -> El<'a> {
        let scale = self.ui_scale();
        let mut list = column![
            container(text(title).font(BOLD).size(21. * scale)).padding([0, 0]),
            iced::widget::vertical_space().height(5. * scale)
        ]
        .spacing(2);
        for line in books.chunks(cols) {
            let mut cells = Row::new().spacing(2);
            for (n, title, _) in line {
                cells = cells.push(self.book_tile(*n, title, scale))
            }
            for _ in line.len()..cols {
                cells = cells.push(horizontal_space().width(FillPortion(1)))
            }
            list = list.push(cells.width(Fill))
        }
        list.width(if paired {
            FillPortion(cols as u16)
        } else {
            Fill
        })
        .into()
    }
    fn book_tile<'a>(&'a self, n: i64, title: &'a str, scale: f32) -> El<'a> {
        let p = &self.hub.passage;
        let h = 48. * scale;
        let audio = matches!(p.symbol.as_str(), "nwt" | "nwtsty");
        let annotated = p.annotated.contains(&n);
        let caption = text(title)
            .shaping(text::Shaping::Advanced)
            .size(if title.chars().count() > 13 { 13. } else { 14. } * scale);
        let base = button(
            container(caption)
                .padding([0., 9. * scale])
                .width(Fill)
                .center_y(h),
        )
        .width(Fill)
        .padding(0)
        .style(tile(shade(n)))
        .on_press(Msg::Bible(p.path.clone(), Reference(n, 0, -1)));
        let mut badges = row![horizontal_space()].align_y(Center).spacing(3);
        if annotated {
            badges = badges.push(badge(false, 13. * scale))
        }
        if audio {
            let play = button(badge(true, 13. * scale))
                .padding(3)
                .style(button::text)
                .on_press(Msg::Audio(n, title.to_owned()));
            badges = badges.push(
                tooltip(
                    play,
                    text("Chapter recordings").size(13),
                    tooltip::Position::Top,
                )
                .style(container::rounded_box),
            )
        }
        stack![base, badges].width(FillPortion(1)).height(h).into()
    }
}

impl App {
    pub(super) fn scripture_paragraph<'a>(
        &'a self,
        p: &'a Passage,
        verses: &'a [openjwl_jwpub::reader::Verse],
    ) -> El<'a> {
        use iced::widget::span;
        let mut spans = Vec::new();
        let mut targets = Vec::with_capacity(verses.len());
        let mut offset = 0;
        let size = self.prefs.size as f32;
        let centered = verses[0].number == 0;
        let mut notes = Column::new();
        let font = Font {
            family: iced::font::Family::Serif,
            ..Font::DEFAULT
        };
        for v in verses {
            let click = Msg::Cite(Reference(p.book, p.chapter, v.number));
            let base = self.verse_mark(p, v.number);
            let mark = self.current_mark(&base).cloned().unwrap_or(base);
            if mark.has_study_content() {
                notes = notes.push(scaled_tool(
                    if mark.bookmark { "Bookmarks" } else { "Study" },
                    Msg::Edit(mark.clone()),
                    0.7,
                ));
            }
            if v.number > 0 {
                let number = format!("{}{} ", if offset == 0 { "" } else { " " }, v.number);
                offset += number.len();
                spans.push(
                    span(number)
                        .color(VERSE_BLUE)
                        .font(BOLD)
                        .link(click.clone()),
                );
            }
            let start = offset;
            offset += v.body.len();
            spans.push(
                span(v.body.as_str())
                    .font(font)
                    .color(self.extensions.ink.unwrap_or(INK)),
            );
            let selected = p.selected == Some(v.number)
                || self.hub.scripture.as_ref().is_some_and(|s| {
                    s.book == p.book && s.chapter == p.chapter && s.selected == Some(v.number)
                });
            targets.push(selectable::Target {
                start,
                end: offset,
                click: click.clone(),
                mark,
                selected,
            });
            if let Some(layout) = p.layout.get(&v.id) {
                let symbol = match (layout.footnote, layout.reference) {
                    (true, true) => "*⁺",
                    (true, false) => "*",
                    (false, true) => "⁺",
                    _ => continue,
                };
                offset += symbol.len();
                spans.push(span(symbol).color(VERSE_BLUE).font(BOLD).link(click));
            }
        }
        let line = selectable::element(selectable::Selectable {
            spans,
            targets,
            size: if centered { size * 0.83 } else { size },
            spacing: 1.45,
            centered,
        });
        row![
            container(line)
                .width(Fill)
                .padding(if centered { [9, 0] } else { [0, 0] }),
            notes
        ]
        .into()
    }
}
