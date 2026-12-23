# What’s New on Home

## Evidence from Android 15.9.2

REA decoded the resources of the [analyzed APK](android-reader.md) with Apktool. Evidence ID `ev_34dca5fce8ef2a0cefbee7b6c26f0bd2272128b121b210973ab05c1caf63f229` includes the What’s New navigation and time labels. The actual selection rules below come from tracing the disassembled second DEX in that same APK.

- The home adapter in `org/jw/jwlibrary/mobile/page/L0$h` calls PublicationLibraryItemFinder.n and MediaLibraryItemFinder.j with the selected language IDs.
- `Ha/l.n` calls `org/jw/meps/common/catalog/Catalog.J`. Its helper I filters publication assets by language, null general availability and a catalog date within 45 days. J applies archive, attribute, year and issue rules. The desktop query uses the asset date for ordering, the issue title when present, and a square cover near 270 pixels.
- `Ha/g.j` requests category `ya/a.r`. The table in `org/jw/mediator/data/h` maps that value to LatestAudioVideo. The comparator in `Ha/g$i` orders by descending publication time. The desktop reader joins the category’s language-specific keys to media records and keeps the language-independent key for playback. The feed can include audio and omit newer videos.

## Desktop behavior

Use Home → Refresh to check the publication manifest and media feed. The app streams the publisher’s existing compressed database to temporary storage. It queries the extracted database before replacing the cached copy. It reuses that copy if a refresh fails. An update temporarily needs space for both databases and the download. The media cache is updated after parsing succeeds.

The native reader uses one selected language at a time. Nine language IDs are mapped in `catalog/whats_new.rs`. Unmapped publication languages and failed first downloads use the website listing. If the media catalog cannot be loaded from the network or cache, LatestVideos is a video-only fallback. These fallbacks can differ from Android. Full catalog revisions are downloaded when the manifest changes. Incremental updates are not implemented.

## Verification

Run the following separately in order. The first test fetches the public catalogs, checks English and Dutch covers and resolves media files. The second runs with networking disabled in OpenJWL.

```sh
cargo test --release --locked live_whats_new -- --ignored --nocapture
cargo test --release --locked offline_whats_new -- --ignored
```
