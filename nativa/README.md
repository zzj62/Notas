# Notas for Windows x64

The Start shortcut launches `%LOCALAPPDATA%\Programs\NotasRust\Notas.exe`. Notas uses Rust, egui, OpenGL, Segoe UI and native Windows services.

## Backups and migration

Close Notas and copy the entire `%LOCALAPPDATA%\NotasNativa` folder, including `biblioteca.json`, `anterior.json` and `Adjuntos`. These paths retain their original names for compatibility. Ordinary notes are stored in plain text.

**Import Previous Notes** copies the earlier library into **Imported**. It preserves folders, IDs, dates, pins, history, supported tables, local file references, encrypted records, deleted notes and smart folder filters. It skips IDs already present. Later edits in the old library do not sync automatically. Keep the original backup. Complex HTML, embedded images, older links and media may lose details.

## Appearance

Open **More (...) > Appearance > Accent Color** to choose Gold, Red, Pink, Purple, Indigo, Blue, Teal or Green. The choice applies immediately and stays selected when switching themes. Choose Gold to restore the default. In dark mode, double-click the transparency slider to reset it.

## Writing and editing

- Use Ctrl + N for a new note, Ctrl + F for search and Ctrl + Shift + F for focus mode. Zoom with Ctrl + mouse wheel and reset with Ctrl + 0.
- Open **Aa** or right-click for styles, indentation, quotes and formatting controls. Ctrl + B, I or U toggles bold, italic or underline for selected or newly typed text. Ctrl + Z and Ctrl + Y undo and redo session edits. **Version History** shows earlier versions.
- Hover over a heading to collapse a section. Type `[]`, `*`, `-` or `1.` followed by a space to start a checklist, bullets or a numbered list. Enter continues the list or exits an empty item. Click the circle to toggle a task.
- Press Ctrl + K or type `>>` to insert a link. Ctrl + click follows it. Website cards use the domain and URL locally.
- Insert a table after the current paragraph. Right-click a cell for row, column and sorting commands. Cells hold plain text. Reordering rows or columns separates merged cells.
- Drag files into a note to attach them. Drag outside the editor or use Ctrl + O to open documents. Each attachment can be up to 64 MiB. Editable text files can be up to 8 MiB.
- Drag the six-dot handle to move an image, table, card or attachment to another paragraph. Drag the bottom-right corner to resize an image. Double-click the handle to reset its size.

## Clipboard and rendering

Ctrl + V pastes formatted HTML. Ctrl + Shift + V pastes plain text. Supported content includes headings, emphasis, links, lists, quotes, colors, superscripts, subscripts and tables with merged cells. Notas falls back to available text for HTML over 3 MB or tables exceeding 500 rows, 32 columns or 4,096 cells. Unlocked, unprotected notes accept up to 32 embedded images per paste and 16 megapixels per image. Remote images are never fetched.

The importer handles selector specificity, declaration order, inherited variables, basic length calculations and supported inline styles. External stylesheets, remote fonts, flexbox, grid, pseudo-elements and media queries may render differently.

The local MIT-licensed copy of epaint 0.31.1 includes changes to font.rs, fonts.rs and text_layout.rs. The raster crate caches DirectWrite masks at four horizontal positions per pixel with fallback rendering for unsupported fonts. Multiple sizes and families increase cache use. Both editors prepare drawing geometry for visible rows and a buffer on either side. Wheel scrolling uses the monitor refresh rate with a 60 Hz fallback.

## Media and export

Sketches support colors, stroke width, erasing, undo and redo. Use **Record Audio** to start a recording. Pauses do not count toward elapsed time. Insert attaches the result and Esc discards it. Notas uses lossless FLAC when it reduces the size of supported 16-bit PCM recordings and otherwise keeps WAV.

The inline player supports pausing and seeking. Video playback uses Media Foundation and installed codecs. For unsupported FLAC, M4A, Ogg or WebM, Notas attempts to decode mono or stereo audio into a temporary WAV file up to 256 MiB. The PDF viewer supports multiple pages.

Ctrl + P prints text through Windows. Export saves plain text or standalone HTML with tables, embedded media and download links for other attachments. Browser codec support affects playback. Exports are unencrypted.

## Organization and privacy

Drag notes onto folders or tags. Drop a folder onto another folder to nest it or onto **All Notes** to move it to the top level. Ctrl + click combines tags.

Smart folders combine filters with spaces for AND and `|` for OR. For example, `folder:Travel pending | #weekend` finds pending tasks in Travel and notes tagged #weekend. Try `days:7`, `created:7`, `today`, `tasks`, `tables`, `links`, `images`, `attachments`, `audio`, `pdf`, `pinned`, `untagged` or `locked`. Existing Spanish filters still work.

**Lock with Password** protects notes without external attachments. Edits are encrypted before saving. Press Esc, click the lock or switch notes to lock again. Remove the password from the note menu. Attachments, drawing and recording are unavailable in protected notes. Organization metadata stays visible. Clipboard copies, printouts and exports can expose the contents. Locking does not change earlier exports. Lost passwords cannot be recovered.

For manual sync, back up first and use the same shared folder and password on both computers. Allow time for the shared file `Biblioteca-NotasNativa.cifrada` to propagate. Concurrent text edits create a #conflict copy. Encrypted conflicts keep both versions with their passwords. Conflicting folders receive a new ID and a (conflict) suffix. Deleted folders may return. Backup import adds missing IDs.

## Files

Ctrl + Tab switches tabs. Ctrl + W closes a tab. Esc returns to the library. Ctrl + S saves to the original file and Ctrl + Shift + S opens Save As. Notas checks for external changes before saving. **Create Note** makes a separate copy. Ctrl + H replaces text and Ctrl + G jumps to a line. With search open, F3 and Shift + F3 navigate matches.

## Testing

From this directory, run the following commands in PowerShell.

```powershell
cargo fmt --check
cargo clippy --release --locked --no-deps
cargo test --release --locked
cargo test --release --locked -p nota-raster
cargo test --release --locked measure_ui -- --ignored --nocapture
cargo build --release --locked
```

The UI benchmark uses 509 synthetic notes, a 1350 × 800 window, eight warm-up frames and 120 frames with pointer motion. It measures UI work outside the full desktop compositor.

Run `Notas.exe --test` in a writable folder for a temporary library and screenshot. Diagnostic arguments keep their original spelling for existing scripts. Use `--test rendimiento` for startup measurements, `--test rueda` for scrolling and `--test reproductor` for muted playback with a synthetic signal. Recording tests use synthetic audio.
