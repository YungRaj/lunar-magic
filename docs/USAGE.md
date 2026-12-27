# Illustrated usage guide

This guide covers the current native Rust editor. The application remains under active
development, so keep an untouched source ROM and save experiments to a separate path.

## Open a ROM

Start the application with a ROM path:

```sh
cargo run -p lm-native -- "/path/to/Super Mario World (USA).sfc"
```

Alternatively, start without an argument and choose **File → Open ROM**. After loading, verify the
detected revision and mapper before making changes. Unsupported layouts should produce an explicit
error instead of being treated as vanilla SMW.

![The native level editor with ROM controls, Map16 browser, placement tools, and level canvas](images/native-level-editor.png)

The main workspace is divided into two areas:

1. The left panel contains level settings, Layer 2 controls, Map16 graphics, objects, and sprites.
2. The right panel is the independently scrollable level canvas. Its toolbar selects move, object,
   or sprite placement and controls zoom.

The top toolbar provides ROM opening and saving, undo and redo, navigation history, and direct
hexadecimal level selection.

## Navigate and inspect a level

Enter a Lunar Magic level number such as `001` or `105` in the **Level** field. Level numbers are
hexadecimal. Use **Back** and **Forward** to revisit the viewport history.

Use the canvas scrollbars or pointing-device scrolling to traverse the level. The zoom controls
change presentation scale without changing level coordinates. Expand **Level and entrance
settings** to inspect level mode, music, time, scrolling, entrances, and related header fields.

## Select, move, and place content

- Choose **Select / move** to select existing canvas content and drag it.
- Choose **Place object** to insert an object using the active object definition and settings.
- Choose **Place sprite** to insert a sprite using the active sprite definition and settings.
- Use the Map16 browser to inspect the decoded tiles available to the current graphics and palette
  context.

Edits are staged through revision-checked application commands. Use **Undo staged edit** and
**Redo staged edit** for workspace changes, and the main **Undo/Redo** controls for committed
project transactions.

## Save safely

Use **File → Save As** and choose a new ROM path during development. The transaction validates
owned ranges, pointer updates, allocations, and checksum repair before publishing changes. A
failed operation should leave both the ROM and history unchanged.

After saving:

1. Reopen the output in the Rust editor.
2. Test it in an emulator.
3. Retain the source and output hashes when reporting a discrepancy.

## Recover after an interrupted session

While a ROM has committed changes that have not been saved, each native-editor process maintains
its own checksummed recovery record in the platform application-data directory. Concurrent editors
hold independent session locks and cannot overwrite or claim each other's live records. If one or
more processes or the machine stop unexpectedly, the next ordinary launch offers each stale record
in turn through **Recover** or **Discard Recovery**. Recovery opens the exact unsaved ROM as an
unnamed dirty project and restores the active level; use **File → Save As** to publish it without
silently replacing the source ROM.

A normal save or clean close removes the record. This milestone protects changes already committed
to the project ROM. Values still staged inside an open editor form and undo-history restoration are
not yet included. At most 16 stale sessions are accepted in one startup scan.

## Collect compatibility diagnostics

Choose **Help → Compatibility diagnostics…** after opening a ROM. The copyable report contains
the detected game/region/mapper, copier-header and ROM sizes, current identity and checksum health,
unsaved range counts, RATS allocation totals, installed profile audit status, the classified Layer 2
format, and authenticated Map16/Lfix3 runtime generations. Probes that do not apply to the detected
ROM family are labeled `not-applicable`; malformed partial runtimes are warnings rather than guessed
formats.

The report deliberately excludes the ROM path, project name, and ROM bytes. Include it with a bug
report when testing a modified ROM or ecosystem patch.

## Test the current ROM in an emulator

While a level is open, choose **Tools → Test ROM in Emulator…** and select an emulator executable
or macOS application. The editor creates a private snapshot of the current in-memory ROM, including
committed edits that have not been saved to the project path. Review the executable and exact
argument shown in the confirmation window, then choose **Run**. Use **Stop** to terminate the
process; the editor waits for and reaps the process before removing the private ROM.

Installed external-tool configurations whose direct arguments contain `{rom}` appear in a
**Test ROM in Emulator** submenu. Such tools may also use `{level_hex}` or `{level_dec}` to pass
the selected level to an emulator wrapper. A directly chosen emulator receives only the staged ROM
and follows its normal boot path.

For an embedded live frame, build both `lm-native` and `lm-libretro`, keep the executables in the
same directory, open a level, and choose **Tools → Live ROM Test (Libretro)…**. Select a
libretro-v1 SNES core that exposes the standard 128-KiB SNES system-RAM region. Cores accepting
memory receive the immutable editor revision directly; a full-path-only core receives the same
bytes through a private snapshot that is removed when the game unloads. The live window exposes
pause, resume,
single-frame step, and stop. It boots the exact unsaved ROM snapshot directly into the selected
level, and supports live SNES joypad input with Z=B, A=Y, X=A, S=X, Enter=Start, Backspace=Select,
and the arrow keys. Switching the editor level updates the running core directly. Committing any
edit reloads the exact new in-memory ROM revision and re-enters the selected level in the same live
window, so object, block, sprite, palette, graphics, and other committed ROM changes are testable
without manually restarting the session. With **Game pixels** and the SNES viewport enabled, the
live frame is drawn directly in the level canvas and refits whenever the canvas or window changes
size; canvas selection and placement hit testing remains active. **Selection over game** defaults
on and draws only the currently selected object/sprite artwork and outlines over the live frame;
turn it off to view the unobstructed emulator image. A built-in-editor commit that changes only
sprites now follows LMSW's optimized path: the exact serialized stream after its one-byte header is
mirrored into bounded live-session memory, old regular sprites/load flags are invalidated, and the
running core consumes the edit without rebooting or leaving the level. The mirror restores every
original save-RAM byte before stop, a level switch, or a later full-revision reload; streams larger
than the core's available mirror report an error and fall back to the ordinary full snapshot sync.
The **Audio** toggle mutes/unmutes the core without stopping emulation.
Audio uses the core's declared rate and is resampled to the current output device; pause, mute,
reload, stop, and project close discard queued sound so stale audio cannot play later. Alt-tabbing
away soft-pauses the core; minimizing the editor hard-pauses it, and restoring focus resumes only
when no manual pause remains.
Collapsing the live window or opening an editor menu also hard-pauses the core; menu closure retains
the original short input grace before gameplay resumes.
Pausing the level editor's animation clock also hard-pauses the live core; resuming that clock
releases the corresponding pause reason without overriding a manual pause.

## Rendering validation

The project compares its deterministic renderer with the authenticated Lunar Magic 3.63 editor
surface. The image below is a diagnostic difference visualization for level `$001`: gray regions
agree, while red and annotated regions identify editor-only overlays or pixels requiring
classification.

![Diagnostic rendering comparison for level 001](images/render-parity-diff.png)

Generate a local Rust screenshot:

```sh
LM_NATIVE_SCREENSHOT_TO=/tmp/lm-native.png \
  cargo run -p lm-native --features visual-smoke -- \
  --level 001 "/path/to/Super Mario World (USA).sfc"
```

Generate a resumable multi-level contact sheet:

```sh
LM_RENDER_AUDIT_JOBS=8 \
  tools/render-audit.sh /tmp/lm-render-audit \
  "/path/to/Super Mario World (USA).sfc" all 0 game
```

See the [compatibility and differential-test matrix](REIMPLEMENTATION_TEST_MATRIX.md) for the
evidence required before a rendering or editing workflow is considered complete.

## Overworld, Palette, Graphics, Title & Credits editors

Beyond the main level editor, `lm-native` includes interactive native editors across the full SMW
editing workflow:

- **Playable Overworld Editor** (**Editors → Overworld**): Composed Layer 1 (16×16 structures &
  paths), Layer 2 (8×8 terrain brush, fill, marquee, event tiles), Layer 3 border editor, all 7
  submaps, live event-reveal simulation (`0..115`), Custom `$1C00` per-submap palettes with
  `.mw3`/`.tpl`/`.pal` import/export and Special World palette toggle, and all 15 Overworld options.
- **Standalone Overworld Sub-Editors**: Level Names (with SMW ligatures `$005E4D08` and 19-tile
  live strip), Overworld Messages (8×18 SMW glyph grid), Boss Sequence Messages (8×24 castle text
  editor), Player Starts (Mario/Luigi interactive submap minimap), Event Numbers, Event Reveals,
  Special Events, Event Tilemaps, Path Links, and Warp Links.
- **Map16, 8×8 Tile Graphics & Shared Palette Editors**: Interactive 16×16 Map16 quadrant &
  Acts-Like editor (auto-seeding expanded ROM allocation ranges), 8×8 pixel painter (`GFX00`–`GFX33`
  & ExGFX), and 256-color Shared/Custom Palette editors with 5-bit SNES RGB, BGR555, OKLab gradient
  interpolation, and Undo/Redo.
- **Title Screen & Credits Layer 3 Visual Editors + 60 fps Title Recording**: Live 2bpp visual
  tilemap editors (`GFX28–GFX2B` for Title Screen, `GFX2F` overlay for Credits) with clickable 8×8
  tile pickers, plus a decoded 60 fps SNES controller input timeline editor for Title Screen
  recordings.
- **Multi-Editor Auto-Recovery & Normal VRAM Patch**: Staged edits across multiple open editors
  compose into crash-recovery snapshots automatically, and explicit Normal VRAM patch installation
  installs the authenticated Map16 runtime prerequisite (`$06:F540` / `$0E:FD00`) atomically.

### Headless End-to-End Verification

With a local pristine SMW-US ROM (`SMW_ROM_PATH` or `Super Mario World (USA).sfc` at the workspace
root), run the full 12-subsystem edit → commit → save → cold-reopen regression test:

```sh
cargo test -p lm-app --test smw_end_to_end_workflow -- --nocapture
```

## Feature status

The [feature-parity ledger](FEATURE_PARITY_MATRIX.md) distinguishes implemented models from complete
end-user workflows. A feature is not considered passing until its model, transaction, GUI, original
Lunar Magic comparison, and supported format variants have the required evidence.
