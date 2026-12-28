use super::{LevelScreenOverlay, NativeApplication};
use eframe::egui;
use lm_app::Command;
use lm_graphics::Bgr555;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;

const FRAME_WIDTH: usize = 1280;
const FRAME_HEIGHT: usize = 800;

struct DemoStep {
    chapter: &'static str,
    caption: &'static str,
    badge: &'static str,
    hold_seconds: f32,
    milestone_png: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum DemoMode {
    #[default]
    Edit,
    Verify,
}

#[derive(Default)]
pub(super) struct DemoWalkthroughState {
    initialized: bool,
    mode: DemoMode,
    output_dir: Option<PathBuf>,
    raw_writer: Option<BufWriter<File>>,
    step_index: usize,
    settle_frames: u8,
    requested: bool,
    applied_step: Option<usize>,
    manifest_lines: Vec<String>,
    // Live handles tracked across real edits in Act 1 & Act 2
    platform_idx: Option<usize>,
    qblock_idx: Option<usize>,
    coin_idx: Option<usize>,
    pillar_idx: Option<usize>,
    koopa_idx: Option<usize>,
    level_palette_indices: (usize, usize, usize),
}

const EDIT_STEPS: &[DemoStep] = &[
    // === ACT 1: Real Level Design on Level $105 (Yoshi's Island 2) ===
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Expanded SMW ROM to 1 MiB · full Layer 1 / Sprite / Screen Exit editor view",
        badge: "OPEN ROM",
        hold_seconds: 1.0,
        milestone_png: None,
    },
    // Build & resize elevated cement platform (steps 1..7)
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Inserting Cement Block platform on Screen 0 (x=6, y=20 · width 1)",
        badge: "LIVE EDIT",
        hold_seconds: 0.24,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Resizing platform wider live (width 1 → 2 tiles)",
        badge: "LIVE EDIT",
        hold_seconds: 0.16,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Resizing platform wider live (width 2 → 3 tiles)",
        badge: "LIVE EDIT",
        hold_seconds: 0.16,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Resizing platform wider live (width 3 → 4 tiles)",
        badge: "LIVE EDIT",
        hold_seconds: 0.16,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Resizing platform wider live (width 4 → 5 tiles)",
        badge: "LIVE EDIT",
        hold_seconds: 0.16,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Resizing platform wider live (width 5 → 6 tiles)",
        badge: "LIVE EDIT",
        hold_seconds: 0.16,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Resizing platform wider live (width 6 → 7 tiles)",
        badge: "LIVE EDIT",
        hold_seconds: 0.26,
        milestone_png: None,
    },
    // Drag-reposition platform smoothly (steps 8..11)
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Repositioning elevated platform smoothly (x=7, y=19)",
        badge: "DRAG MOVE",
        hold_seconds: 0.20,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Repositioning elevated platform smoothly (x=8, y=19)",
        badge: "DRAG MOVE",
        hold_seconds: 0.20,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Repositioning elevated platform smoothly (x=8, y=18)",
        badge: "DRAG MOVE",
        hold_seconds: 0.35,
        milestone_png: None,
    },
    // Live Undo -> Redo (steps 11..12)
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Ctrl+Z Undo · platform snaps cleanly back to previous position",
        badge: "UNDO / REDO",
        hold_seconds: 0.45,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Ctrl+Y Redo · re-applying platform placement cleanly",
        badge: "UNDO / REDO",
        hold_seconds: 0.45,
        milestone_png: None,
    },
    // Insert & grow ? Question Block row (steps 13..17)
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Placing ? Question Block row above platform (width 1)",
        badge: "LIVE EDIT",
        hold_seconds: 0.20,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Extending ? Question Block row live (width 2)",
        badge: "LIVE EDIT",
        hold_seconds: 0.16,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Extending ? Question Block row live (width 3)",
        badge: "LIVE EDIT",
        hold_seconds: 0.16,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Extending ? Question Block row live (width 4)",
        badge: "LIVE EDIT",
        hold_seconds: 0.16,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Extending ? Question Block row live (width 5)",
        badge: "LIVE EDIT",
        hold_seconds: 0.28,
        milestone_png: None,
    },
    // Insert & grow Golden Coin row (steps 18..22)
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Placing Golden Coin arc above ? blocks (width 1)",
        badge: "LIVE EDIT",
        hold_seconds: 0.18,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Extending Golden Coin arc live (width 2)",
        badge: "LIVE EDIT",
        hold_seconds: 0.15,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Extending Golden Coin arc live (width 3)",
        badge: "LIVE EDIT",
        hold_seconds: 0.15,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Extending Golden Coin arc live (width 4)",
        badge: "LIVE EDIT",
        hold_seconds: 0.15,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Extending Golden Coin arc live (width 5)",
        badge: "LIVE EDIT",
        hold_seconds: 0.28,
        milestone_png: None,
    },
    // Build 3-step Turn Block staircase (steps 23..25)
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Building Yellow Turn Block staircase · step 1",
        badge: "LIVE EDIT",
        hold_seconds: 0.22,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Building Yellow Turn Block staircase · step 2",
        badge: "LIVE EDIT",
        hold_seconds: 0.22,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Building Yellow Turn Block staircase · step 3",
        badge: "LIVE EDIT",
        hold_seconds: 0.26,
        milestone_png: None,
    },
    // Build 2-wide vertical stone pillar growing taller (steps 26..29)
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Placing 2-wide stone pillar on right edge (height 1)",
        badge: "LIVE EDIT",
        hold_seconds: 0.18,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Growing stone pillar height live (height 2)",
        badge: "LIVE EDIT",
        hold_seconds: 0.18,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Growing stone pillar height live (height 3)",
        badge: "LIVE EDIT",
        hold_seconds: 0.18,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Growing stone pillar height live (height 4)",
        badge: "LIVE EDIT",
        hold_seconds: 0.28,
        milestone_png: None,
    },
    // Place & drag Green Koopa + Red Koopa + Rex + P-Switch (steps 30..36)
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Placing Green Koopa Troopa ($04) on Screen 0",
        badge: "SPRITE EDIT",
        hold_seconds: 0.24,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Dragging Green Koopa onto elevated platform (x=9, y=17)",
        badge: "SPRITE EDIT",
        hold_seconds: 0.20,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Dragging Green Koopa onto elevated platform (x=10, y=17)",
        badge: "SPRITE EDIT",
        hold_seconds: 0.20,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Dragging Green Koopa onto elevated platform (x=11, y=17)",
        badge: "SPRITE EDIT",
        hold_seconds: 0.26,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Placing Red Koopa Troopa ($06) guarding the stone pillar",
        badge: "SPRITE EDIT",
        hold_seconds: 0.28,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Placing Rex ($AB) & P-Switch ($3E) near Turn Block staircase",
        badge: "SPRITE EDIT",
        hold_seconds: 0.55,
        milestone_png: Some("preview_act1_level_edited.png"),
    },
    // Commit Level $105 + Live Game-Pixel Animation Preview (steps 36..41)
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Committed Level $105 to ROM · valid RATS block & SNES checksum",
        badge: "COMMITTED",
        hold_seconds: 0.85,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Game-pixel preview · live SNES animated coins & ? blocks on our custom stage",
        badge: "LIVE PREVIEW",
        hold_seconds: 0.24,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Game-pixel preview · live SNES animated coins & ? blocks on our custom stage",
        badge: "LIVE PREVIEW",
        hold_seconds: 0.24,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Game-pixel preview · live SNES animated coins & ? blocks on our custom stage",
        badge: "LIVE PREVIEW",
        hold_seconds: 0.24,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Game-pixel preview · live SNES animated coins & ? blocks on our custom stage",
        badge: "LIVE PREVIEW",
        hold_seconds: 0.24,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 1 · Level Design ($105 Yoshi's Island 2)",
        caption: "Game-pixel preview · live SNES animated coins & ? blocks on our custom stage",
        badge: "LIVE PREVIEW",
        hold_seconds: 0.65,
        milestone_png: None,
    },
    // === ACT 2: Live 8x8 Graphics Painting, Map16 Editing & Palette Modding ===
    // 8x8 Tile Painter on GFX14 (steps 42..51)
    DemoStep {
        chapter: "Act 2 · 8×8 Tile Graphics Painter (GFX14)",
        caption: "Opened GFX14 tile $20 in 8×8 pixel painter (Lunar Magic 16-color palette)",
        badge: "GFX EDITOR",
        hold_seconds: 0.65,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 2 · 8×8 Tile Graphics Painter (GFX14)",
        caption: "Painting custom 8×8 star emblem · clearing tile base",
        badge: "PIXEL PAINT",
        hold_seconds: 0.20,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 2 · 8×8 Tile Graphics Painter (GFX14)",
        caption: "Painting custom 8×8 star emblem · outer border frame",
        badge: "PIXEL PAINT",
        hold_seconds: 0.22,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 2 · 8×8 Tile Graphics Painter (GFX14)",
        caption: "Painting custom 8×8 star emblem · crimson diamond ring",
        badge: "PIXEL PAINT",
        hold_seconds: 0.22,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 2 · 8×8 Tile Graphics Painter (GFX14)",
        caption: "Painting custom 8×8 star emblem · golden cross arms",
        badge: "PIXEL PAINT",
        hold_seconds: 0.22,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 2 · 8×8 Tile Graphics Painter (GFX14)",
        caption: "Painting custom 8×8 star emblem · bright core highlight",
        badge: "PIXEL PAINT",
        hold_seconds: 0.35,
        milestone_png: Some("preview_act2_gfx_painted.png"),
    },
    DemoStep {
        chapter: "Act 2 · 8×8 Tile Graphics Painter (GFX14)",
        caption: "Committed edited GFX14 tile sheet directly to ROM",
        badge: "COMMITTED",
        hold_seconds: 0.70,
        milestone_png: None,
    },
    // Map16 Live Quadrant & Acts-Like Editing (steps 49..54)
    DemoStep {
        chapter: "Act 2 · Map16 Tile Editor (Page 00)",
        caption: "Opened Map16 Page 00 · selected 16×16 tile $0025",
        badge: "MAP16 EDIT",
        hold_seconds: 0.55,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 2 · Map16 Tile Editor (Page 00)",
        caption: "Editing Top-Left 8×8 quadrant · tile & palette swap",
        badge: "MAP16 EDIT",
        hold_seconds: 0.25,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 2 · Map16 Tile Editor (Page 00)",
        caption: "Editing Top-Right 8×8 quadrant · enabling X-Flip symmetry",
        badge: "MAP16 EDIT",
        hold_seconds: 0.25,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 2 · Map16 Tile Editor (Page 00)",
        caption: "Editing Bottom-Left & Bottom-Right quadrants · updating 16×16 tile live",
        badge: "MAP16 EDIT",
        hold_seconds: 0.28,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 2 · Map16 Tile Editor (Page 00)",
        caption: "Setting Acts-Like = $0130 (solid cement physics) & committing Map16 to ROM",
        badge: "COMMITTED",
        hold_seconds: 0.75,
        milestone_png: None,
    },
    // Shared Palette Recoloring -> Immediate Live Level $105 Transformation! (steps 54..64)
    DemoStep {
        chapter: "Act 2 · Live Palette Modding (5-Bit SNES & OKLab)",
        caption: "Opened Shared Palette Editor · targeting Level $105 Sky ($00), Hills ($08–$13) & Grass ($78–$83)",
        badge: "PALETTE EDIT",
        hold_seconds: 0.75,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 2 · Live Palette Modding (5-Bit SNES & OKLab)",
        caption: "Shifting Sky / Backdrop color ($00) toward warm dusk orange",
        badge: "PALETTE EDIT",
        hold_seconds: 0.28,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 2 · Live Palette Modding (5-Bit SNES & OKLab)",
        caption: "Shifting Sky / Backdrop color ($00) to Golden Sunset Peach ($2E9F)",
        badge: "PALETTE EDIT",
        hold_seconds: 0.35,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 2 · Live Palette Modding (5-Bit SNES & OKLab)",
        caption: "OKLab-interpolating BG Hills ($08 → $13) to Deep Twilight Violet & Coral",
        badge: "OKLAB GRADIENT",
        hold_seconds: 0.45,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 2 · Live Palette Modding (5-Bit SNES & OKLab)",
        caption: "OKLab-interpolating FG Grass & Ground ($78 → $83) to Autumn Crimson & Gold",
        badge: "OKLAB GRADIENT",
        hold_seconds: 0.55,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 2 · Live Palette Modding (5-Bit SNES & OKLab)",
        caption: "Committed custom Sunset palette to ROM!",
        badge: "COMMITTED",
        hold_seconds: 0.55,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 2 · Live Level Transformation Result",
        caption: "Level $105 IMMEDIATELY re-rendered with our Sunset palette + custom stage edits!",
        badge: "LIVE RESULT",
        hold_seconds: 1.5,
        milestone_png: Some("preview_act2_sunset_level.png"),
    },
    // === ACT 3: Real Playable Overworld Editing ===
    DemoStep {
        chapter: "Act 3 · Playable Overworld (Layer 2 Terrain Brush)",
        caption: "Opened Playable Overworld · aiming at open sea beside Yoshi's Island",
        badge: "OVERWORLD",
        hold_seconds: 0.80,
        milestone_png: None,
    },
    // Paint a brand new island in the ocean tile-by-tile (steps 62..71)
    DemoStep {
        chapter: "Act 3 · Playable Overworld (Layer 2 Terrain Brush)",
        caption: "Eyedropped SMW grass tile · painting new island north row (8×8 brush)",
        badge: "TERRAIN PAINT",
        hold_seconds: 0.22,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Playable Overworld (Layer 2 Terrain Brush)",
        caption: "Painting new island terrain row 2 out of the ocean",
        badge: "TERRAIN PAINT",
        hold_seconds: 0.22,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Playable Overworld (Layer 2 Terrain Brush)",
        caption: "Painting new island terrain row 3 out of the ocean",
        badge: "TERRAIN PAINT",
        hold_seconds: 0.22,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Playable Overworld (Layer 2 Terrain Brush)",
        caption: "Painting new island terrain row 4 out of the ocean",
        badge: "TERRAIN PAINT",
        hold_seconds: 0.22,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Playable Overworld (Layer 2 Terrain Brush)",
        caption: "Painting new island terrain row 5 · shaping custom landmass",
        badge: "TERRAIN PAINT",
        hold_seconds: 0.22,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Playable Overworld (Layer 2 Terrain Brush)",
        caption: "Finishing new island coastline row 6 on Layer 2",
        badge: "TERRAIN PAINT",
        hold_seconds: 0.35,
        milestone_png: None,
    },
    // Switch to Layer 1 & paint paths + Fortress Castle + Undo/Redo (steps 68..76)
    DemoStep {
        chapter: "Act 3 · Playable Overworld (Layer 1 Paths & Castle)",
        caption: "Switched to Layer 1 (16×16) · placing walking path tile 1 across ocean",
        badge: "PATH PAINT",
        hold_seconds: 0.22,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Playable Overworld (Layer 1 Paths & Castle)",
        caption: "Placing walking path tile 2 toward our new island",
        badge: "PATH PAINT",
        hold_seconds: 0.22,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Playable Overworld (Layer 1 Paths & Castle)",
        caption: "Placing walking path tile 3 connecting onto our new island",
        badge: "PATH PAINT",
        hold_seconds: 0.22,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Playable Overworld (Layer 1 Paths & Castle)",
        caption: "Placing new Level Dot / Stage Node ($0058) right on the custom island!",
        badge: "LEVEL NODE",
        hold_seconds: 0.35,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Playable Overworld (Layer 1 Paths & Castle)",
        caption: "Overworld Undo · reverting island stage node cleanly",
        badge: "UNDO / REDO",
        hold_seconds: 0.42,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Playable Overworld (Layer 1 Paths & Castle)",
        caption: "Overworld Redo · restoring custom island stage node",
        badge: "UNDO / REDO",
        hold_seconds: 0.42,
        milestone_png: None,
    },
    // Custom $1C00 Overworld Palette Live Recoloring + Events + Commit (steps 74..80)
    DemoStep {
        chapter: "Act 3 · Custom $1C00 Overworld Palettes",
        caption: "Enabled Custom $1C00 Palettes · previewing Cloudy Sky theme live",
        badge: "$1C00 PALETTE",
        hold_seconds: 0.45,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Custom $1C00 Overworld Palettes",
        caption: "Applying Rockets Red/Gold theme live across Main Map",
        badge: "$1C00 PALETTE",
        hold_seconds: 0.45,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Custom $1C00 Overworld Palettes",
        caption: "Applying Golden Autumn theme live · matching our Sunset Island hack!",
        badge: "$1C00 PALETTE",
        hold_seconds: 0.55,
        milestone_png: Some("preview_act3_overworld_edited.png"),
    },
    DemoStep {
        chapter: "Act 3 · Live Overworld Event Simulation",
        caption: "Simulating 0 → 50 completed events · verifying paths & bridges around custom island",
        badge: "EVENTS 50/115",
        hold_seconds: 0.45,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Live Overworld Event Simulation",
        caption: "Simulating 115 / 115 events · full world unlocked cleanly",
        badge: "EVENTS 115/115",
        hold_seconds: 0.55,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Playable Overworld Commit",
        caption: "Committed Layer 2 island, Layer 1 paths & $1C00 custom palettes to ROM!",
        badge: "COMMITTED",
        hold_seconds: 0.75,
        milestone_png: None,
    },
    // Live Level Name Typing & Commit (steps 80..87)
    DemoStep {
        chapter: "Act 3 · Live Overworld Level Name Editing",
        caption: "Selected Level $105 ('YOSHI'S ISLAND 2') in Level Names Editor",
        badge: "TEXT EDIT",
        hold_seconds: 0.50,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Live Overworld Level Name Editing",
        caption: "Typing new level name live: \"YOSHI \"",
        badge: "TEXT EDIT",
        hold_seconds: 0.22,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Live Overworld Level Name Editing",
        caption: "Typing new level name live: \"YOSHI SUN\"",
        badge: "TEXT EDIT",
        hold_seconds: 0.22,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Live Overworld Level Name Editing",
        caption: "Typing new level name live: \"YOSHI SUNSET\"",
        badge: "TEXT EDIT",
        hold_seconds: 0.22,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Live Overworld Level Name Editing",
        caption: "Typing new level name live: \"YOSHI SUNSET 1\" (live 19-tile SMW font strip)",
        badge: "TEXT EDIT",
        hold_seconds: 0.40,
        milestone_png: Some("preview_act3_level_name.png"),
    },
    DemoStep {
        chapter: "Act 3 · Live Overworld Level Name Editing",
        caption: "Committed Level Name \"YOSHI SUNSET 1\" to ROM!",
        badge: "COMMITTED",
        hold_seconds: 0.55,
        milestone_png: None,
    },
    // Live Overworld Welcome Message Typing & Commit (steps 86..91)
    DemoStep {
        chapter: "Act 3 · Live Overworld Message Editing",
        caption: "Opened Message #0 in Overworld Messages Editor (8×18 SMW glyph canvas)",
        badge: "TEXT EDIT",
        hold_seconds: 0.45,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Live Overworld Message Editing",
        caption: "Writing line 1 live: \"WELCOME TO YOSHI\"",
        badge: "TEXT EDIT",
        hold_seconds: 0.28,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Live Overworld Message Editing",
        caption: "Writing line 2 live: \"SUNSET ISLAND!\"",
        badge: "TEXT EDIT",
        hold_seconds: 0.28,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Live Overworld Message Editing",
        caption: "Writing line 3 live: \"BUILT IN RUST LM!\"",
        badge: "TEXT EDIT",
        hold_seconds: 0.45,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 3 · Live Overworld Message Editing",
        caption: "Committed custom Overworld Message #0 to ROM!",
        badge: "COMMITTED",
        hold_seconds: 0.55,
        milestone_png: None,
    },
    // === ACT 4: Title Screen Layer 3 Painting, Boss Message & 60fps Recording ===
    DemoStep {
        chapter: "Act 4 · Title Screen Layer 3 Live Painting",
        caption: "Opened SMW Title Screen Layer 3 (GFX28–GFX2B) with Paint Mode active",
        badge: "TITLE LAYER 3",
        hold_seconds: 0.65,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 4 · Title Screen Layer 3 Live Painting",
        caption: "Painting decorative 2bpp border tiles directly on Title Screen (left)",
        badge: "TILE PAINT",
        hold_seconds: 0.24,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 4 · Title Screen Layer 3 Live Painting",
        caption: "Painting decorative 2bpp border tiles directly on Title Screen (center)",
        badge: "TILE PAINT",
        hold_seconds: 0.24,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 4 · Title Screen Layer 3 Live Painting",
        caption: "Painting decorative 2bpp border tiles directly on Title Screen (right)",
        badge: "TILE PAINT",
        hold_seconds: 0.35,
        milestone_png: Some("preview_act4_title_painted.png"),
    },
    DemoStep {
        chapter: "Act 4 · Title Screen Layer 3 Live Painting",
        caption: "Committed custom Title Screen Layer 3 tilemap to ROM!",
        badge: "COMMITTED",
        hold_seconds: 0.55,
        milestone_png: None,
    },
    // Boss Sequence Message Live Edit + Commit (steps 96..99)
    DemoStep {
        chapter: "Act 4 · Boss Sequence Message Editing",
        caption: "Opened Castle #1 Victory Text in Boss Sequence Messages Editor (8×24)",
        badge: "BOSS TEXT",
        hold_seconds: 0.45,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 4 · Boss Sequence Message Editing",
        caption: "Rewriting Castle #1 victory text live on SMW 8×24 glyph grid",
        badge: "TEXT EDIT",
        hold_seconds: 0.55,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 4 · Boss Sequence Message Editing",
        caption: "Committed custom Castle #1 Boss Message to ROM!",
        badge: "COMMITTED",
        hold_seconds: 0.55,
        milestone_png: None,
    },
    // Title Screen Recording 60fps Timeline Authoring over Level $0C7 (steps 99..104)
    DemoStep {
        chapter: "Act 4 · 60fps Title Recording Timeline",
        caption: "Opened Title Screen Recording over live Level $0C7 · step 1 (+30f idle)",
        badge: "TIMELINE",
        hold_seconds: 0.45,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 4 · 60fps Title Recording Timeline",
        caption: "Appending Mario run & jump steps (+60f R+Y · +20f R+Y+B)",
        badge: "TIMELINE",
        hold_seconds: 0.32,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 4 · 60fps Title Recording Timeline",
        caption: "Appending spin-jump & sprint finish (+40f R+Y · +24f R+Y+A · +48f R+Y)",
        badge: "TIMELINE",
        hold_seconds: 0.45,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 4 · 60fps Title Recording Timeline",
        caption: "Committed 60fps Title Recording payload to ROM!",
        badge: "COMMITTED",
        hold_seconds: 0.55,
        milestone_png: None,
    },
    // Save 1 MiB ROM to disk! (step 103)
    DemoStep {
        chapter: "Act 4 · Atomic Save to 1 MiB .SFC ROM",
        caption: "Saved complete hacked 1 MiB ROM to disk (valid SNES checksum & RATS blocks)",
        badge: "SAVED 1 MiB",
        hold_seconds: 1.0,
        milestone_png: None,
    },
];

const VERIFY_STEPS: &[DemoStep] = &[
    DemoStep {
        chapter: "Act 5 · Cold Reopen Verification (Fresh Process)",
        caption: "Cold-reopened saved 1 MiB ROM · Level $105 custom Sunset palette & stage intact!",
        badge: "VERIFIED REOPEN",
        hold_seconds: 1.6,
        milestone_png: Some("preview_act5_reopen_level.png"),
    },
    DemoStep {
        chapter: "Act 5 · Cold Reopen Verification (Fresh Process)",
        caption: "Cold-reopened Playable Overworld · Layer 2 island, Layer 1 paths & $1C00 palette intact!",
        badge: "VERIFIED REOPEN",
        hold_seconds: 1.6,
        milestone_png: Some("preview_act5_reopen_overworld.png"),
    },
    DemoStep {
        chapter: "Act 5 · Cold Reopen Verification (Fresh Process)",
        caption: "Cold-reopened Level Names · \"YOSHI SUNSET 1\" persisted cleanly on Level $105!",
        badge: "VERIFIED REOPEN",
        hold_seconds: 1.3,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 5 · Cold Reopen Verification (Fresh Process)",
        caption: "Cold-reopened Messages · \"WELCOME TO YOSHI / SUNSET ISLAND!\" persisted cleanly!",
        badge: "VERIFIED REOPEN",
        hold_seconds: 1.3,
        milestone_png: None,
    },
    DemoStep {
        chapter: "Act 5 · Cold Reopen Verification (Fresh Process)",
        caption: "Cold-reopened Title Screen Layer 3 · custom painted 2bpp logo persisted cleanly!",
        badge: "VERIFIED REOPEN",
        hold_seconds: 1.4,
        milestone_png: None,
    },
];

fn write_downsampled_rgba(
    image: &egui::ColorImage,
    writer: &mut BufWriter<File>,
) -> Result<(), String> {
    let src_w = image.size[0];
    let src_h = image.size[1];
    let mut row_buf = vec![0_u8; FRAME_WIDTH * 4];
    for dst_y in 0..FRAME_HEIGHT {
        let sy = (dst_y * src_h) / FRAME_HEIGHT;
        for dst_x in 0..FRAME_WIDTH {
            let sx = (dst_x * src_w) / FRAME_WIDTH;
            // Average 2x2 block when capturing Retina 2560x1600 -> 1280x800 for razor-sharp text
            let [r, g, b, a] = if src_w == FRAME_WIDTH * 2 && src_h == FRAME_HEIGHT * 2 {
                let bx = dst_x * 2;
                let by = dst_y * 2;
                let p00 = image.pixels[by * src_w + bx].to_srgba_unmultiplied();
                let p10 = image.pixels[by * src_w + bx + 1].to_srgba_unmultiplied();
                let p01 = image.pixels[(by + 1) * src_w + bx].to_srgba_unmultiplied();
                let p11 = image.pixels[(by + 1) * src_w + bx + 1].to_srgba_unmultiplied();
                [
                    ((u16::from(p00[0])
                        + u16::from(p10[0])
                        + u16::from(p01[0])
                        + u16::from(p11[0]))
                        / 4) as u8,
                    ((u16::from(p00[1])
                        + u16::from(p10[1])
                        + u16::from(p01[1])
                        + u16::from(p11[1]))
                        / 4) as u8,
                    ((u16::from(p00[2])
                        + u16::from(p10[2])
                        + u16::from(p01[2])
                        + u16::from(p11[2]))
                        / 4) as u8,
                    255,
                ]
            } else {
                let p = image.pixels[sy * src_w + sx].to_srgba_unmultiplied();
                [p[0], p[1], p[2], 255]
            };
            let off = dst_x * 4;
            row_buf[off] = r;
            row_buf[off + 1] = g;
            row_buf[off + 2] = b;
            row_buf[off + 3] = a;
        }
        writer
            .write_all(&row_buf)
            .map_err(|error| format!("write raw frame failed: {error}"))?;
    }
    Ok(())
}

impl NativeApplication {
    pub(super) fn advance_demo_walkthrough(&mut self, context: &egui::Context) -> bool {
        if !self.demo_walkthrough.initialized {
            self.demo_walkthrough.initialized = true;
            if let Ok(dir) = std::env::var("LM_NATIVE_DEMO_DIR") {
                let path = PathBuf::from(dir);
                if std::fs::create_dir_all(&path).is_ok() {
                    let mode = match std::env::var("LM_NATIVE_DEMO_MODE").as_deref() {
                        Ok("verify") => DemoMode::Verify,
                        _ => DemoMode::Edit,
                    };
                    self.demo_walkthrough.mode = mode;
                    let raw_name = match mode {
                        DemoMode::Edit => "frames_edit.rgba",
                        DemoMode::Verify => "frames_verify.rgba",
                    };
                    if let Ok(file) = File::create(path.join(raw_name)) {
                        self.demo_walkthrough.raw_writer =
                            Some(BufWriter::with_capacity(4 * 1024 * 1024, file));
                        self.demo_walkthrough.output_dir = Some(path);
                        self.recovery_store.discard_pending();
                    }
                }
            }
        }
        let Some(output_dir) = self.demo_walkthrough.output_dir.clone() else {
            return false;
        };
        if self.recovery_store.pending_snapshot().is_some() {
            self.recovery_store.discard_pending();
        }

        let steps = match self.demo_walkthrough.mode {
            DemoMode::Edit => EDIT_STEPS,
            DemoMode::Verify => VERIFY_STEPS,
        };

        // 1. Check if a requested screenshot just arrived.
        let screenshot = context.input(|input| {
            input.events.iter().find_map(|event| {
                let egui::Event::Screenshot {
                    user_data, image, ..
                } = event
                else {
                    return None;
                };
                user_data
                    .data
                    .as_deref()
                    .and_then(|data| data.downcast_ref::<String>())
                    .filter(|marker| marker.as_str() == "lm-native-demo-frame")
                    .map(|_| image.clone())
            })
        });

        if let Some(image) = screenshot {
            let idx = self.demo_walkthrough.step_index;
            let step = &steps[idx];
            if let Some(writer) = self.demo_walkthrough.raw_writer.as_mut()
                && let Err(error) = write_downsampled_rgba(&image, writer)
            {
                eprintln!("demo raw frame {idx} write failed: {error}");
                #[allow(clippy::exit)]
                std::process::exit(1);
            }
            if let Some(png_name) = step.milestone_png {
                let png_path = output_dir.join(png_name);
                let _ = std::fs::remove_file(&png_path);
                let _ = super::save_visual_smoke_image(&image, &png_path.to_string_lossy());
            }
            let raw_file = match self.demo_walkthrough.mode {
                DemoMode::Edit => "frames_edit.rgba",
                DemoMode::Verify => "frames_verify.rgba",
            };
            self.demo_walkthrough.manifest_lines.push(format!(
                "{raw_file}\t{idx}\t{}\t{}\t{}\t{}",
                step.hold_seconds, step.badge, step.chapter, step.caption
            ));
            eprintln!(
                "[demo {:?} {}/{}] [{}] {} — {}",
                self.demo_walkthrough.mode,
                idx + 1,
                steps.len(),
                step.badge,
                step.chapter,
                step.caption
            );
            self.demo_walkthrough.step_index += 1;
            self.demo_walkthrough.settle_frames = 0;
            self.demo_walkthrough.requested = false;
            self.demo_walkthrough.applied_step = None;

            if self.demo_walkthrough.step_index >= steps.len() {
                if let Some(mut writer) = self.demo_walkthrough.raw_writer.take() {
                    let _ = writer.flush();
                }
                self.recovery_store.discard_pending();
                let manifest_name = match self.demo_walkthrough.mode {
                    DemoMode::Edit => "manifest_edit.tsv",
                    DemoMode::Verify => "manifest_verify.tsv",
                };
                let manifest = self.demo_walkthrough.manifest_lines.join("\n") + "\n";
                let _ = std::fs::write(output_dir.join(manifest_name), manifest);
                eprintln!(
                    "[demo {:?}] finished all {} frames cleanly!",
                    self.demo_walkthrough.mode,
                    steps.len()
                );
                #[allow(clippy::exit)]
                std::process::exit(0);
            }
        }

        // 2. Apply state transition for the current step once.
        let step_idx = self.demo_walkthrough.step_index;
        if self.demo_walkthrough.applied_step != Some(step_idx) {
            match self.demo_walkthrough.mode {
                DemoMode::Edit => self.apply_edit_step(step_idx, context),
                DemoMode::Verify => self.apply_verify_step(step_idx, context),
            }
            self.demo_walkthrough.applied_step = Some(step_idx);
            self.demo_walkthrough.settle_frames = 0;
        }

        // 3. Let egui settle 3 frames, applying GFX palette on frame 2 after load().
        self.demo_walkthrough.settle_frames = self.demo_walkthrough.settle_frames.saturating_add(1);
        if self.demo_walkthrough.mode == DemoMode::Edit
            && self.demo_walkthrough.settle_frames == 2
            && step_idx == 42
        {
            self.vanilla_graphics_editor.demo_configure(0x20);
        }
        if self.demo_walkthrough.settle_frames >= 3 && !self.demo_walkthrough.requested {
            self.demo_walkthrough.requested = true;
            context.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(
                "lm-native-demo-frame".to_owned(),
            )));
        }
        context.request_repaint();
        true
    }

    fn demo_close_floating_editors(&mut self) {
        self.rom_map16_editor.demo_close();
        self.rom_shared_palette_editor.demo_close();
        self.rom_secondary_exit_editor.demo_close();
        self.rom_overworld_level_name_editor.demo_close();
        self.rom_overworld_message_editor.demo_close();
        self.rom_overworld_player_start_editor.demo_close();
        self.rom_overworld_event_number_editor.demo_close();
        self.rom_title_tilemap_editor.demo_close();
        self.rom_credits_tilemap_editor.demo_close();
        self.rom_boss_sequence_editor.demo_close();
        self.rom_title_recording_editor.demo_close();
        self.effects.error = None;
    }

    #[allow(clippy::too_many_lines)]
    fn apply_edit_step(&mut self, step: usize, context: &egui::Context) {
        match step {
            // === ACT 1: Level $105 Real Construction ===
            0 => {
                let _ = self.try_dispatch(context, Command::SelectLevel(0x105));
                if let Some(expand) = self.vanilla_level_editor.demo_expand_rom_command(&self.app) {
                    let _ = self.try_dispatch(context, expand);
                }
                self.level_view_visibility = super::LevelViewVisibility::default();
                self.level_view_visibility.tile_grid = true;
                self.level_view_visibility.screen_overlay = LevelScreenOverlay::ScreenExits;
                self.vanilla_level_editor
                    .demo_configure_view(false, true, 0);
            }
            // Insert cement platform & resize width 1 -> 7
            1 => {
                self.demo_walkthrough.platform_idx = self
                    .vanilla_level_editor
                    .demo_insert_object_at(0x0d, 0x00, 0, 6, 20);
            }
            2..=7 => {
                if let Some(idx) = self.demo_walkthrough.platform_idx {
                    self.vanilla_level_editor
                        .demo_resize_object(idx, (step - 1) as u8);
                }
            }
            // Smooth drag-move platform
            8 => {
                if let Some(idx) = self.demo_walkthrough.platform_idx {
                    self.vanilla_level_editor.demo_move_object(idx, 0, 7, 19);
                }
            }
            9 => {
                if let Some(idx) = self.demo_walkthrough.platform_idx {
                    self.vanilla_level_editor.demo_move_object(idx, 0, 8, 19);
                }
            }
            10 => {
                if let Some(idx) = self.demo_walkthrough.platform_idx {
                    self.vanilla_level_editor.demo_move_object(idx, 0, 8, 18);
                }
            }
            // Undo -> Redo
            11 => self.vanilla_level_editor.demo_undo(),
            12 => self.vanilla_level_editor.demo_redo(),
            // ? Question Block row width 1 -> 5
            13 => {
                self.demo_walkthrough.qblock_idx = self
                    .vanilla_level_editor
                    .demo_insert_object_at(0x0a, 0x00, 0, 9, 15);
            }
            14..=17 => {
                if let Some(idx) = self.demo_walkthrough.qblock_idx {
                    self.vanilla_level_editor
                        .demo_resize_object(idx, (step - 13) as u8);
                }
            }
            // Golden Coin arc width 1 -> 5
            18 => {
                self.demo_walkthrough.coin_idx = self
                    .vanilla_level_editor
                    .demo_insert_object_at(0x05, 0x00, 0, 9, 13);
            }
            19..=22 => {
                if let Some(idx) = self.demo_walkthrough.coin_idx {
                    self.vanilla_level_editor
                        .demo_resize_object(idx, (step - 18) as u8);
                }
            }
            // 3-step Turn Block staircase
            23 => {
                let _ = self
                    .vanilla_level_editor
                    .demo_insert_object_at(0x09, 0x00, 0, 5, 21);
            }
            24 => {
                let _ = self
                    .vanilla_level_editor
                    .demo_insert_object_at(0x09, 0x00, 0, 6, 20);
            }
            25 => {
                let _ = self
                    .vanilla_level_editor
                    .demo_insert_object_at(0x09, 0x00, 0, 7, 19);
            }
            // 2-wide Stone Pillar growing height 1 -> 4
            26 => {
                self.demo_walkthrough.pillar_idx = self
                    .vanilla_level_editor
                    .demo_insert_object_at(0x0d, 0x01, 0, 14, 19);
            }
            27 => {
                if let Some(idx) = self.demo_walkthrough.pillar_idx {
                    self.vanilla_level_editor.demo_resize_object(idx, 0x11);
                }
            }
            28 => {
                if let Some(idx) = self.demo_walkthrough.pillar_idx {
                    self.vanilla_level_editor.demo_resize_object(idx, 0x21);
                }
            }
            29 => {
                if let Some(idx) = self.demo_walkthrough.pillar_idx {
                    self.vanilla_level_editor.demo_resize_object(idx, 0x31);
                }
            }
            // Place & slide Green Koopa + Red Koopa + Rex + P-Switch
            30 => {
                self.demo_walkthrough.koopa_idx =
                    self.vanilla_level_editor.demo_insert_sprite(0x04, 0, 8, 17);
            }
            31 => {
                if let Some(idx) = self.demo_walkthrough.koopa_idx {
                    self.vanilla_level_editor
                        .demo_move_sprite(idx, 0x04, 0, 9, 17);
                }
            }
            32 => {
                if let Some(idx) = self.demo_walkthrough.koopa_idx {
                    self.vanilla_level_editor
                        .demo_move_sprite(idx, 0x04, 0, 10, 17);
                }
            }
            33 => {
                if let Some(idx) = self.demo_walkthrough.koopa_idx {
                    self.vanilla_level_editor
                        .demo_move_sprite(idx, 0x04, 0, 11, 17);
                }
            }
            34 => {
                let _ = self
                    .vanilla_level_editor
                    .demo_insert_sprite(0x06, 0, 14, 18);
            }
            35 => {
                let _ = self.vanilla_level_editor.demo_insert_sprite(0xab, 0, 4, 21);
                let _ = self
                    .vanilla_level_editor
                    .demo_insert_sprite(0x3e, 0, 11, 14);
            }
            // Commit Level $105 to ROM
            36 => {
                if let Ok(Some(cmd)) = self.vanilla_level_editor.demo_prepare_commit(&self.app) {
                    let _ = self.try_dispatch(context, cmd);
                }
                self.renderer.invalidate();
            }
            // Live Game-Pixel Animation Preview on our edited Level $105
            37..=41 => {
                self.level_view_visibility.tile_grid = false;
                self.level_view_visibility.screen_overlay = LevelScreenOverlay::None;
                self.vanilla_level_editor.toolbar_animation_step();
                self.vanilla_level_editor.demo_configure_view(
                    true,
                    false,
                    ((step - 37) as i16) * 2,
                );
            }
            // === ACT 2: Live 8x8 Graphics Painter, Map16 Editor & Shared Palette ===
            42 => {
                let _ = self.try_dispatch(context, Command::ShowGraphics(0x14));
            }
            43 => {
                // Clear tile to deep navy (color 4)
                let mut strokes = Vec::with_capacity(64);
                for y in 0..8 {
                    for x in 0..8 {
                        strokes.push((x, y, 4));
                    }
                }
                self.vanilla_graphics_editor.demo_paint_pixels(&strokes);
            }
            44 => {
                // Crisp outer frame in bright cyan (color 6)
                let mut strokes = Vec::new();
                for i in 0..8 {
                    strokes.push((i, 0, 6));
                    strokes.push((i, 7, 6));
                    strokes.push((0, i, 6));
                    strokes.push((7, i, 6));
                }
                self.vanilla_graphics_editor.demo_paint_pixels(&strokes);
            }
            45 => {
                // Crimson diamond ring (color 15)
                self.vanilla_graphics_editor.demo_paint_pixels(&[
                    (3, 1, 15),
                    (4, 1, 15),
                    (2, 2, 15),
                    (5, 2, 15),
                    (1, 3, 15),
                    (6, 3, 15),
                    (1, 4, 15),
                    (6, 4, 15),
                    (2, 5, 15),
                    (5, 5, 15),
                    (3, 6, 15),
                    (4, 6, 15),
                ]);
            }
            46 => {
                // Golden star arms (color 10)
                self.vanilla_graphics_editor.demo_paint_pixels(&[
                    (3, 2, 10),
                    (4, 2, 10),
                    (2, 3, 10),
                    (5, 3, 10),
                    (2, 4, 10),
                    (5, 4, 10),
                    (3, 5, 10),
                    (4, 5, 10),
                ]);
            }
            47 => {
                // Bright white core highlight (color 1)
                self.vanilla_graphics_editor.demo_paint_pixels(&[
                    (3, 3, 1),
                    (4, 3, 1),
                    (3, 4, 1),
                    (4, 4, 1),
                ]);
            }
            48 => {
                if let Ok(cmd) = self.vanilla_graphics_editor.demo_prepare_commit(&self.app) {
                    let _ = self.try_dispatch(context, cmd);
                }
                self.renderer.invalidate();
            }
            // Map16 live quadrant & Acts-Like edits + Commit
            49 => {
                let _ = self.try_dispatch(context, Command::SelectLevel(0x105));
                let _ = self.try_dispatch(context, Command::ShowMap16);
                self.rom_map16_editor.open(&self.app);
                self.rom_map16_editor
                    .demo_select_page_and_tile(0, 0x25, true);
            }
            50 => {
                self.rom_map16_editor
                    .demo_edit_quadrant(0, "020", 3, false, false);
            }
            51 => {
                self.rom_map16_editor
                    .demo_edit_quadrant(1, "020", 3, true, false);
            }
            52 => {
                self.rom_map16_editor
                    .demo_edit_quadrant(2, "020", 3, false, true);
                self.rom_map16_editor
                    .demo_edit_quadrant(3, "020", 3, true, true);
            }
            53 => {
                self.rom_map16_editor.demo_set_acts_like(0x0130);
                if let Ok(cmd) = self.rom_map16_editor.demo_prepare_commit()
                    && self.try_dispatch(context, cmd)
                {
                    self.rom_map16_editor.commit_succeeded();
                }
            }
            // Shared Palette Live Recoloring -> Immediate Level $105 Transformation!
            54 => {
                self.demo_close_floating_editors();
                let _ = self.try_dispatch(context, Command::SelectLevel(0x105));
                self.demo_walkthrough.level_palette_indices =
                    self.vanilla_level_editor.demo_level_palette_indices();
                self.vanilla_level_editor
                    .demo_configure_view(true, false, 0);
                self.rom_shared_palette_editor.open(&self.app);
            }
            55 => {
                let (bg_color, _, _) = self.demo_walkthrough.level_palette_indices;
                // Sky: mid-transition dusk apricot
                self.rom_shared_palette_editor
                    .demo_set_color(bg_color, Bgr555(0x521d));
            }
            56 => {
                let (bg_color, _, _) = self.demo_walkthrough.level_palette_indices;
                // Sky: warm Golden Sunset Peach (R=31, G=20, B=11 -> 0x2e9f)
                self.rom_shared_palette_editor
                    .demo_set_color(bg_color, Bgr555(0x2e9f));
            }
            57 => {
                let (_, bg_pal, _) = self.demo_walkthrough.level_palette_indices;
                // BG Hills: Deep Twilight Violet -> Warm Sunset Coral
                self.rom_shared_palette_editor.demo_interpolate_range(
                    bg_pal,
                    bg_pal + 11,
                    Bgr555(0x3c4d),
                    Bgr555(0x29ff),
                );
            }
            58 => {
                let (_, _, fg_pal) = self.demo_walkthrough.level_palette_indices;
                // FG Grass & Ground: Rich Autumn Crimson -> Bright Sunset Gold
                self.rom_shared_palette_editor.demo_interpolate_range(
                    fg_pal,
                    fg_pal + 11,
                    Bgr555(0x0c74),
                    Bgr555(0x0f3f),
                );
            }
            59 => {
                match self
                    .rom_shared_palette_editor
                    .demo_prepare_commit(self.app.project_revision())
                {
                    Ok(Some(cmd)) => {
                        if self.try_dispatch(context, cmd) {
                            self.rom_shared_palette_editor.commit_succeeded();
                        }
                    }
                    Ok(None) => {}
                    Err(err) => eprintln!("[demo] shared palette commit error: {err}"),
                }
            }
            60 => {
                // Close palette window -> REVEAL Level $105 LIVE in Golden Sunset theme!
                self.demo_close_floating_editors();
                self.renderer.invalidate();
                self.vanilla_level_editor
                    .demo_configure_view(true, false, 0);
            }
            // === ACT 3: Playable Overworld Real Terrain, Path, Castle, $1C00 Palette & Text ===
            61 => {
                let _ = self.try_dispatch(context, Command::ShowOverworld);
                self.rom_overworld_editor.open(&self.app);
                self.rom_overworld_editor
                    .demo_configure_overworld(0, (32, 136), 0, false);
                self.rom_overworld_editor.demo_set_layer_and_tool(1, true);
            }
            // Paint a brand-new 8x6 island right in the open blue bay (x=24..32, y=34..39)
            // Sample genuine green grass tile right from Yoshi's Island at (10, 30)
            62..=67 => {
                let row = 34 + (step - 62);
                let coords: Vec<(usize, usize)> = (24..32).map(|col| (col, row)).collect();
                self.rom_overworld_editor
                    .demo_paint_layer2_from_sample(&coords, (10, 30));
            }
            // Switch to Layer 1 & paint walking path tiles + Level Dot onto our new bay island
            68 => self
                .rom_overworld_editor
                .demo_paint_layer1_tile(11, 18, 0x0012),
            69 => self
                .rom_overworld_editor
                .demo_paint_layer1_tile(12, 18, 0x0012),
            70 => self
                .rom_overworld_editor
                .demo_paint_layer1_tile(13, 18, 0x0012),
            71 => self
                .rom_overworld_editor
                .demo_paint_layer1_tile(14, 18, 0x0058),
            // Undo -> Redo on island stage node
            72 => self.rom_overworld_editor.demo_undo(),
            73 => self.rom_overworld_editor.demo_redo(),
            // Live Custom $1C00 Overworld Palette theming
            74 => self.rom_overworld_editor.demo_apply_custom_theme(1), // CloudySky
            75 => self.rom_overworld_editor.demo_apply_custom_theme(5), // Rockets90sRedGold
            76 => self.rom_overworld_editor.demo_apply_custom_theme(8), // GoldenAutumn
            // Live Event Simulation
            77 => self
                .rom_overworld_editor
                .demo_configure_overworld(0, (32, 136), 50, false),
            78 => self
                .rom_overworld_editor
                .demo_configure_overworld(0, (32, 136), 115, false),
            // Commit Overworld to ROM
            79 => match self.rom_overworld_editor.demo_prepare_commit() {
                Ok(Some(cmd)) => {
                    if self.try_dispatch(context, cmd) {
                        self.rom_overworld_editor
                            .commit_succeeded_and_refresh(&self.app);
                        self.rom_overworld_editor.demo_configure_overworld(
                            0,
                            (32, 136),
                            115,
                            false,
                        );
                    } else {
                        eprintln!("[demo] step 79 overworld try_dispatch returned false");
                    }
                }
                Ok(None) => eprintln!("[demo] step 79 overworld commit returned None"),
                Err(err) => eprintln!("[demo] step 79 overworld commit error: {err}"),
            },
            // Live Level Name Typing on Level $105 ('YOSHI'S ISLAND 2') + Commit
            80 => {
                self.rom_overworld_level_name_editor.open(&self.app);
                self.rom_overworld_level_name_editor
                    .demo_select_level("105");
            }
            81 => self
                .rom_overworld_level_name_editor
                .demo_set_level_name_text("105", "YOSHI "),
            82 => self
                .rom_overworld_level_name_editor
                .demo_set_level_name_text("105", "YOSHI SUN"),
            83 => self
                .rom_overworld_level_name_editor
                .demo_set_level_name_text("105", "YOSHI SUNSET"),
            84 => self
                .rom_overworld_level_name_editor
                .demo_set_level_name_text("105", "YOSHI SUNSET 1"),
            85 => match self
                .rom_overworld_level_name_editor
                .demo_prepare_commit(self.app.project_revision())
            {
                Ok(Some(cmd)) => {
                    if self.try_dispatch(context, cmd) {
                        self.rom_overworld_level_name_editor.commit_succeeded();
                    }
                }
                Ok(None) => {}
                Err(err) => eprintln!("[demo] level name commit error: {err}"),
            },
            // Live Overworld Welcome Message Typing on Message #0 + Commit
            86 => {
                self.demo_close_floating_editors();
                self.rom_overworld_message_editor.open(&self.app);
            }
            87 => self
                .rom_overworld_message_editor
                .demo_set_message_text(0, "WELCOME TO YOSHI"),
            88 => self
                .rom_overworld_message_editor
                .demo_set_message_text(0, "WELCOME TO YOSHI\nSUNSET ISLAND!"),
            89 => self
                .rom_overworld_message_editor
                .demo_set_message_text(0, "WELCOME TO YOSHI\nSUNSET ISLAND!\nBUILT IN RUST LM!"),
            90 => {
                if let Ok(Some(cmd)) = self
                    .rom_overworld_message_editor
                    .demo_prepare_commit(self.app.project_revision())
                    && self.try_dispatch(context, cmd)
                {
                    self.rom_overworld_message_editor.commit_succeeded();
                }
            }
            // === ACT 4: Title Screen Layer 3 Painting, Boss Message & 60fps Recording ===
            91 => {
                self.demo_close_floating_editors();
                self.rom_title_tilemap_editor.open(&self.app);
                self.rom_title_tilemap_editor.demo_configure(2, false, true);
            }
            92 => {
                for col in 6..=11 {
                    self.rom_title_tilemap_editor
                        .demo_paint_tile(14, col, 0x382a);
                }
            }
            93 => {
                for col in 12..=18 {
                    self.rom_title_tilemap_editor
                        .demo_paint_tile(14, col, 0x382a);
                }
            }
            94 => {
                for col in 19..=25 {
                    self.rom_title_tilemap_editor
                        .demo_paint_tile(14, col, 0x382a);
                }
            }
            95 => {
                if let Ok(Some(cmd)) = self
                    .rom_title_tilemap_editor
                    .demo_prepare_commit(self.app.project_revision())
                    && self.try_dispatch(context, cmd)
                {
                    self.rom_title_tilemap_editor.commit_succeeded();
                }
            }
            // Boss Sequence Message Live Edit + Commit
            96 => {
                self.demo_close_floating_editors();
                self.rom_boss_sequence_editor.open(&self.app);
            }
            97 => {
                self.rom_boss_sequence_editor.demo_set_boss_text(
                    0,
                    "Mario cleared Sunset\nIsland and rescued\nthe Yoshi Egg using\nLunar Magic Rust!",
                );
            }
            98 => {
                if let Ok(Some(cmd)) = self
                    .rom_boss_sequence_editor
                    .demo_prepare_commit(self.app.project_revision())
                    && self.try_dispatch(context, cmd)
                {
                    self.rom_boss_sequence_editor.commit_succeeded();
                }
            }
            // Title Screen Recording 60fps Timeline over live Level $0C7 + Commit
            99 => {
                self.demo_close_floating_editors();
                self.rom_overworld_editor.demo_close();
                let _ = self.try_dispatch(context, Command::SelectLevel(0x0c7));
                self.vanilla_level_editor
                    .demo_configure_view(true, false, 0);
                self.rom_title_recording_editor.open(&self.app);
                self.rom_title_recording_editor
                    .demo_set_timeline_hex("1E 00 00 FF");
            }
            100 => {
                self.rom_title_recording_editor
                    .demo_set_timeline_hex("1E 00 00 3C 41 00 14 C1 00 FF");
            }
            101 => {
                self.rom_title_recording_editor.demo_set_timeline_hex(
                    "1E 00 00 3C 41 00 14 C1 00 28 41 00 18 41 80 30 41 00 FF",
                );
            }
            102 => {
                if let Ok(Some(cmd)) = self
                    .rom_title_recording_editor
                    .demo_prepare_commit(self.app.project_revision())
                    && self.try_dispatch(context, cmd)
                {
                    self.rom_title_recording_editor.commit_succeeded();
                }
            }
            // Atomic Save of Complete Hacked 1 MiB ROM to Disk!
            103 => {
                self.demo_close_floating_editors();
                self.rom_overworld_editor.demo_close();
                let _ = self.try_dispatch(context, Command::SelectLevel(0x105));
                let _ = self.try_dispatch(context, Command::Save);
                self.vanilla_level_editor
                    .demo_configure_view(true, false, 0);
            }
            _ => {}
        }
    }

    fn apply_verify_step(&mut self, step: usize, context: &egui::Context) {
        match step {
            0 => {
                let _ = self.try_dispatch(context, Command::SelectLevel(0x105));
                self.level_view_visibility = super::LevelViewVisibility::default();
                self.vanilla_level_editor
                    .demo_configure_view(true, false, 0);
            }
            1 => {
                let _ = self.try_dispatch(context, Command::ShowOverworld);
                self.rom_overworld_editor.open(&self.app);
                self.rom_overworld_editor
                    .demo_configure_overworld(0, (32, 136), 115, false);
            }
            2 => {
                self.rom_overworld_level_name_editor.open(&self.app);
                self.rom_overworld_level_name_editor
                    .demo_select_level("105");
            }
            3 => {
                self.demo_close_floating_editors();
                self.rom_overworld_message_editor.open(&self.app);
            }
            4 => {
                self.demo_close_floating_editors();
                self.rom_title_tilemap_editor.open(&self.app);
                self.rom_title_tilemap_editor
                    .demo_configure(2, false, false);
            }
            _ => {}
        }
    }
}
