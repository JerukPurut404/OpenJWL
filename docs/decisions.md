# 0001: UI toolkit and license

Status: accepted

- UI toolkit: Slint.
- Slint license: the GPL-3.0 option. Our license is GPL-3.0-only.
- Consequences:
  - Distributed builds, including the Android APK, must remain GPL-3.0 with
    source available. This repository satisfies that.
  - Verify the license expression Slint declares with `cargo metadata` before
    adding the dependency in M2, and confirm that the GPL-3.0-only branch is
    the one we use.
  - Re-check the attribution requirements against the current Slint license
    text if the license choice ever changes. The Royalty-Free option carries
    different obligations.
    
# 0002: Enable online downloads

Status: accepted (scope change)

## Context

The original prompt forbade network access in M1-M4. The project owner has
since asked that OpenJWL be able to download content (Bible, magazines,
meeting workbooks) directly from the app.

## Decision

- Add a new crate `openjwl-online` for any network I/O.
- Network access is always explicit user action. No background fetch, no
  auto-update on launch. A visible "Download" button or `openjwl download`
  invocation only.
- Downloads never alter the user's library silently. Each archive is
  checksummed and only marked "downloaded" after the archive verifies.
  The pattern (register checksum only after full success) matches what
  JW-LibriX does and prevents partial downloads being marked complete.

## Sources (documented by JW-LibriX project)

- The JWPUB URL comes from:
  https://b.jw-cdn.org/apis/pub-media/GETPUBMEDIALINKS
    ?issue=<issueTagNumber>&output=json
    &pub=<keySymbol>&fileformat=jwpub&alllangs=0&langwritten=<lang>
- Response path: `files.<lang>.JWPUB[0].file.url`
- All three of issue / pub / langwritten must match the catalog entry, or
  the API omits the JWPUB file.

## Legal and ToS caveat

- b.jw-cdn.org is an endpoint the official JW Library app uses. Using it
  from an independent client is the user's decision; OpenJWL will not
  silently use it on their behalf, and will not run any batch enumeration.
- `wol.jw.org` chapter-text scraping used by JW-LibriX is *not* part of
  this ADR. If we add it, it will be behind the same explicit-user-action
  gate, and documented separately.

## Consequences

- M2 will grow a download flow.
- The library catalog gains `download_state` and `server_checksum` fields,
  which the reader can compare against fetched metadata later.
- Every network error path is user-visible and cancellable.
- CI gains zero network tests. We mock the HTTP layer at the trait
  boundary.
  
# 0003: Content read strategy

Status: accepted

## Context

`Document.Content` (and `Extract.Content`, `Footnote.Content`,
`Multimedia.CaptionContent`) are blobs that appear encryption-grade random
in real samples. The community project JW-LibriX does not decrypt them.
It reconstructs readable content from the search index tables, which are
not encrypted.

## Decision

We will not attempt decryption in M1-M4. The reader uses search-index
reconstruction to recover text. Any future decryption work is a separate
proposal and would require a legal review.

## Consequences

- Format fidelity is reduced (formatting, inline markup, hyperlinks are
  not preserved by reconstruction unless we infer them from the
  referenced tables: `Footnote`, `BibleCitation`, `DocumentHyperlink` —
  these give us position metadata we can attach after reconstruction).
- Structure (paragraph breaks) depends on `TextUnit` grouping or the
  `SearchTextRangeDocument.ScopeParagraphData` blob — to be verified
  against real data.
- `DocumentParagraph.BeginPosition/EndPosition` may not be usable as
  offsets into a plaintext buffer if we never decrypt `Document.Content`.
  Semantics to be verified.

## Open questions (tracked in `jwpub-observations.md`)

- Exact search-index blob decode format.
- Whether TextUnit groups paragraphs or documents.
- Whether scope-of-reconstruction is per-document or per-paragraph.

# 0004: Reader text source

Status: proposed, decision pending (project owner)

## Options
- A. Fetch chapter HTML from wol.jw.org per document, on explicit user action,
  cached locally, rate-limited. Requires a documented terms-of-use review.
- B. Decrypt Document.Content. Excluded by ADR 0003 pending legal review.
- C. Search-only at first. Reader shows a labelled degraded view built from
  the search index.

## Consequences
- A gives paragraph-accurate text but depends on a third-party site.
- C keeps the project inside the original brief but is not feature parity.

## Decision
(pending)

- An external implementation claims a per-document key derivation from
  `Publication` metadata. Not verified. No test or code may run against any
  publication until ADR 0003 is revised after legal review.
