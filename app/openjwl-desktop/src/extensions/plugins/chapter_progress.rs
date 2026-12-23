use crate::content::Passage;

/// Use the open Bible's own chapter count, including partial editions.
pub(super) fn render(passage: &Passage) -> Option<String> {
    let &(_, _, total) = passage
        .books
        .iter()
        .find(|(id, _, _)| *id == passage.book)?;
    let chapter = passage.chapter;
    (1..=total)
        .contains(&chapter)
        .then(|| format!("Chapter {chapter} of {total}"))
}
