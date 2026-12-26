//! PNG/BMP image import into playable SMW overworld Layer 2 tilemaps, 3bpp GFX1C/GFX1D slots,
//! and vanilla Area palettes, plus curated overworld theme palette presets.

use lm_app::{
    DecodedMap16Bitmap, MAP16_BITMAP_MAX_DIMENSION, MAP16_BITMAP_MAX_PIXELS,
    decode_map16_bitmap_image,
};
use lm_graphics::{Bgr555, IndexedTile, Palette, Rgb8, Rgba8, WuQuantizer};
use lm_overworld::OverworldLayer;
use std::collections::{HashMap, VecDeque};
use std::io::Cursor;

pub(super) const MAX_OVERWORLD_IMAGE_BYTES: u64 = 16 * 1024 * 1024;
const TILES_PER_GFX_FILE: usize = 128;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum ImageImportMode {
    #[default]
    FullMap,
    Viewport,
    StampAtCursor,
    TileSheetOnly,
}

impl ImageImportMode {
    pub(super) const ALL: [Self; 4] = [
        Self::FullMap,
        Self::Viewport,
        Self::StampAtCursor,
        Self::TileSheetOnly,
    ];

    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::FullMap => "Full map (512×512)",
            Self::Viewport => "SNES screen (256×224)",
            Self::StampAtCursor => "Stamp at cursor (native)",
            Self::TileSheetOnly => "Tile sheet only (no map)",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum ImagePaletteMode {
    #[default]
    AutoFourRows,
    AutoSingleRow,
    KeepCurrent,
}

impl ImagePaletteMode {
    pub(super) const ALL: [Self; 3] = [Self::AutoFourRows, Self::AutoSingleRow, Self::KeepCurrent];

    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::AutoFourRows => "Auto 4 Area rows (28 colors)",
            Self::AutoSingleRow => "Auto 1 Area row (7 colors)",
            Self::KeepCurrent => "Match current palette",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum ImageGfxTarget {
    #[default]
    Gfx1cAnd1d,
    Gfx1dOnly,
    Gfx1cOnly,
    Gfx1eOnly,
}

impl ImageGfxTarget {
    pub(super) const ALL: [Self; 4] = [
        Self::Gfx1cAnd1d,
        Self::Gfx1dOnly,
        Self::Gfx1cOnly,
        Self::Gfx1eOnly,
    ];

    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Gfx1cAnd1d => "GFX1C + GFX1D (255 tiles)",
            Self::Gfx1dOnly => "GFX1D only (128 tiles, keeps GFX1C)",
            Self::Gfx1cOnly => "GFX1C only (127 tiles)",
            Self::Gfx1eOnly => "GFX1E only (128 tiles, keeps 1C+1D!)",
        }
    }

    pub(super) const fn base_tile(self) -> usize {
        match self {
            Self::Gfx1cAnd1d | Self::Gfx1cOnly => 1, // reserve tile 0 as blank/transparent
            Self::Gfx1dOnly => 0x80,
            Self::Gfx1eOnly => 0x180,
        }
    }

    pub(super) const fn capacity(self) -> usize {
        match self {
            Self::Gfx1cAnd1d => 255,
            Self::Gfx1dOnly | Self::Gfx1eOnly => 128,
            Self::Gfx1cOnly => 127,
        }
    }

    pub(super) const fn is_high_half(self) -> bool {
        matches!(self, Self::Gfx1eOnly)
    }

    pub(super) const fn col_offset(self) -> usize {
        if self.is_high_half() { 9 } else { 1 }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum ImageScaleFilter {
    #[default]
    Smooth,
    PixelArt,
}

#[derive(Clone, Debug)]
pub(super) struct ImageImportForm {
    pub(super) mode: ImageImportMode,
    pub(super) palette_mode: ImagePaletteMode,
    pub(super) single_palette_row: usize,
    pub(super) gfx_target: ImageGfxTarget,
    pub(super) filter: ImageScaleFilter,
    pub(super) dither: bool,
    pub(super) flip_dedup: bool,
    pub(super) key_outer_bg: bool,
    pub(super) key_tolerance: u8,
    pub(super) protect_marquee: bool,
    pub(super) save_to_exgfx: bool,
    pub(super) exgfx_base_file: String,
    pub(super) last_summary: Option<String>,
}

impl Default for ImageImportForm {
    fn default() -> Self {
        Self {
            mode: ImageImportMode::FullMap,
            palette_mode: ImagePaletteMode::AutoFourRows,
            single_palette_row: 5,
            gfx_target: ImageGfxTarget::Gfx1cAnd1d,
            filter: ImageScaleFilter::Smooth,
            dither: false,
            flip_dedup: true,
            key_outer_bg: false,
            key_tolerance: 32,
            protect_marquee: false,
            save_to_exgfx: false,
            exgfx_base_file: String::new(),
            last_summary: None,
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct ImportedOverworldImage {
    pub(super) gfx1c: Option<Vec<IndexedTile>>,
    pub(super) gfx1d: Option<Vec<IndexedTile>>,
    pub(super) gfx1e: Option<Vec<IndexedTile>>,
    pub(super) palette: Option<Palette>,
    /// Tilemap updates `(x, y, word)` in Layer 2 canvas coordinates (128×64).
    pub(super) tile_updates: Vec<(usize, usize, u16)>,
    pub(super) summary: String,
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) unique_tiles: usize,
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) merged_tiles: usize,
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) flip_reused_tiles: usize,
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) tile_budget: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum OverworldThemePreset {
    EmeraldSpring,
    CloudySky,
    MountainPeak,
    ChocolateValley,
    RainbowWorld,
    Rockets90sRedGold,
    RocketsCrimson,
    WarriorsRoyalGold,
    GoldenAutumn,
}

impl OverworldThemePreset {
    pub(super) const ALL: [Self; 9] = [
        Self::EmeraldSpring,
        Self::CloudySky,
        Self::MountainPeak,
        Self::ChocolateValley,
        Self::RainbowWorld,
        Self::Rockets90sRedGold,
        Self::RocketsCrimson,
        Self::WarriorsRoyalGold,
        Self::GoldenAutumn,
    ];

    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::EmeraldSpring => "Emerald Spring",
            Self::CloudySky => "Cloudy Sky",
            Self::MountainPeak => "Mountain Peak",
            Self::ChocolateValley => "Chocolate Valley",
            Self::RainbowWorld => "Rainbow World",
            Self::Rockets90sRedGold => "Rockets 90s (Ketchup & Mustard)",
            Self::RocketsCrimson => "Rockets (Crimson & Silver)",
            Self::WarriorsRoyalGold => "Warriors (Royal & Gold)",
            Self::GoldenAutumn => "Golden Autumn",
        }
    }

    /// Applies the preset's 4 Area palette rows (rows 4..=7, colors 1..=7) to a cloned palette.
    pub(super) fn apply(self, base: &Palette) -> Palette {
        let mut pal = base.clone();
        if pal.colors.len() < 256 {
            pal.colors.resize(256, Bgr555(0));
        }
        let rows: [[(u8, u8, u8); 7]; 4] = match self {
            Self::EmeraldSpring => [
                [
                    (24, 92, 196),
                    (36, 128, 228),
                    (72, 176, 248),
                    (228, 244, 255),
                    (196, 164, 96),
                    (236, 208, 136),
                    (252, 236, 184),
                ],
                [
                    (24, 48, 24),
                    (44, 124, 52),
                    (76, 176, 72),
                    (128, 220, 96),
                    (104, 64, 36),
                    (156, 100, 56),
                    (208, 152, 96),
                ],
                [
                    (16, 40, 24),
                    (24, 88, 44),
                    (44, 136, 60),
                    (84, 188, 88),
                    (108, 68, 36),
                    (252, 220, 64),
                    (248, 104, 96),
                ],
                [
                    (40, 48, 64),
                    (84, 96, 116),
                    (132, 144, 164),
                    (180, 192, 208),
                    (168, 212, 240),
                    (224, 240, 252),
                    (255, 255, 255),
                ],
            ],
            Self::CloudySky => [
                [
                    (72, 144, 224),
                    (104, 172, 240),
                    (144, 204, 252),
                    (204, 232, 255),
                    (196, 208, 232),
                    (232, 240, 252),
                    (255, 255, 255),
                ],
                [
                    (88, 104, 144),
                    (152, 172, 208),
                    (208, 220, 240),
                    (244, 248, 255),
                    (136, 152, 192),
                    (184, 196, 224),
                    (255, 255, 255),
                ],
                [
                    (112, 96, 152),
                    (168, 144, 208),
                    (216, 196, 240),
                    (248, 236, 255),
                    (240, 200, 104),
                    (255, 228, 144),
                    (255, 252, 220),
                ],
                [
                    (64, 104, 156),
                    (112, 152, 200),
                    (168, 200, 236),
                    (216, 236, 255),
                    (248, 212, 160),
                    (255, 236, 204),
                    (255, 255, 255),
                ],
            ],
            Self::MountainPeak => [
                [
                    (28, 60, 104),
                    (48, 88, 136),
                    (84, 128, 172),
                    (192, 216, 236),
                    (120, 124, 132),
                    (160, 164, 172),
                    (204, 208, 216),
                ],
                [
                    (32, 36, 44),
                    (68, 76, 88),
                    (104, 112, 128),
                    (148, 156, 172),
                    (52, 56, 68),
                    (88, 92, 108),
                    (132, 136, 152),
                ],
                [
                    (20, 44, 48),
                    (36, 76, 76),
                    (56, 112, 108),
                    (92, 152, 144),
                    (84, 60, 44),
                    (184, 216, 232),
                    (240, 248, 255),
                ],
                [
                    (48, 56, 72),
                    (96, 112, 132),
                    (148, 164, 184),
                    (196, 212, 228),
                    (208, 232, 248),
                    (236, 248, 255),
                    (255, 255, 255),
                ],
            ],
            Self::ChocolateValley => [
                [
                    (64, 32, 20),
                    (96, 52, 32),
                    (136, 76, 44),
                    (224, 180, 128),
                    (176, 124, 72),
                    (212, 160, 104),
                    (244, 208, 156),
                ],
                [
                    (40, 20, 12),
                    (88, 48, 24),
                    (128, 76, 40),
                    (168, 108, 60),
                    (56, 28, 16),
                    (104, 56, 28),
                    (152, 88, 48),
                ],
                [
                    (48, 24, 16),
                    (112, 64, 36),
                    (164, 104, 64),
                    (208, 152, 104),
                    (72, 36, 20),
                    (248, 224, 184),
                    (255, 244, 224),
                ],
                [
                    (72, 36, 24),
                    (124, 68, 44),
                    (172, 112, 76),
                    (216, 164, 124),
                    (236, 200, 168),
                    (248, 228, 204),
                    (255, 248, 236),
                ],
            ],
            Self::RainbowWorld => [
                [
                    (56, 36, 128),
                    (88, 64, 176),
                    (128, 104, 224),
                    (240, 224, 255),
                    (248, 104, 184),
                    (255, 160, 216),
                    (255, 220, 244),
                ],
                [
                    (40, 20, 72),
                    (232, 64, 88),
                    (252, 156, 48),
                    (255, 228, 64),
                    (64, 204, 112),
                    (56, 176, 248),
                    (168, 96, 248),
                ],
                [
                    (48, 16, 64),
                    (248, 72, 160),
                    (255, 136, 204),
                    (255, 216, 104),
                    (80, 232, 200),
                    (128, 212, 255),
                    (255, 255, 255),
                ],
                [
                    (64, 32, 112),
                    (120, 72, 208),
                    (184, 120, 248),
                    (232, 184, 255),
                    (144, 240, 255),
                    (255, 248, 192),
                    (255, 255, 255),
                ],
            ],
            Self::Rockets90sRedGold => [
                // Classic 1994-95 deep obsidian/ketchup lava + bright mustard gold
                [
                    (20, 8, 8),
                    (96, 12, 16),
                    (206, 17, 65),
                    (244, 72, 48),
                    (224, 148, 16),
                    (253, 185, 39),
                    (255, 240, 144),
                ],
                // Volcanic crimson rock & charcoal cliffs + mustard-gold trim
                [
                    (16, 12, 12),
                    (72, 16, 20),
                    (144, 24, 32),
                    (206, 17, 65),
                    (40, 32, 32),
                    (253, 185, 39),
                    (255, 255, 255),
                ],
                // Crisp ketchup & mustard emblem/court row + pure white & jet black
                [
                    (16, 16, 16),
                    (152, 12, 36),
                    (206, 17, 65),
                    (228, 152, 16),
                    (253, 185, 39),
                    (255, 224, 112),
                    (255, 255, 255),
                ],
                // Glowing mustard-gold highlights, white, & dark crimson shadows
                [
                    (24, 8, 12),
                    (112, 16, 24),
                    (206, 17, 65),
                    (240, 112, 24),
                    (253, 185, 39),
                    (255, 232, 152),
                    (255, 255, 255),
                ],
            ],
            Self::RocketsCrimson => [
                // Deep space/charcoal backdrop + crisp silver clouds
                [
                    (20, 20, 28),
                    (36, 36, 48),
                    (64, 68, 84),
                    (216, 220, 228),
                    (136, 140, 152),
                    (188, 192, 204),
                    (244, 246, 250),
                ],
                // Signature Rockets crimson red (#CE1141) + dark outline & silver/charcoal cliffs
                [
                    (24, 12, 16),
                    (136, 12, 40),
                    (206, 17, 65),
                    (240, 68, 104),
                    (40, 42, 52),
                    (88, 92, 104),
                    (164, 168, 180),
                ],
                // Metallic silver, crisp white, & subtle hardwood/gold accents
                [
                    (32, 32, 40),
                    (104, 108, 120),
                    (164, 168, 180),
                    (224, 228, 236),
                    (120, 72, 36),
                    (244, 196, 64),
                    (255, 255, 255),
                ],
                // Bright white clouds, crimson highlights, & jet-black contrast
                [
                    (16, 16, 20),
                    (72, 74, 86),
                    (148, 152, 164),
                    (212, 216, 224),
                    (206, 17, 65),
                    (240, 242, 248),
                    (255, 255, 255),
                ],
            ],
            Self::WarriorsRoyalGold => [
                // Bay sky blue backdrop + golden-hour cloud highlights
                [
                    (18, 44, 104),
                    (29, 66, 138),
                    (56, 108, 192),
                    (232, 244, 255),
                    (192, 212, 240),
                    (228, 238, 252),
                    (255, 255, 255),
                ],
                // Signature Warriors golden yellow (#FFC72C) + navy-blue outlines/cliffs
                [
                    (16, 32, 72),
                    (184, 132, 16),
                    (240, 184, 32),
                    (255, 212, 76),
                    (24, 52, 112),
                    (40, 80, 160),
                    (88, 132, 208),
                ],
                // Royal blue accents, crisp white, & bright gold
                [
                    (14, 28, 64),
                    (29, 66, 138),
                    (56, 104, 192),
                    (104, 156, 236),
                    (184, 132, 20),
                    (255, 200, 44),
                    (255, 255, 255),
                ],
                // Bright bridge/cloud whites + royal slate shadows + gold trim
                [
                    (24, 44, 88),
                    (64, 96, 152),
                    (128, 160, 212),
                    (200, 220, 248),
                    (255, 200, 44),
                    (236, 244, 255),
                    (255, 255, 255),
                ],
            ],
            Self::GoldenAutumn => [
                [
                    (18, 48, 96),
                    (28, 78, 138),
                    (52, 118, 178),
                    (220, 232, 248),
                    (196, 152, 96),
                    (232, 192, 128),
                    (252, 224, 168),
                ],
                [
                    (40, 24, 16),
                    (138, 88, 28),
                    (192, 132, 42),
                    (236, 180, 68),
                    (92, 44, 24),
                    (144, 72, 36),
                    (192, 112, 62),
                ],
                [
                    (48, 16, 12),
                    (136, 36, 20),
                    (196, 72, 24),
                    (244, 132, 40),
                    (96, 56, 32),
                    (252, 220, 88),
                    (255, 248, 200),
                ],
                [
                    (48, 48, 64),
                    (92, 92, 112),
                    (140, 140, 160),
                    (188, 188, 204),
                    (192, 212, 236),
                    (232, 240, 252),
                    (255, 255, 255),
                ],
            ],
        };
        for (offset, row_colors) in rows.iter().enumerate() {
            let row = 4 + offset;
            for (col_off, &(red, green, blue)) in row_colors.iter().enumerate() {
                pal.colors[row * 16 + 1 + col_off] = Bgr555::from_rgb8(Rgb8 { red, green, blue });
            }
        }
        pal
    }
}

/// Decodes a PNG, BMP, or JPEG image with strict dimension and byte bounds.
pub(super) fn decode_overworld_image(bytes: &[u8]) -> Result<DecodedMap16Bitmap, String> {
    if bytes.len() as u64 > MAX_OVERWORLD_IMAGE_BYTES {
        return Err(format!(
            "image exceeds {MAX_OVERWORLD_IMAGE_BYTES} byte limit"
        ));
    }
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        let mut decoder = jpeg_decoder::Decoder::new(Cursor::new(bytes));
        decoder
            .read_info()
            .map_err(|error| format!("could not read JPEG header: {error}"))?;
        let info = decoder.info().ok_or("JPEG header metadata is missing")?;
        let width = usize::from(info.width);
        let height = usize::from(info.height);
        if width == 0
            || height == 0
            || width > MAP16_BITMAP_MAX_DIMENSION
            || height > MAP16_BITMAP_MAX_DIMENSION
            || width.saturating_mul(height) > MAP16_BITMAP_MAX_PIXELS
        {
            return Err(format!("JPEG dimensions {width}x{height} are out of range"));
        }
        let data = decoder
            .decode()
            .map_err(|error| format!("could not decode JPEG pixels: {error}"))?;
        let pixels = match info.pixel_format {
            jpeg_decoder::PixelFormat::L8 => data
                .into_iter()
                .map(|v| Rgba8 {
                    red: v,
                    green: v,
                    blue: v,
                    alpha: 255,
                })
                .collect(),
            jpeg_decoder::PixelFormat::RGB24 => data
                .chunks_exact(3)
                .map(|c| Rgba8 {
                    red: c[0],
                    green: c[1],
                    blue: c[2],
                    alpha: 255,
                })
                .collect(),
            jpeg_decoder::PixelFormat::CMYK32 => data
                .chunks_exact(4)
                .map(|c| {
                    let k = f32::from(c[3]) / 255.0;
                    Rgba8 {
                        red: (f32::from(c[0]) * k).round().clamp(0.0, 255.0) as u8,
                        green: (f32::from(c[1]) * k).round().clamp(0.0, 255.0) as u8,
                        blue: (f32::from(c[2]) * k).round().clamp(0.0, 255.0) as u8,
                        alpha: 255,
                    }
                })
                .collect(),
            jpeg_decoder::PixelFormat::L16 => data
                .chunks_exact(2)
                .map(|c| {
                    let v = c[0];
                    Rgba8 {
                        red: v,
                        green: v,
                        blue: v,
                        alpha: 255,
                    }
                })
                .collect(),
        };
        return Ok(DecodedMap16Bitmap {
            width,
            height,
            pixels,
        });
    }
    decode_map16_bitmap_image(bytes)
        .map_err(|error| format!("could not decode PNG/BMP/JPEG image: {error}"))
}

/// Flood-fills `alpha = 0` strictly inward from the four outer borders for pixels matching the
/// border color within `tolerance` (preserving enclosed interior colors like white lettering).
fn flood_fill_outer_background(rgba: &mut [[u8; 4]], width: usize, height: usize, tolerance: u8) {
    if width == 0 || height == 0 {
        return;
    }
    let key = rgba[0];
    let tol = i16::from(tolerance);
    let matches = |p: [u8; 4]| -> bool {
        p[3] < 128
            || ((i16::from(p[0]) - i16::from(key[0])).abs() <= tol
                && (i16::from(p[1]) - i16::from(key[1])).abs() <= tol
                && (i16::from(p[2]) - i16::from(key[2])).abs() <= tol)
    };
    let mut visited = vec![false; width * height];
    let mut queue = VecDeque::new();
    for x in 0..width {
        for y in [0, height - 1] {
            let idx = y * width + x;
            if !visited[idx] && matches(rgba[idx]) {
                visited[idx] = true;
                queue.push_back((x, y));
            }
        }
    }
    for y in 0..height {
        for x in [0, width - 1] {
            let idx = y * width + x;
            if !visited[idx] && matches(rgba[idx]) {
                visited[idx] = true;
                queue.push_back((x, y));
            }
        }
    }
    while let Some((x, y)) = queue.pop_front() {
        rgba[y * width + x] = [0, 0, 0, 0];
        if x > 0 {
            let ni = y * width + (x - 1);
            if !visited[ni] && matches(rgba[ni]) {
                visited[ni] = true;
                queue.push_back((x - 1, y));
            }
        }
        if x + 1 < width {
            let ni = y * width + (x + 1);
            if !visited[ni] && matches(rgba[ni]) {
                visited[ni] = true;
                queue.push_back((x + 1, y));
            }
        }
        if y > 0 {
            let ni = (y - 1) * width + x;
            if !visited[ni] && matches(rgba[ni]) {
                visited[ni] = true;
                queue.push_back((x, y - 1));
            }
        }
        if y + 1 < height {
            let ni = (y + 1) * width + x;
            if !visited[ni] && matches(rgba[ni]) {
                visited[ni] = true;
                queue.push_back((x, y + 1));
            }
        }
    }
}

/// Decodes a PNG, BMP, or JPEG image, resizes it to match `form.mode`, quantizes it to SNES
/// palettes (3bpp, colors 1..=7), slices into 8×8 tiles with optional H/V flip deduplication,
/// protected hero-region locking, and perceptual k-medoid merging when over budget.
#[allow(clippy::too_many_arguments)]
pub(super) fn import_overworld_image(
    bytes: &[u8],
    form: &ImageImportForm,
    base_palette: &Palette,
    base_tiles: &[IndexedTile],
    layer2: &OverworldLayer,
    composed_map: usize,
    cursor_x: usize,
    cursor_y: usize,
    protected_rect: Option<((usize, usize), (usize, usize))>,
) -> Result<ImportedOverworldImage, String> {
    let decoded = decode_overworld_image(bytes)?;
    let (target_w, target_h) = match form.mode {
        ImageImportMode::FullMap => (512usize, 512usize),
        ImageImportMode::Viewport => (256usize, 224usize),
        ImageImportMode::StampAtCursor => (
            ((decoded.width.min(512)) / 8).max(1) * 8,
            ((decoded.height.min(512)) / 8).max(1) * 8,
        ),
        ImageImportMode::TileSheetOnly => (128usize, ((decoded.height.min(128)) / 8).max(1) * 8),
    };
    let mut rgba = resize_rgba(
        &decoded.pixels,
        decoded.width,
        decoded.height,
        target_w,
        target_h,
        form.filter,
    );
    if form.key_outer_bg {
        flood_fill_outer_background(&mut rgba, target_w, target_h, form.key_tolerance);
    }
    let tiles_x = target_w / 8;
    let tiles_y = target_h / 8;
    let tile_count = tiles_x * tiles_y;
    let plane_x = if composed_map == 0 { 0 } else { 64 };
    let stamp_origin = match form.mode {
        ImageImportMode::FullMap => (plane_x, 0usize),
        ImageImportMode::Viewport | ImageImportMode::StampAtCursor => {
            (plane_x + (cursor_x % 64), cursor_y % 64)
        }
        ImageImportMode::TileSheetOnly => (0, 0),
    };

    // For StampAtCursor, skip fully transparent 8x8 tiles so they never overwrite the map or
    // consume GFX slots, and composite transparent edge pixels over the underlying Layer 2 tile.
    let mut skip_tiles = vec![false; tile_count];
    let mut map_rgba = rgba.clone();
    if form.mode == ImageImportMode::StampAtCursor {
        let backdrop = base_palette
            .colors
            .first()
            .copied()
            .unwrap_or(Bgr555(0))
            .to_rgb8();
        for ty in 0..tiles_y {
            for tx in 0..tiles_x {
                let mut any_opaque = false;
                for dy in 0..8 {
                    let row = (ty * 8 + dy) * target_w + tx * 8;
                    for dx in 0..8 {
                        if rgba[row + dx][3] >= 128 {
                            any_opaque = true;
                        }
                    }
                }
                if !any_opaque {
                    skip_tiles[ty * tiles_x + tx] = true;
                    continue;
                }
                let px = stamp_origin.0 + tx;
                let py = stamp_origin.1 + ty;
                let existing = (px < layer2.width && py < layer2.height)
                    .then(|| layer2.tile(px, py).ok())
                    .flatten();
                for dy in 0..8 {
                    let row = (ty * 8 + dy) * target_w + tx * 8;
                    for dx in 0..8 {
                        if map_rgba[row + dx][3] < 128 {
                            let bg = existing
                                .and_then(|word| {
                                    sample_layer2_pixel(word, dx, dy, base_tiles, base_palette)
                                })
                                .unwrap_or(backdrop);
                            map_rgba[row + dx] = [bg.red, bg.green, bg.blue, 255];
                        }
                    }
                }
            }
        }
    }

    let col_offset = form.gfx_target.col_offset();
    let (single_row, active_rows): (usize, Vec<usize>) = if form.gfx_target.is_high_half() {
        let row = form.single_palette_row.clamp(2, 3);
        let rows = match form.palette_mode {
            ImagePaletteMode::AutoFourRows => vec![2, 3],
            ImagePaletteMode::AutoSingleRow => vec![row],
            ImagePaletteMode::KeepCurrent => vec![2, 3],
        };
        (row, rows)
    } else {
        let row = form.single_palette_row.clamp(4, 7);
        let rows = match form.palette_mode {
            ImagePaletteMode::AutoFourRows => vec![4, 5, 6, 7],
            ImagePaletteMode::AutoSingleRow => vec![row],
            ImagePaletteMode::KeepCurrent => vec![4, 5, 6, 7],
        };
        (row, rows)
    };

    let mut next_palette = base_palette.clone();
    if next_palette.colors.len() < 256 {
        next_palette.colors.resize(256, Bgr555(0));
    }
    let palette_changed = match form.palette_mode {
        ImagePaletteMode::AutoSingleRow => {
            let opaque: Vec<Rgb8> = rgba
                .iter()
                .filter(|p| p[3] >= 128)
                .map(|p| Rgb8 {
                    red: p[0],
                    green: p[1],
                    blue: p[2],
                })
                .collect();
            if !opaque.is_empty() {
                let quantized = WuQuantizer::quantize(&opaque, 7)
                    .map_err(|error| format!("palette quantization failed: {error}"))?;
                let mut chosen = quantized
                    .palette
                    .colors
                    .iter()
                    .take(7)
                    .copied()
                    .collect::<Vec<_>>();
                // If a crisp stamp uses fewer than 7 colors, fill remaining slots from its
                // composited edge background so transparent corners blend smoothly.
                if form.mode == ImageImportMode::StampAtCursor && chosen.len() < 7 {
                    let edge_bg: Vec<Rgb8> = rgba
                        .iter()
                        .zip(&map_rgba)
                        .enumerate()
                        .filter(|&(pi, (orig, _))| {
                            let tx = (pi % target_w) / 8;
                            let ty = (pi / target_w) / 8;
                            orig[3] < 128 && !skip_tiles[ty * tiles_x + tx]
                        })
                        .map(|(_, (_, comp))| Rgb8 {
                            red: comp[0],
                            green: comp[1],
                            blue: comp[2],
                        })
                        .collect();
                    let remaining = 7 - chosen.len();
                    if !edge_bg.is_empty()
                        && let Ok(bg_q) = WuQuantizer::quantize(&edge_bg, remaining)
                    {
                        chosen.extend(bg_q.palette.colors.into_iter().take(remaining));
                    }
                }
                sort_by_luminance(&mut chosen);
                for (i, color) in chosen.iter().take(7).enumerate() {
                    next_palette.colors[single_row * 16 + col_offset + i] = *color;
                }
            }
            true
        }
        ImagePaletteMode::AutoFourRows => {
            let row_palettes = build_four_area_palettes(&rgba, tiles_x, tiles_y)?;
            for (r_idx, &row) in active_rows.iter().enumerate() {
                let mut colors = row_palettes[r_idx.min(3)].to_vec();
                sort_by_luminance(&mut colors);
                for (c_idx, color) in colors.iter().take(7).enumerate() {
                    next_palette.colors[row * 16 + col_offset + c_idx] = *color;
                }
            }
            true
        }
        ImagePaletteMode::KeepCurrent => false,
    };

    // Convert active palette rows into RGB8 lookup tables (index 0 unused/transparent, 1..=7 opaque).
    let row_rgb: Vec<(usize, [Rgb8; 7])> = active_rows
        .iter()
        .map(|&row| {
            let arr =
                std::array::from_fn(|i| next_palette.colors[row * 16 + col_offset + i].to_rgb8());
            (row, arr)
        })
        .collect();

    // Map each 8×8 tile to its best palette row + 64 3bpp pixel indices (0..=7).
    let mut raw_tiles: Vec<([u8; 64], usize)> = Vec::with_capacity(tile_count);
    for ty in 0..tiles_y {
        for tx in 0..tiles_x {
            let mut best_row = row_rgb[0].0;
            let mut best_err = u64::MAX;
            let mut best_pixels = [0u8; 64];
            for &(row, ref colors) in &row_rgb {
                let (pixels, err) =
                    map_tile_to_row(&map_rgba, target_w, tx * 8, ty * 8, colors, form.dither);
                if err < best_err {
                    best_err = err;
                    best_row = row;
                    best_pixels = pixels;
                }
            }
            raw_tiles.push((best_pixels, best_row));
        }
    }

    let base_slot = form.gfx_target.base_tile();
    let budget = form.gfx_target.capacity();
    let (kept_tiles, tile_refs, flip_reused, merged) =
        if form.mode == ImageImportMode::TileSheetOnly {
            let mut kept: Vec<[u8; 64]> = Vec::new();
            for (pixels, _) in &raw_tiles {
                if kept.len() >= budget {
                    break;
                }
                kept.push(*pixels);
            }
            let refs = (0..kept.len()).map(|i| (i, 0u16)).collect::<Vec<_>>();
            (kept, refs, 0usize, 0usize)
        } else {
            let active_indices: Vec<usize> = (0..tile_count).filter(|&i| !skip_tiles[i]).collect();
            let active_raw: Vec<([u8; 64], usize)> =
                active_indices.iter().map(|&i| raw_tiles[i]).collect();
            let active_protected: Vec<bool> = active_indices
                .iter()
                .map(|&i| {
                    let Some(((px0, py0), (px1, py1))) = protected_rect else {
                        return false;
                    };
                    let tx = i % tiles_x;
                    let ty = i / tiles_x;
                    let gx = stamp_origin.0 + tx;
                    let gy = stamp_origin.1 + ty;
                    gx >= px0 && gx <= px1 && gy >= py0 && gy <= py1
                })
                .collect();
            let (kept, active_refs, flip_reused, merged) = dedup_and_fit_tiles(
                &active_raw,
                &active_protected,
                &next_palette,
                col_offset,
                budget,
                form.flip_dedup,
            );
            let mut full_refs = vec![(0usize, 0u16); tile_count];
            for (pos, &orig_idx) in active_indices.iter().enumerate() {
                full_refs[orig_idx] = active_refs[pos];
            }
            (kept, full_refs, flip_reused, merged)
        };

    // Prepare updated 128-tile GFX1C / GFX1D / GFX1E banks preserving existing tiles outside target.
    let blank = IndexedTile::new([0; 64]);
    let mut full_512 = vec![blank.clone(); 512];
    for (i, tile) in base_tiles.iter().take(512).enumerate() {
        full_512[i] = tile.clone();
    }
    full_512[0] = blank; // keep tile 0 blank/transparent
    for (i, pixels) in kept_tiles.iter().enumerate() {
        if base_slot + i < 512 {
            full_512[base_slot + i] = IndexedTile::new(*pixels);
        }
    }
    let gfx1c = matches!(
        form.gfx_target,
        ImageGfxTarget::Gfx1cAnd1d | ImageGfxTarget::Gfx1cOnly
    )
    .then(|| full_512[0..TILES_PER_GFX_FILE].to_vec());
    let gfx1d = matches!(
        form.gfx_target,
        ImageGfxTarget::Gfx1cAnd1d | ImageGfxTarget::Gfx1dOnly
    )
    .then(|| full_512[TILES_PER_GFX_FILE..256].to_vec());
    let gfx1e = matches!(form.gfx_target, ImageGfxTarget::Gfx1eOnly).then(|| {
        full_512[0x180..0x200]
            .iter()
            .map(|t| {
                let mut raw = [0u8; 64];
                for (dst, &src) in raw.iter_mut().zip(t.pixels()) {
                    *dst = src & 7;
                }
                IndexedTile::new(raw)
            })
            .collect()
    });

    // Build Layer 2 tilemap updates when not in TileSheetOnly mode.
    let mut tile_updates = Vec::new();
    if form.mode != ImageImportMode::TileSheetOnly {
        let (ox, oy) = stamp_origin;
        for ty in 0..tiles_y {
            let py = oy + ty;
            if py >= layer2.height {
                continue;
            }
            for tx in 0..tiles_x {
                let px = ox + tx;
                if px >= plane_x + 64 || px >= layer2.width {
                    continue;
                }
                let idx = ty * tiles_x + tx;
                if skip_tiles[idx] {
                    continue;
                }
                let (ref_idx, flip_bits) = tile_refs[idx];
                let row = raw_tiles[idx].1 as u16;
                let word = ((base_slot + ref_idx) as u16 & 0x03ff) | ((row & 7) << 10) | flip_bits;
                if layer2.tile(px, py).ok() != Some(word) {
                    tile_updates.push((px, py, word));
                }
            }
        }
    }

    let summary = format!(
        "Imported {}x{}: {}/{} tiles ({flip_reused} flip-reused, {merged} merged)",
        target_w,
        target_h,
        kept_tiles.len(),
        budget
    );

    Ok(ImportedOverworldImage {
        gfx1c,
        gfx1d,
        gfx1e,
        palette: palette_changed.then_some(next_palette),
        tile_updates,
        summary,
        unique_tiles: kept_tiles.len(),
        merged_tiles: merged,
        flip_reused_tiles: flip_reused,
        tile_budget: budget,
    })
}

fn sample_layer2_pixel(
    word: u16,
    dx: usize,
    dy: usize,
    base_tiles: &[IndexedTile],
    base_palette: &Palette,
) -> Option<Rgb8> {
    let tile_idx = usize::from(word & 0x03ff);
    let pal_row = usize::from((word >> 10) & 7);
    let flip_x = word & 0x4000 != 0;
    let flip_y = word & 0x8000 != 0;
    let sx = if flip_x { 7 - dx } else { dx };
    let sy = if flip_y { 7 - dy } else { dy };
    let color_idx = usize::from(base_tiles.get(tile_idx)?.pixels()[sy * 8 + sx]);
    if color_idx == 0 {
        return None;
    }
    base_palette
        .colors
        .get(pal_row * 16 + color_idx)
        .map(|c| c.to_rgb8())
}

fn resize_rgba(
    pixels: &[lm_graphics::Rgba8],
    src_w: usize,
    src_h: usize,
    dst_w: usize,
    dst_h: usize,
    filter: ImageScaleFilter,
) -> Vec<[u8; 4]> {
    if src_w == dst_w && src_h == dst_h {
        return pixels
            .iter()
            .map(|p| [p.red, p.green, p.blue, p.alpha])
            .collect();
    }
    let mut out = vec![[0u8; 4]; dst_w * dst_h];
    match filter {
        ImageScaleFilter::PixelArt => {
            for y in 0..dst_h {
                let sy = (y * src_h / dst_h).min(src_h - 1);
                for x in 0..dst_w {
                    let sx = (x * src_w / dst_w).min(src_w - 1);
                    let p = pixels[sy * src_w + sx];
                    out[y * dst_w + x] = [p.red, p.green, p.blue, p.alpha];
                }
            }
        }
        ImageScaleFilter::Smooth => {
            let scale_x = src_w as f32 / dst_w as f32;
            let scale_y = src_h as f32 / dst_h as f32;
            for y in 0..dst_h {
                let y0 = ((y as f32 * scale_y).floor() as usize).min(src_h - 1);
                let y1 = (((y + 1) as f32 * scale_y).ceil() as usize)
                    .max(y0 + 1)
                    .min(src_h);
                for x in 0..dst_w {
                    let x0 = ((x as f32 * scale_x).floor() as usize).min(src_w - 1);
                    let x1 = (((x + 1) as f32 * scale_x).ceil() as usize)
                        .max(x0 + 1)
                        .min(src_w);
                    let (mut r, mut g, mut b, mut a, mut n) = (0u32, 0u32, 0u32, 0u32, 0u32);
                    for sy in y0..y1 {
                        for sx in x0..x1 {
                            let p = pixels[sy * src_w + sx];
                            r += u32::from(p.red);
                            g += u32::from(p.green);
                            b += u32::from(p.blue);
                            a += u32::from(p.alpha);
                            n += 1;
                        }
                    }
                    let half = n / 2;
                    out[y * dst_w + x] = [
                        ((r + half) / n) as u8,
                        ((g + half) / n) as u8,
                        ((b + half) / n) as u8,
                        ((a + half) / n) as u8,
                    ];
                }
            }
        }
    }
    out
}

/// Builds 4 specialized 7-color BGR555 palettes (for Area rows 4..=7) by clustering 8×8 tiles
/// by their average RGB color via 4-color Wu quantization, then quantizing each cluster to 7 colors.
fn build_four_area_palettes(
    rgba: &[[u8; 4]],
    tiles_x: usize,
    tiles_y: usize,
) -> Result<[[Bgr555; 7]; 4], String> {
    let width = tiles_x * 8;
    let mut all_opaque = Vec::new();
    let mut tile_avgs = Vec::with_capacity(tiles_x * tiles_y);
    for ty in 0..tiles_y {
        for tx in 0..tiles_x {
            let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
            for dy in 0..8 {
                let row = (ty * 8 + dy) * width + tx * 8;
                for dx in 0..8 {
                    let p = rgba[row + dx];
                    if p[3] >= 128 {
                        r += u32::from(p[0]);
                        g += u32::from(p[1]);
                        b += u32::from(p[2]);
                        n += 1;
                        all_opaque.push(Rgb8 {
                            red: p[0],
                            green: p[1],
                            blue: p[2],
                        });
                    }
                }
            }
            if n > 0 {
                tile_avgs.push(Rgb8 {
                    red: (r / n) as u8,
                    green: (g / n) as u8,
                    blue: (b / n) as u8,
                });
            } else {
                tile_avgs.push(Rgb8::default());
            }
        }
    }
    if all_opaque.is_empty() {
        return Ok([[Bgr555(0); 7]; 4]);
    }
    let clusters = WuQuantizer::quantize(&tile_avgs, 4)
        .map_err(|error| format!("tile clustering failed: {error}"))?;
    let mut buckets: [Vec<Rgb8>; 4] = Default::default();
    for (tile_idx, &cluster_id) in clusters.indices.iter().enumerate() {
        let bucket = usize::from(cluster_id).min(3);
        let tx = tile_idx % tiles_x;
        let ty = tile_idx / tiles_x;
        for dy in 0..8 {
            let row = (ty * 8 + dy) * width + tx * 8;
            for dx in 0..8 {
                let p = rgba[row + dx];
                if p[3] >= 128 {
                    buckets[bucket].push(Rgb8 {
                        red: p[0],
                        green: p[1],
                        blue: p[2],
                    });
                }
            }
        }
    }
    let fallback = WuQuantizer::quantize(&all_opaque, 7)
        .map_err(|error| format!("fallback quantization failed: {error}"))?;
    let mut result = [[Bgr555(0); 7]; 4];
    for (b_idx, bucket) in buckets.iter().enumerate() {
        let source = if bucket.is_empty() {
            &fallback.palette.colors
        } else {
            &WuQuantizer::quantize(bucket, 7)
                .map_err(|error| format!("cluster palette quantization failed: {error}"))?
                .palette
                .colors
        };
        for i in 0..7 {
            result[b_idx][i] = source
                .get(i)
                .or_else(|| source.last())
                .copied()
                .unwrap_or(Bgr555(0));
        }
    }
    Ok(result)
}

const BAYER_4X4: [[i16; 4]; 4] = [
    [-7, 1, -5, 3],
    [5, -3, 7, -1],
    [-4, 4, -6, 2],
    [8, 0, 6, -2],
];

fn rgb_dist_sq(r0: u8, g0: u8, b0: u8, r1: u8, g1: u8, b1: u8) -> u64 {
    let dr = i64::from(r0) - i64::from(r1);
    let dg = i64::from(g0) - i64::from(g1);
    let db = i64::from(b0) - i64::from(b1);
    // Weighted slightly toward green (perceptual luminance).
    (dr * dr * 3 + dg * dg * 4 + db * db * 2) as u64
}

fn map_tile_to_row(
    rgba: &[[u8; 4]],
    width: usize,
    ox: usize,
    oy: usize,
    colors: &[Rgb8; 7],
    dither: bool,
) -> ([u8; 64], u64) {
    let mut pixels = [0u8; 64];
    let mut total_err = 0u64;
    for dy in 0..8 {
        let row = (oy + dy) * width + ox;
        for dx in 0..8 {
            let p = rgba[row + dx];
            if p[3] < 128 {
                pixels[dy * 8 + dx] = 0;
                continue;
            }
            let bias = if dither {
                BAYER_4X4[(oy + dy) & 3][(ox + dx) & 3] * 2
            } else {
                0
            };
            let tr = (i16::from(p[0]) + bias).clamp(0, 255) as u8;
            let tg = (i16::from(p[1]) + bias).clamp(0, 255) as u8;
            let tb = (i16::from(p[2]) + bias).clamp(0, 255) as u8;
            let mut best_i = 0usize;
            let mut best_d = u64::MAX;
            for (i, c) in colors.iter().enumerate() {
                let d = rgb_dist_sq(tr, tg, tb, c.red, c.green, c.blue);
                if d < best_d {
                    best_d = d;
                    best_i = i;
                }
            }
            pixels[dy * 8 + dx] = (best_i + 1) as u8;
            let chosen = colors[best_i];
            total_err += rgb_dist_sq(p[0], p[1], p[2], chosen.red, chosen.green, chosen.blue);
        }
    }
    (pixels, total_err)
}

fn flip_tile(pixels: &[u8; 64], flip_x: bool, flip_y: bool) -> [u8; 64] {
    let mut out = [0u8; 64];
    for y in 0..8 {
        let sy = if flip_y { 7 - y } else { y };
        for x in 0..8 {
            let sx = if flip_x { 7 - x } else { x };
            out[y * 8 + x] = pixels[sy * 8 + sx];
        }
    }
    out
}

fn tile_rgb_err(a: &[u8; 64], b: &[u8; 64], row_colors: &[Rgb8; 8]) -> u64 {
    let mut err = 0u64;
    for i in 0..64 {
        let ca = row_colors[usize::from(a[i]) & 7];
        let cb = row_colors[usize::from(b[i]) & 7];
        err += rgb_dist_sq(ca.red, ca.green, ca.blue, cb.red, cb.green, cb.blue);
    }
    err
}

fn sort_by_luminance(colors: &mut [Bgr555]) {
    colors.sort_by_key(|c| {
        let r = c.to_rgb8();
        u32::from(r.red) * 3 + u32::from(r.green) * 4 + u32::from(r.blue) * 2
    });
}

fn tile_edge_energy(pixels: &[u8; 64], lut: &[Rgb8; 8]) -> f64 {
    let mut sum = 0u64;
    for y in 0..8 {
        for x in 0..8 {
            let c = lut[usize::from(pixels[y * 8 + x]) & 7];
            if x + 1 < 8 {
                let r = lut[usize::from(pixels[y * 8 + x + 1]) & 7];
                sum += rgb_dist_sq(c.red, c.green, c.blue, r.red, r.green, r.blue);
            }
            if y + 1 < 8 {
                let d = lut[usize::from(pixels[(y + 1) * 8 + x]) & 7];
                sum += rgb_dist_sq(c.red, c.green, c.blue, d.red, d.green, d.blue);
            }
        }
    }
    ((sum as f64) / (112.0 * 9.0 * 255.0 * 255.0)).sqrt()
}

/// Downsamples an 8x8 indexed tile into a 4x4 RGB average for fast perceptual medoid pre-screening.
fn tile_sig_4x4(pixels: &[u8; 64], lut: &[Rgb8; 8]) -> [[u8; 3]; 16] {
    let mut sig = [[0u8; 3]; 16];
    for by in 0..4 {
        for bx in 0..4 {
            let (mut r, mut g, mut b) = (0u16, 0u16, 0u16);
            for dy in 0..2 {
                for dx in 0..2 {
                    let c = lut[usize::from(pixels[(by * 2 + dy) * 8 + (bx * 2 + dx)]) & 7];
                    r += u16::from(c.red);
                    g += u16::from(c.green);
                    b += u16::from(c.blue);
                }
            }
            sig[by * 4 + bx] = [(r / 4) as u8, (g / 4) as u8, (b / 4) as u8];
        }
    }
    sig
}

fn sig_4x4_err(a: &[[u8; 3]; 16], b: &[[u8; 3]; 16]) -> u64 {
    let mut err = 0u64;
    for i in 0..16 {
        err += rgb_dist_sq(a[i][0], a[i][1], a[i][2], b[i][0], b[i][1], b[i][2]);
    }
    err
}

fn flip_sig_4x4(sig: &[[u8; 3]; 16], fx: bool, fy: bool) -> [[u8; 3]; 16] {
    let mut out = [[0u8; 3]; 16];
    for y in 0..4 {
        let sy = if fy { 3 - y } else { y };
        for x in 0..4 {
            let sx = if fx { 3 - x } else { x };
            out[y * 4 + x] = sig[sy * 4 + sx];
        }
    }
    out
}

type DedupFitResult = (Vec<[u8; 64]>, Vec<(usize, u16)>, usize, usize);

fn dedup_and_fit_tiles(
    raw_tiles: &[([u8; 64], usize)],
    protected: &[bool],
    palette: &Palette,
    col_offset: usize,
    budget: usize,
    flip_dedup: bool,
) -> DedupFitResult {
    let mut index_map: HashMap<[u8; 64], usize> = HashMap::new();
    let mut uniques: Vec<[u8; 64]> = Vec::new();
    let mut unique_rows: Vec<usize> = Vec::new();
    let mut unique_protected: Vec<bool> = Vec::new();
    let mut counts: Vec<usize> = Vec::new();
    let mut initial_refs: Vec<(usize, u16)> = Vec::with_capacity(raw_tiles.len());
    let mut flip_reused = 0usize;

    let orientations: &[(bool, bool, u16)] = if flip_dedup {
        &[
            (false, false, 0x0000),
            (true, false, 0x4000),
            (false, true, 0x8000),
            (true, true, 0xc000),
        ]
    } else {
        &[(false, false, 0x0000)]
    };

    for (tile_i, &(ref pixels, row)) in raw_tiles.iter().enumerate() {
        let is_prot = protected.get(tile_i).copied().unwrap_or(false);
        let mut found = None;
        for &(fx, fy, bits) in orientations {
            let candidate = if fx || fy {
                flip_tile(pixels, fx, fy)
            } else {
                *pixels
            };
            if let Some(&id) = index_map.get(&candidate) {
                found = Some((id, bits));
                if bits != 0 {
                    flip_reused += 1;
                }
                break;
            }
        }
        if let Some((id, bits)) = found {
            counts[id] += 1;
            unique_protected[id] |= is_prot;
            initial_refs.push((id, bits));
        } else {
            let id = uniques.len();
            index_map.insert(*pixels, id);
            uniques.push(*pixels);
            unique_rows.push(row.min(7));
            unique_protected.push(is_prot);
            counts.push(1);
            initial_refs.push((id, 0));
        }
    }

    if uniques.len() <= budget || budget == 0 {
        return (uniques, initial_refs, flip_reused, 0);
    }

    let mut row_luts: [[Rgb8; 8]; 8] = [[Rgb8::default(); 8]; 8];
    for (row, lut) in row_luts.iter_mut().enumerate() {
        lut[0] = palette
            .colors
            .first()
            .copied()
            .unwrap_or(Bgr555(0))
            .to_rgb8();
        for (offset, entry) in lut[1..8].iter_mut().enumerate() {
            *entry = palette
                .colors
                .get(row * 16 + col_offset + offset)
                .copied()
                .unwrap_or(Bgr555(0))
                .to_rgb8();
        }
    }

    // Perceptual importance-weighted farthest-first medoid selection using fast 4x4 signatures.
    // Collapses near-identical flat lava/sky/rock tiles into a few slots while preserving distinct
    // architectural silhouettes, bridges, stairs, arches, and character details.
    let n = uniques.len();
    let sigs: Vec<[[u8; 3]; 16]> = (0..n)
        .map(|i| tile_sig_4x4(&uniques[i], &row_luts[unique_rows[i]]))
        .collect();
    let weights: Vec<f64> = (0..n)
        .map(|i| {
            let freq = 1.0 + (counts[i] as f64).ln();
            let edge = 1.0 + 2.5 * tile_edge_energy(&uniques[i], &row_luts[unique_rows[i]]);
            freq * edge
        })
        .collect();

    let mut selected = vec![false; n];
    let mut kept_old_ids = Vec::with_capacity(budget);
    let mut min_dist = vec![u64::MAX; n];

    // Lock all unique tiles belonging to the user's protected hero marquee region first.
    let mut seed_ids: Vec<usize> = (0..n).filter(|&i| unique_protected[i]).collect();
    if seed_ids.is_empty() {
        let first = (0..n)
            .max_by(|&a, &b| counts[a].cmp(&counts[b]).then_with(|| b.cmp(&a)))
            .unwrap_or(0);
        seed_ids.push(first);
    } else if seed_ids.len() > budget {
        seed_ids.sort_by(|&a, &b| counts[b].cmp(&counts[a]).then_with(|| a.cmp(&b)));
        seed_ids.truncate(budget);
    }
    for &sid in &seed_ids {
        selected[sid] = true;
        kept_old_ids.push(sid);
    }
    // Initialize min_dist against all locked seed tiles.
    for &sid in &seed_ids {
        let vars: Vec<[[u8; 3]; 16]> = orientations
            .iter()
            .map(|&(fx, fy, _)| flip_sig_4x4(&sigs[sid], fx, fy))
            .collect();
        for i in 0..n {
            if selected[i] {
                continue;
            }
            let mut d = min_dist[i];
            for var in &vars {
                let candidate = sig_4x4_err(&sigs[i], var);
                if candidate < d {
                    d = candidate;
                }
            }
            min_dist[i] = d;
        }
    }

    while kept_old_ids.len() < budget {
        let mut best_next = 0usize;
        let mut best_score = -1.0_f64;
        for i in 0..n {
            if selected[i] {
                continue;
            }
            let score = (min_dist[i] as f64) * weights[i];
            if score > best_score {
                best_score = score;
                best_next = i;
            }
        }
        selected[best_next] = true;
        kept_old_ids.push(best_next);
        if kept_old_ids.len() == budget {
            break;
        }
        let newest_vars: Vec<[[u8; 3]; 16]> = orientations
            .iter()
            .map(|&(fx, fy, _)| flip_sig_4x4(&sigs[best_next], fx, fy))
            .collect();
        for i in 0..n {
            if selected[i] {
                continue;
            }
            let mut d = min_dist[i];
            for var in &newest_vars {
                let candidate = sig_4x4_err(&sigs[i], var);
                if candidate < d {
                    d = candidate;
                }
            }
            min_dist[i] = d;
        }
    }

    let mut old_to_new: Vec<Option<usize>> = vec![None; n];
    let mut kept_tiles = Vec::with_capacity(budget);
    for (new_id, &old_id) in kept_old_ids.iter().enumerate() {
        old_to_new[old_id] = Some(new_id);
        kept_tiles.push(uniques[old_id]);
    }
    let kept_oriented: Vec<Vec<(usize, u16, [u8; 64])>> = kept_tiles
        .iter()
        .enumerate()
        .map(|(new_id, tile)| {
            orientations
                .iter()
                .map(|&(fx, fy, bits)| (new_id, bits, flip_tile(tile, fx, fy)))
                .collect()
        })
        .collect();

    let mut merge_cache: HashMap<(usize, u16, usize), (usize, u16)> = HashMap::new();
    let mut merged_refs = Vec::with_capacity(raw_tiles.len());
    let merged_count = uniques.len() - budget;

    for (tile_idx, &(old_id, orig_bits)) in initial_refs.iter().enumerate() {
        if let Some(new_id) = old_to_new[old_id] {
            merged_refs.push((new_id, orig_bits));
            continue;
        }
        let row = raw_tiles[tile_idx].1.min(7);
        let mapped = *merge_cache
            .entry((old_id, orig_bits, row))
            .or_insert_with(|| {
                let target = &raw_tiles[tile_idx].0;
                let lut = &row_luts[row];
                let mut best = (0usize, 0u16);
                let mut best_err = u64::MAX;
                for variants in &kept_oriented {
                    for &(new_id, bits, ref variant) in variants {
                        let err = tile_rgb_err(target, variant, lut);
                        if err < best_err {
                            best_err = err;
                            best = (new_id, bits);
                        }
                    }
                }
                best
            });
        if mapped.1 != 0 {
            flip_reused += 1;
        }
        merged_refs.push(mapped);
    }

    (kept_tiles, merged_refs, flip_reused, merged_count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_test_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(rgba).unwrap();
        }
        out
    }

    #[test]
    fn flip_dedup_reuses_mirrored_tiles_and_presets_preserve_object_rows() {
        // 16x8 image: left 8x8 tile has a diagonal stripe; right 8x8 is its exact horizontal mirror.
        let mut rgba = vec![0u8; 16 * 8 * 4];
        for y in 0..8 {
            for x in 0..8 {
                let c: [u8; 4] = if x <= y {
                    [206, 17, 65, 255]
                } else {
                    [240, 244, 248, 255]
                };
                rgba[(y * 16 + x) * 4..(y * 16 + x) * 4 + 4].copy_from_slice(&c);
                let mx = 15 - x;
                rgba[(y * 16 + mx) * 4..(y * 16 + mx) * 4 + 4].copy_from_slice(&c);
            }
        }
        let png = encode_test_png(16, 8, &rgba);
        let base_pal = Palette {
            colors: vec![Bgr555(0x1234); 256],
        };
        let layer2 = OverworldLayer::new(128, 64, vec![0; 128 * 64]).unwrap();
        let form = ImageImportForm {
            mode: ImageImportMode::StampAtCursor,
            palette_mode: ImagePaletteMode::AutoSingleRow,
            single_palette_row: 5,
            gfx_target: ImageGfxTarget::Gfx1cOnly,
            filter: ImageScaleFilter::PixelArt,
            dither: false,
            flip_dedup: true,
            ..Default::default()
        };
        let imported =
            import_overworld_image(&png, &form, &base_pal, &[], &layer2, 0, 4, 4, None).unwrap();
        assert_eq!(imported.unique_tiles, 1);
        assert_eq!(imported.flip_reused_tiles, 1);
        assert_eq!(imported.merged_tiles, 0);
        assert_eq!(imported.tile_updates.len(), 2);
        assert_eq!(imported.tile_updates[0].2 & 0x4000, 0);
        assert_eq!(imported.tile_updates[1].2 & 0x4000, 0x4000);
        assert_eq!(
            imported.tile_updates[0].2 & 0x03ff,
            imported.tile_updates[1].2 & 0x03ff
        );

        for preset in OverworldThemePreset::ALL {
            let applied = preset.apply(&base_pal);
            // Object row 4 col 9 (index 73) and sprite row 8 col 1 (index 129) must remain untouched.
            assert_eq!(applied.colors[4 * 16 + 9], Bgr555(0x1234));
            assert_eq!(applied.colors[8 * 16 + 1], Bgr555(0x1234));
            // Area row 5 col 2 must be written.
            assert_ne!(applied.colors[5 * 16 + 2], Bgr555(0x1234));
        }
    }

    #[test]
    fn budget_overflow_merges_excess_tiles_cleanly() {
        // 128x72 = 16*9 = 144 distinct tiles, exceeding Gfx1cOnly's 127-tile budget.
        let (w, h) = (128usize, 72usize);
        let mut rgba = vec![0u8; w * h * 4];
        for ty in 0..9 {
            for tx in 0..16 {
                let id = ty * 16 + tx + 1;
                for dy in 0..8 {
                    for dx in 0..8 {
                        let bit = ((id >> ((dx + dy) & 7)) & 1) as u8;
                        let v = if bit == 1
                            || (dx == 0 && dy == (id % 8))
                            || (dx == 1 && dy == ((id / 8) % 8))
                        {
                            240
                        } else {
                            24
                        };
                        let off = ((ty * 8 + dy) * w + (tx * 8 + dx)) * 4;
                        rgba[off..off + 4].copy_from_slice(&[v, 64, 255 - v, 255]);
                    }
                }
            }
        }
        let png = encode_test_png(w as u32, h as u32, &rgba);
        let base_pal = Palette {
            colors: vec![Bgr555(0); 256],
        };
        let layer2 = OverworldLayer::new(128, 64, vec![0; 128 * 64]).unwrap();
        let form = ImageImportForm {
            mode: ImageImportMode::StampAtCursor,
            palette_mode: ImagePaletteMode::AutoSingleRow,
            single_palette_row: 4,
            gfx_target: ImageGfxTarget::Gfx1cOnly,
            filter: ImageScaleFilter::PixelArt,
            dither: false,
            flip_dedup: false,
            ..Default::default()
        };
        let imported =
            import_overworld_image(&png, &form, &base_pal, &[], &layer2, 0, 0, 0, None).unwrap();
        assert_eq!(imported.unique_tiles, 127);
        assert!(imported.merged_tiles > 0);
        assert_eq!(imported.tile_budget, 127);
        assert!(imported.gfx1c.is_some());
        assert!(imported.gfx1d.is_none());
    }

    #[test]
    fn stamp_skips_transparent_tiles_and_preserves_map_underneath() {
        // 16x8 PNG: left 8x8 is fully transparent; right 8x8 has a solid ketchup-red 4x4 center.
        let mut rgba = vec![0u8; 16 * 8 * 4];
        for y in 2..6 {
            for x in 10..14 {
                rgba[(y * 16 + x) * 4..(y * 16 + x) * 4 + 4].copy_from_slice(&[206, 17, 65, 255]);
            }
        }
        let png = encode_test_png(16, 8, &rgba);
        let mut base_pal = Palette {
            colors: vec![Bgr555(0); 256],
        };
        base_pal.colors[4 * 16 + 1] = Bgr555::from_rgb8(Rgb8 {
            red: 24,
            green: 12,
            blue: 12,
        });
        let bg_tile = IndexedTile::new([1; 64]);
        let mut layer2 = OverworldLayer::new(128, 64, vec![0; 128 * 64]).unwrap();
        layer2.set_tile(4, 4, 1 | (4 << 10)).unwrap();
        layer2.set_tile(5, 4, 1 | (4 << 10)).unwrap();
        let form = ImageImportForm {
            mode: ImageImportMode::StampAtCursor,
            palette_mode: ImagePaletteMode::AutoSingleRow,
            single_palette_row: 6,
            gfx_target: ImageGfxTarget::Gfx1dOnly,
            filter: ImageScaleFilter::PixelArt,
            dither: false,
            flip_dedup: true,
            ..Default::default()
        };
        let imported = import_overworld_image(
            &png,
            &form,
            &base_pal,
            &[IndexedTile::new([0; 64]), bg_tile],
            &layer2,
            0,
            4,
            4,
            None,
        )
        .unwrap();
        // Fully transparent left tile (4,4) must be skipped; only (5,4) is updated.
        assert_eq!(imported.unique_tiles, 1);
        assert_eq!(imported.tile_updates.len(), 1);
        assert_eq!(imported.tile_updates[0].0, 5);
        assert_eq!(imported.tile_updates[0].1, 4);
        assert_eq!(imported.tile_updates[0].2 & 0x03ff, 0x80);
    }

    #[test]
    fn flood_fill_outer_bg_preserves_enclosed_interior_white_and_locks_marquee() {
        // 24x24: white outer border, solid red hollow square at 8..16, enclosed white 4x4 at 10..14.
        let mut rgba = vec![[255u8, 255, 255, 255]; 24 * 24];
        for y in 6..18 {
            for x in 6..18 {
                if !(10..14).contains(&x) || !(10..14).contains(&y) {
                    rgba[y * 24 + x] = [206, 17, 65, 255];
                }
            }
        }
        flood_fill_outer_background(&mut rgba, 24, 24, 24);
        assert_eq!(rgba[0][3], 0); // outer corner keyed out
        assert_eq!(rgba[12 * 24 + 12], [255, 255, 255, 255]); // enclosed white preserved!
        assert_eq!(rgba[7 * 24 + 7][3], 255); // red border preserved

        // Verify protected tile inside marquee is locked when budget is tight (budget = 2).
        let mut raw_tiles = Vec::new();
        let mut protected = Vec::new();
        for _ in 0..10 {
            raw_tiles.push(([1u8; 64], 4));
            protected.push(false);
        }
        // One high-contrast unprotected distractor
        let mut distractor = [1u8; 64];
        distractor[..32].fill(7);
        raw_tiles.push((distractor, 4));
        protected.push(false);
        // One subtle unique protected hero tile (1 pixel different from [1; 64])
        let mut hero = [1u8; 64];
        hero[0] = 2;
        raw_tiles.push((hero, 4));
        protected.push(true);

        let mut pal = Palette {
            colors: vec![Bgr555(0); 256],
        };
        pal.colors[4 * 16 + 1] = Bgr555::from_rgb8(Rgb8 {
            red: 10,
            green: 10,
            blue: 10,
        });
        pal.colors[4 * 16 + 2] = Bgr555::from_rgb8(Rgb8 {
            red: 18,
            green: 10,
            blue: 10,
        });
        pal.colors[4 * 16 + 7] = Bgr555::from_rgb8(Rgb8 {
            red: 255,
            green: 255,
            blue: 255,
        });

        let (kept, _, _, merged) = dedup_and_fit_tiles(&raw_tiles, &protected, &pal, 1, 2, false);
        assert_eq!(kept.len(), 2);
        assert_eq!(merged, 1);
        assert!(
            kept.contains(&hero),
            "protected hero tile must never be evicted"
        );
    }
}
