# OpenJWL

OpenJWL is an independent, native Linux build of JW library. It lets you read a Bible chapter offline, follow references from the Daily Text, prepare for meetings, keep personal notes, and play audio and video. The desktop app uses Rust, Iced, and software rendering. A separate command-line tool inspects and reads local files.

**Development status · 0.1.0 · 23 December 2026**  
The Linux desktop app builds and runs locally. The main reading and study workflows are implemented. Offline restart testing, memory measurements, and compatibility across editions remain open release checks. The repository contains source code and examples. Bring your own publications or download available editions through the app.

[Build and run](#build-and-run-on-linux) · [Progress](#project-progress) · [Reader guide](#reader-guide) · [Data and backups](#data-and-backups) · [Development](#development)

## Build and run on Linux

Use Rust 1.90 or newer with Cargo, a C compiler and linker, and the libmpv runtime. Cargo builds the bundled SQLite library. The first build needs access to the Rust dependency registry unless the dependencies are already cached.

On Ubuntu systems that provide `libmpv2`, install the native dependencies with the following command. FFmpeg supplies `ffprobe` for playlist exports.

```sh
sudo apt install build-essential pkg-config libmpv2 ffmpeg ca-certificates xdg-desktop-portal
```

From the project root, build the locked workspace and launch the reader.

```sh
cargo build --release --workspace --locked
./target/release/openjwl-desktop
```

To open a local publication directly, pass its path as the first argument.

```sh
./target/release/openjwl-desktop "/path/to/book.jwpub"
```

If you already have the local distribution folder, run `./OpenJWL-native/openjwl-desktop`. A fresh clone uses the build commands above. To refresh both executables in a local distribution, close running copies first and run the following commands.

```sh
mkdir -p OpenJWL-native
install -m 755 target/release/openjwl-desktop target/release/openjwl OpenJWL-native/
```

### First session

1. Open **Bible** in the left sidebar. With no installed Bible, the language picker opens automatically. Choose a language and, if prompted, a translation. A cloud marks a download. If you dismiss the picker, use **Choose Bible language** to reopen it.
2. Select a book and chapter. Open **Study Content** or select a verse to see available references and notes.
3. For an existing JWPUB, use **Ctrl+O**, drag the file into the window, or pass its path at launch. Leave externally opened files in place so saved locations continue to work.
4. To prepare for offline reading, download the required publications and recordings, open them once, then enable **Offline mode** in Settings. Check that the passages you need reopen before disconnecting.

## Project progress

| Area | Working today | Remaining work |
| --- | --- | --- |
| Desktop | White interface, expandable left navigation, responsive reader, settings and study panels | Exercise more desktop environments and narrow layouts |
| Bible | Language and translation picker, chapter navigation, verse search, bookmarks, study pane and chapter audio | Verify more partial editions, different verse numbering and older schemas |
| Publications | Styled paragraphs, headings, illustrations, study questions, saved answers, references and linked media | Improve complex tables, footnotes, interactive exercises and publication-specific styling |
| Home and Meetings | Daily Text, history, favorites, Teaching Toolbox, What’s New and weekly assignments | Check more languages, schedule changes and catalog refresh failures |
| Media | Streaming, local downloads, playback controls, playlists and offline audio | Verify more codecs, caption sources and Wayland configurations |
| Personal Study | Notes, tags, bookmarks, highlights, backup merging and playlist exchange | Test round trips with more external backup versions and media combinations |
| Extensions | Folder-based plugins, themes, optional settings and bundled examples | Expand examples as new reader hooks become available |

### Milestones and next checks

**1. Reliable offline reading on Linux — in verification.** The desktop build, chapter navigation and local study storage are implemented. The [release checklist](docs/milestone-1.md) tracks the remaining restart, heading, navigation and repeated long-chapter memory checks.

**2. Reliable catalog updates — in progress.** OpenJWL caches publication and media listings and can check managed downloads for updates. The next acceptance test is to interrupt a refresh, reopen the previous catalog offline, retry the refresh and confirm that installed publications still open.

**3. Translation and study compatibility — ongoing.** The reader now supports editions that store text only in Bible verse tables. A live test switched from the English New World Translation to the King James Version at Matthew 24, preserved the shared app language and found both editions offline. Next, repeat this workflow with partial Bibles, non-Latin scripts and user-supplied backups.

The latest standard verification passed formatting, the locked release build and 56 tests. Network, media and publication-dependent checks run separately. See [Testing](#testing) for instructions.

## Reader guide

### Home and Daily Text

The menu above Home expands the navigation labels. Use **Refresh** to check for new content and **History** to resume a publication. Removing a history entry also forgets its reading position. Clearing history leaves downloads, notes and favorites in place.

Select the language beside Teaching Toolbox or What’s New to change the shared content language. Daily Text and Library use that selection. Bible edition changes are independent.

Select the date or verse to open Daily Text. Use the left and right arrows to change days. The reader offers Language, History, Share link and Text settings. The annual edition is cached locally. An uncached year requires a connection or a local edition.

A Watchtower citation opens the available article preview. Select its banner and **Download and open** to install the publication and jump to the cited article. An issue without a specific article identifier opens its contents. Full annotations and answer fields require the installed publication.

### Bible and Study Content

- **Language** lists available Bible editions and local copies. Selecting a language with a single edition opens or downloads it immediately. With several editions, select the title you want. OpenJWL tries to keep your current passage when switching.
- **Search** groups results into Top Verses, All Verses and Articles. Top Verses uses the Christian Greek Scriptures and available ranking data. Articles includes introductions, outlines and appendices.
- **Headphones** appears in an open chapter. Choose **Play audio** or **Download audio**. Saved recordings play locally. Recordings use the NWT audio catalog in the Bible’s language, so the wording can differ from another selected translation.
- **Study Content** shows available notes, footnotes, marginal references and parallel translations. It appears beside the reader on wide screens and overlays it on compact screens. Select a reference to follow it and use Back to return.
- Select the chapter heading to change chapters. Use **Show full chapter** to reveal verses before a selected passage. The sidebar Bible button returns to the book list.

### Library and Meetings

Open the library through **Media**. Its tabs cover Publications, Video, Audio, Downloaded and Pending Updates. The expanded navigation menu includes refresh, local import and publication-code download. A dated issue uses a code such as `w-202610`.

Open an item’s menu to see its available actions. **Remove download** asks for confirmation before deleting a managed file. Notes and answers remain. A playlist that points to the removed file needs the media again. Updates apply to managed publications. Application updates are manual.

In **Meetings**, use the arrows to change weeks or select the date range to return to the current week. Missing publications require an explicit download. Assignments from the same issue reuse it. If an assignment cannot be matched to a section, the reader opens the contents. Cached schedules and downloaded publications can be used offline.

### Highlights, notes and answers

Click a paragraph, right-click a verse or drag across words to open the highlight palette. Choosing a color saves the highlight immediately. Select it again to recolor or erase it. A full-paragraph highlight replaces individual ranges in that paragraph.

Highlights stay in the reader. Choose **Note** to add a separate personal note or bookmark. **Personal Study** organizes notes, tags, bookmarks and playlists. Type study answers in the boxes below supported questions. OpenJWL stores annotations locally and leaves the original JWPUB unchanged.

### Audio and video

The Linux player uses libmpv. X11 supports embedded playback. On native Wayland, video may open in a separate window. **Mini** keeps audio playing while you browse. Restore returns to video. In fullscreen, move the pointer to the bottom edge to reveal controls.

### Second screen

On a Linux X11 desktop with extended displays, turn on **Home → Settings → Presentation → Second screen**. The switch is off by default and OpenJWL remembers it across restarts. The app looks for a separate monitor every second. If there are several, it uses the first non-overlapping monitor away from the center of the main window. Mirrored displays cannot provide a separate audience view.

The audience sees the verse and reference centered in white on black, without a year or heading. OpenJWL reads the year text from the local daily edition. Open a reader picture or play video to replace the slide. Closing the picture or finishing playback restores the slide. Audio-only playback leaves the slide visible. Playback controls, notes and navigation stay on the main screen. Mini lets you continue reading while the audience watches. Disconnecting the monitor or switching the feature off returns video to the desktop player.

For offline use, open the current year's Daily Text in your chosen language beforehand. If the title page is unavailable, the 2026 fallback is Dutch for Dutch and English otherwise. In other years the slide stays black until the corresponding edition is available. The presentation window requires a 24-bit X11 desktop with RandR monitor support. Native Wayland and Android do not support this output.

| Control | Action |
| --- | --- |
| Space | Play or pause |
| Left / Right during playback | Back 5 seconds / forward 15 seconds |
| M / F | Toggle mute / fullscreen |
| Escape | Close the active overlay or step back |
| Player settings | Speed, available quality, captions, chapters, repeat and shuffle |

Create a playlist in Personal Study and add local files or recordings from Media. **Set start** and **Set end** save a playback range for a playlist item. Reset clears that range. Removing an item leaves the original media file intact.

## Data and backups

| Linux location | Contents |
| --- | --- |
| `~/.local/share/openjwl/study.json` | Study data, saved answers, library registrations and playlist settings |
| `~/.local/share/openjwl/publications/` | Managed JWPUB downloads |
| `~/.local/share/openjwl/media/` | Default media downloads |
| `~/.local/share/openjwl/catalog/` | Cached listings, metadata and artwork |
| `~/.config/openjwl/library.json` | Reader preferences, favorites, history and reading positions |

The app respects `XDG_DATA_HOME` and `XDG_CONFIG_HOME`. Changing the media folder affects future downloads. For a full local backup, close OpenJWL and copy both profile folders plus external publications and custom media folders. Study files and exports contain readable personal data. There is no cloud synchronization.

Use the cloud buttons in the **Personal Study** toolbar to create or restore a `.jwlibrary` backup. Import and export individual playlists as `.jwlplaylist` files. Choose a new filename for exports. Review the restore preview before merging. Keep the original backup until you have checked the imported content.

The current exchange code supports a subset of schema 16. External notes can become standalone notes. External highlight ranges, bookmarks, playlist markers, per-item end actions and remote-only references have limited or missing import support. See [backup and playlist coverage](docs/android-reader.md#playlist-and-backup-exchange).

### Offline behavior and resource use

- Offline mode blocks new network requests. Transfers already running can finish. Cellular detection uses NetworkManager and may miss tethered Wi-Fi.
- The language picker renders a window of nearby rows. The reader shares a 24 MiB resized-image budget across the active article. Decoding, rendering and playback require additional memory.
- The reader uses temporary disk space for the inner publication archive and read-only SQLite database. Leave room for extraction. The publication catalog can use several hundred megabytes on disk.
- Managed downloads are checksum-verified. Current limits include 512 MiB per download, 8 MiB per document body, 12 MiB per encoded picture and 20,000 document sections.
- Online availability depends on the publisher’s catalogs, language coverage and website structure. See [What’s New selection and fallback rules](docs/whats-new.md).

## Development

| Path | Responsibility |
| --- | --- |
| [app/openjwl-desktop](app/openjwl-desktop/) | Iced interface, navigation, downloads, playback, local storage and study tools |
| [crates/openjwl-jwpub](crates/openjwl-jwpub/) | Publication containers, SQLite access, document and Bible reading, resource limits |
| [app/openjwl-cli](app/openjwl-cli/) | Command-line reading and inspection |
| [plugins](plugins/) and [themes](themes/) | Example manifests, Rhai scripts and theme definitions |
| [docs](docs/) | Milestones, format observations and historical research |

### Plugins and themes

For development, put definitions in `plugins/` or `themes/` in the project root. For a local distribution, place them beside the executable in folders with the same names. Profile extensions under `~/.local/share/openjwl/` take precedence.

Open **Home → Settings → Extensions → Reload folders**. Enable individual plugins or select one theme. Turning the theme off restores the default light appearance. Start with the [Reading Goal plugin](plugins/reading-goal.json), its [Rhai script](plugins/reading-goal.rhai) or the [Forest theme](themes/forest.json). The [extension guide](docs/extensions.md) explains settings, hooks and examples.

### Command-line tools

After building the workspace, run these commands against your own publication.

```sh
./target/release/openjwl help
./target/release/openjwl read book.jwpub
./target/release/openjwl read book.jwpub 6
./target/release/openjwl inspect book.jwpub
./target/release/openjwl audit-v2 book.jwpub
```

### Testing

Run these checks from the workspace root after each change.

```sh
cargo fmt --all -- --check
cargo test --release --workspace --locked
cargo build --release --workspace --locked
```

For a UI change, launch the release executable and review the affected screen at compact and desktop widths. The example below runs the empty Bible picker preview with an isolated Linux profile. It requires desktop fonts and no publication download.

```sh
profile=$(mktemp -d)
XDG_DATA_HOME="$profile/data" XDG_CONFIG_HOME="$profile/config" \
OPENJWL_PREVIEWS="$profile" cargo test --release --locked \
  -p openjwl-desktop empty_bible_picker -- --ignored --test-threads=1
```

Other optional tests require specific local files, network access or a media environment. Read the test’s prerequisites before running it. Use a fresh temporary profile for each test that writes study data. The [project instructions](AGENTS.md) describe the development workflow.

### Repository policy

Keep `Cargo.lock` with the workspace sources. Git ignores compiled outputs, the local distribution folder, Android packages and signing material, private API captures, publications, playlists and personal backups. Build from source locally. Do not commit credentials or personal study data.

## License and acknowledgments

OpenJWL is licensed under [GPL-3.0-only](LICENSE). The MIT-licensed meeting-schedules-parser JWPUB parser informed the publication format work. OpenJWL is independent of Watch Tower Bible and Tract Society of Pennsylvania and the developers of JW Library. Publication content belongs to its respective rights holders.
