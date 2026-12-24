//! Keep the publication's layout semantics while rendering native Iced widgets.
use crate::{library::Piece, Reference};
use iced::Color;
use openjwl_jwpub::reader::{Citations, Section};
use quick_xml::{
    events::{BytesStart, Event},
    Reader,
};

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub serif: bool,
    pub underline: bool,
    pub color: Option<Color>,
    pub background: Option<Color>,
    pub border: Option<Color>,
    pub scale: f32,
    pub center: bool,
    pub heading: u8,
    pub scripture: Option<(Reference, i64)>,
    pub target: Option<i64>,
}
pub struct Run {
    pub value: String,
    pub link: Option<crate::reference::Link>,
    pub style: Style,
}
pub struct Choice {
    pub key: String,
    pub option: Option<String>,
}
#[derive(Default)]
pub struct Paragraph {
    pub choice: Option<Box<Choice>>,
    label_id: Option<String>,
    pub layout: BlockLayout,
    pub runs: Vec<Run>,
    pub citations: Citations,
    pub number: Option<String>,
    pub style: Style,
}
// Keep box metrics on blocks, not on every text span.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct BlockLayout {
    desktop_before: Option<u16>,
    desktop_top: Option<u16>,
    desktop_inset: Option<u16>,
    pub icon: Option<&'static str>,
    pub icon_bg: Option<Color>,
    pub before: Option<u16>,
    pub after: Option<u16>,
    pub top: u16,
    pub bottom: u16,
    pub inset: u16,
    pub edge: Option<Edge>,
    edge_group: usize,
    pub thickness: u16,
    compact: bool,
    group: usize,
    pub divider: Option<Divider>,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Edge {
    Start,
    Top,
    Bottom,
}
impl BlockLayout {
    pub fn at_width(mut self, width: f32) -> Self {
        if width >= 760. {
            self.before = self.desktop_before.or(self.before);
            self.top = self.desktop_top.unwrap_or(self.top);
            self.inset = self.desktop_inset.unwrap_or(self.inset);
        }
        self
    }

    fn apply(&mut self, e: &BytesStart<'_>, group: usize) {
        for class in attr(e, b"class").unwrap_or_default().split_whitespace() {
            let Some((key, value)) = class.split_once("--") else {
                continue;
            };
            let n = value.parse::<u16>().unwrap_or(0).min(32);
            let px = n * 4;
            if key.starts_with("du-borderStyle-") {
                self.edge_group = group;
            }
            match key {
                "du-margin-top" => self.before = Some(px),
                "du-margin-top-desktopOnly" => self.desktop_before = Some(px),
                "dc-icon" => {
                    self.icon = match value {
                        "gem" => Some("Study"),
                        "wheat" => Some("Wheat"),
                        "sheep" => Some("Sheep"),
                        "music" => Some("Music"),
                        _ => None,
                    }
                }
                "dc-icon-bgColor" => self.icon_bg = color(value),
                "du-margin-bottom" => self.after = Some(px),
                "du-margin-vertical" => {
                    self.before = Some(px);
                    self.after = Some(px);
                }
                "du-margin-children" | "du-margin-children-vertical" if value == "0" => {
                    self.compact = true;
                    self.group = group;
                }
                "du-padding-top" => self.top = px,
                "du-padding-top-desktopOnly" => self.desktop_top = Some(px),
                "du-padding-bottom" => self.bottom = px,
                "du-padding-vertical" => {
                    self.top = px;
                    self.bottom = px;
                }
                "du-margin-inlineStart" | "du-padding-inlineStart" => self.inset = px,
                "du-margin-inlineStart-desktopOnly" => self.desktop_inset = Some(px),
                "du-borderWidth" => self.thickness = n.min(12),
                "du-borderStyle-top" => self.edge = Some(Edge::Top),
                "du-borderStyle-bottom" => self.edge = Some(Edge::Bottom),
                "du-borderStyle-inlineStart" => self.edge = Some(Edge::Start),
                _ => {}
            }
        }
    }
}
impl Paragraph {
    pub fn plain(&self) -> String {
        self.runs.iter().map(|r| r.value.as_str()).collect()
    }
}
pub type Divider = (Color, u16, u16);
pub enum Part {
    Text(Paragraph),
    Picture(String, Option<crate::reference::Link>, Option<Divider>),
    Answer(String, String),
}
fn attr(e: &BytesStart<'_>, k: &[u8]) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| a.key.as_ref() == k)?
        .unescape_value()
        .ok()
        .map(|v| v.into_owned())
}
#[path = "reader_colors.rs"]
mod reader_colors;
fn color(s: &str) -> Option<Color> {
    let c = reader_colors::rgb(s)?;
    Some(Color::from_rgb8((c >> 16) as u8, (c >> 8) as u8, c as u8))
}
impl Style {
    fn apply(&mut self, tag: &[u8], e: &BytesStart<'_>, p: &mut Paragraph) {
        let parent_scale = self.scale;
        match tag {
            b"h1" | b"h2" | b"h3" | b"h4" => {
                self.bold = true;
                self.heading = tag[1] - b'0';
                self.scale = parent_scale * 1.205_f32.powi(4 - self.heading as i32);
            }
            b"b" | b"strong" => self.bold = true,
            b"em" | b"i" => self.italic = true,
            b"u" => self.underline = true,
            b"small" | b"sup" | b"sub" | b"figcaption" => self.scale = 0.83,
            b"a" => {
                if self.color == color("textSubdued") {
                    self.color = None;
                }
                if let Some(verses) = attr(e, b"data-targetverses") {
                    let decode = |s: &str| {
                        let n = s.parse::<i64>().ok()?;
                        (1_000_000..67_000_000).contains(&n).then_some(Reference(
                            n / 1_000_000,
                            n / 1000 % 1000,
                            n % 1000,
                        ))
                    };
                    let mut parts = verses.split('-');
                    if let Some(r) = parts.next().and_then(decode) {
                        let last = parts
                            .next()
                            .and_then(decode)
                            .filter(|v| v.0 == r.0 && v.1 == r.1)
                            .map_or(r.2, |v| v.2);
                        self.scripture = Some((r, last));
                    }
                }
                if let Some(href) = attr(e, b"href") {
                    if let Some(r) = Reference::parse(&href) {
                        let end = href
                            .rsplit_once('-')
                            .and_then(|(_, v)| Reference::parse(&format!("jwpub://b/_/{v}")))
                            .filter(|v| v.0 == r.0 && v.1 == r.1)
                            .map_or(r.2, |v| v.2);
                        self.scripture = Some((r, end));
                    }
                }
            }
            _ => {}
        }
        for class in attr(e, b"class").unwrap_or_default().split_whitespace() {
            match class {
                "qu" | "figcaption" | "fn-ref" => {
                    self.scale = 0.83;
                    self.color = color("textSubdued");
                }
                "themeScrp" | "pm-inspiredText" | "du-fontFamily--serif" => self.serif = true,
                "du-fontFamily--sansSerif" => self.serif = false,
                "du-fontSize--base" => self.scale = parent_scale,
                "du-fontSize--baseMinus1" => self.scale = parent_scale / 1.205,
                "du-fontSize--baseMinus3" => self.scale = parent_scale / 1.205_f32.powi(3),
                "du-fontSize--basePlus4" => self.scale = parent_scale * 1.205_f32.powi(4),
                "du-fontSize--baseMinus2" => self.scale = parent_scale / 1.205_f32.powi(2),
                "du-fontSize--basePlus1" => self.scale = parent_scale * 1.205,
                "du-fontSize--basePlus2" => self.scale = parent_scale * 1.205_f32.powi(2),
                "du-fontSize--basePlus3" => self.scale = parent_scale * 1.205_f32.powi(3),
                "du-fontWeight--normal" => self.bold = false,
                "du-fontStyle--normal" => self.italic = false,
                "du-fontWeight--bold" => self.bold = true,
                "du-fontStyle--italic" => self.italic = true,
                "du-textAlign--center" => self.center = true,
                "parNum" => p.number = attr(e, b"data-pnum"),
                "fn" => {
                    self.scale = 0.72;
                    self.color = color("blue-500");
                }
                _ => {
                    if let Some((kind, value)) = class.split_once("--") {
                        match kind {
                            "du-color" => self.color = color(value).or(self.color),
                            "du-bgColor" => self.background = color(value).or(self.background),
                            "du-borderColor" => self.border = color(value).or(self.border),
                            _ => {}
                        }
                    }
                }
            }
        }
    }
}
fn flush(out: &mut Vec<Part>, p: &mut Paragraph) {
    if !p.runs.is_empty() {
        out.push(Part::Text(std::mem::take(p)))
    } else {
        *p = Paragraph::default()
    }
}
pub fn parse(xml: &str) -> Result<Vec<Part>, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().check_end_names = false;
    reader.config_mut().expand_empty_elements = true;
    let mut out = vec![];
    let mut stack = vec![];
    let mut link = None;
    let mut style = Style {
        scale: 1.,
        ..Default::default()
    };
    let mut p = Paragraph::default();
    let mut space = false;
    let mut label_for = None;
    let mut choices = std::collections::HashMap::new();
    let mut count = 0;
    let mut layout = BlockLayout::default();
    let mut block_id = 0;
    let boundary = |tag: &[u8]| {
        matches!(
            tag,
            b"p" | b"h1" | b"h2" | b"h3" | b"h4" | b"li" | b"div" | b"td" | b"figcaption" | b"br"
        )
    };
    loop {
        if stack.len() > 256 || count > 60000 || out.len() > 10000 {
            return Err("This document is too complex".into());
        }
        match reader.read_event().map_err(|e| e.to_string())? {
            Event::Eof => break,
            Event::Start(e) => {
                let tag = e.name();
                if boundary(tag.as_ref()) {
                    label_for = None;
                    flush(&mut out, &mut p);
                    space = false;
                }
                if tag.as_ref() == b"label" {
                    flush(&mut out, &mut p);
                    label_for = attr(&e, b"for");
                    p.label_id = label_for.clone();
                }
                stack.push((style, link.clone(), layout));
                if boundary(tag.as_ref()) {
                    block_id += 1;
                    layout.apply(&e, block_id);
                    p.layout = layout;
                }
                if tag.as_ref() == b"hr" {
                    // Attach separators to the preceding block so mark indices stay stable.
                    flush(&mut out, &mut p);
                    if let Some(previous) = out.last_mut() {
                        let mut rule = Style::default();
                        rule.apply(b"hr", &e, &mut p);
                        let mut metrics = BlockLayout::default();
                        metrics.apply(&e, block_id);
                        let fraction = match attr(&e, b"class")
                            .unwrap_or_default()
                            .split_whitespace()
                            .find_map(|s| s.strip_prefix("du-width--"))
                        {
                            Some("oneQuarter") => 4,
                            Some("oneSixth") => 6,
                            Some("oneFifth") => 5,
                            Some("oneEighth") => 8,
                            Some("oneHalf") => 2,
                            Some("oneThird") => 3,
                            _ => 1,
                        };
                        let divider = Some((
                            rule.border.unwrap_or(iced::color!(0xa7a7a7)),
                            metrics.thickness.max(1),
                            fraction,
                        ));
                        match previous {
                            Part::Text(p) => {
                                p.layout.divider = divider;
                                p.layout.after = metrics.after;
                            }
                            Part::Picture(_, _, rule) => *rule = divider,
                            Part::Answer(..) => {}
                        }
                    }
                }
                if tag.as_ref() == b"a" || (tag.as_ref() == b"img" && link.is_none()) {
                    link = crate::reference::Link::parse(
                        &attr(&e, b"href").unwrap_or_default(),
                        attr(&e, b"data-video"),
                        attr(&e, b"data-audio"),
                        attr(&e, b"data-page-id"),
                    );
                }
                style.apply(tag.as_ref(), &e, &mut p);
                if let Some(crate::reference::Link::Document(id, _)) = &link {
                    style.target = Some(*id)
                }
                if boundary(tag.as_ref()) {
                    label_for = None;
                    p.style = style;
                }
                match tag.as_ref() {
                    b"img" => {
                        if let Some(name) = attr(&e, b"src")
                            .and_then(|v| v.strip_prefix("jwpub-media://").map(str::to_owned))
                        {
                            flush(&mut out, &mut p);
                            out.push(Part::Picture(name, link.clone(), None));
                        }
                    }
                    b"input"
                        if matches!(attr(&e, b"type").as_deref(), Some("checkbox" | "radio")) =>
                    {
                        if let Some(id) = attr(&e, b"id").filter(|s| !s.is_empty() && s.len() < 128)
                        {
                            let radio = attr(&e, b"type").as_deref() == Some("radio");
                            let key = if radio {
                                attr(&e, b"name")
                                    .filter(|s| !s.is_empty() && s.len() < 128)
                                    .unwrap_or_else(|| id.clone())
                            } else {
                                id.clone()
                            };
                            if choices.len() >= 10000 {
                                return Err("Too many form fields".into());
                            }
                            choices.insert(
                                id.clone(),
                                Choice {
                                    key,
                                    option: radio.then_some(id),
                                },
                            );
                        }
                    }
                    b"textarea" | b"input"
                        if tag.as_ref() == b"textarea"
                            || attr(&e, b"type").as_deref() == Some("text") =>
                    {
                        if let Some(id) = attr(&e, b"id").filter(|s| !s.is_empty() && s.len() < 128)
                        {
                            if label_for.take().as_ref() != Some(&id) {
                                flush(&mut out, &mut p);
                            }
                            let label = p.plain();
                            p = Paragraph::default();
                            out.push(Part::Answer(
                                id,
                                if label.is_empty() {
                                    "Your answer".into()
                                } else {
                                    label
                                },
                            ));
                        }
                    }
                    _ => {}
                }
            }
            Event::Text(t) => {
                let raw = t
                    .unescape()
                    .unwrap_or_else(|_| String::from_utf8_lossy(t.as_ref()));
                let mut value = String::new();
                for c in raw.chars() {
                    if c.is_whitespace() {
                        space = true;
                    } else {
                        if space && (!value.is_empty() || !p.runs.is_empty()) {
                            value.push(' ')
                        }
                        space = false;
                        value.push(c)
                    }
                }
                if !value.is_empty() {
                    if let Some((r, end)) = style.scripture {
                        p.citations.push((value.trim().into(), r, end))
                    }
                    if p.style.scale == 0. {
                        p.style = style;
                    }
                    p.runs.push(Run {
                        value,
                        style,
                        link: link.clone(),
                    });
                    count += 1;
                }
            }
            Event::End(e) => {
                if boundary(e.name().as_ref()) {
                    flush(&mut out, &mut p);
                    space = false;
                }
                (style, link, layout) = stack.pop().unwrap_or((
                    Style {
                        scale: 1.,
                        ..Default::default()
                    },
                    None,
                    BlockLayout::default(),
                ));
            }
            _ => {}
        }
    }
    flush(&mut out, &mut p);
    // Associate controls with existing labels without adding article indices.
    for part in &mut out {
        if let Part::Text(p) = part {
            if let Some(id) = p.label_id.take() {
                p.choice = choices.remove(&id).map(Box::new);
            }
        }
    }
    for i in 1..out.len() {
        let (left, right) = out.split_at_mut(i);
        if let (Part::Text(a), Part::Text(b)) = (&mut left[i - 1], &mut right[0]) {
            // A box border belongs to the group, not every child paragraph.
            if a.layout.edge_group == b.layout.edge_group {
                if matches!(b.layout.edge, Some(Edge::Top)) {
                    b.layout.edge = None;
                }
                if matches!(a.layout.edge, Some(Edge::Bottom)) {
                    a.layout.edge = None;
                }
            }
            if a.layout.compact && a.layout.group == b.layout.group {
                a.layout.after = Some(0);
                b.layout.before = Some(0);
                a.layout.bottom = 0;
                b.layout.top = 0;
            }
        }
    }
    if out.is_empty() {
        return Err("Empty article".into());
    }
    Ok(out)
}
pub fn piece(p: Paragraph, sections: &[Section]) -> Piece {
    if let Some(id) = p.runs.first().and_then(|r| r.style.target) {
        if p.runs.iter().all(|r| r.style.target == Some(id)) {
            if let Some(i) = sections.iter().position(|s| s.meps == id) {
                return Piece::Jump(p.plain(), i);
            }
        }
    }
    Piece::Rich(p)
}

#[test]
fn study_markup() {
    let parts=parse(r#"<div><h1 class="du-bgColor--coral-500">Title</h1><p class="themeScrp"><em>Verse</em></p><p>Question<input type="text" id="a"/></p><label for="b">Jouw antwoord</label><textarea id="b"/></div>"#).unwrap();
    let [Part::Text(title), Part::Text(verse), Part::Text(question), Part::Answer(_, _), Part::Answer(id, label)] =
        parts.as_slice()
    else {
        panic!("missing study content")
    };
    assert!(title.style.bold && title.style.scale > 1.);
    assert_eq!(title.style.background, color("coral-500"));
    assert!(verse.runs[0].style.italic && verse.runs[0].style.serif);
    assert_eq!(question.plain(), "Question");
    assert_eq!(id, "b");
    assert_eq!(label, "Jouw antwoord");
}

#[test]
fn workbook_hierarchy_and_focus_layout() {
    let parts=parse(r#"<div class="du-fontSize--basePlus2"><h2 class="du-fontSize--base du-color--teal-700">Title <span class="du-fontWeight--normal">time</span></h2></div>
        <div class="du-borderStyle-inlineStart--solid du-borderWidth--2 du-borderColor--coral-500 du-margin-vertical--8 du-margin-children--0 du-padding-inlineStart--4 du-padding-vertical--1">
        <p>Focus</p><p>Summary</p></div><p>Body</p><hr class="du-width--oneQuarter du-borderColor--coral-500 du-borderWidth--2"/>"#).unwrap();
    let [Part::Text(title), Part::Text(first), Part::Text(last), Part::Text(body)] =
        parts.as_slice()
    else {
        panic!()
    };
    assert!((title.style.scale - 1.452025).abs() < 0.001);
    assert_eq!(title.style.color, color("teal-700"));
    assert!(title.runs[0].style.bold && !title.runs[1].style.bold);
    assert!(first.layout.edge == Some(Edge::Start));
    assert_eq!((first.layout.thickness, first.layout.inset), (2, 16));
    assert_eq!(
        (first.layout.before, first.layout.after),
        (Some(32), Some(0))
    );
    assert_eq!((last.layout.before, last.layout.after), (Some(0), Some(32)));
    assert_eq!(
        (
            first.layout.top,
            first.layout.bottom,
            last.layout.top,
            last.layout.bottom
        ),
        (4, 0, 0, 4)
    );
    assert!(body.layout.edge.is_none() && body.style.border.is_none());
    assert_eq!(
        body.layout.divider,
        Some((color("coral-500").unwrap(), 2, 4))
    );
}

#[test]
fn watchtower_box_colors_and_rules() {
    let parts=parse(r#"<div class="du-bgColor--warmGray-50 du-borderStyle-top--solid du-borderWidth--10 du-borderColor--cyan-600"><h2 class="du-color--gray-800">Heading</h2><p>Body</p></div><hr class="du-borderColor--indigo-600 du-width--oneSixth"/>"#).unwrap();
    let [Part::Text(title), Part::Text(body)] = parts.as_slice() else {
        panic!()
    };
    assert!(matches!(title.layout.edge, Some(Edge::Top)));
    assert_eq!(title.layout.thickness, 10);
    assert!(title.style.border.is_some() && title.style.color.is_some());
    assert!(body.layout.edge.is_none() && body.style.background.is_some());
    assert_eq!(
        body.layout.divider,
        Some((color("indigo-600").unwrap(), 1, 6))
    );
}

#[test]
fn desktop_spacing_and_workbook_icons() {
    let parts=parse(r#"<div class="dc-icon--wheat dc-icon-bgColor--gold-600"><h2 class="du-margin-top--2 du-margin-top-desktopOnly--4 du-padding-top--4 du-padding-top-desktopOnly--5 du-margin-inlineStart-desktopOnly--6">Heading</h2></div><p>Body</p>"#).unwrap();
    let [Part::Text(title), Part::Text(body)] = parts.as_slice() else {
        panic!()
    };
    let small = title.layout.at_width(759.);
    let wide = title.layout.at_width(760.);
    assert_eq!((small.before, small.top, small.inset), (Some(8), 16, 0));
    assert_eq!((wide.before, wide.top, wide.inset), (Some(16), 20, 24));
    assert_eq!(wide.icon, Some("Wheat"));
    assert_eq!(wide.icon_bg, Some(iced::color!(0xd68f00)));
    assert!(body.layout.icon.is_none());
    assert_eq!(title.plain(), "Heading");
}
#[test]
fn media_rules_and_form_labels_keep_paragraph_indices() {
    let parts=parse(r#"<img src="jwpub-media://sample.jpg"/><hr class="du-width--oneEighth du-borderColor--cyan-600"/><input type="checkbox" id="a"/><label for="a">Check</label><label for="b">First</label><input id="b" type="radio" name="group"/><input id="c" type="radio" name="group"/><label for="c">Second</label>"#).unwrap();
    let [Part::Picture(_, _, rule), Part::Text(a), Part::Text(b), Part::Text(c)] = parts.as_slice()
    else {
        panic!()
    };
    assert_eq!(*rule, Some((iced::color!(0x2f8ac9), 1, 8)));
    assert!(a.choice.as_ref().unwrap().option.is_none());
    let b = b.choice.as_ref().unwrap();
    let c = c.choice.as_ref().unwrap();
    assert_eq!(b.key, c.key);
    assert_ne!(b.option, c.option);
    assert_eq!(color("gray-200"), Some(iced::color!(0xc0c0c0)));
    assert_eq!(color("warmGray-50"), Some(iced::color!(0xf0eeea)));
}
