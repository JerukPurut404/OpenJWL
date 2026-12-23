//! Hit-test the same shaped paragraph that we paint. Offsets exclude the
//! generated paragraph number and are UTF-8 bytes, independent of wrapping.
use crate::{view::PENS, Mark, Msg};
use iced::{
    advanced::{
        graphics::text::{cosmic_text::Cursor, Paragraph},
        layout, mouse, renderer,
        text::{self, Paragraph as _, Renderer as _, Span},
        widget::{tree, Tree},
        Clipboard, Layout, Renderer as _, Shell, Text, Widget,
    },
    alignment,
    event::Status,
    Element, Event, Length, Point, Rectangle, Renderer, Size, Theme,
};

pub struct Selectable<'a> {
    pub spans: Vec<Span<'a, Msg>>,
    pub targets: Vec<Target>,
    pub size: f32,
    pub spacing: f32,

    pub centered: bool,
}
// All positions are UTF-8 bytes in the shaped paragraph. Each target
// owns its text, excluding generated numbers and study links.
pub struct Target {
    pub start: usize,
    pub end: usize,
    pub mark: Mark,
    pub click: Msg,
    pub selected: bool,
}
impl Selectable<'_> {
    fn target(&self, i: usize) -> &Target {
        self.targets
            .iter()
            .find(|t| i <= t.end)
            .unwrap_or_else(|| self.targets.last().unwrap())
    }
}
#[derive(Default)]
struct State {
    paragraph: Paragraph,
    spans: Vec<Span<'static, Msg>>,
    drag: Option<(usize, usize)>,
    tap: Option<(iced::touch::Finger, Point)>,
}
impl Selectable<'_> {
    fn origin(&self, s: &State, b: Rectangle) -> Point {
        Point::new(
            b.x + if self.centered {
                (b.width - s.paragraph.min_bounds().width) / 2.
            } else {
                0.
            },
            b.y,
        )
    }
}
impl Widget<Msg, Theme, Renderer> for Selectable<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }
    fn layout(&self, t: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        let s = t.state.downcast_mut::<State>();
        let spec = Text {
            content: (),
            bounds: limits.max(),
            size: self.size.into(),
            font: r.default_font(),
            line_height: text::LineHeight::Relative(self.spacing),
            horizontal_alignment: alignment::Horizontal::Left,
            vertical_alignment: alignment::Vertical::Top,
            shaping: text::Shaping::Advanced,
            wrapping: Default::default(),
        };
        if s.spans != self.spans || s.paragraph.compare(spec) != text::Difference::None {
            s.paragraph = Paragraph::with_spans(Text {
                content: self.spans.as_slice(),
                bounds: spec.bounds,
                size: spec.size,
                font: spec.font,
                line_height: spec.line_height,
                horizontal_alignment: spec.horizontal_alignment,
                vertical_alignment: spec.vertical_alignment,
                shaping: spec.shaping,
                wrapping: spec.wrapping,
            });
            s.spans = self.spans.iter().cloned().map(Span::to_static).collect();
            s.drag = None;
        }
        layout::Node::new(limits.resolve(Length::Fill, Length::Shrink, s.paragraph.min_bounds()))
    }
    fn draw(
        &self,
        t: &Tree,
        r: &mut Renderer,
        _: &Theme,
        style: &renderer::Style,
        l: Layout<'_>,
        cursor: mouse::Cursor,
        v: &Rectangle,
    ) {
        let b = l.bounds();
        if !v.intersects(&b) {
            return;
        }
        let s = t.state.downcast_ref::<State>();
        let origin = self.origin(s, b);
        let mut paint = |a: usize, z: usize, color: iced::Color| {
            if a >= z {
                return;
            }
            for run in s.paragraph.buffer().layout_runs() {
                if let Some((x, width)) = run.highlight(Cursor::new(0, a), Cursor::new(0, z)) {
                    r.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle {
                                x: origin.x + x,
                                y: origin.y + run.line_top,
                                width,
                                height: run.line_height,
                            },
                            ..Default::default()
                        },
                        color,
                    );
                }
            }
        };
        for target in &self.targets {
            let mark = &target.mark;
            if target.selected {
                paint(target.start, target.end, iced::color!(0xdde8f8));
            }
            if mark.ranges.is_empty() && mark.color != 0 {
                if let Some(&color) = PENS.get(mark.color) {
                    paint(target.start, target.end, color)
                }
            }
            for &(a, z, c) in &mark.ranges {
                if let Some(&color) = PENS.get(c) {
                    paint(
                        target.start.saturating_add(a).min(target.end),
                        target.start.saturating_add(z).min(target.end),
                        color,
                    )
                }
            }
        }
        if let Some((a, z)) = s.drag {
            let t = self.target(a);
            paint(
                a.min(z).max(t.start),
                a.max(z).min(t.end),
                iced::color!(0xb6d9ff),
            )
        }
        let hovered = cursor
            .position_in(b)
            .and_then(|_| cursor.position_from(origin))
            .and_then(|p| s.paragraph.hit_span(p));
        for (i, span) in self.spans.iter().enumerate() {
            if span.underline || (span.link.is_some() && hovered == Some(i)) {
                for area in s.paragraph.span_bounds(i) {
                    r.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle {
                                x: origin.x + area.x,
                                y: origin.y + area.y + area.height * 0.9,
                                width: area.width,
                                height: 1.,
                            },
                            ..Default::default()
                        },
                        span.color.unwrap_or(style.text_color),
                    )
                }
            }
        }
        r.fill_paragraph(&s.paragraph, origin, style.text_color, *v);
    }
    fn mouse_interaction(
        &self,
        t: &Tree,
        l: Layout<'_>,
        c: mouse::Cursor,
        v: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        if !c.is_over(l.bounds()) || !c.is_over(*v) {
            return mouse::Interaction::None;
        }
        let s = t.state.downcast_ref::<State>();
        if c.position_from(self.origin(s, l.bounds()))
            .and_then(|p| s.paragraph.hit_span(p))
            .and_then(|i| self.spans.get(i))
            .is_some_and(|span| span.link.is_some())
        {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::Text
        }
    }
    fn on_event(
        &mut self,
        t: &mut Tree,
        e: Event,
        l: Layout<'_>,
        c: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Msg>,
        v: &Rectangle,
    ) -> Status {
        use mouse::{Button, Event::*};
        let s = t.state.downcast_mut::<State>();
        let b = l.bounds();
        let over = c.is_over(b) && c.is_over(*v);
        let point = c.position_from(self.origin(s, b));
        let offset = || {
            point
                .and_then(|p| s.paragraph.hit_test(p))
                .map(|text::Hit::CharOffset(i)| i)
        };
        // Let the parent scrollable receive the entire gesture. A stationary
        // tap follows the same citation or verse as a left click.
        if let Event::Touch(touch) = e {
            use iced::touch::Event::*;
            match touch {
                FingerPressed { id, position } if over => s.tap = Some((id, position)),
                FingerMoved { id, position } => {
                    if s.tap.is_some_and(|(finger, start)| {
                        finger == id && start.distance(position) > 8.
                    }) {
                        s.tap = None;
                    }
                }
                FingerLifted { id, position } => {
                    if let Some((finger, start)) = s.tap.take() {
                        if id == finger && over && start.distance(position) <= 8. {
                            if let Some(i) = offset() {
                                let target = self.target(i);
                                let msg = point
                                    .and_then(|p| s.paragraph.hit_span(p))
                                    .and_then(|i| self.spans.get(i))
                                    .and_then(|s| s.link.clone())
                                    .unwrap_or_else(|| target.click.clone());
                                shell.publish(msg);
                            }
                        }
                    }
                }
                _ => s.tap = None,
            }
            return Status::Ignored;
        }
        match e {
            Event::Mouse(ButtonPressed(Button::Right)) if over => {
                if let Some(i) = offset() {
                    shell.publish(Msg::Highlight(self.target(i).mark.clone()))
                }
            }
            Event::Mouse(ButtonPressed(Button::Left)) if over => {
                s.drag = offset().map(|i| (i, i));
            }
            Event::Mouse(CursorMoved { .. }) if s.drag.is_some() => {
                if let (Some((_, end)), Some(i)) = (&mut s.drag, offset()) {
                    *end = i
                }
            }
            Event::Mouse(ButtonReleased(Button::Left)) if s.drag.is_some() => {
                let (a, last) = s.drag.take().unwrap();
                let t = self.target(a);
                let total = t.end - t.start;
                let z = offset().unwrap_or(last).clamp(t.start, t.end) - t.start;
                let pos = a.clamp(t.start, t.end) - t.start;
                if pos != z {
                    shell.publish(Msg::SelectText(
                        t.mark.clone(),
                        pos.min(z),
                        pos.max(z),
                        total,
                    ));
                } else if over {
                    let link = point
                        .and_then(|p| s.paragraph.hit_span(p))
                        .and_then(|i| self.spans.get(i))
                        .and_then(|s| s.link.clone());
                    if let Some(link) = link {
                        shell.publish(link)
                    } else if let Some(&(start, end, _)) = t
                        .mark
                        .ranges
                        .iter()
                        .find(|&&(start, end, _)| start <= pos && pos < end)
                    {
                        shell.publish(Msg::SelectText(t.mark.clone(), start, end, total));
                    } else {
                        shell.publish(t.click.clone())
                    }
                }
            }
            _ => return Status::Ignored,
        }
        Status::Captured
    }
}
pub fn element<'a>(s: Selectable<'a>) -> Element<'a, Msg> {
    Element::new(s)
}
