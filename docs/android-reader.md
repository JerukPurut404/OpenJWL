# JW Library 15.9.2 for Android — static analysis

Source: local jwlb_E.apk, SHA-256 `7708a107b0f444ee2bb9e10fd21067a615fd5a3792e7bdbd5a34529d21417515`.

REA 7.1.0 decoded the manifest through Apktool 2.12.1 (evidence `ev_b737920ca60176bd3778a7d75c0e172923b5dcabf436c3cc41bae6df8b26baca`). Package org.jw.jwlibrary.mobile, version code 973199, minimum Android API 26, target 36. I used Apktool disassembly for both DEX files because the REA JADX provider was unavailable. The SQL observations come from the packaged schema and read-only queries on the bundled catalog.

## How a chapter reaches the screen

1. **Find a publication.** The APK ships a SQLite index in assets/catalog.db. Publication has 4,625 rows with language, symbol and title fields. PublicationAsset has 4,625 rows with sizes, format and version information. AvailableBibleBook maps books to publications (15,857 rows). PublicationDocument maps 137,887 document entries. These are index rows, not a count of downloaded books.
2. **Update the index.** In classes2.dex, cb/k opens the catalog asset and references manifest.json, installed revisions, delta revisions and catalog.db.zip. This supports a bundled starting catalog with incremental updates. The exact fallback and retry rules remain unverified.
3. **Render the reading pane.** assets/webapp/primary.html loads PrimaryPane.bundle.js. In org/jw/jwlibrary/mobile/webapp, k0 constructs the setPrimaryContent action and d0 sets the primary ordinal. Content and reading position can be sent separately.
4. **Show verse details.** StudyContentWebApp loads study.html, which loads StudyPane.bundle.js. Its Android methods generate actions for verse scrolling, verse extracts, supplementary content, note markers and user marks. Font size, appearance, localization and right-to-left layout also have separate actions. This explains how one reader can support a separate study pane.
5. **Edit notes.** NoteEditorActivity is a separate Android activity. NoteEditorWebView requests persistence through triggerPersistNoteEditorContentEvent. The packaged Schema.sql connects Note to Location and optionally UserMark. BlockRange describes parts of a mark. Bookmark links a reading location to a publication and slot. The schema supports book/chapter and document locations. Bb/g$c names migrations v2 through v16. The exact transaction sequence was not traced.

## Other features

The manifest declares an import dialog and service, download service, image viewer, audio service, standard and picture-in-picture players, settings and a pronunciation guide tutorial. PlaylistItemLocationMap and PlaylistItemIndependentMediaMap link playlists to publication locations and separate media. Marker tables refer to verses and paragraphs. These declarations establish intended capabilities, not successful playback or import.

## Implications for OpenJWL

Keep the native Iced reader. The chapter plugin example reads the existing Passage while the theme controls presentation. A useful next step is a separate study panel driven by the current reference. Keep catalog updates independent of user annotations and test opening a cached publication after a failed refresh.

This investigation did not execute the APK, replay API traffic, or verify live server behavior. Class names such as k0 are specific to this build. No Android code or bundled publication assets are required by the desktop examples.

## Native reader and Personal Study

The second REA resource pass produced evidence `ev_aa9492e6964e853846b3ca16519bb93f012b235875430f6ed3be86f1720b8934`. Apktool decoded the following layouts from the same APK. The resource names describe the Android implementation. OpenJWL uses its own Rust widgets and local data.

| Android layout or control | OpenJWL interaction |
|---|---|
| reading_container_page_regular, reading_container_page_compact | Side-by-side reading and study areas at 820 logical pixels and above. Smaller windows show study content over the page. The breakpoint is a desktop choice. |
| primary_content_pager, view_pager_previous_button, view_pager_next_button | Edge arrows and keyboard Left / Right step through articles, supplements or chapters. The Bible follows the available books across chapter boundaries. |
| dialog_text_size_settings | Choose Aa and drag the slider. The 14–32 px preference is shared across publications. Bible chapter headings stay bold at 36 px. |
| study_pane_toggle, fragment_secondary_content | Open the floating diamond for article scripture links and saved annotations. Follow a verse to see available references, notes and parallel translations. Use the pane back arrow to retrace references. |
| row_toc, media_gallery_page | The contents list shows the last opened section and available preview images. Click an illustration in the article to zoom or pan. Escape closes the viewer. |
| personal_study_page, notes_and_tags_page, note_body, note_footer | Personal Study includes notes, tag filters and links to playlists. Select Add a note for an independent note. Click a paragraph or right-click a verse to annotate it. Enter a title and multiline text, choose a color and tags, then save. Cancel discards the open edit. |

### Coverage and limits

OpenJWL reads document markup into native styled paragraphs, Scripture links and editable answer fields. The APK’s PrimaryPane uses textarea IDs as text tags. The desktop pairs the tag with the publication, issue and document in Location and InputField. The Dutch October 2026 study article at index 3 has 19 fields. The reader maps selected publication classes to Iced styles and uses system fonts. Android print replicas, animated swipe paging, cross-paragraph selection, and full publisher typography are not implemented. Drag across words in one paragraph or verse, then choose a color to save immediately. Click a paragraph or right-click a verse for the entire passage. Erase clears color in the selection. The × button dismisses the palette. OpenJWL records UTF-8 byte ranges relative to the passage text, excluding any generated paragraph number. Reflow leaves offsets unchanged. The publication path and section identify the location, so moving a file or replacing it with a revised edition can affect the match. Each location has one annotation record shared by its note, bookmark and highlight. Deleting a note or bookmark preserves highlights. Highlight-only entries stay out of Personal Study. The local JSON storage retains old records and uses optional fields for standalone notes and titles.

The native layout test renders the actual Iced view without a display. Supply local publication paths. OPENJWL_BOOK is optional. Set OPENJWL_PREVIEWS to an existing empty directory to retain PNGs. The independent storage test requires a fresh temporary data home.

```sh
OPENJWL_BIBLE=/path/to/nwt_E.jwpub OPENJWL_MAGAZINE=/path/to/magazine.jwpub OPENJWL_BOOK=/path/to/book.jwpub cargo test --release --workspace --locked reader_layouts -- --ignored
XDG_DATA_HOME=$(mktemp -d) cargo test --release --workspace --locked study_round_trip -- --ignored
```

## Media playback

The REA resource pass for 15.9.2 and Apktool layouts show an ExoPlayer StyledPlayerView with a dedicated surface in video_player_control.xml. full_size_media_controls_layout.xml specifies time, volume, transport and settings controls. media_settings_menu.xml lists playback speeds, quality, subtitles, repeat, shuffle, trimming, sharing and casting. The coaching strings specify 5-second backward and 15-second forward gestures.

OpenJWL uses a native libmpv worker with an X11 child surface. Iced polls playback state every 150 ms while the decoder presents frames independently. The 5-second fullscreen timeout and skip intervals follow the APK. Desktop Mini uses an always-on-top main window. Casting and independent Android picture-in-picture are outside the current implementation.

To check a local recording, set OPENJWL_TEST_MEDIA to a file longer than 12 seconds and run `cargo test --release --locked -p openjwl-desktop player::engine -- --ignored --nocapture`. Set OPENJWL_TEST_DISPLAY=1 for the embedded X11 test. For a public video URL run only the playback_session test. Diagnostic playback is muted.

## Daily text, library and study overview

The decoded Android layouts in version 15.9.2 separate the Personal Study overview (`personal_study_page.xml`) from `notes_and_tags_page.xml` and `tag_details_page.xml`. The overview includes a wrapping tag area, note previews and playlists with separate creation actions. The strings include “Untagged” and “New Note in This Tag”. OpenJWL uses three recent previews and a searchable list with a selected tag. Notes and playlists stay in the local study store.

The Android mediator mapping in `org/jw/mediator/data/h` distinguishes Audio, ConvReleases and LatestAudioVideo. OpenJWL preserves the catalog's audio track order and sorts convention days by key. Dutch Guidelines use publication type 17. Daily entries use the translated heading and DocumentId from DatedText. The source article is resolved through PublicationDocument, then by the article's MEPS ID within its issue. If a printed citation lacks an article ID, the issue opens at its contents.

## Playlist and backup exchange

The local APK was inspected statically. REA decoded Android resource evidence `ev_aa9492e6964e853846b3ca16519bb93f012b235875430f6ed3be86f1720b8934`. Apktool exposed the backup and playlist dispatch in `M8/j` and the playlist suffix in `sb/m$a`. Layouts include create_playlist_view, playlist_view_info_section, playlist_item_card, import_playlist_file_layout and layout_restore_backup_confirmation. They show a named-list creation form, file import, play-all and shuffle controls, media cards, and source details before restore.

The supplied files contain a version 1 manifest, a schema 16 SQLite database, and media members. Type 1 represents one playlist. Type 0 represents a backup. The database and media hashes match SHA-256. Tag type 2 groups playlist items in TagMap.Position order. PlaylistItemIndependentMediaMap points to embedded media. Type 1 tags associate notes via TagMap. The schema file in the desktop source contains only database definitions and fixed initialization records.

OpenJWL stages files privately, checks hashes and shows a preview. Confirming a restore adds notes, tags, study answers and attached playlists. Existing lists keep their names and incoming collisions get numeric suffixes. The original Android file remains untouched. Android notes become standalone personal notes. Android highlight ranges, bookmarks, playlist markers, per-item end actions and remote-only references are outside the current importer. OpenJWL adds local mark metadata to its backups for its own reader. Android interoperability of exported files still needs an on-device test.

Exports contain readable personal data. Keep them private. Use a new filename and retain the original Android backup. The current reader limits the database to 64 MiB and embedded track data to 8 GiB. FFprobe supplies durations for newly added audio and video during export.

## Bible chapter presentation

REA 7.1.0 decoded the local APK resources (evidence `ev_82d6928d766a7378e2c8925e039de64c6cf3e6d85fb30622a60bff19851a394f`). The default labels include Chapters and Parallel Translations. The stylesheet embedded in `assets/webapp/PrimaryPane.bundle.js` uses WTClearText with a serif fallback for Roman-script verse bodies, bold blue (#4a6da7) verse numbers, zero paragraph margins and smaller centered headings. This is static evidence. No Android runtime screenshots were captured.

OpenJWL uses the system serif face and groups verses by BeginParagraphOrdinal in the selected JWPUB. It keeps original verse strings and highlight offsets intact. A paragraph break within a single verse is not reconstructed. The blue * and ⁺ summarize study links at the end of each verse. The desktop heading keeps the book and chapter together at 36 px.
