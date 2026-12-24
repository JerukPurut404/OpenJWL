# JW Library for Windows 15.10.9.0

## What the Windows package establishes

The supplied `jwlb_E/JWLibrary_15.10.9.0_x64_arm64.msixbundle` contains x64 and ARM64 applications and four scale packages. REA 7.1.0 inventoried the bundle with SHA-256 `88db44d82d0897844a30c49f643dcc06d508b1a08a1eee4801337af5a40a2f79`. I inspected the x64 member. REA's JavaScript worker returned incomplete results, so I verified the findings below directly in the packaged HTML, JavaScript and embedded CSS. The Windows application was never installed or run. These are static defaults. Theme variables, language overrides and the Windows host can change the final appearance.

Under `Shipped/System/www/webapp/`, primary.html loads PrimaryPane.bundle.js, study.html loads StudyPane.bundle.js and noteEditor.html loads NoteEditor.bundle.js. This agrees with the separate reader and study surfaces in the [Android observations](android-reader.md). No Windows code, fonts or artwork are needed to use these notes.

## Native implementation

The desktop reader now resolves all 252 hexadecimal text colors and the additional CSS keyword `silver` for gray-200. See [the palette](../app/openjwl-desktop/src/reader_colors.rs). It resolves desktop overrides using the available pane width, handles fractional rules after pictures, and renders native section icons outside selectable text. It uses Noto Sans and Noto Serif where available. Checkbox and radio inputs with matching label IDs use local answer storage. The Windows host’s handling of these saved choices remains unverified.

## Reader discrepancies at inspection

I compared the fallback hexadecimal values for `du-color--*` in both pane bundles. All 252 distinct names and values matched across the two panes. Nine explicit entries in [OpenJWL's parser](../app/openjwl-desktop/src/formatted.rs) differ from Windows at the time of this inspection. The table excludes generic prefix fallbacks, which can collapse multiple shades into one.

| Token | OpenJWL at inspection | Windows light fallback |
|---|---|---|
| warmGray-50 | #F7F6F4 | #F0EEEA |
| gray-800 | #333333 | #3C3C3C |
| coral-800 | #873C23 | #7E2B05 |
| cyan-600 | #147E95 | #2F8AC9 |
| cyan-900 | #124452 | #003D59 |
| indigo-600 | #49588C | #3F3C6D |
| gold-600 | #B58326 | #D68F00 |
| amber-500 | #C98A24 | #C48430 |
| yellow-600 | #B18A17 | #CCA500 |

The downloaded Dutch meeting workbook and Watchtower issues use these colors across headings, backgrounds and borders. Check each role separately. The workbook's teal-700, gold-700 and maroon-600 headings already match.

### Lines, spacing and type

- The desktop-only margin and padding rules start at 760 CSS pixels. OpenJWL currently applies those overrides during parsing at every width. Keep both values and resolve them at layout time. Test 759 and 760 pixels and repeat with Study Content open. The effective WebView width relative to the Windows frame needs runtime verification.
- Standard spacing steps are 4 px. For example, top margin 8 means 32 px. Border widths use pixels directly, including 10 px for supplement boxes. Section icon padding 5 and end margin 8 also mean 5 and 8 px. Applying the spacing multiplier to icons would make them too large.
- Quarter and sixth dividers occupy 25% and about 16.67% of their container. The Windows styles also define fifths and eighths. OpenJWL attaches a divider to a preceding text block, so a rule immediately after an image can disappear. Test that case without shifting stored paragraph indices.
- Roman-script sans-serif rules prefer Noto Sans. The serif and theme scripture rules prefer WTClearText with a serif fallback. English scripture links can switch back to sans-serif. Generic Iced fonts may wrap differently. The native 1.205 scale step already matches the basePlus2 multiplier of 1.452025. Question paragraphs use about 0.83 em and #626262.
- The workbook uses gem, wheat and sheep section markers. The Windows bundle renders them as generated content. OpenJWL's parser skips those icon classes. An independent native icon beside the heading would preserve text selection offsets.

## Features worth testing

| Area | Evidence in the packaged reader | OpenJWL check |
|---|---|---|
| Reading position | setPrimaryContent resets state. setPrimaryOrdinal and scrollToBibleCitation are separate actions. | Open and close a verse without replacing the main article. Verify the same paragraph remains visible after reflow. |
| Study Content | setExtractionsForVerse, setExtractionsForSingleVersePane and setSupplementaryContent have separate entry points. | Exercise a verse range, a footnote and a publication reference in sequence, then navigate back. |
| Highlights and notes | setUserMarkColor, setNoteMarkers and setSupplementaryUserMarks distinguish color and marker updates. | Change a highlight color and check both surfaces after reopening the article. |
| Answers | setInputFields is separate from setNoteEditorContent. Generated fields include text areas, checkboxes and radio controls. | OpenJWL recognizes text inputs and text areas. Its 8 px padding, 4 px radius, gray border and blue focus color already agree with Windows. Check other control types against real publications. |
| Media | setCurrentMediaMarker is exposed by the reader. | Verify that linked playback retains the source article and position. |

The action names establish interfaces. They do not establish which controls appear for each publication, how answers persist, or which actions Windows calls in sequence. Those questions require a running app or further host-side inspection.
