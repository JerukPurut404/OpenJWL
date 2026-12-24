use super::*;
use formatted::{Paragraph, Part};
#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    Document(i64, String),
    Issue(String),
    Media(String, String),
}
#[derive(Clone)]
pub enum ResultLink {
    Article(Arc<Preview>),
    Media(Arc<catalog::Card>),
}
fn param<'a>(url: &'a str, name: &str) -> Option<&'a str> {
    url.split_once('?')?
        .1
        .split('&')
        .filter_map(|s| s.split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v)
}
impl Link {
    pub fn daily(id: Option<i64>, label: &str) -> Self {
        id.map(|id| Self::Document(id, String::new()))
            .unwrap_or_else(|| Self::Issue(issue_code(label).unwrap_or_default()))
    }
    pub fn parse(
        href: &str,
        video: Option<String>,
        audio: Option<String>,
        page: Option<String>,
    ) -> Option<Self> {
        if let Some(path) = href.strip_prefix("jwpub://p/") {
            let (lang, id) = path.split('/').next()?.split_once(':')?;
            return Some(Self::Document(id.parse().ok()?, lang.into()));
        }
        let lang = param(href, "wtlocale").unwrap_or_default();
        if let Some(key) =
            param(href, "lank").filter(|k| k.ends_with("_VIDEO") || k.ends_with("_AUDIO"))
        {
            return Some(Self::Media(key.into(), lang.into()));
        }
        let kind = if video.is_some() { "VIDEO" } else { "AUDIO" };
        if let Some(url) = video.or(audio) {
            let pubcode = param(&url, "pub")?;
            let track = param(&url, "track")?;
            let issue = param(&url, "issue")
                .map(|v| format!("_{v}"))
                .unwrap_or_default();
            return Some(Self::Media(
                format!("pub-{pubcode}{issue}_{track}_{kind}"),
                param(&url, "langwritten").unwrap_or(lang).into(),
            ));
        }
        let id = param(href, "docid").or_else(|| page.as_deref()?.strip_prefix("mid"))?;
        Some(Self::Document(id.parse().ok()?, lang.into()))
    }
    pub fn message(&self) -> Msg {
        dashboard::event(dashboard::Event::Follow(Arc::new(self.clone())))
    }
}
fn article(xml: &str, lang: &str) -> Res<Vec<Paragraph>> {
    let mut rows = Vec::new();
    for part in formatted::parse(xml)? {
        if let Part::Text(mut p) = part {
            for r in &mut p.runs {
                if let Some(Link::Document(_, l) | Link::Media(_, l)) = &mut r.link {
                    if l.is_empty() {
                        *l = lang.into()
                    }
                }
            }
            rows.push(p)
        }
    }
    if rows.is_empty() {
        return Err("No readable article was found.".into());
    }
    Ok(rows)
}
// Only keep publication text blocks. Exclude site navigation, scripts and player markup.
fn web_article(html: &str, lang: &str) -> Res<Vec<Paragraph>> {
    let body = catalog::between(html, "<article ", "</article>")
        .ok_or("This publication is unavailable online in this language.")?;
    let mut xml = String::new();
    // Printed references sometimes identify only the issue, so offer its article list.
    if body
        .split('>')
        .next()
        .is_some_and(|s| s.contains("tocWrapper"))
    {
        for block in body.split("class=\"synopsis ").skip(1) {
            let Some(id) =
                catalog::between(block, "docId-", " ").and_then(|s| s.parse::<i64>().ok())
            else {
                continue;
            };
            if let Some(title) = catalog::between(block, "<h2>", "</h2>") {
                let title = catalog::plain_title(title);
                xml.push_str(&format!(
                    r#"<p><a data-page-id="mid{id}">{}</a></p>"#,
                    quick_xml::escape::escape(title)
                ));
            }
        }
        return article(&xml, lang);
    }
    let mut rest = body;
    while let Some((_, tail)) = rest.split_once('<') {
        rest = tail;
        let Some((tag, attrs)) = tail.split_once(' ') else {
            continue;
        };
        if !matches!(tag, "p" | "h1" | "h2" | "h3" | "h4" | "li") {
            continue;
        }
        if !attrs
            .split('>')
            .next()
            .unwrap_or_default()
            .contains("data-pid=")
        {
            continue;
        }
        let end = format!("</{tag}>");
        if let Some((block, next)) = tail.split_once(&end) {
            xml.push('<');
            xml.push_str(block);
            xml.push_str(&end);
            rest = next;
        }
    }
    article(&xml.replace("&nbsp;", " ").replace("<br>", "<br/>"), lang)
}

pub struct Preview {
    pub rows: Vec<Paragraph>,
    pub title: String,
    pub art: String,
    pub target: Destination,
}

#[derive(Clone, Debug)]
pub struct Destination {
    pub code: String,
    pub lang: String,
    pub document: Option<i64>,
    pub local: Option<PathBuf>,
}
impl Destination {
    fn installed(&self) -> Option<PathBuf> {
        if self.code.is_empty() {
            return None;
        }
        let path = dir()
            .join("publications")
            .join(format!("{}_{}.jwpub", self.code, self.lang));
        path.is_file().then_some(path)
    }
    pub fn open(&self) -> Res<(Arc<Publication>, Option<usize>)> {
        let path = match &self.local {
            Some(p) => p.clone(),
            None => download(&self.code, &self.lang, false)?,
        };
        let book = Publication::load(path)?;
        let section = if let Some(id) = self.document {
            Some(
                book.source
                    .lock()
                    .map_err(|_| "Reader unavailable")?
                    .sections
                    .iter()
                    .position(|s| s.meps == id)
                    .ok_or("The requested article is missing from this edition.")?,
            )
        } else {
            None
        };
        if let Some(id) = self.document.filter(|_| self.local.is_none()) {
            catalog::remember_document(&self.lang, id, &self.code);
        }
        Ok((book, section))
    }
    fn local_preview(&self, b: &Publication) -> Option<Preview> {
        let mut target = self.clone();
        let book = b.source.lock().ok()?;
        let i = book
            .sections
            .iter()
            .position(|s| Some(s.meps) == self.document)?;
        let rows = article(&book.markup(i).ok()?, &self.lang).ok()?;
        target.local = Some(b.path.clone());
        target.code = book.symbol();
        Some(Preview {
            rows,
            title: book.sections[i].title.clone(),
            art: b.menu.as_ref().map(|m| m.art.clone()).unwrap_or_default(),
            target,
        })
    }
}
fn web_code(html: &str) -> Option<String> {
    let tag = catalog::between(html, "<article ", ">")?;
    let classes = catalog::between(tag, "class=\"", "\"")?;
    let class = |prefix: &str| {
        classes
            .split_whitespace()
            .find_map(|s| s.strip_prefix(prefix))
    };
    let symbol = class("pub-").filter(|s| catalog::valid(s))?;
    let issue = class("iss-")
        .and_then(|v| v.get(..6))
        .filter(|n| n.bytes().all(|c| c.is_ascii_digit()));
    Some(match issue {
        Some(i) => format!("{symbol}-{i}"),
        None => symbol.to_owned(),
    })
}
pub fn resolve(link: &Link, fallback: &str, current: Option<Arc<Publication>>) -> Res<ResultLink> {
    let lang = match link {
        Link::Document(_, l) | Link::Media(_, l) if !l.is_empty() && l != "_" => l.as_str(),
        _ => fallback,
    };
    if !catalog::valid(lang) {
        return Err("Invalid publication language".into());
    }
    let mut target = Destination {
        lang: lang.into(),
        code: String::new(),
        document: None,
        local: None,
    };
    let query = match link {
        Link::Media(key, _) => {
            if !catalog::valid(key) {
                return Err("Invalid media identifier".into());
            }
            let mut c = catalog::Card::new(
                String::new(),
                String::new(),
                catalog::Target::Group(String::new()),
            );
            c.lang = lang.into();
            c.media_key = key.clone();
            return catalog::translate(&c).map(|c| ResultLink::Media(Arc::new(c)));
        }
        Link::Document(id, _) => {
            target.document = Some(*id);
            if let Some(preview) = current.as_ref().and_then(|b| target.local_preview(b)) {
                return Ok(ResultLink::Article(Arc::new(preview)));
            }
            target.code = catalog::document_code(lang, *id).unwrap_or_default();
            if let Some(preview) = target
                .installed()
                .and_then(|p| Publication::load(p).ok())
                .and_then(|b| target.local_preview(&b))
            {
                return Ok(ResultLink::Article(Arc::new(preview)));
            }
            format!("docid={id}")
        }
        Link::Issue(code) => {
            let issue = code
                .strip_prefix("w-")
                .filter(|s| s.len() == 6 && s.bytes().all(|b| b.is_ascii_digit()))
                .ok_or("Missing publication issue")?;
            target.code = code.clone();
            target.local = target.installed();
            format!("pub=w&issue={issue}")
        }
    };
    let url = format!("https://www.jw.org/finder?wtlocale={lang}&{query}");
    let html = String::from_utf8(catalog::read_url(&url, 8 << 20)?).map_err(|e| e.to_string())?;
    if target.code.is_empty() {
        target.code = web_code(&html).unwrap_or_default();
        target.local = target.installed();
    }
    let rows = web_article(&html, lang)?;
    let title = rows
        .iter()
        .find(|p| p.style.heading == 1)
        .or_else(|| rows.first())
        .map(Paragraph::plain)
        .unwrap_or_default();
    let art = catalog::between(&html, r#"property="og:image" content=""#, "\"")
        .filter(|s| s.starts_with("https://cms-imgp.jw-cdn.org/"))
        .unwrap_or_default()
        .to_owned();
    Ok(ResultLink::Article(Arc::new(Preview {
        rows,
        title,
        art,
        target,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_links_and_offsets() {
        let xml = r#"<p><a href="jwpub://p/O:1102023301/20-22:71"><em>Book</em></a> text <a href="https://www.jw.org/finder?lank=pub-jwb-107_7_VIDEO&amp;wtlocale=O"><strong>Video</strong></a><a data-audio="webpubaud://?pub=sjj&amp;track=7&amp;langwritten=O">Audio</a></p>"#;
        let rows = article(xml, "E").unwrap();
        let r = &rows[0].runs;
        assert_eq!(r[0].link, Some(Link::Document(1102023301, "O".into())));
        assert!(r[1].link.is_none());
        assert_eq!(
            r[2].link,
            Some(Link::Media("pub-jwb-107_7_VIDEO".into(), "O".into()))
        );
        assert_eq!(
            r[3].link,
            Some(Link::Media("pub-sjj_7_AUDIO".into(), "O".into()))
        );
    }
    #[test]
    fn linked_thumbnail() {
        let parts=formatted::parse(r#"<img src="jwpub-media://thumbnail.jpg" data-video="webpubvid://?pub=mwbv&amp;issue=202611&amp;track=1&amp;langwritten=O"/>"#).unwrap();
        let [Part::Picture(_, Some(link), _)] = parts.as_slice() else {
            panic!()
        };
        assert_eq!(
            *link,
            Link::Media("pub-mwbv_202611_1_VIDEO".into(), "O".into())
        );
    }
    #[test]
    fn history_only_forgets_selected_entries() {
        let mut p = Prefs::default();
        let a = PathBuf::from("a");
        let b = PathBuf::from("b");
        p.recent = vec![a.clone(), b.clone()];
        p.positions = vec![(a.clone(), 2), (b.clone(), 3)];
        p.stars.push((a.clone(), 2, "Favorite".into()));
        p.forget(Some(&a));
        assert_eq!(p.recent, [b.clone()]);
        assert_eq!(p.positions, [(b, 3)]);
        p.forget(None);
        assert!(p.recent.is_empty() && p.positions.is_empty());
        assert_eq!(p.stars.len(), 1);
    }
    #[test]
    fn web_reference_excludes_navigation() {
        let rows=web_article(r#"<article id="article"><h1 data-pid="1">Book</h1><p data-pid="2">Read <a data-page-id="mid123">more</a></p><p>Menu</p></article>"#,"O").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].runs[1].link, Some(Link::Document(123, "O".into())));
    }
}
