# Develop an OpenJWL extension

Put your files directly in one of these folders. No Rust build or import dialog is required.

| Location | Plugins | Themes |
| --- | --- | --- |
| Native app | `OpenJWL-native/plugins/` | `OpenJWL-native/themes/` |
| Linux profile | `~/.local/share/openjwl/plugins/` | `~/.local/share/openjwl/themes/` |
| Cargo development build | `plugins/` | `themes/` |

The profile uses `$XDG_DATA_HOME/openjwl` when set. Profile definitions take precedence. Give each extension a unique ID. Open **Settings → Extensions → Reload folders** after editing files. Enable any combination of plugins and one theme. Switch the theme off to return to Light. Additional choices appear under an enabled extension. The first choice is the default. OpenJWL remembers selections between launches.

## Build a plugin with buttons

Copy [reading-goal.json](../plugins/reading-goal.json) and [reading-goal.rhai](../plugins/reading-goal.rhai) to matching new filenames. Change the JSON ID and name. The manifest declares a panel location, buttons and settings. The script returns the panel text. Try changing the goal choices or adding a button and handling its name in the script.

```json
{"kind":"plugin","id":"reading-goal","name":"Reading goal","hook":"home","script":"@file","buttons":["Add chapter","Reset"],"settings":[{"id":"goal","label":"Chapter goal","choices":["5","10","20"]}]}
```

```rhai
let count = if state == "" { 0 } else { parse_int(state) };
if action == "Add chapter" { count += 1; }
if action == "Reset" { count = 0; }
state = count.to_string();
`Reading goal · ${count} / ${settings.goal} chapters`
```

`script` can contain Rhai code directly. With `@file`, keep the matching .rhai file beside the JSON, up to 6 KiB. Scripts receive the local `date`, `language`, a map of string `settings`, and their own string `state`. During rendering, `action` is empty. When a button is pressed, `action` holds its label and changes to `state` persist. Use up to six buttons and twelve settings with up to twelve choices each.

| Hook | Additional variables |
| --- | --- |
| home | playlists, marks (counts) |
| chapter | book, chapter, verses (count) |
| article | title, questions, answered, words (approximate count) |

See [Study progress](../plugins/study-progress.rhai) for a panel that uses answer counts. Scripts have limited execution and memory budgets and no host file or network API. Install scripts only from sources you trust.

## Simple captions and themes

Save either example below as a UTF-8 JSON file in its folder. No build is needed. Use a unique ID of up to 48 lowercase ASCII letters, numbers and hyphens. Names can use up to 64 bytes. OpenJWL accepts files up to 8 KiB. It keeps installed copies in the user data directory, normally `~/.local/share/openjwl/plugins/` and `~/.local/share/openjwl/themes/`. Existing IDs are protected from overwrites.

```json
{"kind":"plugin","id":"my-reading","name":"Reading summary","caption":"{book} {chapter} · {verse-count}"}
```

Chapter captions accept up to 200 bytes. Use `{book}`, `{chapter}`, `{verse-count}` and `{chapter-progress}`. Counts use the current edition. OpenJWL skips captions that need unavailable counts. Captions are data only. They cannot run scripts, access files or call the network.

```json
{"kind":"theme","id":"pine","name":"Pine","primary":"#20603C"}
```

Choose a dark six-digit RGB color for good contrast with white. Theme accents apply to the top toolbar, chapter heading and Iced primary controls. The sidebar, white background and verse text retain their styles.

Copy [Forest](../themes/forest.json) to customize the settings. The supported theme option IDs are `primary` for accents, `ink` for article text and `font` for Serif or Sans. Colors use #RRGGBB.
