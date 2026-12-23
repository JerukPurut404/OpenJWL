# JWPUB observations

Facts about `g_E_202611.jwpub` (Awake!, 2026, English, MEPS language 0),
checked by hand with the commands listed. Nothing here is decrypted.

## Verified

| Fact | Evidence (command) |
|---|---|
| Outer ZIP has 2 entries: `manifest.json`, `contents` | `unzip -l g_E_202611.jwpub` |
| `contents` SHA-256 = `manifest.hash` (`802a09fd…`) | `sha256sum /tmp/jw/outer/contents` |
| `contents` expanded size = `manifest.expandedSize` (3,520,214) | `unzip -l /tmp/jw/outer/contents \| tail -1` (36 files) |
| `.db` SHA-1 = `manifest.publication.hash` (`6f761574…`) | `sha1sum /tmp/jw/inner/g_E_202611.db` |
| `contents` holds the `.db` and 35 JPEGs | `unzip -l /tmp/jw/outer/contents` |
| `Publication` columns include `Symbol`, not `KeySymbol` | `sqlite3 … ".schema Publication"` |
| `Publication` row: `Symbol` g26, `Year` 2026, `IssueTagNumber` 20261100, `MepsLanguageIndex` 0 | `sqlite3 … "SELECT * FROM Publication;"` |
| `DocumentParagraph` has 154 rows over 9 documents | row count, `inspect` |
| 25 of 154 paragraph rows have NULL `BeginPosition`/`EndPosition` | `SELECT … WHERE BeginPosition IS NULL` pattern, read from the LAG query output |
| Paragraph ranges do not tile a document: no document starts at 0 or ends at `ContentLength` | `SELECT d.DocumentId, d.ContentLength, MIN(p.BeginPosition), MAX(p.EndPosition) … GROUP BY` |
| `ParagraphIndex` order is not byte-position order (e.g. doc 4 paragraphs 28, 30, 31 sit inside a gap) | LAG query output |
| Gaps of exactly 2 bytes between consecutive paragraphs are common (33 cases) | LAG query output |
| No negative gaps between consecutive paragraphs | LAG query output |
| Search index: `TextUnitIndices` deltas cumulate to a unit index; 801 words; 3,480 occurrences | earlier `audit-v2` run |
| Search index: `PositionalList` values are token ordinals within a unit (permutation per unit) | earlier `audit-v2` V8 |
| Search index: nonzero token lengths match the `Word` string's character count (3,297 of 3,297) | earlier `audit-v2` V9 (length only, not identity) |

## Not established

- Whether paragraph byte ranges index decoded HTML (needs decoded text).
- What the 2-byte gap is, and what gaps of 10, 13, 33, 41 are.
- Whether a document's content has markup outside all paragraph ranges
  (doc 8 has 486 uncovered bytes at the end).
- Zero-length search tokens (`image`, `label`, `cvr`, `cnt_NN`, `lsr`, `lss`,
  `pnr`, `pns`, `sqr`, `sqs`).
- Word identity and casing (the `Word` table is case-folded).

## Retired

- The earlier "38 entries" count for the outer ZIP. It has 2.
- Paragraph-reset reconstruction (V12): fewer resets than paragraphs in every unit.
- ABS, CUM, V5, V6, V10 (16-bit wrap): tested the wrong model or were falsified.
- H7 (`sum(TextLengths) == ContentLength`): tested with the wrong decoder; not decided.

## External claims (not verified, not implemented)

Other open-source projects describe how `Document.Content` and similar
columns are encoded: a key is derived from `Publication` metadata, and the
content is compressed and encrypted. We have not reproduced or tested this.
Nothing here is implemented in OpenJWL. Decryption is excluded by ADR 0003
until the ADR is revised.

## Open questions

- Paragraph offsets vs decoded HTML (ADR 0003).
- Zero-length tokens and their package (media placeholders?).
- `BibleVerse.AdjustmentInfo` meaning (not needed for M2).

Verified by OpenJWL (S1, audit-v2, after search_model replacement):
- Terminated-varint reading (bit 7 set = last byte of a value) holds for all
  801 word blobs (TextUnitIndices, PositionalList, PositionalListIndex) and for
  TextPositions and TextLengths in all 9 units (810 of 810 streams).
- ScopeParagraphData: first varint is terminated and equals the token count in
  9 of 9 units. In 8 of 9 units the blob ends in bytes with bit 7 clear; unit 6
  is the only one that ends cleanly. Layout beyond the first value: not
  established.
- Word-level count and partition checks: 801 of 801. Unit occurrences equal
  token count: 9 of 9. Unit ordinals form a permutation of 0..tokens: 9 of 9.
  Token length equals word length: 3297 of 3297 non-zero tokens. 183
  zero-length tokens are not checked. 3297 + 183 = 3480.
- cargo clippy --workspace --all-targets -- -D warnings: clean.
- cargo test -p openjwl-jwpub: 23 unit and 6 integration tests pass.
- cargo +nightly miri test -p openjwl-jwpub --lib: 23 of 23 pass.
- cargo tree -i aes / cbc / sha2: not in the dependency graph.
  cargo tree -i flate2: reached only through zip.

Open:
- ScopeParagraphData layout beyond the first value.
- Zero-length tokens: meaning unknown; separator model not established.