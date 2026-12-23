# Milestone 1 — Read a Bible chapter offline on Linux

A reader can start OpenJWL from a folder, open an installed Bible, and move between chapters without a network connection. Complete the milestone when all checks below pass.

## Release checks

- [x] Run the formatting check, locked release tests and locked workspace build.
- [x] Launch the native executable from OpenJWL-native on a Linux desktop without Cargo.
- [ ] Import a local Bible JWPUB, restart offline and reopen it from the library.
- [ ] Open Genesis 1 and 1 Samuel 12. Confirm a single bold 36 px heading above unchanged verse text. Check that long names wrap on a narrow window.
- [ ] Move forward and back, check the first and last chapters, select a verse and return to the full chapter. Verify the heading follows the selection.
- [ ] Repeat navigation through a long chapter ten times. Record resident memory after warm-up and at the end. Investigate sustained growth.

## Next milestone — Reliable catalog updates

Compare the existing catalog implementation with the publication manifest and language metadata in the local API reference. Test with sanitized sample data. Keep the last working catalog available if a refresh fails, show a retry option, and verify offline reading still works.
