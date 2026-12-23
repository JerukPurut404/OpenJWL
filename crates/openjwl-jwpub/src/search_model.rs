//! Read-only checks of the search-index tables, limited to facts verified on
//! `g_E_202611.jwpub` (see `docs/jwpub-observations.md`). Nothing here decodes
//! document content: the checks use counts, lengths and ordinals only.
//!
//! Encoding (verified): each value is a little-endian run of 7-bit groups; the
//! byte with bit 7 set is the last byte of its value. See
//! `searchindex::decode_terminated_varints`.

use std::collections::{BTreeMap, BTreeSet};

use crate::searchindex::decode_terminated_varints;

/// One row of `SearchIndexDocument`, joined to its word text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordRow {
    pub word: String,
    /// `WordOccurrenceCount`; `u64::MAX` if NULL or negative.
    pub occurrences: u64,
    /// `TextUnitCount`; `u64::MAX` if NULL or negative.
    pub unit_count: u64,
    /// `TextUnitIndices`: deltas whose running sum is the unit index.
    pub unit_indices: Vec<u8>,
    /// `PositionalList`: token ordinals, grouped by unit.
    pub positions: Vec<u8>,
    /// `PositionalListIndex`: number of ordinals in each unit group.
    pub positional_index: Vec<u8>,
}

/// One row of `SearchTextRangeDocument`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitRow {
    pub unit_id: u64,
    /// `TextPositions`.
    pub positions: Vec<u8>,
    /// `TextLengths`: one length per token.
    pub lengths: Vec<u8>,
    /// `ScopeParagraphData`: first value equals the token count.
    pub scope: Vec<u8>,
}

/// Outcome of one named check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub name: &'static str,
    pub passed: u64,
    pub failed: u64,
    /// First failing case, for diagnosis.
    pub example: Option<String>,
}

impl Check {
    fn new(name: &'static str) -> Self {
        Self {
            name,
            passed: 0,
            failed: 0,
            example: None,
        }
    }

    fn record(&mut self, ok: bool, example: impl FnOnce() -> String) {
        if ok {
            self.passed += 1;
        } else {
            self.failed += 1;
            if self.example.is_none() {
                self.example = Some(example());
            }
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SearchReport {
    pub words: u64,
    pub occurrences: u64,
    pub units: u64,
    /// Tokens with length 0. Not checked: they look like media placeholders.
    pub zero_length_tokens: u64,
    pub checks: Vec<Check>,
}

impl SearchReport {
    pub fn render(&self) -> String {
        let mut s = String::new();
        s.push_str(&format!(
            "words {}  occurrences {}  units {}\n",
            self.words, self.occurrences, self.units
        ));
        for c in &self.checks {
            let verdict = if c.failed == 0 { "ok  " } else { "FAIL" };
            s.push_str(&format!(
                "{verdict} {:<52} pass {:>6}  fail {:>6}\n",
                c.name, c.passed, c.failed
            ));
            if let Some(example) = &c.example {
                s.push_str(&format!("       e.g. {example}\n"));
            }
        }
        s.push_str(&format!(
            "zero-length tokens (not checked): {}\n",
            self.zero_length_tokens
        ));
        s
    }
}

fn len_u64(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// Run every check over already-read rows. Pure: no I/O.
pub fn verify(words: &[WordRow], units: &[UnitRow]) -> SearchReport {
    let mut report = SearchReport {
        words: len_u64(words.len()),
        ..SearchReport::default()
    };

    let mut terminated =
        Check::new("terminated varint streams (word blobs; unit TextPositions, TextLengths)");
    let mut occurrences = Check::new("PositionalList count == WordOccurrenceCount");
    let mut unit_count = Check::new("TextUnitIndices count == TextUnitCount");
    let mut partition = Check::new("PositionalListIndex partitions PositionalList by unit");
    let mut range_rows = Check::new("TextPositions count == TextLengths count");
    let mut scope = Check::new("ScopeParagraphData first value == token count");
    let mut tokens_check = Check::new("unit occurrences == token count");
    let mut permutation = Check::new("unit ordinals are a permutation of 0..tokens");
    let mut lengths_check = Check::new("token length == word length (non-zero tokens)");
    let mut known_units = Check::new("every indexed unit has a range row");

    // unit id -> (ordinal, word index) for every occurrence in that unit
    let mut per_unit: BTreeMap<u64, Vec<(u64, usize)>> = BTreeMap::new();

    for (widx, w) in words.iter().enumerate() {
        let (deltas, t1) = decode_terminated_varints(&w.unit_indices);
        let (positions, t2) = decode_terminated_varints(&w.positions);
        let (sizes, t3) = decode_terminated_varints(&w.positional_index);
        let count = len_u64(positions.len());
        report.occurrences = report.occurrences.saturating_add(count);

        terminated.record(!t1 && !t2 && !t3, || format!("{:?}", w.word));
        occurrences.record(count == w.occurrences, || {
            format!(
                "{:?}: {} positions, WordOccurrenceCount {}",
                w.word, count, w.occurrences
            )
        });
        unit_count.record(len_u64(deltas.len()) == w.unit_count, || {
            format!(
                "{:?}: {} deltas, TextUnitCount {}",
                w.word,
                deltas.len(),
                w.unit_count
            )
        });

        // The running sum of the deltas gives each group's unit index.
        let mut unit_ids = Vec::with_capacity(deltas.len());
        let mut acc = 0u64;
        for d in &deltas {
            acc = acc.saturating_add(*d);
            unit_ids.push(acc);
        }

        let total = sizes.iter().fold(0u64, |a, s| a.saturating_add(*s));
        let ok = sizes.len() == unit_ids.len() && total == count;
        partition.record(ok, || {
            format!(
                "{:?}: {} sizes, {} units, sizes sum {}, positions {}",
                w.word,
                sizes.len(),
                unit_ids.len(),
                total,
                count
            )
        });
        if !ok {
            continue;
        }

        let mut start = 0usize;
        for (size, unit) in sizes.iter().zip(&unit_ids) {
            let end = start.saturating_add(usize::try_from(*size).unwrap_or(usize::MAX));
            if let Some(slice) = positions.get(start..end) {
                per_unit
                    .entry(*unit)
                    .or_default()
                    .extend(slice.iter().map(|&ord| (ord, widx)));
            }
            start = end;
        }
    }

    let known: BTreeSet<u64> = units.iter().map(|u| u.unit_id).collect();
    for id in per_unit.keys() {
        known_units.record(known.contains(id), || {
            format!("unit {id} has occurrences but no range row")
        });
    }

    let none: Vec<(u64, usize)> = Vec::new();
    for unit in units {
        report.units += 1;
        let id = unit.unit_id;
        let (lengths, t1) = decode_terminated_varints(&unit.lengths);
        let (starts, t2) = decode_terminated_varints(&unit.positions);
        // ScopeParagraphData is only partly understood. Its first value is a
        // terminated varint (checked by `scope` below), but most blobs end in
        // unterminated bytes, so its tail is not checked here.
        let (scope_values, _scope_tail_terminated) = decode_terminated_varints(&unit.scope);
        terminated.record(!t1 && !t2, || format!("unit {id}"));

        let tokens = len_u64(lengths.len());
        range_rows.record(len_u64(starts.len()) == tokens, || {
            format!("unit {id}: {} positions, {tokens} lengths", starts.len())
        });
        scope.record(scope_values.first() == Some(&tokens), || {
            format!(
                "unit {id}: first scope value {:?}, tokens {tokens}",
                scope_values.first()
            )
        });

        let entries = per_unit.get(&id).unwrap_or(&none);
        tokens_check.record(len_u64(entries.len()) == tokens, || {
            format!("unit {id}: {} occurrences, {tokens} tokens", entries.len())
        });

        let mut ordinals: Vec<u64> = entries.iter().map(|(ord, _)| *ord).collect();
        ordinals.sort_unstable();
        permutation.record(ordinals.iter().copied().eq(0..tokens), || {
            format!("unit {id}: {} ordinals for {tokens} tokens", ordinals.len())
        });

        for &(ord, widx) in entries {
            let len = usize::try_from(ord)
                .ok()
                .and_then(|i| lengths.get(i))
                .copied();
            match len {
                // Ordinals beyond the token count are reported by `permutation`.
                None => {}
                Some(0) => report.zero_length_tokens += 1,
                Some(n) => {
                    let word = &words[widx].word;
                    let chars = len_u64(word.chars().count());
                    lengths_check.record(n == chars, || {
                        format!("{word:?} in unit {id} at ordinal {ord}: token {n}, word {chars}")
                    });
                }
            }
        }
    }

    report.checks = vec![
        terminated,
        occurrences,
        unit_count,
        partition,
        range_rows,
        scope,
        tokens_check,
        permutation,
        lengths_check,
        known_units,
    ];
    report
}

#[cfg(feature = "sqlite")]
fn count(v: Option<i64>) -> u64 {
    v.and_then(|x| u64::try_from(x).ok()).unwrap_or(u64::MAX)
}

#[cfg(feature = "sqlite")]
fn read_words(conn: &rusqlite::Connection) -> rusqlite::Result<Vec<WordRow>> {
    let mut stmt = conn.prepare(
        "SELECT COALESCE(w.Word, ''), s.WordOccurrenceCount, s.TextUnitCount, \
         s.TextUnitIndices, s.PositionalList, s.PositionalListIndex \
         FROM SearchIndexDocument s LEFT JOIN Word w ON w.WordId = s.WordId \
         WHERE s.WordOccurrenceCount > 0",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(WordRow {
            word: r.get(0)?,
            occurrences: count(r.get(1)?),
            unit_count: count(r.get(2)?),
            unit_indices: r.get::<_, Option<Vec<u8>>>(3)?.unwrap_or_default(),
            positions: r.get::<_, Option<Vec<u8>>>(4)?.unwrap_or_default(),
            positional_index: r.get::<_, Option<Vec<u8>>>(5)?.unwrap_or_default(),
        })
    })?;
    rows.collect()
}

#[cfg(feature = "sqlite")]
fn read_units(conn: &rusqlite::Connection) -> rusqlite::Result<Vec<UnitRow>> {
    let mut stmt = conn.prepare(
        "SELECT TextUnitId, TextPositions, TextLengths, ScopeParagraphData \
         FROM SearchTextRangeDocument ORDER BY TextUnitId",
    )?;
    let rows = stmt.query_map([], |r| {
        let id: i64 = r.get(0)?;
        Ok(UnitRow {
            unit_id: u64::try_from(id).unwrap_or(u64::MAX),
            positions: r.get::<_, Option<Vec<u8>>>(1)?.unwrap_or_default(),
            lengths: r.get::<_, Option<Vec<u8>>>(2)?.unwrap_or_default(),
            scope: r.get::<_, Option<Vec<u8>>>(3)?.unwrap_or_default(),
        })
    })?;
    rows.collect()
}

/// Open the extracted `.db` read-only and run every check.
#[cfg(feature = "sqlite")]
pub fn audit_file(db: &std::path::Path) -> crate::error::Result<SearchReport> {
    use rusqlite::{Connection, OpenFlags};

    let conn = Connection::open_with_flags(
        db,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    let words = read_words(&conn)?;
    let units = read_units(&conn)?;
    Ok(verify(&words, &units))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Terminated little-endian varints: bit 7 set on the last byte.
    fn enc(values: &[u64]) -> Vec<u8> {
        let mut out = Vec::new();
        for &v in values {
            let mut rest = v;
            let mut group = Vec::new();
            loop {
                group.push((rest & 0x7F) as u8);
                rest >>= 7;
                if rest == 0 {
                    break;
                }
            }
            let last = group.len() - 1;
            group[last] |= 0x80;
            out.extend(group);
        }
        out
    }

    fn word(text: &str, deltas: &[u64], positions: &[u64], sizes: &[u64]) -> WordRow {
        WordRow {
            word: text.to_owned(),
            occurrences: len_u64(positions.len()),
            unit_count: len_u64(deltas.len()),
            unit_indices: enc(deltas),
            positions: enc(positions),
            positional_index: enc(sizes),
        }
    }

    fn unit(id: u64, lengths: &[u64], scope_first: u64) -> UnitRow {
        let ordinals: Vec<u64> = (0..len_u64(lengths.len())).collect();
        UnitRow {
            unit_id: id,
            positions: enc(&ordinals),
            lengths: enc(lengths),
            scope: enc(&[scope_first]),
        }
    }

    /// Unit 0: "cat"(3) "a"(1) "data"(4). Unit 1: "image" with a zero-length token.
    fn sample() -> (Vec<WordRow>, Vec<UnitRow>) {
        let words = vec![
            word("cat", &[0], &[0], &[1]),
            word("a", &[0], &[1], &[1]),
            word("data", &[0], &[2], &[1]),
            word("image", &[1], &[0], &[1]),
        ];
        let units = vec![unit(0, &[3, 1, 4], 3), unit(1, &[0], 1)];
        (words, units)
    }

    fn check<'a>(r: &'a SearchReport, prefix: &str) -> &'a Check {
        r.checks
            .iter()
            .find(|c| c.name.starts_with(prefix))
            .expect("check exists")
    }

    #[test]
    fn encoder_round_trips_through_the_decoder() {
        let values = [0u64, 28, 565, 70_000];
        assert_eq!(
            decode_terminated_varints(&enc(&values)),
            (values.to_vec(), false)
        );
    }

    #[test]
    fn consistent_sample_passes_every_check() {
        let (words, units) = sample();
        let r = verify(&words, &units);
        assert!(r.checks.iter().all(|c| c.failed == 0), "{:?}", r.checks);
        assert_eq!(
            (r.words, r.occurrences, r.units, r.zero_length_tokens),
            (4, 4, 2, 1)
        );
        assert_eq!(check(&r, "token length").passed, 3);
    }

    #[test]
    fn wrong_word_length_is_reported() {
        let (mut words, units) = sample();
        words[1] = word("abc", &[0], &[1], &[1]);
        let r = verify(&words, &units);
        assert_eq!(check(&r, "token length").failed, 1);
        assert!(check(&r, "token length").example.is_some());
    }

    #[test]
    fn wrong_occurrence_count_is_reported() {
        let (mut words, units) = sample();
        words[0].occurrences += 1;
        let r = verify(&words, &units);
        assert_eq!(check(&r, "PositionalList count").failed, 1);
    }

    #[test]
    fn partition_mismatch_is_reported() {
        let (mut words, units) = sample();
        words[2] = word("data", &[0], &[2], &[2]);
        let r = verify(&words, &units);
        assert_eq!(check(&r, "PositionalListIndex partitions").failed, 1);
    }

    #[test]
    fn unit_without_range_row_is_reported() {
        let (mut words, units) = sample();
        words[3] = word("image", &[5], &[0], &[1]);
        let r = verify(&words, &units);
        assert_eq!(check(&r, "every indexed unit").failed, 1);
    }
}
