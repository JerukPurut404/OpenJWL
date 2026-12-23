use super::*;
use catalog::{Card, Target};
use dashboard::{event, key, Dialog, Event as E};
use iced::widget::{column, mouse_area, opaque, stack, text_input};
const MUTED: Color = iced::color!(0x66636a);
const BG: Color = iced::color!(0xf1f0ee);
fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.into()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>().trim_end())
    }
}
fn caption(s: &str) -> El<'_> {
    text(s).size(22).color(INK).into()
}
fn menu_entry(title: &str, m: Msg) -> El<'_> {
    button(text(title).size(16).color(INK))
        .on_press(m)
        .padding([12, 18])
        .width(Fill)
        .style(flat(WHITE))
        .into()
}
fn colored(c: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, s| button::Style {
        background: Some(
            if matches!(s, button::Status::Hovered | button::Status::Pressed) {
                PURPLE
            } else {
                c
            }
            .into(),
        ),
        text_color: WHITE,
        ..Default::default()
    }
}
fn badge(c: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style::default().background(c).color(WHITE)
}
impl App {
    pub(super) fn language_name(&self) -> &str {
        let store = &self.hub.store;
        if store.language_name.is_empty() {
            catalog::language(&store.lang)
        } else {
            &store.language_name
        }
    }
    fn navigation(&self, expanded: bool) -> El<'_> {
        let rail = if expanded {
            220
        } else if self.narrow() {
            42
        } else {
            50
        };
        let cell = (self.window_height / 7.).floor().clamp(32., 50.);
        let mut nav = Column::new().width(rail);

        let entry =
            |name: &'static str, title: &'static str, active: bool, go: Msg| -> El<'static> {
                let img = container(icon(name, active, 1.12))
                    .center_x(if self.narrow() { 42 } else { 50 })
                    .center_y(cell);
                let mut line = row![img].align_y(Center).width(Fill);
                if expanded {
                    line = line.push(
                        text(title)
                            .size(16)
                            .color(if active { PURPLE } else { INK }),
                    );
                }
                let b = button(line)
                    .padding(0)
                    .width(Fill)
                    .style(flat(if active { LIGHT } else { GRAY }))
                    .on_press(go);
                if expanded {
                    b.into()
                } else {
                    tooltip(b, text(title), tooltip::Position::Right)
                        .style(bg(WHITE))
                        .into()
                }
            };
        nav = nav.push(entry("Menu", "Menu", false, event(E::Drawer)));
        let media = matches!(
            self.screen,
            Screen::Music
                | Screen::Publications
                | Screen::Read
                | Screen::Contents
                | Screen::Gallery
        );
        for (name, title, screen) in [
            ("Home", "Home", Screen::Home),
            ("Bible", "Bible", Screen::Bible),
            ("Publications", "Media", Screen::Music),
            ("Meetings", "Meetings", Screen::Meetings),
            ("Study", "Personal Study", Screen::Study),
            ("Settings", "Settings", Screen::Settings),
        ] {
            let active = match screen {
                Screen::Music => media,
                _ => self.screen == screen,
            };

            let go = match screen {
                Screen::Music => event(E::Media),
                _ => Msg::Go(screen),
            };
            nav = nav.push(entry(name, title, active, go));
        }
        if expanded && self.screen == Screen::Publications {
            nav = nav
                .push(iced::widget::horizontal_rule(1))
                .push(menu_entry("Open JWPUB", Msg::Open))
                .push(menu_entry("Playlists", Msg::StudyOverview))
                .push(menu_entry("Refresh", Msg::Shelf(shelf::Action::Refresh)));
            if self.book.is_some() {
                nav = nav
                    .push(menu_entry("Contents", Msg::Go(Screen::Contents)))
                    .push(menu_entry("Pictures", Msg::Go(Screen::Gallery)));
            }
            nav = nav.push(
                container(column![
                    text_input("Publication symbol", &self.hub.code)
                        .on_input(Msg::Code)
                        .on_submit(Msg::Download(self.hub.code.clone())),
                    label("Download", Msg::Download(self.hub.code.clone()))
                ])
                .padding(10),
            );
        }
        container(scrollable(nav).width(rail).height(Fill))
            .height(Fill)
            .style(bg(GRAY))
            .into()
    }
    pub(super) fn frame<'a>(&'a self, body: El<'a>) -> El<'a> {
        let mut root = column![body].height(Fill);
        if self.screen != Screen::Publications && self.transfer {
            root = root.push(container(text("Loading…").color(PURPLE)).padding(6))
        }
        if self.dashboard.dialog.is_none() && !self.dashboard.notice.is_empty() {
            root = root.push(row![
                container(text(&self.dashboard.notice).color(PURPLE))
                    .padding(7)
                    .width(Fill),
                label("Dismiss", event(E::Close))
            ])
        }
        let page = container(row![self.navigation(false), root.width(Fill)])
            .style(|_| container::Style::default().color(INK))
            .width(Fill)
            .height(Fill);
        if self.dashboard.drawer && self.dashboard.dialog.is_none() {
            let shade = mouse_area(
                container("")
                    .width(Fill)
                    .height(Fill)
                    .style(bg(Color::from_rgba(0., 0., 0., 0.28))),
            )
            .on_press(event(E::Drawer));
            return stack![page, shade, opaque(self.navigation(true))].into();
        }
        if let Some(dialog) = &self.dashboard.dialog {
            let corner = matches!(dialog, Dialog::DailyMenu | Dialog::DailyTextSettings);
            let shade = mouse_area(container("").width(Fill).height(Fill).style(bg(
                Color::from_rgba(0., 0., 0., if corner { 0.12 } else { 0.46 }),
            )))
            .on_press(event(E::Close));
            let popup = container(opaque(self.popup(dialog)));
            let overlay = if matches!(dialog, Dialog::Reference(_)) {
                popup.align_right(Fill).height(Fill)
            } else if corner {
                popup
                    .padding(iced::Padding::new(8.).top(self.toolbar_height()))
                    .align_right(Fill)
                    .height(Fill)
            } else {
                popup
                    .padding(if self.short_window() { 5 } else { 18 })
                    .center(Fill)
            };
            return stack![page, shade, overlay].into();
        }
        page.into()
    }
    fn popup<'a>(&'a self, dialog: &'a Dialog) -> El<'a> {
        let d = &self.dashboard;
        let mut content = Column::new().width(Fill);
        match dialog {
            Dialog::BibleSearch(s)=> content=self.search_bible(s),
            Dialog::ChapterAudio(saved) => {
                use dashboard::AudioAction;
                content=content.push(container(text(self.hub.passage.chapter_heading()).font(BOLD).size(18)).padding(16));
                if let Some(path)=saved {
                    content=content.push(menu_entry("Play audio",Msg::Video(player::Control::Local(path.clone()))))
                        .push(container(text("Downloaded").size(14).color(MUTED)).padding([4,18]));
                } else if offline() {
                    content=content.push(container(text("Go online to play or download this chapter.")).padding(16));
                } else {
                    content=content.push(menu_entry("Play audio",event(E::ChapterAction(AudioAction::Play))))
                        .push(menu_entry("Download audio",event(E::ChapterAction(AudioAction::Download))));
                }
                content=content.push(menu_entry("Cancel",event(E::Close)));
            }
            Dialog::DailyMenu => {
                content = content
                    .push(menu_entry("Share link", event(E::ShareDaily)))
                    .push(menu_entry("Text settings", event(E::DailyTextSettings)));
            }
            Dialog::DailyTextSettings => {
                content = content.padding(14).spacing(10)
                    .push(row![text("Text settings").font(BOLD), horizontal_space(), label("Done", event(E::Close))].align_y(Center))
                    .push(row![text("A").size(14), iced::widget::slider(14..=32, self.prefs.size, Msg::SetSize).width(Fill), text("A").size(26)].spacing(8).align_y(Center))
                    .push(text(format!("{} px", self.prefs.size)).size(14));
            }
            Dialog::History => {
                content = content.padding(14).spacing(8).push(
                    row![
                        heading("History"),
                        horizontal_space(),
                        label("Close", event(E::Close))
                    ]
                    .align_y(Center),
                );
                if self.prefs.recent.is_empty() {
                    content = content.push(text("No recently opened publications."));
                } else {
                    content = content.push(label("Clear history", event(E::ClearHistory)));
                    for path in &self.prefs.recent {
                        let name = self
                            .hub
                            .store
                            .items
                            .iter()
                            .find(|item| item.path == *path && !item.title.is_empty())
                            .map(|item| item.title.as_str())
                            .or_else(|| path.file_name().and_then(|v| v.to_str()))
                            .unwrap_or("Publication");
                        content = content.push(
                            row![
                                container(label(name, event(E::Resume(path.clone())))).width(Fill),
                                label("Remove", event(E::Forget(Some(path.clone()))))
                            ]
                            .align_y(Center),
                        );
                    }
                }
            }
            Dialog::ClearHistory => {
                content=content.padding(16).spacing(10).push(heading("Clear history?")).push(text("This removes all recent entries and reading positions. Your downloads and notes stay on this device.")).push(row![label("Cancel",event(E::History)),label("Clear",event(E::Forget(None)))]);
            }
            Dialog::Loading => {
                content = content
                    .padding(18)
                    .push(text("Opening link…"))
                    .push(label("Cancel", event(E::Close)))
            }
            Dialog::Failure(e) => {
                content = content
                    .padding(18)
                    .push(text(e))
                    .push(label("Close", event(E::Close)))
            }
            Dialog::Reference(preview)=>content=self.reference_panel(preview),
            Dialog::OpeningBible(message)=>{
                content=content.padding(20).spacing(10).push(text(message)).push(label("Dismiss",event(E::Close)));
            }
            Dialog::Translations(options,code)=>{
                let language=d.languages.iter().find(|l|l.code==*code).map(|l|l.title()).unwrap_or(code);
                content=content.push(row![tool("Previous",event(E::BibleBack)),text(language).size(19).font(BOLD).width(Fill),label("Close",event(E::Close))].align_y(Center))
                    .push(container(text("Choose a Bible translation").size(15).color(MUTED)).padding([10,16]));
                for card in options.by_language.get(code).into_iter().flatten(){
                    let local=matches!(card.target,Target::Local(_));
                    let active=matches!(&card.target,Target::Local(p) if *p==self.hub.passage.path);
                    let status=if active{"Current"}else if local{"Downloaded"}else{"Download"};
                    let mut line=row![column![text(&card.title).size(16).shaping(text::Shaping::Advanced),text(status).size(13).color(if active {PURPLE}else{MUTED})].width(Fill).spacing(4)].align_y(Center).spacing(12);
                    if !local {line=line.push(icon("Downloads",true,1.));}
                    content=content.push(button(line).width(Fill).padding([12,16]).style(on_white).on_press(event(E::SelectBible(Arc::new(card.clone())))));
                }
            }
            Dialog::Languages(_) | Dialog::BibleLanguages(_) => {
                let bible=matches!(dialog,Dialog::BibleLanguages(_));
                let mut choices = Column::new().width(Fill);
                // The popup is capped at 670px. Keep several spare rows around
                // the viewport, updating the window in four-row increments.
                let start = (d.scroll / 4 * 4).saturating_sub(4);
                let mut count = 0;
                for (title, indices) in ["Recommended", "More Languages"]
                    .into_iter()
                    .zip(&d.language_groups)
                {
                    if indices.is_empty() {
                        continue;
                    }
                    choices = choices.push(
                        container(text(title).font(BOLD).size(16).color(MUTED))
                            .height(40)
                            .padding([10, 14]),
                    );
                    let first = start.saturating_sub(count).min(indices.len());
                    let end = (start + 20).saturating_sub(count).min(indices.len());
                    count += indices.len();
                    choices =
                        choices.push(iced::widget::vertical_space().height((first * 56) as f32));
                    let mut visible = iced::widget::keyed::Column::new().width(Fill);
                    for &index in &indices[first..end] {
                        let l = &d.languages[index];
                        let selected = d.chosen == l.code;
                        let marker =
                            container(container("").width(10).height(10).style(move |_| {
                                container::Style::default()
                                    .background(if selected { PURPLE } else { WHITE })
                                    .border(Border {
                                        radius: 6.into(),
                                        ..Default::default()
                                    })
                            }))
                            .center(19)
                            .style(move |_| {
                                container::Style::default().border(Border {
                                    radius: 11.into(),
                                    color: if selected { PURPLE } else { MUTED },
                                    width: 1.4,
                                })
                            });
                        let mut line=Row::new().spacing(12).align_y(Center);
                        if !bible {line=line.push(marker);}
                        line=line.push(column![
                            text(l.title()).size(17).shaping(text::Shaping::Advanced).color(if bible && selected {PURPLE}else{INK}),
                            text(&l.native).size(14).color(MUTED).shaping(text::Shaping::Advanced)
                        ].width(Fill));
                        if let Dialog::BibleLanguages(options)=dialog {
                            if let Some(rows)=options.by_language.get(&l.code){
                                if !rows.iter().any(|c|matches!(c.target,Target::Local(_))){line=line.push(icon("Downloads",true,0.92));}
                                if rows.len()>1 {line=line.push(icon("Next",true,0.8));}
                            }
                        }
                        let choose=if bible{E::BibleLanguage(l.code.clone())}else{E::Choose(l.code.clone())};
                        visible=visible.push(index,button(line).width(Fill).height(56).padding([7,20]).style(on_white).on_press(event(choose)));
                    }
                    choices = choices.push(visible).push(
                        iced::widget::vertical_space().height(((indices.len() - end) * 56) as f32),
                    );
                }
                if count == 0 {
                    choices = choices.push(
                        container(text(if d.notice.is_empty() {
                            "No matching languages"
                        } else {
                            &d.notice
                        }))
                        .padding(18),
                    )
                }
                content = content
                    .push(container(text(if bible {"Bible languages"}else{"Languages"}).size(23).font(BOLD)).padding([16, 20]))
                    .push(
                        container(
                            row![
                                icon("Search", false, 1.),
                                text_input(
                                    &format!("Search languages ({})", d.languages.len()),
                                    &d.filter
                                )
                                .on_input(|s| event(E::Filter(s)))
                                .on_submit(event(E::Done))
                            ]
                            .spacing(12)
                            .align_y(Center),
                        )
                        .padding([6, 16]),
                    )
                    .push(
                        scrollable(choices)
                            .on_scroll(|v| event(E::Scroll((v.absolute_offset().y / 56.) as usize)))
                            .height(Fill)
                            .id(scrollable::Id::new("languages")),
                    )
                    .push(
                        container(
                            row![
                                horizontal_space(),
                                label("Cancel", event(E::Close)),
                                if bible {horizontal_space().width(0).into()}else{label("DONE", event(E::Done))}
                            ]
                            .spacing(10),
                        )
                        .padding(10),
                    );
            }
            Dialog::MediaChoice(c) => {
                use player::Control as C;
                content = content
                    .push(container(text(short(&c.title, 85)).font(BOLD).size(18)).padding(18));
                if let Some(path) = c.path(&c.lang).filter(|p| p.is_file()) {
                    content = content.push(menu_entry(
                        "Play downloaded copy",
                        Msg::Video(C::Local(path)),
                    ))
                }
                if !offline() {
                    content = content.push(menu_entry("Stream", Msg::Video(C::Stream(c.clone()))));
                    if !c.path(&c.lang).is_some_and(|p| p.is_file()) {
                        content = content.push(menu_entry(
                            "Download for offline use",
                            Msg::Video(C::Save(c.clone())),
                        ))
                    }
                } else {
                    content = content.push(
                        container(text(
                            "Streaming and downloading are disabled in offline mode.",
                        ))
                        .padding(15),
                    )
                }
                if self.screen == Screen::Music && !self.hub.playlist.trim().is_empty() {
                    content = content.push(menu_entry(
                        "Save to current playlist",
                        event(E::Open(c.clone(), Some(self.hub.playlist.clone()))),
                    ))
                }
                content = content.push(menu_entry("Cancel", event(E::Close)));
            }
            Dialog::RemoveDownload(c,path)=>{
                content=content.push(container(column![
                    text("Remove download?").font(BOLD).size(20),
                    text(short(&c.title,100)),
                    text(path.display().to_string()).size(14),
                    text("This deletes the local file. Notes and answers stay saved. Playlists using this file will need it downloaded again.").size(15),
                    row![horizontal_space(),label("Cancel",event(E::Close)),button("Remove download").on_press(event(E::RemoveDownload))].spacing(10)
                ].spacing(14)).padding(18))
            }
            Dialog::Menu(c) => {
                content = content
                    .push(container(text(short(&c.title, 78)).font(BOLD).size(18)).padding(18));
                if !c.link().is_empty() {
                    content = content.push(menu_entry("Share link", event(E::Share(c.clone()))))
                }
                if !c.media_key.is_empty() || c.track().is_some() {
                    content = content.push(menu_entry(
                        "Stream or download",
                        event(E::Choice(c.clone())),
                    ))
                }
                let downloaded=c.downloaded(&self.hub.store.lang).is_some();
                if downloaded {
                    content=content.push(menu_entry("Remove download",event(E::AskRemove)));
                }
                if self.screen!=Screen::Meetings || downloaded {
                    content = content.push(menu_entry("Add to playlist", event(E::List(c.clone()))));
                }
                if !c.code().is_empty() || !c.media_key.is_empty() {
                    content = content.push(menu_entry(
                        "More languages",
                        event(E::Languages(Some(c.clone()))),
                    ))
                }
                content = content.push(menu_entry(
                    if d.favorite(c) {
                        "Remove from Favorites"
                    } else {
                        "Add to Favorites"
                    },
                    event(E::Favorite(c.clone())),
                ));
                if let Target::Local(p) = &c.target {
                    content = content.push(menu_entry(
                        if self.hub.store.meetings.contains(p) {
                            "Remove from meetings"
                        } else {
                            "Add to meetings"
                        },
                        Msg::Meeting(p.clone()),
                    ))
                }
                content = content.push(
                    row![
                        container(text(&d.notice).size(14).color(PURPLE))
                            .width(Fill)
                            .padding(10),
                        label("Close", event(E::Close))
                    ]
                    .padding(6),
                );
            }
            Dialog::List(c) => {
                let mut lists = Column::new();
                for name in self.hub.store.lists.keys() {
                    lists = lists.push(menu_entry(name, Msg::Playlist(name.clone())))
                }
                let name = self.hub.playlist.trim();
                content = content
                    .push(container(text("Add to playlist").font(BOLD).size(20)).padding(16))
                    .push(container(scrollable(lists)).max_height(160))
                    .push(
                        container(
                            text_input("Playlist name", &self.hub.playlist).on_input(Msg::Playlist),
                        )
                        .padding(14),
                    )
                    .push(
                        row![
                            horizontal_space(),
                            label("Cancel", event(E::Close)),
                            button("Add").on_press_maybe(
                                (!name.is_empty())
                                    .then(|| event(E::Open(c.clone(), Some(name.into()))))
                            )
                        ]
                        .padding(14),
                    );
            }
        }
        let content: El = if matches!(
            dialog,
            Dialog::Languages(_)
                | Dialog::BibleLanguages(_)
                | Dialog::Reference(_)
                | Dialog::BibleSearch(_)
        ) {
            content.into()
        } else {
            scrollable(content).width(Fill).into()
        };
        if matches!(dialog, Dialog::Reference(_)) {
            return container(content)
                .width(Fill)
                .height(Fill)
                .max_width(if self.window_width >= 920. {
                    (self.window_width * 0.43).clamp(420., 780.)
                } else {
                    self.window_width
                })
                .style(bg(WHITE))
                .into();
        }
        container(content)
            .max_height(
                (self.window_height - if self.short_window() { 10. } else { 36. }).clamp(1., 670.),
            )
            .max_width(if matches!(dialog, Dialog::DailyMenu) {
                210
            } else if matches!(dialog, Dialog::DailyTextSettings) {
                300
            } else if matches!(dialog, Dialog::BibleSearch(_)) {
                780
            } else {
                460
            })
            .width(Fill)
            .style(bg(WHITE))
            .into()
    }
    pub(super) fn home(&self) -> El<'_> {
        let d = &self.dashboard;
        let mut home = Column::new().width(Fill);
        if let Some((title, detail)) = &d.alert {
            home = home.push(
                container(
                    column![text(title).font(BOLD).size(16), text(detail).size(14)].spacing(6),
                )
                .style(badge(iced::color!(0x67605e)))
                .width(Fill)
                .padding(14),
            )
        }
        home = self.plugin_panels(home.push(self.daily_view(false)), "home");
        let mut body = Column::new().width(Fill).spacing(10);
        for r in 0..4 {
            if r == 0 {
                body = body.push(text("Favorites").size(17).color(MUTED))
            }
            if r == 1 || r == 2 {
                body = body.push(
                    row![
                        caption(if r == 1 {
                            "Teaching Toolbox"
                        } else {
                            "What's New"
                        }),
                        horizontal_space(),
                        button(
                            text(format!("{} ▾", self.language_name()))
                                .size(15)
                                .color(PURPLE)
                        )
                        .padding([6, 8])
                        .style(flat(BG))
                        .on_press(event(E::Languages(None)))
                    ]
                    .align_y(Center),
                )
            }
            let mut items = Row::new().spacing(if r == 2 { 5 } else { 3 });
            for c in &d.rows[r] {
                items = items.push(self.card(c, r))
            }
            if r == 0 {
                for (p, i, t) in &self.prefs.stars {
                    items = items.push(
                        button(
                            column![
                                container(icon("Bookmarks", true, 1.8))
                                    .center(108)
                                    .style(bg(WHITE)),
                                text(short(t, 36)).size(12)
                            ]
                            .spacing(5),
                        )
                        .padding(0)
                        .width(108)
                        .style(flat(BG))
                        .on_press(Msg::File(Some(p.clone()), Some(*i))),
                    )
                }
                if d.rows[0].is_empty() && self.prefs.stars.is_empty() {
                    items = items.push(
                        button(
                            container(
                                column![
                                    icon("Add favorite", true, 1.2),
                                    text("Add favorites from the ••• menu")
                                        .size(14)
                                        .color(MUTED)
                                ]
                                .align_x(Center)
                                .spacing(9),
                            )
                            .center_x(310)
                            .center_y(92),
                        )
                        .padding(0)
                        .style(flat(WHITE))
                        .on_press(Msg::Library),
                    )
                }
            }
            if !d.status[r].is_empty() {
                items = items.push(container(text(&d.status[r]).color(MUTED)).padding(16))
            }
            body = body.push(strip(items))
        }
        body = body.push(caption("Online"));
        let mut links = Row::new().spacing(4);
        for (name, url, c) in [
            ("JW.ORG", "https://www.jw.org/", 0x4c70a1),
            (
                "Broadcasting",
                "https://www.jw.org/en/broadcasting/",
                0x767881,
            ),
            ("Online Library", "https://wol.jw.org/", 0x6288b2),
            ("Newsroom", "https://www.jw.org/en/news/", 0x466388),
            ("Help", "https://www.jw.org/en/online-help/", 0x6a6279),
        ] {
            let color = Color::from_rgb8((c >> 16) as u8, (c >> 8) as u8, c as u8);
            links = links.push(
                button(
                    container(
                        text(name)
                            .size(if name == "JW.ORG" { 21 } else { 14 })
                            .color(WHITE),
                    )
                    .center_x(112)
                    .center_y(79),
                )
                .padding(0)
                .style(colored(color))
                .on_press(Msg::Launch(url.into())),
            )
        }
        home.push(
            container(body.push(strip(links)))
                .width(Fill)
                .padding([14, 16])
                .style(bg(BG)),
        )
        .into()
    }
    fn card<'a>(&'a self, c: &'a Card, r: usize) -> El<'a> {
        let item = Arc::new(c.clone());
        let pubrow = r == 2;
        let width = if r == 3 { 190. } else { 108. };
        let photo: El = if let Some(h) = self.dashboard.images.get(&key(c)) {
            image(h.clone())
                .width(width)
                .height(108)
                .content_fit(ContentFit::Fill)
                .into()
        } else {
            container(icon(
                if !c.media_key.is_empty() {
                    "Publications"
                } else {
                    "books"
                },
                true,
                1.7,
            ))
            .center_x(width)
            .center_y(108)
            .style(bg(LIGHT))
            .into()
        };
        let dots = button(
            container(tinted(
                "More",
                0.88,
                if pubrow { "#604187" } else { "white" },
            ))
            .center_x(31)
            .center_y(25),
        )
        .padding(0)
        .style(flat(if pubrow {
            WHITE
        } else {
            Color::from_rgba(0., 0., 0., 0.49)
        }))
        .on_press(event(E::Menu(item.clone())));
        let open = event(E::Open(item, None));
        let age = chrono::NaiveDate::parse_from_str(&c.date, "%Y-%m-%d")
            .ok()
            .map(|day| match (self.hub.today - day).num_days() {
                0 => "Today".to_string(),
                1 => "1 day ago".into(),
                n if n > 1 => format!("{n} days ago"),
                _ => c.date.clone(),
            })
            .unwrap_or_default();
        let meta = format!("{} · {}", short(self.language_name(), 16), age);
        if pubrow {
            let info = column![
                text(short(&c.section, 22)).size(11).color(MUTED),
                text(short(&c.title, 60)).size(15).height(58),
                row![
                    text(meta).size(12).width(Fill).color(MUTED),
                    icon(
                        if c.path(&c.lang).is_some_and(|p| p.is_file()) {
                            "Contents"
                        } else {
                            "Downloads"
                        },
                        false,
                        0.77
                    )
                ]
                .align_y(Center)
            ]
            .spacing(3)
            .width(224)
            .padding([6, 8]);
            let base = button(row![photo, info])
                .style(flat(WHITE))
                .padding(0)
                .on_press(open);
            return stack![base, container(dots).align_right(332)].into();
        }
        let mut line = row![].width(width);
        if !c.media_key.is_empty() {
            line = line.push(
                container(
                    text(format!(
                        "{} {}",
                        if c.media_key.ends_with("_AUDIO") {
                            "Audio"
                        } else {
                            "▶"
                        },
                        c.detail.split(" · ").next().unwrap_or("")
                    ))
                    .size(11),
                )
                .padding([3, 5])
                .style(badge(Color::from_rgba(0., 0., 0., 0.73))),
            )
        }
        let cover = stack![
            button(photo)
                .style(flat(WHITE))
                .padding(0)
                .on_press(open.clone()),
            line.push(horizontal_space()).push(dots)
        ];
        let mut description = column![text(short(&c.title, if r == 3 { 48 } else { 34 }))
            .size(12)
            .color(INK)
            .height(46)];
        if r == 3 {
            description = description.push(text(meta).size(12).color(MUTED))
        }
        column![
            cover,
            button(description)
                .width(width)
                .padding([3, 2])
                .style(flat(BG))
                .on_press(open)
        ]
        .width(width)
        .into()
    }
}

impl App {
    fn search_bible<'a>(&'a self, s: &'a bible_search::Search) -> Column<'a, Msg> {
        let mut content = Column::new().width(Fill);

        use bible_search::PAGE;
        let field = text_input("Search this Bible", &s.query)
            .on_input(|q| event(E::BibleQuery(q)))
            .on_submit(event(E::BibleSubmit));
        content = content.padding(10).spacing(6).push(
            row![
                field,
                tool("Search", event(E::BibleSubmit)),
                label("Close", event(E::Close))
            ]
            .align_y(Center),
        );
        let mut tabs = Row::new().spacing(2);
        for (i, name) in ["Top Verses", "All Verses", "Articles"].iter().enumerate() {
            tabs = tabs.push(
                button(
                    text(*name)
                        .size(if self.narrow() { 13 } else { 16 })
                        .color(if s.tab == i { PURPLE } else { INK })
                        .font(if s.tab == i { BOLD } else { Font::DEFAULT }),
                )
                .padding([7, 5])
                .style(flat(if s.tab == i { LIGHT } else { WHITE }))
                .on_press(event(E::BiblePage(i, 0))),
            );
        }
        content = content.push(tabs);
        if s.loading {
            content = content.push(text("Searching this Bible…"));
        } else if let Some(results) = &s.results {
            let ids = &results.tabs[s.tab];
            let start = s.page * PAGE;
            let end = (start + PAGE).min(ids.len());
            let mut nav = Row::new().align_y(Center);
            if start > 0 {
                nav = nav.push(tool("Previous", event(E::BiblePage(s.tab, s.page - 1))))
            }
            nav = nav
                .push(
                    text(if ids.is_empty() {
                        "No matches".into()
                    } else {
                        format!("{}–{} of {}", start + 1, end, ids.len())
                    })
                    .size(14),
                )
                .push(horizontal_space());
            if end < ids.len() {
                nav = nav.push(tool("Next", event(E::BiblePage(s.tab, s.page + 1))))
            }
            let mut rows = Column::new();
            for &index in ids.iter().skip(start).take(PAGE) {
                rows = rows
                    .push(menu_entry(
                        &results.hits[index].label,
                        event(E::BibleHit(index)),
                    ))
                    .push(iced::widget::horizontal_rule(1));
            }
            content = content.push(nav).push(
                scrollable(rows)
                    .id(scrollable::Id::new("bible-results"))
                    .width(Fill),
            );
        } else {
            content = content.push(
                text(
                    [
                        "Christian Greek Scriptures",
                        "All Bible books",
                        "Introductions, outlines, indexes and other Bible articles",
                    ][s.tab],
                )
                .size(14),
            );
        }

        content
    }
}

impl App {
    fn reference_panel<'a>(&'a self, p: &'a reference::Preview) -> Column<'a, Msg> {
        use dashboard::ReferenceState;
        let d = &self.dashboard;
        let target = &p.target;
        let mut panel = column![
            row![
                text("Publication Reference")
                    .font(BOLD)
                    .size(17)
                    .width(Fill),
                label("Close", event(E::Close))
            ]
            .align_y(Center)
            .padding([8, 12]),
            iced::widget::horizontal_rule(1)
        ]
        .width(Fill)
        .height(Fill);
        let art: El = if let Some(img) = &d.reference_art {
            image(img.clone())
                .width(50)
                .height(50)
                .content_fit(ContentFit::Cover)
                .into()
        } else {
            container(tinted("books", 1.3, "#ffffff"))
                .center(50)
                .style(bg(iced::color!(0x7b7b7b)))
                .into()
        };
        let local = target.local.is_some();
        let action = if local {
            "Open publication"
        } else if target.code.is_empty() {
            "Preview only"
        } else {
            "Download publication"
        };
        let width = if self.window_width >= 920. {
            (self.window_width * 0.43).clamp(420., 780.)
        } else {
            self.window_width
        };
        let caption = column![
            text(short(&p.title, ((width - 130.) / 9.).max(8.) as usize))
                .height(22)
                .size(16)
                .color(iced::color!(0x121212)),
            text(action).size(12).color(MUTED)
        ]
        .spacing(2)
        .width(Fill);
        let mut banner = row![art, caption].spacing(10).align_y(Center).width(Fill);
        if local || !target.code.is_empty() {
            if !local {
                banner = banner.push(icon("Downloads", true, 0.82));
            }
            banner = banner.push(icon("Next", true, 0.7));
        }
        let enabled = (local || !target.code.is_empty())
            && !matches!(d.reference_state, ReferenceState::Opening);
        panel = panel.push(
            button(banner)
                .width(Fill)
                .padding([7, 12])
                .style(flat(WHITE))
                .on_press_maybe(enabled.then(|| event(E::ReferenceBanner))),
        );
        match &d.reference_state {
            ReferenceState::Ready => {}
            ReferenceState::Confirm => {
                let confirm = column![
                    text(format!(
                        "Download {} ({}) and open the reference?",
                        target.code,
                        catalog::language(&target.lang)
                    ))
                    .size(15),
                    row![
                        label("Cancel", event(E::ReferenceCancel)),
                        button("Download and open").on_press(event(E::ReferenceOpen))
                    ]
                    .align_y(Center)
                    .wrap()
                ]
                .spacing(7);
                panel = panel.push(container(confirm).width(Fill).padding(10).style(bg(LIGHT)));
            }
            ReferenceState::Opening => {
                panel = panel.push(
                    container(
                        text(if local {
                            "Opening…"
                        } else {
                            "Downloading publication…"
                        })
                        .size(14),
                    )
                    .padding(8),
                )
            }
            ReferenceState::Error(e) => {
                panel = panel.push(
                    container(column![
                        text(short(e, 120)).size(14),
                        label("Retry", event(E::ReferenceOpen))
                    ])
                    .padding(8)
                    .style(bg(LIGHT)),
                )
            }
        }
        let mut body = Column::new()
            .spacing(12)
            .padding(if self.narrow() { 10 } else { 22 })
            .width(Fill);
        body = body.spacing(0);
        let mut previous = 0;
        for paragraph in &p.rows {
            let gap = paragraph
                .layout
                .before
                .unwrap_or(self.prefs.size)
                .max(previous);
            previous = paragraph.layout.after.unwrap_or(self.prefs.size);
            body = body.push(
                container(self.formatted_paragraph(paragraph, self.prefs.size, None))
                    .padding(iced::Padding::from([0, 5]).top(gap))
                    .width(Fill),
            );
        }
        panel
            .push(iced::widget::horizontal_rule(1))
            .push(scrollable(body).width(Fill).height(Fill))
    }
}
