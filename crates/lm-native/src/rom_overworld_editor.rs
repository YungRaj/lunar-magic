use crate::{
    document_loader::DocumentLoader,
    level_editor_forms,
    overworld_editor_animation::OverworldAnimationPanel,
    overworld_editor_palette::OverworldPalettePanel,
    overworld_editor_records::OverworldRecordPanels,
    overworld_editor_render::{self, OverworldAssets},
};
use eframe::egui;
use lm_app::{
    AppState, Command, ExtendedUiTextKey as Key, LocalizationCatalog,
    NativeCustomOverworldSpriteController, NativeCustomOverworldSpriteEdit, OverworldController,
    OverworldControllerEdit, OverworldLayerId, ProfiledControllerSnapshot,
    SmwMainOverworldLayer2Controller,
};
use lm_graphics::{Bgr555, Palette, PaletteOwnership, Rgb8};
use lm_overworld::{
    OverworldEndpoint, OverworldPathDirection, OverworldPathLink, OverworldPathLinkTable,
    OverworldPathTarget, OverworldWarpEndpoint, Submap,
};

use lm_project::{CompleteOverworldFile, CompleteOverworldShape};
use std::collections::{BTreeMap, BTreeSet};

fn composed_storage_tile(
    rect: egui::Rect,
    position: egui::Pos2,
    frame_size: [usize; 2],
    state: lm_app::EmulatorRuntimeState,
) -> Option<(usize, usize)> {
    if state.game_mode != 0x0e {
        return None;
    }
    let plane_x = match state.overworld_submap {
        0 => 0,
        1..=6 => 64,
        _ => return None,
    };
    let (pixel_x, pixel_y) =
        overworld_editor_render::selected_tile(rect, position, frame_size[0], frame_size[1])?;
    // The composed frame reserves x=0..15 and y=0..39 for the Layer-3 border/HUD.
    let playfield_x = pixel_x.checked_sub(16)?;
    let playfield_y = pixel_y.checked_sub(40)?;
    if playfield_x >= 224 || playfield_y >= 160 {
        return None;
    }
    let world_x = (usize::from(state.camera_x) + pixel_x) & 0x1ff;
    let world_y = (usize::from(state.camera_y) + pixel_y) & 0x1ff;
    Some((plane_x + world_x / 8, world_y / 8))
}

const NATIVE_OVERWORLD_MAPS: [(&str, u16, u16); 7] = [
    ("00 Main Overworld", 0, 0),
    ("01 Yoshi's Island", 0x01ef, 0x01d8),
    ("02 Vanilla Dome", 0x01ef, 0x0080),
    ("03 Forest of Illusion", 0x01ef, 0x0128),
    ("04 Valley of Bowser", 0x00f0, 0x01d8),
    ("05 Special World", 0x00f0, 0x0080),
    ("06 Star World", 0x00f0, 0x0128),
];

fn composed_overworld_state(
    map: usize,
    main_camera: (usize, usize),
) -> lm_app::EmulatorRuntimeState {
    let (_, camera_x, camera_y) = NATIVE_OVERWORLD_MAPS[map.min(NATIVE_OVERWORLD_MAPS.len() - 1)];
    lm_app::EmulatorRuntimeState {
        game_mode: 0x0e,
        sublevel: 0,
        translevel: 0,
        overworld_submap: u8::try_from(map).unwrap_or_default(),
        camera_x: if map == 0 {
            u16::try_from(main_camera.0).unwrap_or_default()
        } else {
            camera_x
        },
        camera_y: if map == 0 {
            u16::try_from(main_camera.1).unwrap_or_default()
        } else {
            camera_y
        },
    }
}

fn main_overview_camera(pixel_x: usize, pixel_y: usize) -> (usize, usize) {
    (
        pixel_x.saturating_sub(112).min(288),
        pixel_y.saturating_sub(80).min(352),
    )
}

fn pan_main_overworld_camera(
    camera: (usize, usize),
    delta: egui::Vec2,
    scale: egui::Vec2,
) -> (usize, usize) {
    let x = (camera.0 as f32 - delta.x / scale.x.max(f32::EPSILON))
        .round()
        .clamp(0.0, 288.0) as usize;
    let y = (camera.1 as f32 - delta.y / scale.y.max(f32::EPSILON))
        .round()
        .clamp(0.0, 352.0) as usize;
    (x, y)
}

fn ow_text(catalog: Option<&LocalizationCatalog>, key: lm_app::ExtendedUiTextKey) -> String {
    crate::frontend_ui::extended_localized_text(catalog, key)
}

#[cfg(test)]
mod canvas_tests;
mod commit;
mod helpers;
mod image_import;
mod lifecycle;
mod main_canvas;
mod main_panels;
mod transfer;
use helpers::*;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Panel {
    #[default]
    Records,
    Palette,
    Animation,
    NativeSprites,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct PendingEditorTransitionSave {
    transition: Command,
    final_revision: u64,
    intermediate_command: Option<Command>,
}

#[cfg(test)]
mod overworld_sprite_gesture_oracle_tests {
    use std::{fs, path::PathBuf};

    const FIXTURES: [(&str, &str); 3] = [
        (
            "selected-two.png",
            "03e534d27b83d07478eb4dc3e663884318d6e1476f0c265f91d91c54f53e27cc",
        ),
        (
            "alt-property-dialog.png",
            "68c267ae6b6fd3bb42182038e74b4aaa0f509d87ca5c32543f93bcb2b73838de",
        ),
        (
            "right-drag-group.png",
            "b2d40f58ded2df2cae8c2bd70f14addc5c706346a6485455e41981d11ce8b969",
        ),
    ];

    fn fixture_directory() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/oracle-work/lm363/pristine-us/overworld-sprite-gestures")
    }

    #[test]
    fn retained_lunar_magic_overworld_sprite_gestures_are_hash_and_structure_bound() {
        for (name, expected_sha256) in FIXTURES {
            let bytes = fs::read(fixture_directory().join(name)).unwrap();
            assert_eq!(lm_oracle::sha256_hex(&bytes), expected_sha256, "{name}");
            assert_eq!(
                bytes.get(..8),
                Some(b"\x89PNG\r\n\x1a\n".as_slice()),
                "{name}"
            );
            assert_eq!(bytes.get(12..16), Some(b"IHDR".as_slice()), "{name}");
            assert_eq!(
                u32::from_be_bytes(bytes[16..20].try_into().unwrap()),
                1202,
                "{name}"
            );
            assert_eq!(
                u32::from_be_bytes(bytes[20..24].try_into().unwrap()),
                1252,
                "{name}"
            );
            assert_eq!(bytes[24], 8, "{name}");
            assert_eq!(bytes[25], 6, "{name}");
            assert!(bytes.windows(4).any(|chunk| chunk == b"IDAT"), "{name}");
            assert_eq!(&bytes[bytes.len() - 8..bytes.len() - 4], b"IEND", "{name}");
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum MapPaintTool {
    #[default]
    Select,
    Brush,
    Rectangle,
    Fill,
    Replace,
    Marquee,
    NativeSprite,
    RouteSource,
    RouteDestination,
    WarpSource,
    WarpDestination,
    EventReveal,
    SpecialEventReveal,
    Layer2EventTile,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum OverworldSubeditor {
    LevelNames,
    Messages,
    EventReveals,
    EventNumbers,
    SpecialEvents,
    EventTilemaps,
    Settings,
    Warps,
    PathLinks,
    PlayerStarts,
    BossSequences,
    Graphics,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct TileSelection {
    layer: usize,
    anchor: (usize, usize),
    current: (usize, usize),
}

impl TileSelection {
    fn bounds(self) -> ((usize, usize), (usize, usize)) {
        (
            (
                self.anchor.0.min(self.current.0),
                self.anchor.1.min(self.current.1),
            ),
            (
                self.anchor.0.max(self.current.0),
                self.anchor.1.max(self.current.1),
            ),
        )
    }

    fn size(self) -> (usize, usize) {
        let ((x0, y0), (x1, y1)) = self.bounds();
        (x1 - x0 + 1, y1 - y0 + 1)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct TileClipboard {
    layer: usize,
    width: usize,
    height: usize,
    tiles: Vec<u16>,
}

fn paint_tool_samples_tile(tool: MapPaintTool, clicked: bool, ctrl: bool) -> bool {
    clicked
        && ctrl
        && matches!(
            tool,
            MapPaintTool::Brush
                | MapPaintTool::Rectangle
                | MapPaintTool::Fill
                | MapPaintTool::Replace
        )
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PendingClose {
    Editor,
    Application,
}

struct PendingOpen {
    profiled: ProfiledControllerSnapshot,
    slot: String,
    rom_path: Option<std::path::PathBuf>,
}

struct PendingLoad {
    open: PendingOpen,
    slot: u16,
}

struct Workspace {
    controller: OverworldController,
    profiled: ProfiledControllerSnapshot,
    slot: u16,
    image: lm_rom::RomImage,
    ownership: PaletteOwnership,
    assets: OverworldAssets,
    baseline_animation_options: [crate::overworld_editor_render::OverworldAnimationOptions; 7],
    native_appearances: Option<lm_render::NativeOverworldAppearancePair>,
    native_sprites: NativeCustomOverworldSpriteController,
    native_sprite_layout: lm_profile::SmwUsV1NativeCustomOverworldSpriteLayout,
}

#[derive(Clone)]
struct NativeSpriteForm {
    map: usize,
    index: usize,
    id: String,
    x: String,
    y: String,
    screen: String,
    extra: String,
}

struct NativeSpritePropertyDialog {
    form: NativeSpriteForm,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct NativeSpriteDrag {
    map: usize,
    anchor: (usize, usize),
    selected: Vec<usize>,
    kind: NativeSpriteDragKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum NativeSpriteDragKind {
    Move,
    Duplicate,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum NativeSpriteSecondaryAction {
    EditProperties(usize),
    DuplicateSelection,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct NativeSpriteMarquee {
    map: usize,
    anchor: (usize, usize),
    baseline: BTreeSet<usize>,
    current: (usize, usize),
}

impl Default for NativeSpriteForm {
    fn default() -> Self {
        Self {
            map: 0,
            index: 0,
            id: "00".into(),
            x: "0000".into(),
            y: "0000".into(),
            screen: "00".into(),
            extra: String::new(),
        }
    }
}

const MAIN_OVERWORLD_UNDO_LIMIT: usize = 128;

#[derive(Clone)]
struct MainOverworldSnapshot {
    layer1: lm_overworld::OverworldLayer,
    layer2: lm_overworld::OverworldLayer,
    paths: OverworldPathLinkTable,
    layer1_map16: lm_level::Map16SetFile,
    player_starts: Option<lm_overworld::NativeOverworldPlayerStarts>,
    warps: Option<lm_overworld::OverworldWarpLinkTable>,
    event_numbers: Option<lm_overworld::EventNumberMap>,
    level_names: Option<lm_overworld::NativeOverworldLevelNameTable>,
    event_tilemaps: Option<lm_overworld::EventTilemapBuffers>,
    special_events: Option<lm_overworld::SpecialEventRevealTable>,
    messages: Option<Vec<lm_overworld::OverworldMessage>>,
    palette_overrides: [Option<Palette>; 14],
    custom_palettes: Option<lm_profile::CustomOverworldPaletteTable>,
    silent_events: Option<lm_profile::OverworldSilentEventTable>,
    silent_events_upgrade_grouped: bool,
    layer2_event_tiles: Option<lm_profile::OverworldLayer2EventTileBuffer>,
    layer2_event_groups: Option<lm_profile::OverworldLayer2EventGroups>,
    gfx1c_override: Option<Vec<lm_graphics::IndexedTile>>,
    gfx1d_override: Option<Vec<lm_graphics::IndexedTile>>,
    gfx1e_override: Option<Vec<lm_graphics::IndexedTile>>,
    overworld_settings: lm_level::ExpandedOverworldSettings,
    exgfx_overrides: BTreeMap<u16, Vec<lm_graphics::IndexedTile>>,
    event_reveals: Option<lm_overworld::EventRevealTable>,
    native_sprites_table: Option<lm_overworld::NativeCustomOverworldSpriteTable>,
    animation_options: [crate::overworld_editor_render::OverworldAnimationOptions; 7],
    submap_exanimations: [Option<lm_graphics::CompactExAnimation>; 7],
    overworld_music: Option<lm_profile::OverworldSubmapMusicTable>,
    gameplay_options: Option<lm_profile::OverworldGameplayOptions>,
}

struct MainLayer2Workspace {
    image: lm_rom::RomImage,
    controller: SmwMainOverworldLayer2Controller,
    original_paths: OverworldPathLinkTable,
    paths: OverworldPathLinkTable,
    paths_revision: u64,
    baseline_player_starts: Option<lm_overworld::NativeOverworldPlayerStarts>,
    player_starts: Option<lm_overworld::NativeOverworldPlayerStarts>,
    player_starts_revision: u64,
    baseline_warps: Option<lm_overworld::OverworldWarpLinkTable>,
    warps: Option<lm_overworld::OverworldWarpLinkTable>,
    warps_revision: u64,
    baseline_event_numbers: Option<lm_overworld::EventNumberMap>,
    event_numbers: Option<lm_overworld::EventNumberMap>,
    event_numbers_revision: u64,
    baseline_level_names: Option<lm_overworld::NativeOverworldLevelNameTable>,
    level_names: Option<lm_overworld::NativeOverworldLevelNameTable>,
    level_names_revision: u64,
    baseline_event_tilemaps: Option<lm_overworld::EventTilemapBuffers>,
    event_tilemaps: Option<lm_overworld::EventTilemapBuffers>,
    event_tilemaps_revision: u64,
    baseline_special_events: Option<lm_overworld::SpecialEventRevealTable>,
    special_events: Option<lm_overworld::SpecialEventRevealTable>,
    special_events_revision: u64,
    baseline_messages: Option<Vec<lm_overworld::OverworldMessage>>,
    messages: Option<Vec<lm_overworld::OverworldMessage>>,
    messages_revision: u64,
    baseline_event_reveals: Option<lm_overworld::EventRevealTable>,
    event_reveals: Option<lm_overworld::EventRevealTable>,
    event_reveals_revision: u64,
    native_sprite_layout: Option<lm_profile::SmwUsV1NativeCustomOverworldSpriteLayout>,
    native_sprites: Option<NativeCustomOverworldSpriteController>,
    native_sprites_revision: u64,
    palette: Palette,
    palette_overrides: [Option<Palette>; 14],
    baseline_custom_palettes: Option<lm_profile::CustomOverworldPaletteTable>,
    custom_palettes: Option<lm_profile::CustomOverworldPaletteTable>,
    palette_revision: u64,
    baseline_silent_events: Option<lm_profile::OverworldSilentEventTable>,
    silent_events: Option<lm_profile::OverworldSilentEventTable>,
    silent_events_grouped: bool,
    silent_events_upgrade_grouped: bool,
    silent_events_revision: u64,
    baseline_layer2_event_tiles: Option<lm_profile::OverworldLayer2EventTileBuffer>,
    layer2_event_tiles: Option<lm_profile::OverworldLayer2EventTileBuffer>,
    layer2_event_tiles_revision: u64,
    baseline_layer2_event_groups: Option<lm_profile::OverworldLayer2EventGroups>,
    layer2_event_groups: Option<lm_profile::OverworldLayer2EventGroups>,
    layer2_event_groups_revision: u64,
    event_reveal_rules: Option<lm_profile::OverworldEventRevealTileRules>,
    assets: OverworldAssets,
    layer1: lm_overworld::OverworldLayer,
    baseline_layer1: lm_overworld::OverworldLayer,
    layer1_revision: u64,
    baseline_layer1_map16: lm_level::Map16SetFile,
    layer1_map16: lm_level::Map16SetFile,
    layer1_map16_revision: u64,
    baseline_gfx1c1d: Vec<lm_graphics::IndexedTile>,
    gfx1c_override: Option<Vec<lm_graphics::IndexedTile>>,
    gfx1d_override: Option<Vec<lm_graphics::IndexedTile>>,
    gfx1e_override: Option<Vec<lm_graphics::IndexedTile>>,
    baseline_overworld_settings: lm_level::ExpandedOverworldSettings,
    overworld_settings: lm_level::ExpandedOverworldSettings,
    overworld_settings_installed: bool,
    overworld_settings_revision: u64,
    exgfx_overrides: BTreeMap<u16, Vec<lm_graphics::IndexedTile>>,
    active_vram_submap: usize,
    gfx_revision: u64,
    baseline_animation_options: [crate::overworld_editor_render::OverworldAnimationOptions; 7],
    animation_options_revision: u64,
    baseline_submap_exanimations: [Option<lm_graphics::CompactExAnimation>; 7],
    submap_exanimation_blocks: [Option<lm_rats::RatsBlock>; 7],
    overworld_animation_auxiliary: Option<lm_rats::RatsBlock>,
    submap_exanimations_revision: u64,
    baseline_overworld_music: Option<lm_profile::OverworldSubmapMusicTable>,
    overworld_music: Option<lm_profile::OverworldSubmapMusicTable>,
    overworld_music_revision: u64,
    baseline_gameplay_options: Option<lm_profile::OverworldGameplayOptions>,
    gameplay_options: Option<lm_profile::OverworldGameplayOptions>,
    gameplay_options_revision: u64,
    undo_stack: Vec<MainOverworldSnapshot>,
    redo_stack: Vec<MainOverworldSnapshot>,
}

impl MainLayer2Workspace {
    fn has_non_path_changes(&self) -> bool {
        self.controller.is_modified()
            || self.layer1 != self.baseline_layer1
            || self.layer1_map16 != self.baseline_layer1_map16
            || self.player_starts != self.baseline_player_starts
            || self.warps != self.baseline_warps
            || self.event_numbers != self.baseline_event_numbers
            || self.level_names != self.baseline_level_names
            || self.event_tilemaps != self.baseline_event_tilemaps
            || self.special_events != self.baseline_special_events
            || self.messages != self.baseline_messages
            || self.palette_overrides.iter().any(Option::is_some)
            || self.custom_palettes != self.baseline_custom_palettes
            || self.silent_events != self.baseline_silent_events
            || self.silent_events_upgrade_grouped
            || self.layer2_event_tiles != self.baseline_layer2_event_tiles
            || self.layer2_event_groups != self.baseline_layer2_event_groups
            || self.gfx1c_override.is_some()
            || self.gfx1d_override.is_some()
            || self.gfx1e_override.is_some()
            || self.overworld_settings != self.baseline_overworld_settings
            || !self.exgfx_overrides.is_empty()
            || self.event_reveals != self.baseline_event_reveals
            || self
                .native_sprites
                .as_ref()
                .is_some_and(NativeCustomOverworldSpriteController::is_modified)
            || self.assets.animation_options != self.baseline_animation_options
            || self.assets.submap_exanimations != self.baseline_submap_exanimations
            || self.overworld_music != self.baseline_overworld_music
            || self.gameplay_options != self.baseline_gameplay_options
    }
}

struct MainPathLinkForm {
    index: usize,
    source_x: String,
    source_y: String,
    source_submap: String,
    destination_x: String,
    destination_y: String,
    destination_submap: String,
    target_x: String,
    target_y: String,
    direction: OverworldPathDirection,
    one_way: bool,
    loaded: Option<usize>,
}

impl Default for MainPathLinkForm {
    fn default() -> Self {
        Self {
            index: 0,
            source_x: "0000".into(),
            source_y: "0000".into(),
            source_submap: "00".into(),
            destination_x: "0000".into(),
            destination_y: "0000".into(),
            destination_submap: "00".into(),
            target_x: "00".into(),
            target_y: "00".into(),
            direction: OverworldPathDirection::Up,
            one_way: false,
            loaded: None,
        }
    }
}

struct MainWarpLinkForm {
    index: usize,
    source_vertical: String,
    source_horizontal: String,
    destination_vertical: String,
    destination_horizontal: String,
    loaded: Option<usize>,
}

impl Default for MainWarpLinkForm {
    fn default() -> Self {
        Self {
            index: 0,
            source_vertical: "FFFF".into(),
            source_horizontal: "FFFF".into(),
            destination_vertical: "FFFF".into(),
            destination_horizontal: "FFFF".into(),
            loaded: None,
        }
    }
}

impl MainWarpLinkForm {
    fn set(&mut self, link: lm_overworld::OverworldWarpLink) {
        self.source_vertical = format!("{:04X}", link.source.packed_vertical);
        self.source_horizontal = format!("{:04X}", link.source.horizontal_tile);
        self.destination_vertical = format!("{:04X}", link.destination.packed_vertical);
        self.destination_horizontal = format!("{:04X}", link.destination.horizontal_tile);
        self.loaded = Some(self.index);
    }

    fn parse(&self) -> Result<lm_overworld::OverworldWarpLink, String> {
        Ok(lm_overworld::OverworldWarpLink {
            source: OverworldWarpEndpoint {
                packed_vertical: level_editor_forms::parse_hex_u16(
                    self.source_vertical.trim(),
                    "warp source vertical",
                )?,
                horizontal_tile: level_editor_forms::parse_hex_u16(
                    self.source_horizontal.trim(),
                    "warp source horizontal",
                )?,
            },
            destination: OverworldWarpEndpoint {
                packed_vertical: level_editor_forms::parse_hex_u16(
                    self.destination_vertical.trim(),
                    "warp destination vertical",
                )?,
                horizontal_tile: level_editor_forms::parse_hex_u16(
                    self.destination_horizontal.trim(),
                    "warp destination horizontal",
                )?,
            },
        })
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum OverworldAnimationRate {
    Fps7_5,
    #[default]
    Fps15,
    Fps30,
    Fps60,
}

impl OverworldAnimationRate {
    const ALL: [Self; 4] = [Self::Fps7_5, Self::Fps15, Self::Fps30, Self::Fps60];

    const fn interval_seconds(self) -> f64 {
        match self {
            Self::Fps7_5 => 0.120,
            Self::Fps15 => 0.060,
            Self::Fps30 => 0.030,
            Self::Fps60 => 0.015,
        }
    }

    const fn substeps_per_tick(self) -> usize {
        match self {
            Self::Fps7_5 => 8,
            Self::Fps15 => 4,
            Self::Fps30 => 2,
            Self::Fps60 => 1,
        }
    }

    const fn label_key(self) -> Key {
        match self {
            Self::Fps7_5 => Key::RomOverworldAnimationRate7_5,
            Self::Fps15 => Key::RomOverworldAnimationRate15,
            Self::Fps30 => Key::RomOverworldAnimationRate30,
            Self::Fps60 => Key::RomOverworldAnimationRate60,
        }
    }
}

#[derive(Default)]
pub(crate) struct RomOverworldEditor {
    workspace: Option<Workspace>,
    main_layer2_workspace: Option<MainLayer2Workspace>,
    pending_open: Option<PendingOpen>,
    panel: Panel,
    records: OverworldRecordPanels,
    palette: OverworldPalettePanel,
    animation: OverworldAnimationPanel,
    layer: usize,
    composed_map: usize,
    composed_main_camera_x: usize,
    composed_main_camera_y: usize,
    composed_main_overview: bool,
    composed_zoom: f32,
    x: usize,
    y: usize,
    tile: String,
    active_tile: String,
    level_node: String,
    level_meta_loaded: Option<(usize, usize, u16)>,
    level_event_number: String,
    level_name_text: String,
    level_message_slot: usize,
    level_message_text: String,
    loaded: Option<(u64, u64, usize, usize, usize)>,
    paint_tool: MapPaintTool,
    paint_anchor: Option<(usize, usize)>,
    brush_undo_captured: bool,
    hover_cell: Option<(usize, usize)>,
    tile_selection: Option<TileSelection>,
    tile_clipboard: Option<TileClipboard>,
    dragging_player_start: Option<usize>,
    selected_palette_color: usize,
    exgfx_form_submap: Option<usize>,
    exgfx_form_slots: [String; 6],
    layer3_form_submap: Option<usize>,
    layer3_custom_tilemap: bool,
    layer3_custom_graphics: bool,
    layer3_tilemap_file: String,
    layer3_tilemap_size: u8,
    layer3_tilemap_position: u8,
    layer3_gfx_slots: [String; 4],
    show_event_reveal_overlays: bool,
    preview_event_reveals_up_to: bool,
    selected_event_reveal: usize,
    event_reveal_source: String,
    event_reveal_loaded: Option<usize>,
    event_cell_loaded: Option<(usize, usize)>,
    event_cell_index: String,
    event_cell_aux: String,
    event_cell_high: String,
    selected_special_event: usize,
    special_event_source: String,
    special_event_direction: String,
    special_event_loaded: Option<usize>,
    main_exanim_slot: usize,
    main_exanim_slot_loaded: Option<(usize, usize)>,
    main_exanim_kind: String,
    main_exanim_trigger: String,
    main_exanim_dest: String,
    main_exanim_dest_flag: bool,
    main_exanim_frames: String,
    ghost_events_text: String,
    ghost_events_loaded: bool,
    special_world_palette: bool,
    silent_event_filter: Option<u8>,
    silent_event_new_event: u8,
    silent_event_new_layer2: bool,
    silent_event_new_source: String,
    silent_event_new_dest: String,
    l2_event_active_event: usize,
    l2_event_use_2x2: bool,
    l2_event_block_index: usize,
    l2_event_selected_cell: usize,
    l2_event_cell_word_text: String,
    l2_event_cell_loaded: Option<(u16, usize)>,
    l2_event_block_texture: Option<egui::TextureHandle>,
    l2_event_block_rendered_key: Option<(u64, u16, usize, bool)>,
    l2_event_selected_placement: Option<usize>,
    l2_event_dragging_placement: Option<(usize, bool, bool)>,
    layer3_border_cell_x: usize,
    layer3_border_cell_y: usize,
    palette_interp_anchor: Option<usize>,
    pending_subeditor: Option<OverworldSubeditor>,
    image_import: image_import::ImageImportForm,
    image_loader: DocumentLoader,
    completed_reveals: usize,
    rendered_key: Option<(u64, u64, usize)>,
    texture: Option<egui::TextureHandle>,
    raw_rendered_key: Option<(u64, u64, usize)>,
    raw_texture: Option<egui::TextureHandle>,
    hide_layer1: bool,
    hide_layer2: bool,
    hide_layer3_border: bool,
    show_event_tiles: bool,
    show_grid: bool,
    hide_routes: bool,
    hide_levels: bool,
    hide_starts: bool,
    hide_warps: bool,
    hide_sprites: bool,
    animation_graphics_texture: Option<egui::TextureHandle>,
    animation_preview_paused: bool,
    animation_preview_origin: Option<f64>,
    animation_preview_tick: usize,
    animation_preview_rate: OverworldAnimationRate,
    animation_preview_triggers: lm_graphics::ExAnimationTriggerPreviewState,
    animation_preview_events_passed: Vec<bool>,
    animation_preview_trigger_kind: usize,
    animation_preview_trigger_index: usize,
    animation_preview_event: usize,
    animation_option_map: usize,
    native_sprite: NativeSpriteForm,
    native_sprite_selection: BTreeSet<usize>,
    native_sprite_drag: Option<NativeSpriteDrag>,
    native_sprite_marquee: Option<NativeSpriteMarquee>,
    native_sprite_property_dialog: Option<NativeSpritePropertyDialog>,
    map16_page: usize,
    map16_rendered_key: Option<(u64, usize, usize)>,
    map16_texture: Option<egui::TextureHandle>,
    direct_tile_palette: usize,
    direct_tile_rendered_palette: Option<usize>,
    direct_tile_rendered_map: Option<usize>,
    direct_tile_texture: Option<egui::TextureHandle>,
    main_path: MainPathLinkForm,
    main_warp: MainWarpLinkForm,
    search_start: String,
    search_end: String,
    error: Option<String>,
    pending_close: Option<PendingClose>,
    loader: DocumentLoader,
    pending_load: Option<PendingLoad>,
    manifest_loader: crate::rom_ownership::RomOwnershipLoader,
    transfer_loader: DocumentLoader,
    transfer_persistence: crate::persistence_worker::PersistenceWorker,
    transfer_kind: Option<transfer::TransferKind>,
    editor_transition_prompt: Option<Command>,
    auto_confirm_editor_transition_save: bool,
    editor_transition_after_save: Option<PendingEditorTransitionSave>,
    authorized_editor_transition: Option<Command>,
    live_preview_requested: bool,
}

impl RomOverworldEditor {
    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_configure_overworld(
        &mut self,
        submap: usize,
        camera: (usize, usize),
        completed_reveals: usize,
        special_world: bool,
    ) {
        self.composed_map = submap.min(6);
        self.composed_main_camera_x = camera.0;
        self.composed_main_camera_y = camera.1;
        self.completed_reveals = completed_reveals;
        self.preview_event_reveals_up_to = completed_reveals > 0;
        self.selected_event_reveal = completed_reveals.saturating_sub(1);
        self.special_world_palette = special_world;
        self.rendered_key = None;
        self.raw_rendered_key = None;
        self.direct_tile_rendered_map = None;
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_set_layer_and_tool(&mut self, layer: usize, brush: bool) {
        self.layer = layer.min(1);
        self.paint_tool = if brush {
            MapPaintTool::Brush
        } else {
            MapPaintTool::Select
        };
        self.rendered_key = None;
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_paint_layer2_from_sample(
        &mut self,
        coords: &[(usize, usize)],
        sample: (usize, usize),
    ) {
        self.layer = 1;
        self.paint_tool = MapPaintTool::Brush;
        let Some(workspace) = self.main_layer2_workspace.as_mut() else {
            return;
        };
        let Ok(sample_tile) = workspace
            .controller
            .layer()
            .tile(sample.0, sample.1)
        else {
            return;
        };
        push_main_undo(workspace);
        let edits: Vec<lm_app::OverworldControllerEdit> = coords
            .iter()
            .map(|&(x, y)| lm_app::OverworldControllerEdit::SetLayerTile {
                layer: lm_app::OverworldLayerId::Layer2,
                x,
                y,
                tile: sample_tile,
            })
            .collect();
        let _ = workspace.controller.apply_edits(&edits);
        self.tile = format!("{sample_tile:04X}");
        self.active_tile = self.tile.clone();
        self.rendered_key = None;
        self.raw_rendered_key = None;
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_paint_layer1_tile(&mut self, x: usize, y: usize, tile: u16) {
        self.layer = 0;
        self.paint_tool = MapPaintTool::Brush;
        if let Some(workspace) = self.main_layer2_workspace.as_mut() {
            push_main_undo(workspace);
            let _ = workspace.layer1.set_tile(x, y, tile);
            workspace.layer1_revision = workspace.layer1_revision.wrapping_add(1);
            self.tile = format!("{tile:04X}");
            self.active_tile = self.tile.clone();
            self.rendered_key = None;
            self.raw_rendered_key = None;
        }
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_undo(&mut self) {
        self.undo_main_overworld();
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_redo(&mut self) {
        self.redo_main_overworld();
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_apply_custom_theme(&mut self, preset_index: usize) {
        let map = self.composed_map.min(6);
        let special_world = self.special_world_palette;
        let preset = image_import::OverworldThemePreset::ALL
            [preset_index.min(image_import::OverworldThemePreset::ALL.len() - 1)];
        if let Some(workspace) = self.main_layer2_workspace.as_mut() {
            push_main_undo(workspace);
            if workspace.custom_palettes.is_none() {
                workspace.custom_palettes = Some(seed_custom_overworld_palettes(workspace));
            }
            let current = active_main_palette(workspace, map, special_world);
            let themed = preset.apply(&current);
            set_active_main_palette(workspace, map, special_world, themed);
            workspace.palette_revision = workspace.palette_revision.wrapping_add(1);
            self.rendered_key = None;
            self.raw_rendered_key = None;
            self.map16_rendered_key = None;
            self.direct_tile_rendered_map = None;
        }
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_prepare_commit(&mut self) -> Result<Option<Command>, String> {
        self.prepare_main_layer2_commit().map(Some)
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_close(&mut self) {
        self.main_layer2_workspace = None;
        self.workspace = None;
        self.pending_close = None;
    }

    pub(crate) fn take_live_preview_request(&mut self) -> bool {
        std::mem::take(&mut self.live_preview_requested)
    }

    pub(crate) fn take_subeditor_request(&mut self) -> Option<OverworldSubeditor> {
        self.pending_subeditor.take()
    }

    pub(crate) fn staged_main_terrain_and_paths(
        &self,
        app: &AppState,
    ) -> Result<
        (
            Option<lm_project::RomMutation>,
            Option<&lm_overworld::OverworldPathLinkTable>,
        ),
        String,
    > {
        let workspace = self
            .main_layer2_workspace
            .as_ref()
            .ok_or("playable main-overworld workspace is closed")?;
        if workspace.controller.revision() != app.project_revision() {
            return Err("stale playable main-overworld workspace cannot be recovered".into());
        }
        let terrain = if workspace.has_non_path_changes() {
            Some(overworld_mutation_from_command(
                app,
                self.prepare_main_layer2_commit()?,
            )?)
        } else {
            None
        };
        let paths = (workspace.paths != workspace.original_paths).then_some(&workspace.paths);
        Ok((terrain, paths))
    }

    pub(crate) fn staged_recovery_generation(&self, app: &AppState) -> Option<u64> {
        if let Some(workspace) = self.workspace.as_ref()
            && (workspace.controller.is_modified()
                || workspace.native_sprites.is_modified()
                || workspace.assets.animation_options != workspace.baseline_animation_options)
        {
            let (features, lightning) = overworld_editor_render::encode_overworld_animation_options(
                workspace.assets.animation_options,
                workspace.assets.animation_lightning_unused_low_bit,
            );
            let option_generation = features
                .into_iter()
                .fold(u64::from(lightning), |value, byte| {
                    value.rotate_left(7) ^ u64::from(byte)
                });
            return Some(
                app.project_revision().wrapping_mul(0x8ebc_6af0_9c88_c6e3)
                    ^ workspace.controller.revision().rotate_left(13)
                    ^ workspace.native_sprites.revision().rotate_left(37)
                    ^ option_generation
                    ^ 0x4f56_4552_574f_524c,
            );
        }
        let workspace = self.main_layer2_workspace.as_ref()?;
        (workspace.has_non_path_changes() || workspace.paths != workspace.original_paths).then(
            || {
                app.project_revision().wrapping_mul(0x5899_65cc_7537_4cc3)
                    ^ workspace.controller.revision().rotate_left(19)
                    ^ workspace.controller.edit_revision().rotate_left(7)
                    ^ workspace.layer1_revision.rotate_left(29)
                    ^ workspace.paths_revision.rotate_left(43)
                    ^ workspace.layer1_map16_revision.rotate_left(11)
                    ^ workspace.player_starts_revision.rotate_left(53)
                    ^ workspace.warps_revision.rotate_left(31)
                    ^ workspace.event_numbers_revision.rotate_left(13)
                    ^ workspace.level_names_revision.rotate_left(5)
                    ^ workspace.event_tilemaps_revision.rotate_left(39)
                    ^ workspace.special_events_revision.rotate_left(57)
                    ^ workspace.messages_revision.rotate_left(61)
                    ^ workspace.palette_revision.rotate_left(37)
                    ^ workspace.gfx_revision.rotate_left(59)
                    ^ workspace.overworld_settings_revision.rotate_left(17)
                    ^ workspace.event_reveals_revision.rotate_left(47)
                    ^ workspace.native_sprites_revision.rotate_left(23)
                    ^ workspace.animation_options_revision.rotate_left(9)
                    ^ workspace.submap_exanimations_revision.rotate_left(27)
                    ^ workspace.overworld_music_revision.rotate_left(35)
                    ^ workspace.gameplay_options_revision.rotate_left(49)
                    ^ workspace.silent_events_revision.rotate_left(15)
                    ^ workspace.layer2_event_tiles_revision.rotate_left(3)
                    ^ workspace.layer2_event_groups_revision.rotate_left(45)
                    ^ 0x4f57_4c32_0000_0000
            },
        )
    }

    pub(crate) fn staged_recovery_snapshot(
        &self,
        app: &AppState,
    ) -> Result<Option<lm_app::RecoverySnapshot>, String> {
        if let Some(workspace) = self.workspace.as_ref() {
            let command = self.prepare_commit()?;
            return recovery_snapshot_from_overworld_command(app, command, Some(workspace.slot));
        }
        let workspace = self
            .main_layer2_workspace
            .as_ref()
            .ok_or("overworld workspace is closed")?;
        let terrain_mutation = if workspace.has_non_path_changes() {
            let command = self.prepare_main_layer2_commit()?;
            Some(overworld_mutation_from_command(app, command)?)
        } else {
            None
        };
        if workspace.paths != workspace.original_paths {
            return app
                .recovery_snapshot_with_overworld_path_links(
                    terrain_mutation.as_ref(),
                    &workspace.paths,
                    None,
                )
                .map_err(|error| error.to_string());
        }
        let mutation = terrain_mutation.ok_or("overworld workspace has no staged changes")?;
        app.recovery_snapshot_with_mutation(&mutation, None)
            .map_err(|error| error.to_string())
    }

    pub(crate) fn request_save_prompt_transition(&mut self, command: Command) -> bool {
        if self.authorized_editor_transition.as_ref() == Some(&command) {
            self.authorized_editor_transition = None;
            return false;
        }
        if !self.has_staged_changes() {
            return false;
        }
        self.editor_transition_prompt = Some(command);
        true
    }

    pub(crate) fn has_staged_recovery_edits(&self) -> bool {
        self.has_staged_changes()
    }

    pub(crate) fn auto_confirm_pending_transition_save(&mut self) {
        self.auto_confirm_editor_transition_save = true;
    }

    pub(super) fn has_staged_changes(&self) -> bool {
        self.workspace.as_ref().is_some_and(|workspace| {
            workspace.controller.is_modified()
                || workspace.native_sprites.is_modified()
                || workspace.assets.animation_options != workspace.baseline_animation_options
        }) || self
            .main_layer2_workspace
            .as_ref()
            .is_some_and(|workspace| {
                workspace.has_non_path_changes() || workspace.paths != workspace.original_paths
            })
    }

    fn prepare_transition_commits(&self) -> Result<Vec<Command>, String> {
        if self.workspace.is_some() {
            return self.prepare_commit().map(|command| vec![command]);
        }
        let workspace = self
            .main_layer2_workspace
            .as_ref()
            .ok_or("overworld workspace is closed")?;
        let terrain = workspace.has_non_path_changes();
        let paths = workspace.paths != workspace.original_paths;
        match (terrain, paths) {
            (true, false) => self
                .prepare_main_layer2_commit()
                .map(|command| vec![command]),
            (false, true) => Ok(vec![Command::ReplaceNativeOverworldPathLinks {
                rev: workspace.controller.revision(),
                table: Box::new(workspace.paths.clone()),
            }]),
            (true, true) => self
                .prepare_main_layer2_commit()
                .map(|command| vec![command]),
            (false, false) => Err("the overworld has no staged changes".into()),
        }
    }

    fn take_editor_transition_after_save(&mut self, revision: u64) -> Option<Command> {
        let pending = self.editor_transition_after_save.as_mut()?;
        if let Some(command) = pending.intermediate_command.take() {
            if revision.checked_add(1) == Some(pending.final_revision) {
                return Some(command);
            }
            self.editor_transition_after_save = None;
            return None;
        }
        if revision == pending.final_revision {
            let command = pending.transition.clone();
            self.editor_transition_after_save = None;
            self.authorized_editor_transition = Some(command.clone());
            return Some(command);
        }
        if revision > pending.final_revision {
            self.editor_transition_after_save = None;
        }
        None
    }

    fn show_editor_transition_confirmation(
        &mut self,
        context: &egui::Context,
        revision: u64,
        catalog: Option<&LocalizationCatalog>,
    ) -> Option<Command> {
        self.editor_transition_prompt.as_ref()?;
        if std::mem::take(&mut self.auto_confirm_editor_transition_save) {
            return self.resolve_editor_transition_choice(Some(0), revision);
        }
        let mut choice = None;
        egui::Window::new(ow_text(catalog, Key::RomOverworldSaveTransitionTitle))
            .collapsible(false)
            .resizable(false)
            .show(context, |ui| {
                ui.label(ow_text(catalog, Key::RomOverworldSaveTransitionNotice));
                ui.horizontal(|ui| {
                    if ui.button(ow_text(catalog, Key::RomOverworldSave)).clicked() {
                        choice = Some(0_u8);
                    }
                    if ui
                        .button(ow_text(catalog, Key::RomOverworldDiscard))
                        .clicked()
                    {
                        choice = Some(1);
                    }
                    if ui
                        .button(ow_text(catalog, Key::RomOverworldCancel))
                        .clicked()
                    {
                        choice = Some(2);
                    }
                });
            });
        self.resolve_editor_transition_choice(choice, revision)
    }

    fn resolve_editor_transition_choice(
        &mut self,
        choice: Option<u8>,
        revision: u64,
    ) -> Option<Command> {
        let transition = self.editor_transition_prompt.clone()?;
        match choice {
            Some(0) => match self.prepare_transition_commits() {
                Ok(mut commands) => {
                    let Some(expected) = revision.checked_add(commands.len() as u64) else {
                        self.error = Some("project revision overflow".into());
                        return None;
                    };
                    let command = commands.remove(0);
                    self.editor_transition_prompt = None;
                    self.editor_transition_after_save = Some(PendingEditorTransitionSave {
                        transition,
                        final_revision: expected,
                        intermediate_command: commands.pop(),
                    });
                    Some(command)
                }
                Err(error) => {
                    self.error = Some(error);
                    None
                }
            },
            Some(1) => {
                self.editor_transition_prompt = None;
                self.clear();
                self.authorized_editor_transition = Some(transition.clone());
                Some(transition)
            }
            Some(2) => {
                self.editor_transition_prompt = None;
                None
            }
            _ => None,
        }
    }

    fn main_layer2_contents(
        &mut self,
        ui: &mut egui::Ui,
        revision: u64,
        catalog: Option<&LocalizationCatalog>,
    ) -> Option<Command> {
        let workspace = self.main_layer2_workspace.as_ref()?;
        let stale = workspace.controller.revision() != revision;
        let shape = CompleteOverworldShape {
            width: lm_profile::SMW_US_V1_MAIN_OVERWORLD_LAYER2_WIDTH,
            height: lm_profile::SMW_US_V1_MAIN_OVERWORLD_LAYER2_HEIGHT,
            event_reveals: 0,
            endpoints: 0,
            messages: 0,
            sprites: 0,
            sprite_record_len: 0,
            palette_colors: workspace.palette.colors.len(),
        };
        if stale {
            ui.colored_label(
                egui::Color32::YELLOW,
                ow_text(catalog, Key::RomOverworldStaleNotice),
            );
        }
        let paths_modified = self
            .main_layer2_workspace
            .as_ref()
            .is_some_and(|workspace| workspace.paths != workspace.original_paths);
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.layer, 0, "Layer 1 structures / paths (16×16)");
            ui.selectable_value(&mut self.layer, 1, "Layer 2 terrain (8×8)");
            ui.separator();
            let (can_undo, can_redo) =
                self.main_layer2_workspace
                    .as_ref()
                    .map_or((false, false), |workspace| {
                        (
                            !workspace.undo_stack.is_empty(),
                            !workspace.redo_stack.is_empty(),
                        )
                    });
            if ui
                .add_enabled(can_undo && !stale, egui::Button::new("Undo"))
                .on_hover_text("Undo last overworld edit (Ctrl/Cmd+Z)")
                .clicked()
            {
                self.undo_main_overworld();
            }
            if ui
                .add_enabled(can_redo && !stale, egui::Button::new("Redo"))
                .on_hover_text("Redo overworld edit (Ctrl/Cmd+Shift+Z)")
                .clicked()
            {
                self.redo_main_overworld();
            }
        });
        let modified = self
            .main_layer2_workspace
            .as_ref()
            .is_some_and(MainLayer2Workspace::has_non_path_changes);
        let mut path_command = None;
        let wide = ui.available_width() >= 900.0;
        if wide {
            let picker_width = 300.0_f32.min((ui.available_width() * 0.34).max(250.0));
            let canvas_width = (ui.available_width() - picker_width - 12.0).max(320.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(canvas_width, ui.available_height().max(420.0)),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        self.composed_world_canvas(ui, stale, catalog);
                    },
                );
                ui.separator();
                ui.allocate_ui_with_layout(
                    egui::vec2(picker_width, ui.available_height().max(420.0)),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        self.main_layer2_tile_controls(ui, shape, stale, catalog);
                        if self.layer == 0 {
                            ui.separator();
                            self.main_level_node_controls(ui, stale);
                            self.main_layer1_map16_definition_editor(ui, stale);
                        }
                        self.main_submap_palette_editor(ui, stale);
                        self.main_submap_exgfx_bypass_controls(ui, stale);
                        self.main_submap_layer3_controls(ui, stale);
                        self.main_image_import_controls(ui, stale);
                        self.main_event_reveal_controls(ui, stale);
                        self.main_special_event_controls(ui, stale);
                        self.main_layer2_event_tiles_controls(ui, stale);
                        self.main_silent_events_controls(ui, stale);
                        self.main_native_sprite_controls(ui, stale);
                        self.main_warp_link_controls(ui, stale);
                        self.main_player_start_controls(ui, stale);
                        if let Some(cmd) = self.main_animation_option_controls(ui, stale, catalog) {
                            path_command = Some(cmd);
                        }
                        self.main_submap_exanimation_controls(ui, stale);
                        self.main_overworld_music_controls(ui, stale);
                        self.main_overworld_gameplay_options_controls(ui, stale);
                    },
                );
            });
        } else {
            self.composed_world_canvas(ui, stale, catalog);
            self.main_layer2_tile_controls(ui, shape, stale, catalog);
            if self.layer == 0 {
                self.main_level_node_controls(ui, stale);
                self.main_layer1_map16_definition_editor(ui, stale);
            }
            self.main_submap_palette_editor(ui, stale);
            self.main_submap_exgfx_bypass_controls(ui, stale);
            self.main_submap_layer3_controls(ui, stale);
            self.main_image_import_controls(ui, stale);
            self.main_event_reveal_controls(ui, stale);
            self.main_special_event_controls(ui, stale);
            self.main_layer2_event_tiles_controls(ui, stale);
            self.main_silent_events_controls(ui, stale);
            self.main_native_sprite_controls(ui, stale);
            self.main_warp_link_controls(ui, stale);
            self.main_player_start_controls(ui, stale);
            if let Some(cmd) = self.main_animation_option_controls(ui, stale, catalog) {
                path_command = Some(cmd);
            }
            self.main_submap_exanimation_controls(ui, stale);
            self.main_overworld_music_controls(ui, stale);
            self.main_overworld_gameplay_options_controls(ui, stale);
        }
        self.main_subeditor_launcher(ui);
        if let Some(command) = self.main_path_link_controls(ui, stale, modified, catalog) {
            path_command = Some(command);
        }
        egui::CollapsingHeader::new("Advanced: raw 128×64 Layer 2 storage plane")
            .default_open(false)
            .show(ui, |ui| {
                self.refresh_raw_layer2_texture(ui.ctx());
                self.world_canvas(ui, shape, stale, catalog)
            });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(ow_text(catalog, Key::RomOverworldAllocation));
            ui.add(
                egui::TextEdit::singleline(&mut self.search_start)
                    .desired_width(84.0)
                    .hint_text("80000"),
            );
            ui.label(ow_text(catalog, Key::RomOverworldRangeSeparator));
            ui.add(
                egui::TextEdit::singleline(&mut self.search_end)
                    .desired_width(84.0)
                    .hint_text("100000"),
            );
            let commit_button = ui
                .add_enabled(
                    (modified || paths_modified) && !stale,
                    egui::Button::new(ow_text(catalog, Key::RomOverworldCommitPlayable)),
                )
                .on_hover_text(ow_text(catalog, Key::RomOverworldPlayableMapNotice));
            if commit_button.clicked() {
                match self.prepare_main_layer2_commit() {
                    Ok(command) => path_command = Some(command),
                    Err(error) => self.error = Some(error),
                }
            }
            let status_key = if modified || paths_modified {
                Key::RomOverworldPlayableStaged
            } else {
                Key::RomOverworldPlayableUnmodified
            };
            ui.label(ow_text(catalog, status_key));
            if paths_modified && modified {
                ui.small("Terrain and routes will commit together.");
            }
        });
        let _ = Key::RomOverworldRouteBlocksTerrain;
        path_command
    }

    fn main_level_node_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
        let selected_tile = self
            .main_layer2_workspace
            .as_ref()
            .and_then(|w| w.layer1.tile(self.x, self.y).ok());
        let selected_level = selected_tile.and_then(vanilla_overworld_level_for_tile);
        let selected_slot = selected_tile.and_then(|tile| {
            (0x56..=0x86)
                .contains(&tile)
                .then(|| usize::from(tile - 0x56))
        });
        let meta_key = selected_tile.map(|t| (self.x, self.y, t));
        if self.level_meta_loaded != meta_key {
            self.level_meta_loaded = meta_key;
            if let Some(level) = selected_level {
                self.level_node = format!("{level:03X}");
            }
            if let Some(slot) = selected_slot
                && let Some(workspace) = self.main_layer2_workspace.as_ref()
            {
                if let Some(events) = workspace.event_numbers.as_ref()
                    && let Ok(slot_u8) = u8::try_from(slot)
                {
                    self.level_event_number = format!("{:02X}", events.get(slot_u8));
                }
                if let Some(names) = workspace.level_names.as_ref()
                    && let Some(entry) =
                        names.names.iter().find(|n| Some(n.level) == selected_level)
                {
                    self.level_name_text = decode_smw_level_name(&entry.tiles);
                } else {
                    self.level_name_text.clear();
                }
                if let Some(messages) = workspace.messages.as_ref()
                    && let Some(msg) = messages.get(slot * 2 + self.level_message_slot.min(1))
                {
                    self.level_message_text = decode_smw_message_text(&msg.0);
                } else {
                    self.level_message_text.clear();
                }
            }
        }
        let header = match selected_level {
            Some(level) => format!("Level tile ${level:03X} (node, event & name)"),
            None => "Level tile settings (node, event & name)".to_owned(),
        };
        egui::CollapsingHeader::new(header)
            .id_salt("main-ow-level-node-controls")
            .default_open(false)
            .show(ui, |ui| {
                ui.small(
                    "Select a 16×16 Layer 1 cell to assign a level node, passed event number, or level name.",
                );
                ui.horizontal_wrapped(|ui| {
                    ui.label("Level (hex)");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.level_node)
                            .desired_width(64.0)
                            .hint_text("105"),
                    );
                    if ui
                        .add_enabled(!stale, egui::Button::new("Apply node"))
                        .clicked()
                    {
                        match parse_vanilla_overworld_level_tile(&self.level_node) {
                            Ok(tile) => {
                                self.tile = format!("{tile:04X}");
                                self.apply(OverworldControllerEdit::SetLayerTile {
                                    layer: OverworldLayerId::Layer1,
                                    x: self.x,
                                    y: self.y,
                                    tile,
                                });
                                self.level_meta_loaded = None;
                            }
                            Err(error) => self.error = Some(error),
                        }
                    }
                });
                if let (Some(level), Some(slot)) = (selected_level, selected_slot) {
                    if let Ok(slot_u8) = u8::try_from(slot)
                        && self
                            .main_layer2_workspace
                            .as_ref()
                            .is_some_and(|w| w.event_numbers.is_some())
                    {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Event # (hex)");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.level_event_number)
                                    .desired_width(48.0)
                                    .hint_text("00"),
                            );
                            if ui
                                .add_enabled(!stale, egui::Button::new("Apply event"))
                                .clicked()
                            {
                                match level_editor_forms::parse_hex_u8(
                                    self.level_event_number.trim(),
                                    "passed event number",
                                ) {
                                    Ok(value) => {
                                        if let Some(workspace) = self.main_layer2_workspace.as_mut()
                                            && workspace
                                                .event_numbers
                                                .as_ref()
                                                .is_some_and(|m| m.get(slot_u8) != value)
                                        {
                                            push_main_undo(workspace);
                                            workspace
                                                .event_numbers
                                                .as_mut()
                                                .expect("checked")
                                                .set(slot_u8, value);
                                            workspace.event_numbers_revision =
                                                workspace.event_numbers_revision.wrapping_add(1);
                                        }
                                    }
                                    Err(error) => self.error = Some(error),
                                }
                            }
                        });
                    }
                    if self
                        .main_layer2_workspace
                        .as_ref()
                        .and_then(|w| w.level_names.as_ref())
                        .is_some_and(|names| names.names.iter().any(|n| n.level == level))
                    {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Name");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.level_name_text)
                                    .desired_width(148.0)
                                    .char_limit(lm_overworld::OverworldLevelName::TILE_COUNT),
                            );
                            if ui
                                .add_enabled(!stale, egui::Button::new("Apply name"))
                                .clicked()
                            {
                                let encoded = encode_smw_level_name(&self.level_name_text);
                                if let Some(workspace) = self.main_layer2_workspace.as_mut()
                                    && let Some(idx) = workspace
                                        .level_names
                                        .as_ref()
                                        .and_then(|t| t.names.iter().position(|n| n.level == level))
                                    && workspace.level_names.as_ref().expect("checked").names[idx]
                                        .tiles
                                        != encoded
                                {
                                    push_main_undo(workspace);
                                    workspace.level_names.as_mut().expect("checked").names[idx]
                                        .tiles = encoded;
                                    workspace.level_names_revision =
                                        workspace.level_names_revision.wrapping_add(1);
                                    self.level_name_text = decode_smw_level_name(&encoded);
                                }
                            }
                        });
                    }
                    let msg_idx = slot * 2 + self.level_message_slot.min(1);
                    if self
                        .main_layer2_workspace
                        .as_ref()
                        .and_then(|w| w.messages.as_ref())
                        .is_some_and(|msgs| msg_idx < msgs.len())
                    {
                        ui.separator();
                        let prev_slot = self.level_message_slot;
                        ui.horizontal(|ui| {
                            ui.small("Message:");
                            ui.selectable_value(&mut self.level_message_slot, 0, "Msg 1");
                            ui.selectable_value(&mut self.level_message_slot, 1, "Msg 2");
                        });
                        if self.level_message_slot != prev_slot
                            && let Some(msg) = self
                                .main_layer2_workspace
                                .as_ref()
                                .and_then(|w| w.messages.as_ref())
                                .and_then(|msgs| msgs.get(slot * 2 + self.level_message_slot.min(1)))
                        {
                            self.level_message_text = decode_smw_message_text(&msg.0);
                        }
                        ui.add_enabled(
                            !stale,
                            egui::TextEdit::multiline(&mut self.level_message_text)
                                .desired_rows(4)
                                .desired_width(240.0)
                                .font(egui::TextStyle::Monospace),
                        );
                        if ui
                            .add_enabled(!stale, egui::Button::new("Apply message"))
                            .clicked()
                        {
                            let encoded = encode_smw_message_text(&self.level_message_text);
                            let idx = slot * 2 + self.level_message_slot.min(1);
                            if let Some(workspace) = self.main_layer2_workspace.as_mut()
                                && workspace
                                    .messages
                                    .as_ref()
                                    .and_then(|m| m.get(idx))
                                    .is_some_and(|m| m.0 != encoded)
                            {
                                push_main_undo(workspace);
                                workspace.messages.as_mut().expect("checked")[idx].0 = encoded;
                                workspace.messages_revision =
                                    workspace.messages_revision.wrapping_add(1);
                                self.level_message_text = decode_smw_message_text(&encoded);
                            }
                        }
                    }
                } else {
                    ui.small("Vanilla level nodes support 000–024 and 101–10C.");
                }
            });
    }

    fn main_path_link_controls(
        &mut self,
        ui: &mut egui::Ui,
        stale: bool,
        terrain_modified: bool,
        catalog: Option<&LocalizationCatalog>,
    ) -> Option<Command> {
        let path_count = self
            .main_layer2_workspace
            .as_ref()
            .map_or(0, |workspace| workspace.paths.links.len());
        let paths_modified = self
            .main_layer2_workspace
            .as_ref()
            .is_some_and(|workspace| workspace.paths != workspace.original_paths);
        let mut command = None;
        egui::CollapsingHeader::new(ow_text(catalog, Key::RomOverworldRouteTitle))
            .default_open(false)
            .show(ui, |ui| {
                ui.label(ow_text(catalog, Key::RomOverworldRouteNotice));
                ui.small(ow_text(catalog, Key::RomOverworldRouteCanvasNotice));
                if terrain_modified {
                    ui.small(ow_text(catalog, Key::RomOverworldTerrainBlocksRoute));
                }
                if path_count == 0 {
                    ui.label(ow_text(catalog, Key::RomOverworldRouteUnavailable));
                } else {
                    let previous = self.main_path.index;
                    ui.add(
                        egui::Slider::new(&mut self.main_path.index, 0..=path_count - 1)
                            .text(ow_text(catalog, Key::RomOverworldRouteLink)),
                    );
                    if self.main_path.index != previous {
                        self.load_main_path_link();
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    ui.strong("Source");
                    compact_path_field(
                        ui,
                        &ow_text(catalog, Key::RomOverworldRouteSourceX),
                        &mut self.main_path.source_x,
                    );
                    compact_path_field(
                        ui,
                        &ow_text(catalog, Key::RomOverworldRouteSourceY),
                        &mut self.main_path.source_y,
                    );
                    compact_path_field(
                        ui,
                        &ow_text(catalog, Key::RomOverworldRouteSourceSubmap),
                        &mut self.main_path.source_submap,
                    );
                    ui.separator();
                    ui.strong("Destination");
                    compact_path_field(
                        ui,
                        &ow_text(catalog, Key::RomOverworldRouteDestinationX),
                        &mut self.main_path.destination_x,
                    );
                    compact_path_field(
                        ui,
                        &ow_text(catalog, Key::RomOverworldRouteDestinationY),
                        &mut self.main_path.destination_y,
                    );
                    compact_path_field(
                        ui,
                        &ow_text(catalog, Key::RomOverworldRouteDestinationSubmap),
                        &mut self.main_path.destination_submap,
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    ui.strong("Engine target");
                    compact_path_field(
                        ui,
                        &ow_text(catalog, Key::RomOverworldRouteTargetX),
                        &mut self.main_path.target_x,
                    );
                    compact_path_field(
                        ui,
                        &ow_text(catalog, Key::RomOverworldRouteTargetY),
                        &mut self.main_path.target_y,
                    );
                });
                let previous_direction = self.main_path.direction;
                ui.horizontal(|ui| {
                    ui.label(ow_text(catalog, Key::RomOverworldRouteDirection));
                    egui::ComboBox::from_id_salt("playable-overworld-path-direction")
                        .selected_text(match self.main_path.direction {
                            OverworldPathDirection::Up => {
                                ow_text(catalog, Key::PathEditorDirectionUp)
                            }
                            OverworldPathDirection::Down => {
                                ow_text(catalog, Key::PathEditorDirectionDown)
                            }
                            OverworldPathDirection::Left => {
                                ow_text(catalog, Key::PathEditorDirectionLeft)
                            }
                            OverworldPathDirection::Right => {
                                ow_text(catalog, Key::PathEditorDirectionRight)
                            }
                        })
                        .show_ui(ui, |ui| {
                            for (direction, label) in [
                                (OverworldPathDirection::Up, Key::PathEditorDirectionUp),
                                (OverworldPathDirection::Down, Key::PathEditorDirectionDown),
                                (OverworldPathDirection::Left, Key::PathEditorDirectionLeft),
                                (OverworldPathDirection::Right, Key::PathEditorDirectionRight),
                            ] {
                                ui.selectable_value(
                                    &mut self.main_path.direction,
                                    direction,
                                    ow_text(catalog, label),
                                );
                            }
                        });
                    ui.checkbox(
                        &mut self.main_path.one_way,
                        ow_text(catalog, Key::RomOverworldRouteOneWay),
                    );
                });
                if self.main_path.direction != previous_direction
                    && let Err(error) = self.main_path.reorient_from(previous_direction)
                {
                    self.main_path.direction = previous_direction;
                    self.error = Some(error);
                }
                ui.small(ow_text(catalog, Key::RomOverworldRouteOrderNotice));
                ui.horizontal(|ui| {
                    if ui
                        .button(ow_text(catalog, Key::RomOverworldRouteReload))
                        .clicked()
                    {
                        self.load_main_path_link();
                    }
                    if ui
                        .add_enabled(
                            !stale && path_count != 0,
                            egui::Button::new(ow_text(catalog, Key::RomOverworldRouteApply)),
                        )
                        .clicked()
                        && let Err(error) = self.apply_main_path_link()
                    {
                        self.error = Some(error);
                    }
                    if ui
                        .add_enabled(
                            !stale && path_count < OverworldPathLinkTable::MAX_LINKS,
                            egui::Button::new(ow_text(catalog, Key::RomOverworldRouteAdd)),
                        )
                        .clicked()
                        && let Err(error) = self.add_main_path_link()
                    {
                        self.error = Some(error);
                    }
                    if ui
                        .add_enabled(
                            !stale && path_count != 0,
                            egui::Button::new(ow_text(catalog, Key::RomOverworldRouteRemove)),
                        )
                        .clicked()
                        && let Err(error) = self.remove_main_path_link()
                    {
                        self.error = Some(error);
                    }
                    if ui
                        .add_enabled(
                            paths_modified && !stale && !terrain_modified,
                            egui::Button::new(ow_text(catalog, Key::RomOverworldRouteCommit)),
                        )
                        .clicked()
                        && let Some(workspace) = self.main_layer2_workspace.as_ref()
                    {
                        command = Some(Command::ReplaceNativeOverworldPathLinks {
                            rev: workspace.controller.revision(),
                            table: Box::new(workspace.paths.clone()),
                        });
                    }
                });
                if paths_modified {
                    ui.small(ow_text(catalog, Key::RomOverworldRouteStaged));
                }
            });
        command
    }

    fn load_main_path_link(&mut self) {
        let Some(link) = self
            .main_layer2_workspace
            .as_ref()
            .and_then(|workspace| workspace.paths.links.get(self.main_path.index))
            .copied()
        else {
            self.main_path.loaded = None;
            return;
        };
        self.main_path.set(link);
    }

    fn apply_main_path_link(&mut self) -> Result<(), String> {
        if self.main_path.loaded != Some(self.main_path.index) {
            return Err("reload the selected route link before applying it".into());
        }
        let link = self.main_path.parse()?;
        {
            let workspace = self
                .main_layer2_workspace
                .as_ref()
                .ok_or("playable overworld workspace is closed")?;
            if workspace.paths.links.get(self.main_path.index) == Some(&link) {
                return Ok(());
            }
        }
        let workspace = self
            .main_layer2_workspace
            .as_mut()
            .ok_or("playable overworld workspace is closed")?;
        let mut staged = workspace.paths.clone();
        staged.links[self.main_path.index] = link;
        staged.encode_planes().map_err(|error| error.to_string())?;
        push_main_undo(workspace);
        workspace.paths = staged;
        workspace.paths_revision = workspace.paths_revision.wrapping_add(1);
        Ok(())
    }

    fn add_main_path_link(&mut self) -> Result<(), String> {
        let link = self.main_path.parse()?;
        let workspace = self
            .main_layer2_workspace
            .as_mut()
            .ok_or("playable overworld workspace is closed")?;
        let mut staged = workspace.paths.clone();
        let index = append_path_link(&mut staged, link)?;
        push_main_undo(workspace);
        workspace.paths = staged;
        workspace.paths_revision = workspace.paths_revision.wrapping_add(1);
        self.main_path.index = index;
        self.load_main_path_link();
        Ok(())
    }

    fn remove_main_path_link(&mut self) -> Result<(), String> {
        let workspace = self
            .main_layer2_workspace
            .as_mut()
            .ok_or("playable overworld workspace is closed")?;
        let mut staged = workspace.paths.clone();
        let next = remove_path_link(&mut staged, self.main_path.index)?;
        push_main_undo(workspace);
        workspace.paths = staged;
        workspace.paths_revision = workspace.paths_revision.wrapping_add(1);
        self.main_path.index = next.unwrap_or(0);
        if next.is_some() {
            self.load_main_path_link();
        } else {
            self.main_path.loaded = None;
        }
        Ok(())
    }

    fn main_layer2_tile_controls(
        &mut self,
        ui: &mut egui::Ui,
        shape: CompleteOverworldShape,
        stale: bool,
        catalog: Option<&LocalizationCatalog>,
    ) {
        let old_selection = (self.x, self.y);
        let (max_x, max_y, label) = if self.layer == 0 {
            let (w, h) = self
                .main_layer2_workspace
                .as_ref()
                .map_or((64, 32), |workspace| {
                    (workspace.layer1.width, workspace.layer1.height)
                });
            (
                w.saturating_sub(1),
                h.saturating_sub(1),
                "Layer 1 tilemap (16×16, 00–FF)".to_owned(),
            )
        } else {
            (
                shape.width.saturating_sub(1),
                shape.height.saturating_sub(1),
                ow_text(catalog, Key::RomOverworldLayer2Tilemap),
            )
        };
        ui.label(label);
        ui.add(egui::Slider::new(&mut self.x, 0..=max_x).text("X"));
        ui.add(egui::Slider::new(&mut self.y, 0..=max_y).text("Y"));
        if old_selection != (self.x, self.y) {
            self.paint_anchor = None;
            self.loaded = None;
            self.load_main_layer2_tile();
        }
        ui.horizontal(|ui| {
            ui.label(ow_text(catalog, Key::RomOverworldTileWord));
            if ui
                .add(
                    egui::TextEdit::singleline(&mut self.tile)
                        .desired_width(72.0)
                        .hint_text("0000"),
                )
                .changed()
            {
                self.active_tile = self.tile.clone();
            }
            if ui
                .add_enabled(
                    !stale,
                    egui::Button::new(ow_text(catalog, Key::RomOverworldApplyLayerTile)),
                )
                .clicked()
            {
                match level_editor_forms::parse_hex_u16(&self.tile, "overworld tile") {
                    Ok(tile) => self.apply(OverworldControllerEdit::SetLayerTile {
                        layer: self.layer_id(),
                        x: self.x,
                        y: self.y,
                        tile,
                    }),
                    Err(error) => self.error = Some(error),
                }
            }
        });
        if self.layer == 0 {
            self.map16_picker(ui, catalog);
            ui.small("Tip: $00 = transparent, $56–$86 = level tiles, $97–$BB = event tiles.");
        } else {
            let word = level_editor_forms::parse_hex_u16(
                if self.active_tile.is_empty() {
                    &self.tile
                } else {
                    &self.active_tile
                },
                "SNES tilemap word",
            )
            .unwrap_or(0);
            let mut priority = (word & 0x2000) != 0;
            let mut x_flip = (word & 0x4000) != 0;
            let mut y_flip = (word & 0x8000) != 0;
            let mut flags_changed = false;
            ui.horizontal(|ui| {
                flags_changed |= ui.checkbox(&mut x_flip, "Flip X").changed();
                flags_changed |= ui.checkbox(&mut y_flip, "Flip Y").changed();
                flags_changed |= ui.checkbox(&mut priority, "Priority").changed();
            });
            if flags_changed {
                let updated = (word & 0x1fff)
                    | if priority { 0x2000 } else { 0 }
                    | if x_flip { 0x4000 } else { 0 }
                    | if y_flip { 0x8000 } else { 0 };
                let formatted = format!("{updated:04X}");
                self.tile = formatted.clone();
                self.active_tile = formatted;
            }
            self.direct_tile_picker(ui, catalog);
        }
    }

    fn direct_tile_picker(&mut self, ui: &mut egui::Ui, catalog: Option<&LocalizationCatalog>) {
        egui::CollapsingHeader::new(ow_text(catalog, Key::RomOverworldDirectTilePicker))
            .default_open(true)
            .show(ui, |ui| {
                let previous_palette = self.direct_tile_palette;
                ui.add(
                    egui::Slider::new(&mut self.direct_tile_palette, 0..=7)
                        .text(ow_text(catalog, Key::RomOverworldPaletteRow)),
                );
                if previous_palette != self.direct_tile_palette {
                    self.direct_tile_rendered_palette = None;
                }
                if self.direct_tile_rendered_palette != Some(self.direct_tile_palette)
                    || self.direct_tile_rendered_map != Some(self.composed_map)
                {
                    let map = self.composed_map;
                    if let Some(workspace) = self.main_layer2_workspace.as_mut()
                        && workspace.active_vram_submap != map
                    {
                        sync_main_gfx_overrides(workspace, map);
                    }
                    let palette_row = self.direct_tile_palette;
                    let special_world = self.special_world_palette;
                    self.direct_tile_texture =
                        self.main_layer2_workspace.as_ref().and_then(|workspace| {
                            let palette = active_main_palette(workspace, map, special_world);
                            overworld_editor_render::render_layer2_graphics_texture(
                                ui.ctx(),
                                &workspace.assets.graphics,
                                &palette,
                                palette_row,
                            )
                            .map_err(|error| self.error = Some(error))
                            .ok()
                        });
                    self.direct_tile_rendered_palette = Some(self.direct_tile_palette);
                    self.direct_tile_rendered_map = Some(self.composed_map);
                }
                let Some(texture) = self.direct_tile_texture.clone() else {
                    ui.label(ow_text(
                        catalog,
                        Key::RomOverworldGraphicsPreviewUnavailable,
                    ));
                    return;
                };
                let columns = 16;
                let tile_count = self.main_layer2_workspace.as_ref().map_or(0, |workspace| {
                    workspace.assets.graphics.graphics.tiles.len()
                });
                let rows = tile_count.div_ceil(columns);
                let picker_width = ui.available_width().clamp(128.0, 256.0);
                let picker_height = if columns > 0 && rows > 0 {
                    picker_width * (rows as f32 / columns as f32)
                } else {
                    texture.size_vec2().y
                };
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        let response = ui.add(
                            egui::Image::new((
                                texture.id(),
                                egui::vec2(picker_width, picker_height),
                            ))
                            .sense(egui::Sense::click()),
                        );
                        if response.clicked()
                            && let Some(position) = response.interact_pointer_pos()
                            && let Some((x, y)) = overworld_editor_render::selected_tile(
                                response.rect,
                                position,
                                columns,
                                rows,
                            )
                            && let Some(index) =
                                y.checked_mul(columns).and_then(|base| base.checked_add(x))
                            && index < tile_count
                            && let Ok(tile_number) = u16::try_from(index)
                        {
                            let word = level_editor_forms::parse_hex_u16(
                                if self.active_tile.is_empty() {
                                    &self.tile
                                } else {
                                    &self.active_tile
                                },
                                "SNES tilemap word",
                            )
                            .unwrap_or(0);
                            let word = (word & !0x1fff)
                                | tile_number
                                | (self.direct_tile_palette as u16) << 10;
                            let formatted = format!("{word:04X}");
                            self.tile = formatted.clone();
                            self.active_tile = formatted;
                        }
                        if rows > 0
                            && let Ok(word) = level_editor_forms::parse_hex_u16(
                                if self.active_tile.is_empty() {
                                    &self.tile
                                } else {
                                    &self.active_tile
                                },
                                "SNES tilemap word",
                            )
                        {
                            let index = usize::from(word & 0x03ff);
                            if index < tile_count {
                                let cell_w = response.rect.width() / columns as f32;
                                let cell_h = response.rect.height() / rows as f32;
                                let column = (index % columns) as f32;
                                let row = (index / columns) as f32;
                                ui.painter().rect_stroke(
                                    egui::Rect::from_min_size(
                                        response.rect.min
                                            + egui::vec2(column * cell_w, row * cell_h),
                                        egui::vec2(cell_w, cell_h),
                                    ),
                                    0.0,
                                    egui::Stroke::new(2.0_f32, egui::Color32::YELLOW),
                                    egui::StrokeKind::Inside,
                                );
                            }
                        }
                    });
            });
    }

    pub(crate) fn show(
        &mut self,
        context: &egui::Context,
        revision: u64,
        catalog: Option<&LocalizationCatalog>,
    ) -> (bool, Option<Command>) {
        if let Some(command) = self.take_editor_transition_after_save(revision) {
            return (false, Some(command));
        }
        self.poll_transfer_file_io(context, revision);
        if let Some(result) = self.loader.show(context) {
            self.finish_ownership_load(result, revision);
        }
        self.open_dialog(context, catalog);
        let mut command = match self.manifest_loader.show(context, revision) {
            Some(Ok(manifest)) => match self.prepare_commit_owned(&manifest) {
                Ok(command) => Some(command),
                Err(error) => {
                    self.error = Some(error);
                    None
                }
            },
            Some(Err(error)) => {
                self.error = Some(error);
                None
            }
            None => None,
        };
        let mut close_requested = false;
        if self.workspace.is_some() {
            self.update_animation_preview_clock(context);
            self.load_tile();
            self.refresh_texture(context);
            self.refresh_map16_texture(context);
            let mut window_open = true;
            egui::Window::new(ow_text(catalog, Key::RomOverworldCompleteTitle))
                .open(&mut window_open)
                .default_size([820.0, 720.0])
                .vscroll(true)
                .show(context, |ui| {
                    if let Some(ui_command) = self.contents(ui, revision, catalog) {
                        command = Some(ui_command);
                    }
                });
            close_requested |= !window_open;
        }
        if self.main_layer2_workspace.is_some() {
            self.poll_main_image_import(context, revision);
            if !self.animation_preview_paused {
                self.update_animation_preview_clock(context);
            }
            if !context.wants_keyboard_input()
                && self
                    .main_layer2_workspace
                    .as_ref()
                    .is_some_and(|w| w.controller.revision() == revision)
            {
                self.handle_main_overworld_shortcuts(context);
            }
            self.load_main_layer2_tile();
            self.refresh_main_layer2_texture(context);
            if self.layer == 0 {
                self.refresh_map16_texture(context);
            }
            let mut window_open = true;
            let main_stale = self
                .main_layer2_workspace
                .as_ref()
                .is_some_and(|w| w.controller.revision() != revision);
            egui::Window::new(ow_text(catalog, Key::RomOverworldPlayableTitle))
                .open(&mut window_open)
                .default_pos([24.0, 24.0])
                .default_size([1080.0, 760.0])
                .vscroll(true)
                .show(context, |ui| {
                    if let Some(ui_command) = self.main_layer2_contents(ui, revision, catalog) {
                        command = Some(ui_command);
                    }
                });
            self.show_native_sprite_property_dialog(
                context,
                main_stale || self.transfer_busy(),
                catalog,
            );
            close_requested |= !window_open;
        }
        if close_requested {
            self.request_close(false);
        }
        let approved = self.close_confirmation(context, catalog);
        if command.is_none() {
            command = self.show_editor_transition_confirmation(context, revision, catalog);
        }
        self.show_error(context, catalog);
        (approved, command)
    }
}

fn recovery_snapshot_from_overworld_command(
    app: &AppState,
    command: Command,
    level: Option<u16>,
) -> Result<Option<lm_app::RecoverySnapshot>, String> {
    let mutation = overworld_mutation_from_command(app, command)?;
    app.recovery_snapshot_with_mutation(&mutation, level)
        .map_err(|error| error.to_string())
}

fn overworld_mutation_from_command(
    app: &AppState,
    command: Command,
) -> Result<lm_project::RomMutation, String> {
    let Command::CommitRomMutation {
        expected_revision,
        mutation,
        ..
    } = command
    else {
        return Err("overworld recovery expected one prepared ROM mutation".into());
    };
    if expected_revision != app.project_revision() {
        return Err("overworld recovery mutation was prepared from a stale revision".into());
    }
    Ok(mutation)
}

impl MainPathLinkForm {
    fn set(&mut self, link: OverworldPathLink) {
        self.source_x = format!("{:04X}", link.source.x);
        self.source_y = format!("{:04X}", link.source.y);
        self.source_submap = format!("{:02X}", link.source.submap);
        self.destination_x = format!("{:04X}", link.destination.x);
        self.destination_y = format!("{:04X}", link.destination.y);
        self.destination_submap = format!("{:02X}", link.destination.submap);
        self.target_x = format!("{:02X}", link.target.x_tile);
        self.target_y = format!("{:02X}", link.target.y_tile);
        self.one_way = link.destination
            == (OverworldEndpoint {
                x: 0xffff,
                y: 0xffff,
                submap: 0xff,
            });
        self.loaded = Some(self.index);
    }

    fn parse(&self) -> Result<OverworldPathLink, String> {
        Ok(OverworldPathLink {
            source: OverworldEndpoint {
                x: level_editor_forms::parse_hex_u16(&self.source_x, "route source X")?,
                y: level_editor_forms::parse_hex_u16(&self.source_y, "route source Y")?,
                submap: level_editor_forms::parse_hex_u8(
                    &self.source_submap,
                    "route source submap",
                )?,
            },
            destination: if self.one_way {
                OverworldEndpoint {
                    x: 0xffff,
                    y: 0xffff,
                    submap: 0xff,
                }
            } else {
                OverworldEndpoint {
                    x: level_editor_forms::parse_hex_u16(
                        &self.destination_x,
                        "route destination X",
                    )?,
                    y: level_editor_forms::parse_hex_u16(
                        &self.destination_y,
                        "route destination Y",
                    )?,
                    submap: level_editor_forms::parse_hex_u8(
                        &self.destination_submap,
                        "route destination submap",
                    )?,
                }
            },
            target: OverworldPathTarget {
                x_tile: level_editor_forms::parse_hex_u8(&self.target_x, "route target X")?,
                y_tile: level_editor_forms::parse_hex_u8(&self.target_y, "route target Y")?,
            },
        })
    }

    fn reorient_from(&mut self, previous: OverworldPathDirection) -> Result<(), String> {
        let source = OverworldEndpoint {
            x: level_editor_forms::parse_hex_u16(&self.source_x, "route source X")?,
            y: level_editor_forms::parse_hex_u16(&self.source_y, "route source Y")?,
            submap: level_editor_forms::parse_hex_u8(&self.source_submap, "route source submap")?,
        };
        let destination = if self.one_way {
            None
        } else {
            Some(OverworldEndpoint {
                x: level_editor_forms::parse_hex_u16(&self.destination_x, "route destination X")?,
                y: level_editor_forms::parse_hex_u16(&self.destination_y, "route destination Y")?,
                submap: level_editor_forms::parse_hex_u8(
                    &self.destination_submap,
                    "route destination submap",
                )?,
            })
        };
        let source = previous.reorient_directional_point(source, self.direction);
        self.source_x = format!("{:04X}", source.x);
        self.source_y = format!("{:04X}", source.y);
        self.source_submap = format!("{:02X}", source.submap);
        if let Some(destination) = destination {
            let destination = previous.reorient_directional_point(destination, self.direction);
            self.destination_x = format!("{:04X}", destination.x);
            self.destination_y = format!("{:04X}", destination.y);
            self.destination_submap = format!("{:02X}", destination.submap);
        }
        Ok(())
    }
}

fn append_path_link(
    table: &mut OverworldPathLinkTable,
    link: OverworldPathLink,
) -> Result<usize, String> {
    let mut staged = table.clone();
    staged.links.push(link);
    staged.encode_planes().map_err(|error| error.to_string())?;
    let index = staged.links.len() - 1;
    *table = staged;
    Ok(index)
}

fn remove_path_link(
    table: &mut OverworldPathLinkTable,
    index: usize,
) -> Result<Option<usize>, String> {
    if index >= table.links.len() {
        return Err("selected route link is out of range".into());
    }
    let mut staged = table.clone();
    staged.links.remove(index);
    staged.encode_planes().map_err(|error| error.to_string())?;
    let next = (!staged.links.is_empty()).then(|| index.min(staged.links.len() - 1));
    *table = staged;
    Ok(next)
}

fn path_form_row(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.label(label);
    ui.text_edit_singleline(value);
    ui.end_row();
}

fn compact_path_field(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.label(label);
    ui.add(egui::TextEdit::singleline(value).desired_width(52.0));
}

fn parse_native_sprite_form(
    form: &NativeSpriteForm,
) -> Result<lm_overworld::NativeCustomOverworldSprite, String> {
    let extra = form
        .extra
        .split(|character: char| character.is_ascii_whitespace() || character == ',')
        .filter(|value| !value.is_empty())
        .enumerate()
        .map(|(index, value)| {
            level_editor_forms::parse_hex_u8(value, &format!("extension byte {index}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(lm_overworld::NativeCustomOverworldSprite {
        id: level_editor_forms::parse_hex_u8(&form.id, "native sprite ID")?,
        x: level_editor_forms::parse_hex_u16(&form.x, "native sprite X")?,
        y: level_editor_forms::parse_hex_u16(&form.y, "native sprite Y")?,
        screen: level_editor_forms::parse_hex_u8(&form.screen, "native sprite screen")?,
        extra,
    })
}

impl RomOverworldEditor {
    fn contents(
        &mut self,
        ui: &mut egui::Ui,
        revision: u64,
        catalog: Option<&LocalizationCatalog>,
    ) -> Option<Command> {
        let (
            stale,
            shape,
            slot,
            controller_revision,
            data,
            modes,
            ownership,
            animation_ownership,
            global_animation,
            native_summary,
        ) = {
            let workspace = self.workspace.as_ref()?;
            let map = usize::from(workspace.slot).min(6);
            (
                workspace.controller.revision() != revision,
                workspace.profiled.profile.overworld_shape,
                workspace.slot,
                workspace.controller.revision(),
                workspace.controller.data().clone(),
                workspace.profiled.profile.exanimation_double_size_modes,
                workspace.ownership.clone(),
                overworld_editor_render::overworld_animation_ownership(
                    &workspace.controller.data().animation,
                    workspace.assets.global_animation.as_ref(),
                    workspace.assets.animation_options[map],
                    workspace.assets.graphics.graphics.tiles.len(),
                    workspace.controller.data().palette.colors.len(),
                ),
                workspace.assets.global_animation.clone(),
                workspace.native_appearances.as_ref().map(|pair| {
                    (
                        pair.definitions.appearances.len(),
                        pair.definitions.tooltips.len(),
                        pair.sprite_map16.loaded_len(),
                    )
                }),
            )
        };
        if stale {
            ui.colored_label(
                egui::Color32::YELLOW,
                "The ROM changed; reopen before editing or committing.",
            );
        }
        let transfer_busy = self.transfer_busy();
        let mutation_blocked = stale || transfer_busy;
        let editing_blocked = mutation_blocked || self.native_sprite_property_dialog.is_some();
        if transfer_busy {
            ui.colored_label(
                egui::Color32::YELLOW,
                "Complete-overworld file transfer is active; editing is temporarily disabled.",
            );
        }
        self.complete_file_controls(ui, stale, revision, catalog);
        if let Some((appearances, tooltips, map16_bytes)) = native_summary {
            ui.label(format!(
                "ROM-adjacent native sprite display: {appearances} appearances, {tooltips} tooltips, {map16_bytes} Sprite Map16 bytes"
            ));
        }
        self.world_canvas(ui, shape, editing_blocked, catalog);
        self.layer_tile_controls(ui, shape, editing_blocked, catalog);
        ui.separator();
        let previous_panel = self.panel;
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.panel,
                Panel::Records,
                ow_text(catalog, Key::RomOverworldTabRecords),
            );
            ui.selectable_value(
                &mut self.panel,
                Panel::Palette,
                ow_text(catalog, Key::RomOverworldTabPalette),
            );
            ui.selectable_value(
                &mut self.panel,
                Panel::Animation,
                ow_text(catalog, Key::RomOverworldTabAnimation),
            );
            ui.selectable_value(
                &mut self.panel,
                Panel::NativeSprites,
                ow_text(catalog, Key::RomOverworldTabNativeSprites),
            );
        });
        if previous_panel != self.panel
            && self.panel != Panel::NativeSprites
            && self.paint_tool == MapPaintTool::NativeSprite
        {
            self.paint_tool = MapPaintTool::Select;
        }
        let file = CompleteOverworldFile {
            source_slot: slot,
            shape,
            data,
        };
        let mut runtime_command = None;
        let edit = match self.panel {
            Panel::Records => self.records.show(ui, &file, controller_revision, catalog),
            Panel::Palette => {
                let edit = self.palette.show(
                    ui,
                    &file.data.palette,
                    &ownership,
                    &animation_ownership.palette,
                    catalog,
                );
                if let Some(owner) = self.palette.take_navigation() {
                    self.panel = Panel::Animation;
                    self.animation.navigate(owner);
                }
                edit
            }
            Panel::Animation => {
                self.animation_preview_controls(ui, &file.data.animation, catalog);
                self.animation_file_controls(ui, stale, revision, catalog);
                runtime_command = self.animation_option_controls(ui, editing_blocked, catalog);
                self.animation_destination_controls(ui, &animation_ownership.graphics, catalog);
                self.animation.show(
                    ui,
                    &file.data.animation,
                    global_animation.as_ref(),
                    &modes,
                    controller_revision,
                    catalog,
                )
            }
            Panel::NativeSprites => {
                self.native_sprite_controls(ui, editing_blocked, catalog);
                None
            }
        };
        if let Some(edit) = edit {
            match edit {
                Ok(edit) if !editing_blocked => self.apply(edit),
                Ok(_) if transfer_busy => {
                    self.error = Some("overworld editing is disabled during file transfer".into());
                }
                Ok(_) => self.error = Some("stale overworld workspace cannot accept edits".into()),
                Err(error) => self.error = Some(error),
            }
        }
        if runtime_command.is_some() {
            return runtime_command;
        }
        self.show_native_sprite_property_dialog(ui.ctx(), mutation_blocked, catalog);
        self.commit_controls(ui, editing_blocked, revision, catalog)
    }

    fn native_sprite_controls(
        &mut self,
        ui: &mut egui::Ui,
        blocked: bool,
        catalog: Option<&LocalizationCatalog>,
    ) {
        let counts = self.workspace.as_ref().map(|workspace| {
            std::array::from_fn::<_, 7, _>(|map| workspace.native_sprites.table().maps[map].len())
        });
        let Some(counts) = counts else { return };
        ui.heading(ow_text(catalog, Key::RomOverworldSpriteTitle));
        ui.small(ow_text(catalog, Key::RomOverworldSpriteNotice));
        ui.small(ow_text(catalog, Key::RomOverworldSpriteCanvasNotice));
        let previous_map = self.native_sprite.map;
        ui.add(
            egui::Slider::new(&mut self.native_sprite.map, 0..=6)
                .text(ow_text(catalog, Key::RomOverworldSpriteMap)),
        );
        if self.native_sprite.map != previous_map {
            self.native_sprite_selection.clear();
            self.native_sprite_drag = None;
            self.native_sprite_marquee = None;
        }
        let count = counts[self.native_sprite.map];
        ui.add(
            egui::Slider::new(&mut self.native_sprite.index, 0..=count)
                .text(ow_text(catalog, Key::RomOverworldSpriteIndex)),
        );
        egui::Grid::new("native-custom-overworld-sprite-form")
            .striped(true)
            .show(ui, |ui| {
                path_form_row(
                    ui,
                    &ow_text(catalog, Key::RomOverworldSpriteId),
                    &mut self.native_sprite.id,
                );
                path_form_row(
                    ui,
                    &ow_text(catalog, Key::RomOverworldSpriteX),
                    &mut self.native_sprite.x,
                );
                path_form_row(
                    ui,
                    &ow_text(catalog, Key::RomOverworldSpriteY),
                    &mut self.native_sprite.y,
                );
                path_form_row(
                    ui,
                    &ow_text(catalog, Key::RomOverworldSpriteScreen),
                    &mut self.native_sprite.screen,
                );
                path_form_row(
                    ui,
                    &ow_text(catalog, Key::RomOverworldSpriteExtension),
                    &mut self.native_sprite.extra,
                );
            });
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    self.native_sprite.index < count,
                    egui::Button::new(ow_text(catalog, Key::RomOverworldSpriteLoad)),
                )
                .clicked()
            {
                self.load_native_sprite_form();
            }
            if ui
                .button(ow_text(catalog, Key::RomOverworldSpriteUseCanvas))
                .clicked()
            {
                match native_sprite_canvas_position(self.native_sprite.map, self.x, self.y) {
                    Some((x, y)) => {
                        self.native_sprite.x = format!("{x:04X}");
                        self.native_sprite.y = format!("{y:04X}");
                    }
                    None => {
                        self.error =
                            Some("the selected canvas cell is outside this map's plane".into())
                    }
                }
            }
            if ui
                .add_enabled(
                    !blocked,
                    egui::Button::new(ow_text(catalog, Key::RomOverworldSpritePlace)),
                )
                .clicked()
                && let Err(error) = self.place_native_sprite_at_canvas((self.x, self.y))
            {
                self.error = Some(error);
            }
        });
        if let Ok(id) = level_editor_forms::parse_hex_u8(&self.native_sprite.id, "native sprite ID")
            && let Some(required) = self
                .workspace
                .as_ref()
                .and_then(|workspace| workspace.native_sprites.required_extra_len(id))
        {
            ui.horizontal(|ui| {
                ui.label(
                    ow_text(catalog, Key::RomOverworldSpriteRequiredFormat)
                        .replace("{id}", &format!("{id:02X}"))
                        .replace("{count}", &required.to_string()),
                );
                if ui
                    .button(ow_text(catalog, Key::RomOverworldSpriteFillExtension))
                    .clicked()
                {
                    self.native_sprite.extra = std::iter::repeat_n("00", required)
                        .collect::<Vec<_>>()
                        .join(" ");
                }
            });
        }
        let mut edit = None;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !blocked,
                    egui::Button::new(ow_text(catalog, Key::RomOverworldSpriteInsert)),
                )
                .clicked()
            {
                edit = Some(
                    self.parse_native_sprite()
                        .map(|sprite| NativeCustomOverworldSpriteEdit::Insert {
                            map: self.native_sprite.map,
                            index: self.native_sprite.index,
                            sprite,
                        })
                        .map_err(|error| error.to_string()),
                );
            }
            if ui
                .add_enabled(
                    !blocked && self.native_sprite.index < count,
                    egui::Button::new(ow_text(catalog, Key::RomOverworldSpriteReplace)),
                )
                .clicked()
            {
                edit = Some(
                    self.parse_native_sprite()
                        .map(|sprite| NativeCustomOverworldSpriteEdit::Replace {
                            map: self.native_sprite.map,
                            index: self.native_sprite.index,
                            sprite,
                        })
                        .map_err(|error| error.to_string()),
                );
            }
            if ui
                .add_enabled(
                    !blocked && self.native_sprite.index < count,
                    egui::Button::new(ow_text(catalog, Key::RomOverworldSpriteDelete)),
                )
                .clicked()
            {
                edit = Some(Ok(NativeCustomOverworldSpriteEdit::Remove {
                    map: self.native_sprite.map,
                    index: self.native_sprite.index,
                }));
            }
            if ui
                .add_enabled(
                    !blocked && self.native_sprite.index > 0 && self.native_sprite.index < count,
                    egui::Button::new(ow_text(catalog, Key::RomOverworldSpriteMoveUp)),
                )
                .clicked()
            {
                edit = Some(Ok(NativeCustomOverworldSpriteEdit::MoveBefore {
                    map: self.native_sprite.map,
                    from: self.native_sprite.index,
                    before: self.native_sprite.index - 1,
                }));
            }
            if ui
                .add_enabled(
                    !blocked && self.native_sprite.index < count.saturating_sub(1),
                    egui::Button::new(ow_text(catalog, Key::RomOverworldSpriteMoveDown)),
                )
                .clicked()
            {
                edit = Some(Ok(NativeCustomOverworldSpriteEdit::MoveBefore {
                    map: self.native_sprite.map,
                    from: self.native_sprite.index,
                    before: self.native_sprite.index + 2,
                }));
            }
        });
        if let Some(edit) = edit {
            match edit.and_then(|edit| {
                self.workspace
                    .as_mut()
                    .ok_or_else(|| String::from("workspace is closed"))?
                    .native_sprites
                    .apply_edits(&[edit])
                    .map_err(|error| error.to_string())
            }) {
                Ok(()) => {
                    self.native_sprite_selection.clear();
                    self.native_sprite_drag = None;
                    self.native_sprite_marquee = None;
                    self.rendered_key = None;
                    self.texture = None;
                }
                Err(error) => self.error = Some(error),
            }
        }
        ui.label(
            ow_text(catalog, Key::RomOverworldSpriteCountFormat)
                .replace("{map}", &self.native_sprite.map.to_string())
                .replace("{count}", &count.to_string())
                .replace(
                    "{selected}",
                    &self.native_sprite_selection.len().to_string(),
                ),
        );
    }

    fn load_native_sprite_form(&mut self) {
        let sprite = self
            .workspace
            .as_ref()
            .and_then(|workspace| {
                workspace
                    .native_sprites
                    .table()
                    .maps
                    .get(self.native_sprite.map)?
                    .get(self.native_sprite.index)
            })
            .or_else(|| {
                self.main_layer2_workspace
                    .as_ref()
                    .and_then(|workspace| workspace.native_sprites.as_ref())
                    .and_then(|sprites| {
                        sprites
                            .table()
                            .maps
                            .get(self.native_sprite.map)?
                            .get(self.native_sprite.index)
                    })
            });
        let Some(sprite) = sprite else {
            return;
        };
        self.native_sprite.id = format!("{:02X}", sprite.id);
        self.native_sprite.x = format!("{:04X}", sprite.x);
        self.native_sprite.y = format!("{:04X}", sprite.y);
        self.native_sprite.screen = format!("{:02X}", sprite.screen);
        self.native_sprite.extra = sprite
            .extra
            .iter()
            .map(|byte| format!("{byte:02X}"))
            .collect::<Vec<_>>()
            .join(" ");
    }

    fn parse_native_sprite(&self) -> Result<lm_overworld::NativeCustomOverworldSprite, String> {
        parse_native_sprite_form(&self.native_sprite)
    }

    fn show_native_sprite_property_dialog(
        &mut self,
        context: &egui::Context,
        blocked: bool,
        catalog: Option<&LocalizationCatalog>,
    ) {
        let Some(mut dialog) = self.native_sprite_property_dialog.take() else {
            return;
        };
        let mut open = true;
        let mut accepted = false;
        let mut cancelled = false;
        egui::Window::new(ow_text(catalog, Key::RomOverworldSpritePropertiesTitle))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(context, |ui| {
                ui.label(
                    ow_text(catalog, Key::RomOverworldSpriteRecordFormat)
                        .replace("{map}", &dialog.form.map.to_string())
                        .replace("{record}", &dialog.form.index.to_string()),
                );
                egui::Grid::new("native-custom-overworld-sprite-property-dialog")
                    .striped(true)
                    .show(ui, |ui| {
                        path_form_row(
                            ui,
                            &ow_text(catalog, Key::RomOverworldSpriteId),
                            &mut dialog.form.id,
                        );
                        path_form_row(
                            ui,
                            &ow_text(catalog, Key::RomOverworldSpriteX),
                            &mut dialog.form.x,
                        );
                        path_form_row(
                            ui,
                            &ow_text(catalog, Key::RomOverworldSpriteY),
                            &mut dialog.form.y,
                        );
                        path_form_row(
                            ui,
                            &ow_text(catalog, Key::RomOverworldSpriteScreen),
                            &mut dialog.form.screen,
                        );
                        path_form_row(
                            ui,
                            &ow_text(catalog, Key::RomOverworldSpriteExtension),
                            &mut dialog.form.extra,
                        );
                    });
                ui.horizontal(|ui| {
                    accepted = ui
                        .add_enabled(
                            !blocked,
                            egui::Button::new(ow_text(catalog, Key::RomOverworldSpriteApply)),
                        )
                        .clicked();
                    cancelled = ui
                        .button(ow_text(catalog, Key::RomOverworldCancel))
                        .clicked();
                });
            });
        if accepted {
            let result = parse_native_sprite_form(&dialog.form).and_then(|sprite| {
                if let Some(workspace) = self.workspace.as_mut() {
                    workspace
                        .native_sprites
                        .apply_edits(&[NativeCustomOverworldSpriteEdit::Replace {
                            map: dialog.form.map,
                            index: dialog.form.index,
                            sprite,
                        }])
                        .map_err(|error| error.to_string())
                } else if let Some(workspace) = self.main_layer2_workspace.as_mut() {
                    let snapshot = snapshot_main_workspace(workspace);
                    let sprites = workspace
                        .native_sprites
                        .as_mut()
                        .ok_or_else(|| String::from("overworld sprite stream is unavailable"))?;
                    sprites
                        .apply_edits(&[NativeCustomOverworldSpriteEdit::Replace {
                            map: dialog.form.map,
                            index: dialog.form.index,
                            sprite,
                        }])
                        .map_err(|error| error.to_string())?;
                    push_main_undo_snapshot(workspace, snapshot);
                    workspace.native_sprites_revision =
                        workspace.native_sprites_revision.wrapping_add(1);
                    Ok(())
                } else {
                    Err(String::from("workspace is closed"))
                }
            });
            match result {
                Ok(()) => {
                    self.native_sprite = dialog.form;
                    self.rendered_key = None;
                    self.texture = None;
                }
                Err(error) => {
                    self.error = Some(error);
                    self.native_sprite_property_dialog = Some(dialog);
                }
            }
        } else if open && !cancelled {
            self.native_sprite_property_dialog = Some(dialog);
        }
    }

    fn layer_tile_controls(
        &mut self,
        ui: &mut egui::Ui,
        shape: CompleteOverworldShape,
        stale: bool,
        catalog: Option<&LocalizationCatalog>,
    ) {
        let old_selection = (self.layer, self.x, self.y);
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.layer,
                0,
                ow_text(catalog, Key::RomOverworldLayer1),
            );
            ui.selectable_value(
                &mut self.layer,
                1,
                ow_text(catalog, Key::RomOverworldLayer2),
            );
        });
        ui.add(egui::Slider::new(&mut self.x, 0..=shape.width.saturating_sub(1)).text("X"));
        ui.add(egui::Slider::new(&mut self.y, 0..=shape.height.saturating_sub(1)).text("Y"));
        if old_selection != (self.layer, self.x, self.y) {
            self.paint_anchor = None;
            self.loaded = None;
            self.load_tile();
        }
        ui.horizontal(|ui| {
            ui.label(ow_text(catalog, Key::RomOverworldMap16Tile));
            ui.text_edit_singleline(&mut self.tile);
        });
        self.map16_picker(ui, catalog);
        if ui
            .add_enabled(
                !stale,
                egui::Button::new(ow_text(catalog, Key::RomOverworldApplyLayerTile)),
            )
            .clicked()
        {
            match level_editor_forms::parse_hex_u16(&self.tile, "overworld tile") {
                Ok(tile) => self.apply(OverworldControllerEdit::SetLayerTile {
                    layer: self.layer_id(),
                    x: self.x,
                    y: self.y,
                    tile,
                }),
                Err(error) => self.error = Some(error),
            }
        }
    }

    fn animation_destination_controls(
        &mut self,
        ui: &mut egui::Ui,
        owners: &[Option<overworld_editor_render::OverworldAnimationOwner>],
        catalog: Option<&LocalizationCatalog>,
    ) {
        ui.collapsing(
            ow_text(catalog, Key::RomOverworldAnimationDestinations),
            |ui| {
                ui.small(ow_text(
                    catalog,
                    Key::RomOverworldAnimationDestinationNotice,
                ));
                let Some(texture) = self.animation_graphics_texture.clone() else {
                    ui.label(ow_text(catalog, Key::RomOverworldAnimationCacheUnavailable));
                    return;
                };
                let columns = 16;
                let rows = owners.len().div_ceil(columns);
                let native = texture.size_vec2();
                let width = (native.x * 2.0).min(ui.available_width()).max(native.x);
                let response = ui.add(
                    egui::Image::new(&texture)
                        .fit_to_exact_size(egui::vec2(width, width * native.y / native.x))
                        .sense(egui::Sense::click()),
                );
                let pointed = response
                    .hover_pos()
                    .and_then(|position| {
                        overworld_editor_render::selected_tile(
                            response.rect,
                            position,
                            columns,
                            rows,
                        )
                    })
                    .and_then(|(x, y)| y.checked_mul(columns).and_then(|base| base.checked_add(x)));
                if let Some(index) = pointed {
                    response
                        .clone()
                        .on_hover_text(match owners.get(index).copied().flatten() {
                            Some(owner) => ow_text(catalog, Key::RomOverworldAnimationOwnerFormat)
                                .replace("{tile}", &format!("{index:03X}"))
                                .replace("{domain}", &format!("{:?}", owner.domain))
                                .replace("{record}", &format!("{:02X}", owner.record)),
                            None => ow_text(catalog, Key::RomOverworldAnimationNoOwnerFormat)
                                .replace("{tile}", &format!("{index:03X}")),
                        });
                    if response.clicked()
                        && let Some(owner) =
                            overworld_editor_render::ctrl_shift_animation_navigation(
                                ui.input(|input| input.modifiers),
                                owners.get(index).copied().flatten(),
                            )
                    {
                        self.animation.navigate(owner);
                    }
                }
            },
        );
    }

    fn map16_picker(&mut self, ui: &mut egui::Ui, catalog: Option<&LocalizationCatalog>) {
        let is_main = self.workspace.is_none() && self.main_layer2_workspace.is_some();
        let page_count = if let Some(workspace) = self.workspace.as_ref() {
            workspace.assets.map16.set.pages.len()
        } else if let Some(workspace) = self.main_layer2_workspace.as_ref() {
            workspace.layer1_map16.set.pages.len()
        } else {
            0
        };
        egui::CollapsingHeader::new(ow_text(catalog, Key::RomOverworldMap16Picker))
            .default_open(is_main)
            .show(ui, |ui| {
                if page_count > 1 {
                    let previous_page = self.map16_page;
                    ui.add(
                        egui::Slider::new(&mut self.map16_page, 0..=page_count.saturating_sub(1))
                            .text(ow_text(catalog, Key::RomOverworldMap16Page)),
                    );
                    if previous_page != self.map16_page {
                        self.map16_rendered_key = None;
                        self.refresh_map16_texture(ui.ctx());
                    }
                } else {
                    let _ = Key::RomOverworldMap16Page;
                    self.map16_page = 0;
                }
                let Some(texture) = self.map16_texture.clone() else {
                    ui.label(ow_text(catalog, Key::RomOverworldMap16PreviewUnavailable));
                    return;
                };
                let side = if is_main {
                    ui.available_width().clamp(160.0, 256.0)
                } else {
                    texture.size_vec2().x
                };
                let response = ui.add(
                    egui::Image::new((texture.id(), egui::Vec2::splat(side)))
                        .sense(egui::Sense::click()),
                );
                if response.clicked()
                    && let Some(position) = response.interact_pointer_pos()
                    && let Some(index) =
                        crate::map16_editor_render::selected_tile(response.rect, position)
                    && let Some(tile) = self
                        .map16_page
                        .checked_mul(lm_level::Map16Page::TILE_COUNT)
                        .and_then(|base| base.checked_add(index))
                        .and_then(|tile| u16::try_from(tile).ok())
                {
                    let formatted = format!("{tile:04X}");
                    self.tile = formatted.clone();
                    self.active_tile = formatted;
                }
                let selected_text = if self.active_tile.is_empty() {
                    &self.tile
                } else {
                    &self.active_tile
                };
                if let Ok(tile) = level_editor_forms::parse_hex_u16(selected_text, "overworld tile")
                    && usize::from(tile) / lm_level::Map16Page::TILE_COUNT == self.map16_page
                {
                    let index = usize::from(tile) % lm_level::Map16Page::TILE_COUNT;
                    let cell = response.rect.width() / 16.0;
                    let column = f32::from(u8::try_from(index % 16).unwrap_or_default());
                    let row = f32::from(u8::try_from(index / 16).unwrap_or_default());
                    let minimum = response.rect.min + egui::vec2(column * cell, row * cell);
                    ui.painter().rect_stroke(
                        egui::Rect::from_min_size(minimum, egui::Vec2::splat(cell)),
                        0.0,
                        egui::Stroke::new(2.0_f32, egui::Color32::YELLOW),
                        egui::StrokeKind::Inside,
                    );
                }
            });
    }

    fn world_canvas(
        &mut self,
        ui: &mut egui::Ui,
        shape: CompleteOverworldShape,
        stale: bool,
        catalog: Option<&LocalizationCatalog>,
    ) {
        let is_main = self.workspace.is_none() && self.main_layer2_workspace.is_some();
        if !is_main {
            let reveal_count = self.workspace.as_ref().map_or(0, |workspace| {
                workspace.controller.data().event_reveals.entries.len()
            });
            if ui
                .add(
                    egui::Slider::new(&mut self.completed_reveals, 0..=reveal_count)
                        .text(ow_text(catalog, Key::RomOverworldCompletedReveals)),
                )
                .changed()
            {
                self.rendered_key = None;
            }
        } else {
            let _ = Key::RomOverworldCompletedReveals;
        }
        let Some(texture) = (if is_main {
            self.raw_texture.clone()
        } else {
            self.texture.clone()
        }) else {
            ui.label(ow_text(catalog, Key::RomOverworldPreviewUnavailable));
            return;
        };
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.paint_tool,
                MapPaintTool::Select,
                ow_text(catalog, Key::RomOverworldToolSelect),
            );
            ui.selectable_value(
                &mut self.paint_tool,
                MapPaintTool::Brush,
                ow_text(catalog, Key::RomOverworldToolBrush),
            );
            ui.selectable_value(
                &mut self.paint_tool,
                MapPaintTool::Rectangle,
                ow_text(catalog, Key::RomOverworldToolRectangle),
            );
            ui.selectable_value(
                &mut self.paint_tool,
                MapPaintTool::Fill,
                ow_text(catalog, Key::RomOverworldToolFill),
            );
            ui.selectable_value(
                &mut self.paint_tool,
                MapPaintTool::Replace,
                ow_text(catalog, Key::RomOverworldToolReplace),
            );
            if self.workspace.is_some() && self.panel == Panel::NativeSprites {
                ui.selectable_value(
                    &mut self.paint_tool,
                    MapPaintTool::NativeSprite,
                    ow_text(catalog, Key::RomOverworldToolNativeSprite),
                );
            }
            if self.main_layer2_workspace.is_some() {
                ui.selectable_value(
                    &mut self.paint_tool,
                    MapPaintTool::RouteSource,
                    ow_text(catalog, Key::RomOverworldToolRouteSource),
                );
                ui.selectable_value(
                    &mut self.paint_tool,
                    MapPaintTool::RouteDestination,
                    ow_text(catalog, Key::RomOverworldToolRouteDestination),
                );
            }
        });
        if self.paint_tool != MapPaintTool::NativeSprite {
            self.native_sprite_drag = None;
            self.native_sprite_marquee = None;
        }
        let mut action = None;
        let mut native_sprite_group_destination = None;
        let mut delete_native_sprite_selection = false;
        egui::ScrollArea::both().max_height(420.0).show(ui, |ui| {
            let response = ui.add(egui::Image::new(&texture).sense(egui::Sense::click_and_drag()));
            let primary_clicked = response.clicked_by(egui::PointerButton::Primary);
            let primary_started = response.drag_started_by(egui::PointerButton::Primary);
            let primary_dragged = response.dragged_by(egui::PointerButton::Primary);
            let primary_stopped = response.drag_stopped_by(egui::PointerButton::Primary);
            let secondary_clicked = response.secondary_clicked();
            let secondary_started = response.drag_started_by(egui::PointerButton::Secondary);
            let secondary_stopped = response.drag_stopped_by(egui::PointerButton::Secondary);
            if primary_started || secondary_started {
                response.request_focus();
            }
            if (primary_clicked
                || secondary_clicked
                || primary_dragged
                || response.dragged()
                || primary_started
                || primary_stopped
                || secondary_started
                || secondary_stopped)
                && let Some(position) = response.interact_pointer_pos()
                && let Some((x, y)) = overworld_editor_render::selected_tile(
                    response.rect,
                    position,
                    shape.width,
                    shape.height,
                )
            {
                let canvas_pixel = overworld_editor_render::selected_tile(
                    response.rect,
                    position,
                    shape.width.saturating_mul(8),
                    shape.height.saturating_mul(8),
                )
                .unwrap_or((x.saturating_mul(8), y.saturating_mul(8)));
                self.x = x;
                self.y = y;
                self.loaded = None;
                let sample_modifier =
                    ui.input(|input| input.modifiers.ctrl || input.modifiers.command);
                let sample = (self.paint_tool != MapPaintTool::NativeSprite && secondary_clicked)
                    || paint_tool_samples_tile(self.paint_tool, primary_clicked, sample_modifier);
                if sample {
                    if is_main {
                        self.load_main_layer2_tile();
                    } else {
                        self.load_tile();
                    }
                    self.active_tile = self.tile.clone();
                    if !is_main || self.layer == 0 {
                        self.refresh_map16_texture(ui.ctx());
                    }
                } else {
                    match self.paint_tool {
                    MapPaintTool::Select if primary_clicked => {
                        if is_main {
                            self.load_main_layer2_tile();
                        } else {
                            self.load_tile();
                        }
                        if !is_main || self.layer == 0 {
                            self.refresh_map16_texture(ui.ctx());
                        }
                    }
                    MapPaintTool::Brush if !stale && (primary_clicked || primary_started || primary_dragged) => {
                        action = Some((MapPaintTool::Brush, (x, y)));
                    }
                    MapPaintTool::Fill if !stale && primary_clicked => {
                        action = Some((MapPaintTool::Fill, (x, y)));
                    }
                    MapPaintTool::Replace if !stale && primary_clicked => {
                        action = Some((MapPaintTool::Replace, (x, y)));
                    }
                    MapPaintTool::NativeSprite if !stale => {
                        let modifiers = ui.input(|input| input.modifiers);
                        let toggle = modifiers.ctrl || modifiers.command;
                        if secondary_started {
                            self.native_sprite_marquee = None;
                            let secondary_action = native_sprite_secondary_action(
                                modifiers.alt,
                                self.native_sprite_hit_test(canvas_pixel),
                                !self.native_sprite_selection.is_empty(),
                            );
                            match secondary_action {
                                Some(NativeSpriteSecondaryAction::EditProperties(index)) => {
                                    self.native_sprite_drag = None;
                                    self.native_sprite.index = index;
                                    self.load_native_sprite_form();
                                    self.native_sprite_property_dialog =
                                        Some(NativeSpritePropertyDialog {
                                            form: self.native_sprite.clone(),
                                        });
                                }
                                Some(NativeSpriteSecondaryAction::DuplicateSelection) => {
                                    self.native_sprite_drag = Some(NativeSpriteDrag {
                                        map: self.native_sprite.map,
                                        anchor: canvas_pixel,
                                        selected: self
                                            .native_sprite_selection
                                            .iter()
                                            .copied()
                                            .collect(),
                                        kind: NativeSpriteDragKind::Duplicate,
                                    });
                                }
                                None => self.native_sprite_drag = None,
                            }
                        } else if primary_started {
                            let anchor = ui
                                .input(|input| input.pointer.press_origin())
                                .and_then(|origin| {
                                    overworld_editor_render::selected_tile(
                                        response.rect,
                                        origin,
                                        shape.width.saturating_mul(8),
                                        shape.height.saturating_mul(8),
                                    )
                                })
                                .unwrap_or(canvas_pixel);
                            if let Some(index) = self.native_sprite_hit_test(canvas_pixel) {
                                self.native_sprite.index = index;
                                self.load_native_sprite_form();
                                if toggle {
                                    toggle_native_sprite_selection(
                                        &mut self.native_sprite_selection,
                                        index,
                                    );
                                    self.native_sprite_drag = None;
                                } else {
                                    if !self.native_sprite_selection.contains(&index) {
                                        self.native_sprite_selection.clear();
                                        self.native_sprite_selection.insert(index);
                                    }
                                    self.native_sprite_drag = Some(NativeSpriteDrag {
                                        map: self.native_sprite.map,
                                        anchor,
                                        selected: self
                                            .native_sprite_selection
                                            .iter()
                                            .copied()
                                            .collect(),
                                        kind: NativeSpriteDragKind::Move,
                                    });
                                }
                                self.native_sprite_marquee = None;
                            } else {
                                self.native_sprite_drag = None;
                                let baseline = if toggle {
                                    self.native_sprite_selection.clone()
                                } else {
                                    BTreeSet::default()
                                };
                                if !toggle {
                                    self.native_sprite_selection.clear();
                                }
                                self.native_sprite_marquee = Some(NativeSpriteMarquee {
                                    map: self.native_sprite.map,
                                    anchor,
                                    baseline,
                                    current: canvas_pixel,
                                });
                            }
                        } else if response.dragged() {
                            if let Some(marquee) = self.native_sprite_marquee.as_mut() {
                                marquee.current = canvas_pixel;
                                let rect = inclusive_canvas_rect(marquee.anchor, marquee.current);
                                let mut selection = marquee.baseline.clone();
                                if let Some(workspace) = self.workspace.as_ref() {
                                    selection.extend(
                                        overworld_editor_render::native_custom_sprite_indices_in_rect(
                                            workspace.native_appearances.as_ref(),
                                            workspace.native_sprites.table(),
                                            marquee.map,
                                            rect,
                                        ),
                                    );
                                }
                                self.native_sprite_selection = selection;
                            }
                        } else if primary_stopped || secondary_stopped {
                            if let Some(drag) = self.native_sprite_drag.take() {
                                self.native_sprite.map = drag.map;
                                native_sprite_group_destination = Some((drag, canvas_pixel));
                            }
                            self.native_sprite_marquee = None;
                        } else if response.clicked() {
                            if let Some(index) = self.native_sprite_hit_test(canvas_pixel) {
                                self.native_sprite.index = index;
                                self.load_native_sprite_form();
                                if toggle {
                                    toggle_native_sprite_selection(
                                        &mut self.native_sprite_selection,
                                        index,
                                    );
                                } else {
                                    self.native_sprite_selection.clear();
                                    self.native_sprite_selection.insert(index);
                                }
                            } else if !toggle {
                                self.native_sprite_selection.clear();
                            }
                        }
                    }
                    MapPaintTool::Rectangle if !stale => {
                        if primary_started {
                            self.paint_anchor = ui
                                .input(|input| input.pointer.press_origin())
                                .and_then(|origin| {
                                    overworld_editor_render::selected_tile(
                                        response.rect,
                                        origin,
                                        shape.width,
                                        shape.height,
                                    )
                                })
                                .or(Some((x, y)));
                        }
                        if primary_stopped || primary_clicked {
                            action = Some((MapPaintTool::Rectangle, (x, y)));
                        }
                    }
                    MapPaintTool::RouteSource if !stale && response.clicked() => {
                        let submap = level_editor_forms::parse_hex_u8(
                            &self.main_path.source_submap,
                            "route source submap",
                        );
                        if let Ok(submap) = submap
                            && let Some(endpoint) = route_directional_canvas_endpoint(
                                response.rect,
                                position,
                                submap,
                                self.main_path.direction,
                            )
                        {
                            self.main_path.source_x = format!("{:04X}", endpoint.x);
                            self.main_path.source_y = format!("{:04X}", endpoint.y);
                            self.main_path.source_submap = format!("{:02X}", endpoint.submap);
                        }
                    }
                    MapPaintTool::RouteDestination if !stale && response.clicked() => {
                        let submap = level_editor_forms::parse_hex_u8(
                            &self.main_path.destination_submap,
                            "route destination submap",
                        );
                        if let Ok(submap) = submap
                            && let Some(endpoint) = route_directional_canvas_endpoint(
                                response.rect,
                                position,
                                submap,
                                self.main_path.direction,
                            )
                        {
                            self.main_path.destination_x = format!("{:04X}", endpoint.x);
                            self.main_path.destination_y = format!("{:04X}", endpoint.y);
                            self.main_path.destination_submap = format!("{:02X}", endpoint.submap);
                            self.main_path.one_way = false;
                        }
                    }
                    _ => {}
                    }
                }
            }
            if shape.width > 0 && shape.height > 0 {
                let width = f32::from(u16::try_from(shape.width).unwrap_or(1));
                let height = f32::from(u16::try_from(shape.height).unwrap_or(1));
                let selected_x = f32::from(u16::try_from(self.x).unwrap_or_default());
                let selected_y = f32::from(u16::try_from(self.y).unwrap_or_default());
                let cell_width = response.rect.width() / width;
                let cell_height = response.rect.height() / height;
                let minimum = response.rect.min
                    + egui::vec2(selected_x * cell_width, selected_y * cell_height);
                ui.painter().rect_stroke(
                    egui::Rect::from_min_size(minimum, egui::vec2(cell_width, cell_height)),
                    0.0,
                    egui::Stroke::new(2.0_f32, egui::Color32::YELLOW),
                    egui::StrokeKind::Inside,
                );
            }
            self.paint_main_route_overlay(ui, response.rect);
            self.paint_native_sprite_selection_overlay(ui, response.rect, shape);
            if self.paint_tool == MapPaintTool::NativeSprite
                && response.has_focus()
                && !stale
            {
                let select_all = ui.input(|input| {
                    (input.modifiers.ctrl || input.modifiers.command)
                        && input.key_pressed(egui::Key::A)
                });
                if select_all {
                    let count = self.workspace.as_ref().map_or(0, |workspace| {
                        workspace.native_sprites.table().maps[self.native_sprite.map].len()
                    });
                    self.native_sprite_selection = (0..count).collect();
                }
                delete_native_sprite_selection =
                    ui.input(|input| input.key_pressed(egui::Key::Delete));
            }
        });
        if let Some((tool, position)) = action {
            match tool {
                MapPaintTool::Brush => self.paint_to(position),
                MapPaintTool::Rectangle => self.paint_rectangle_to(position),
                MapPaintTool::Fill => self.fill_at(position),
                MapPaintTool::Replace => self.replace_matching_at(position),
                MapPaintTool::Select
                | MapPaintTool::Marquee
                | MapPaintTool::NativeSprite
                | MapPaintTool::RouteSource
                | MapPaintTool::RouteDestination
                | MapPaintTool::WarpSource
                | MapPaintTool::WarpDestination
                | MapPaintTool::EventReveal
                | MapPaintTool::SpecialEventReveal
                | MapPaintTool::Layer2EventTile => {}
            }
        }
        if let Some((drag, destination)) = native_sprite_group_destination
            && let Err(error) = self.finish_native_sprite_drag(&drag, destination)
        {
            self.error = Some(error);
        }
        if delete_native_sprite_selection && let Err(error) = self.delete_native_sprite_selection()
        {
            self.error = Some(error);
        }
        if self.paint_tool == MapPaintTool::Brush && !ui.input(|input| input.pointer.primary_down())
        {
            self.paint_anchor = None;
            self.brush_undo_captured = false;
        }
    }

    fn place_native_sprite_at_canvas(&mut self, position: (usize, usize)) -> Result<(), String> {
        let (x, y) = native_sprite_canvas_position(self.native_sprite.map, position.0, position.1)
            .ok_or("the clicked canvas cell is outside the selected native sprite map")?;
        self.native_sprite.x = format!("{x:04X}");
        self.native_sprite.y = format!("{y:04X}");
        let sprite = self.parse_native_sprite()?;
        let workspace = self.workspace.as_mut().ok_or("workspace is closed")?;
        let count = workspace.native_sprites.table().maps[self.native_sprite.map].len();
        let edit = native_sprite_canvas_edit(
            self.native_sprite.map,
            self.native_sprite.index,
            count,
            sprite,
            position,
        )?;
        workspace
            .native_sprites
            .apply_edits(&[edit])
            .map_err(|error| error.to_string())?;
        self.native_sprite.index = self.native_sprite.index.min(count);
        self.rendered_key = None;
        self.texture = None;
        Ok(())
    }

    fn native_sprite_hit_test(&self, point: (usize, usize)) -> Option<usize> {
        let workspace = self.workspace.as_ref()?;
        overworld_editor_render::native_custom_sprite_hit_test(
            workspace.native_appearances.as_ref(),
            workspace.native_sprites.table(),
            self.native_sprite.map,
            point,
        )
    }

    fn finish_native_sprite_drag(
        &mut self,
        drag: &NativeSpriteDrag,
        destination: (usize, usize),
    ) -> Result<(), String> {
        let workspace = self.workspace.as_mut().ok_or("workspace is closed")?;
        let records = workspace
            .native_sprites
            .table()
            .maps
            .get(drag.map)
            .ok_or("native sprite map is out of range")?;
        let edits = match drag.kind {
            NativeSpriteDragKind::Move => native_sprite_group_move_edits(
                drag.map,
                records,
                &drag.selected,
                drag.anchor,
                destination,
            )?,
            NativeSpriteDragKind::Duplicate => {
                native_sprite_group_duplicate_edits(drag.map, records, &drag.selected, destination)?
            }
        };
        if edits.is_empty() {
            return Ok(());
        }
        workspace
            .native_sprites
            .apply_edits(&edits)
            .map_err(|error| error.to_string())?;
        if drag.kind == NativeSpriteDragKind::Duplicate {
            let count = workspace.native_sprites.table().maps[drag.map].len();
            self.native_sprite_selection =
                (count.saturating_sub(drag.selected.len())..count).collect();
        }
        if let Some(index) = self.native_sprite_selection.first().copied() {
            self.native_sprite.index = index;
            self.load_native_sprite_form();
        }
        self.rendered_key = None;
        self.texture = None;
        Ok(())
    }

    fn delete_native_sprite_selection(&mut self) -> Result<(), String> {
        if self.native_sprite_selection.is_empty() {
            return Ok(());
        }
        let map = self.native_sprite.map;
        let edits = native_sprite_selection_remove_edits(map, &self.native_sprite_selection);
        let workspace = self.workspace.as_mut().ok_or("workspace is closed")?;
        workspace
            .native_sprites
            .apply_edits(&edits)
            .map_err(|error| error.to_string())?;
        self.native_sprite_selection.clear();
        self.native_sprite.index = self
            .native_sprite
            .index
            .min(workspace.native_sprites.table().maps[map].len());
        self.native_sprite_drag = None;
        self.native_sprite_marquee = None;
        self.rendered_key = None;
        self.texture = None;
        Ok(())
    }

    fn paint_native_sprite_selection_overlay(
        &self,
        ui: &egui::Ui,
        rect: egui::Rect,
        shape: CompleteOverworldShape,
    ) {
        if self.paint_tool != MapPaintTool::NativeSprite || shape.width == 0 || shape.height == 0 {
            return;
        }
        let Some(workspace) = self.workspace.as_ref() else {
            return;
        };
        let map = self.native_sprite.map;
        let Some(records) = workspace.native_sprites.table().maps.get(map) else {
            return;
        };
        let canvas_width = shape.width.saturating_mul(8);
        let canvas_height = shape.height.saturating_mul(8);
        let to_screen = |point: (usize, usize)| {
            let point_x = f32::from(u16::try_from(point.0).unwrap_or(u16::MAX));
            let point_y = f32::from(u16::try_from(point.1).unwrap_or(u16::MAX));
            let canvas_width = f32::from(u16::try_from(canvas_width).unwrap_or(u16::MAX));
            let canvas_height = f32::from(u16::try_from(canvas_height).unwrap_or(u16::MAX));
            rect.min
                + egui::vec2(
                    point_x / canvas_width * rect.width(),
                    point_y / canvas_height * rect.height(),
                )
        };
        let plane_x = if map == 0 { 0 } else { 512 };
        for index in &self.native_sprite_selection {
            let Some(sprite) = records.get(*index) else {
                continue;
            };
            let minimum = to_screen((usize::from(sprite.x) + plane_x, usize::from(sprite.y)));
            let maximum = to_screen((
                usize::from(sprite.x) + plane_x + 8,
                usize::from(sprite.y) + 8,
            ));
            ui.painter().rect_stroke(
                egui::Rect::from_min_max(minimum, maximum),
                0.0,
                egui::Stroke::new(2.0_f32, egui::Color32::YELLOW),
                egui::StrokeKind::Inside,
            );
        }
        if let Some(marquee) = self
            .native_sprite_marquee
            .as_ref()
            .filter(|marquee| marquee.map == map)
        {
            let selection = inclusive_canvas_rect(marquee.anchor, marquee.current);
            ui.painter().rect_stroke(
                egui::Rect::from_min_max(
                    to_screen((selection.0, selection.1)),
                    to_screen((selection.2, selection.3)),
                ),
                0.0,
                egui::Stroke::new(1.0_f32, egui::Color32::WHITE),
                egui::StrokeKind::Inside,
            );
        }
    }

    fn paint_main_route_overlay(&self, ui: &egui::Ui, rect: egui::Rect) {
        if self.main_layer2_workspace.is_none() {
            return;
        }
        let Ok(link) = self.main_path.parse() else {
            return;
        };
        let point = |endpoint: OverworldEndpoint| {
            route_endpoint_canvas_pixel(endpoint).map(|(x, y)| {
                rect.min
                    + egui::vec2(
                        f32::from(x) / 1024.0 * rect.width(),
                        f32::from(y) / 512.0 * rect.height(),
                    )
            })
        };
        let source = point(link.source);
        let destination = point(link.destination);
        if let (Some(source), Some(destination)) = (source, destination) {
            ui.painter().line_segment(
                [source, destination],
                egui::Stroke::new(2.0_f32, egui::Color32::WHITE),
            );
        }
        for (position, color) in [
            (source, egui::Color32::CYAN),
            (destination, egui::Color32::MAGENTA),
        ] {
            if let Some(position) = position {
                ui.painter().circle_filled(position, 5.0, color);
                ui.painter().circle_stroke(
                    position,
                    6.0,
                    egui::Stroke::new(2.0_f32, egui::Color32::BLACK),
                );
            }
        }
    }

    fn refresh_texture(&mut self, context: &egui::Context) {
        let Some(workspace) = self.workspace.as_ref() else {
            return;
        };
        let key = (
            workspace.controller.revision(),
            self.completed_reveals as u64,
            self.animation_preview_tick
                .saturating_mul(self.animation_preview_rate.substeps_per_tick()),
        );
        if self.rendered_key == Some(key) {
            return;
        }
        let file = CompleteOverworldFile {
            source_slot: workspace.slot,
            shape: workspace.profiled.profile.overworld_shape,
            data: workspace.controller.data().clone(),
        };
        let preview = overworld_editor_render::OverworldExAnimationPreview {
            tick: self.animation_preview_tick,
            substeps_per_tick: self.animation_preview_rate.substeps_per_tick(),
            triggers: self.animation_preview_triggers.clone(),
            events_passed: self.animation_preview_events_passed.clone(),
        };
        match overworld_editor_render::render_texture_with_preview(
            context,
            &file,
            &workspace.assets,
            workspace.native_appearances.as_ref(),
            Some(workspace.native_sprites.table()),
            self.completed_reveals,
            Some(&preview),
        ) {
            Ok(texture) => {
                self.texture = Some(texture);
                self.animation_graphics_texture =
                    overworld_editor_render::render_exanimation_graphics_texture(
                        context,
                        &file,
                        &workspace.assets,
                        &preview,
                    )
                    .ok();
                self.rendered_key = Some(key);
            }
            Err(error) => {
                self.texture = None;
                self.animation_graphics_texture = None;
                self.rendered_key = Some(key);
                self.error = Some(format!("could not render native overworld: {error}"));
            }
        }
    }

    fn render_main_overworld_png(&mut self) -> Result<Vec<u8>, String> {
        let map = self.composed_map;
        if let Some(workspace) = self.main_layer2_workspace.as_mut()
            && workspace.active_vram_submap != map
        {
            sync_main_gfx_overrides(workspace, map);
        }
        let workspace = self
            .main_layer2_workspace
            .as_ref()
            .ok_or("playable main-overworld workspace is closed")?;
        let options = self.composed_render_options();
        let palette = active_main_palette(workspace, map, self.special_world_palette);
        let preview_limit = self
            .preview_event_reveals_up_to
            .then_some(self.selected_event_reveal + 1);
        let effective_layer1 = effective_main_layer1(workspace, preview_limit);
        let effective_layer2 = effective_main_layer2(workspace, preview_limit);
        let canvas = if self.composed_main_overview {
            let plane_x = if map == 0 { 0 } else { 512 };
            overworld_editor_render::render_full_plane_overworld_canvas(
                effective_layer2.as_ref(),
                effective_layer1.as_ref(),
                &workspace.layer1_map16,
                &palette,
                &workspace.assets,
                plane_x,
                options,
            )?
        } else {
            let state = composed_overworld_state(
                map,
                (self.composed_main_camera_x, self.composed_main_camera_y),
            );
            overworld_editor_render::render_composed_overworld_viewport_canvas(
                effective_layer2.as_ref(),
                effective_layer1.as_ref(),
                &workspace.layer1_map16,
                &palette,
                &workspace.assets,
                state,
                options,
            )?
        };
        lm_render::encode_png(&canvas).map_err(|error| error.to_string())
    }

    fn composed_render_options(&self) -> overworld_editor_render::ComposedOverworldRenderOptions {
        overworld_editor_render::ComposedOverworldRenderOptions {
            show_layer1: !self.hide_layer1,
            show_layer2: !self.hide_layer2,
            show_layer3_border: !self.hide_layer3_border,
            show_event_tiles: self.show_event_tiles || self.preview_event_reveals_up_to,
            submap: self.composed_map,
            animation_substeps: (!self.animation_preview_paused).then_some(
                self.animation_preview_tick
                    .saturating_mul(self.animation_preview_rate.substeps_per_tick()),
            ),
        }
    }

    fn refresh_main_layer2_texture(&mut self, context: &egui::Context) {
        let map = self.composed_map;
        if let Some(workspace) = self.main_layer2_workspace.as_mut()
            && workspace.active_vram_submap != map
        {
            sync_main_gfx_overrides(workspace, map);
        }
        let Some(workspace) = self.main_layer2_workspace.as_ref() else {
            return;
        };
        let options = self.composed_render_options();
        let anim_flag = usize::from(options.animation_substeps.is_some()) << 29;
        let special_flag = usize::from(self.special_world_palette) << 30;
        let render_view = if self.composed_main_overview {
            special_flag
                | anim_flag
                | (1 << 28)
                | (self.composed_map << 20)
                | (options.bits() << 16)
        } else {
            special_flag
                | anim_flag
                | (self.composed_map << 20)
                | (options.bits() << 16)
                | ((self.composed_main_camera_x & 0xff) << 8)
                | (self.composed_main_camera_y & 0xff)
        };
        let preview_limit = self
            .preview_event_reveals_up_to
            .then_some(self.selected_event_reveal + 1);
        let edit_tag = workspace.controller.edit_revision()
            ^ workspace.layer1_revision.rotate_left(32)
            ^ workspace.layer1_map16_revision.rotate_left(13)
            ^ workspace.palette_revision.rotate_left(25)
            ^ workspace.gfx_revision.rotate_left(53)
            ^ workspace.overworld_settings_revision.rotate_left(17)
            ^ workspace.animation_options_revision.rotate_left(9)
            ^ workspace.submap_exanimations_revision.rotate_left(27)
            ^ workspace.silent_events_revision.rotate_left(19)
            ^ workspace.layer2_event_tiles_revision.rotate_left(3)
            ^ workspace.layer2_event_groups_revision.rotate_left(45)
            ^ workspace.event_reveals_revision.rotate_left(47)
            ^ workspace.special_events_revision.rotate_left(57)
            ^ (preview_limit.unwrap_or(0) as u64).rotate_left(5)
            ^ (options.animation_substeps.unwrap_or(0) as u64).rotate_left(41)
            ^ ((self.composed_main_camera_x as u64) << 48)
            ^ ((self.composed_main_camera_y as u64) << 16);
        let key = (workspace.controller.revision(), edit_tag, render_view);
        if self.rendered_key == Some(key) {
            return;
        }
        let state = composed_overworld_state(
            self.composed_map,
            (self.composed_main_camera_x, self.composed_main_camera_y),
        );
        let palette = active_main_palette(workspace, self.composed_map, self.special_world_palette);
        let effective_layer1 = effective_main_layer1(workspace, preview_limit);
        let effective_layer2 = effective_main_layer2(workspace, preview_limit);
        let rendered = if self.composed_main_overview {
            let plane_x = if self.composed_map == 0 { 0 } else { 512 };
            overworld_editor_render::render_full_plane_overworld_texture(
                context,
                effective_layer2.as_ref(),
                effective_layer1.as_ref(),
                &workspace.layer1_map16,
                &palette,
                &workspace.assets,
                plane_x,
                options,
            )
        } else {
            overworld_editor_render::render_layer_texture(
                context,
                effective_layer2.as_ref(),
                effective_layer1.as_ref(),
                &workspace.layer1_map16,
                &palette,
                &workspace.assets,
                state,
                options,
            )
        };
        match rendered {
            Ok(texture) => {
                self.texture = Some(texture);
                self.rendered_key = Some(key);
            }
            Err(error) => {
                self.texture = None;
                self.rendered_key = Some(key);
                self.error = Some(format!("could not render playable main overworld: {error}"));
            }
        }
    }

    fn refresh_raw_layer2_texture(&mut self, context: &egui::Context) {
        let map = self.composed_map;
        if let Some(workspace) = self.main_layer2_workspace.as_mut()
            && workspace.active_vram_submap != map
        {
            sync_main_gfx_overrides(workspace, map);
        }
        let Some(workspace) = self.main_layer2_workspace.as_ref() else {
            return;
        };
        let key = (
            workspace.controller.revision(),
            workspace.controller.edit_revision()
                ^ workspace.palette_revision.rotate_left(31)
                ^ workspace.gfx_revision.rotate_left(53)
                ^ workspace.overworld_settings_revision.rotate_left(17),
            self.composed_map | (usize::from(self.special_world_palette) << 8),
        );
        if self.raw_rendered_key == Some(key) {
            return;
        }
        let palette = active_main_palette(workspace, self.composed_map, self.special_world_palette);
        match overworld_editor_render::render_raw_layer2_texture(
            context,
            workspace.controller.layer(),
            &palette,
            &workspace.assets,
        ) {
            Ok(texture) => {
                self.raw_texture = Some(texture);
                self.raw_rendered_key = Some(key);
            }
            Err(error) => {
                self.raw_texture = None;
                self.raw_rendered_key = Some(key);
                self.error = Some(format!("could not render raw Layer 2 plane: {error}"));
            }
        }
    }

    fn refresh_map16_texture(&mut self, context: &egui::Context) {
        let is_main = self.workspace.is_none() && self.main_layer2_workspace.is_some();
        let page_count = if let Some(workspace) = self.workspace.as_ref() {
            workspace.assets.map16.set.pages.len()
        } else if let Some(workspace) = self.main_layer2_workspace.as_ref() {
            workspace.layer1_map16.set.pages.len()
        } else {
            0
        };
        self.map16_page = self.map16_page.min(page_count.saturating_sub(1));
        let revision = self.workspace.as_ref().map_or_else(
            || {
                self.main_layer2_workspace.as_ref().map_or(0, |workspace| {
                    workspace.controller.revision()
                        ^ workspace.layer1_map16_revision.rotate_left(17)
                        ^ workspace.palette_revision.rotate_left(41)
                        ^ workspace.gfx_revision.rotate_left(53)
                        ^ workspace.overworld_settings_revision.rotate_left(17)
                })
            },
            |workspace| workspace.controller.revision(),
        );
        let key = (
            revision,
            self.map16_page,
            if is_main {
                self.composed_map | (usize::from(self.special_world_palette) << 8)
            } else {
                0
            },
        );
        if self.map16_rendered_key == Some(key) {
            return;
        }
        let (page, graphics, palette) = if let Some(workspace) = self.workspace.as_ref() {
            let Some(page) = workspace.assets.map16.set.pages.get(self.map16_page) else {
                self.map16_texture = None;
                self.map16_rendered_key = Some(key);
                return;
            };
            (
                page.clone(),
                workspace.assets.graphics.clone(),
                lm_graphics::PaletteInterchangeFile {
                    source_palette: workspace.slot,
                    palette: workspace.controller.data().palette.clone(),
                },
            )
        } else if let Some(workspace) = self.main_layer2_workspace.as_ref() {
            let normalized = overworld_editor_render::normalized_overworld_layer1_map16(
                &workspace.layer1_map16,
                &workspace.assets.graphics,
            )
            .unwrap_or_else(|_| workspace.layer1_map16.clone());
            let Some(page) = normalized.set.pages.get(self.map16_page) else {
                self.map16_texture = None;
                self.map16_rendered_key = Some(key);
                return;
            };
            let palette =
                active_main_palette(workspace, self.composed_map, self.special_world_palette);
            (
                page.clone(),
                workspace.assets.graphics.clone(),
                lm_graphics::PaletteInterchangeFile {
                    source_palette: 0,
                    palette,
                },
            )
        } else {
            return;
        };
        let page = lm_level::Map16PageFile {
            source_page: u16::try_from(self.map16_page).unwrap_or_default(),
            page,
        };
        match crate::map16_editor_render::render_texture(context, &page, &graphics, &palette) {
            Ok(texture) => {
                self.map16_texture = Some(texture);
                self.map16_rendered_key = Some(key);
            }
            Err(_) => {
                self.map16_texture = None;
                self.map16_rendered_key = Some(key);
            }
        }
    }

    fn paint_to(&mut self, position: (usize, usize)) {
        let Some(tile) = self.brush_tile() else {
            return;
        };
        let cells = grid_line(self.paint_anchor.unwrap_or(position), position);
        self.paint_anchor = Some(position);
        let layer = self.layer_id();
        let edits = stroke_edits(layer, &cells, tile, |x, y| self.current_tile(layer, x, y));
        if edits.is_empty() {
            return;
        }
        let capture_undo = !self.brush_undo_captured;
        self.apply_many_with_undo(&edits, capture_undo);
        if capture_undo {
            self.brush_undo_captured = true;
        }
    }

    fn paint_rectangle_to(&mut self, position: (usize, usize)) {
        let Some(tile) = self.brush_tile() else {
            return;
        };
        let start = self.paint_anchor.take().unwrap_or(position);
        let cells = rectangle_cells(start, position);
        let layer = self.layer_id();
        let edits = stroke_edits(layer, &cells, tile, |x, y| self.current_tile(layer, x, y));
        self.apply_many(&edits);
    }

    fn fill_at(&mut self, position: (usize, usize)) {
        let Some(tile) = self.brush_tile() else {
            return;
        };
        let layer = self.layer_id();
        let (width, height, source) = if let Some(workspace) = self.workspace.as_ref() {
            let shape = workspace.profiled.profile.overworld_shape;
            let source = match layer {
                OverworldLayerId::Layer1 => &workspace.controller.data().layers.layer1.tiles,
                OverworldLayerId::Layer2 => &workspace.controller.data().layers.layer2.tiles,
            };
            (shape.width, shape.height, source.as_slice())
        } else if let Some(workspace) = self.main_layer2_workspace.as_ref() {
            if layer == OverworldLayerId::Layer1 {
                (
                    workspace.layer1.width,
                    workspace.layer1.height,
                    workspace.layer1.tiles.as_slice(),
                )
            } else {
                let layer = workspace.controller.layer();
                (layer.width, layer.height, layer.tiles.as_slice())
            }
        } else {
            return;
        };
        let cells = flood_fill_cells(width, height, source, position);
        let edits = stroke_edits(layer, &cells, tile, |x, y| self.current_tile(layer, x, y));
        self.apply_many(&edits);
    }

    fn replace_matching_at(&mut self, position: (usize, usize)) {
        let Some(tile) = self.brush_tile() else {
            return;
        };
        let layer = self.layer_id();
        let (width, height, source) = if let Some(workspace) = self.workspace.as_ref() {
            let shape = workspace.profiled.profile.overworld_shape;
            let source = match layer {
                OverworldLayerId::Layer1 => &workspace.controller.data().layers.layer1.tiles,
                OverworldLayerId::Layer2 => &workspace.controller.data().layers.layer2.tiles,
            };
            (shape.width, shape.height, source.clone())
        } else if let Some(workspace) = self.main_layer2_workspace.as_ref() {
            if layer == OverworldLayerId::Layer1 {
                (
                    workspace.layer1.width,
                    workspace.layer1.height,
                    workspace.layer1.tiles.clone(),
                )
            } else {
                let source = workspace.controller.layer();
                (source.width, source.height, source.tiles.clone())
            }
        } else {
            return;
        };
        let cells = matching_tile_cells(width, height, &source, position);
        if cells.is_empty() {
            self.error = Some("replace source is outside the active overworld plane".into());
            return;
        }
        let edits = stroke_edits(layer, &cells, tile, |x, y| self.current_tile(layer, x, y));
        self.apply_many(&edits);
    }

    fn brush_tile(&mut self) -> Option<u16> {
        let text = if self.active_tile.is_empty() {
            &self.tile
        } else {
            &self.active_tile
        };
        match level_editor_forms::parse_hex_u16(text, "overworld tile") {
            Ok(tile) => Some(tile),
            Err(error) => {
                self.error = Some(error);
                self.paint_anchor = None;
                None
            }
        }
    }

    fn current_tile(&self, layer: OverworldLayerId, x: usize, y: usize) -> Option<u16> {
        if let Some(workspace) = self.workspace.as_ref() {
            let shape = workspace.profiled.profile.overworld_shape;
            let index = y.checked_mul(shape.width)?.checked_add(x)?;
            return match layer {
                OverworldLayerId::Layer1 => {
                    workspace.controller.data().layers.layer1.tiles.get(index)
                }
                OverworldLayerId::Layer2 => {
                    workspace.controller.data().layers.layer2.tiles.get(index)
                }
            }
            .copied();
        }
        let workspace = self.main_layer2_workspace.as_ref()?;
        if layer == OverworldLayerId::Layer1 {
            return workspace.layer1.tile(x, y).ok();
        }
        workspace.controller.layer().tile(x, y).ok()
    }

    fn commit_controls(
        &mut self,
        ui: &mut egui::Ui,
        stale: bool,
        revision: u64,
        catalog: Option<&LocalizationCatalog>,
    ) -> Option<Command> {
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(ow_text(catalog, Key::RomOverworldAllocation));
            ui.text_edit_singleline(&mut self.search_start);
            ui.label(ow_text(catalog, Key::RomOverworldRangeSeparator));
            ui.text_edit_singleline(&mut self.search_end);
        });
        let modified = self.workspace.as_ref().is_some_and(|value| {
            value.controller.is_modified()
                || value.native_sprites.is_modified()
                || value.assets.animation_options != value.baseline_animation_options
        });
        let payloads_modified = self
            .workspace
            .as_ref()
            .is_some_and(|value| value.controller.is_modified());
        let transfer_busy = self.transfer_busy();
        if ui
            .add_enabled(
                modified && !stale && !self.manifest_loader.is_running() && !transfer_busy,
                egui::Button::new(ow_text(catalog, Key::RomOverworldCommitAll)),
            )
            .clicked()
        {
            match self.prepare_commit() {
                Ok(command) => {
                    return Some(command);
                }
                Err(error) => self.error = Some(error),
            }
        }
        if ui
            .add_enabled(
                payloads_modified && !stale && !self.manifest_loader.is_running() && !transfer_busy,
                egui::Button::new(ow_text(catalog, Key::RomOverworldCommitReclaim)),
            )
            .clicked()
        {
            if let Err(error) = self.manifest_loader.choose_and_start(revision) {
                self.error = Some(error);
            }
        }
        ui.label(ow_text(
            catalog,
            if modified {
                Key::RomOverworldStaged
            } else {
                Key::RomOverworldUnmodified
            },
        ));
        None
    }

    fn animation_option_controls(
        &mut self,
        ui: &mut egui::Ui,
        editing_blocked: bool,
        catalog: Option<&LocalizationCatalog>,
    ) -> Option<Command> {
        let workspace = self.workspace.as_mut()?;
        ui.separator();
        ui.heading(ow_text(
            catalog,
            lm_app::ExtendedUiTextKey::OverworldAnimationOptionsHeading,
        ));
        ui.add(
            egui::Slider::new(&mut self.animation_option_map, 0..=6).text(ow_text(
                catalog,
                lm_app::ExtendedUiTextKey::OverworldAnimationMapSelector,
            )),
        );
        let installed = workspace.assets.animation_options_runtime_installed;
        let layout_supported = workspace.assets.animation_options_layout_supported;
        let mut staged = workspace.controller.is_modified()
            || workspace.assets.animation_options != workspace.baseline_animation_options;
        let option = &mut workspace.assets.animation_options[self.animation_option_map];
        let before = *option;
        ui.add_enabled_ui(!editing_blocked && layout_supported, |ui| {
            ui.add_enabled_ui(installed, |ui| {
                for (label, feature) in [
                    (
                        lm_app::ExtendedUiTextKey::OverworldAnimationOriginalPalette,
                        lm_graphics::ExAnimationFeature::PaletteAnimation,
                    ),
                    (
                        lm_app::ExtendedUiTextKey::OverworldAnimationOriginalTiles,
                        lm_graphics::ExAnimationFeature::VanillaAnimation,
                    ),
                    (
                        lm_app::ExtendedUiTextKey::OverworldAnimationGlobalFeature,
                        lm_graphics::ExAnimationFeature::GlobalExAnimation,
                    ),
                    (
                        lm_app::ExtendedUiTextKey::OverworldAnimationMapFeature,
                        lm_graphics::ExAnimationFeature::LevelExAnimation,
                    ),
                ] {
                    let mut enabled = option.features.enabled(feature);
                    if ui.checkbox(&mut enabled, ow_text(catalog, label)).changed() {
                        option.features.set_enabled(feature, enabled);
                    }
                }
            });
            ui.checkbox(
                &mut option.original_lightning,
                ow_text(
                    catalog,
                    lm_app::ExtendedUiTextKey::OverworldAnimationOriginalLightning,
                ),
            );
        });
        if !layout_supported {
            ui.small(ow_text(
                catalog,
                lm_app::ExtendedUiTextKey::OverworldAnimationOptionsUnsupported,
            ));
        } else if !installed {
            ui.small(ow_text(
                catalog,
                lm_app::ExtendedUiTextKey::OverworldAnimationRuntimeRequired,
            ));
        }
        if *option != before {
            staged = true;
            self.rendered_key = None;
            self.texture = None;
        }
        if !installed
            && layout_supported
            && ui
                .add_enabled(
                    !editing_blocked && !staged,
                    egui::Button::new(ow_text(
                        catalog,
                        lm_app::ExtendedUiTextKey::OverworldAnimationInstallRuntime,
                    )),
                )
                .on_hover_text(ow_text(
                    catalog,
                    lm_app::ExtendedUiTextKey::OverworldAnimationInstallRuntimeNotice,
                ))
                .clicked()
        {
            match self.prepare_animation_runtime_install() {
                Ok(command) => return Some(command),
                Err(error) => self.error = Some(error),
            }
        }
        if !installed && staged {
            ui.small(ow_text(
                catalog,
                lm_app::ExtendedUiTextKey::OverworldAnimationInstallBlocked,
            ));
        }
        None
    }

    fn apply(&mut self, edit: OverworldControllerEdit) {
        self.apply_many(&[edit]);
    }

    fn apply_many(&mut self, edits: &[OverworldControllerEdit]) {
        self.apply_many_with_undo(edits, true);
    }

    fn apply_many_with_undo(&mut self, edits: &[OverworldControllerEdit], capture_undo: bool) {
        if edits.is_empty() {
            return;
        }
        if self.transfer_busy() {
            self.error = Some("overworld editing is disabled during file transfer".into());
            return;
        }
        let result = if let Some(workspace) = self.workspace.as_mut() {
            workspace
                .controller
                .apply_edits(edits)
                .map_err(|error| error.to_string())
        } else if let Some(workspace) = self.main_layer2_workspace.as_mut() {
            if edits.iter().all(|edit| {
                matches!(
                    edit,
                    OverworldControllerEdit::SetLayerTile {
                        layer: OverworldLayerId::Layer1,
                        ..
                    }
                )
            }) {
                let mut staged = workspace.layer1.clone();
                let result = edits.iter().try_for_each(|edit| {
                    let OverworldControllerEdit::SetLayerTile { x, y, tile, .. } = edit else {
                        unreachable!()
                    };
                    if *tile > 0x00ff {
                        return Err(format!(
                            "vanilla overworld Layer 1 tile {tile:04X} exceeds $FF"
                        ));
                    }
                    staged
                        .set_tile(*x, *y, *tile)
                        .map(|_| ())
                        .map_err(|error| error.to_string())
                });
                if result.is_ok() && staged != workspace.layer1 {
                    if capture_undo {
                        push_main_undo(workspace);
                    }
                    workspace.layer1 = staged;
                    workspace.layer1_revision = workspace.layer1_revision.wrapping_add(1);
                }
                result
            } else {
                let snapshot = capture_undo.then(|| snapshot_main_workspace(workspace));
                let before_rev = workspace.controller.edit_revision();
                let result = workspace
                    .controller
                    .apply_edits(edits)
                    .map_err(|error| error.to_string());
                if result.is_ok()
                    && workspace.controller.edit_revision() != before_rev
                    && let Some(snapshot) = snapshot
                {
                    push_main_undo_snapshot(workspace, snapshot);
                }
                result
            }
        } else {
            self.error = Some("overworld workspace is closed".into());
            return;
        };
        if let Err(error) = result {
            self.error = Some(error);
        } else {
            self.invalidate();
        }
    }

    fn undo_main_overworld(&mut self) {
        let Some(workspace) = self.main_layer2_workspace.as_mut() else {
            return;
        };
        let Some(previous) = workspace.undo_stack.pop() else {
            return;
        };
        let current = snapshot_main_workspace(workspace);
        if workspace.controller.replace_layer(previous.layer2).is_ok() {
            if workspace.layer1 != previous.layer1 {
                workspace.layer1 = previous.layer1;
                workspace.layer1_revision = workspace.layer1_revision.wrapping_add(1);
            }
            if workspace.paths != previous.paths {
                workspace.paths = previous.paths;
                workspace.paths_revision = workspace.paths_revision.wrapping_add(1);
            }
            if workspace.layer1_map16 != previous.layer1_map16 {
                workspace.layer1_map16 = previous.layer1_map16;
                workspace.layer1_map16_revision = workspace.layer1_map16_revision.wrapping_add(1);
            }
            if workspace.player_starts != previous.player_starts {
                workspace.player_starts = previous.player_starts;
                workspace.player_starts_revision = workspace.player_starts_revision.wrapping_add(1);
            }
            if workspace.warps != previous.warps {
                workspace.warps = previous.warps;
                workspace.warps_revision = workspace.warps_revision.wrapping_add(1);
                let max_warp = workspace
                    .warps
                    .as_ref()
                    .map_or(0, |w| w.links.len().saturating_sub(1));
                self.main_warp.index = self.main_warp.index.min(max_warp);
                self.main_warp.loaded = None;
            }
            if workspace.event_numbers != previous.event_numbers {
                workspace.event_numbers = previous.event_numbers;
                workspace.event_numbers_revision = workspace.event_numbers_revision.wrapping_add(1);
                self.level_meta_loaded = None;
            }
            if workspace.level_names != previous.level_names {
                workspace.level_names = previous.level_names;
                workspace.level_names_revision = workspace.level_names_revision.wrapping_add(1);
                self.level_meta_loaded = None;
            }
            if workspace.event_tilemaps != previous.event_tilemaps {
                workspace.event_tilemaps = previous.event_tilemaps;
                workspace.event_tilemaps_revision =
                    workspace.event_tilemaps_revision.wrapping_add(1);
                self.event_cell_loaded = None;
            }
            if workspace.special_events != previous.special_events {
                workspace.special_events = previous.special_events;
                workspace.special_events_revision =
                    workspace.special_events_revision.wrapping_add(1);
                self.special_event_loaded = None;
            }
            if workspace.messages != previous.messages {
                workspace.messages = previous.messages;
                workspace.messages_revision = workspace.messages_revision.wrapping_add(1);
                self.level_meta_loaded = None;
            }
            if workspace.palette_overrides != previous.palette_overrides
                || workspace.custom_palettes != previous.custom_palettes
            {
                workspace.palette_overrides = previous.palette_overrides;
                workspace.custom_palettes = previous.custom_palettes;
                workspace.palette_revision = workspace.palette_revision.wrapping_add(1);
            }
            if workspace.silent_events != previous.silent_events
                || workspace.silent_events_upgrade_grouped != previous.silent_events_upgrade_grouped
            {
                workspace.silent_events = previous.silent_events;
                workspace.silent_events_upgrade_grouped = previous.silent_events_upgrade_grouped;
                workspace.silent_events_revision = workspace.silent_events_revision.wrapping_add(1);
            }
            if workspace.layer2_event_tiles != previous.layer2_event_tiles {
                workspace.layer2_event_tiles = previous.layer2_event_tiles;
                workspace.layer2_event_tiles_revision =
                    workspace.layer2_event_tiles_revision.wrapping_add(1);
                self.l2_event_cell_loaded = None;
                self.l2_event_block_rendered_key = None;
            }
            if workspace.layer2_event_groups != previous.layer2_event_groups {
                workspace.layer2_event_groups = previous.layer2_event_groups;
                workspace.layer2_event_groups_revision =
                    workspace.layer2_event_groups_revision.wrapping_add(1);
            }
            let mut gfx_changed = false;
            if workspace.gfx1c_override != previous.gfx1c_override
                || workspace.gfx1d_override != previous.gfx1d_override
                || workspace.gfx1e_override != previous.gfx1e_override
                || workspace.exgfx_overrides != previous.exgfx_overrides
            {
                workspace.gfx1c_override = previous.gfx1c_override;
                workspace.gfx1d_override = previous.gfx1d_override;
                workspace.gfx1e_override = previous.gfx1e_override;
                workspace.exgfx_overrides = previous.exgfx_overrides;
                workspace.gfx_revision = workspace.gfx_revision.wrapping_add(1);
                gfx_changed = true;
            }
            if workspace.overworld_settings != previous.overworld_settings {
                workspace.overworld_settings = previous.overworld_settings;
                workspace.overworld_settings_revision =
                    workspace.overworld_settings_revision.wrapping_add(1);
                self.exgfx_form_submap = None;
                self.layer3_form_submap = None;
                gfx_changed = true;
            }
            if workspace.event_reveals != previous.event_reveals {
                workspace.event_reveals = previous.event_reveals;
                workspace.event_reveals_revision = workspace.event_reveals_revision.wrapping_add(1);
                self.event_reveal_loaded = None;
            }
            if let (Some(sprites), Some(prev_table)) = (
                workspace.native_sprites.as_mut(),
                previous.native_sprites_table,
            ) && *sprites.table() != prev_table
                && sprites.replace_table(prev_table).is_ok()
            {
                workspace.native_sprites_revision =
                    workspace.native_sprites_revision.wrapping_add(1);
                self.native_sprite_selection.clear();
            }
            if workspace.assets.animation_options != previous.animation_options {
                workspace.assets.animation_options = previous.animation_options;
                workspace.animation_options_revision =
                    workspace.animation_options_revision.wrapping_add(1);
            }
            if workspace.assets.submap_exanimations != previous.submap_exanimations {
                workspace.assets.submap_exanimations = previous.submap_exanimations;
                workspace.submap_exanimations_revision =
                    workspace.submap_exanimations_revision.wrapping_add(1);
                self.main_exanim_slot_loaded = None;
            }
            if workspace.overworld_music != previous.overworld_music {
                workspace.overworld_music = previous.overworld_music;
                workspace.overworld_music_revision =
                    workspace.overworld_music_revision.wrapping_add(1);
            }
            if workspace.gameplay_options != previous.gameplay_options {
                workspace.gameplay_options = previous.gameplay_options;
                workspace.gameplay_options_revision =
                    workspace.gameplay_options_revision.wrapping_add(1);
                self.ghost_events_loaded = false;
            }
            if gfx_changed {
                sync_main_gfx_overrides(workspace, self.composed_map);
            }
            workspace.redo_stack.push(current);
            if workspace.redo_stack.len() > MAIN_OVERWORLD_UNDO_LIMIT {
                workspace.redo_stack.remove(0);
            }
            let max_path = workspace.paths.links.len().saturating_sub(1);
            self.main_path.index = self.main_path.index.min(max_path);
            self.main_path.loaded = None;
            self.paint_anchor = None;
            self.brush_undo_captured = false;
            self.direct_tile_rendered_map = None;
            self.load_main_path_link();
            self.load_main_warp_link();
            self.invalidate();
        }
    }

    fn redo_main_overworld(&mut self) {
        let Some(workspace) = self.main_layer2_workspace.as_mut() else {
            return;
        };
        let Some(next) = workspace.redo_stack.pop() else {
            return;
        };
        let current = snapshot_main_workspace(workspace);
        if workspace.controller.replace_layer(next.layer2).is_ok() {
            if workspace.layer1 != next.layer1 {
                workspace.layer1 = next.layer1;
                workspace.layer1_revision = workspace.layer1_revision.wrapping_add(1);
            }
            if workspace.paths != next.paths {
                workspace.paths = next.paths;
                workspace.paths_revision = workspace.paths_revision.wrapping_add(1);
            }
            if workspace.layer1_map16 != next.layer1_map16 {
                workspace.layer1_map16 = next.layer1_map16;
                workspace.layer1_map16_revision = workspace.layer1_map16_revision.wrapping_add(1);
            }
            if workspace.player_starts != next.player_starts {
                workspace.player_starts = next.player_starts;
                workspace.player_starts_revision = workspace.player_starts_revision.wrapping_add(1);
            }
            if workspace.warps != next.warps {
                workspace.warps = next.warps;
                workspace.warps_revision = workspace.warps_revision.wrapping_add(1);
                let max_warp = workspace
                    .warps
                    .as_ref()
                    .map_or(0, |w| w.links.len().saturating_sub(1));
                self.main_warp.index = self.main_warp.index.min(max_warp);
                self.main_warp.loaded = None;
            }
            if workspace.event_numbers != next.event_numbers {
                workspace.event_numbers = next.event_numbers;
                workspace.event_numbers_revision = workspace.event_numbers_revision.wrapping_add(1);
                self.level_meta_loaded = None;
            }
            if workspace.level_names != next.level_names {
                workspace.level_names = next.level_names;
                workspace.level_names_revision = workspace.level_names_revision.wrapping_add(1);
                self.level_meta_loaded = None;
            }
            if workspace.event_tilemaps != next.event_tilemaps {
                workspace.event_tilemaps = next.event_tilemaps;
                workspace.event_tilemaps_revision =
                    workspace.event_tilemaps_revision.wrapping_add(1);
                self.event_cell_loaded = None;
            }
            if workspace.special_events != next.special_events {
                workspace.special_events = next.special_events;
                workspace.special_events_revision =
                    workspace.special_events_revision.wrapping_add(1);
                self.special_event_loaded = None;
            }
            if workspace.messages != next.messages {
                workspace.messages = next.messages;
                workspace.messages_revision = workspace.messages_revision.wrapping_add(1);
                self.level_meta_loaded = None;
            }
            if workspace.palette_overrides != next.palette_overrides
                || workspace.custom_palettes != next.custom_palettes
            {
                workspace.palette_overrides = next.palette_overrides;
                workspace.custom_palettes = next.custom_palettes;
                workspace.palette_revision = workspace.palette_revision.wrapping_add(1);
            }
            if workspace.silent_events != next.silent_events
                || workspace.silent_events_upgrade_grouped != next.silent_events_upgrade_grouped
            {
                workspace.silent_events = next.silent_events;
                workspace.silent_events_upgrade_grouped = next.silent_events_upgrade_grouped;
                workspace.silent_events_revision = workspace.silent_events_revision.wrapping_add(1);
            }
            if workspace.layer2_event_tiles != next.layer2_event_tiles {
                workspace.layer2_event_tiles = next.layer2_event_tiles;
                workspace.layer2_event_tiles_revision =
                    workspace.layer2_event_tiles_revision.wrapping_add(1);
                self.l2_event_cell_loaded = None;
                self.l2_event_block_rendered_key = None;
            }
            if workspace.layer2_event_groups != next.layer2_event_groups {
                workspace.layer2_event_groups = next.layer2_event_groups;
                workspace.layer2_event_groups_revision =
                    workspace.layer2_event_groups_revision.wrapping_add(1);
            }
            let mut gfx_changed = false;
            if workspace.gfx1c_override != next.gfx1c_override
                || workspace.gfx1d_override != next.gfx1d_override
                || workspace.gfx1e_override != next.gfx1e_override
                || workspace.exgfx_overrides != next.exgfx_overrides
            {
                workspace.gfx1c_override = next.gfx1c_override;
                workspace.gfx1d_override = next.gfx1d_override;
                workspace.gfx1e_override = next.gfx1e_override;
                workspace.exgfx_overrides = next.exgfx_overrides;
                workspace.gfx_revision = workspace.gfx_revision.wrapping_add(1);
                gfx_changed = true;
            }
            if workspace.overworld_settings != next.overworld_settings {
                workspace.overworld_settings = next.overworld_settings;
                workspace.overworld_settings_revision =
                    workspace.overworld_settings_revision.wrapping_add(1);
                self.exgfx_form_submap = None;
                self.layer3_form_submap = None;
                gfx_changed = true;
            }
            if workspace.event_reveals != next.event_reveals {
                workspace.event_reveals = next.event_reveals;
                workspace.event_reveals_revision = workspace.event_reveals_revision.wrapping_add(1);
                self.event_reveal_loaded = None;
            }
            if let (Some(sprites), Some(next_table)) =
                (workspace.native_sprites.as_mut(), next.native_sprites_table)
                && *sprites.table() != next_table
                && sprites.replace_table(next_table).is_ok()
            {
                workspace.native_sprites_revision =
                    workspace.native_sprites_revision.wrapping_add(1);
                self.native_sprite_selection.clear();
            }
            if workspace.assets.animation_options != next.animation_options {
                workspace.assets.animation_options = next.animation_options;
                workspace.animation_options_revision =
                    workspace.animation_options_revision.wrapping_add(1);
            }
            if workspace.assets.submap_exanimations != next.submap_exanimations {
                workspace.assets.submap_exanimations = next.submap_exanimations;
                workspace.submap_exanimations_revision =
                    workspace.submap_exanimations_revision.wrapping_add(1);
                self.main_exanim_slot_loaded = None;
            }
            if workspace.overworld_music != next.overworld_music {
                workspace.overworld_music = next.overworld_music;
                workspace.overworld_music_revision =
                    workspace.overworld_music_revision.wrapping_add(1);
            }
            if workspace.gameplay_options != next.gameplay_options {
                workspace.gameplay_options = next.gameplay_options;
                workspace.gameplay_options_revision =
                    workspace.gameplay_options_revision.wrapping_add(1);
                self.ghost_events_loaded = false;
            }
            if gfx_changed {
                sync_main_gfx_overrides(workspace, self.composed_map);
            }
            workspace.undo_stack.push(current);
            if workspace.undo_stack.len() > MAIN_OVERWORLD_UNDO_LIMIT {
                workspace.undo_stack.remove(0);
            }
            let max_path = workspace.paths.links.len().saturating_sub(1);
            self.main_path.index = self.main_path.index.min(max_path);
            self.main_path.loaded = None;
            self.paint_anchor = None;
            self.brush_undo_captured = false;
            self.direct_tile_rendered_map = None;
            self.load_main_path_link();
            self.load_main_warp_link();
            self.invalidate();
        }
    }

    fn handle_main_overworld_shortcuts(&mut self, context: &egui::Context) {
        let mut undo = false;
        let mut redo = false;
        let mut copy = false;
        let mut cut = false;
        let mut paste = false;
        let mut clear_sel_tiles = false;
        let mut clear_selection = false;
        let mut flip_h = false;
        let mut flip_v = false;
        let mut toggle_layer = false;
        let mut toggle_grid = false;
        let mut toggle_anim = false;
        let mut select_all_sprites = false;
        let mut tool = None;
        context.input(|input| {
            let cmd = input.modifiers.command || input.modifiers.ctrl;
            let shift = input.modifiers.shift;
            if cmd && input.key_pressed(egui::Key::Z) {
                if shift {
                    redo = true;
                } else {
                    undo = true;
                }
                return;
            }
            if cmd && input.key_pressed(egui::Key::Y) {
                redo = true;
                return;
            }
            if cmd && input.key_pressed(egui::Key::A) {
                select_all_sprites = true;
                return;
            }
            if cmd && input.key_pressed(egui::Key::C) {
                copy = true;
                return;
            }
            if cmd && input.key_pressed(egui::Key::X) {
                cut = true;
                return;
            }
            if cmd && input.key_pressed(egui::Key::V) {
                paste = true;
                return;
            }
            if cmd || input.modifiers.alt {
                return;
            }
            if input.key_pressed(egui::Key::Num1) {
                tool = Some(MapPaintTool::Select);
            } else if input.key_pressed(egui::Key::Num2) {
                tool = Some(MapPaintTool::Brush);
            } else if input.key_pressed(egui::Key::Num3) {
                tool = Some(MapPaintTool::Rectangle);
            } else if input.key_pressed(egui::Key::Num4) {
                tool = Some(MapPaintTool::Fill);
            } else if input.key_pressed(egui::Key::Num5) {
                tool = Some(MapPaintTool::Replace);
            } else if input.key_pressed(egui::Key::Num6) {
                tool = Some(MapPaintTool::Marquee);
            } else if input.key_pressed(egui::Key::Num7) {
                tool = Some(MapPaintTool::NativeSprite);
            } else if input.key_pressed(egui::Key::L) {
                toggle_layer = true;
            } else if input.key_pressed(egui::Key::G) {
                toggle_grid = true;
            } else if input.key_pressed(egui::Key::H) {
                flip_h = true;
            } else if input.key_pressed(egui::Key::V) {
                flip_v = true;
            } else if input.key_pressed(egui::Key::Space) {
                toggle_anim = true;
            } else if input.key_pressed(egui::Key::Delete)
                || input.key_pressed(egui::Key::Backspace)
            {
                clear_sel_tiles = true;
            } else if input.key_pressed(egui::Key::Escape) {
                clear_selection = true;
            }
        });
        if undo {
            self.undo_main_overworld();
        } else if redo {
            self.redo_main_overworld();
        } else if select_all_sprites && self.paint_tool == MapPaintTool::NativeSprite {
            let map = self.composed_map.min(6);
            if let Some(count) = self
                .main_layer2_workspace
                .as_ref()
                .and_then(|w| w.native_sprites.as_ref())
                .and_then(|s| s.table().maps.get(map))
                .map(Vec::len)
            {
                self.native_sprite.map = map;
                self.native_sprite_selection = (0..count).collect();
            }
        } else if copy {
            self.copy_marquee_selection();
        } else if cut {
            self.copy_marquee_selection();
            self.clear_marquee_selection();
        } else if paste {
            self.paste_tile_clipboard();
        } else if let Some(next_tool) = tool {
            self.paint_tool = next_tool;
            self.paint_anchor = None;
        } else if toggle_layer {
            if self.layer == 0 {
                self.layer = 1;
                self.x = (self.x * 2).min(127);
                self.y = (self.y * 2).min(63);
            } else {
                self.layer = 0;
                self.x = (self.x / 2).min(63);
                self.y = (self.y / 2).min(31);
            }
            self.paint_anchor = None;
            self.tile_selection = None;
            self.loaded = None;
            self.rendered_key = None;
        } else if toggle_grid {
            self.show_grid = !self.show_grid;
        } else if flip_h {
            self.flip_active_or_selection(true);
        } else if flip_v {
            self.flip_active_or_selection(false);
        } else if toggle_anim {
            self.animation_preview_paused = !self.animation_preview_paused;
            self.animation_preview_origin = None;
            self.rendered_key = None;
        } else if clear_sel_tiles {
            if self.paint_tool == MapPaintTool::NativeSprite {
                if let Err(error) = self.delete_main_sprite_selection() {
                    self.error = Some(error);
                }
            } else if self.paint_tool == MapPaintTool::Layer2EventTile
                && let Some(idx) = self.l2_event_selected_placement.take()
                && let Some(workspace) = self.main_layer2_workspace.as_mut()
                && let Some(groups) = workspace.layer2_event_groups.as_ref()
                && let Some(list) = groups.events.get(self.l2_event_active_event)
                && idx < list.len()
            {
                let mut updated = groups.clone();
                updated.events[self.l2_event_active_event].remove(idx);
                push_main_undo(workspace);
                workspace.layer2_event_groups = Some(updated);
                workspace.layer2_event_groups_revision =
                    workspace.layer2_event_groups_revision.wrapping_add(1);
                self.rendered_key = None;
            } else {
                self.clear_marquee_selection();
            }
        } else if clear_selection {
            self.tile_selection = None;
            self.tile_clipboard = None;
            self.paint_anchor = None;
            self.native_sprite_selection.clear();
            self.native_sprite_marquee = None;
            self.native_sprite_drag = None;
            self.l2_event_selected_placement = None;
            self.l2_event_dragging_placement = None;
        }
    }

    fn copy_marquee_selection(&mut self) {
        let Some(selection) = self.tile_selection else {
            return;
        };
        let layer_id = if selection.layer == 0 {
            OverworldLayerId::Layer1
        } else {
            OverworldLayerId::Layer2
        };
        let ((x0, y0), (x1, y1)) = selection.bounds();
        let width = x1 - x0 + 1;
        let height = y1 - y0 + 1;
        let mut tiles = Vec::with_capacity(width * height);
        for y in y0..=y1 {
            for x in x0..=x1 {
                tiles.push(self.current_tile(layer_id, x, y).unwrap_or(0));
            }
        }
        self.tile_clipboard = Some(TileClipboard {
            layer: selection.layer,
            width,
            height,
            tiles,
        });
    }

    fn clear_marquee_selection(&mut self) {
        let Some(selection) = self.tile_selection else {
            return;
        };
        let layer_id = if selection.layer == 0 {
            OverworldLayerId::Layer1
        } else {
            OverworldLayerId::Layer2
        };
        let ((x0, y0), (x1, y1)) = selection.bounds();
        let mut edits = Vec::new();
        for y in y0..=y1 {
            for x in x0..=x1 {
                if self.current_tile(layer_id, x, y) != Some(0) {
                    edits.push(OverworldControllerEdit::SetLayerTile {
                        layer: layer_id,
                        x,
                        y,
                        tile: 0,
                    });
                }
            }
        }
        self.apply_many(&edits);
    }

    fn paste_tile_clipboard(&mut self) {
        let Some(clipboard) = self.tile_clipboard.clone() else {
            return;
        };
        if clipboard.layer != self.layer {
            self.error = Some("switch to the copied layer before pasting".into());
            return;
        }
        let (max_w, max_h, layer_id) = if self.layer == 0 {
            (64usize, 32usize, OverworldLayerId::Layer1)
        } else {
            (128usize, 64usize, OverworldLayerId::Layer2)
        };
        let (ox, oy) = self.hover_cell.unwrap_or((self.x, self.y));
        let mut edits = Vec::new();
        let mut max_px = ox;
        let mut max_py = oy;
        for dy in 0..clipboard.height {
            let py = oy + dy;
            if py >= max_h {
                continue;
            }
            for dx in 0..clipboard.width {
                let px = ox + dx;
                if px >= max_w {
                    continue;
                }
                let tile = clipboard.tiles[dy * clipboard.width + dx];
                max_px = max_px.max(px);
                max_py = max_py.max(py);
                if self.current_tile(layer_id, px, py) != Some(tile) {
                    edits.push(OverworldControllerEdit::SetLayerTile {
                        layer: layer_id,
                        x: px,
                        y: py,
                        tile,
                    });
                }
            }
        }
        self.apply_many(&edits);
        if ox < max_w && oy < max_h {
            self.tile_selection = Some(TileSelection {
                layer: self.layer,
                anchor: (ox, oy),
                current: (max_px, max_py),
            });
        }
    }

    fn flip_active_or_selection(&mut self, horizontal: bool) {
        let flip_bit = if horizontal { 0x4000_u16 } else { 0x8000_u16 };
        if let Some(selection) = self.tile_selection
            && selection.layer == self.layer
        {
            let layer_id = if selection.layer == 0 {
                OverworldLayerId::Layer1
            } else {
                OverworldLayerId::Layer2
            };
            let ((x0, y0), (x1, y1)) = selection.bounds();
            let width = x1 - x0 + 1;
            let height = y1 - y0 + 1;
            let mut snapshot = Vec::with_capacity(width * height);
            for y in y0..=y1 {
                for x in x0..=x1 {
                    snapshot.push(self.current_tile(layer_id, x, y).unwrap_or(0));
                }
            }
            let mut edits = Vec::with_capacity(width * height);
            for dy in 0..height {
                for dx in 0..width {
                    let sx = if horizontal { width - 1 - dx } else { dx };
                    let sy = if horizontal { dy } else { height - 1 - dy };
                    let mut tile = snapshot[sy * width + sx];
                    if selection.layer == 1 {
                        tile ^= flip_bit;
                    }
                    let px = x0 + dx;
                    let py = y0 + dy;
                    if self.current_tile(layer_id, px, py) != Some(tile) {
                        edits.push(OverworldControllerEdit::SetLayerTile {
                            layer: layer_id,
                            x: px,
                            y: py,
                            tile,
                        });
                    }
                }
            }
            self.apply_many(&edits);
            return;
        }
        if self.layer == 1
            && let Some(tile) = self.brush_tile()
        {
            let flipped = format!("{:04X}", tile ^ flip_bit);
            self.active_tile = flipped.clone();
            self.tile = flipped;
        }
    }

    fn transfer_busy(&self) -> bool {
        self.transfer_loader.is_running() || self.transfer_persistence.is_running()
    }

    fn load_tile(&mut self) {
        let Some(workspace) = &self.workspace else {
            return;
        };
        let key = (
            workspace.controller.revision(),
            0_u64,
            self.layer,
            self.x,
            self.y,
        );
        if self.loaded == Some(key) {
            return;
        }
        let shape = workspace.profiled.profile.overworld_shape;
        self.x = self.x.min(shape.width.saturating_sub(1));
        self.y = self.y.min(shape.height.saturating_sub(1));
        let tiles = if self.layer == 0 {
            &workspace.controller.data().layers.layer1.tiles
        } else {
            &workspace.controller.data().layers.layer2.tiles
        };
        if let Some(tile) = tiles.get(self.y * shape.width + self.x) {
            self.tile = format!("{tile:04X}");
            let page = usize::from(*tile) / lm_level::Map16Page::TILE_COUNT;
            if page != self.map16_page {
                self.map16_page = page;
                self.map16_rendered_key = None;
            }
        }
        self.loaded = Some((
            workspace.controller.revision(),
            0_u64,
            self.layer,
            self.x,
            self.y,
        ));
    }

    fn load_main_layer2_tile(&mut self) {
        let Some(workspace) = self.main_layer2_workspace.as_ref() else {
            return;
        };
        let edit_tag =
            workspace.controller.edit_revision() ^ workspace.layer1_revision.rotate_left(32);
        let key = (
            workspace.controller.revision(),
            edit_tag,
            self.layer,
            self.x,
            self.y,
        );
        if self.loaded == Some(key) {
            return;
        }
        let tile = if self.layer == 0 {
            self.x = self.x.min(workspace.layer1.width.saturating_sub(1));
            self.y = self.y.min(workspace.layer1.height.saturating_sub(1));
            workspace.layer1.tile(self.x, self.y).ok()
        } else {
            let layer = workspace.controller.layer();
            self.x = self.x.min(layer.width.saturating_sub(1));
            self.y = self.y.min(layer.height.saturating_sub(1));
            layer.tile(self.x, self.y).ok()
        };
        if let Some(tile) = tile {
            self.tile = format!("{tile:04X}");
            if self.paint_tool == MapPaintTool::Select || self.active_tile.is_empty() {
                self.active_tile = self.tile.clone();
            }
            if self.layer == 0 {
                if let Some(level) = vanilla_overworld_level_for_tile(tile) {
                    self.level_node = format!("{level:03X}");
                }
            } else {
                self.direct_tile_palette = usize::from(lm_level::Subtile(tile).palette());
            }
            let page = usize::from(tile) / lm_level::Map16Page::TILE_COUNT;
            if page != self.map16_page {
                self.map16_page = page;
                self.map16_rendered_key = None;
            }
        }
        self.loaded = Some((
            workspace.controller.revision(),
            edit_tag,
            self.layer,
            self.x,
            self.y,
        ));
    }

    fn layer_id(&self) -> OverworldLayerId {
        if self.layer == 0 {
            OverworldLayerId::Layer1
        } else {
            OverworldLayerId::Layer2
        }
    }

    fn invalidate(&mut self) {
        self.loaded = None;
        self.rendered_key = None;
        self.raw_rendered_key = None;
        self.map16_rendered_key = None;
        self.records.invalidate();
        self.animation.invalidate();
        self.reset_animation_preview();
    }

    fn update_animation_preview_clock(&mut self, context: &egui::Context) {
        if self.animation_preview_paused {
            return;
        }
        let seconds = context.input(|input| input.time);
        let origin = *self.animation_preview_origin.get_or_insert(seconds);
        self.animation_preview_tick =
            overworld_animation_preview_tick(seconds - origin, self.animation_preview_rate);
        context.request_repaint_after(std::time::Duration::from_secs_f64(
            self.animation_preview_rate.interval_seconds(),
        ));
    }

    fn reset_animation_preview(&mut self) {
        self.animation_preview_origin = None;
        self.animation_preview_tick = 0;
        self.animation_preview_triggers = lm_graphics::ExAnimationTriggerPreviewState::default();
        self.animation_preview_events_passed.clear();
        self.animation_preview_events_passed.resize(256, false);
        if let Some(animation) = self
            .workspace
            .as_ref()
            .map(|workspace| &workspace.controller.data().animation)
        {
            for index in 0..16 {
                if animation.trigger_mask & (1 << index) != 0 {
                    self.animation_preview_triggers.manual_frames[index] =
                        animation.trigger_values[index];
                    self.animation_preview_triggers.custom[index] =
                        animation.trigger_values[index] != 0;
                }
            }
        }
    }

    fn animation_preview_controls(
        &mut self,
        ui: &mut egui::Ui,
        animation: &lm_graphics::CompactExAnimation,
        catalog: Option<&LocalizationCatalog>,
    ) {
        if self.animation_preview_events_passed.len() != 256 {
            self.animation_preview_events_passed.resize(256, false);
        }
        ui.group(|ui| {
            ui.label(ow_text(
                catalog,
                lm_app::ExtendedUiTextKey::OverworldAnimationPreviewHeading,
            ));
            ui.horizontal(|ui| {
                let label = ow_text(
                    catalog,
                    if self.animation_preview_paused {
                        lm_app::ExtendedUiTextKey::OverworldAnimationPlay
                    } else {
                        lm_app::ExtendedUiTextKey::OverworldAnimationPause
                    },
                );
                if ui.button(label).clicked() {
                    self.animation_preview_paused = !self.animation_preview_paused;
                    if self.animation_preview_paused {
                        self.animation_preview_origin = None;
                    } else {
                        let now = ui.input(|input| input.time);
                        self.animation_preview_origin = Some(
                            now - self.animation_preview_tick as f64
                                * self.animation_preview_rate.interval_seconds(),
                        );
                    }
                }
                if ui
                    .button(ow_text(
                        catalog,
                        lm_app::ExtendedUiTextKey::OverworldAnimationReset,
                    ))
                    .clicked()
                {
                    self.reset_animation_preview();
                    self.rendered_key = None;
                }
                if ui
                    .add_enabled(
                        self.animation_preview_paused,
                        egui::Button::new(ow_text(
                            catalog,
                            lm_app::ExtendedUiTextKey::OverworldAnimationStepTimer,
                        )),
                    )
                    .clicked()
                {
                    self.animation_preview_tick = self.animation_preview_tick.saturating_add(1);
                    self.rendered_key = None;
                }
                ui.monospace(
                    ow_text(
                        catalog,
                        lm_app::ExtendedUiTextKey::OverworldAnimationPhaseTick,
                    )
                    .replace(
                        "{phase}",
                        &format!(
                            "{:X}",
                            self.animation_preview_tick
                                .saturating_mul(self.animation_preview_rate.substeps_per_tick())
                                & 7
                        ),
                    )
                    .replace("{tick}", &self.animation_preview_tick.to_string()),
                );
                egui::ComboBox::from_id_salt("overworld-animation-preview-rate")
                    .selected_text(ow_text(catalog, self.animation_preview_rate.label_key()))
                    .show_ui(ui, |ui| {
                        for rate in OverworldAnimationRate::ALL {
                            if ui
                                .selectable_value(
                                    &mut self.animation_preview_rate,
                                    rate,
                                    ow_text(catalog, rate.label_key()),
                                )
                                .changed()
                            {
                                self.animation_preview_origin = None;
                                self.animation_preview_tick = 0;
                                self.rendered_key = None;
                            }
                        }
                    });
            });
            let substep_unit = if self.animation_preview_rate.substeps_per_tick() == 1 {
                Key::RomOverworldAnimationSubstep
            } else {
                Key::RomOverworldAnimationSubsteps
            };
            ui.small(
                ow_text(
                    catalog,
                    lm_app::ExtendedUiTextKey::OverworldAnimationTimerNotice,
                )
                .replace(
                    "{count}",
                    &self.animation_preview_rate.substeps_per_tick().to_string(),
                )
                .replace("{unit}", &ow_text(catalog, substep_unit)),
            );
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("overworld-preview-trigger-kind")
                    .selected_text(match self.animation_preview_trigger_kind {
                        0 => ow_text(catalog, lm_app::ExtendedUiTextKey::OverworldAnimationCustom),
                        1 => ow_text(
                            catalog,
                            lm_app::ExtendedUiTextKey::OverworldAnimationOneShot,
                        ),
                        _ => ow_text(
                            catalog,
                            lm_app::ExtendedUiTextKey::OverworldAnimationManualFrame,
                        ),
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.animation_preview_trigger_kind,
                            0,
                            ow_text(catalog, lm_app::ExtendedUiTextKey::OverworldAnimationCustom),
                        );
                        ui.selectable_value(
                            &mut self.animation_preview_trigger_kind,
                            1,
                            ow_text(
                                catalog,
                                lm_app::ExtendedUiTextKey::OverworldAnimationOneShot,
                            ),
                        );
                        ui.selectable_value(
                            &mut self.animation_preview_trigger_kind,
                            2,
                            ow_text(
                                catalog,
                                lm_app::ExtendedUiTextKey::OverworldAnimationManualFrame,
                            ),
                        );
                    });
                let maximum = if self.animation_preview_trigger_kind == 1 {
                    31
                } else {
                    15
                };
                self.animation_preview_trigger_index =
                    self.animation_preview_trigger_index.min(maximum);
                ui.add(
                    egui::DragValue::new(&mut self.animation_preview_trigger_index)
                        .range(0..=maximum)
                        .prefix(ow_text(catalog, Key::RomOverworldAnimationTriggerPrefix)),
                );
                let changed = match self.animation_preview_trigger_kind {
                    0 => ui
                        .checkbox(
                            &mut self.animation_preview_triggers.custom
                                [self.animation_preview_trigger_index],
                            ow_text(catalog, lm_app::ExtendedUiTextKey::OverworldAnimationActive),
                        )
                        .changed(),
                    1 => ui
                        .checkbox(
                            &mut self.animation_preview_triggers.one_shot
                                [self.animation_preview_trigger_index],
                            ow_text(catalog, lm_app::ExtendedUiTextKey::OverworldAnimationActive),
                        )
                        .changed(),
                    _ => ui
                        .add(
                            egui::DragValue::new(
                                &mut self.animation_preview_triggers.manual_frames
                                    [self.animation_preview_trigger_index],
                            )
                            .range(0..=u8::MAX)
                            .prefix(ow_text(
                                catalog,
                                Key::RomOverworldAnimationManualFramePrefix,
                            )),
                        )
                        .changed(),
                };
                if changed {
                    self.rendered_key = None;
                }
            });
            ui.horizontal(|ui| {
                ui.add(
                    egui::DragValue::new(&mut self.animation_preview_event)
                        .range(0..=u8::MAX as usize)
                        .prefix(ow_text(
                            catalog,
                            lm_app::ExtendedUiTextKey::OverworldAnimationEventPrefix,
                        )),
                );
                if ui
                    .checkbox(
                        &mut self.animation_preview_events_passed[self.animation_preview_event],
                        ow_text(catalog, lm_app::ExtendedUiTextKey::OverworldAnimationPassed),
                    )
                    .changed()
                {
                    self.rendered_key = None;
                }
            });
            ui.small(ow_text(
                catalog,
                lm_app::ExtendedUiTextKey::OverworldAnimationEventManualNotice,
            ));
            if animation.records.is_empty() {
                ui.small(ow_text(
                    catalog,
                    lm_app::ExtendedUiTextKey::OverworldAnimationNoRecordsNotice,
                ));
            }
        });
    }
}
