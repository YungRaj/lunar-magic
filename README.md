<div align="center">

# 🌙 Lunar Magic in Rust

### *A native, cross-platform Super Mario World ROM editor & transactional SNES engine*

[![Release](https://img.shields.io/badge/release-v1.1.0-6366f1?style=for-the-badge&logo=rust&logoColor=white)](CHANGELOG.md)
[![Rust](https://img.shields.io/badge/Rust-1.88%2B_%C2%B7_Edition_2024-orange?style=for-the-badge&logo=rust&logoColor=white)](Cargo.toml)
[![Feature Parity](https://img.shields.io/badge/feature_parity-65%2F65_pass-10b981?style=for-the-badge&logo=checkmarx&logoColor=white)](docs/FEATURE_PARITY_MATRIX.md)
[![Platforms](https://img.shields.io/badge/platforms-macOS_%C2%B7_Linux_%C2%B7_Windows-0ea5e9?style=for-the-badge)](#quick-start)
[![Safety](https://img.shields.io/badge/core_crates-safe_Rust-22c55e?style=for-the-badge&logo=shield&logoColor=white)](#design-principles)
[![License](https://img.shields.io/badge/license-MIT_%2F_Apache--2.0-f59e0b?style=for-the-badge)](#license)

<br />

[✨ Highlights](#highlights) · [🖼️ Showcase](#showcase) · [🚀 Quick Start](#quick-start) · [🧱 Architecture](#architecture) · [📚 Docs](#docs) · [🧪 Verification](#verification) · [🤝 Contributing](#contributing)

<br />

<img src="docs/images/native-level-editor.png" alt="Lunar Magic in Rust native workspace rendering Level 001 with Map16 graphics, object tools, and scrollable canvas" width="100%" />

*Native `egui`/`eframe` level workspace rendering SMW-US Level `$001` with live Map16 tileset inspection, object/sprite tools, and a two-axis scrollable Game-Pixel canvas.*

</div>

---

> [!IMPORTANT]
> This repository contains **no Nintendo ROM data** and **no original Lunar Magic binaries or source code**. You must supply a legally obtained *Super Mario World* ROM (e.g., SMW-US v1.0). Always keep an untouched backup and save edits to a separate file with **Save As**.

---

<a id="highlights"></a>
## ✨ Highlights

**Lunar Magic in Rust (`v1.1.0`)** is a native, cross-platform Super Mario World ROM editor, format toolkit, transactional SNES editing engine, and AI-ready MCP server for **macOS, Linux, and Windows** — built in Rust Edition 2024 with **65/65 tracked product parity rows passing** in the [Feature Parity Matrix](docs/FEATURE_PARITY_MATRIX.md).

| Area | Capabilities |
| :--- | :--- |
| 🗺️ **Level & Layer Editing** | Interactive Layer 1 objects, sprites, entrances, screen & secondary exits, object-backed & compressed Layer 2 painting, Layer 3 visuals, level headers, ExAnimation, MWL import/export, and live Game-Pixel / Editor-Overlay modes. |
| 🌍 **Playable Overworld Suite** | Full Layer 1 paths & stage nodes, Layer 2 8×8 terrain painting with auto-bordered tiles, custom `$1C00` palettes, events & silent events, Star/Pipe warps, player starts, overworld sprites, messages, 19-tile SMW level names, and music. |
| 🎨 **Graphics, Map16 & Palettes** | Visual 8-page Map16 editor (subtiles + Acts-Like + auto-expansion on 512 KiB ROMs), 2bpp/3bpp/4bpp 8×8 tile graphics painter (`GFXxx` & `AllGFX.bin`), color-map filters, and shared/custom SNES palette editing with OKLab tinting & PNG theme import. |
| 🎬 **Title Screen & Credits** | Visual 32×29 2bpp Title Screen Layer 3 tilemap editor with live **SUPER MARIO WORLD™** rendering & 8×8 tile picker, 60 fps title-screen movement recording & emulator extraction, and Credits editor. |
| 🛡️ **Transactional Engine & Safety** | Failure-atomic ROM commits with full Undo/Redo, validated RATS allocation & reclamation, LoROM/FastROM/ExLoROM/SA-1 addressing, automatic checksum repair, full **Normal, HD 16:9, and HD 21:9 VRAM Patches** (across LoROM/ExLoROM/SA-1 with automatic Map16 prerequisite), and checksummed multi-session crash recovery. |
| 🎮 **Live Testing, MCP & Tooling** | Isolated `lm-libretro` live emulator backend (`F4`/`F5`), drag-and-drop ROM/MWL/SSC/MW2/MWT loading, sibling `.ssc`/`.mw2`/`.mwt` auto-discovery, searchable `Shift+F1` shortcut cheat-sheet, transactional `lm-mcp` MCP server, headless `lm-cli`, deterministic portable bundles & macOS `.app` packaging (`lm-package`), verified updater (`lm-update`), and rollback launcher (`lm-launcher`). |

---

<a id="showcase"></a>
## 🖼️ Live Editor Showcase

Every screenshot below is captured directly from the live native Rust editor operating on an edited *Super Mario World* ROM:

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/images/sunset-level-editor.png" alt="Level 105 edited with custom platforms, sprites, and Golden Sunset palette" width="100%" />
      <br />
      <strong>🌅 Level Editing &amp; Sunset Palette Modding</strong>
      <br />
      <sub>Live object/sprite construction, Turn Block stairs, and OKLab Golden Sunset palette transformation in Level <code>$105</code>.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/images/overworld-editor.png" alt="Playable Overworld Layer 1 and Layer 2 editor with custom palette" width="100%" />
      <br />
      <strong>🌍 Playable Overworld &amp; <code>$1C00</code> Palettes</strong>
      <br />
      <sub>Layer 1 paths/stage nodes, Layer 2 8×8 bay island terrain, warps, events, and custom Golden Autumn submap palettes.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/images/title-screen-editor.png" alt="Visual Title Screen Layer 3 editor with 8x8 tile picker" width="100%" />
      <br />
      <strong>🎬 Visual Title Screen Layer 3 Editor</strong>
      <br />
      <sub>Exact 32×29 native 2bpp tilemap painting with live rendered <strong>SUPER MARIO WORLD™</strong> logo and clickable 8×8 tile picker.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/images/level-names-editor.png" alt="Overworld Level Names editor showing 19-tile SMW font preview" width="100%" />
      <br />
      <strong>🏷️ Overworld Level Names Editor</strong>
      <br />
      <sub>Lossless 19-tile SMW ligature strip preview, hex tile editor, and instant level filtering across all overworld entries.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/images/graphics-painter.png" alt="8x8 Tile Graphics Painter editing GFX14 tile 020" width="100%" />
      <br />
      <strong>🎨 8×8 Tile Graphics Painter</strong>
      <br />
      <sub>Direct <code>GFX14</code> tile pixel painting, palette cycling, 90° rotation/flipping, color-map filters, and transactional ROM commits.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/images/render-parity-diff.png" alt="Differential render parity audit against Lunar Magic 3.63" width="100%" />
      <br />
      <strong>🔬 Pixel-Parity Differential Audit</strong>
      <br />
      <sub>Automated framebuffer comparison against Lunar Magic 3.63 (grayscale = exact pixel match; red = editor overlay diff only).</sub>
    </td>
  </tr>
</table>

---

<a id="quick-start"></a>
## 🚀 Quick Start

### 📋 Prerequisites

- **Rust 1.88+** & Cargo (Edition 2024)
- A legally obtained *Super Mario World* ROM
- Platform GUI dependencies required by [`eframe`](https://github.com/emilk/egui/tree/master/crates/eframe)

### ⚡ Build & Verify

```sh
cargo build --workspace
cargo test --workspace --all-targets
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
```

### 🖥️ Launch the Native Graphical Editor

```sh
# Start with an empty workspace (then use File → Open ROM)
cargo run -p lm-native

# Open a ROM directly at startup
cargo run -p lm-native -- "/path/to/Super Mario World (USA).sfc"
```

> [!TIP]
> **Startup options:**
> ```text
> lm-native [ROM] [--rom ROM] [--profile FILE]
>           [--ui-config FILE] [--tools-config FILE] [--recent-state FILE]
> ```
> Always save your work to a new output path using **File → Save As**, and test your modified ROM live with the built-in emulator workflow or an external SNES emulator (e.g., Snes9x / bsnes).

### ⌨️ Command-Line Toolkit (`lm-cli`)

Print all available subcommands:

```sh
cargo run -p lm-cli -- help
```

Common operations:

```sh
# Identify mapper, header, checksum, and detected SMW layout
cargo run -p lm-cli -- inspect game.sfc

# Audit RATS tags and free-space allocations
cargo run -p lm-cli -- rats game.sfc

# Inspect an exported Lunar Magic level file (.mwl)
cargo run -p lm-cli -- mwl level.mwl

# Render a portable level bundle directly to PNG
cargo run -p lm-cli -- render-level \
  level.lmlevel all.lm16set graphics.lmgfx palette.lmpal \
  16 27 0 0 level.png
```

### 📦 Portable Release Bundles & macOS `.app`

Build a deterministic, SHA-256-verified portable release archive containing `lm-native`, `lm-cli`, `lm-libretro`, `lm-launcher`, and `lm-mcp` (add `--macos-app-bundle` on macOS to also emit `Lunar Magic.app`; see [docs/PORTABLE_RELEASES.md](docs/PORTABLE_RELEASES.md)):

```sh
cargo run -p lm-package -- --bin-dir target/release --target aarch64-apple-darwin --version 1.1.0 --output-dir dist --macos-app-bundle
```

### 🤖 Transactional MCP Server (`lm-mcp`)

Run the zero-dependency JSON-RPC 2.0 MCP server over stdio to let AI coding agents inspect and edit SMW ROMs safely through `lm-app` & `lm-project` transactions:

```sh
cargo run -p lm-mcp
```

Exposes 14 validated tools: `open_rom`, `rom_info`, `inspect_level`, `add_level_object`, `add_level_sprite`, `delete_level_object`, `delete_level_sprite`, `inspect_overworld_level_names`, `set_overworld_level_name`, `install_vram_patch`, `undo`, `redo`, `save_rom`, and `verify_rom`.

---

<a id="architecture"></a>
## 🧱 Architecture & Workspace

The workspace enforces a strict one-way dependency boundary so GUI widgets never mutate ROM bytes directly — every edit flows through validated, revision-checked, undoable project transactions.

```mermaid
flowchart TB
    subgraph UI["🖥️ Frontends & Execution"]
        native["lm-native (egui / eframe GUI)"]
        cli["lm-cli (Headless CLI)"]
        mcp["lm-mcp (Transactional MCP Server)"]
        libretro["lm-libretro (Isolated Emulator Process)"]
        windows["lm-windows (Win32 Shell / Clipboard)"]
    end

    subgraph App["⚙️ Application Boundary"]
        app["lm-app (Commands, Controllers, Crash Recovery)"]
    end

    subgraph Engine["🛡️ Transactional & Rendering Engine"]
        project["lm-project (Atomic Commits, Undo/Redo, Pointers)"]
        render["lm-render (Deterministic Software Renderer)"]
        oracle["lm-oracle (Fixture Capture & Semantic Diff)"]
    end

    subgraph Models["🧩 SMW Domain Models"]
        level["lm-level"]
        gfx["lm-graphics"]
        ow["lm-overworld"]
        title["lm-title"]
    end

    subgraph Core["💾 Binary, Codecs & Hardware"]
        rom["lm-rom"]
        codec["lm-codec"]
        rats["lm-rats"]
        snes["lm-snes"]
        profile["lm-profile"]
    end

    subgraph Dist["📦 Packaging & Updates"]
        pkg["lm-package"]
        upd["lm-update"]
        launch["lm-launcher"]
    end

    native --> app
    cli --> app
    mcp --> app
    native -.-> libretro
    native -.-> windows
    app --> project
    app --> render
    cli --> oracle
    project --> Models
    render --> Models
    Models --> Core
    pkg -.-> native
    launch -.-> upd
```

### 🗂️ Workspace Crates (21 Members)

| Layer | Crate | Responsibility |
| :--- | :--- | :--- |
| **💾 Core & Hardware** | [`lm-rom`](crates/lm-rom) | ROM images, LoROM/FastROM/ExLoROM/SA-1 addressing, headers, checksums, expansion, IPS |
| | [`lm-codec`](crates/lm-codec) | LZ2, recovered LZ3, terminated RLE, and native sized-RLE codecs |
| | [`lm-rats`](crates/lm-rats) | Validated RATS scanning, allocation, replacement, and reclamation |
| | [`lm-snes`](crates/lm-snes) | Typed 65C816 code assembly for independently authored SNES runtimes |
| | [`lm-profile`](crates/lm-profile) | Revision-specific SMW layouts, Normal VRAM patch, and runtime installers |
| **🧩 Domain Models** | [`lm-level`](crates/lm-level) | Levels, objects, sprites, exits, Map16, Layer 2/3, MWL, and native level files |
| | [`lm-graphics`](crates/lm-graphics) | SNES 2bpp/3bpp/4bpp tiles, palettes, OKLab transforms, ExAnimation, GFX import |
| | [`lm-overworld`](crates/lm-overworld) | Overworld layers, events, paths, warps, messages, level names, sprites, palettes |
| | [`lm-title`](crates/lm-title) | Title-screen Layer 3, movement recordings, credits, and emulator-state extraction |
| **🛡️ Engine & Oracle** | [`lm-project`](crates/lm-project) | Failure-atomic ROM transactions, pointer updates, history, undo, and redo |
| | [`lm-render`](crates/lm-render) | Deterministic software SNES tile/sprite rendering and PNG output |
| | [`lm-oracle`](crates/lm-oracle) | Lunar Magic 3.63 fixture capture, normalization, replay, and semantic comparison |
| **⚙️ Application** | [`lm-app`](crates/lm-app) | GUI-neutral application state, revision-checked commands, controllers, crash recovery |
| **🖥️ Frontends** | [`lm-native`](crates/lm-native) | Cross-platform `egui`/`eframe` graphical editor |
| | [`lm-cli`](crates/lm-cli) | Headless format inspection, rendering, ROM-editing, and oracle CLI |
| | [`lm-mcp`](crates/lm-mcp) | Zero-dependency JSON-RPC 2.0 MCP server for transactional AI-assisted SMW editing |
| | [`lm-libretro`](crates/lm-libretro) | Isolated out-of-process libretro ABI host communicating via bounded binary IPC |
| | [`lm-windows`](crates/lm-windows) | Isolated Windows shell, registry, and clipboard integration |
| **📦 Distribution** | [`lm-package`](crates/lm-package) | Deterministic create-new portable release archives and SHA-256 manifests |
| | [`lm-update`](crates/lm-update) | Bounded platform/version/archive update-manifest verification |
| | [`lm-launcher`](crates/lm-launcher) | Verified immutable-version launcher with automatic rollback selection |

<a id="design-principles"></a>
### 🧭 Design Principles

- **🔒 Safe Rust Core:** Editor, model, and transaction crates enforce `#![forbid(unsafe_code)]`. The minimal FFI boundaries (`lm-libretro` and `lm-windows`) are strictly isolated.
- **🧱 Preserve Unowned Data:** Unknown bits, extension bytes, unrecognized records, and unrelated ROM ranges survive round-trips untouched.
- **⚛️ Validate Before Mutation:** Parsing, allocation, pointer math, and checksum checks run before commit — a failure leaves ROM bytes and undo history completely unchanged.
- **🪶 Thin GUI Boundary:** All editing semantics live in `lm-project` and `lm-app`; UI actions carry a document revision so stale views can never overwrite newer commits.
- **🎯 Semantic Compatibility:** Differential checks compare owned semantics, changed/preserved ranges, checksums, and cold-reopen fidelity rather than brittle allocation addresses.

---

<a id="docs"></a>
## 📚 Documentation Hub

| Document | Description |
| :--- | :--- |
| 📖 [docs/README.md](docs/README.md) | Master documentation index & reading order |
| 📋 [CHANGELOG.md](CHANGELOG.md) | Release history and version highlights |
| 🎮 [docs/USAGE.md](docs/USAGE.md) | Illustrated editor guide, controls, and safe editing workflow |
| ✅ [docs/FEATURE_PARITY_MATRIX.md](docs/FEATURE_PARITY_MATRIX.md) | Complete 65/65 product feature-parity ledger |
| 🏗️ [docs/REIMPLEMENTATION_ARCHITECTURE.md](docs/REIMPLEMENTATION_ARCHITECTURE.md) | Layered system design, transactions, and controller contracts |
| 🧪 [docs/REIMPLEMENTATION_TEST_MATRIX.md](docs/REIMPLEMENTATION_TEST_MATRIX.md) | Compatibility & differential verification matrix |
| 🔬 [docs/REVERSE_ENGINEERING.md](docs/REVERSE_ENGINEERING.md) | Recovered SMW/Lunar Magic addresses, layouts, and confidence notes |
| 📝 [docs/IMPLEMENTATION_NOTES.md](docs/IMPLEMENTATION_NOTES.md) | Detailed subsystem implementation logs |
| 📦 [docs/PORTABLE_RELEASES.md](docs/PORTABLE_RELEASES.md) | Portable bundle layout, signing/hashing, and rollback launcher |

---

<a id="verification"></a>
## 🧪 Testing & Verification

### Running Focused & End-to-End Tests

```sh
# Focused crate tests
cargo test -p lm-level
cargo test -p lm-project
cargo test -p lm-native

# 12-subsystem headless SMW end-to-end editing + cold-reopen workflow
cargo test -p lm-app --test smw_end_to_end_workflow

# Full pre-push verification gate
cargo fmt --all -- --check && \
  cargo test --workspace --all-targets && \
  cargo clippy --workspace --all-targets --all-features -- -D warnings && \
  git diff --check
```

> [!NOTE]
> ROM-backed integration tests look for a legally supplied `Super Mario World (USA).sfc` at the repository root with pristine SHA-1 `6b47bb75d16514b6a476aa0c73a683a2a4c18765`. Never commit ROM images, emulator save states containing copyrighted data, or proprietary Lunar Magic files.

<details>
<summary><strong>📸 Advanced: Headless Visual-Smoke Framebuffer Captures</strong></summary>

Capture the live native GPU framebuffer directly after startup (no external screen-recording permissions required) with the opt-in `visual-smoke` feature:

```sh
LM_NATIVE_SCREENSHOT_TO=/tmp/lm-native.png \
  cargo run -p lm-native --features visual-smoke -- \
  --level 105 "Super Mario World (USA).sfc"
```

Offset the camera along the level's major axis (hexadecimal level numbers match Lunar Magic):

```sh
LM_NATIVE_SCREENSHOT_TO=/tmp/lm-cookie-mountain.png \
LM_NATIVE_PREVIEW_CAMERA_MAJOR=15 \
  cargo run -p lm-native --features visual-smoke -- \
  --level 001 "Super Mario World (USA).sfc"
```

</details>

<details>
<summary><strong>🔍 Advanced: Resumable HTML Render-Audit Contact Sheets</strong></summary>

Render a concurrent level / screen-offset / style matrix into a hashed HTML gallery:

```sh
LM_RENDER_AUDIT_JOBS=8 \
  tools/render-audit.sh /tmp/lm-render-audit "Super Mario World (USA).sfc" all 0 game

open /tmp/lm-render-audit/index.html
```

Arguments `LEVELS`, `SCREENS`, and `STYLES` accept comma-separated lists (e.g., `0,1,2` and `game,editor`). Existing PNGs are reused on reruns while the manifest and gallery regenerate.

</details>

<details>
<summary><strong>🍷 Advanced: Live Lunar Magic 3.63 Wine DIB Reference Comparison</strong></summary>

On macOS, Wine window-capture APIs can return black frames. For exact raster comparisons against Lunar Magic 3.63, build the address-authenticated 32-bit helper targeting `CreatePrimaryEditorRenderSurface` (`$0044DA20`):

```sh
i686-w64-mingw32-gcc -std=c11 -O2 -Wall -Wextra -Werror \
  tools/wine-level-dib-capture.c -o /tmp/wine-level-dib-capture.exe

wine /tmp/wine-level-dib-capture.exe \
  "Lunar Magic.exe" 'Z:\tmp\lunar-magic-level.bmp'
```

To drive Lunar Magic 3.63 through a list of levels and publish side-by-side comparison cards next to a Rust render audit:

```sh
tools/lunar-magic-reference-audit.sh \
  /tmp/lm-live-reference \
  001,002,003,100,101,102 \
  /tmp/lm-render-audit

open /tmp/lm-live-reference/index.html
```

Use `LM_WINE_EXECUTABLE` and `LM_MINGW_CC` to override the target executable or compiler.

</details>

<details>
<summary><strong>🤖 MCP Client Integration Example (<code>lm-mcp</code>)</strong></summary>

Configure any stdio MCP client (Claude Desktop, Gemini CLI, Cursor, Codex, etc.) to launch the built `lm-mcp` binary:

```json
{
  "mcpServers": {
    "lunar-magic": {
      "command": "/path/to/lm-mcp",
      "args": []
    }
  }
}
```

Every mutation passes through `lm-app` & `lm-project` revision-checked transactions with automatic checksum repair, RATS validation, full Undo/Redo, and cold-reopen verification via `verify_rom`.

</details>

---

<a id="contributing"></a>
## 🤝 Contributing

New to the codebase? Start with [docs/REIMPLEMENTATION_ARCHITECTURE.md](docs/REIMPLEMENTATION_ARCHITECTURE.md), read [`crates/lm-app/src/lib.rs`](crates/lm-app/src/lib.rs) to see the command boundary, and trace a single feature vertically from format crate → `lm-project` transaction → `lm-app` controller → `lm-native` / `lm-cli`.

- Keep changes focused with tests at the lowest meaningful layer (format, transaction, controller, and GUI routing).
- Use typed errors — never panic on malformed ROMs or external files.
- Keep revision-specific SMW addresses strictly inside `lm-profile`.
- Run `cargo fmt --all -- --check`, `cargo test --workspace --all-targets`, and strict Clippy before opening a PR.
- When reporting a bug, include your platform, Rust version, source ROM revision/SHA-1, exact command or UI action, and any behavioral difference vs. Lunar Magic 3.63.

---

<a id="license"></a>
## 📄 License

Dual-licensed under **[MIT](LICENSE-MIT)** or **[Apache-2.0](LICENSE-APACHE)** at your option.

*Nintendo assets, commercial Super Mario World ROMs, and the original Lunar Magic software are neither included in nor licensed by this repository.*
