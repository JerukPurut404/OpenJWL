mod chapter_progress;
mod verse_count;

use crate::content::Passage;
pub(super) type Plugin = fn(&Passage) -> Option<String>;
pub(super) const REGISTRY: &[(&str, &str, Plugin)] = &[
    ("verse-count", "Verse count", verse_count::render),
    (
        "chapter-progress",
        "Chapter progress",
        chapter_progress::render,
    ),
];
