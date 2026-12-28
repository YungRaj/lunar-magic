# Changelog

All notable changes to **Lunar Magic in Rust** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.1.0] - 2026-12-27

### Added
- **Playable Overworld Editor Full Parity (`lm-overworld`, `lm-profile`, `lm-render`, `lm-native`)**:
  - Mode 1 priority-interleaved overworld composer, Layer 1 structures/paths & Layer 2 8×8 terrain painting, auto-bordered tiles, marquee tile protection, and live ExAnimation preview.
  - PNG/BMP/JPEG image & theme import with outer-background keying and OKLab color-space transforms.
  - Per-submap `$1C00` Custom Overworld Palettes, per-submap ExGFX bypass, Layer 3 border editor, event-reveal scripting, Star/Pipe warps, player starts, overworld sprites, music, boss sequence, and 19-tile SMW level names.
  - Full LoROM, ExLoROM, and SA-1 mapper support for playable overworld Layer 2 and custom palettes.
- **Interactive Title Screen, Credits & Recording Editors**:
  - Visual 32×29 2bpp Title Screen Layer 3 editor with live **SUPER MARIO WORLD™** rendering, expanded-ROM graphics detection, and clickable 8×8 tile picker.
  - Interactive Credits tilemap editor and 60 fps Title Screen Recording timeline editor.
- **Complete VRAM Patch Suite (`Normal`, `HD 16:9`, `HD 21:9` × `LoROM`, `ExLoROM`, `SA-1`)**:
  - Audited all 9 embedded Lunar Magic 3.63 VRAM patch runtimes and relocation tables (`EXPA`, `INT2`, `INT3`, `TAB3`, `OPT3`).
  - Automatic Map16 fixed-runtime prerequisite installation (`$06:F540` & `$0E:FD00`) on LoROM before Normal/HD VRAM commits.
  - Live atomic switching between Normal, HD 16:9, and HD 21:9 with RATS reclamation and full undo.
- **Transactional MCP Server (`crates/lm-mcp`)**:
  - Zero-dependency `#![forbid(unsafe_code)]` JSON-RPC 2.0 MCP server exposing 14 validated, revision-checked SMW editing tools (`open_rom`, `rom_info`, `inspect_level`, `add_level_object`, `add_level_sprite`, `delete_level_object`, `delete_level_sprite`, `inspect_overworld_level_names`, `set_overworld_level_name`, `install_vram_patch`, `undo`, `redo`, `save_rom`, `verify_rom`) backed by `lm-app` and `lm-project`.
  - Bundled automatically alongside `lm-native`, `lm-cli`, `lm-libretro`, and `lm-launcher` in portable release packages.
- **SMW Ecosystem Sidecars & Desktop UX Polish**:
  - Automatic sibling discovery of `<rom_stem>.ssc` and `<rom_stem>.mw2` + `<rom_stem>.mwt` custom sprite sidecars on ROM open.
  - Drag-and-drop file loading with visual hover overlay for `.sfc`/`.smc` ROMs, `.mwl` levels, `.ssc` sprite metadata, and `.mw2`/`.mwt` custom sprite libraries.
  - One-click `F5` (alongside `F4`) "Test Current Level" shortcut and `Shift+F1` searchable Keyboard Shortcuts Reference cheat-sheet.
  - Optional `--macos-app-bundle` flag in `lm-package` producing a self-contained `Lunar Magic.app` bundle with `Info.plist` `.sfc`/`.smc`/`.mwl` document associations.
- **Reliability & End-to-End Verification**:
  - Generalized multi-editor crash recovery across Level, Overworld, Graphics, Map16, Palettes, Title, Credits, and sub-editors.
  - Aggregate RATS ownership & reclamation manifests for Map16 and entrance tables.
  - 12-subsystem headless SMW end-to-end editing, save, and cold-reopen test (`crates/lm-app/tests/smw_end_to_end_workflow.rs`), plus visual-smoke end-to-end editing walkthrough harness.
- **Documentation & Showcase**:
  - Redesigned `README.md` with live editor showcase gallery, badges, Mermaid architecture diagram, and updated 21-crate workspace guide.

### Fixed
- Fixed Map16 default allocation search range on expanded LoROM/ExLoROM ROMs and `AUXILIARY_BANK_OPERAND` detection on relocated Map16 runtimes.
- Fixed Title Screen Layer 3 graphics loader on expanded ROMs when expanded level settings are installed.
- Fixed Overworld atomic saves, RATS reclamation, and Map16 overlap guards.

## [1.0.1] - 2026-12-25

- Initial 1.0 portable release line (`lm-native`, `lm-cli`, `lm-libretro`, `lm-launcher`, `lm-package`, `lm-update`) with 65/65 tracked product parity rows passing.

## [1.0.0] - 2026-12-24

- First stable release of the Rust native editor, transactional ROM engine, and deterministic portable packager.
