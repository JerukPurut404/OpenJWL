use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reference(pub i64, pub i64, pub i64);
impl Reference {
    pub fn parse(href: &str) -> Option<Self> {
        let mut pieces = href
            .strip_prefix("jwpub://b/")?
            .split_once('/')?
            .1
            .split('-')
            .next()?
            .split(':');
        Some(Self(
            pieces.next()?.parse().ok()?,
            pieces.next()?.parse().ok()?,
            pieces.next()?.parse().ok()?,
        ))
    }
}
#[derive(Clone, Debug)]
pub struct Verse {
    pub id: i64,
    pub number: i64,
    pub body: String,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct VerseLayout {
    pub paragraph: Option<i64>,
    pub footnote: bool,
    pub reference: bool,
}
pub type Chapter = Vec<Verse>;
pub type Citations = Vec<(String, Reference, i64)>;
pub fn plain(blocks: &[Block]) -> String {
    blocks
        .iter()
        .filter_map(|b| match b {
            Block::Text(s) | Block::Heading(s) | Block::Link(s, _) | Block::Cited(s, _) => {
                Some(s.as_str())
            }
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" ")
}
impl Book {
    pub fn symbol(&self) -> String {
        self.db
            .query_row("SELECT Symbol FROM Publication LIMIT 1", [], |r| r.get(0))
            .unwrap_or_default()
    }
    pub fn daily(&self, date: i64) -> Result<Vec<Block>> {
        Ok(self.daily_entry(date)?.blocks)
    }
    pub fn daily_entry(&self, date: i64) -> Result<DailyEntry> {
        let (doc,data):(i64,Vec<u8>)=self.db.query_row(
            "SELECT DocumentId,Content FROM DatedText WHERE FirstDateOffset=? AND length(Content)<=? LIMIT 1",
            (date, MAX_BODY), |r| Ok((r.get(0)?,r.get(1)?)))?;
        let mut source = None;
        let blocks = parse_links(&decode(&data, &self.keys)?, Some(&mut source))?;
        Ok(DailyEntry {
            blocks,
            source,
            section: self.sections.iter().position(|s| s.id == doc),
        })
    }
    /// Default relevance order stored as little-endian BibleVerseId values.
    pub fn verse_ranks(&self) -> Vec<usize> {
        let Ok(data)=self.db.query_row("SELECT RankingData FROM BibleVerseRanking WHERE Keyword='<default>' AND length(RankingData)<=131072 LIMIT 1",[],|row|row.get::<_,Vec<u8>>(0)) else{return vec![]};
        let mut ranks = vec![usize::MAX; data.len() / 2];
        for (rank, pair) in data.chunks_exact(2).enumerate() {
            let id = u16::from_le_bytes([pair[0], pair[1]]) as usize;
            if let Some(slot) = ranks.get_mut(id) {
                *slot = rank;
            }
        }
        ranks
    }
    pub fn bible_books(&self) -> Vec<(i64, String, i64)> {
        // Older translations store book names only on the linked Document.
        let fallback = if self
            .db
            .prepare("SELECT ChapterDisplayTitle FROM BibleBook")
            .is_ok()
        {
            "b.ChapterDisplayTitle"
        } else {
            "NULL"
        };
        let sql=format!("SELECT b.BibleBookId, coalesce(nullif(d.TocTitle,''),nullif(d.Title,''),{fallback}), max(c.ChapterNumber)
             FROM BibleBook b JOIN BibleChapter c ON b.BibleBookId=c.BookNumber
             LEFT JOIN Document d ON d.DocumentId=b.BookDocumentId
             GROUP BY b.BibleBookId ORDER BY b.BibleBookId LIMIT 100");
        let Ok(mut q)=self.db.prepare(&sql).or_else(|_|self.db.prepare(
            "SELECT b.BibleBookId,b.ChapterDisplayTitle,max(c.ChapterNumber) FROM BibleBook b JOIN BibleChapter c ON b.BibleBookId=c.BookNumber GROUP BY b.BibleBookId ORDER BY b.BibleBookId LIMIT 100"
        )) else {return vec![];};
        let Ok(rows) = q.query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)?.min(250)))
        }) else {
            return vec![];
        };
        rows.flatten().collect()
    }
    pub fn chapter(&self, book: i64, chapter: i64) -> Result<Chapter> {
        let mut q=self.db.prepare("SELECT v.BibleVerseId,v.Content FROM BibleChapter c JOIN BibleVerse v ON v.BibleVerseId BETWEEN c.FirstVerseId AND c.LastVerseId WHERE c.BookNumber=? AND c.ChapterNumber=? AND length(v.Content)<=65536 ORDER BY v.BibleVerseId LIMIT 300")?;
        let mut verses = vec![];
        for row in q.query_map((book, chapter), |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, Vec<u8>>(1)?))
        })? {
            let (id, bytes) = row?;
            if bytes.is_empty() {
                continue;
            }
            let raw = decode(&bytes, &self.keys)?;
            let number = raw
                .split_once(&format!("id=\"v{book}-{chapter}-"))
                .and_then(|(_, s)| s.split('"').next()?.parse().ok())
                .unwrap_or(verses.len() as i64 + 1);
            verses.push(Verse {
                id,
                number,
                body: plain(&parse(&raw)?),
            })
        }
        if verses.is_empty() {
            return Err(Error::Unsupported("chapter unavailable"));
        }
        Ok(verses)
    }
    /// Paragraph starts and study indicators, keyed by the original verse ID.
    /// Older editions may omit layout columns or either study table.
    pub fn verse_layout(&self, verses: &Chapter) -> std::collections::BTreeMap<i64, VerseLayout> {
        let mut layout = std::collections::BTreeMap::new();
        let (Some(first), Some(last)) = (verses.first(), verses.last()) else {
            return layout;
        };
        for (index,sql) in [
            "SELECT BibleVerseId,BeginParagraphOrdinal FROM BibleVerse WHERE BibleVerseId BETWEEN ? AND ? ORDER BY BibleVerseId",
            "SELECT DISTINCT BibleVerseId,NULL FROM Footnote WHERE BibleVerseId BETWEEN ? AND ?",
            "SELECT DISTINCT BibleVerseId,NULL FROM BibleCitation WHERE BibleVerseId BETWEEN ? AND ?",
        ].iter().enumerate(){
            let Ok(mut q)=self.db.prepare(sql) else{continue};
            let Ok(rows)=q.query_map((first.id,last.id),|r|Ok((r.get::<_,i64>(0)?,r.get::<_,Option<i64>>(1)?))) else{continue};
            for (id,paragraph) in rows.flatten(){
                let item=layout.entry(id).or_insert_with(VerseLayout::default);
                match index {0=>item.paragraph=paragraph,1=>item.footnote=true,_=>item.reference=true}
            }
        }
        layout
    }
    pub fn footnotes(&self, verse: i64) -> Result<Vec<String>> {
        let mut q = self.db.prepare(
            "SELECT Content FROM Footnote WHERE BibleVerseId=? AND length(Content)<=65536 LIMIT 20",
        )?;
        let mut notes = vec![];
        for data in q.query_map([verse], |r| r.get::<_, Vec<u8>>(0))? {
            notes.push(plain(&parse(&decode(&data?, &self.keys)?)?))
        }
        Ok(notes)
    }
    pub fn cross_refs(&self, verse: i64) -> Result<Vec<(String, Reference)>> {
        let mut q=self.db.prepare("SELECT DISTINCT b.ChapterDisplayTitle,c.BookNumber,c.ChapterNumber,x.FirstBibleVerseId FROM BibleCitation x JOIN BibleChapter c ON x.FirstBibleVerseId BETWEEN c.FirstVerseId AND c.LastVerseId JOIN BibleBook b ON c.BookNumber=b.BibleBookId WHERE x.BibleVerseId=? LIMIT 24")?;
        let mut refs = vec![];
        for row in q.query_map([verse], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })? {
            let (title, b, c, id) = row?;
            if let Ok(ch) = self.chapter(b, c) {
                if let Some(v) = ch.iter().find(|v| v.id == id) {
                    refs.push((
                        format!("{title} {c}:{}", v.number),
                        Reference(b, c, v.number),
                    ))
                }
            }
        }
        Ok(refs)
    }
}

impl Book {
    /// Return the reader section index, publication document class and localized title.
    pub fn bible_documents(&self) -> Vec<(usize, i64, String)> {
        let Ok(mut q) = self.db.prepare("SELECT DocumentId,CAST(Class AS INTEGER) FROM Document WHERE length(Content)>0 ORDER BY DocumentId LIMIT 20000") else {return vec![]};
        let Ok(rows) = q.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))) else {
            return vec![];
        };
        rows.flatten()
            .filter_map(|(id, class)| {
                let i = self.sections.binary_search_by_key(&id, |s| s.id).ok()?;
                Some((i, class, self.sections[i].title.clone()))
            })
            .collect()
    }
    pub fn annotated_books(&self) -> Vec<i64> {
        let Ok(mut q) = self
            .db
            .prepare("SELECT BibleBookId FROM BibleBook WHERE HasCommentary=1 LIMIT 100")
        else {
            return vec![];
        };
        let Ok(rows) = q.query_map([], |r| r.get(0)) else {
            return vec![];
        };
        rows.flatten().collect()
    }
    pub fn study_notes(&self, id: i64) -> Result<Vec<String>> {
        let mut q=self.db.prepare("SELECT c.Content FROM VerseCommentaryMap m JOIN VerseCommentary c USING(VerseCommentaryId) WHERE m.BibleVerseId=? AND length(c.Content) BETWEEN 1 AND 262144 LIMIT 20")?;
        let mut notes = vec![];
        for row in q.query_map([id], |r| r.get::<_, Vec<u8>>(0))? {
            if let Ok(parts) = parse(&decode(&row?, &self.keys)?) {
                notes.push(plain(&parts))
            }
        }
        Ok(notes)
    }
}

pub struct DailyEntry {
    pub blocks: Vec<Block>,
    pub source: Option<(String, i64)>,
    pub section: Option<usize>,
}
