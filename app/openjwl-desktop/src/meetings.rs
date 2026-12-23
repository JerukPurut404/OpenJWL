use super::*;
use catalog::{between, cached, plain_title, Card, Target};
use chrono::{Datelike, Days, NaiveDate};
use iced::widget::image::Handle;
#[derive(Default)]
pub struct Week {
    pub date: Option<NaiveDate>,
    pub rows: Vec<Row>,
    pub status: String,
    serial: u64,
}
#[derive(Clone)]
pub struct Row {
    pub card: Arc<Card>,
    pub section: Option<i64>,
    pub picture: Option<Handle>,
}
#[derive(Clone)]
pub enum Action {
    Move(i32),
    Share,
    Ready(u64, Res<Vec<Row>>),
    Art(u64, usize, Option<Handle>),
    Number(u64, String),
    Download(usize),
    Saved(u64, Res<PathBuf>),
    Open(usize),
    Loaded(u64, Res<(PathBuf, Option<usize>)>),
}
pub fn monday(day: NaiveDate) -> NaiveDate {
    day - Days::new(day.weekday().num_days_from_monday() as u64)
}
fn url(lang: &str, date: NaiveDate) -> String {
    format!("https://www.jw.org/finder?wtlocale={lang}&alias=meetings&date={date}")
}
fn load(lang: &str, date: NaiveDate) -> Res<Vec<Row>> {
    let html = cached(&url(lang, date), false)?;
    let mut rows = vec![];
    let mut issues = std::collections::HashMap::new();
    let nav =
        between(&html, "id=\"materialNav\"", "</nav>").ok_or("Weekly material unavailable.")?;
    for b in nav.split("<li ").skip(1) {
        let Some(src) =
            between(b, "src=\"", "\"").filter(|p| p.starts_with('/') && p.ends_with("/thumbnail"))
        else {
            continue;
        };
        let Some(path) = between(b, "href=\"", "\"").filter(|p| p.starts_with('/')) else {
            continue;
        };
        let Some(title) = between(b, "class=\"sectionIcon\"></span>", "</div>") else {
            continue;
        };
        let title = plain_title(title);
        if title.is_empty() {
            continue;
        }
        let sym = between(b, "data-pub-symbol=\"", "\"").unwrap_or("");
        let mut code = sym.to_string();
        let section = if src.contains("/wol/d/") {
            path.rsplit('/').next().and_then(|id| id.parse().ok())
        } else {
            None
        };
        if src.contains("/wol/publication/") {
            let mut parts = src.trim_end_matches("/thumbnail").rsplit('/');
            if let (Some(month), Some(year)) = (
                parts.next().and_then(|m| m.parse::<u32>().ok()),
                parts.next().and_then(|y| y.parse::<u32>().ok()),
            ) {
                let root = sym.trim_end_matches(|c: char| c.is_ascii_digit());
                code = format!("{root}-{year}{month:02}");
                issues.insert(sym.to_string(), code.clone());
            }
        }
        let mut c = Card::new(
            title,
            format!("https://wol.jw.org{src}"),
            Target::Edition(code),
        );
        c.lang = lang.into();
        c.link = if let Some(id) = section {
            format!("https://www.jw.org/finder?wtlocale={lang}&docid={id}")
        } else {
            String::new()
        };
        rows.push(Row {
            card: Arc::new(c),
            section,
            picture: None,
        });
    }
    for r in &mut rows {
        if r.section.is_some() {
            let c = Arc::make_mut(&mut r.card);
            if let Some(code) = issues.get(c.code()) {
                c.target = Target::Edition(code.clone())
            }
        }
    }
    if rows.len() < 2 {
        return Err("No published schedule for this week.".into());
    }
    Ok(rows)
}
impl App {
    pub fn week_event(&mut self, action: Action) -> Task<Msg> {
        use Action::*;
        let w = &mut self.week;
        let date = w.date.unwrap_or_else(|| monday(self.hub.today));
        let lang = self.hub.store.lang.clone();
        match action {
            Share => {
                self.dashboard.notice = "Meeting link copied".into();
                return iced::clipboard::write(url(&lang, date));
            }
            Move(delta) => {
                let day = if delta == 0 {
                    monday(self.hub.today)
                } else {
                    date + chrono::Duration::weeks(delta as i64)
                };
                w.date = Some(day);
                w.rows.clear();
                w.status = "Loading weekly material…".into();
                w.serial += 1;
                let id = w.serial;
                return Task::batch([
                    reset(),
                    Task::perform(smol::unblock(move || load(&lang, day)), move |r| {
                        Msg::Week(Ready(id, r))
                    }),
                ]);
            }
            Ready(id, result) if id == w.serial => {
                match result {
                    Err(_) => w.status =
                        "Schedule unavailable for this week. Choose another week or retry online."
                            .into(),
                    Ok(rows) => {
                        w.rows = rows;
                        w.status.clear();
                        let mut tasks = vec![];
                        for i in 0..w.rows.len() {
                            let c = (*w.rows[i].card).clone();
                            if i == 1
                                && w.rows[i].section.is_some()
                                && c.path(&c.lang).is_some_and(|p| p.is_file())
                            {
                                let link = c.link.clone();
                                tasks.push(Task::perform(
                                    smol::unblock(move || {
                                        let s = cached(&link, false).unwrap_or_default();
                                        between(&s, "class=\"contextTtl", "</p>")
                                            .and_then(|p| between(p, "<strong>", "</strong>"))
                                            .map(plain_title)
                                            .unwrap_or_default()
                                    }),
                                    move |s| Msg::Week(Number(id, s)),
                                ))
                            }
                            tasks.push(Task::perform(
                                smol::unblock(move || catalog::artwork(c, false)),
                                move |h| Msg::Week(Art(id, i, h)),
                            ))
                        }
                        return Task::batch(tasks);
                    }
                }
            }
            Number(id, s) if id == w.serial => {
                if let Some(r) = w.rows.get_mut(1) {
                    Arc::make_mut(&mut r.card).detail = s
                }
            }
            Art(id, i, h) if id == w.serial => {
                if let Some(r) = w.rows.get_mut(i) {
                    r.picture = h
                }
            }
            Download(i) if !self.transfer => {
                let Some(row) = w.rows.get(i) else {
                    return Task::none();
                };
                let code = row.card.code().to_owned();
                let lang = row.card.lang.clone();
                let serial = w.serial;
                self.transfer = true;
                return Task::perform(
                    smol::unblock(move || download(&code, &lang, false)),
                    move |result| Msg::Week(Saved(serial, result)),
                );
            }
            Saved(id, result) => {
                self.transfer = false;
                if self.screen == Screen::Meetings && id == w.serial {
                    match result {
                        Err(e) => self.error = Some(e),
                        Ok(_) => {
                            self.dashboard.notice =
                                "Downloaded. Select the publication to open it.".into()
                        }
                    }
                }
            }
            Open(i) if !self.transfer => {
                let Some(r) = w.rows.get(i) else {
                    return Task::none();
                };
                let Some(p) = r.card.path(&r.card.lang).filter(|p| p.is_file()) else {
                    self.dashboard.notice = "Download this publication first.".into();
                    return Task::none();
                };
                let section = r.section;
                let serial = w.serial;
                self.transfer = true;
                return Task::perform(
                    smol::unblock(move || {
                        let index = section.and_then(|id| {
                            openjwl_jwpub::reader::Book::open(&p)
                                .ok()?
                                .sections
                                .iter()
                                .position(|s| s.meps == id)
                        });
                        Ok((p, index))
                    }),
                    move |r| Msg::Week(Loaded(serial, r)),
                );
            }
            Loaded(id, result) => {
                self.transfer = false;
                if id == w.serial && self.screen == Screen::Meetings {
                    match result {
                        Ok((p, i)) => return self.update(Msg::File(Some(p), i)),
                        Err(e) => self.error = Some(e),
                    }
                }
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
    fn boundary() {
        assert_eq!(
            monday(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()).to_string(),
            "2025-12-29"
        )
    }
    #[test]
    #[ignore = "live WOL"]
    fn reference() {
        let v = load("E", NaiveDate::from_ymd_opt(2025, 10, 6).unwrap()).unwrap();
        assert_eq!(v[0].card.code(), "mwb-202509");
        assert_eq!(v[1].card.code(), "w-202507");
        assert!(v[1].card.title.contains("Contentment"));
        assert_eq!(v[1].section, Some(2025487));
    }
}
