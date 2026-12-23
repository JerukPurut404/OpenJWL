//! Search only the open edition. Each match is stored once, with tab-specific indexes.
use super::*;
use openjwl_jwpub::reader::{plain, Book};
pub const PAGE: usize = 32;
#[derive(Default)]
pub struct Search {
    pub query: String,
    pub tab: usize,
    pub page: usize,
    pub loading: bool,
    pub results: Option<Arc<Results>>,
}
#[derive(Default)]
pub struct Results {
    pub hits: Vec<Match>,
    pub tabs: [Vec<usize>; 3],
}
pub struct Match {
    pub label: String,
    pub verse: Option<Reference>,
    pub section: usize,
}
pub fn find(source: &Publication, query: &str) -> Res<Results> {
    // Use an independent reader so dismissing search never locks the current chapter.
    let book = Book::open(&source.path).map_err(|e| e.to_string())?;
    let needle = query.trim().to_lowercase();
    let mut out = Results::default();
    let ranks = book.verse_ranks();
    let mut top = Vec::new();
    for (b, name, last) in book.bible_books() {
        for c in 1..=last {
            let Ok(ch) = book.chapter(b, c) else { continue };
            for v in ch {
                let location = format!("{name} {c}:{}", v.number);
                if !location.to_lowercase().contains(&needle)
                    && !v.body.to_lowercase().contains(&needle)
                {
                    continue;
                }
                let index = out.hits.len();
                out.tabs[1].push(index);
                if (40..=66).contains(&b) {
                    top.push((
                        ranks.get(v.id as usize).copied().unwrap_or(usize::MAX),
                        index,
                    ));
                }
                let snippet = v.body.chars().take(145).collect::<String>();
                out.hits.push(Match {
                    label: format!("{location}   {snippet}"),
                    verse: Some(Reference(b, c, v.number)),
                    section: 0,
                });
            }
        }
    }
    top.sort_unstable();
    out.tabs[0] = top.into_iter().map(|(_, i)| i).collect();
    for (i, _, title) in book.bible_documents() {
        if title.to_lowercase().contains(&needle)
            || book
                .read(i)
                .is_ok_and(|parts| plain(&parts).to_lowercase().contains(&needle))
        {
            out.tabs[2].push(out.hits.len());
            out.hits.push(Match {
                label: title,
                verse: None,
                section: i,
            });
        }
    }
    Ok(out)
}
impl App {
    pub fn bible_language(&self) -> &str {
        self.hub
            .passage
            .source
            .as_ref()
            .and_then(|b| b.menu.as_ref())
            .map(|c| c.lang.as_str())
            .filter(|s| catalog::valid(s))
            .unwrap_or(&self.hub.store.lang)
    }
    pub fn bible_link(&self) -> String {
        let p = &self.hub.passage;
        let base = format!(
            "https://www.jw.org/finder?wtlocale={}",
            self.bible_language()
        );
        if let Some(i) = self.hub.supplement {
            if let Some(id) = p
                .source
                .as_ref()
                .and_then(|s| s.source.try_lock().ok()?.sections.get(i).map(|d| d.meps))
                .filter(|n| *n > 0)
            {
                return format!("{base}&docid={id}");
            }
        } else if p.book > 0 {
            let verse = self
                .hub
                .scripture
                .as_ref()
                .filter(|s| s.book == p.book && s.chapter == p.chapter)
                .and_then(|s| s.selected)
                .or(p.selected)
                .unwrap_or(1)
                .max(1);
            return format!("{base}&bible={}{:03}{verse:03}", p.book, p.chapter.max(1));
        }
        let symbol = if catalog::valid(&p.symbol) {
            &p.symbol
        } else {
            "nwt"
        };
        format!("{base}&pub={symbol}")
    }
}
#[test]
#[ignore = "requires OPENJWL_BIBLE pointing to nwt_E.jwpub"]
fn bible_categories() {
    let source = Publication::load(std::env::var_os("OPENJWL_BIBLE").unwrap().into()).unwrap();
    let r = find(&source, "God").unwrap();
    assert!(r.tabs[1].len() > 100);
    assert!(!r.tabs[0].is_empty() && !r.tabs[2].is_empty());
    assert!(r.tabs[0]
        .iter()
        .all(|&i| matches!(r.hits[i].verse, Some(Reference(40..=66, _, _)))));
    assert!(r.tabs[1]
        .iter()
        .any(|&i| matches!(r.hits[i].verse, Some(Reference(1, 1, 1)))));
    assert!(r.tabs[2].iter().all(|&i| r.hits[i].verse.is_none()));
}
