mod indigo;
mod teal;

use iced::{Color, Theme};

pub(super) struct Accent {
    pub(super) id: &'static str,
    pub(super) name: &'static str,
    primary: Color,
}
pub(super) const REGISTRY: &[Accent] = &[teal::THEME, indigo::THEME];

pub(super) fn select(name: &str) -> (Theme, Option<Color>) {
    let Some(accent) = REGISTRY.iter().find(|a| a.id == name) else {
        return (Theme::Light, None);
    };
    let mut palette = Theme::Light.palette();
    palette.primary = accent.primary;
    (
        Theme::custom(accent.name.into(), palette),
        Some(accent.primary),
    )
}
