use crate::content::Passage;

pub(super) fn render(passage: &Passage) -> Option<String> {
    let count = passage.verses.iter().filter(|v| v.number > 0).count();
    match count {
        0 => None,
        1 => Some("1 verse".into()),
        n => Some(format!("{n} verses")),
    }
}
