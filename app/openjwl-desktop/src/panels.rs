use super::*;
use exchange::Action as FileAction;
fn study_heading(title: &'static str) -> El<'static> {
    container(text(title).size(15).font(BOLD).color(INK))
        .padding([9, 6])
        .width(Fill)
        .style(bg(iced::color!(0xf1f1f1)))
        .into()
}
fn study_action(name: &str, a: FileAction) -> El<'_> {
    label(name, Msg::Exchange(a))
}
use chrono::Datelike;
use iced::widget::column;
use iced::widget::{rich_text, span, text_input};
use openjwl_jwpub::reader::Citations;
pub(crate) const PENS: [Color; 5] = [
    WHITE,
    iced::color!(0xffef99),
    iced::color!(0xbfe9ca),
    iced::color!(0xcde6fd),
    iced::color!(0xffcbd6),
];
fn link<'a>(s: impl Into<String>, msg: Msg) -> El<'a> {
    button(
        text(s.into())
            .shaping(text::Shaping::Advanced)
            .color(BLUE)
            .size(16),
    )
    .on_press(msg)
    .padding([7, 9])
    .style(flat(Color::TRANSPARENT))
    .into()
}
pub(super) fn cited<'a>(body: &'a str, refs: &'a Citations, size: u16) -> El<'a> {
    cited_with_source(body, refs, size, None)
}
fn cited_with_source<'a>(
    body: &'a str,
    refs: &'a Citations,
    size: u16,
    source: Option<&(String, Option<i64>)>,
) -> El<'a> {
    let mut spans = vec![];
    let mut rest = body;
    for (word, r, end) in refs {
        if let Some((before, after)) = rest.split_once(word.as_str()) {
            spans.push(span(before));
            spans.push(span(word.as_str()).color(BLUE).link(Msg::Range(*r, *end)));
            rest = after
        }
    }
    if let Some((label, id)) = source {
        if let Some((before, after)) = rest.rsplit_once(label.as_str()) {
            spans.push(span(before));
            spans.push(
                span(label.clone())
                    .color(BLUE)
                    .link(reference::Link::daily(*id, label).message()),
            );
            rest = after;
        }
    }
    spans.push(span(rest));
    rich_text(spans)
        .size(size)
        .line_height(text::LineHeight::Relative(1.42))
        .into()
}
impl App {
    pub(super) fn daily_view(&self, full: bool) -> El<'_> {
        let h = &self.hub;
        let title = button(
            row![
                icon("Daily text", true, 1.),
                text(
                    h.day
                        .as_ref()
                        .and_then(|d| d.as_ref().ok())
                        .map(|d| d.heading.clone())
                        .unwrap_or_else(|| h.date.to_string())
                )
                .shaping(text::Shaping::Advanced)
                .color(PURPLE)
                .size(23)
            ]
            .spacing(9)
            .align_y(Center),
        )
        .style(flat(WHITE))
        .on_press(Msg::Go(Screen::Daily));
        let mut col = Column::new()
            .align_x(Center)
            .spacing(8)
            .push(title)
            .max_width(815);
        match &h.day {
            None => col = col.push(text("Loading daily text…").size(15)),
            Some(Err(e)) => {
                col = col
                    .push(text(format!(
                        "Daily text for {} is unavailable.",
                        h.date.year()
                    )))
                    .push(label("Retry download", Msg::Refresh));
                if full {
                    col = col.push(text(e).size(13))
                } else {
                    col = col.push(label("Open a local edition", Msg::Open))
                }
            }
            Some(Ok(day)) => {
                if full {
                    col = col
                        .push(cited(&day.verse, &day.refs, self.prefs.size + 2))
                        .push(iced::widget::horizontal_rule(14))
                        .push(cited_with_source(
                            &day.comment,
                            &day.links,
                            self.prefs.size,
                            day.source.as_ref(),
                        ))
                        .push(link(
                            &day.title,
                            Msg::File(Some(day.path.clone()), Some(day.section.unwrap_or(0))),
                        ))
                } else {
                    col = col.push(
                        button(
                            text(&day.verse)
                                .align_x(Center)
                                .size(18)
                                .color(INK)
                                .shaping(text::Shaping::Advanced),
                        )
                        .padding(1)
                        .style(flat(WHITE))
                        .on_press(Msg::Go(Screen::Daily)),
                    )
                }
            }
        }
        container(col)
            .padding(if full { 28 } else { 32 })
            .center_x(Fill)
            .style(bg(WHITE))
            .into()
    }
    pub(super) fn current_mark(&self, m: &Mark) -> Option<&Mark> {
        self.hub
            .highlight
            .iter()
            .chain(self.hub.store.marks.iter())
            .find(|x| x.same(m))
    }
    pub(super) fn marked<'a>(&'a self, m: Mark, body: El<'a>) -> El<'a> {
        let stored = self.hub.store.marks.iter().find(|x| x.same(&m));
        let mut line = row![container(body).padding([0, 5]).width(Fill)];
        if let Some(mark) = stored.filter(|m| m.has_study_content()) {
            line = line.push(scaled_tool(
                if mark.bookmark { "Bookmarks" } else { "Study" },
                Msg::Edit(m.clone()),
                0.7,
            ));
        }
        let area = iced::widget::mouse_area(line).on_right_press(Msg::Highlight(m));
        area.into()
    }
    pub(super) fn study_width(&self) -> f32 {
        (self.window_width * 0.34).clamp(300., 470.)
    }
    pub(super) fn pane(&self) -> El<'_> {
        let h = &self.hub;
        let draft = h.draft.is_some();
        let back = !draft && (!h.trail.is_empty() || (self.reading() && h.scripture.is_some()));
        let subtitle = if draft {
            None
        } else if let Some(p) = h.scripture.as_ref().filter(|_| h.pending.is_none()) {
            p.selected.map(|v| {
                let mut title = format!("{}:{}", p.chapter_heading(), v);
                if h.range_end > v {
                    title.push_str(&format!("–{}", h.range_end));
                }
                title
            })
        } else if self.screen == Screen::Bible && h.supplement.is_none() && h.pending.is_none() {
            Some(h.passage.chapter_heading())
        } else {
            None
        };
        let mut title = column![text(if draft {
            "Personal study"
        } else {
            "Study Content"
        })
        .size(14)
        .color(INK)]
        .align_x(Center);
        if let Some(subtitle) = subtitle {
            title = title.push(text(subtitle).size(12).color(INK));
        }
        let header = container(
            row![
                container(tool(
                    "Previous",
                    if back { Msg::BackReference } else { Msg::Close }
                ))
                .center(48),
                container(title).center_x(Fill),
                container(if back {
                    tool("Close", Msg::Close)
                } else {
                    horizontal_space().width(1).into()
                })
                .center(48)
            ]
            .align_y(Center),
        )
        .padding([5, 0])
        .height(53)
        .width(Fill)
        .style(bg(iced::color!(0xf8f8f8)));
        let mut col = Column::new()
            .spacing(10)
            .padding(if draft { 15 } else { 18 });
        if let Some(m) = &h.draft {
            let mut colors = Row::new().spacing(6);
            for (i, c) in PENS.iter().enumerate() {
                colors = colors.push(
                    button(
                        container(text(if i == 0 {
                            "×"
                        } else if m.color == i {
                            "•"
                        } else {
                            " "
                        }))
                        .center(32),
                    )
                    .padding(0)
                    .style(flat(*c))
                    .on_press(Msg::Color(i)),
                )
            }
            col = col.push(text(&m.label).size(14));
            if m.standalone.is_some() {
                col = col.push(text("Note color")).push(colors);
            }
            col = col
                .push(text_input("Title", &m.title).on_input(Msg::NoteTitle))
                .push(
                    iced::widget::text_editor(&h.editor)
                        .placeholder("Personal note")
                        .height((self.window_height * 0.22).clamp(80., 225.))
                        .on_action(Msg::Note),
                )
                .push(text_input("Tags, separated by commas", &m.tags).on_input(Msg::Tags));
            let mut available = Row::new().spacing(5);
            let mut show_tags = false;
            for tag in h
                .store
                .tags()
                .into_iter()
                .filter(|t| !m.tag_names().any(|name| name == *t))
            {
                show_tags = true;
                let tags = if m.tags.trim().is_empty() {
                    tag.to_owned()
                } else {
                    format!("{}, {}", m.tags.trim_end_matches([',', ' ']), tag)
                };
                available = available.push(label(tag, Msg::Tags(tags)));
            }
            if show_tags {
                col = col.push(strip(available))
            }
            if m.standalone.is_none() {
                col = col.push(label(
                    if m.bookmark {
                        "Remove bookmark"
                    } else {
                        "Bookmark passage"
                    },
                    Msg::Bookmark,
                ));
            }
            col = col.push(button("Save").on_press(Msg::Save));
            if h.store
                .marks
                .iter()
                .any(|x| x.same(m) && x.has_study_content())
            {
                col = if h.confirm_remove {
                    col.push(text(if m.standalone.is_some() {
                        "Delete this note?"
                    } else {
                        "Delete the note and bookmark? Highlights will stay."
                    }))
                    .push(row![
                        label("Keep", Msg::ConfirmRemove(false)),
                        label("Delete", Msg::Remove)
                    ])
                } else {
                    col.push(label("Delete…", Msg::ConfirmRemove(true)))
                };
            }
        } else if h.scripture.is_none() && h.pending.is_none() && self.reading() {
            let p = &h.passage;
            let mut shown = false;
            for m in &h.store.marks {
                let here = if self.screen == Screen::Read {
                    self.book
                        .as_ref()
                        .is_some_and(|b| b.path == m.path && m.section == self.index)
                } else if let Some(i) = h.supplement {
                    m.path == p.path && m.verse.is_none() && m.section == i
                } else {
                    m.path == p.path
                        && m.verse
                            .is_some_and(|(b, c, _)| b == p.book && c == p.chapter)
                };
                if !here || !m.has_study_content() {
                    continue;
                }
                if !shown {
                    col = col.push(study_heading("Notes and bookmarks"));
                    shown = true;
                }
                col = col.push(link(m.label.clone(), Msg::Edit(m.clone())));
                if !m.title.is_empty() {
                    col = col.push(text(&m.title).font(BOLD))
                }
                if !m.note.is_empty() {
                    col = col.push(text(&m.note))
                }
            }
            if self.screen == Screen::Bible && h.supplement.is_none() {
                let mut verses = Row::new().spacing(3);
                let mut found = false;
                for v in &p.verses {
                    if p.layout
                        .get(&v.id)
                        .is_some_and(|l| l.footnote || l.reference)
                    {
                        found = true;
                        verses = verses.push(link(
                            v.number.to_string(),
                            Msg::Cite(Reference(p.book, p.chapter, v.number)),
                        ));
                    }
                }
                if found {
                    col = col
                        .push(study_heading("Marginal References and Footnotes"))
                        .push(verses.wrap());
                    shown = true;
                }
            } else if let Some(article) = &self.article {
                let mut scriptures = Column::new().spacing(4);
                let mut publications = Column::new().spacing(4);
                let mut has_scriptures = false;
                let mut has_publications = false;
                for piece in article.iter() {
                    let Piece::Rich(p) = piece else { continue };
                    if !p.citations.is_empty() {
                        let mut links = Row::new().align_y(Center);
                        if let Some(n) = &p.number {
                            links = links.push(text(n).size(14).font(BOLD).color(INK));
                        }
                        for (title, r, end) in &p.citations {
                            links = links.push(label(title, Msg::Range(*r, *end)));
                        }
                        scriptures = scriptures.push(links.wrap());
                        has_scriptures = true;
                    }
                    for run in &p.runs {
                        if let Some(target) = &run.link {
                            if !run.value.trim().is_empty() && run.style.scripture.is_none() {
                                publications =
                                    publications.push(label(run.value.trim(), target.message()));
                                has_publications = true;
                            }
                        }
                    }
                }
                if has_scriptures {
                    col = col.push(study_heading("Scriptures")).push(scriptures);
                }
                if has_publications {
                    col = col
                        .push(study_heading("Publication and media references"))
                        .push(publications);
                }
                shown |= has_scriptures || has_publications;
            }
            if !shown {
                col = col.push(
                    container(
                        column![
                            icon("Study", true, 1.6),
                            text("No study content").size(16),
                            text(if self.screen == Screen::Bible && h.supplement.is_none() {
                                "Select a verse to see study content."
                            } else {
                                "Select a paragraph to add a note."
                            })
                            .size(14)
                            .align_x(Center)
                        ]
                        .spacing(12)
                        .align_x(Center),
                    )
                    .center_x(Fill)
                    .padding([24, 0]),
                );
            }
        } else if h.scripture.is_none()
            && h.preferred().is_none()
            && !(self.screen == Screen::Bible && h.passage.source.is_some())
        {
            col = col
                .push(text("Install a Bible to look up this verse offline."))
                .push(label("Download NWT", Msg::Download("nwt".into())))
                .push(label("Open a Bible file", Msg::Open))
        } else if h.pending.is_some() {
            col = col.push(container(text("Loading…").color(PURPLE)).center_x(Fill));
        } else {
            let p = h.scripture.as_ref().unwrap_or(&h.passage);
            if let Some(v) = p.verses.iter().find(|v| Some(v.number) == p.selected) {
                col = col
                    .push(link(
                        format!("{} {}:{}", p.name(), p.chapter, v.number),
                        Msg::Jump,
                    ))
                    .push(
                        text(&v.body)
                            .font(Font {
                                family: iced::font::Family::Serif,
                                ..Font::DEFAULT
                            })
                            .size(self.prefs.size),
                    )
                    .push(label(
                        "Add note or bookmark",
                        Msg::Edit(self.verse_mark(p, v.number)),
                    ));
                for other in p
                    .verses
                    .iter()
                    .filter(|n| n.number > v.number && n.number <= h.range_end)
                {
                    col = col.push(text(format!("{}  {}", other.number, other.body)).size(17))
                }
                if !p.commentary.is_empty() {
                    col = col.push(study_heading("Study notes"));
                    for t in &p.commentary {
                        col = col.push(text(t))
                    }
                }
                if !p.notes.is_empty() {
                    col = col.push(study_heading("Footnotes"));
                    for n in &p.notes {
                        col = col.push(text(n))
                    }
                }
                if !p.refs.is_empty() {
                    col = col.push(study_heading("Marginal References"));
                    let mut refs = Row::new();
                    for (t, r) in &p.refs {
                        refs = refs.push(label(t, Msg::Cite(*r)));
                    }
                    col = col.push(refs.wrap());
                }
                if !p.parallel.is_empty() {
                    col = col.push(study_heading("Parallel Translations"));
                }
                for (title, t) in &p.parallel {
                    col = col.push(text(title).font(BOLD)).push(text(t))
                }
            }
        }
        container(column![
            header,
            container("").width(Fill).height(1).style(bg(RAIL)),
            scrollable(col.width(Fill))
                .id(scrollable::Id::new("study-pane"))
                .height(Fill)
                .width(Fill),
        ])
        .style(bg(if draft { WHITE } else { iced::color!(0xf7f7f5) }))
        .width(if self.window_width < 820. {
            Fill
        } else {
            iced::Length::Fixed(self.study_width())
        })
        .height(Fill)
        .into()
    }
    fn bible_view(&self) -> El<'_> {
        let p = &self.hub.passage;
        if p.book == 0 || self.hub.tab != BOOKS || self.hub.supplement.is_some() {
            return self.bible_library();
        }
        let mut list = Column::new().padding(self.gutter()).spacing(8);
        let go = |b, c| Msg::Bible(p.path.clone(), Reference(b, c, -1));
        {
            let count = p
                .books
                .iter()
                .find(|x| x.0 == p.book)
                .map(|x| x.2)
                .unwrap_or(0);
            if p.chapter == 0 {
                list = list
                    .spacing(3)
                    .push(
                        row![tool("Previous", Msg::Tab(BOOKS)), heading(p.name())].align_y(Center),
                    )
                    .push(
                        container(text("CHAPTERS").size(14).color(PURPLE).font(BOLD))
                            .padding([10, 0]),
                    );
                let cols = ((self.window_width - 55. - 2. * self.gutter() as f32) / 51.)
                    .clamp(3., 10.) as usize;
                for start in (1..=count).step_by(cols) {
                    let mut cells = Row::new().spacing(3);
                    for c in start..=(start + cols as i64 - 1).min(count) {
                        cells = cells.push(
                            button(container(text(c.to_string()).size(17)).center(48))
                                .padding(0)
                                .style(bible::tile(bible::shade(p.book)))
                                .on_press(go(p.book, c)),
                        )
                    }
                    list = list.push(cells)
                }
            } else {
                let heading = text(p.chapter_heading())
                    .font(BOLD)
                    .size(36)
                    .color(self.extensions.heading.unwrap_or(bible::VERSE_BLUE));
                list = list.spacing(3).push(
                    button(heading)
                        .padding([6, 0])
                        .style(flat(Color::TRANSPARENT))
                        .on_press(go(p.book, 0)),
                );
                list = self.plugin_panels(list, "chapter");
                for render in &self.extensions.plugins {
                    if let Some(caption) = render(p) {
                        list = list.push(text(caption).size(15));
                    }
                }
                if p.selected.is_some() {
                    list = list.push(label("Show full chapter", Msg::Full))
                }
                let visible = &p.verses[p
                    .verses
                    .partition_point(|v| p.selected.is_some_and(|n| v.number < n))..];
                for verses in visible.chunk_by(|a, b| {
                    let ordinal = p.layout.get(&a.id).and_then(|l| l.paragraph);
                    a.number > 0
                        && ordinal.is_some()
                        && ordinal == p.layout.get(&b.id).and_then(|l| l.paragraph)
                }) {
                    list = list.push(self.scripture_paragraph(p, verses));
                }
            }
        }
        if p.chapter > 0 {
            list = list.push(iced::widget::vertical_space().height(64))
        }
        container(list.max_width(self.page_width(840.)))
            .center_x(Fill)
            .style(bg(if p.chapter == 0 { GRAY } else { WHITE }))
            .into()
    }
    pub(super) fn panels(&self) -> El<'_> {
        use Screen::*;
        let h = &self.hub;
        let store = &h.store;
        let mut list = Column::new().padding(self.gutter()).spacing(12);
        match self.screen {
            Daily => return self.daily_view(true),
            Bible => return self.bible_view(),
            Meetings => return self.weekly(),
            Search => {
                list = list.push(
                    row![
                        text_input("Search verses, articles and topics", &h.query)
                            .on_input(Msg::Query)
                            .on_submit(Msg::Search),
                        button("Search").on_press(Msg::Search)
                    ]
                    .spacing(10),
                );
                if h.searched {
                    list = list.push(
                        text(format!("{} results · up to 100 matches", h.hits.len())).size(14),
                    )
                }
                for hit in &h.hits {
                    let m = if let Some(r) = hit.verse {
                        Msg::Bible(hit.path.clone(), r)
                    } else {
                        Msg::File(Some(hit.path.clone()), Some(hit.section))
                    };
                    list = list.push(label(&hit.label, m))
                }
            }
            Study => return self.study_library(),
            Music => {
                list = list.push(
                    row![
                        label("‹ Personal Study", Msg::StudyOverview),
                        horizontal_space(),
                        study_action("Import playlist", FileAction::Pick(true))
                    ]
                    .align_y(Center)
                    .wrap(),
                );
                if h.audio_book.is_some() {
                    list = list.push(heading("Chapter recordings"));
                } else if let Some(files) =
                    store.lists.get(&h.playlist).filter(|_| !h.creating_list)
                {
                    list = list
                        .push(text(&h.playlist).font(BOLD).size(27))
                        .push(text(format!("{} items", files.len())).size(15))
                        .push(
                            row![
                                study_action("▶ Play all", FileAction::Play(false)),
                                study_action("Shuffle", FileAction::Play(true)),
                                label("+ Add files", Msg::AddMedia),
                                study_action(
                                    "Export playlist",
                                    FileAction::Export(Some(h.playlist.clone()))
                                )
                            ]
                            .spacing(6)
                            .wrap(),
                        );
                    if files.is_empty() {
                        list = list.push(text("Add a photo, video or audio file to begin."));
                    }
                    for (i, path) in files.iter().enumerate() {
                        let title = store.track_label(path);
                        let mut meta = path
                            .extension()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_uppercase();
                        if let Some(t) = store.durations.get(path) {
                            let secs = t / 10000000;
                            meta.push_str(&format!("   {}:{:02}", secs / 60, secs % 60));
                        }
                        let thumb: El = if let Some(file) = store.thumbnails.get(path) {
                            image(file.clone())
                                .width(72)
                                .height(48)
                                .content_fit(ContentFit::Contain)
                                .into()
                        } else {
                            container(icon("Publications", true, 1.3))
                                .center_x(56)
                                .center_y(46)
                                .style(bg(LIGHT))
                                .into()
                        };
                        let track = button(
                            row![
                                thumb,
                                column![
                                    text(title).size(17).color(INK),
                                    text(meta).size(13).color(PURPLE)
                                ]
                                .width(Fill)
                                .spacing(4)
                            ]
                            .spacing(10)
                            .align_y(Center),
                        )
                        .width(Fill)
                        .padding(10)
                        .style(flat(WHITE))
                        .on_press(Msg::Launch(path.clone()));
                        let track =
                            row![text(format!("{}", i + 1)).color(PURPLE), track].align_y(Center);
                        let mut line = Row::new().align_y(Center);
                        if i > 0 {
                            line = line.push(label("↑", Msg::Up(i)))
                        }
                        if i + 1 < files.len() {
                            line = line.push(label("↓", Msg::Up(i + 1)))
                        }
                        line = line.push(label("Remove", Msg::RemoveTrack(i)));
                        let item: El = if self.narrow() {
                            column![track, line].into()
                        } else {
                            row![track.width(Fill), line].align_y(Center).into()
                        };
                        list = list.push(item).push(iced::widget::horizontal_rule(1));
                    }
                } else {
                    list = list
                        .push(heading("Create playlist"))
                        .push(
                            text_input("Playlist name", &h.playlist)
                                .on_input(Msg::Playlist)
                                .on_submit(Msg::CreatePlaylist),
                        )
                        .push(
                            row![
                                label("Cancel", Msg::StudyOverview),
                                button("Create").on_press_maybe(
                                    (!h.playlist.trim().is_empty()
                                        && !store.lists.contains_key(h.playlist.trim()))
                                    .then_some(Msg::CreatePlaylist)
                                )
                            ]
                            .align_y(Center),
                        );
                }
                if let Some(name) = &h.audio_book {
                    list = list
                        .push(heading(name))
                        .push(label("Return to Bible", Msg::Go(Screen::Bible)))
                }
                for t in &h.tracks {
                    let c = catalog::Card::new(
                        t.title.clone(),
                        String::new(),
                        catalog::Target::Recording {
                            url: t.asset.url.clone(),
                            name: t.name.clone(),
                            checksum: t.asset.checksum.clone(),
                        },
                    );
                    list = list.push(label(
                        &t.title,
                        dashboard::event(dashboard::Event::Choice(Arc::new(c))),
                    ))
                }
            }
            Online => {
                for (name, url) in [
                    ("JW.org", "https://www.jw.org/"),
                    ("JW Broadcasting", "https://www.jw.org/en/broadcasting/"),
                    ("Watchtower ONLINE LIBRARY", "https://wol.jw.org/"),
                    ("Latest releases", "https://www.jw.org/en/whats-new/"),
                    (
                        "Meeting workbooks",
                        "https://www.jw.org/en/library/jw-meeting-workbook/",
                    ),
                    ("Music", "https://www.jw.org/en/library/music-songs/"),
                ] {
                    list = list.push(label(name, Msg::Launch(url.into())))
                }
            }
            _ => {}
        }
        if self.screen == Screen::Music {
            return container(list.max_width(self.page_width(960.)))
                .center_x(Fill)
                .into();
        }
        list.into()
    }
}
impl App {
    fn weekly(&self) -> El<'_> {
        use meetings::{monday, Action as A};
        let today = monday(self.hub.today);
        let day = self.week.date.unwrap_or(today);
        let end = day + chrono::Days::new(6);
        let range = format!(
            "{}–{}{}",
            day.format("%B %-d"),
            end.format(if day.month() == end.month() {
                "%-d"
            } else {
                "%b %-d"
            }),
            if day == today {
                " · This Week".into()
            } else {
                format!(", {}", end.year())
            }
        );
        let thumb = if self.narrow() || self.short_window() {
            48
        } else {
            68
        };
        let mut col = column![container(
            container(
                row![
                    tool("Previous", Msg::Week(A::Move(-1))),
                    button(
                        text(range)
                            .color(PURPLE)
                            .size(if self.narrow() { 14 } else { 16 })
                            .align_x(Center)
                            .width(Fill)
                    )
                    .width(Fill)
                    .style(flat(WHITE))
                    .on_press(Msg::Week(A::Move(0))),
                    tool("Next", Msg::Week(A::Move(1)))
                ]
                .align_y(Center)
            )
            .max_width(460)
            .center_x(Fill)
        )
        .center_x(Fill)]
        .spacing(if self.short_window() { 7 } else { 14 })
        .width(Fill)
        .max_width(self.page_width(880.))
        .padding(self.gutter());
        if !self.week.status.is_empty() {
            col = col.push(text(&self.week.status))
        }
        for (i, r) in self.week.rows.iter().enumerate() {
            if i < 3 {
                if i == 2 {
                    col = col.push(iced::widget::horizontal_rule(16))
                }
                col = col.push(heading(
                    [
                        "Life and Ministry",
                        "Watchtower Study",
                        "Other Meeting Publications",
                    ][i],
                ))
            }
            let pic: El = if let Some(img) = &r.picture {
                image(img.clone())
                    .width(thumb)
                    .height(thumb)
                    .content_fit(ContentFit::Cover)
                    .into()
            } else {
                container(icon("books", true, 1.4))
                    .center(thumb)
                    .style(bg(GRAY))
                    .into()
            };
            let mut info = Column::new().width(Fill).spacing(4);
            if !r.card.detail.is_empty() {
                info = info.push(text(&r.card.detail).size(13).color(iced::color!(0x686868)))
            }
            info = info.push(
                text(&r.card.title)
                    .color(BLUE)
                    .size(17)
                    .shaping(text::Shaping::Advanced),
            );
            let installed = r.card.path(&r.card.lang).is_some_and(|p| p.is_file());
            let control: El = if installed {
                horizontal_space().width(0).into()
            } else {
                button("Download")
                    .on_press_maybe(
                        (!self.transfer && !offline()).then_some(Msg::Week(A::Download(i))),
                    )
                    .into()
            };
            let options = tool(
                "Options",
                dashboard::event(dashboard::Event::Menu(r.card.clone())),
            );
            let side: El = if self.narrow() && !installed {
                info = info.push(control);
                options
            } else {
                row![control, options].align_y(Center).into()
            };
            let entry = row![pic, info].spacing(10).width(Fill);
            let open: El = if installed {
                button(entry)
                    .padding(0)
                    .width(Fill)
                    .style(flat(WHITE))
                    .on_press(Msg::Week(A::Open(i)))
                    .into()
            } else {
                entry.into()
            };
            col = col.push(row![open, side].align_y(Center));
        }
        for item in self
            .hub
            .store
            .items
            .iter()
            .filter(|x| self.hub.store.meetings.contains(&x.path))
        {
            col = col.push(row![
                container(label(&item.title, Msg::File(Some(item.path.clone()), None))).width(Fill),
                label("Remove", Msg::Meeting(item.path.clone()))
            ])
        }
        container(col).center_x(Fill).style(bg(WHITE)).into()
    }
}

impl App {
    fn study_library(&self) -> El<'_> {
        let h = &self.hub;
        if let Some(p) = &self.preview {
            let (title, action) = if p.playlist {
                ("Import playlist", "Import")
            } else {
                ("Restore backup", "Merge backup")
            };
            let explanation="Your existing notes and playlists stay in place. Matching playlist names get a number. Android notes are imported as personal notes with their tags.";
            let controls = row![
                study_action("Cancel", FileAction::Cancel),
                button(action).on_press(Msg::Exchange(FileAction::Confirm))
            ]
            .align_y(Center)
            .wrap();
            return container(
                column![
                    heading(title),
                    text(&p.summary),
                    text(explanation),
                    controls
                ]
                .spacing(18)
                .padding(self.gutter())
                .max_width(640),
            )
            .center_x(Fill)
            .into();
        }
        let overview = h.list == StudyList::Overview;
        let mut tabs = Row::new().spacing(4);
        for (group, name) in [
            (StudyList::Overview, "Overview"),
            (StudyList::All, "All"),
            (StudyList::Notes, "Notes"),
            (StudyList::Bookmarks, "Bookmarks"),
        ] {
            let active = h.list == group;
            tabs = tabs.push(
                button(text(name).size(15).color(if active { PURPLE } else { INK }))
                    .padding([10, if self.window_width < 390. { 5 } else { 12 }])
                    .style(flat(if active { LIGHT } else { WHITE }))
                    .on_press(Msg::StudyList(group)),
            );
        }
        let section = |name: &'static str, actions: Row<'static, Msg>| -> El<'static> {
            let title = text(name).size(20).font(BOLD).color(PURPLE).width(Fill);
            if self.narrow() {
                column![title, actions.wrap()].spacing(4).into()
            } else {
                row![title, actions].align_y(Center).into()
            }
        };
        let mut list = column![section(
            "Notes and Tags",
            row![
                label(
                    if h.creating_tag { "Cancel" } else { "+ Tag" },
                    Msg::ToggleTagForm
                ),
                label("+ Note", Msg::NewNote)
            ]
        )]
        .spacing(12)
        .padding(self.gutter())
        .max_width(self.page_width(960.));
        if h.creating_tag {
            list = list.push(
                row![
                    text_input("New tag", &h.new_tag)
                        .on_input(Msg::TagName)
                        .on_submit(Msg::CreateTag),
                    label("Create tag", Msg::CreateTag)
                ]
                .spacing(6)
                .align_y(Center),
            );
        }
        list = list.push(tabs.wrap());
        if !overview {
            list = list.push(
                text_input("Search notes, tags and passages", &h.filter).on_input(Msg::Filter),
            );
        }
        let mut counts = std::collections::BTreeMap::<&str, usize>::new();
        for tag in &h.store.saved_tags {
            counts.insert(tag, 0);
        }
        let mut total = 0;
        for m in h.store.marks.iter().filter(|m| m.visible(h.list, None, "")) {
            total += 1;
            let mut tags = m.tag_names().peekable();
            if tags.peek().is_none() {
                *counts.entry("").or_default() += 1;
            }
            for tag in tags {
                *counts.entry(tag).or_default() += 1;
            }
        }
        if let Some(t) = h.tag.as_deref() {
            counts.entry(t).or_default();
        }
        if !counts.is_empty() {
            let mut chips = row![label("All tags", Msg::StudyTag(None))].spacing(6);
            for (tag, n) in counts {
                let active = h.tag.as_deref() == Some(tag);
                let name = if tag.is_empty() { "Untagged" } else { tag };
                chips = chips.push(
                    button(text(format!("{name}  {n}")).color(PURPLE).size(14))
                        .padding([7, 12])
                        .style(flat(if active { LIGHT } else { GRAY }))
                        .on_press(Msg::StudyTag(if active { None } else { Some(tag.into()) })),
                );
            }
            list = list.push(chips.wrap());
        }
        if overview && total > 0 {
            list = list.push(
                row![
                    text("Recent notes").font(BOLD).size(17).width(Fill),
                    link(
                        format!("View all ({total})"),
                        Msg::StudyList(StudyList::Notes)
                    )
                ]
                .align_y(Center),
            );
        }
        let query = h.filter.trim().to_lowercase();
        let mut count = 0;
        for m in h
            .store
            .marks
            .iter()
            .filter(|m| m.visible(h.list, h.tag.as_deref(), &query))
        {
            if overview && count == 3 {
                break;
            }
            count += 1;
            let open = if m.standalone.is_some() {
                Msg::Edit(m.clone())
            } else if let Some((b, c, v)) = m.verse {
                Msg::Bible(m.path.clone(), Reference(b, c, v))
            } else {
                Msg::Locate(m.clone())
            };
            let mut body = Column::new().spacing(7).width(Fill);
            if !m.title.is_empty() {
                body = body.push(text(&m.title).size(19).font(BOLD))
            }
            if !m.note.is_empty() {
                if overview {
                    let mut preview = m
                        .note
                        .chars()
                        .take(121)
                        .map(|c| if c.is_whitespace() { ' ' } else { c })
                        .collect::<String>();
                    if preview.chars().count() > 120 {
                        preview.pop();
                        preview.push('…');
                    }
                    body = body.push(
                        button(
                            text(preview)
                                .size(16)
                                .shaping(text::Shaping::Advanced)
                                .color(INK),
                        )
                        .padding(0)
                        .style(flat(WHITE))
                        .on_press(Msg::Edit(m.clone())),
                    );
                } else {
                    body = body.push(text(&m.note).size(16).shaping(text::Shaping::Advanced))
                }
            }
            if !m.tags.is_empty() {
                body = body.push(text(&m.tags).color(PURPLE).size(14))
            }
            body = body.push(
                button(text(&m.label).color(BLUE).size(15))
                    .padding(0)
                    .style(flat(WHITE))
                    .on_press(open),
            );
            let mut tools = Column::new().align_x(Center);
            if m.bookmark {
                tools = tools.push(icon("Bookmarks", true, 0.82))
            }
            tools = tools.push(label("Edit", Msg::Edit(m.clone())));
            let stripe = PENS
                .get(m.color)
                .copied()
                .filter(|_| m.color > 0)
                .unwrap_or(RAIL);
            list = list
                .push(
                    row![
                        container("").width(6).height(44).style(bg(stripe)),
                        body,
                        tools
                    ]
                    .spacing(12),
                )
                .push(container("").width(Fill).height(1).style(bg(RAIL)));
        }
        if count == 0 {
            list = list.push(
                text(if overview || !h.store.marks.iter().any(Mark::has_study_content) {
                    "Drag over text to highlight it. Click a paragraph or right-click a verse for the whole passage."
                } else {
                    "No saved passages match these filters."
                })
                .size(16),
            );
        }
        if !overview {
            return container(list).center_x(Fill).into();
        }
        list = list.push(section(
            "Playlists",
            row![
                study_action("Import", FileAction::Pick(true)),
                label("+ New playlist", Msg::OpenPlaylist(String::new()))
            ],
        ));
        for (name, items) in &h.store.lists {
            list = list.push(row![
                container(label(name, Msg::OpenPlaylist(name.clone()))).width(Fill),
                text(format!("{} items", items.len())).color(PURPLE)
            ]);
        }
        container(list).center_x(Fill).into()
    }
}
