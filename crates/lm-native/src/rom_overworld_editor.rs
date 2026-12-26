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

mod commit;
mod image_import;
mod lifecycle;
mod transfer;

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
                        .hint_text(if self.layer == 0 { "0000" } else { "0000" }),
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
        if previous_panel != self.panel && self.panel != Panel::NativeSprites {
            if self.paint_tool == MapPaintTool::NativeSprite {
                self.paint_tool = MapPaintTool::Select;
            }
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

    fn composed_world_canvas(
        &mut self,
        ui: &mut egui::Ui,
        stale: bool,
        catalog: Option<&LocalizationCatalog>,
    ) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Map");
            egui::ComboBox::from_id_salt("composed-overworld-map")
                .selected_text(NATIVE_OVERWORLD_MAPS[self.composed_map].0)
                .show_ui(ui, |ui| {
                    for (map, (name, _, _)) in NATIVE_OVERWORLD_MAPS.iter().enumerate() {
                        if ui
                            .selectable_value(&mut self.composed_map, map, *name)
                            .changed()
                        {
                            self.rendered_key = None;
                            self.map16_rendered_key = None;
                            self.direct_tile_rendered_map = None;
                            self.loaded = None;
                        }
                    }
                });
            ui.separator();
            let full_label = if self.composed_map == 0 {
                "Full map"
            } else {
                "Full sheet"
            };
            if ui
                .selectable_label(self.composed_main_overview, full_label)
                .clicked()
            {
                self.composed_main_overview = !self.composed_main_overview;
                self.rendered_key = None;
            }
            if self.composed_map == 0 {
                let mut camera_changed = false;
                camera_changed |= ui
                    .add(
                        egui::Slider::new(&mut self.composed_main_camera_x, 0..=288)
                            .text("Camera X"),
                    )
                    .changed();
                camera_changed |= ui
                    .add(
                        egui::Slider::new(&mut self.composed_main_camera_y, 0..=352)
                            .text("Camera Y"),
                    )
                    .changed();
                if camera_changed {
                    self.composed_main_overview = false;
                    self.rendered_key = None;
                    self.loaded = None;
                }
            }
            if self.composed_zoom == 0.0 {
                self.composed_zoom = 1.0;
            }
            ui.add(egui::Slider::new(&mut self.composed_zoom, 0.5..=3.0).text("Zoom"));
            if ui
                .add_enabled(!self.transfer_busy(), egui::Button::new("Export PNG…"))
                .on_hover_text("Export the current overworld view (256x224 viewport or 512x512 full map) as PNG")
                .clicked()
                && let Some(path) = crate::dialogs::choose_overworld_image_save_path(self.composed_map)
            {
                match self.render_main_overworld_png().and_then(|bytes| {
                    let target = crate::persistence_worker::PersistenceTarget::save_as(path)?;
                    self.transfer_persistence
                        .start(self.composed_map as u64, target, bytes)
                }) {
                    Ok(()) => {}
                    Err(error) => self.error = Some(error),
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            let mut show_l1 = !self.hide_layer1;
            let mut show_l2 = !self.hide_layer2;
            let mut show_routes = !self.hide_routes;
            let mut show_levels = !self.hide_levels;
            let mut show_starts = !self.hide_starts;
            let mut show_warps = !self.hide_warps;
            let mut show_sprites = !self.hide_sprites;
            if ui.checkbox(&mut show_l1, "L1").changed() {
                self.hide_layer1 = !show_l1;
                self.rendered_key = None;
            }
            if ui.checkbox(&mut show_l2, "L2").changed() {
                self.hide_layer2 = !show_l2;
                self.rendered_key = None;
            }
            if !self.composed_main_overview {
                let mut show_l3 = !self.hide_layer3_border;
                if ui
                    .checkbox(&mut show_l3, "Border")
                    .on_hover_text("Show Layer 3 overworld border/HUD tilemap in 256x224 viewport")
                    .changed()
                {
                    self.hide_layer3_border = !show_l3;
                    self.rendered_key = None;
                }
            }
            if ui
                .checkbox(&mut self.show_event_tiles, "Events")
                .on_hover_text("Show Layer 1 event-reveal staging tiles ($97–$BB)")
                .changed()
            {
                self.rendered_key = None;
            }
            ui.checkbox(&mut self.show_grid, "Grid");
            if ui.checkbox(&mut show_levels, "Levels").changed() {
                self.hide_levels = !show_levels;
            }
            if ui.checkbox(&mut show_starts, "Starts").changed() {
                self.hide_starts = !show_starts;
            }
            if ui.checkbox(&mut show_routes, "Routes").changed() {
                self.hide_routes = !show_routes;
            }
            if ui.checkbox(&mut show_warps, "Warps").changed() {
                self.hide_warps = !show_warps;
            }
            if ui.checkbox(&mut show_sprites, "Sprites").changed() {
                self.hide_sprites = !show_sprites;
            }
            if ui
                .selectable_label(self.special_world_palette, "Special World")
                .on_hover_text("View & edit with Special World passed overworld palette (vanilla +0x35A or custom slots 7–13)")
                .clicked()
            {
                self.special_world_palette = !self.special_world_palette;
                self.rendered_key = None;
                self.raw_rendered_key = None;
                self.map16_rendered_key = None;
                self.direct_tile_rendered_map = None;
            }
            ui.separator();
            let anim_label = if self.animation_preview_paused {
                "Play"
            } else {
                "Pause"
            };
            if ui
                .selectable_label(!self.animation_preview_paused, anim_label)
                .on_hover_text("Toggle built-in overworld tile & palette animation (Space)")
                .clicked()
            {
                self.animation_preview_paused = !self.animation_preview_paused;
                self.animation_preview_origin = None;
                self.rendered_key = None;
            }
            egui::ComboBox::from_id_salt("main-ow-anim-rate")
                .width(56.0)
                .selected_text(match self.animation_preview_rate {
                    OverworldAnimationRate::Fps7_5 => "7.5fps",
                    OverworldAnimationRate::Fps15 => "15fps",
                    OverworldAnimationRate::Fps30 => "30fps",
                    OverworldAnimationRate::Fps60 => "60fps",
                })
                .show_ui(ui, |ui| {
                    for (rate, label) in [
                        (OverworldAnimationRate::Fps7_5, "7.5 fps"),
                        (OverworldAnimationRate::Fps15, "15 fps"),
                        (OverworldAnimationRate::Fps30, "30 fps"),
                        (OverworldAnimationRate::Fps60, "60 fps"),
                    ] {
                        if ui
                            .selectable_value(&mut self.animation_preview_rate, rate, label)
                            .changed()
                        {
                            self.animation_preview_origin = None;
                            self.rendered_key = None;
                        }
                    }
                });
            ui.separator();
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
            ui.selectable_value(&mut self.paint_tool, MapPaintTool::Marquee, "Marquee")
                .on_hover_text(
                    "Select region to Copy (Cmd/Ctrl+C), Cut (X), Paste (V), or Flip (H/V)",
                );
            ui.selectable_value(&mut self.paint_tool, MapPaintTool::NativeSprite, "Sprites")
                .on_hover_text(
                    "Select/drag/marquee overworld sprites, right-drag duplicate, Alt+RMB properties, Del remove",
                );
            ui.separator();
            ui.label(ow_text(catalog, Key::RomOverworldTileWord));
            ui.add(
                egui::TextEdit::singleline(&mut self.active_tile)
                    .desired_width(72.0)
                    .hint_text("0000"),
            );
            ui.separator();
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
            ui.selectable_value(&mut self.paint_tool, MapPaintTool::WarpSource, "Warp src")
                .on_hover_text("Click a star/pipe tile to set the selected warp link source");
            ui.selectable_value(&mut self.paint_tool, MapPaintTool::WarpDestination, "Warp dst")
                .on_hover_text("Click a 16x16 tile to set the selected warp link destination");
            ui.selectable_value(&mut self.paint_tool, MapPaintTool::EventReveal, "Event dst")
                .on_hover_text(
                    "Click canvas to move the selected event reveal 6x6 destination anchor",
                );
        });
        let Some(texture) = self.texture.clone() else {
            ui.spinner();
            return;
        };
        let overview = self.composed_main_overview;
        let frame_size = if overview { [512, 512] } else { [256, 224] };
        let state = composed_overworld_state(
            self.composed_map,
            (self.composed_main_camera_x, self.composed_main_camera_y),
        );
        let plane_tile_x = if self.composed_map == 0 { 0 } else { 64 };
        let pick_storage_tile =
            |rect: egui::Rect, position: egui::Pos2| -> Option<(usize, usize)> {
                if overview {
                    let (pixel_x, pixel_y) = overworld_editor_render::selected_tile(
                        rect,
                        position,
                        frame_size[0],
                        frame_size[1],
                    )?;
                    Some((plane_tile_x + pixel_x / 8, pixel_y / 8))
                } else {
                    composed_storage_tile(rect, position, frame_size, state)
                }
            };
        let available = ui.available_width().max(1.0);
        let available_height =
            (ui.clip_rect().bottom() - ui.cursor().top() - 24.0).clamp(240.0, 620.0);
        let native = egui::vec2(frame_size[0] as f32, frame_size[1] as f32);
        let base_display = native
            * (available / native.x)
                .min(available_height / native.y)
                .min(4.0);
        let display = base_display * self.composed_zoom;
        let scroll_output = egui::ScrollArea::both()
            .id_salt("composed-overworld-scroll")
            .max_height(available_height.max(display.y.min(620.0)))
            .show(ui, |ui| {
                ui.add(
                    egui::Image::new((texture.id(), display)).sense(egui::Sense::click_and_drag()),
                )
            });
        let scroll_viewport = scroll_output.inner_rect;
        let response = scroll_output.inner;
        if overview
            && self.composed_map == 0
            && response.clicked_by(egui::PointerButton::Middle)
            && let Some(position) = response.interact_pointer_pos()
            && let Some((pixel_x, pixel_y)) = overworld_editor_render::selected_tile(
                response.rect,
                position,
                frame_size[0],
                frame_size[1],
            )
        {
            (self.composed_main_camera_x, self.composed_main_camera_y) =
                main_overview_camera(pixel_x, pixel_y);
            self.composed_main_overview = false;
            self.rendered_key = None;
            self.loaded = None;
        }
        if !overview && self.composed_map == 0 && response.dragged_by(egui::PointerButton::Middle) {
            let scale_x = response.rect.width() / frame_size[0] as f32;
            let scale_y = response.rect.height() / frame_size[1] as f32;
            let delta = ui.input(|input| input.pointer.delta());
            let (next_x, next_y) = pan_main_overworld_camera(
                (self.composed_main_camera_x, self.composed_main_camera_y),
                delta,
                egui::vec2(scale_x, scale_y),
            );
            if (next_x, next_y) != (self.composed_main_camera_x, self.composed_main_camera_y) {
                self.composed_main_camera_x = next_x;
                self.composed_main_camera_y = next_y;
                self.rendered_key = None;
                self.loaded = None;
            }
        }
        self.hover_cell = response
            .hover_pos()
            .and_then(|pos| pick_storage_tile(response.rect, pos))
            .map(|(x, y)| {
                if self.layer == 0 {
                    (x / 2, y / 2)
                } else {
                    (x, y)
                }
            });
        let primary_clicked = response.clicked_by(egui::PointerButton::Primary);
        let primary_started = response.drag_started_by(egui::PointerButton::Primary);
        let primary_dragged = response.dragged_by(egui::PointerButton::Primary);
        let primary_stopped = response.drag_stopped_by(egui::PointerButton::Primary);
        let secondary_clicked = response.secondary_clicked();
        let secondary_started = response.drag_started_by(egui::PointerButton::Secondary);
        let secondary_stopped = response.drag_stopped_by(egui::PointerButton::Secondary);
        let interacted = primary_clicked
            || primary_started
            || primary_dragged
            || primary_stopped
            || secondary_clicked
            || secondary_started
            || secondary_stopped;
        let mut action = None;
        if interacted
            && let Some(position) = response.interact_pointer_pos()
            && let Some(raw_storage) = pick_storage_tile(response.rect, position)
        {
            let (x, y) = if self.layer == 0 {
                (raw_storage.0 / 2, raw_storage.1 / 2)
            } else {
                raw_storage
            };
            self.x = x;
            self.y = y;
            self.loaded = None;
            let sample_modifier = ui.input(|input| input.modifiers.ctrl || input.modifiers.command);
            let sample = (secondary_clicked && self.paint_tool != MapPaintTool::NativeSprite)
                || paint_tool_samples_tile(self.paint_tool, primary_clicked, sample_modifier);
            if sample {
                self.load_main_layer2_tile();
                self.active_tile = self.tile.clone();
                if self.layer == 0 {
                    self.refresh_map16_texture(ui.ctx());
                }
            } else {
                match self.paint_tool {
                    MapPaintTool::Select => {
                        if !stale && !self.hide_starts && primary_started {
                            let local_px = ((raw_storage.0 % 64) * 8, raw_storage.1 * 8);
                            self.dragging_player_start = self
                                .main_layer2_workspace
                                .as_ref()
                                .and_then(|w| w.player_starts.as_ref())
                                .and_then(|starts| {
                                    starts.starts.iter().position(|s| {
                                        usize::from(s.submap.encoded()) == self.composed_map
                                            && local_px.0.abs_diff(usize::from(s.x)) <= 12
                                            && local_px.1.abs_diff(usize::from(s.y)) <= 12
                                    })
                                });
                            if self.dragging_player_start.is_some()
                                && let Some(workspace) = self.main_layer2_workspace.as_mut()
                            {
                                push_main_undo(workspace);
                            }
                        } else if !stale
                            && primary_dragged
                            && let Some(player_idx) = self.dragging_player_start
                            && let Some(workspace) = self.main_layer2_workspace.as_mut()
                            && let Some(starts) = workspace.player_starts.as_mut()
                        {
                            let nx = ((((raw_storage.0 % 64) * 8) & !0x0f) | 8).min(504) as u16;
                            let ny = (((raw_storage.1 * 8) & !0x0f) | 8).min(504) as u16;
                            if starts.starts[player_idx].x != nx
                                || starts.starts[player_idx].y != ny
                            {
                                starts.starts[player_idx].x = nx;
                                starts.starts[player_idx].y = ny;
                                workspace.player_starts_revision =
                                    workspace.player_starts_revision.wrapping_add(1);
                            }
                        } else if primary_stopped {
                            self.dragging_player_start = None;
                        } else if primary_clicked {
                            self.load_main_layer2_tile();
                            if self.layer == 0 {
                                self.refresh_map16_texture(ui.ctx());
                            }
                        }
                    }
                    MapPaintTool::Marquee => {
                        if primary_started || primary_clicked {
                            self.tile_selection = Some(TileSelection {
                                layer: self.layer,
                                anchor: (x, y),
                                current: (x, y),
                            });
                        } else if primary_dragged
                            && let Some(selection) = self.tile_selection.as_mut()
                        {
                            selection.layer = self.layer;
                            selection.current = (x, y);
                        }
                    }
                    MapPaintTool::Brush
                        if !stale && (primary_clicked || primary_started || primary_dragged) =>
                    {
                        action = Some((MapPaintTool::Brush, (x, y)));
                    }
                    MapPaintTool::Fill if !stale && primary_clicked => {
                        action = Some((MapPaintTool::Fill, (x, y)));
                    }
                    MapPaintTool::Replace if !stale && primary_clicked => {
                        action = Some((MapPaintTool::Replace, (x, y)));
                    }
                    MapPaintTool::Rectangle if !stale => {
                        if primary_started {
                            self.paint_anchor = ui
                                .input(|input| input.pointer.press_origin())
                                .and_then(|origin| pick_storage_tile(response.rect, origin))
                                .map(|(sx, sy)| {
                                    if self.layer == 0 {
                                        (sx / 2, sy / 2)
                                    } else {
                                        (sx, sy)
                                    }
                                })
                                .or(Some((x, y)));
                        }
                        if primary_stopped || primary_clicked {
                            action = Some((MapPaintTool::Rectangle, (x, y)));
                        }
                    }
                    MapPaintTool::RouteSource if !stale && primary_clicked => {
                        if let Some(endpoint) = composed_route_endpoint(
                            raw_storage,
                            u8::try_from(self.composed_map).unwrap_or_default(),
                            self.main_path.direction,
                        ) {
                            self.main_path.source_x = format!("{:04X}", endpoint.x);
                            self.main_path.source_y = format!("{:04X}", endpoint.y);
                            self.main_path.source_submap = format!("{:02X}", endpoint.submap);
                        }
                    }
                    MapPaintTool::RouteDestination if !stale && primary_clicked => {
                        if let Some(endpoint) = composed_route_endpoint(
                            raw_storage,
                            u8::try_from(self.composed_map).unwrap_or_default(),
                            self.main_path.direction,
                        ) {
                            self.main_path.destination_x = format!("{:04X}", endpoint.x);
                            self.main_path.destination_y = format!("{:04X}", endpoint.y);
                            self.main_path.destination_submap = format!("{:02X}", endpoint.submap);
                            self.main_path.one_way = false;
                        }
                    }
                    MapPaintTool::WarpSource if !stale && primary_clicked => {
                        let tx = (raw_storage.0 % 64) / 2;
                        let ty = (raw_storage.1 % 64) / 2;
                        if let Some(ep) = encode_warp_source_endpoint(self.composed_map, tx, ty) {
                            self.main_warp.source_vertical = format!("{:04X}", ep.packed_vertical);
                            self.main_warp.source_horizontal =
                                format!("{:04X}", ep.horizontal_tile);
                        }
                    }
                    MapPaintTool::WarpDestination if !stale && primary_clicked => {
                        let tx = (raw_storage.0 % 64) / 2;
                        let ty = (raw_storage.1 % 64) / 2;
                        if let Some(ep) = encode_warp_dest_endpoint(self.composed_map, tx, ty) {
                            self.main_warp.destination_vertical =
                                format!("{:04X}", ep.packed_vertical);
                            self.main_warp.destination_horizontal =
                                format!("{:04X}", ep.horizontal_tile);
                        }
                    }
                    MapPaintTool::EventReveal if !stale && primary_clicked => {
                        let ev_x = u8::try_from(raw_storage.0 % 64).unwrap_or(0);
                        let ev_y = if raw_storage.0 >= 64 {
                            u8::try_from(raw_storage.1 + 64).unwrap_or(64)
                        } else {
                            u8::try_from(raw_storage.1).unwrap_or(0)
                        };
                        if let Some(packed) =
                            lm_overworld::encode_main_overworld_event_tile_index(ev_x, ev_y)
                            && let Some(workspace) = self.main_layer2_workspace.as_mut()
                            && let Some(table) = workspace.event_reveals.as_ref()
                            && self.selected_event_reveal < table.entries.len()
                        {
                            let dest = packed << 1;
                            if table.entries[self.selected_event_reveal].destination_tile != dest {
                                push_main_undo(workspace);
                                let table = workspace.event_reveals.as_mut().expect("checked");
                                table.entries[self.selected_event_reveal].destination_tile = dest;
                                workspace.event_reveals_revision =
                                    workspace.event_reveals_revision.wrapping_add(1);
                            }
                        }
                    }
                    MapPaintTool::NativeSprite if !stale => {
                        let map = self.composed_map.min(6);
                        if self.native_sprite.map != map {
                            self.native_sprite.map = map;
                            self.native_sprite_selection.clear();
                            self.native_sprite_drag = None;
                            self.native_sprite_marquee = None;
                        }
                        let local_px = ((raw_storage.0 % 64) * 8, (raw_storage.1 % 64) * 8);
                        let alt = ui.input(|input| input.modifiers.alt);
                        if secondary_clicked || secondary_started {
                            let hit = self.main_sprite_hit_test(map, local_px);
                            match native_sprite_secondary_action(
                                alt,
                                hit,
                                !self.native_sprite_selection.is_empty(),
                            ) {
                                Some(NativeSpriteSecondaryAction::EditProperties(index)) => {
                                    self.native_sprite.map = map;
                                    self.native_sprite.index = index;
                                    self.load_native_sprite_form();
                                    self.native_sprite_property_dialog =
                                        Some(NativeSpritePropertyDialog {
                                            form: self.native_sprite.clone(),
                                        });
                                }
                                Some(NativeSpriteSecondaryAction::DuplicateSelection) => {
                                    if secondary_started {
                                        self.native_sprite_drag = Some(NativeSpriteDrag {
                                            map,
                                            anchor: local_px,
                                            selected: self
                                                .native_sprite_selection
                                                .iter()
                                                .copied()
                                                .collect(),
                                            kind: NativeSpriteDragKind::Duplicate,
                                        });
                                    } else {
                                        let drag = NativeSpriteDrag {
                                            map,
                                            anchor: local_px,
                                            selected: self
                                                .native_sprite_selection
                                                .iter()
                                                .copied()
                                                .collect(),
                                            kind: NativeSpriteDragKind::Duplicate,
                                        };
                                        if let Err(error) =
                                            self.finish_main_sprite_drag(&drag, local_px)
                                        {
                                            self.error = Some(error);
                                        }
                                    }
                                }
                                None => {}
                            }
                        } else if secondary_stopped {
                            if let Some(drag) = self.native_sprite_drag.take()
                                && drag.kind == NativeSpriteDragKind::Duplicate
                                && let Err(error) = self.finish_main_sprite_drag(&drag, local_px)
                            {
                                self.error = Some(error);
                            }
                        } else if primary_clicked {
                            let hit = self.main_sprite_hit_test(map, local_px);
                            if sample_modifier {
                                if let Some(index) = hit {
                                    toggle_native_sprite_selection(
                                        &mut self.native_sprite_selection,
                                        index,
                                    );
                                    self.native_sprite.index = index;
                                    self.load_native_sprite_form();
                                }
                            } else if let Some(index) = hit {
                                self.native_sprite_selection.clear();
                                self.native_sprite_selection.insert(index);
                                self.native_sprite.index = index;
                                self.load_native_sprite_form();
                            } else {
                                self.native_sprite_selection.clear();
                            }
                        } else if primary_started {
                            let start_px = ui
                                .input(|input| input.pointer.press_origin())
                                .and_then(|origin| pick_storage_tile(response.rect, origin))
                                .map(|(sx, sy)| ((sx % 64) * 8, (sy % 64) * 8))
                                .unwrap_or(local_px);
                            if let Some(hit) = self.main_sprite_hit_test(map, start_px) {
                                if !self.native_sprite_selection.contains(&hit) {
                                    if !sample_modifier {
                                        self.native_sprite_selection.clear();
                                    }
                                    self.native_sprite_selection.insert(hit);
                                }
                                self.native_sprite.index = hit;
                                self.load_native_sprite_form();
                                self.native_sprite_drag = Some(NativeSpriteDrag {
                                    map,
                                    anchor: start_px,
                                    selected: self
                                        .native_sprite_selection
                                        .iter()
                                        .copied()
                                        .collect(),
                                    kind: NativeSpriteDragKind::Move,
                                });
                            } else {
                                let baseline = if sample_modifier {
                                    self.native_sprite_selection.clone()
                                } else {
                                    self.native_sprite_selection.clear();
                                    BTreeSet::new()
                                };
                                self.native_sprite_marquee = Some(NativeSpriteMarquee {
                                    map,
                                    anchor: start_px,
                                    baseline,
                                    current: local_px,
                                });
                            }
                        } else if primary_dragged {
                            if let Some(marquee) = self.native_sprite_marquee.as_mut() {
                                marquee.current = local_px;
                                let rect = inclusive_canvas_rect(marquee.anchor, marquee.current);
                                let mut next = marquee.baseline.clone();
                                if let Some(records) = self
                                    .main_layer2_workspace
                                    .as_ref()
                                    .and_then(|w| w.native_sprites.as_ref())
                                    .and_then(|s| s.table().maps.get(map))
                                {
                                    for (idx, sprite) in records.iter().enumerate() {
                                        let sx = usize::from(sprite.x & 0x01ff);
                                        let sy = usize::from(sprite.y & 0x01ff);
                                        if sx + 16 > rect.0
                                            && sx <= rect.2
                                            && sy + 16 > rect.1
                                            && sy <= rect.3
                                        {
                                            next.insert(idx);
                                        }
                                    }
                                }
                                self.native_sprite_selection = next;
                            }
                        } else if primary_stopped {
                            self.native_sprite_marquee = None;
                            if let Some(drag) = self.native_sprite_drag.take()
                                && drag.kind == NativeSpriteDragKind::Move
                                && let Err(error) = self.finish_main_sprite_drag(&drag, local_px)
                            {
                                self.error = Some(error);
                            }
                        }
                    }
                    MapPaintTool::SpecialEventReveal if !stale && primary_clicked => {
                        let ev_x = u8::try_from(raw_storage.0 % 64).unwrap_or(0);
                        let ev_y = if raw_storage.0 >= 64 {
                            u8::try_from(raw_storage.1 + 64).unwrap_or(64)
                        } else {
                            u8::try_from(raw_storage.1).unwrap_or(0)
                        };
                        if let Some(packed) =
                            lm_overworld::encode_main_overworld_event_tile_index(ev_x, ev_y)
                            && let Some(workspace) = self.main_layer2_workspace.as_mut()
                            && let Some(table) = workspace.special_events.as_ref()
                            && self.selected_special_event < table.reveals.len()
                        {
                            let dest = packed << 1;
                            if table.reveals[self.selected_special_event].destination_tile != dest {
                                push_main_undo(workspace);
                                let table = workspace.special_events.as_mut().expect("checked");
                                table.reveals[self.selected_special_event].destination_tile = dest;
                                workspace.special_events_revision =
                                    workspace.special_events_revision.wrapping_add(1);
                            }
                        }
                    }
                    MapPaintTool::Layer2EventTile if !stale && primary_clicked => {
                        if let Some(dest_offset) =
                            lm_profile::layer2_canvas_to_dest_offset(raw_storage.0, raw_storage.1)
                            && let Some(workspace) = self.main_layer2_workspace.as_mut()
                            && let Some(buffer) = workspace.layer2_event_tiles.as_ref()
                            && let Some(groups) = workspace.layer2_event_groups.as_ref()
                            && self.l2_event_active_event < groups.events.len()
                        {
                            let source_offset = selected_l2_event_source_offset(
                                buffer,
                                self.l2_event_use_2x2,
                                self.l2_event_block_index,
                            );
                            let placement = lm_profile::OverworldLayer2EventPlacement {
                                source_offset,
                                dest_offset,
                            };
                            if placement.validate().is_ok()
                                && groups.total_placements()
                                    < lm_profile::OVERWORLD_L2_EVENT_MAX_PLACEMENTS
                            {
                                push_main_undo(workspace);
                                workspace
                                    .layer2_event_groups
                                    .as_mut()
                                    .expect("checked")
                                    .events[self.l2_event_active_event]
                                    .push(placement);
                                workspace.layer2_event_groups_revision =
                                    workspace.layer2_event_groups_revision.wrapping_add(1);
                                self.rendered_key = None;
                            }
                        }
                    }
                    MapPaintTool::NativeSprite
                    | MapPaintTool::RouteSource
                    | MapPaintTool::RouteDestination
                    | MapPaintTool::WarpSource
                    | MapPaintTool::WarpDestination
                    | MapPaintTool::EventReveal
                    | MapPaintTool::SpecialEventReveal
                    | MapPaintTool::Layer2EventTile
                    | MapPaintTool::Brush
                    | MapPaintTool::Rectangle
                    | MapPaintTool::Fill
                    | MapPaintTool::Replace => {}
                }
            }
        }
        if let Some((tool, position)) = action {
            match tool {
                MapPaintTool::Brush => self.paint_to(position),
                MapPaintTool::Rectangle => self.paint_rectangle_to(position),
                MapPaintTool::Fill => self.fill_at(position),
                MapPaintTool::Replace => self.replace_matching_at(position),
                _ => {}
            }
        }
        if self.paint_tool == MapPaintTool::Brush && !ui.input(|input| input.pointer.primary_down())
        {
            self.paint_anchor = None;
            self.brush_undo_captured = false;
        }

        let scale_x = response.rect.width() / frame_size[0] as f32;
        let scale_y = response.rect.height() / frame_size[1] as f32;
        let playfield = if overview {
            response.rect
        } else {
            egui::Rect::from_min_size(
                response.rect.min + egui::vec2(16.0 * scale_x, 40.0 * scale_y),
                egui::vec2(224.0 * scale_x, 160.0 * scale_y),
            )
        };
        let painter = ui.painter().with_clip_rect(
            playfield
                .intersect(scroll_viewport)
                .intersect(ui.clip_rect()),
        );
        let cell_pixels = if self.layer == 0 { 16 } else { 8 };
        let plane_x = if self.layer == 0 {
            if state.overworld_submap == 0 { 0 } else { 32 }
        } else if state.overworld_submap == 0 {
            0
        } else {
            64
        };
        let plane_width = if self.layer == 0 { 32 } else { 64 };
        if self.show_grid {
            let grid_stroke = egui::Stroke::new(
                1.0,
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 45),
            );
            let offset_x = if overview {
                0
            } else {
                usize::from(state.camera_x) % cell_pixels
            };
            let offset_y = if overview {
                0
            } else {
                usize::from(state.camera_y) % cell_pixels
            };
            let mut gx = (cell_pixels - offset_x) % cell_pixels;
            while gx <= frame_size[0] {
                let sx = response.rect.min.x + gx as f32 * scale_x;
                painter.line_segment(
                    [
                        egui::pos2(sx, playfield.min.y),
                        egui::pos2(sx, playfield.max.y),
                    ],
                    grid_stroke,
                );
                gx += cell_pixels;
            }
            let mut gy = (cell_pixels - offset_y) % cell_pixels;
            while gy <= frame_size[1] {
                let sy = response.rect.min.y + gy as f32 * scale_y;
                painter.line_segment(
                    [
                        egui::pos2(playfield.min.x, sy),
                        egui::pos2(playfield.max.x, sy),
                    ],
                    grid_stroke,
                );
                gy += cell_pixels;
            }
        }
        let cell_rect = |cx: usize, cy: usize| -> Option<egui::Rect> {
            if cx < plane_x || cx >= plane_x + plane_width {
                return None;
            }
            let (sx, sy) = if overview {
                ((cx - plane_x) * cell_pixels, cy * cell_pixels)
            } else {
                (
                    ((cx - plane_x) * cell_pixels + 512 - usize::from(state.camera_x & 0x1ff))
                        & 0x1ff,
                    (cy * cell_pixels + 512 - usize::from(state.camera_y & 0x1ff)) & 0x1ff,
                )
            };
            let min = response.rect.min + egui::vec2(sx as f32 * scale_x, sy as f32 * scale_y);
            Some(egui::Rect::from_min_size(
                min,
                egui::vec2(cell_pixels as f32 * scale_x, cell_pixels as f32 * scale_y),
            ))
        };
        if let Some(rect) = cell_rect(self.x, self.y) {
            painter.rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(2.0_f32, egui::Color32::YELLOW),
                egui::StrokeKind::Inside,
            );
        }
        if self.paint_tool == MapPaintTool::Rectangle
            && let (Some(anchor), Some(current)) = (self.paint_anchor, self.hover_cell)
        {
            let x0 = anchor.0.min(current.0);
            let y0 = anchor.1.min(current.1);
            let x1 = anchor.0.max(current.0);
            let y1 = anchor.1.max(current.1);
            if let (Some(r0), Some(r1)) = (cell_rect(x0, y0), cell_rect(x1, y1)) {
                let preview = r0.union(r1);
                painter.rect_filled(
                    preview,
                    0.0,
                    egui::Color32::from_rgba_unmultiplied(0, 220, 255, 50),
                );
                painter.rect_stroke(
                    preview,
                    0.0,
                    egui::Stroke::new(2.0, egui::Color32::CYAN),
                    egui::StrokeKind::Inside,
                );
            }
        }
        let world_pixel_pos =
            |submap_plane_matches: bool, wx: usize, wy: usize| -> Option<egui::Pos2> {
                if !submap_plane_matches {
                    return None;
                }
                let (sx, sy) = if overview {
                    (wx, wy)
                } else {
                    (
                        (wx + 512 - usize::from(state.camera_x & 0x1ff)) & 0x1ff,
                        (wy + 512 - usize::from(state.camera_y & 0x1ff)) & 0x1ff,
                    )
                };
                Some(response.rect.min + egui::vec2(sx as f32 * scale_x, sy as f32 * scale_y))
            };
        if let Some(selection) = self.tile_selection.filter(|s| s.layer == self.layer) {
            let ((x0, y0), (x1, y1)) = selection.bounds();
            if let (Some(r0), Some(r1)) = (cell_rect(x0, y0), cell_rect(x1, y1)) {
                let rect = r0.union(r1);
                painter.rect_filled(
                    rect,
                    0.0,
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 36),
                );
                painter.rect_stroke(
                    rect,
                    0.0,
                    egui::Stroke::new(2.0, egui::Color32::WHITE),
                    egui::StrokeKind::Inside,
                );
            }
        }
        if let Some(clipboard) = self
            .tile_clipboard
            .as_ref()
            .filter(|c| c.layer == self.layer)
            && self.paint_tool == MapPaintTool::Marquee
            && let Some((hx, hy)) = self.hover_cell
            && let (Some(r0), Some(r1)) = (
                cell_rect(hx, hy),
                cell_rect(
                    (hx + clipboard.width.saturating_sub(1)).min(plane_x + plane_width - 1),
                    (hy + clipboard.height.saturating_sub(1)).min(if self.layer == 0 {
                        31
                    } else {
                        63
                    }),
                ),
            )
        {
            painter.rect_stroke(
                r0.union(r1),
                0.0,
                egui::Stroke::new(1.5, egui::Color32::from_rgb(120, 255, 160)),
                egui::StrokeKind::Inside,
            );
        }
        if !self.hide_levels
            && let Some(workspace) = self.main_layer2_workspace.as_ref()
        {
            let l1_plane_x = if state.overworld_submap == 0 { 0 } else { 32 };
            let font = egui::FontId::monospace((9.0 * scale_x.min(scale_y)).clamp(8.0, 14.0));
            for ly in 0..32 {
                for lx in 0..32 {
                    if let Ok(tile) = workspace.layer1.tile(l1_plane_x + lx, ly)
                        && let Some(level) = vanilla_overworld_level_for_tile(tile)
                        && let Some(pos) = world_pixel_pos(true, lx * 16 + 8, ly * 16 + 8)
                    {
                        let text = format!("{level:03X}");
                        let galley =
                            painter.layout_no_wrap(text, font.clone(), egui::Color32::WHITE);
                        let badge =
                            egui::Rect::from_center_size(pos, galley.size() + egui::vec2(4.0, 2.0));
                        if playfield.intersects(badge) {
                            painter.rect_filled(
                                badge,
                                2.0,
                                egui::Color32::from_rgba_unmultiplied(0, 0, 0, 180),
                            );
                            painter.galley(
                                badge.min + egui::vec2(2.0, 1.0),
                                galley,
                                egui::Color32::WHITE,
                            );
                        }
                    }
                }
            }
        }
        if !self.hide_starts
            && let Some(starts) = self
                .main_layer2_workspace
                .as_ref()
                .and_then(|w| w.player_starts.as_ref())
        {
            let font = egui::FontId::proportional(11.0);
            for (idx, start) in starts.starts.iter().enumerate() {
                if let Some(pos) = world_pixel_pos(
                    usize::from(start.submap.encoded()) == self.composed_map,
                    usize::from(start.x & 0x01ff),
                    usize::from(start.y & 0x01ff),
                ) {
                    let (label, color) = if idx == 0 {
                        ("M", egui::Color32::from_rgb(220, 40, 40))
                    } else {
                        ("L", egui::Color32::from_rgb(40, 180, 70))
                    };
                    painter.circle_filled(pos, 8.0, color);
                    painter.circle_stroke(pos, 8.0, egui::Stroke::new(2.0, egui::Color32::WHITE));
                    painter.text(
                        pos,
                        egui::Align2::CENTER_CENTER,
                        label,
                        font.clone(),
                        egui::Color32::WHITE,
                    );
                }
            }
        }
        if !self.hide_warps
            && let Some(warps) = self
                .main_layer2_workspace
                .as_ref()
                .and_then(|w| w.warps.as_ref())
        {
            let font = egui::FontId::monospace((8.0 * scale_x.min(scale_y)).clamp(7.0, 11.0));
            for (index, link) in warps.links.iter().enumerate() {
                let selected = index == self.main_warp.index;
                let src = decode_warp_source_pixel(link.source)
                    .and_then(|(sub, wx, wy)| world_pixel_pos(sub == self.composed_map, wx, wy));
                let dst = decode_warp_dest_pixel(link.destination)
                    .and_then(|(sub, wx, wy)| world_pixel_pos(sub == self.composed_map, wx, wy));
                let line_color = if selected {
                    egui::Color32::WHITE
                } else {
                    egui::Color32::from_rgb(255, 190, 50)
                };
                if let (Some(s), Some(d)) = (src, dst) {
                    painter.line_segment(
                        [s, d],
                        egui::Stroke::new(if selected { 2.5 } else { 1.5 }, line_color),
                    );
                }
                for (pos, fill) in [
                    (
                        src,
                        if selected {
                            egui::Color32::from_rgb(255, 240, 90)
                        } else {
                            egui::Color32::from_rgb(255, 190, 50)
                        },
                    ),
                    (
                        dst,
                        if selected {
                            egui::Color32::from_rgb(255, 140, 40)
                        } else {
                            egui::Color32::from_rgb(220, 110, 40)
                        },
                    ),
                ] {
                    if let Some(pos) = pos {
                        let r = if selected { 6.0 } else { 4.5 };
                        painter.circle_filled(pos, r, fill);
                        painter.circle_stroke(
                            pos,
                            r + 1.0,
                            egui::Stroke::new(1.5, egui::Color32::BLACK),
                        );
                    }
                }
                if selected && let Some(pos) = src.or(dst) {
                    painter.text(
                        pos + egui::vec2(8.0, -8.0),
                        egui::Align2::LEFT_BOTTOM,
                        format!("W{index:02X}"),
                        font.clone(),
                        egui::Color32::WHITE,
                    );
                }
            }
        }
        if (self.show_event_reveal_overlays
            || self.preview_event_reveals_up_to
            || self.paint_tool == MapPaintTool::EventReveal)
            && let Some(reveals) = self
                .main_layer2_workspace
                .as_ref()
                .and_then(|w| w.event_reveals.as_ref())
        {
            let font = egui::FontId::monospace((8.5 * scale_x.min(scale_y)).clamp(7.0, 12.0));
            for (index, entry) in reveals.entries.iter().enumerate() {
                let Some((ex, ey)) = lm_overworld::decode_main_overworld_event_tile_index(
                    entry.destination_tile >> 1,
                ) else {
                    continue;
                };
                let same_plane = (self.composed_map == 0) == (ey < 64);
                let wx = usize::from(ex) * 8;
                let wy = usize::from(ey % 64) * 8;
                let Some(top_left) = world_pixel_pos(same_plane, wx, wy) else {
                    continue;
                };
                let rect =
                    egui::Rect::from_min_size(top_left, egui::vec2(48.0 * scale_x, 48.0 * scale_y));
                if !playfield.intersects(rect) {
                    continue;
                }
                if index == self.selected_event_reveal {
                    painter.rect_filled(
                        rect,
                        0.0,
                        egui::Color32::from_rgba_unmultiplied(255, 80, 210, 56),
                    );
                    painter.rect_stroke(
                        rect,
                        0.0,
                        egui::Stroke::new(2.0, egui::Color32::from_rgb(255, 110, 230)),
                        egui::StrokeKind::Inside,
                    );
                    let label = format!("E{index:02X} S:{:03X}", entry.source_tile);
                    let galley = painter.layout_no_wrap(label, font.clone(), egui::Color32::WHITE);
                    let badge = egui::Rect::from_min_size(
                        rect.min + egui::vec2(2.0, 2.0),
                        galley.size() + egui::vec2(4.0, 2.0),
                    );
                    painter.rect_filled(
                        badge,
                        2.0,
                        egui::Color32::from_rgba_unmultiplied(110, 15, 95, 220),
                    );
                    painter.galley(
                        badge.min + egui::vec2(2.0, 1.0),
                        galley,
                        egui::Color32::WHITE,
                    );
                } else if self.preview_event_reveals_up_to && index < self.selected_event_reveal {
                    painter.rect_filled(
                        rect,
                        0.0,
                        egui::Color32::from_rgba_unmultiplied(60, 220, 255, 42),
                    );
                    painter.rect_stroke(
                        rect,
                        0.0,
                        egui::Stroke::new(
                            1.0,
                            egui::Color32::from_rgba_unmultiplied(80, 230, 255, 160),
                        ),
                        egui::StrokeKind::Inside,
                    );
                } else if self.show_event_reveal_overlays {
                    painter.rect_stroke(
                        rect,
                        0.0,
                        egui::Stroke::new(
                            1.0,
                            egui::Color32::from_rgba_unmultiplied(255, 180, 255, 110),
                        ),
                        egui::StrokeKind::Inside,
                    );
                    painter.text(
                        rect.min + egui::vec2(3.0, 2.0),
                        egui::Align2::LEFT_TOP,
                        format!("{index:02X}"),
                        font.clone(),
                        egui::Color32::from_rgba_unmultiplied(255, 210, 255, 200),
                    );
                }
            }
        }
        if (self.show_event_reveal_overlays || self.paint_tool == MapPaintTool::SpecialEventReveal)
            && let Some(specials) = self
                .main_layer2_workspace
                .as_ref()
                .and_then(|w| w.special_events.as_ref())
        {
            let font = egui::FontId::monospace((8.5 * scale_x.min(scale_y)).clamp(7.0, 12.0));
            for (index, reveal) in specials.reveals.iter().enumerate() {
                let Some((ex, ey)) = lm_overworld::decode_main_overworld_event_tile_index(
                    reveal.destination_tile >> 1,
                ) else {
                    continue;
                };
                let same_plane = (self.composed_map == 0) == (ey < 64);
                let Some(top_left) =
                    world_pixel_pos(same_plane, usize::from(ex) * 8, usize::from(ey % 64) * 8)
                else {
                    continue;
                };
                let rect =
                    egui::Rect::from_min_size(top_left, egui::vec2(16.0 * scale_x, 16.0 * scale_y));
                if !playfield.intersects(rect) {
                    continue;
                }
                let selected = index == self.selected_special_event;
                let stroke = if selected {
                    egui::Stroke::new(2.0, egui::Color32::from_rgb(80, 255, 190))
                } else {
                    egui::Stroke::new(
                        1.0,
                        egui::Color32::from_rgba_unmultiplied(80, 230, 180, 150),
                    )
                };
                painter.rect_stroke(rect, 2.0, stroke, egui::StrokeKind::Inside);
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("S{index:02X}"),
                    font.clone(),
                    if selected {
                        egui::Color32::WHITE
                    } else {
                        egui::Color32::from_rgba_unmultiplied(150, 255, 220, 200)
                    },
                );
            }
        }
        if (self.show_event_reveal_overlays || self.paint_tool == MapPaintTool::Layer2EventTile)
            && let Some(workspace) = self.main_layer2_workspace.as_ref()
            && let Some(groups) = workspace.layer2_event_groups.as_ref()
            && let Some(buffer) = workspace.layer2_event_tiles.as_ref()
            && let Some(placements) = groups.events.get(self.l2_event_active_event)
        {
            let font = egui::FontId::monospace((8.0 * scale_x.min(scale_y)).clamp(7.0, 11.0));
            for (idx, placement) in placements.iter().enumerate() {
                let Some((cx, cy)) =
                    lm_profile::layer2_dest_offset_to_canvas(placement.dest_offset)
                else {
                    continue;
                };
                let same_plane = (self.composed_map == 0) == (cx < 64);
                let Some(top_left) = world_pixel_pos(same_plane, (cx % 64) * 8, cy * 8) else {
                    continue;
                };
                let dim_px = (buffer.block_dimension(placement.source_offset) * 8) as f32;
                let rect = egui::Rect::from_min_size(
                    top_left,
                    egui::vec2(dim_px * scale_x, dim_px * scale_y),
                );
                if !playfield.intersects(rect) {
                    continue;
                }
                painter.rect_stroke(
                    rect,
                    1.0,
                    egui::Stroke::new(1.5, egui::Color32::from_rgb(255, 190, 60)),
                    egui::StrokeKind::Inside,
                );
                painter.text(
                    rect.min + egui::vec2(3.0, 2.0),
                    egui::Align2::LEFT_TOP,
                    format!("E{:02X}#{idx}", self.l2_event_active_event),
                    font.clone(),
                    egui::Color32::from_rgb(255, 235, 150),
                );
            }
        }
        if self.show_event_reveal_overlays
            && let Some(buffers) = self
                .main_layer2_workspace
                .as_ref()
                .and_then(|w| w.event_tilemaps.as_ref())
        {
            let l1_plane_x = if state.overworld_submap == 0 { 0 } else { 32 };
            let font = egui::FontId::monospace((8.0 * scale_x.min(scale_y)).clamp(7.0, 11.0));
            for ly in 0..32 {
                for lx in 0..32 {
                    if let Some(cell) = layer1_cell_index(l1_plane_x + lx, ly) {
                        let ev = buffers.primary_bytes()[cell];
                        if ev != 0
                            && let Some(pos) = world_pixel_pos(true, lx * 16 + 2, ly * 16 + 2)
                            && playfield.contains(pos)
                        {
                            painter.text(
                                pos,
                                egui::Align2::LEFT_TOP,
                                format!("e{ev:02X}"),
                                font.clone(),
                                egui::Color32::from_rgb(255, 235, 120),
                            );
                        }
                    }
                }
            }
        }
        if !self.hide_sprites
            && let Some(records) = self
                .main_layer2_workspace
                .as_ref()
                .and_then(|w| w.native_sprites.as_ref())
                .and_then(|s| s.table().maps.get(self.composed_map))
        {
            let font = egui::FontId::monospace((8.5 * scale_x.min(scale_y)).clamp(7.0, 12.0));
            for (index, sprite) in records.iter().enumerate() {
                let wx = usize::from(sprite.x & 0x01ff);
                let wy = usize::from(sprite.y & 0x01ff);
                let Some(top_left) = world_pixel_pos(true, wx, wy) else {
                    continue;
                };
                let rect =
                    egui::Rect::from_min_size(top_left, egui::vec2(16.0 * scale_x, 16.0 * scale_y));
                if !playfield.intersects(rect) {
                    continue;
                }
                let selected = self.paint_tool == MapPaintTool::NativeSprite
                    && self.native_sprite.map == self.composed_map
                    && self.native_sprite_selection.contains(&index);
                let (fill, stroke) = if selected {
                    (
                        egui::Color32::from_rgba_unmultiplied(255, 220, 40, 96),
                        egui::Stroke::new(2.0, egui::Color32::YELLOW),
                    )
                } else {
                    (
                        egui::Color32::from_rgba_unmultiplied(40, 210, 190, 72),
                        egui::Stroke::new(1.5, egui::Color32::from_rgb(80, 245, 225)),
                    )
                };
                painter.rect_filled(rect, 2.0, fill);
                painter.rect_stroke(rect, 2.0, stroke, egui::StrokeKind::Inside);
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("{:02X}", sprite.id),
                    font.clone(),
                    egui::Color32::WHITE,
                );
            }
            if self.paint_tool == MapPaintTool::NativeSprite
                && let Some(marquee) = self
                    .native_sprite_marquee
                    .as_ref()
                    .filter(|m| m.map == self.composed_map)
            {
                let (x0, y0, x1, y1) = inclusive_canvas_rect(marquee.anchor, marquee.current);
                if let (Some(p0), Some(p1)) =
                    (world_pixel_pos(true, x0, y0), world_pixel_pos(true, x1, y1))
                {
                    let rect = egui::Rect::from_two_pos(p0, p1);
                    painter.rect_filled(
                        rect,
                        0.0,
                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 36),
                    );
                    painter.rect_stroke(
                        rect,
                        0.0,
                        egui::Stroke::new(1.5, egui::Color32::WHITE),
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
        if !self.hide_routes
            && let Ok(link) = self.main_path.parse()
        {
            let endpoint_pos = |endpoint: OverworldEndpoint| -> Option<egui::Pos2> {
                let same_plane = (self.composed_map == 0 && endpoint.submap == 0)
                    || (self.composed_map != 0 && (1..=6).contains(&endpoint.submap));
                world_pixel_pos(
                    same_plane,
                    usize::from(endpoint.x & 0x01ff),
                    usize::from(endpoint.y & 0x01ff),
                )
            };
            let source = endpoint_pos(link.source);
            let destination = endpoint_pos(link.destination);
            if let (Some(s), Some(d)) = (source, destination) {
                painter.line_segment([s, d], egui::Stroke::new(2.0, egui::Color32::WHITE));
            }
            for (pos, color) in [
                (source, egui::Color32::CYAN),
                (destination, egui::Color32::MAGENTA),
            ] {
                if let Some(pos) = pos {
                    painter.circle_filled(pos, 5.0, color);
                    painter.circle_stroke(pos, 6.0, egui::Stroke::new(2.0, egui::Color32::BLACK));
                }
            }
        }
        let mut status_extra = String::new();
        if let Some(workspace) = self.main_layer2_workspace.as_ref()
            && self.layer == 0
            && let Ok(tile) = workspace.layer1.tile(self.x, self.y)
        {
            if let Some(level) = vanilla_overworld_level_for_tile(tile) {
                status_extra.push_str(&format!(" · Level {level:03X}"));
                if let Some(names) = workspace.level_names.as_ref()
                    && let Some(entry) = names.names.iter().find(|n| n.level == level)
                {
                    let trimmed = decode_smw_level_name(&entry.tiles);
                    let trimmed = trimmed.trim();
                    if !trimmed.is_empty() {
                        status_extra.push_str(&format!(" \"{trimmed}\""));
                    }
                }
                if let Some(events) = workspace.event_numbers.as_ref()
                    && tile >= 0x56
                    && let Ok(slot) = u8::try_from(tile - 0x56)
                {
                    let event = events.get(slot);
                    status_extra.push_str(&format!(" (event {event:02X})"));
                }
            } else if (0x97..=0xbb).contains(&tile) {
                status_extra.push_str(&format!(" · Event tile {tile:02X}"));
            }
        }
        if let Some(sel) = self.tile_selection {
            let (w, h) = sel.size();
            status_extra.push_str(&format!(" · Sel {w}×{h}"));
        }
        if let Some(clip) = self.tile_clipboard.as_ref() {
            status_extra.push_str(&format!(" · Clip {}×{}", clip.width, clip.height));
        }
        ui.small(format!(
            "Submap {:02X} · cam {:03},{:03} · cell {:03},{:02}{status_extra} · keys: 1-7 tools, L layer, G grid, H/V flip, Space anim, RMB pick",
            state.overworld_submap, state.camera_x, state.camera_y, self.x, self.y
        ));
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
        let Some(workspace) = self.workspace.as_mut() else {
            return None;
        };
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

    fn main_layer1_map16_definition_editor(&mut self, ui: &mut egui::Ui, stale: bool) {
        let active_text = if self.active_tile.is_empty() {
            self.tile.as_str()
        } else {
            self.active_tile.as_str()
        };
        let Ok(tile_word) = level_editor_forms::parse_hex_u16(active_text, "overworld tile") else {
            return;
        };
        let tile_index = usize::from(tile_word);
        let Some(tile) = self
            .main_layer2_workspace
            .as_ref()
            .and_then(|w| w.layer1_map16.set.pages.first())
            .and_then(|p| p.tiles.get(tile_index))
            .copied()
        else {
            return;
        };
        egui::CollapsingHeader::new(format!("Layer 1 Map16 tile ${tile_index:02X} (16×16)"))
            .id_salt("main-ow-layer1-map16-def")
            .default_open(false)
            .show(ui, |ui| {
                if tile_index >= 193 {
                    ui.small("Only vanilla Layer 1 Map16 tiles $00–$C0 are saved at $05:D000.");
                    return;
                }
                let mut edited = tile;
                let mut changed = false;
                let mut edit_quadrant =
                    |ui: &mut egui::Ui, label: &str, subtile: &mut lm_level::Subtile| {
                        let mut number = subtile.tile_number();
                        let mut palette = subtile.palette();
                        let mut x_flip = subtile.x_flip();
                        let mut y_flip = subtile.y_flip();
                        let mut priority = subtile.priority();
                        ui.horizontal(|ui| {
                            ui.label(label);
                            ui.add_enabled_ui(!stale, |ui| {
                                ui.add(
                                    egui::DragValue::new(&mut number)
                                        .range(0..=0x03ff)
                                        .hexadecimal(3, false, true)
                                        .prefix("8×8 "),
                                );
                                ui.add(egui::DragValue::new(&mut palette).range(0..=7).prefix("P"));
                                ui.checkbox(&mut x_flip, "X");
                                ui.checkbox(&mut y_flip, "Y");
                                ui.checkbox(&mut priority, "Pri");
                            });
                        });
                        let encoded = (number & 0x03ff)
                            | (u16::from(palette & 7) << 10)
                            | if priority { 0x2000 } else { 0 }
                            | if x_flip { 0x4000 } else { 0 }
                            | if y_flip { 0x8000 } else { 0 };
                        if encoded != subtile.0 {
                            *subtile = lm_level::Subtile(encoded);
                            changed = true;
                        }
                    };
                edit_quadrant(ui, "TL", &mut edited.top_left);
                edit_quadrant(ui, "TR", &mut edited.top_right);
                edit_quadrant(ui, "BL", &mut edited.bottom_left);
                edit_quadrant(ui, "BR", &mut edited.bottom_right);
                if changed
                    && !stale
                    && let Some(workspace) = self.main_layer2_workspace.as_mut()
                {
                    push_main_undo(workspace);
                    if let Some(page) = workspace.layer1_map16.set.pages.first_mut()
                        && let Some(slot) = page.tiles.get_mut(tile_index)
                    {
                        *slot = edited;
                        workspace.layer1_map16_revision =
                            workspace.layer1_map16_revision.wrapping_add(1);
                        self.rendered_key = None;
                        self.map16_rendered_key = None;
                    }
                }
            });
    }

    fn main_submap_palette_editor(&mut self, ui: &mut egui::Ui, stale: bool) {
        let map = self.composed_map.min(6);
        let special_world = self.special_world_palette;
        let slot = lm_profile::CustomOverworldPaletteTable::slot_index(map, special_world);
        let Some((palette, has_override, custom_enabled)) =
            self.main_layer2_workspace.as_ref().map(|workspace| {
                (
                    active_main_palette(workspace, map, special_world),
                    workspace.palette_overrides[slot].is_some(),
                    workspace.custom_palettes.is_some(),
                )
            })
        else {
            return;
        };
        let color_count = palette.colors.len();
        if color_count == 0 {
            return;
        }
        self.selected_palette_color = self.selected_palette_color.min(color_count - 1);
        let mode_label = if special_world {
            "Special World"
        } else {
            "Normal"
        };
        egui::CollapsingHeader::new(format!(
            "Submap {:02X} palette ({mode_label}{})",
            map,
            if custom_enabled { ", Custom" } else { "" }
        ))
        .id_salt("main-ow-submap-palette")
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if custom_enabled {
                    ui.small("Custom per-submap palettes ($1C00) active · all 256 colors editable.");
                    if ui
                        .add_enabled(!stale, egui::Button::new("Disable custom palettes"))
                        .on_hover_text(
                            "Uninstall the custom overworld palette patch and return to vanilla shared palettes",
                        )
                        .clicked()
                        && let Some(workspace) = self.main_layer2_workspace.as_mut()
                    {
                        push_main_undo(workspace);
                        workspace.custom_palettes = None;
                        workspace.palette_revision = workspace.palette_revision.wrapping_add(1);
                        self.rendered_key = None;
                        self.raw_rendered_key = None;
                        self.map16_rendered_key = None;
                        self.direct_tile_rendered_map = None;
                    }
                } else if ui
                    .add_enabled(!stale, egui::Button::new("Enable custom palettes"))
                    .on_hover_text(
                        "Install Lunar Magic's $1C00 custom overworld palette patch (14 independent 256-color palettes: 7 Normal + 7 Special World)",
                    )
                    .clicked()
                    && let Some(workspace) = self.main_layer2_workspace.as_mut()
                {
                    push_main_undo(workspace);
                    workspace.custom_palettes = Some(seed_custom_overworld_palettes(workspace));
                    workspace.palette_revision = workspace.palette_revision.wrapping_add(1);
                    self.rendered_key = None;
                    self.raw_rendered_key = None;
                    self.map16_rendered_key = None;
                    self.direct_tile_rendered_map = None;
                }
            });
            ui.horizontal(|ui| {
                ui.small("Theme:");
                egui::ComboBox::from_id_salt("main-ow-theme-preset")
                    .selected_text("Apply preset…")
                    .show_ui(ui, |ui| {
                        for preset in image_import::OverworldThemePreset::ALL {
                            if ui
                                .add_enabled(!stale, egui::Button::new(preset.label()))
                                .clicked()
                                && let Some(workspace) = self.main_layer2_workspace.as_mut()
                            {
                                push_main_undo(workspace);
                                set_active_main_palette(
                                    workspace,
                                    map,
                                    special_world,
                                    preset.apply(&palette),
                                );
                                self.rendered_key = None;
                                self.raw_rendered_key = None;
                                self.map16_rendered_key = None;
                                self.direct_tile_rendered_map = None;
                                ui.close_menu();
                            }
                        }
                    });
            });
            let swatch = 12.0;
            let spacing = 1.0;
            let cols = 16;
            let rows = color_count.div_ceil(cols).min(16);
            let total = egui::vec2(
                cols as f32 * (swatch + spacing),
                rows as f32 * (swatch + spacing),
            );
            let (rect, response) = ui.allocate_exact_size(total, egui::Sense::click());
            let painter = ui.painter();
            for index in 0..color_count.min(256) {
                let row = index / cols;
                let col = index % cols;
                let rgb = palette.colors[index].to_rgb8();
                let cell = egui::Rect::from_min_size(
                    rect.min
                        + egui::vec2(
                            col as f32 * (swatch + spacing),
                            row as f32 * (swatch + spacing),
                        ),
                    egui::vec2(swatch, swatch),
                );
                painter.rect_filled(
                    cell,
                    0.0,
                    egui::Color32::from_rgb(rgb.red, rgb.green, rgb.blue),
                );
                if index == self.selected_palette_color {
                    painter.rect_stroke(
                        cell,
                        0.0,
                        egui::Stroke::new(1.5, egui::Color32::WHITE),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            if response.clicked()
                && let Some(pos) = response.interact_pointer_pos()
            {
                let rel = pos - rect.min;
                let col = (rel.x / (swatch + spacing)).floor() as isize;
                let row = (rel.y / (swatch + spacing)).floor() as isize;
                if (0..cols as isize).contains(&col) && (0..rows as isize).contains(&row) {
                    let idx = (row as usize) * cols + (col as usize);
                    if idx < color_count {
                        self.selected_palette_color = idx;
                    }
                }
            }
            let selected = self.selected_palette_color;
            let current = palette.colors[selected];
            let rgb = current.to_rgb8();
            let mut srgb = [rgb.red, rgb.green, rgb.blue];
            let region = vanilla_overworld_palette_region(selected);
            let editable = custom_enabled || region.is_some();
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!stale && editable, |ui| {
                    ui.color_edit_button_srgb(&mut srgb);
                });
                let r5 = current.0 & 31;
                let g5 = (current.0 >> 5) & 31;
                let b5 = (current.0 >> 10) & 31;
                let desc = if custom_enabled {
                    "Custom (per-submap)"
                } else {
                    region.unwrap_or("read-only in vanilla")
                };
                ui.small(format!(
                    "#{selected:02X} · 5-bit ({r5:02},{g5:02},{b5:02}) · {desc}"
                ));
            });
            let next_bgr = Bgr555::from_rgb8(Rgb8 {
                red: srgb[0],
                green: srgb[1],
                blue: srgb[2],
            });
            if next_bgr != current
                && !stale
                && editable
                && let Some(workspace) = self.main_layer2_workspace.as_mut()
            {
                push_main_undo(workspace);
                let mut updated = palette.clone();
                updated.colors[selected] = next_bgr;
                set_active_main_palette(workspace, map, special_world, updated);
                self.rendered_key = None;
                self.raw_rendered_key = None;
                self.map16_rendered_key = None;
                self.direct_tile_rendered_map = None;
            }
            if !custom_enabled
                && has_override
                && ui
                    .add_enabled(!stale, egui::Button::new("Reset submap palette"))
                    .clicked()
                && let Some(workspace) = self.main_layer2_workspace.as_mut()
            {
                push_main_undo(workspace);
                workspace.palette_overrides[slot] = None;
                workspace.palette_revision = workspace.palette_revision.wrapping_add(1);
                self.rendered_key = None;
                self.raw_rendered_key = None;
                self.map16_rendered_key = None;
                self.direct_tile_rendered_map = None;
            }
        });
    }

    fn main_image_import_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
        let has_custom_gfx = self.main_layer2_workspace.as_ref().is_some_and(|w| {
            w.gfx1c_override.is_some()
                || w.gfx1d_override.is_some()
                || w.gfx1e_override.is_some()
                || !w.exgfx_overrides.is_empty()
        });
        let busy = self.image_loader.is_running() || self.transfer_busy();
        egui::CollapsingHeader::new("Import image & theme (PNG/JPG/BMP)")
            .id_salt("main-ow-image-import")
            .default_open(false)
            .show(ui, |ui| {
                ui.add_enabled_ui(!stale && !busy, |ui| {
                    egui::ComboBox::from_id_salt("main-ow-img-mode")
                        .selected_text(self.image_import.mode.label())
                        .show_ui(ui, |ui| {
                            for mode in image_import::ImageImportMode::ALL {
                                ui.selectable_value(
                                    &mut self.image_import.mode,
                                    mode,
                                    mode.label(),
                                );
                            }
                        });
                    egui::ComboBox::from_id_salt("main-ow-img-pal")
                        .selected_text(self.image_import.palette_mode.label())
                        .show_ui(ui, |ui| {
                            for mode in image_import::ImagePaletteMode::ALL {
                                ui.selectable_value(
                                    &mut self.image_import.palette_mode,
                                    mode,
                                    mode.label(),
                                );
                            }
                        });
                    if self.image_import.palette_mode
                        == image_import::ImagePaletteMode::AutoSingleRow
                    {
                        if self.image_import.gfx_target.is_high_half() {
                            self.image_import.single_palette_row =
                                self.image_import.single_palette_row.clamp(2, 3);
                            ui.add(
                                egui::Slider::new(&mut self.image_import.single_palette_row, 2..=3)
                                    .text("Object row"),
                            );
                        } else {
                            self.image_import.single_palette_row =
                                self.image_import.single_palette_row.clamp(4, 7);
                            ui.add(
                                egui::Slider::new(&mut self.image_import.single_palette_row, 4..=7)
                                    .text("Area row"),
                            );
                        }
                    }
                    egui::ComboBox::from_id_salt("main-ow-img-gfx")
                        .selected_text(self.image_import.gfx_target.label())
                        .show_ui(ui, |ui| {
                            for target in image_import::ImageGfxTarget::ALL {
                                ui.selectable_value(
                                    &mut self.image_import.gfx_target,
                                    target,
                                    target.label(),
                                );
                            }
                        });
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(
                            &mut self.image_import.filter,
                            image_import::ImageScaleFilter::Smooth,
                            "Smooth",
                        );
                        ui.selectable_value(
                            &mut self.image_import.filter,
                            image_import::ImageScaleFilter::PixelArt,
                            "Pixel art",
                        );
                        ui.checkbox(&mut self.image_import.dither, "Dither");
                        ui.checkbox(&mut self.image_import.flip_dedup, "Flip dedup");
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(&mut self.image_import.key_outer_bg, "Key out outer bg")
                            .on_hover_text("Flood-fill matching border color transparent from the 4 edges (preserves interior white text)");
                        if self.image_import.key_outer_bg {
                            ui.add(
                                egui::Slider::new(&mut self.image_import.key_tolerance, 0..=80)
                                    .text("Tol"),
                            );
                        }
                    });
                    let has_l2_marquee = self.tile_selection.is_some_and(|s| s.layer == 1);
                    if self.image_import.mode == image_import::ImageImportMode::FullMap {
                        ui.add_enabled(
                            has_l2_marquee,
                            egui::Checkbox::new(
                                &mut self.image_import.protect_marquee,
                                "Protect marquee region (no merge)",
                            ),
                        )
                        .on_hover_text("Draw a Layer 2 Marquee box around a hero castle/logo to lock its tiles from being merged");
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(
                            &mut self.image_import.save_to_exgfx,
                            "Save to submap ExGFX slot",
                        )
                        .on_hover_text("Enable per-submap Super GFX bypass instead of overwriting global GFX1C/1D/1E");
                        if self.image_import.save_to_exgfx {
                            let default_base = format!("{:03X}", 0x100 + self.composed_map * 4);
                            ui.label("Base:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.image_import.exgfx_base_file)
                                    .desired_width(48.0)
                                    .hint_text(default_base),
                            );
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Choose image…").clicked()
                            && let Some(path) = crate::dialogs::choose_overworld_image()
                        {
                            let request = crate::document_loader::BoundedRead::new(
                                path,
                                image_import::MAX_OVERWORLD_IMAGE_BYTES,
                                "overworld image",
                            );
                            if let Err(error) = self.image_loader.start(vec![request]) {
                                self.error = Some(error);
                            }
                        }
                        if has_custom_gfx
                            && ui.button("Reset custom GFX").clicked()
                            && let Some(workspace) = self.main_layer2_workspace.as_mut()
                        {
                            push_main_undo(workspace);
                            workspace.gfx1c_override = None;
                            workspace.gfx1d_override = None;
                            workspace.gfx1e_override = None;
                            workspace.exgfx_overrides.clear();
                            sync_main_gfx_overrides(workspace, self.composed_map);
                            workspace.gfx_revision = workspace.gfx_revision.wrapping_add(1);
                            self.image_import.last_summary = None;
                            self.rendered_key = None;
                            self.raw_rendered_key = None;
                            self.map16_rendered_key = None;
                            self.direct_tile_rendered_map = None;
                        }
                    });
                });
                if let Some(summary) = self.image_import.last_summary.as_deref() {
                    ui.small(summary);
                }
                ui.small("Leaves Layer 1 roads, level dots, castles & sprites intact (GFX08).");
            });
    }

    fn poll_main_image_import(&mut self, context: &egui::Context, revision: u64) {
        let Some(result) = self.image_loader.show(context) else {
            return;
        };
        let bytes = match result.and_then(|loaded| loaded.into_exact::<1>("overworld image")) {
            Ok([(_, bytes)]) => bytes,
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        if self
            .main_layer2_workspace
            .as_ref()
            .is_some_and(|w| w.controller.revision() != revision)
        {
            self.error = Some("the ROM changed while the overworld image was loading".into());
            return;
        }
        if let Err(error) = self.import_overworld_image_bytes(&bytes) {
            self.error = Some(error);
        }
    }

    pub(super) fn import_overworld_image_bytes(&mut self, bytes: &[u8]) -> Result<String, String> {
        let map = self.composed_map.min(6);
        let (cursor_x, cursor_y) = if self.layer == 0 {
            ((self.x * 2).min(127), (self.y * 2).min(63))
        } else {
            (self.x.min(127), self.y.min(63))
        };
        let protected_rect = (self.image_import.protect_marquee
            && self.image_import.mode == image_import::ImageImportMode::FullMap)
            .then_some(
                self.tile_selection
                    .filter(|s| s.layer == 1)
                    .map(|s| s.bounds()),
            )
            .flatten();
        let imported = {
            let workspace = self
                .main_layer2_workspace
                .as_ref()
                .ok_or("playable main-overworld workspace is closed")?;
            let palette = active_main_palette(workspace, map, self.special_world_palette);
            image_import::import_overworld_image(
                bytes,
                &self.image_import,
                &palette,
                &workspace.assets.graphics.graphics.tiles,
                workspace.controller.layer(),
                map,
                cursor_x,
                cursor_y,
                protected_rect,
            )?
        };
        let exgfx_base = if self.image_import.save_to_exgfx {
            let trimmed = self.image_import.exgfx_base_file.trim();
            let base = if trimmed.is_empty() {
                0x100 + u16::try_from(map).unwrap_or(0) * 4
            } else {
                level_editor_forms::parse_hex_u16(trimmed, "ExGFX base file")?
            };
            if !(0x080..=0xffd).contains(&base) {
                return Err("ExGFX base file must be in hex range 080..FFD".into());
            }
            Some(base)
        } else {
            None
        };
        let workspace = self
            .main_layer2_workspace
            .as_mut()
            .ok_or("playable main-overworld workspace is closed")?;
        push_main_undo(workspace);
        if let Some(base) = exgfx_base {
            let record = workspace
                .overworld_settings
                .records
                .get_mut(map)
                .ok_or("submap index out of range")?;
            let mut header = lm_level::ExpandedLevelHeader::from(&*record);
            let mut bypass = header.super_graphics_bypass();
            bypass.enabled = true;
            for (slot_index, offset, bank_opt) in [
                (0usize, 0u16, imported.gfx1c),
                (1usize, 1u16, imported.gfx1d),
                (3usize, 2u16, imported.gfx1e),
            ] {
                if let Some(bank) = bank_opt {
                    let file_num = base + offset;
                    bypass.foreground_background[slot_index] = file_num;
                    workspace.exgfx_overrides.insert(file_num, bank);
                    workspace.gfx_revision = workspace.gfx_revision.wrapping_add(1);
                }
            }
            header
                .set_super_graphics_bypass(bypass)
                .map_err(|error| format!("invalid ExGFX bypass slot: {error:?}"))?;
            *record = lm_level::ExpandedLevelSettingsRecord::from(header);
            workspace.overworld_settings_revision =
                workspace.overworld_settings_revision.wrapping_add(1);
            self.exgfx_form_submap = None;
        } else {
            if let Some(gfx1c) = imported.gfx1c {
                workspace.gfx1c_override = Some(gfx1c);
                workspace.gfx_revision = workspace.gfx_revision.wrapping_add(1);
            }
            if let Some(gfx1d) = imported.gfx1d {
                workspace.gfx1d_override = Some(gfx1d);
                workspace.gfx_revision = workspace.gfx_revision.wrapping_add(1);
            }
            if let Some(gfx1e) = imported.gfx1e {
                workspace.gfx1e_override = Some(gfx1e);
                workspace.gfx_revision = workspace.gfx_revision.wrapping_add(1);
            }
        }
        sync_main_gfx_overrides(workspace, map);
        if let Some(palette) = imported.palette {
            set_active_main_palette(workspace, map, self.special_world_palette, palette);
        }
        if !imported.tile_updates.is_empty() {
            let edits: Vec<OverworldControllerEdit> = imported
                .tile_updates
                .into_iter()
                .map(|(x, y, tile)| OverworldControllerEdit::SetLayerTile {
                    layer: OverworldLayerId::Layer2,
                    x,
                    y,
                    tile,
                })
                .collect();
            workspace
                .controller
                .apply_edits(&edits)
                .map_err(|error| error.to_string())?;
        }
        self.image_import.last_summary = Some(imported.summary.clone());
        self.direct_tile_rendered_map = None;
        self.map16_rendered_key = None;
        self.invalidate();
        Ok(imported.summary)
    }

    fn main_submap_exgfx_bypass_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
        let map = self.composed_map;
        let Some((current_bypass, installed, staged_files)) =
            self.main_layer2_workspace.as_ref().and_then(|w| {
                let record = w.overworld_settings.records.get(map)?;
                let bypass = lm_level::ExpandedLevelHeader::from(record).super_graphics_bypass();
                let staged: Vec<u16> = w.exgfx_overrides.keys().copied().collect();
                Some((bypass, w.overworld_settings_installed, staged))
            })
        else {
            return;
        };
        if self.exgfx_form_submap != Some(map) {
            for (slot, file) in current_bypass.foreground_background.into_iter().enumerate() {
                self.exgfx_form_slots[slot] = format!("{file:03X}");
            }
            self.exgfx_form_submap = Some(map);
        }
        const LABELS: [&str; 6] = [
            "FG1 (1C)", "FG2 (1D)", "BG1 (08)", "FG3 (1E)", "BG2 (7F)", "BG3 (7F)",
        ];
        let title = format!("Submap {map:02X} ExGFX bypass");
        egui::CollapsingHeader::new(title)
            .id_salt("main-ow-exgfx-bypass")
            .default_open(false)
            .show(ui, |ui| {
                let mut enabled = current_bypass.enabled;
                if ui
                    .add_enabled(
                        !stale,
                        egui::Checkbox::new(&mut enabled, "Enable Super GFX bypass"),
                    )
                    .changed()
                    && let Some(workspace) = self.main_layer2_workspace.as_mut()
                    && let Some(_record) = workspace.overworld_settings.records.get_mut(map)
                {
                    push_main_undo(workspace);
                    let record = &mut workspace.overworld_settings.records[map];
                    let mut header = lm_level::ExpandedLevelHeader::from(&*record);
                    let mut bypass = header.super_graphics_bypass();
                    bypass.enabled = enabled;
                    if header.set_super_graphics_bypass(bypass).is_ok() {
                        *record = lm_level::ExpandedLevelSettingsRecord::from(header);
                        workspace.overworld_settings_revision =
                            workspace.overworld_settings_revision.wrapping_add(1);
                        sync_main_gfx_overrides(workspace, map);
                        self.direct_tile_rendered_map = None;
                        self.map16_rendered_key = None;
                        self.invalidate();
                    }
                }
                ui.add_enabled_ui(!stale, |ui| {
                    egui::Grid::new("main-ow-exgfx-slots-grid")
                        .num_columns(4)
                        .spacing([6.0, 4.0])
                        .show(ui, |ui| {
                            for (index, label) in LABELS.into_iter().enumerate() {
                                ui.small(label);
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.exgfx_form_slots[index])
                                        .desired_width(44.0)
                                        .hint_text("07F"),
                                );
                                if index % 2 == 1 {
                                    ui.end_row();
                                }
                            }
                        });
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Apply slots").clicked() {
                            let mut parsed = [0u16; 6];
                            let mut err = None;
                            for (index, text) in self.exgfx_form_slots.iter().enumerate() {
                                match level_editor_forms::parse_hex_u16(text.trim(), LABELS[index])
                                {
                                    Ok(value) if value <= 0x0fff => parsed[index] = value,
                                    Ok(_) => {
                                        err = Some(format!(
                                            "{} exceeds max hex value FFF",
                                            LABELS[index]
                                        ));
                                        break;
                                    }
                                    Err(message) => {
                                        err = Some(message);
                                        break;
                                    }
                                }
                            }
                            if let Some(message) = err {
                                self.error = Some(message);
                            } else if let Some(workspace) = self.main_layer2_workspace.as_mut() {
                                push_main_undo(workspace);
                                let record = &mut workspace.overworld_settings.records[map];
                                let mut header = lm_level::ExpandedLevelHeader::from(&*record);
                                let mut bypass = header.super_graphics_bypass();
                                bypass.foreground_background = parsed;
                                if let Err(error) = header.set_super_graphics_bypass(bypass) {
                                    self.error = Some(format!("invalid ExGFX slot: {error:?}"));
                                } else {
                                    *record = lm_level::ExpandedLevelSettingsRecord::from(header);
                                    workspace.overworld_settings_revision =
                                        workspace.overworld_settings_revision.wrapping_add(1);
                                    sync_main_gfx_overrides(workspace, map);
                                    self.exgfx_form_submap = None;
                                    self.direct_tile_rendered_map = None;
                                    self.map16_rendered_key = None;
                                    self.invalidate();
                                }
                            }
                        }
                        if ui.button("Reset defaults").clicked()
                            && let Some(workspace) = self.main_layer2_workspace.as_mut()
                        {
                            push_main_undo(workspace);
                            workspace.overworld_settings.records[map] =
                                lm_profile::smw_us_v1_default_special_expanded_settings_record();
                            workspace.overworld_settings_revision =
                                workspace.overworld_settings_revision.wrapping_add(1);
                            sync_main_gfx_overrides(workspace, map);
                            self.exgfx_form_submap = None;
                            self.direct_tile_rendered_map = None;
                            self.map16_rendered_key = None;
                            self.invalidate();
                        }
                    });
                });
                let runtime_note = if installed {
                    "Expanded settings: installed."
                } else {
                    "Expanded settings: pristine (auto-installs on commit)."
                };
                ui.small(format!("{runtime_note} Use 07F for unchanged slot."));
                if !staged_files.is_empty() {
                    let list = staged_files
                        .iter()
                        .map(|f| format!("{f:03X}"))
                        .collect::<Vec<_>>()
                        .join(", ");
                    ui.small(format!("Staged ExGFX files: {list}"));
                }
            });
    }

    fn main_submap_layer3_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
        let map = self.composed_map.min(6);
        let Some(record) = self
            .main_layer2_workspace
            .as_ref()
            .and_then(|w| w.overworld_settings.records.get(map))
            .map(|r| lm_overworld::OverworldLayer3SettingsRecord::from_bytes(*r.encoded()))
        else {
            return;
        };
        if self.layer3_form_submap != Some(map) {
            self.layer3_custom_tilemap = record.uses_custom_tilemap();
            self.layer3_custom_graphics = record.uses_custom_graphics();
            self.layer3_tilemap_file = format!("{:03X}", record.tilemap_file());
            self.layer3_tilemap_size = record.tilemap_size();
            self.layer3_tilemap_position = record.tilemap_position();
            for slot in 0..4 {
                self.layer3_gfx_slots[slot] =
                    format!("{:03X}", record.graphics_file(slot).unwrap_or(0));
            }
            self.layer3_form_submap = Some(map);
        }
        egui::CollapsingHeader::new(format!("Submap {map:02X} Layer 3 settings"))
            .id_salt("main-ow-layer3-settings")
            .default_open(false)
            .show(ui, |ui| {
                ui.add_enabled_ui(!stale, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(&mut self.layer3_custom_tilemap, "Custom tilemap");
                        ui.checkbox(&mut self.layer3_custom_graphics, "Custom GFX");
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.small("Map file:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.layer3_tilemap_file)
                                .desired_width(48.0)
                                .hint_text("000"),
                        );
                        ui.add(
                            egui::DragValue::new(&mut self.layer3_tilemap_size)
                                .range(0..=3)
                                .prefix("Sz "),
                        );
                        ui.add(
                            egui::DragValue::new(&mut self.layer3_tilemap_position)
                                .range(0..=7)
                                .prefix("Pos "),
                        );
                    });
                    ui.horizontal_wrapped(|ui| {
                        for slot in 0..4 {
                            ui.small(format!("G{slot}"));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.layer3_gfx_slots[slot])
                                    .desired_width(40.0)
                                    .hint_text("07F"),
                            );
                        }
                    });
                    if ui.button("Apply Layer 3 settings").clicked() {
                        let parsed =
                            (|| -> Result<lm_overworld::OverworldLayer3SettingsRecord, String> {
                                let mut edited = record.clone();
                                edited.set_uses_custom_tilemap(self.layer3_custom_tilemap);
                                edited.set_uses_custom_graphics(self.layer3_custom_graphics);
                                let tilemap_file = level_editor_forms::parse_hex_u16(
                                    self.layer3_tilemap_file.trim(),
                                    "Layer 3 tilemap file",
                                )?;
                                edited
                                    .set_tilemap_file(tilemap_file)
                                    .map_err(|e| e.to_string())?;
                                edited
                                    .set_tilemap_size(self.layer3_tilemap_size)
                                    .map_err(|e| e.to_string())?;
                                edited
                                    .set_tilemap_position(self.layer3_tilemap_position)
                                    .map_err(|e| e.to_string())?;
                                for slot in 0..4 {
                                    let gfx = level_editor_forms::parse_hex_u16(
                                        self.layer3_gfx_slots[slot].trim(),
                                        "Layer 3 GFX file",
                                    )?;
                                    edited
                                        .set_graphics_file(slot, gfx)
                                        .map_err(|e| e.to_string())?;
                                }
                                Ok(edited)
                            })();
                        match parsed {
                            Ok(edited) => {
                                if let Some(workspace) = self.main_layer2_workspace.as_mut() {
                                    let updated_rec =
                                        lm_level::ExpandedLevelSettingsRecord::from_encoded(
                                            *edited.encoded(),
                                        );
                                    if workspace.overworld_settings.records[map] != updated_rec {
                                        push_main_undo(workspace);
                                        workspace.overworld_settings.records[map] = updated_rec;
                                        workspace.overworld_settings_revision =
                                            workspace.overworld_settings_revision.wrapping_add(1);
                                        sync_main_gfx_overrides(workspace, map);
                                        self.exgfx_form_submap = None;
                                        self.layer3_form_submap = None;
                                        self.invalidate();
                                    }
                                }
                            }
                            Err(error) => self.error = Some(error),
                        }
                    }
                });
            });
    }

    fn main_special_event_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
        let Some(entry) = self
            .main_layer2_workspace
            .as_ref()
            .and_then(|w| w.special_events.as_ref())
            .and_then(|t| {
                let idx = self
                    .selected_special_event
                    .min(t.reveals.len().saturating_sub(1));
                Some((idx, t.reveals[idx], t.directions[idx]))
            })
        else {
            return;
        };
        let (selected, reveal, direction) = entry;
        self.selected_special_event = selected;
        if self.special_event_loaded != Some(selected) {
            self.special_event_source = format!("{:03X}", reveal.source_tile);
            self.special_event_direction = format!("{direction:02X}");
            self.special_event_loaded = Some(selected);
        }
        egui::CollapsingHeader::new("Special events (24 entries)")
            .id_salt("main-ow-special-events")
            .default_open(false)
            .show(ui, |ui| {
                let prev = self.selected_special_event;
                ui.add(egui::Slider::new(&mut self.selected_special_event, 0..=23).text("Entry"));
                if self.selected_special_event != prev {
                    self.special_event_loaded = None;
                }
                let dest_label = lm_overworld::decode_main_overworld_event_tile_index(
                    reveal.destination_tile >> 1,
                )
                .map_or_else(
                    || format!("raw {:04X}", reveal.destination_tile),
                    |(x, y)| {
                        if y < 64 {
                            format!("main ({x},{y})")
                        } else {
                            format!("sub ({x},{})", y - 64)
                        }
                    },
                );
                ui.small(format!("Dest: {dest_label}"));
                ui.horizontal_wrapped(|ui| {
                    compact_path_field(ui, "Src", &mut self.special_event_source);
                    compact_path_field(ui, "Dir", &mut self.special_event_direction);
                    if ui
                        .selectable_label(
                            self.paint_tool == MapPaintTool::SpecialEventReveal,
                            "Pick dst",
                        )
                        .clicked()
                    {
                        self.paint_tool = MapPaintTool::SpecialEventReveal;
                    }
                    if ui.add_enabled(!stale, egui::Button::new("Apply")).clicked() {
                        match (
                            level_editor_forms::parse_hex_u16(
                                self.special_event_source.trim(),
                                "special event source",
                            ),
                            level_editor_forms::parse_hex_u8(
                                self.special_event_direction.trim(),
                                "special event direction",
                            ),
                        ) {
                            (Ok(src), Ok(dir))
                                if src <= lm_overworld::EventRevealTable::MAX_TILE =>
                            {
                                if let Some(workspace) = self.main_layer2_workspace.as_mut()
                                    && let Some(table) = workspace.special_events.as_ref()
                                    && (table.reveals[selected].source_tile != src
                                        || table.directions[selected] != dir)
                                {
                                    push_main_undo(workspace);
                                    let table = workspace.special_events.as_mut().expect("checked");
                                    table.reveals[selected].source_tile = src;
                                    table.directions[selected] = dir;
                                    workspace.special_events_revision =
                                        workspace.special_events_revision.wrapping_add(1);
                                }
                            }
                            (Err(e), _) | (_, Err(e)) => self.error = Some(e),
                            (Ok(_), Ok(_)) => {
                                self.error = Some("special event source must be <= 7FF".into());
                            }
                        }
                    }
                });
            });
    }

    fn main_event_reveal_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
        let Some(entry_count) = self
            .main_layer2_workspace
            .as_ref()
            .and_then(|w| w.event_reveals.as_ref())
            .map(|t| t.entries.len())
        else {
            return;
        };
        if entry_count > 0 && self.selected_event_reveal >= entry_count {
            self.selected_event_reveal = entry_count - 1;
            self.event_reveal_loaded = None;
        }
        let selected = self.selected_event_reveal;
        let current_entry = self
            .main_layer2_workspace
            .as_ref()
            .and_then(|w| w.event_reveals.as_ref())
            .and_then(|t| t.entries.get(selected))
            .copied();
        if self.event_reveal_loaded != Some(selected)
            && let Some(entry) = current_entry
        {
            self.event_reveal_source = format!("{:03X}", entry.source_tile);
            self.event_reveal_loaded = Some(selected);
        }
        let title = format!("Event reveals ({entry_count} entries, $00-$77+)");
        egui::CollapsingHeader::new(title)
            .id_salt("main-ow-event-reveals")
            .default_open(false)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut self.show_event_reveal_overlays, "Show all");
                    if ui
                        .checkbox(&mut self.preview_event_reveals_up_to, "Preview 00..=sel")
                        .on_hover_text(
                            "Show Layer 1 event tiles and highlight cumulative 6x6 reveal footprints through the selected entry",
                        )
                        .changed()
                    {
                        self.rendered_key = None;
                    }
                });
                if entry_count > 0 {
                    ui.horizontal(|ui| {
                        ui.small("Entry:");
                        if ui.small_button("-").clicked() && self.selected_event_reveal > 0 {
                            self.selected_event_reveal -= 1;
                            self.event_reveal_loaded = None;
                        }
                        let mut sel = self.selected_event_reveal;
                        if ui
                            .add(
                                egui::DragValue::new(&mut sel)
                                    .range(0..=entry_count.saturating_sub(1))
                                    .custom_formatter(|v, _| format!("{:02X}", v as usize)),
                            )
                            .changed()
                        {
                            self.selected_event_reveal = sel;
                            self.event_reveal_loaded = None;
                        }
                        if ui.small_button("+").clicked()
                            && self.selected_event_reveal + 1 < entry_count
                        {
                            self.selected_event_reveal += 1;
                            self.event_reveal_loaded = None;
                        }
                        if let Some(entry) = current_entry {
                            let dest_label = lm_overworld::decode_main_overworld_event_tile_index(
                                entry.destination_tile >> 1,
                            )
                            .map_or_else(
                                || format!("raw {:04X}", entry.destination_tile),
                                |(x, y)| {
                                    if y < 64 {
                                        format!("main ({x},{y})")
                                    } else {
                                        format!("sub ({x},{})", y - 64)
                                    }
                                },
                            );
                            ui.small(dest_label);
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.small("Source:");
                        ui.add_enabled(
                            !stale,
                            egui::TextEdit::singleline(&mut self.event_reveal_source)
                                .desired_width(48.0)
                                .hint_text("000"),
                        );
                        if ui.add_enabled(!stale, egui::Button::new("Apply")).clicked() {
                            match level_editor_forms::parse_hex_u16(
                                self.event_reveal_source.trim(),
                                "event source tile",
                            ) {
                                Ok(src) if src <= lm_overworld::EventRevealTable::MAX_TILE => {
                                    if let Some(workspace) = self.main_layer2_workspace.as_mut()
                                        && let Some(table) = workspace.event_reveals.as_ref()
                                        && table
                                            .entries
                                            .get(selected)
                                            .is_some_and(|e| e.source_tile != src)
                                    {
                                        push_main_undo(workspace);
                                        let table =
                                            workspace.event_reveals.as_mut().expect("checked");
                                        table.entries[selected].source_tile = src;
                                        workspace.event_reveals_revision =
                                            workspace.event_reveals_revision.wrapping_add(1);
                                        self.event_reveal_loaded = None;
                                    }
                                }
                                Ok(_) => {
                                    self.error = Some("event source tile must be <= 7FF".into());
                                }
                                Err(message) => self.error = Some(message),
                            }
                        }
                        if ui
                            .selectable_label(
                                self.paint_tool == MapPaintTool::EventReveal,
                                "Pick on canvas",
                            )
                            .on_hover_text("Click the overworld map to place this reveal anchor")
                            .clicked()
                        {
                            self.paint_tool = MapPaintTool::EventReveal;
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.small("Nudge:");
                        for (label, dx, dy) in
                            [("<", -1i16, 0i16), (">", 1, 0), ("^", 0, -1), ("v", 0, 1)]
                        {
                            if ui
                                .add_enabled(!stale, egui::Button::new(label).small())
                                .clicked()
                                && let Some(workspace) = self.main_layer2_workspace.as_mut()
                                && let Some(table) = workspace.event_reveals.as_ref()
                            {
                                let mut staged = table.clone();
                                match staged.relocate_selection(&[selected], dx, dy) {
                                    Ok(Some(_)) => {
                                        push_main_undo(workspace);
                                        workspace.event_reveals = Some(staged);
                                        workspace.event_reveals_revision =
                                            workspace.event_reveals_revision.wrapping_add(1);
                                    }
                                    Ok(None) => {}
                                    Err(error) => {
                                        self.error =
                                            Some(format!("could not nudge reveal: {error}"));
                                    }
                                }
                            }
                        }
                        if ui
                            .add_enabled(
                                !stale && entry_count < lm_overworld::EventRevealTable::MAX_ENTRIES,
                                egui::Button::new("Add").small(),
                            )
                            .clicked()
                            && let Some(workspace) = self.main_layer2_workspace.as_mut()
                        {
                            push_main_undo(workspace);
                            let table = workspace.event_reveals.as_mut().expect("checked");
                            let dest = current_entry.map_or(0, |e| e.destination_tile);
                            table.entries.push(lm_overworld::EventReveal {
                                source_tile: 0,
                                destination_tile: dest,
                            });
                            self.selected_event_reveal = table.entries.len() - 1;
                            self.event_reveal_loaded = None;
                            workspace.event_reveals_revision =
                                workspace.event_reveals_revision.wrapping_add(1);
                        }
                        if ui
                            .add_enabled(
                                !stale && entry_count > 1,
                                egui::Button::new("Remove").small(),
                            )
                            .clicked()
                            && let Some(workspace) = self.main_layer2_workspace.as_mut()
                        {
                            push_main_undo(workspace);
                            let table = workspace.event_reveals.as_mut().expect("checked");
                            table.entries.remove(selected);
                            self.selected_event_reveal =
                                selected.min(table.entries.len().saturating_sub(1));
                            self.event_reveal_loaded = None;
                            workspace.event_reveals_revision =
                                workspace.event_reveals_revision.wrapping_add(1);
                        }
                    });
                }
                if let Some(buffers) = self
                    .main_layer2_workspace
                    .as_ref()
                    .and_then(|w| w.event_tilemaps.as_ref())
                {
                    let non_zero = buffers
                        .primary_bytes()[..lm_overworld::EventTilemapBuffers::WORD_COUNT]
                        .iter()
                        .filter(|&&b| b != 0)
                        .count();
                    ui.separator();
                    ui.small(format!(
                        "Layer 1 event-tilemap cell ({non_zero}/{} non-zero event cells):",
                        lm_overworld::EventTilemapBuffers::WORD_COUNT
                    ));
                    let cell_xy = if self.layer == 0 {
                        (self.x.min(63), self.y.min(31))
                    } else {
                        ((self.x / 2).min(63), (self.y / 2).min(31))
                    };
                    if let Some(cell) = layer1_cell_index(cell_xy.0, cell_xy.1) {
                        if self.event_cell_loaded != Some(cell_xy) {
                            self.event_cell_index = format!("{:02X}", buffers.primary_bytes()[cell]);
                            self.event_cell_aux = format!(
                                "{:02X}",
                                buffers.primary_bytes()
                                    [lm_overworld::EventTilemapBuffers::WORD_COUNT + cell]
                            );
                            self.event_cell_high =
                                format!("{:02X}", buffers.secondary_high_bytes()[cell]);
                            self.event_cell_loaded = Some(cell_xy);
                        }
                        ui.horizontal_wrapped(|ui| {
                            compact_path_field(ui, "Ev", &mut self.event_cell_index);
                            compact_path_field(ui, "Aux", &mut self.event_cell_aux);
                            compact_path_field(ui, "Hi", &mut self.event_cell_high);
                            if ui
                                .add_enabled(!stale, egui::Button::new("Apply cell").small())
                                .clicked()
                            {
                                match (
                                    level_editor_forms::parse_hex_u8(
                                        self.event_cell_index.trim(),
                                        "event index",
                                    ),
                                    level_editor_forms::parse_hex_u8(
                                        self.event_cell_aux.trim(),
                                        "event aux byte",
                                    ),
                                    level_editor_forms::parse_hex_u8(
                                        self.event_cell_high.trim(),
                                        "Layer 1 high byte",
                                    ),
                                ) {
                                    (Ok(ev), Ok(aux), Ok(hi)) => {
                                        if let Some(workspace) = self.main_layer2_workspace.as_mut()
                                            && let Some(cur) = workspace.event_tilemaps.as_ref()
                                        {
                                            let aux_off =
                                                lm_overworld::EventTilemapBuffers::WORD_COUNT + cell;
                                            if cur.primary_bytes()[cell] != ev
                                                || cur.primary_bytes()[aux_off] != aux
                                                || cur.secondary_high_bytes()[cell] != hi
                                            {
                                                push_main_undo(workspace);
                                                let buf = workspace
                                                    .event_tilemaps
                                                    .as_mut()
                                                    .expect("checked");
                                                buf.primary_bytes_mut()[cell] = ev;
                                                buf.primary_bytes_mut()[aux_off] = aux;
                                                buf.secondary_high_bytes_mut()[cell] = hi;
                                                workspace.event_tilemaps_revision = workspace
                                                    .event_tilemaps_revision
                                                    .wrapping_add(1);
                                            }
                                        }
                                    }
                                    (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => {
                                        self.error = Some(e);
                                    }
                                }
                            }
                        });
                    }
                }
                ui.small("Commits atomically via expanded RATS block if > 112 ($70) entries.");
            });
    }

    fn main_sprite_hit_test(&self, map: usize, local_px: (usize, usize)) -> Option<usize> {
        let records = self
            .main_layer2_workspace
            .as_ref()?
            .native_sprites
            .as_ref()?
            .table()
            .maps
            .get(map)?;
        records
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, sprite)| {
                let sx = usize::from(sprite.x & 0x01ff);
                let sy = usize::from(sprite.y & 0x01ff);
                (local_px.0 >= sx
                    && local_px.0 < sx.saturating_add(16)
                    && local_px.1 >= sy
                    && local_px.1 < sy.saturating_add(16))
                .then_some(index)
            })
    }

    fn finish_main_sprite_drag(
        &mut self,
        drag: &NativeSpriteDrag,
        destination: (usize, usize),
    ) -> Result<(), String> {
        let workspace = self
            .main_layer2_workspace
            .as_mut()
            .ok_or("playable overworld workspace is closed")?;
        let snapshot = snapshot_main_workspace(workspace);
        let sprites = workspace
            .native_sprites
            .as_mut()
            .ok_or("overworld sprite stream is unavailable")?;
        let records = sprites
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
        sprites
            .apply_edits(&edits)
            .map_err(|error| error.to_string())?;
        let count = sprites.table().maps[drag.map].len();
        push_main_undo_snapshot(workspace, snapshot);
        workspace.native_sprites_revision = workspace.native_sprites_revision.wrapping_add(1);
        if drag.kind == NativeSpriteDragKind::Duplicate {
            self.native_sprite_selection =
                (count.saturating_sub(drag.selected.len())..count).collect();
        }
        if let Some(index) = self.native_sprite_selection.first().copied() {
            self.native_sprite.map = drag.map;
            self.native_sprite.index = index;
            self.load_native_sprite_form();
        }
        Ok(())
    }

    fn delete_main_sprite_selection(&mut self) -> Result<(), String> {
        if self.native_sprite_selection.is_empty() {
            return Ok(());
        }
        let map = self.composed_map.min(6);
        let edits = native_sprite_selection_remove_edits(map, &self.native_sprite_selection);
        let workspace = self
            .main_layer2_workspace
            .as_mut()
            .ok_or("playable overworld workspace is closed")?;
        let snapshot = snapshot_main_workspace(workspace);
        let sprites = workspace
            .native_sprites
            .as_mut()
            .ok_or("overworld sprite stream is unavailable")?;
        sprites
            .apply_edits(&edits)
            .map_err(|error| error.to_string())?;
        let remaining = sprites.table().maps[map].len();
        push_main_undo_snapshot(workspace, snapshot);
        workspace.native_sprites_revision = workspace.native_sprites_revision.wrapping_add(1);
        self.native_sprite_selection.clear();
        self.native_sprite.map = map;
        self.native_sprite.index = self.native_sprite.index.min(remaining.saturating_sub(1));
        self.native_sprite_drag = None;
        self.native_sprite_marquee = None;
        if remaining > 0 {
            self.load_native_sprite_form();
        }
        Ok(())
    }

    fn main_native_sprite_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
        let map = self.composed_map.min(6);
        let Some(count) = self
            .main_layer2_workspace
            .as_ref()
            .and_then(|w| w.native_sprites.as_ref())
            .and_then(|s| s.table().maps.get(map))
            .map(Vec::len)
        else {
            return;
        };
        if self.native_sprite.map != map {
            self.native_sprite.map = map;
            self.native_sprite.index = 0;
            self.native_sprite_selection.clear();
            if count > 0 {
                self.load_native_sprite_form();
            }
        }
        let title = format!("Overworld sprites (submap {map:02X}: {count})");
        egui::CollapsingHeader::new(title)
            .id_salt("main-ow-native-sprites")
            .default_open(false)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .selectable_label(
                            self.paint_tool == MapPaintTool::NativeSprite,
                            "Sprite tool",
                        )
                        .clicked()
                    {
                        self.paint_tool = MapPaintTool::NativeSprite;
                    }
                    let cursor_x = if self.layer == 0 {
                        ((self.x % 32) * 16).min(504) as u16
                    } else {
                        ((self.x % 64) * 8).min(504) as u16
                    };
                    let cursor_y = if self.layer == 0 {
                        ((self.y % 32) * 16).min(504) as u16
                    } else {
                        ((self.y % 64) * 8).min(504) as u16
                    };
                    if ui
                        .add_enabled(
                            !stale && count < lm_overworld::CUSTOM_OVERWORLD_SPRITES_PER_MAP,
                            egui::Button::new("Add at cursor"),
                        )
                        .clicked()
                    {
                        let sprite_id = level_editor_forms::parse_hex_u8(
                            self.native_sprite.id.trim(),
                            "sprite ID",
                        )
                        .unwrap_or(0);
                        let extra_len = self
                            .main_layer2_workspace
                            .as_ref()
                            .and_then(|w| w.native_sprites.as_ref())
                            .and_then(|s| s.required_extra_len(sprite_id))
                            .unwrap_or(1);
                        let sprite = lm_overworld::NativeCustomOverworldSprite {
                            id: sprite_id,
                            x: cursor_x,
                            y: cursor_y,
                            screen: 0,
                            extra: vec![0; extra_len],
                        };
                        if let Some(workspace) = self.main_layer2_workspace.as_mut() {
                            let snapshot = snapshot_main_workspace(workspace);
                            if let Some(sprites) = workspace.native_sprites.as_mut() {
                                match sprites.apply_edits(&[
                                    NativeCustomOverworldSpriteEdit::Insert {
                                        map,
                                        index: count,
                                        sprite,
                                    },
                                ]) {
                                    Ok(()) => {
                                        push_main_undo_snapshot(workspace, snapshot);
                                        workspace.native_sprites_revision =
                                            workspace.native_sprites_revision.wrapping_add(1);
                                        self.native_sprite.map = map;
                                        self.native_sprite.index = count;
                                        self.native_sprite_selection.clear();
                                        self.native_sprite_selection.insert(count);
                                        self.load_native_sprite_form();
                                    }
                                    Err(error) => self.error = Some(error.to_string()),
                                }
                            }
                        }
                    }
                });
                if count > 0 {
                    let prev = self.native_sprite.index.min(count - 1);
                    self.native_sprite.index = prev;
                    ui.add(
                        egui::Slider::new(&mut self.native_sprite.index, 0..=count - 1)
                            .text("Record"),
                    );
                    if self.native_sprite.index != prev {
                        self.native_sprite_selection.clear();
                        self.native_sprite_selection
                            .insert(self.native_sprite.index);
                        self.load_native_sprite_form();
                    }
                    ui.horizontal_wrapped(|ui| {
                        compact_path_field(ui, "ID", &mut self.native_sprite.id);
                        compact_path_field(ui, "X", &mut self.native_sprite.x);
                        compact_path_field(ui, "Y", &mut self.native_sprite.y);
                        compact_path_field(ui, "Scr", &mut self.native_sprite.screen);
                    });
                    ui.horizontal(|ui| {
                        ui.small("Extra");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.native_sprite.extra)
                                .desired_width(120.0)
                                .hint_text("00"),
                        );
                    });
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(!stale, egui::Button::new("Apply")).clicked() {
                            match self.parse_native_sprite() {
                                Ok(sprite) => {
                                    if let Some(workspace) = self.main_layer2_workspace.as_mut() {
                                        let snapshot = snapshot_main_workspace(workspace);
                                        if let Some(sprites) = workspace.native_sprites.as_mut() {
                                            match sprites.apply_edits(&[
                                                NativeCustomOverworldSpriteEdit::Replace {
                                                    map,
                                                    index: self.native_sprite.index,
                                                    sprite,
                                                },
                                            ]) {
                                                Ok(()) => {
                                                    push_main_undo_snapshot(workspace, snapshot);
                                                    workspace.native_sprites_revision = workspace
                                                        .native_sprites_revision
                                                        .wrapping_add(1);
                                                }
                                                Err(error) => self.error = Some(error.to_string()),
                                            }
                                        }
                                    }
                                }
                                Err(error) => self.error = Some(error),
                            }
                        }
                        if ui
                            .add_enabled(
                                !stale && !self.native_sprite_selection.is_empty(),
                                egui::Button::new("Delete sel"),
                            )
                            .clicked()
                            && let Err(error) = self.delete_main_sprite_selection()
                        {
                            self.error = Some(error);
                        }
                        if ui
                            .add_enabled(
                                !stale && self.native_sprite.index > 0,
                                egui::Button::new("Up").small(),
                            )
                            .clicked()
                            && let Some(workspace) = self.main_layer2_workspace.as_mut()
                        {
                            let from = self.native_sprite.index;
                            let snapshot = snapshot_main_workspace(workspace);
                            if let Some(sprites) = workspace.native_sprites.as_mut() {
                                match sprites.apply_edits(&[
                                    NativeCustomOverworldSpriteEdit::MoveBefore {
                                        map,
                                        from,
                                        before: from - 1,
                                    },
                                ]) {
                                    Ok(()) => {
                                        push_main_undo_snapshot(workspace, snapshot);
                                        workspace.native_sprites_revision =
                                            workspace.native_sprites_revision.wrapping_add(1);
                                        self.native_sprite.index = from - 1;
                                        self.native_sprite_selection.clear();
                                        self.native_sprite_selection.insert(from - 1);
                                    }
                                    Err(error) => self.error = Some(error.to_string()),
                                }
                            }
                        }
                        if ui
                            .add_enabled(
                                !stale && self.native_sprite.index + 1 < count,
                                egui::Button::new("Down").small(),
                            )
                            .clicked()
                            && let Some(workspace) = self.main_layer2_workspace.as_mut()
                        {
                            let from = self.native_sprite.index;
                            let snapshot = snapshot_main_workspace(workspace);
                            if let Some(sprites) = workspace.native_sprites.as_mut() {
                                match sprites.apply_edits(&[
                                    NativeCustomOverworldSpriteEdit::MoveBefore {
                                        map,
                                        from,
                                        before: from + 2,
                                    },
                                ]) {
                                    Ok(()) => {
                                        push_main_undo_snapshot(workspace, snapshot);
                                        workspace.native_sprites_revision =
                                            workspace.native_sprites_revision.wrapping_add(1);
                                        self.native_sprite.index = from + 1;
                                        self.native_sprite_selection.clear();
                                        self.native_sprite_selection.insert(from + 1);
                                    }
                                    Err(error) => self.error = Some(error.to_string()),
                                }
                            }
                        }
                    });
                } else {
                    ui.small("No custom overworld sprites on this submap.");
                }
            });
    }

    fn load_main_warp_link(&mut self) {
        let Some(link) = self
            .main_layer2_workspace
            .as_ref()
            .and_then(|w| w.warps.as_ref())
            .and_then(|warps| warps.links.get(self.main_warp.index))
            .copied()
        else {
            self.main_warp.loaded = None;
            return;
        };
        self.main_warp.set(link);
    }

    fn apply_main_warp_link(&mut self) -> Result<(), String> {
        let link = self.main_warp.parse()?;
        let workspace = self
            .main_layer2_workspace
            .as_mut()
            .ok_or("playable overworld workspace is closed")?;
        let current = workspace
            .warps
            .as_ref()
            .ok_or("overworld warps are unavailable")?;
        if current.links.get(self.main_warp.index) == Some(&link) {
            return Ok(());
        }
        let mut staged = current.clone();
        if self.main_warp.index >= staged.links.len() {
            return Err("warp link index out of range".into());
        }
        staged.links[self.main_warp.index] = link;
        staged.encode_planes().map_err(|error| error.to_string())?;
        push_main_undo(workspace);
        workspace.warps = Some(staged);
        workspace.warps_revision = workspace.warps_revision.wrapping_add(1);
        self.main_warp.loaded = Some(self.main_warp.index);
        Ok(())
    }

    fn add_main_warp_link(&mut self) -> Result<(), String> {
        let link = self.main_warp.parse()?;
        let workspace = self
            .main_layer2_workspace
            .as_mut()
            .ok_or("playable overworld workspace is closed")?;
        let current = workspace
            .warps
            .as_ref()
            .ok_or("overworld warps are unavailable")?;
        if current.links.len() >= lm_overworld::OverworldWarpLinkTable::MAX_LINKS {
            return Err("warp table already has the maximum 256 links".into());
        }
        let mut staged = current.clone();
        staged.links.push(link);
        staged.encode_planes().map_err(|error| error.to_string())?;
        let index = staged.links.len() - 1;
        push_main_undo(workspace);
        workspace.warps = Some(staged);
        workspace.warps_revision = workspace.warps_revision.wrapping_add(1);
        self.main_warp.index = index;
        self.load_main_warp_link();
        Ok(())
    }

    fn remove_main_warp_link(&mut self) -> Result<(), String> {
        let workspace = self
            .main_layer2_workspace
            .as_mut()
            .ok_or("playable overworld workspace is closed")?;
        let current = workspace
            .warps
            .as_ref()
            .ok_or("overworld warps are unavailable")?;
        if current.links.len() <= 1 || self.main_warp.index >= current.links.len() {
            return Err("cannot remove the final warp link entry".into());
        }
        let mut staged = current.clone();
        staged.links.remove(self.main_warp.index);
        staged.encode_planes().map_err(|error| error.to_string())?;
        let next = self.main_warp.index.min(staged.links.len() - 1);
        push_main_undo(workspace);
        workspace.warps = Some(staged);
        workspace.warps_revision = workspace.warps_revision.wrapping_add(1);
        self.main_warp.index = next;
        self.load_main_warp_link();
        Ok(())
    }

    fn main_warp_link_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
        let Some(count) = self
            .main_layer2_workspace
            .as_ref()
            .and_then(|w| w.warps.as_ref())
            .map(|warps| warps.links.len())
        else {
            return;
        };
        if count > 0 && self.main_warp.index >= count {
            self.main_warp.index = count - 1;
            self.main_warp.loaded = None;
        }
        if self.main_warp.loaded != Some(self.main_warp.index) && count > 0 {
            self.load_main_warp_link();
        }
        egui::CollapsingHeader::new(format!("Star / Pipe warps ({count} links)"))
            .id_salt("main-ow-warp-links")
            .default_open(false)
            .show(ui, |ui| {
                if count > 0 {
                    let prev = self.main_warp.index;
                    ui.add(
                        egui::Slider::new(&mut self.main_warp.index, 0..=count - 1).text("Link"),
                    );
                    if self.main_warp.index != prev {
                        self.load_main_warp_link();
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    ui.small("Src");
                    compact_path_field(ui, "V", &mut self.main_warp.source_vertical);
                    compact_path_field(ui, "H", &mut self.main_warp.source_horizontal);
                    if ui
                        .selectable_label(self.paint_tool == MapPaintTool::WarpSource, "Pick")
                        .clicked()
                    {
                        self.paint_tool = MapPaintTool::WarpSource;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.small("Dst");
                    compact_path_field(ui, "V", &mut self.main_warp.destination_vertical);
                    compact_path_field(ui, "H", &mut self.main_warp.destination_horizontal);
                    if ui
                        .selectable_label(self.paint_tool == MapPaintTool::WarpDestination, "Pick")
                        .clicked()
                    {
                        self.paint_tool = MapPaintTool::WarpDestination;
                    }
                });
                if let Ok(parsed) = self.main_warp.parse() {
                    let src_str = decode_warp_source_pixel(parsed.source).map_or_else(
                        || "unset".into(),
                        |(s, px, py)| format!("M{s:02X} ({},{})", px / 16, py / 16),
                    );
                    let dst_str = decode_warp_dest_pixel(parsed.destination).map_or_else(
                        || "one-way/unset".into(),
                        |(s, px, py)| format!("M{s:02X} ({},{})", px / 16, py / 16),
                    );
                    ui.small(format!("{src_str} -> {dst_str}"));
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(!stale && count > 0, egui::Button::new("Apply"))
                        .clicked()
                        && let Err(error) = self.apply_main_warp_link()
                    {
                        self.error = Some(error);
                    }
                    if ui
                        .add_enabled(!stale, egui::Button::new("One-way").small())
                        .on_hover_text("Clear destination to FFFF (one-way warp)")
                        .clicked()
                    {
                        self.main_warp.destination_vertical = "FFFF".into();
                        self.main_warp.destination_horizontal = "FFFF".into();
                    }
                    if ui
                        .add_enabled(!stale, egui::Button::new("Clear").small())
                        .on_hover_text("Clear both source and destination to FFFF")
                        .clicked()
                    {
                        self.main_warp.source_vertical = "FFFF".into();
                        self.main_warp.source_horizontal = "FFFF".into();
                        self.main_warp.destination_vertical = "FFFF".into();
                        self.main_warp.destination_horizontal = "FFFF".into();
                    }
                    if ui
                        .add_enabled(
                            !stale && count < lm_overworld::OverworldWarpLinkTable::MAX_LINKS,
                            egui::Button::new("Add").small(),
                        )
                        .clicked()
                        && let Err(error) = self.add_main_warp_link()
                    {
                        self.error = Some(error);
                    }
                    if ui
                        .add_enabled(!stale && count > 1, egui::Button::new("Remove").small())
                        .clicked()
                        && let Err(error) = self.remove_main_warp_link()
                    {
                        self.error = Some(error);
                    }
                });
            });
    }

    fn main_animation_option_controls(
        &mut self,
        ui: &mut egui::Ui,
        stale: bool,
        catalog: Option<&LocalizationCatalog>,
    ) -> Option<Command> {
        let map = self.composed_map.min(6);
        let (installed, staged_any, current) = {
            let workspace = self.main_layer2_workspace.as_ref()?;
            (
                workspace.assets.animation_options_runtime_installed,
                workspace.has_non_path_changes() || workspace.paths != workspace.original_paths,
                workspace.assets.animation_options[map],
            )
        };
        let mut command = None;
        egui::CollapsingHeader::new(format!("Animation options (submap {map:02X})"))
            .id_salt("main-ow-animation-options")
            .default_open(false)
            .show(ui, |ui| {
                let mut edited = current;
                ui.add_enabled_ui(!stale, |ui| {
                    ui.add_enabled_ui(installed, |ui| {
                        for (label, feature) in [
                            (
                                Key::OverworldAnimationOriginalPalette,
                                lm_graphics::ExAnimationFeature::PaletteAnimation,
                            ),
                            (
                                Key::OverworldAnimationOriginalTiles,
                                lm_graphics::ExAnimationFeature::VanillaAnimation,
                            ),
                            (
                                Key::OverworldAnimationGlobalFeature,
                                lm_graphics::ExAnimationFeature::GlobalExAnimation,
                            ),
                            (
                                Key::OverworldAnimationMapFeature,
                                lm_graphics::ExAnimationFeature::LevelExAnimation,
                            ),
                        ] {
                            let mut enabled = edited.features.enabled(feature);
                            if ui.checkbox(&mut enabled, ow_text(catalog, label)).changed() {
                                edited.features.set_enabled(feature, enabled);
                            }
                        }
                    });
                    ui.checkbox(
                        &mut edited.original_lightning,
                        ow_text(catalog, Key::OverworldAnimationOriginalLightning),
                    );
                });
                if edited != current
                    && let Some(workspace) = self.main_layer2_workspace.as_mut()
                {
                    push_main_undo(workspace);
                    workspace.assets.animation_options[map] = edited;
                    workspace.animation_options_revision =
                        workspace.animation_options_revision.wrapping_add(1);
                    self.rendered_key = None;
                }
                if !installed {
                    ui.small(ow_text(catalog, Key::OverworldAnimationRuntimeRequired));
                    if ui
                        .add_enabled(
                            !stale && !staged_any,
                            egui::Button::new(ow_text(
                                catalog,
                                Key::OverworldAnimationInstallRuntime,
                            )),
                        )
                        .clicked()
                    {
                        match self.prepare_main_animation_runtime_install() {
                            Ok(cmd) => command = Some(cmd),
                            Err(error) => self.error = Some(error),
                        }
                    }
                    if staged_any {
                        ui.small(ow_text(catalog, Key::OverworldAnimationInstallBlocked));
                    }
                }
            });
        command
    }

    fn main_submap_exanimation_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
        let map = self.composed_map.min(6);
        let (installed, slot_count, current_record) = {
            let Some(workspace) = self.main_layer2_workspace.as_ref() else {
                return;
            };
            let installed = workspace.overworld_animation_auxiliary.is_some();
            let anim = workspace.assets.submap_exanimations[map].as_ref();
            let count = anim.map_or(0, |a| a.records.len());
            let record = anim.and_then(|a| a.records.get(self.main_exanim_slot).cloned());
            (installed, count, record)
        };
        let title = format!("Submap {map:02X} ExAnimation ({slot_count} slots)");
        egui::CollapsingHeader::new(title)
            .id_salt("main-ow-submap-exanimation")
            .default_open(false)
            .show(ui, |ui| {
                if !installed {
                    ui.small("Install the overworld animation runtime above to add or save custom submap ExAnimation slots.");
                    return;
                }
                if slot_count > 0 && self.main_exanim_slot >= slot_count {
                    self.main_exanim_slot = slot_count - 1;
                    self.main_exanim_slot_loaded = None;
                }
                if slot_count > 0 {
                    let prev = self.main_exanim_slot;
                    ui.add(
                        egui::Slider::new(&mut self.main_exanim_slot, 0..=slot_count - 1)
                            .text("Slot"),
                    );
                    if self.main_exanim_slot != prev {
                        self.main_exanim_slot_loaded = None;
                    }
                    if self.main_exanim_slot_loaded != Some((map, self.main_exanim_slot))
                        && let Some(rec) = current_record.as_ref()
                    {
                        let modes = lifecycle::smw_exanimation_double_size_modes();
                        let double = modes[usize::from(rec.trigger())];
                        self.main_exanim_kind = format!("{:02X}", rec.kind());
                        self.main_exanim_trigger = format!("{:02X}", rec.trigger());
                        self.main_exanim_dest = format!("{:04X}", rec.destination());
                        self.main_exanim_dest_flag = rec.destination_flag();
                        self.main_exanim_frames = rec
                            .frame_bytes(double)
                            .iter()
                            .map(|b| format!("{b:02X}"))
                            .collect::<Vec<_>>()
                            .join(" ");
                        self.main_exanim_slot_loaded = Some((map, self.main_exanim_slot));
                    }
                    ui.horizontal_wrapped(|ui| {
                        compact_path_field(ui, "Type", &mut self.main_exanim_kind);
                        compact_path_field(ui, "Trig", &mut self.main_exanim_trigger);
                        compact_path_field(ui, "Dst", &mut self.main_exanim_dest);
                        ui.checkbox(&mut self.main_exanim_dest_flag, "Flag");
                    });
                    ui.horizontal(|ui| {
                        ui.small("Frames");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.main_exanim_frames)
                                .desired_width(160.0)
                                .hint_text("hex bytes"),
                        );
                    });
                } else {
                    ui.small("No custom ExAnimation slots on this submap yet.");
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(!stale && slot_count < 32, egui::Button::new("Add slot").small())
                        .clicked()
                        && let Some(workspace) = self.main_layer2_workspace.as_mut()
                    {
                        push_main_undo(workspace);
                        let anim = workspace.assets.submap_exanimations[map].get_or_insert_with(
                            || lm_graphics::CompactExAnimation {
                                header_value: 0,
                                setting: 0,
                                trigger_mask: 0,
                                trigger_values: [0; 16],
                                records: Vec::new(),
                            },
                        );
                        anim.records.push(lm_graphics::ExAnimationRecord::inactive());
                        self.main_exanim_slot = anim.records.len() - 1;
                        self.main_exanim_slot_loaded = None;
                        workspace.submap_exanimations_revision =
                            workspace.submap_exanimations_revision.wrapping_add(1);
                        self.rendered_key = None;
                    }
                    if slot_count > 0
                        && ui
                            .add_enabled(!stale, egui::Button::new("Apply slot").small())
                            .clicked()
                    {
                        match build_exanimation_record(
                            &self.main_exanim_kind,
                            &self.main_exanim_trigger,
                            &self.main_exanim_dest,
                            self.main_exanim_dest_flag,
                            &self.main_exanim_frames,
                        ) {
                            Ok(record) => {
                                if let Some(workspace) = self.main_layer2_workspace.as_mut() {
                                    push_main_undo(workspace);
                                    if let Some(anim) =
                                        workspace.assets.submap_exanimations[map].as_mut()
                                        && let Some(slot) =
                                            anim.records.get_mut(self.main_exanim_slot)
                                    {
                                        *slot = record;
                                        workspace.submap_exanimations_revision = workspace
                                            .submap_exanimations_revision
                                            .wrapping_add(1);
                                        self.rendered_key = None;
                                    }
                                }
                            }
                            Err(error) => self.error = Some(error),
                        }
                    }
                    if slot_count > 0
                        && ui
                            .add_enabled(!stale, egui::Button::new("Remove").small())
                            .clicked()
                        && let Some(workspace) = self.main_layer2_workspace.as_mut()
                    {
                        push_main_undo(workspace);
                        if let Some(anim) = workspace.assets.submap_exanimations[map].as_mut() {
                            anim.records.remove(self.main_exanim_slot);
                            if anim.records.is_empty() {
                                workspace.assets.submap_exanimations[map] = None;
                            }
                        }
                        self.main_exanim_slot = self.main_exanim_slot.saturating_sub(1);
                        self.main_exanim_slot_loaded = None;
                        workspace.submap_exanimations_revision =
                            workspace.submap_exanimations_revision.wrapping_add(1);
                        self.rendered_key = None;
                    }
                });
            });
    }

    fn main_overworld_music_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
        let map = self.composed_map.min(6);
        let Some(music) = self
            .main_layer2_workspace
            .as_ref()
            .and_then(|w| w.overworld_music)
        else {
            return;
        };
        let song_label = |track: u8| -> String {
            if let Some(name) = lm_profile::OVERWORLD_SONG_LABELS.get(usize::from(track)) {
                format!("{track:02X}: {name}")
            } else {
                format!("{track:02X}: Custom")
            }
        };
        egui::CollapsingHeader::new(format!("Submap {map:02X} music"))
            .id_salt("main-ow-submap-music")
            .default_open(false)
            .show(ui, |ui| {
                let mut edited = music;
                ui.add_enabled_ui(!stale, |ui| {
                    for (id_salt, label, slot) in [
                        ("main-ow-music-normal", "Normal", &mut edited.normal[map]),
                        (
                            "main-ow-music-special",
                            "Special World",
                            &mut edited.special_world[map],
                        ),
                    ] {
                        ui.horizontal(|ui| {
                            ui.small(label);
                            egui::ComboBox::from_id_salt(id_salt)
                                .width(150.0)
                                .selected_text(song_label(*slot))
                                .show_ui(ui, |ui| {
                                    for (idx, name) in
                                        lm_profile::OVERWORLD_SONG_LABELS.iter().enumerate()
                                    {
                                        ui.selectable_value(
                                            slot,
                                            idx as u8,
                                            format!("{idx:02X}: {name}"),
                                        );
                                    }
                                });
                            ui.add(
                                egui::DragValue::new(slot)
                                    .range(0..=0xfe)
                                    .hexadecimal(2, false, true),
                            );
                        });
                    }
                });
                if edited != music
                    && let Some(workspace) = self.main_layer2_workspace.as_mut()
                {
                    push_main_undo(workspace);
                    workspace.overworld_music = Some(edited);
                    workspace.overworld_music_revision =
                        workspace.overworld_music_revision.wrapping_add(1);
                }
            });
    }

    fn main_overworld_gameplay_options_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
        let Some(current) = self
            .main_layer2_workspace
            .as_ref()
            .and_then(|w| w.gameplay_options.clone())
        else {
            return;
        };
        if !self.ghost_events_loaded {
            self.ghost_events_text = current
                .forest_ghost_events
                .iter()
                .map(|e| format!("{e:02X}"))
                .collect::<Vec<_>>()
                .join(", ");
            self.ghost_events_loaded = true;
        }
        egui::CollapsingHeader::new("Overworld gameplay options")
            .id_salt("main-ow-gameplay-options")
            .default_open(false)
            .show(ui, |ui| {
                let mut edited = current.clone();
                ui.add_enabled_ui(!stale, |ui| {
                    ui.checkbox(
                        &mut edited.allow_start_select_exit,
                        "Allow Start+Select exit from passed levels",
                    );
                    ui.checkbox(
                        &mut edited.allow_main_map_start_scroll,
                        "Allow Start scrolling on main map",
                    );
                    ui.checkbox(
                        &mut edited.allow_default_layer1_paths,
                        "Allow 5 hardcoded default Layer 1 paths",
                    );
                    ui.checkbox(&mut edited.allow_life_exchange, "Allow life exchange");
                    ui.add_enabled(
                        edited.allow_life_exchange,
                        egui::Checkbox::new(
                            &mut edited.allow_lr_life_exchange,
                            "Allow L/R life exchange",
                        ),
                    );
                    ui.checkbox(
                        &mut edited.allow_lr_destroyed_level_reentry,
                        "Allow L+R re-entering destroyed levels",
                    );
                    ui.checkbox(
                        &mut edited.allow_level_24_coin_time_exit,
                        "Allow level 24 coin/time pipe adjustment",
                    );
                    ui.checkbox(
                        &mut edited.auto_save_prompt_on_special_levels,
                        "Auto save prompt on castles/ghost houses/switches",
                    );
                    ui.checkbox(
                        &mut edited.save_luigi_position_separately,
                        "Save Luigi's overworld position separately",
                    );
                    ui.checkbox(
                        &mut edited.enable_sprite_palette_cf_translucency,
                        "Enable sprite palette C-F translucency",
                    );
                    ui.separator();
                    ui.checkbox(
                        &mut edited.disable_layer2_path_fade,
                        "Disable Layer 2 event path fade effect",
                    );
                    if edited.disable_layer2_path_fade {
                        ui.horizontal(|ui| {
                            ui.small("Path reveal speed:");
                            egui::ComboBox::from_id_salt("main-ow-path-reveal-speed")
                                .width(72.0)
                                .selected_text(format!("{}", edited.layer2_path_reveal_speed))
                                .show_ui(ui, |ui| {
                                    for speed in lm_profile::OVERWORLD_PATH_REVEAL_SPEEDS {
                                        ui.selectable_value(
                                            &mut edited.layer2_path_reveal_speed,
                                            speed,
                                            format!("{speed}"),
                                        );
                                    }
                                });
                        });
                    }
                    ui.checkbox(
                        &mut edited.lightning_uses_shared_palette,
                        "Lightning reads colors from shared ROM palette",
                    );
                    ui.separator();
                    ui.checkbox(
                        &mut edited.forest_ghost_events_enabled,
                        "Forest of Illusion ghost event gate",
                    );
                    if edited.forest_ghost_events_enabled {
                        ui.horizontal(|ui| {
                            ui.small("Events (hex, group of 8):");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.ghost_events_text)
                                    .desired_width(110.0)
                                    .hint_text("10, 11"),
                            );
                            if ui.small_button("Apply").clicked() {
                                let parsed = self
                                    .ghost_events_text
                                    .split(|c: char| c == ',' || c.is_ascii_whitespace())
                                    .filter(|s| !s.is_empty())
                                    .map(|s| level_editor_forms::parse_hex_u8(s, "ghost event"))
                                    .collect::<Result<Vec<u8>, String>>();
                                match parsed {
                                    Ok(events) => {
                                        match lm_profile::encode_forest_ghost_events(&events) {
                                            Ok((off, mask)) => {
                                                edited.forest_ghost_events =
                                                    lm_profile::decode_forest_ghost_events(
                                                        off, mask,
                                                    );
                                                self.ghost_events_loaded = false;
                                            }
                                            Err(error) => self.error = Some(error.to_string()),
                                        }
                                    }
                                    Err(error) => self.error = Some(error),
                                }
                            }
                        });
                    }
                });
                if edited != current
                    && let Some(workspace) = self.main_layer2_workspace.as_mut()
                {
                    push_main_undo(workspace);
                    workspace.gameplay_options = Some(edited);
                    workspace.gameplay_options_revision =
                        workspace.gameplay_options_revision.wrapping_add(1);
                }
            });
    }

    fn main_layer2_event_tiles_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
        let Some((group_count, total_placements, split_threshold, block_6x6, block_2x2)) =
            self.main_layer2_workspace.as_ref().and_then(|w| {
                let buf = w.layer2_event_tiles.as_ref()?;
                let groups = w.layer2_event_groups.as_ref()?;
                Some((
                    groups.events.len(),
                    groups.total_placements(),
                    buf.split_threshold,
                    buf.block_count_6x6(),
                    buf.block_count_2x2(),
                ))
            })
        else {
            return;
        };
        if group_count == 0 {
            return;
        }
        self.l2_event_active_event = self.l2_event_active_event.min(group_count - 1);
        let max_blocks = if self.l2_event_use_2x2 {
            block_2x2
        } else {
            block_6x6
        };
        if max_blocks > 0 {
            self.l2_event_block_index = self.l2_event_block_index.min(max_blocks - 1);
        } else {
            self.l2_event_block_index = 0;
        }
        let dim = if self.l2_event_use_2x2 {
            2usize
        } else {
            6usize
        };
        let cell_count = dim * dim;
        self.l2_event_selected_cell = self.l2_event_selected_cell.min(cell_count - 1);

        egui::CollapsingHeader::new(format!(
            "Layer 2 event tiles ({total_placements} · {group_count} ev)"
        ))
        .id_salt("main-ow-l2-event-tiles")
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.small("Event:");
                if ui
                    .add(
                        egui::DragValue::new(&mut self.l2_event_active_event)
                            .range(0..=group_count - 1)
                            .hexadecimal(2, false, true),
                    )
                    .changed()
                {
                    self.selected_event_reveal = self.l2_event_active_event;
                    self.rendered_key = None;
                }
                if ui
                    .add_enabled(
                        !stale,
                        egui::SelectableLabel::new(
                            self.paint_tool == MapPaintTool::Layer2EventTile,
                            "Place on map",
                        ),
                    )
                    .on_hover_text("Click the overworld map to stamp this 6×6 or 2×2 event tile into the active event")
                    .clicked()
                {
                    self.paint_tool = if self.paint_tool == MapPaintTool::Layer2EventTile {
                        MapPaintTool::Select
                    } else {
                        MapPaintTool::Layer2EventTile
                    };
                }
                if group_count <= lm_profile::OVERWORLD_L2_EVENT_VANILLA_GROUPS
                    && ui
                        .add_enabled(!stale, egui::Button::new("Expand to 255"))
                        .on_hover_text("Expand Layer 2 event range groups from 120 (00–77) to 255 (00–FE)")
                        .clicked()
                    && let Some(workspace) = self.main_layer2_workspace.as_mut()
                    && let Some(groups) = workspace.layer2_event_groups.as_mut()
                {
                    let mut updated = groups.clone();
                    updated
                        .events
                        .resize_with(lm_profile::OVERWORLD_L2_EVENT_MAX_GROUPS, Vec::new);
                    push_main_undo(workspace);
                    workspace.layer2_event_groups = Some(updated);
                    workspace.layer2_event_groups_revision =
                        workspace.layer2_event_groups_revision.wrapping_add(1);
                }
            });

            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(!self.l2_event_use_2x2, format!("6×6 ({block_6x6})"))
                    .clicked()
                {
                    self.l2_event_use_2x2 = false;
                    self.l2_event_block_index = 0;
                    self.l2_event_selected_cell = 0;
                    self.l2_event_cell_loaded = None;
                    self.l2_event_block_rendered_key = None;
                }
                if ui
                    .selectable_label(self.l2_event_use_2x2, format!("2×2 ({block_2x2})"))
                    .clicked()
                {
                    self.l2_event_use_2x2 = true;
                    self.l2_event_block_index = 0;
                    self.l2_event_selected_cell = 0;
                    self.l2_event_cell_loaded = None;
                    self.l2_event_block_rendered_key = None;
                }
                if max_blocks > 0 {
                    ui.small("Block:");
                    if ui
                        .add(
                            egui::DragValue::new(&mut self.l2_event_block_index)
                                .range(0..=max_blocks - 1)
                                .hexadecimal(3, false, true),
                        )
                        .changed()
                    {
                        self.l2_event_cell_loaded = None;
                        self.l2_event_block_rendered_key = None;
                    }
                }
            });

            let source_offset = if self.l2_event_use_2x2 {
                split_threshold.saturating_add((self.l2_event_block_index * 4) as u16)
            } else {
                (self.l2_event_block_index * 36) as u16
            };
            ui.small(format!(
                "Source offset: {source_offset:04X} (split @ {split_threshold:04X})"
            ));

            // Render live preview thumbnail of the selected 6x6 or 2x2 event tile block.
            if let Some(workspace) = self.main_layer2_workspace.as_ref()
                && let Some(buffer) = workspace.layer2_event_tiles.as_ref()
            {
                let rev = workspace.layer2_event_tiles_revision
                    ^ workspace.palette_revision.rotate_left(17)
                    ^ workspace.gfx_revision.rotate_left(33);
                let key = (
                    rev,
                    source_offset,
                    self.composed_map,
                    self.special_world_palette,
                );
                if self.l2_event_block_rendered_key != Some(key) {
                    let palette =
                        active_main_palette(workspace, self.composed_map, self.special_world_palette);
                    self.l2_event_block_texture = Some(
                        overworld_editor_render::render_layer2_event_tile_block_texture(
                            ui.ctx(),
                            buffer,
                            source_offset,
                            &palette,
                            &workspace.assets,
                        ),
                    );
                    self.l2_event_block_rendered_key = Some(key);
                }
                let cell_word = buffer
                    .tiles
                    .get(usize::from(source_offset) + self.l2_event_selected_cell)
                    .copied()
                    .unwrap_or(lm_profile::OVERWORLD_L2_EVENT_TILE_BLANK);
                if self.l2_event_cell_loaded != Some((source_offset, self.l2_event_selected_cell)) {
                    self.l2_event_cell_word_text = format!("{cell_word:04X}");
                    self.l2_event_cell_loaded = Some((source_offset, self.l2_event_selected_cell));
                }
            }

            if let Some(tex) = self.l2_event_block_texture.as_ref() {
                let scale = if dim == 2 { 4.0 } else { 2.5 };
                let size = egui::vec2((dim * 8) as f32 * scale, (dim * 8) as f32 * scale);
                let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
                ui.painter().image(
                    tex.id(),
                    rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
                let cell_px = size.x / dim as f32;
                let cx = self.l2_event_selected_cell % dim;
                let cy = self.l2_event_selected_cell / dim;
                let sel_rect = egui::Rect::from_min_size(
                    rect.min + egui::vec2(cx as f32 * cell_px, cy as f32 * cell_px),
                    egui::vec2(cell_px, cell_px),
                );
                ui.painter().rect_stroke(
                    sel_rect,
                    0.0,
                    egui::Stroke::new(1.5, egui::Color32::from_rgb(255, 220, 70)),
                    egui::StrokeKind::Inside,
                );
                if response.clicked()
                    && let Some(pos) = response.interact_pointer_pos()
                {
                    let rel = pos - rect.min;
                    let col = ((rel.x / cell_px).floor() as usize).min(dim - 1);
                    let row = ((rel.y / cell_px).floor() as usize).min(dim - 1);
                    self.l2_event_selected_cell = row * dim + col;
                    self.l2_event_cell_loaded = None;
                }
            }

            // Edit the selected 8x8 tile word inside this event block.
            ui.add_enabled_ui(!stale, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.small(format!(
                        "Cell ({},{}):",
                        self.l2_event_selected_cell % dim,
                        self.l2_event_selected_cell / dim
                    ));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.l2_event_cell_word_text)
                            .desired_width(48.0),
                    );
                    let mut write_word: Option<u16> = None;
                    if ui.small_button("Set").clicked() {
                        match level_editor_forms::parse_hex_u16(
                            self.l2_event_cell_word_text.trim(),
                            "event tile word",
                        ) {
                            Ok(w) => write_word = Some(w),
                            Err(e) => self.error = Some(e),
                        }
                    }
                    if ui.small_button("Use L2 brush").clicked() {
                        let brush_text = if self.active_tile.is_empty() {
                            self.tile.as_str()
                        } else {
                            self.active_tile.as_str()
                        };
                        if let Ok(w) =
                            level_editor_forms::parse_hex_u16(brush_text.trim(), "L2 tile")
                        {
                            write_word = Some(w);
                        }
                    }
                    if ui.small_button("Blank").clicked() {
                        write_word = Some(lm_profile::OVERWORLD_L2_EVENT_TILE_BLANK);
                    }
                    if let Some(word) = write_word
                        && let Some(workspace) = self.main_layer2_workspace.as_mut()
                        && let Some(buffer) = workspace.layer2_event_tiles.as_ref()
                    {
                        let idx = usize::from(source_offset) + self.l2_event_selected_cell;
                        if idx < buffer.tiles.len() && buffer.tiles[idx] != word {
                            push_main_undo(workspace);
                            workspace
                                .layer2_event_tiles
                                .as_mut()
                                .expect("checked")
                                .tiles[idx] = word;
                            workspace.layer2_event_tiles_revision =
                                workspace.layer2_event_tiles_revision.wrapping_add(1);
                            self.l2_event_cell_loaded = None;
                            self.l2_event_block_rendered_key = None;
                            self.rendered_key = None;
                        }
                    }
                });
            });

            // Placements list for the active event.
            ui.separator();
            let placements = self
                .main_layer2_workspace
                .as_ref()
                .and_then(|w| w.layer2_event_groups.as_ref())
                .and_then(|g| g.events.get(self.l2_event_active_event))
                .cloned()
                .unwrap_or_default();
            ui.small(format!(
                "Event {:02X} placements ({}):",
                self.l2_event_active_event,
                placements.len()
            ));
            let mut action: Option<(usize, i8)> = None; // -1 up, +1 down, 0 delete
            egui::ScrollArea::vertical()
                .id_salt("main-ow-l2-event-placements")
                .max_height(130.0)
                .show(ui, |ui| {
                    for (idx, p) in placements.iter().enumerate() {
                        let coord = lm_profile::layer2_dest_offset_to_canvas(p.dest_offset)
                            .map(|(x, y)| format!("({x:02},{y:02})"))
                            .unwrap_or_else(|| "??".into());
                        let kind = if p.source_offset < split_threshold {
                            "6×6"
                        } else {
                            "2×2"
                        };
                        ui.horizontal(|ui| {
                            ui.small(format!(
                                "#{idx}: {kind} src {:04X} -> dst {:04X} {coord}",
                                p.source_offset, p.dest_offset
                            ));
                            if idx > 0 && ui.add_enabled(!stale, egui::Button::new("↑")).clicked() {
                                action = Some((idx, -1));
                            }
                            if idx + 1 < placements.len()
                                && ui.add_enabled(!stale, egui::Button::new("↓")).clicked()
                            {
                                action = Some((idx, 1));
                            }
                            if ui.add_enabled(!stale, egui::Button::new("×")).clicked() {
                                action = Some((idx, 0));
                            }
                        });
                    }
                    if placements.is_empty() {
                        ui.small("No Layer 2 placements on this event.");
                    }
                });
            if let Some((idx, op)) = action
                && let Some(workspace) = self.main_layer2_workspace.as_mut()
                && let Some(groups) = workspace.layer2_event_groups.as_ref()
                && self.l2_event_active_event < groups.events.len()
            {
                let mut updated = groups.clone();
                let list = &mut updated.events[self.l2_event_active_event];
                if idx < list.len() {
                    match op {
                        -1 if idx > 0 => list.swap(idx, idx - 1),
                        1 if idx + 1 < list.len() => list.swap(idx, idx + 1),
                        0 => {
                            list.remove(idx);
                        }
                        _ => {}
                    }
                    push_main_undo(workspace);
                    workspace.layer2_event_groups = Some(updated);
                    workspace.layer2_event_groups_revision =
                        workspace.layer2_event_groups_revision.wrapping_add(1);
                    self.rendered_key = None;
                }
            }
        });
    }

    fn main_silent_events_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
        let Some((records, is_grouped, pending_upgrade)) =
            self.main_layer2_workspace.as_ref().and_then(|w| {
                w.silent_events.as_ref().map(|table| {
                    (
                        table.records.clone(),
                        w.silent_events_grouped,
                        w.silent_events_upgrade_grouped,
                    )
                })
            })
        else {
            return;
        };
        let storage_label = if is_grouped || pending_upgrade {
            "Grouped"
        } else {
            "Legacy"
        };
        egui::CollapsingHeader::new(format!(
            "Silent events ({} · {storage_label})",
            records.len()
        ))
        .id_salt("main-ow-silent-events")
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if !is_grouped && !pending_upgrade {
                    if ui
                        .add_enabled(!stale, egui::Button::new("Upgrade to Grouped format"))
                        .on_hover_text(
                            "Install Lunar Magic's grouped silent-event runtime ($A0 bytes, supports >256 records)",
                        )
                        .clicked()
                        && let Some(workspace) = self.main_layer2_workspace.as_mut()
                    {
                        push_main_undo(workspace);
                        workspace.silent_events_upgrade_grouped = true;
                        workspace.silent_events_revision =
                            workspace.silent_events_revision.wrapping_add(1);
                    }
                }
                let mut filter_enabled = self.silent_event_filter.is_some();
                if ui.checkbox(&mut filter_enabled, "Filter event").changed() {
                    self.silent_event_filter = filter_enabled.then_some(self.silent_event_new_event);
                }
                if let Some(filter) = self.silent_event_filter.as_mut() {
                    ui.add(
                        egui::DragValue::new(filter)
                            .range(0..=0xfe)
                            .hexadecimal(2, false, true),
                    );
                }
            });
            ui.separator();
            ui.add_enabled_ui(!stale, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.small("Ev:");
                    ui.add(
                        egui::DragValue::new(&mut self.silent_event_new_event)
                            .range(0..=0xfe)
                            .hexadecimal(2, false, true),
                    );
                    ui.checkbox(&mut self.silent_event_new_layer2, "Layer 2");
                    ui.small("Src:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.silent_event_new_source)
                            .desired_width(44.0)
                            .hint_text("0055"),
                    );
                    ui.small("Dst:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.silent_event_new_dest)
                            .desired_width(44.0)
                            .hint_text("0000"),
                    );
                    if !self.silent_event_new_layer2
                        && self.layer == 0
                        && let Some(cell) = layer1_cell_index(self.x, self.y)
                        && ui.small_button("Use L1 cell").clicked()
                    {
                        self.silent_event_new_dest = format!("{cell:04X}");
                    }
                    if ui.small_button("Add").clicked() {
                        let parsed = (
                            level_editor_forms::parse_hex_u16(
                                if self.silent_event_new_source.trim().is_empty() {
                                    "0"
                                } else {
                                    self.silent_event_new_source.trim()
                                },
                                "silent event source tile",
                            ),
                            level_editor_forms::parse_hex_u16(
                                if self.silent_event_new_dest.trim().is_empty() {
                                    "0"
                                } else {
                                    self.silent_event_new_dest.trim()
                                },
                                "silent event destination",
                            ),
                        );
                        match parsed {
                            (Ok(source_tile), Ok(destination_tile)) => {
                                let record = lm_profile::OverworldSilentEventRecord {
                                    event_index: self.silent_event_new_event,
                                    flags: u8::from(self.silent_event_new_layer2),
                                    source_tile,
                                    destination_tile,
                                };
                                match record.validate() {
                                    Ok(()) => {
                                        if let Some(workspace) =
                                            self.main_layer2_workspace.as_mut()
                                            && let Some(table) = workspace.silent_events.as_mut()
                                        {
                                            let mut updated = table.clone();
                                            updated.records.push(record);
                                            push_main_undo(workspace);
                                            workspace.silent_events = Some(updated);
                                            workspace.silent_events_revision =
                                                workspace.silent_events_revision.wrapping_add(1);
                                            self.rendered_key = None;
                                        }
                                    }
                                    Err(error) => self.error = Some(error.to_string()),
                                }
                            }
                            (Err(error), _) | (_, Err(error)) => self.error = Some(error),
                        }
                    }
                });
            });
            ui.separator();
            let mut remove_index: Option<usize> = None;
            egui::ScrollArea::vertical()
                .id_salt("main-ow-silent-events-list")
                .max_height(150.0)
                .show(ui, |ui| {
                    let mut shown = 0usize;
                    for (idx, record) in records.iter().enumerate() {
                        if let Some(filter) = self.silent_event_filter
                            && record.event_index != filter
                        {
                            continue;
                        }
                        shown += 1;
                        ui.horizontal(|ui| {
                            ui.small(format!(
                                "Ev {:02X} · {} · src {:04X} -> dst {:04X}",
                                record.event_index,
                                if record.is_layer2() { "L2" } else { "L1" },
                                record.source_tile,
                                record.destination_tile
                            ));
                            if ui.add_enabled(!stale, egui::Button::new("×")).clicked() {
                                remove_index = Some(idx);
                            }
                        });
                    }
                    if shown == 0 {
                        ui.small("No matching silent event records.");
                    }
                });
            if let Some(idx) = remove_index
                && let Some(workspace) = self.main_layer2_workspace.as_mut()
                && let Some(table) = workspace.silent_events.as_mut()
                && idx < table.records.len()
            {
                let mut updated = table.clone();
                updated.records.remove(idx);
                push_main_undo(workspace);
                workspace.silent_events = Some(updated);
                workspace.silent_events_revision =
                    workspace.silent_events_revision.wrapping_add(1);
                self.rendered_key = None;
            }
        });
    }

    fn main_player_start_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
        let Some(starts) = self
            .main_layer2_workspace
            .as_ref()
            .and_then(|w| w.player_starts.as_ref())
            .cloned()
        else {
            return;
        };
        let target_x = if self.layer == 0 {
            (((self.x % 32) * 16) | 8).min(504) as u16
        } else {
            ((((self.x % 64) * 8) & !0x0f) | 8).min(504) as u16
        };
        let target_y = if self.layer == 0 {
            (((self.y % 32) * 16) | 8).min(504) as u16
        } else {
            ((((self.y % 64) * 8) & !0x0f) | 8).min(504) as u16
        };
        let Some(target_submap) = Submap::decode(u8::try_from(self.composed_map).unwrap_or(0))
        else {
            return;
        };
        egui::CollapsingHeader::new("Player starts (drag in Select mode)")
            .id_salt("main-ow-player-starts")
            .default_open(false)
            .show(ui, |ui| {
                for (index, label) in [(0usize, "Mario"), (1usize, "Luigi")] {
                    let Some(start) = starts.starts.get(index) else {
                        continue;
                    };
                    ui.horizontal(|ui| {
                        ui.small(format!(
                            "{label}: map {:02X} ({:03},{:03})",
                            start.submap.encoded(),
                            start.x,
                            start.y
                        ));
                        if ui
                            .add_enabled(!stale, egui::Button::new(format!("Move {label} here")))
                            .clicked()
                            && let Some(workspace) = self.main_layer2_workspace.as_mut()
                            && let Some(table) = workspace.player_starts.as_mut()
                        {
                            let slot = &mut table.starts[index];
                            if slot.x != target_x
                                || slot.y != target_y
                                || slot.submap != target_submap
                            {
                                push_main_undo(workspace);
                                let slot =
                                    &mut workspace.player_starts.as_mut().expect("checked").starts
                                        [index];
                                slot.x = target_x;
                                slot.y = target_y;
                                slot.submap = target_submap;
                                workspace.player_starts_revision =
                                    workspace.player_starts_revision.wrapping_add(1);
                            }
                        }
                    });
                }
            });
    }

    fn main_subeditor_launcher(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.small("Sub-editors:");
            for (label, target) in [
                ("Level names", OverworldSubeditor::LevelNames),
                ("Messages", OverworldSubeditor::Messages),
                ("Event reveals", OverworldSubeditor::EventReveals),
                ("Event numbers", OverworldSubeditor::EventNumbers),
                ("Special events", OverworldSubeditor::SpecialEvents),
                ("Event tilemaps", OverworldSubeditor::EventTilemaps),
                ("Settings", OverworldSubeditor::Settings),
                ("Warps", OverworldSubeditor::Warps),
                ("Path links", OverworldSubeditor::PathLinks),
                ("Player starts", OverworldSubeditor::PlayerStarts),
                ("Boss messages", OverworldSubeditor::BossSequences),
            ] {
                if ui.small_button(label).clicked() {
                    self.pending_subeditor = Some(target);
                }
            }
        });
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

#[cfg(test)]
mod composed_overworld_canvas_tests {
    use super::{
        NATIVE_OVERWORLD_MAPS, composed_overworld_state, composed_storage_tile,
        main_overview_camera, pan_main_overworld_camera,
    };
    use eframe::egui;

    fn state(submap: u8, camera_x: u16, camera_y: u16) -> lm_app::EmulatorRuntimeState {
        lm_app::EmulatorRuntimeState {
            game_mode: 0x0e,
            sublevel: 0,
            translevel: 0,
            overworld_submap: submap,
            camera_x,
            camera_y,
        }
    }

    #[test]
    fn yoshi_island_frame_click_maps_to_shared_layer2_plane() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(512.0, 448.0));
        assert_eq!(
            composed_storage_tile(rect, egui::pos2(128.0, 240.0), [256, 224], state(1, 0, 0)),
            Some((72, 15))
        );
    }

    #[test]
    fn main_map_camera_and_wrap_are_applied_before_tile_conversion() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(256.0, 224.0));
        assert_eq!(
            composed_storage_tile(rect, egui::pos2(32.0, 64.0), [256, 224], state(0, 504, 504)),
            Some((3, 7))
        );
    }

    #[test]
    fn non_overworld_and_invalid_submap_frames_are_not_editable() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(256.0, 224.0));
        let mut inactive = state(1, 0, 0);
        inactive.game_mode = 0x14;
        assert_eq!(
            composed_storage_tile(rect, egui::pos2(8.0, 8.0), [256, 224], inactive),
            None
        );
        assert_eq!(
            composed_storage_tile(rect, egui::pos2(8.0, 8.0), [256, 224], state(7, 0, 0)),
            None
        );
    }

    #[test]
    fn every_native_map_uses_the_vanilla_camera_origin() {
        let expected = [
            (0, 0),
            (0x01ef, 0x01d8),
            (0x01ef, 0x0080),
            (0x01ef, 0x0128),
            (0x00f0, 0x01d8),
            (0x00f0, 0x0080),
            (0x00f0, 0x0128),
        ];
        assert_eq!(NATIVE_OVERWORLD_MAPS.len(), expected.len());
        for (map, &(camera_x, camera_y)) in expected.iter().enumerate() {
            let state = composed_overworld_state(map, (0, 0));
            assert_eq!(usize::from(state.overworld_submap), map);
            assert_eq!((state.camera_x, state.camera_y), (camera_x, camera_y));
        }
    }

    #[test]
    fn every_native_map_frame_maps_into_its_correct_storage_plane() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(256.0, 224.0));
        for map in 0..NATIVE_OVERWORLD_MAPS.len() {
            let (x, y) = composed_storage_tile(
                rect,
                egui::pos2(16.5, 40.5),
                [256, 224],
                composed_overworld_state(map, (0, 0)),
            )
            .unwrap();
            assert_eq!(x >= 64, map != 0);
            assert!(x < 128);
            assert!(y < 64);
        }
    }

    #[test]
    fn full_main_overworld_click_centers_and_clamps_the_game_viewport() {
        assert_eq!(main_overview_camera(0, 0), (0, 0));
        assert_eq!(main_overview_camera(256, 256), (144, 176));
        assert_eq!(main_overview_camera(511, 511), (288, 352));
    }

    #[test]
    fn middle_drag_pans_in_world_pixels_and_stays_inside_main_map() {
        assert_eq!(
            pan_main_overworld_camera((144, 176), egui::vec2(-20.0, 40.0), egui::vec2(2.0, 2.0)),
            (154, 156)
        );
        assert_eq!(
            pan_main_overworld_camera((0, 352), egui::vec2(20.0, -20.0), egui::vec2(1.0, 1.0),),
            (0, 352)
        );
    }
}

fn native_sprite_canvas_position(map: usize, x: usize, y: usize) -> Option<(u16, u16)> {
    if map >= 7 || y >= 64 {
        return None;
    }
    let local_x = if map == 0 {
        (x < 64).then_some(x)?
    } else if (64..128).contains(&x) {
        x - 64
    } else {
        return None;
    };
    Some((u16::try_from(local_x * 8).ok()?, u16::try_from(y * 8).ok()?))
}

fn native_sprite_canvas_edit(
    map: usize,
    selected: usize,
    count: usize,
    mut sprite: lm_overworld::NativeCustomOverworldSprite,
    position: (usize, usize),
) -> Result<NativeCustomOverworldSpriteEdit, String> {
    let (x, y) = native_sprite_canvas_position(map, position.0, position.1)
        .ok_or("the clicked canvas cell is outside the selected native sprite map")?;
    sprite.x = x;
    sprite.y = y;
    Ok(if selected < count {
        NativeCustomOverworldSpriteEdit::Replace {
            map,
            index: selected,
            sprite,
        }
    } else {
        NativeCustomOverworldSpriteEdit::Insert {
            map,
            index: count,
            sprite,
        }
    })
}

fn toggle_native_sprite_selection(selection: &mut BTreeSet<usize>, index: usize) {
    if !selection.remove(&index) {
        selection.insert(index);
    }
}

fn native_sprite_secondary_action(
    alt: bool,
    hit: Option<usize>,
    has_selection: bool,
) -> Option<NativeSpriteSecondaryAction> {
    if alt {
        hit.map(NativeSpriteSecondaryAction::EditProperties)
    } else {
        has_selection.then_some(NativeSpriteSecondaryAction::DuplicateSelection)
    }
}

fn inclusive_canvas_rect(
    anchor: (usize, usize),
    current: (usize, usize),
) -> (usize, usize, usize, usize) {
    (
        anchor.0.min(current.0),
        anchor.1.min(current.1),
        anchor.0.max(current.0).saturating_add(1),
        anchor.1.max(current.1).saturating_add(1),
    )
}

fn native_sprite_group_move_edits(
    map: usize,
    records: &[lm_overworld::NativeCustomOverworldSprite],
    selected: &[usize],
    anchor: (usize, usize),
    destination: (usize, usize),
) -> Result<Vec<NativeCustomOverworldSpriteEdit>, String> {
    const MAXIMUM_POSITION: i32 = 504;
    let selected = selected.iter().copied().collect::<BTreeSet<_>>();
    if selected.is_empty() {
        return Ok(Vec::new());
    }
    let sprites = selected
        .iter()
        .map(|index| {
            records
                .get(*index)
                .map(|sprite| (*index, sprite))
                .ok_or_else(|| format!("native sprite index {index} is out of range"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let desired_x = snapped_pointer_delta(anchor.0, destination.0);
    let desired_y = snapped_pointer_delta(anchor.1, destination.1);
    let delta_x = constrain_native_sprite_axis(
        desired_x,
        sprites.iter().map(|(_, sprite)| i32::from(sprite.x)),
        MAXIMUM_POSITION,
    );
    let delta_y = constrain_native_sprite_axis(
        desired_y,
        sprites.iter().map(|(_, sprite)| i32::from(sprite.y)),
        MAXIMUM_POSITION,
    );
    if delta_x == 0 && delta_y == 0 {
        return Ok(Vec::new());
    }
    sprites
        .into_iter()
        .map(|(index, sprite)| {
            let mut sprite = sprite.clone();
            sprite.x = u16::try_from(i32::from(sprite.x) + delta_x)
                .map_err(|_| "constrained native sprite X is out of range")?;
            sprite.y = u16::try_from(i32::from(sprite.y) + delta_y)
                .map_err(|_| "constrained native sprite Y is out of range")?;
            Ok(NativeCustomOverworldSpriteEdit::Replace { map, index, sprite })
        })
        .collect()
}

fn native_sprite_group_duplicate_edits(
    map: usize,
    records: &[lm_overworld::NativeCustomOverworldSprite],
    selected: &[usize],
    destination: (usize, usize),
) -> Result<Vec<NativeCustomOverworldSpriteEdit>, String> {
    const MAXIMUM_SPRITES_PER_MAP: usize = 24;
    let selected = selected.iter().copied().collect::<BTreeSet<_>>();
    if selected.is_empty() {
        return Ok(Vec::new());
    }
    if records.len().saturating_add(selected.len()) > MAXIMUM_SPRITES_PER_MAP {
        return Err(format!(
            "duplicating {} selected native sprite(s) would exceed the 24-sprite map limit",
            selected.len()
        ));
    }
    let sprites = selected
        .iter()
        .map(|index| {
            records
                .get(*index)
                .map(|sprite| (*index, sprite))
                .ok_or_else(|| format!("native sprite index {index} is out of range"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let plane_x = if map == 0 { 0 } else { 512 };
    let destination_x = destination
        .0
        .checked_sub(plane_x)
        .filter(|x| *x < 512)
        .ok_or("the duplicate target is outside the selected native sprite map")?;
    if destination.1 >= 512 {
        return Err("the duplicate target is outside the selected native sprite map".into());
    }
    let Some((_, anchor)) = sprites.iter().min_by_key(|(index, sprite)| {
        (
            usize::from(sprite.x / 8) + usize::from(sprite.y / 8),
            *index,
        )
    }) else {
        return Ok(Vec::new());
    };
    let desired_x = snapped_pointer_delta(usize::from(anchor.x), destination_x);
    let desired_y = snapped_pointer_delta(usize::from(anchor.y), destination.1);
    let delta_x = constrain_native_sprite_axis(
        desired_x,
        sprites.iter().map(|(_, sprite)| i32::from(sprite.x)),
        504,
    );
    let delta_y = constrain_native_sprite_axis(
        desired_y,
        sprites.iter().map(|(_, sprite)| i32::from(sprite.y)),
        504,
    );
    sprites
        .into_iter()
        .enumerate()
        .map(|(offset, (_, sprite))| {
            let mut sprite = sprite.clone();
            sprite.x = u16::try_from(i32::from(sprite.x) + delta_x)
                .map_err(|_| "constrained duplicate native sprite X is out of range")?;
            sprite.y = u16::try_from(i32::from(sprite.y) + delta_y)
                .map_err(|_| "constrained duplicate native sprite Y is out of range")?;
            Ok(NativeCustomOverworldSpriteEdit::Insert {
                map,
                index: records.len() + offset,
                sprite,
            })
        })
        .collect()
}

fn native_sprite_selection_remove_edits(
    map: usize,
    selected: &BTreeSet<usize>,
) -> Vec<NativeCustomOverworldSpriteEdit> {
    selected
        .iter()
        .rev()
        .copied()
        .map(|index| NativeCustomOverworldSpriteEdit::Remove { map, index })
        .collect()
}

fn snapped_pointer_delta(anchor: usize, destination: usize) -> i32 {
    let anchor = i64::try_from(anchor / 8).unwrap_or(i64::MAX);
    let destination = i64::try_from(destination / 8).unwrap_or(i64::MAX);
    i32::try_from((destination - anchor).saturating_mul(8)).unwrap_or({
        if destination < anchor {
            i32::MIN
        } else {
            i32::MAX
        }
    })
}

fn constrain_native_sprite_axis(
    mut desired: i32,
    positions: impl Iterator<Item = i32>,
    maximum: i32,
) -> i32 {
    let positions = positions.collect::<Vec<_>>();
    while desired != 0
        && positions.iter().any(|position| {
            position
                .checked_add(desired)
                .is_none_or(|moved| !(0..=maximum).contains(&moved))
        })
    {
        desired += if desired < 0 { 8 } else { -8 };
    }
    desired
}

fn overworld_animation_preview_tick(seconds: f64, rate: OverworldAnimationRate) -> usize {
    if let Ok(tick) = std::env::var("LM_NATIVE_OVERWORLD_ANIMATION_TICK")
        && let Ok(tick) = tick.parse::<usize>()
    {
        return tick;
    }
    if !seconds.is_finite() || seconds <= 0.0 {
        return 0;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let ticks = (seconds / rate.interval_seconds()).floor() as u64;
    usize::try_from(ticks).unwrap_or(usize::MAX)
}

fn grid_line(start: (usize, usize), end: (usize, usize)) -> Vec<(usize, usize)> {
    let (mut x, mut y) = (start.0 as i64, start.1 as i64);
    let (end_x, end_y) = (end.0 as i64, end.1 as i64);
    let dx = (end_x - x).abs();
    let step_x = if x < end_x { 1 } else { -1 };
    let dy = -(end_y - y).abs();
    let step_y = if y < end_y { 1 } else { -1 };
    let mut error = dx + dy;
    let mut cells = Vec::new();
    loop {
        cells.push((x as usize, y as usize));
        if x == end_x && y == end_y {
            break;
        }
        let doubled = error * 2;
        if doubled >= dy {
            error += dy;
            x += step_x;
        }
        if doubled <= dx {
            error += dx;
            y += step_y;
        }
    }
    cells
}

fn route_endpoint_canvas_pixel(endpoint: OverworldEndpoint) -> Option<(u16, u16)> {
    let plane_x = match endpoint.submap {
        0 => 0,
        1..=6 => 512,
        _ => return None,
    };
    Some((plane_x + (endpoint.x & 0x01ff), endpoint.y & 0x01ff))
}

fn route_canvas_endpoint(
    rect: egui::Rect,
    position: egui::Pos2,
    selected_submap: u8,
) -> Option<OverworldEndpoint> {
    let (x, y) = overworld_editor_render::selected_tile(rect, position, 128, 64)?;
    let (x, submap) = if x < 64 {
        (x, 0)
    } else if (1..=6).contains(&selected_submap) {
        (x - 64, selected_submap)
    } else {
        return None;
    };
    Some(OverworldEndpoint {
        x: u16::try_from(x.checked_mul(8)?).ok()?,
        y: u16::try_from(y.checked_mul(8)?).ok()?,
        submap,
    })
}

fn route_directional_canvas_endpoint(
    rect: egui::Rect,
    position: egui::Pos2,
    selected_submap: u8,
    direction: OverworldPathDirection,
) -> Option<OverworldEndpoint> {
    route_canvas_endpoint(rect, position, selected_submap)
        .map(|endpoint| direction.offset_directional_point(endpoint))
}

fn snapshot_main_workspace(workspace: &MainLayer2Workspace) -> MainOverworldSnapshot {
    MainOverworldSnapshot {
        layer1: workspace.layer1.clone(),
        layer2: workspace.controller.layer().clone(),
        paths: workspace.paths.clone(),
        layer1_map16: workspace.layer1_map16.clone(),
        player_starts: workspace.player_starts.clone(),
        warps: workspace.warps.clone(),
        event_numbers: workspace.event_numbers.clone(),
        level_names: workspace.level_names.clone(),
        event_tilemaps: workspace.event_tilemaps.clone(),
        special_events: workspace.special_events.clone(),
        messages: workspace.messages.clone(),
        palette_overrides: workspace.palette_overrides.clone(),
        custom_palettes: workspace.custom_palettes.clone(),
        silent_events: workspace.silent_events.clone(),
        silent_events_upgrade_grouped: workspace.silent_events_upgrade_grouped,
        layer2_event_tiles: workspace.layer2_event_tiles.clone(),
        layer2_event_groups: workspace.layer2_event_groups.clone(),
        gfx1c_override: workspace.gfx1c_override.clone(),
        gfx1d_override: workspace.gfx1d_override.clone(),
        gfx1e_override: workspace.gfx1e_override.clone(),
        overworld_settings: workspace.overworld_settings.clone(),
        exgfx_overrides: workspace.exgfx_overrides.clone(),
        event_reveals: workspace.event_reveals.clone(),
        native_sprites_table: workspace
            .native_sprites
            .as_ref()
            .map(|sprites| sprites.table().clone()),
        animation_options: workspace.assets.animation_options,
        submap_exanimations: workspace.assets.submap_exanimations.clone(),
        overworld_music: workspace.overworld_music,
        gameplay_options: workspace.gameplay_options.clone(),
    }
}

fn sync_main_gfx_overrides(workspace: &mut MainLayer2Workspace, submap: usize) {
    let project = lm_project::Project::new(workspace.image.clone());
    let mapper = workspace.controller.mapper();
    let graphics_layout = lm_profile::smw_us_v1_vanilla_graphics_layout_for_mapper(mapper);
    let resolved = lifecycle::resolve_submap_bg_vram(
        &project,
        graphics_layout,
        mapper,
        &workspace.baseline_gfx1c1d,
        &workspace.overworld_settings,
        submap,
        &workspace.exgfx_overrides,
    );
    let tiles = &mut workspace.assets.graphics.graphics.tiles;
    if tiles.len() < 512 {
        tiles.resize(
            512,
            lm_graphics::IndexedTile::new([0; lm_graphics::IndexedTile::PIXEL_COUNT]),
        );
    }
    tiles[..512].clone_from_slice(&resolved[..512]);
    let blank = lm_graphics::IndexedTile::new([0; lm_graphics::IndexedTile::PIXEL_COUNT]);
    for (base, override_opt, high_half) in [
        (0usize, workspace.gfx1c_override.as_ref(), false),
        (0x80, workspace.gfx1d_override.as_ref(), false),
        (0x180, workspace.gfx1e_override.as_ref(), true),
    ] {
        if let Some(bank) = override_opt {
            for i in 0..128 {
                let raw = bank.get(i).cloned().unwrap_or_else(|| blank.clone());
                if high_half {
                    let pixels = std::array::from_fn(|p| {
                        let v = raw.pixels()[p] & 7;
                        if v == 0 { 0 } else { v | 8 }
                    });
                    tiles[base + i] = lm_graphics::IndexedTile::new(pixels);
                } else {
                    tiles[base + i] = raw;
                }
            }
        }
    }
    workspace.assets.layer3_border = lifecycle::load_overworld_layer3_border(
        &project,
        graphics_layout,
        mapper,
        &workspace.overworld_settings,
        submap,
    );
    workspace.active_vram_submap = submap;
}

fn active_main_palette(
    workspace: &MainLayer2Workspace,
    map: usize,
    special_world: bool,
) -> Palette {
    if let Some(custom) = workspace.custom_palettes.as_ref() {
        let words = custom.palette_for(map, special_world);
        return Palette {
            colors: words.iter().copied().map(Bgr555).collect(),
        };
    }
    let slot = lm_profile::CustomOverworldPaletteTable::slot_index(map, special_world);
    if let Some(override_palette) = workspace
        .palette_overrides
        .get(slot)
        .and_then(Option::as_ref)
    {
        return override_palette.clone();
    }
    lifecycle::load_vanilla_overworld_palette_for_mode(
        &workspace.image,
        workspace.controller.mapper(),
        map,
        special_world,
    )
    .unwrap_or_else(|_| workspace.palette.clone())
}

fn set_active_main_palette(
    workspace: &mut MainLayer2Workspace,
    map: usize,
    special_world: bool,
    palette: Palette,
) {
    if let Some(custom) = workspace.custom_palettes.as_mut() {
        let target = custom.palette_for_mut(map, special_world);
        for (dst, src) in target.iter_mut().zip(palette.colors.iter()) {
            *dst = src.0 & 0x7fff;
        }
    } else {
        let slot = lm_profile::CustomOverworldPaletteTable::slot_index(map, special_world);
        workspace.palette_overrides[slot] = Some(palette);
    }
    workspace.palette_revision = workspace.palette_revision.wrapping_add(1);
}

fn seed_custom_overworld_palettes(
    workspace: &MainLayer2Workspace,
) -> lm_profile::CustomOverworldPaletteTable {
    let mut table = lm_profile::CustomOverworldPaletteTable::default();
    for special_world in [false, true] {
        for submap in 0..7 {
            let pal = active_main_palette(workspace, submap, special_world);
            let dst = table.palette_for_mut(submap, special_world);
            for (slot, color) in dst.iter_mut().zip(pal.colors.iter()) {
                *slot = color.0 & 0x7fff;
            }
        }
    }
    table
}

fn selected_l2_event_source_offset(
    buffer: &lm_profile::OverworldLayer2EventTileBuffer,
    use_2x2: bool,
    block_index: usize,
) -> u16 {
    if use_2x2 {
        let max_idx = buffer.block_count_2x2().saturating_sub(1);
        buffer
            .split_threshold
            .saturating_add((block_index.min(max_idx) * 4) as u16)
    } else {
        let max_idx = buffer.block_count_6x6().saturating_sub(1);
        (block_index.min(max_idx) * 36) as u16
    }
}

fn effective_main_layer1(
    workspace: &MainLayer2Workspace,
    preview_events: Option<usize>,
) -> std::borrow::Cow<'_, lm_overworld::OverworldLayer> {
    let Some(limit) = preview_events.filter(|&n| n > 0) else {
        return std::borrow::Cow::Borrowed(&workspace.layer1);
    };
    let has_silent = workspace.silent_events.as_ref().is_some_and(|silent| {
        silent
            .records
            .iter()
            .any(|r| !r.is_layer2() && usize::from(r.event_index) < limit)
    });
    let has_rules = workspace.event_reveal_rules.is_some()
        && (workspace.event_reveals.is_some() || workspace.special_events.is_some());
    if !has_silent && !has_rules {
        return std::borrow::Cow::Borrowed(&workspace.layer1);
    }
    let mut layer = workspace.layer1.clone();
    let special_sources: Option<[u16; 24]> = workspace
        .special_events
        .as_ref()
        .map(|s| std::array::from_fn(|i| s.reveals.get(i).map_or(0, |r| r.source_tile)));
    // Apply events 0..limit in ascending order matching BuildOverworldEventTileRenderState ($00559C00).
    for ev in 0..limit {
        if let Some(rules) = workspace.event_reveal_rules.as_ref() {
            let main_source = workspace
                .event_reveals
                .as_ref()
                .and_then(|t| t.entries.get(ev))
                .map(|e| e.source_tile);
            lm_profile::apply_layer1_event_reveal_rules(
                &mut layer,
                ev,
                rules,
                main_source,
                special_sources.as_ref(),
            );
        }
        if let Some(silent) = workspace.silent_events.as_ref() {
            for record in &silent.records {
                if record.is_layer2() || usize::from(record.event_index) != ev {
                    continue;
                }
                let cell = usize::from(record.destination_tile);
                if cell >= 0x800 {
                    continue;
                }
                let plane = cell / 0x400;
                let rem = cell % 0x400;
                let screen = rem / 0x100;
                let within = rem % 0x100;
                let x = plane * 32 + (screen % 2) * 16 + (within % 16);
                let y = (screen / 2) * 16 + (within / 16);
                if x < layer.width && y < layer.height {
                    layer.tiles[y * layer.width + x] = record.source_tile;
                }
            }
        }
    }
    std::borrow::Cow::Owned(layer)
}

fn effective_main_layer2(
    workspace: &MainLayer2Workspace,
    preview_events: Option<usize>,
) -> std::borrow::Cow<'_, lm_overworld::OverworldLayer> {
    let Some(limit) = preview_events.filter(|&n| n > 0) else {
        return std::borrow::Cow::Borrowed(workspace.controller.layer());
    };
    let Some(buffer) = workspace.layer2_event_tiles.as_ref() else {
        return std::borrow::Cow::Borrowed(workspace.controller.layer());
    };
    let has_group_placements = workspace.layer2_event_groups.as_ref().is_some_and(|g| {
        g.events
            .iter()
            .take(limit)
            .any(|placements| !placements.is_empty())
    });
    let has_l2_silent = workspace.silent_events.as_ref().is_some_and(|silent| {
        silent
            .records
            .iter()
            .any(|r| r.is_layer2() && usize::from(r.event_index) < limit)
    });
    if !has_group_placements && !has_l2_silent {
        return std::borrow::Cow::Borrowed(workspace.controller.layer());
    }
    let mut layer = workspace.controller.layer().clone();
    for ev in 0..limit {
        if let Some(groups) = workspace.layer2_event_groups.as_ref()
            && let Some(placements) = groups.events.get(ev)
        {
            for placement in placements {
                lm_profile::apply_layer2_event_tile(
                    &mut layer,
                    buffer,
                    placement.source_offset,
                    placement.dest_offset,
                );
            }
        }
        if let Some(silent) = workspace.silent_events.as_ref() {
            for record in &silent.records {
                if record.is_layer2() && usize::from(record.event_index) == ev {
                    lm_profile::apply_layer2_event_tile(
                        &mut layer,
                        buffer,
                        record.source_tile,
                        record.destination_tile,
                    );
                }
            }
        }
    }
    std::borrow::Cow::Owned(layer)
}

fn vanilla_overworld_palette_region(index: usize) -> Option<&'static str> {
    let row = index / 16;
    let col = index % 16;
    if (4..8).contains(&row) && (1..8).contains(&col) {
        Some("Area")
    } else if (2..8).contains(&row) && (9..16).contains(&col) {
        Some("Object (shared)")
    } else if (8..16).contains(&row) && (1..8).contains(&col) {
        Some("Sprite (shared)")
    } else if row < 2 && (8..16).contains(&col) {
        Some("Layer 3 (shared)")
    } else {
        None
    }
}

fn encode_warp_source_endpoint(
    submap: usize,
    x_tile: usize,
    y_tile: usize,
) -> Option<OverworldWarpEndpoint> {
    if submap >= 7 || x_tile >= 32 || y_tile >= 32 {
        return None;
    }
    Some(OverworldWarpEndpoint {
        packed_vertical: (u16::try_from(submap).ok()? << 8) | u16::try_from(y_tile).ok()?,
        horizontal_tile: u16::try_from(x_tile).ok()?,
    })
}

fn encode_warp_dest_endpoint(
    submap: usize,
    x_tile: usize,
    y_tile: usize,
) -> Option<OverworldWarpEndpoint> {
    if submap >= 7 || x_tile >= 32 || y_tile >= 32 {
        return None;
    }
    Some(OverworldWarpEndpoint {
        packed_vertical: (u16::try_from(submap).ok()? << 9)
            | (u16::try_from(y_tile).ok()? << 4)
            | 8,
        horizontal_tile: (u16::try_from(x_tile).ok()? << 4) | 8,
    })
}

fn decode_warp_source_pixel(endpoint: OverworldWarpEndpoint) -> Option<(usize, usize, usize)> {
    if endpoint.packed_vertical == 0xffff || endpoint.horizontal_tile == 0xffff {
        return None;
    }
    let submap = usize::from(endpoint.packed_vertical >> 8);
    if submap >= 7 {
        return None;
    }
    let y_tile = usize::from(endpoint.packed_vertical & 0x1f);
    let x_tile = usize::from(endpoint.horizontal_tile & 0x1f);
    Some((submap, x_tile * 16 + 8, y_tile * 16 + 8))
}

fn decode_warp_dest_pixel(endpoint: OverworldWarpEndpoint) -> Option<(usize, usize, usize)> {
    if endpoint.packed_vertical == 0xffff || endpoint.horizontal_tile == 0xffff {
        return None;
    }
    let submap = usize::from(endpoint.packed_vertical >> 9);
    if submap >= 7 {
        return None;
    }
    let y_tile = usize::from((endpoint.packed_vertical >> 4) & 0x1f);
    let x_tile = usize::from((endpoint.horizontal_tile >> 4) & 0x1f);
    Some((submap, x_tile * 16 + 8, y_tile * 16 + 8))
}

fn push_main_undo(workspace: &mut MainLayer2Workspace) {
    let snapshot = snapshot_main_workspace(workspace);
    push_main_undo_snapshot(workspace, snapshot);
}

fn push_main_undo_snapshot(workspace: &mut MainLayer2Workspace, snapshot: MainOverworldSnapshot) {
    workspace.undo_stack.push(snapshot);
    if workspace.undo_stack.len() > MAIN_OVERWORLD_UNDO_LIMIT {
        workspace.undo_stack.remove(0);
    }
    workspace.redo_stack.clear();
}

fn composed_route_endpoint(
    storage_tile: (usize, usize),
    selected_submap: u8,
    direction: OverworldPathDirection,
) -> Option<OverworldEndpoint> {
    let local_x = if selected_submap == 0 {
        if storage_tile.0 >= 64 {
            return None;
        }
        storage_tile.0
    } else if (1..=6).contains(&selected_submap) {
        if storage_tile.0 < 64 || storage_tile.0 >= 128 {
            return None;
        }
        storage_tile.0 - 64
    } else {
        return None;
    };
    let endpoint = OverworldEndpoint {
        x: u16::try_from(local_x.checked_mul(8)?).ok()?,
        y: u16::try_from(storage_tile.1.checked_mul(8)?).ok()?,
        submap: selected_submap,
    };
    Some(direction.offset_directional_point(endpoint))
}

fn build_exanimation_record(
    kind_text: &str,
    trigger_text: &str,
    dest_text: &str,
    dest_flag: bool,
    frames_text: &str,
) -> Result<lm_graphics::ExAnimationRecord, String> {
    let kind = level_editor_forms::parse_hex_u8(kind_text.trim(), "ExAnimation type")?;
    let trigger = level_editor_forms::parse_hex_u8(trigger_text.trim(), "ExAnimation trigger")?;
    let dest = level_editor_forms::parse_hex_u16(dest_text.trim(), "ExAnimation destination")?;
    let mut frame_bytes = Vec::new();
    for token in frames_text.split_whitespace() {
        frame_bytes.push(level_editor_forms::parse_hex_u8(
            token,
            "ExAnimation frame byte",
        )?);
    }
    let modes = lifecycle::smw_exanimation_double_size_modes();
    let double = modes[usize::from(trigger)];
    let mut raw = [0u8; lm_graphics::ExAnimationRecord::ENCODED_LEN];
    raw[0] = kind;
    raw[2] = trigger;
    let dest_word = (dest & 0x7fff).to_le_bytes();
    raw[4] = dest_word[0];
    raw[5] = dest_word[1];
    raw[6] = u8::from(dest_flag);
    if kind == 0 {
        return lm_graphics::ExAnimationRecord::decode(&raw).map_err(|e| e.to_string());
    }
    let bytes_per_frame = if double { 4 } else { 2 };
    if frame_bytes.is_empty() || frame_bytes.len() % bytes_per_frame != 0 {
        return Err(format!(
            "frame payload must be a non-empty multiple of {bytes_per_frame} hex bytes"
        ));
    }
    let frame_count = frame_bytes.len() / bytes_per_frame;
    if frame_count > 256 || frame_bytes.len() > lm_graphics::ExAnimationRecord::ENCODED_LEN - 8 {
        return Err("ExAnimation frame payload exceeds maximum record size".into());
    }
    raw[1] = u8::try_from(frame_count - 1).map_err(|_| "frame count overflow")?;
    raw[8..8 + frame_bytes.len()].copy_from_slice(&frame_bytes);
    lm_graphics::ExAnimationRecord::decode(&raw).map_err(|e| e.to_string())
}

fn layer1_cell_index(x: usize, y: usize) -> Option<usize> {
    if x >= 64 || y >= 32 {
        return None;
    }
    let plane = x / 32;
    let lx = x % 32;
    let screen = (y / 16) * 2 + (lx / 16);
    let within = (y % 16) * 16 + (lx % 16);
    Some(plane * 0x400 + screen * 0x100 + within)
}

fn decode_smw_message_text(bytes: &[u8; lm_overworld::OverworldMessage::ENCODED_LEN]) -> String {
    let mut lines = Vec::with_capacity(lm_overworld::OverworldMessage::ROWS);
    for row in 0..lm_overworld::OverworldMessage::ROWS {
        let start = row * lm_overworld::OverworldMessage::COLUMNS;
        let slice = &bytes[start..start + lm_overworld::OverworldMessage::COLUMNS];
        let mut line = String::with_capacity(lm_overworld::OverworldMessage::COLUMNS);
        for &byte in slice {
            let ch = match byte {
                0x00..=0x19 => char::from(b'A' + byte),
                0x1a => '!',
                0x1b => '.',
                0x1c => '-',
                0x1d => ',',
                0x1e => '?',
                0x1f => ' ',
                0x22..=0x2b => char::from(b'0' + (byte - 0x22)),
                0x42 => '\'',
                _ => ' ',
            };
            line.push(ch);
        }
        lines.push(line.trim_end().to_owned());
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines.join("\n")
}

fn encode_smw_message_text(text: &str) -> [u8; lm_overworld::OverworldMessage::ENCODED_LEN] {
    let mut out = [0x1f; lm_overworld::OverworldMessage::ENCODED_LEN];
    for (row, line) in text
        .lines()
        .take(lm_overworld::OverworldMessage::ROWS)
        .enumerate()
    {
        let base = row * lm_overworld::OverworldMessage::COLUMNS;
        for (col, ch) in line
            .chars()
            .take(lm_overworld::OverworldMessage::COLUMNS)
            .enumerate()
        {
            let upper = ch.to_ascii_uppercase();
            out[base + col] = match upper {
                'A'..='Z' => (upper as u8) - b'A',
                '0'..='9' => 0x22 + ((upper as u8) - b'0'),
                '!' => 0x1a,
                '.' => 0x1b,
                '-' => 0x1c,
                ',' => 0x1d,
                '?' => 0x1e,
                '\'' => 0x42,
                _ => 0x1f,
            };
        }
    }
    out
}

fn decode_smw_level_name(tiles: &[u8; lm_overworld::OverworldLevelName::TILE_COUNT]) -> String {
    let mut out = String::with_capacity(tiles.len());
    for &byte in tiles {
        let ch = match byte {
            0x00..=0x19 => char::from(b'A' + byte),
            0x1a => '!',
            0x1b => '.',
            0x1c => '-',
            0x1d => ',',
            0x1e => '?',
            0x1f => ' ',
            0x22..=0x2b => char::from(b'0' + (byte - 0x22)),
            0x42 => '\'',
            _ => ' ',
        };
        out.push(ch);
    }
    out.trim_end().to_owned()
}

fn encode_smw_level_name(text: &str) -> [u8; lm_overworld::OverworldLevelName::TILE_COUNT] {
    let mut tiles = [0x1f; lm_overworld::OverworldLevelName::TILE_COUNT];
    for (slot, ch) in text.chars().take(tiles.len()).enumerate() {
        let upper = ch.to_ascii_uppercase();
        tiles[slot] = match upper {
            'A'..='Z' => (upper as u8) - b'A',
            '0'..='9' => 0x22 + ((upper as u8) - b'0'),
            '!' => 0x1a,
            '.' => 0x1b,
            '-' => 0x1c,
            ',' => 0x1d,
            '?' => 0x1e,
            '\'' => 0x42,
            _ => 0x1f,
        };
    }
    tiles
}

fn vanilla_overworld_level_for_tile(tile: u16) -> Option<u16> {
    let slot = tile.checked_sub(0x56)?;
    (slot <= 0x30).then(|| if slot <= 0x24 { slot } else { slot + 0xdc })
}

fn parse_vanilla_overworld_level_tile(text: &str) -> Result<u16, String> {
    let level = level_editor_forms::parse_hex_u16(text, "overworld level number")?;
    let slot = if level <= 0x24 {
        level
    } else if (0x101..=0x10c).contains(&level) {
        level - 0xdc
    } else {
        return Err("vanilla overworld nodes support levels 000-024 and 101-10C".into());
    };
    Ok(0x56 + slot)
}

fn stroke_edits(
    layer: OverworldLayerId,
    cells: &[(usize, usize)],
    tile: u16,
    mut current_tile: impl FnMut(usize, usize) -> Option<u16>,
) -> Vec<OverworldControllerEdit> {
    cells
        .iter()
        .copied()
        .filter_map(|(x, y)| {
            (current_tile(x, y) != Some(tile)).then_some(OverworldControllerEdit::SetLayerTile {
                layer,
                x,
                y,
                tile,
            })
        })
        .collect()
}

fn rectangle_cells(start: (usize, usize), end: (usize, usize)) -> Vec<(usize, usize)> {
    let minimum_x = start.0.min(end.0);
    let maximum_x = start.0.max(end.0);
    let minimum_y = start.1.min(end.1);
    let maximum_y = start.1.max(end.1);
    (minimum_y..=maximum_y)
        .flat_map(|y| (minimum_x..=maximum_x).map(move |x| (x, y)))
        .collect()
}

fn matching_tile_cells(
    width: usize,
    height: usize,
    tiles: &[u16],
    source: (usize, usize),
) -> Vec<(usize, usize)> {
    if width == 0 || height == 0 || tiles.len() != width.saturating_mul(height) {
        return Vec::new();
    }
    let Some(source_tile) = source
        .1
        .checked_mul(width)
        .and_then(|row| row.checked_add(source.0))
        .filter(|index| source.0 < width && source.1 < height && *index < tiles.len())
        .map(|index| tiles[index])
    else {
        return Vec::new();
    };
    tiles
        .iter()
        .enumerate()
        .filter(|(_, tile)| **tile == source_tile)
        .map(|(index, _)| (index % width, index / width))
        .collect()
}

fn flood_fill_cells(
    width: usize,
    height: usize,
    tiles: &[u16],
    start: (usize, usize),
) -> Vec<(usize, usize)> {
    let Some(cell_count) = width.checked_mul(height) else {
        return Vec::new();
    };
    if width == 0
        || height == 0
        || tiles.len() != cell_count
        || start.0 >= width
        || start.1 >= height
    {
        return Vec::new();
    }
    let start_index = start.1 * width + start.0;
    let target = tiles[start_index];
    let mut visited = vec![false; cell_count];
    let mut pending = vec![start];
    let mut cells = Vec::new();
    while let Some((x, y)) = pending.pop() {
        let index = y * width + x;
        if visited[index] || tiles[index] != target {
            continue;
        }
        visited[index] = true;
        cells.push((x, y));
        if x > 0 {
            pending.push((x - 1, y));
        }
        if x + 1 < width {
            pending.push((x + 1, y));
        }
        if y > 0 {
            pending.push((x, y - 1));
        }
        if y + 1 < height {
            pending.push((x, y + 1));
        }
    }
    cells.sort_unstable_by_key(|&(x, y)| (y, x));
    cells
}

#[cfg(test)]
mod canvas_tests {
    use super::{
        MainPathLinkForm, NativeCustomOverworldSpriteEdit, NativeSpriteSecondaryAction,
        OverworldAnimationRate, OverworldControllerEdit, OverworldEndpoint, OverworldLayerId,
        OverworldPathDirection, OverworldPathLink, OverworldPathLinkTable, OverworldPathTarget,
        RomOverworldEditor, append_path_link, composed_route_endpoint, flood_fill_cells, grid_line,
        inclusive_canvas_rect, matching_tile_cells, native_sprite_canvas_edit,
        native_sprite_canvas_position, native_sprite_group_duplicate_edits,
        native_sprite_group_move_edits, native_sprite_secondary_action,
        native_sprite_selection_remove_edits, overworld_animation_preview_tick,
        paint_tool_samples_tile, parse_vanilla_overworld_level_tile, rectangle_cells,
        remove_path_link, route_canvas_endpoint, route_directional_canvas_endpoint,
        route_endpoint_canvas_pixel, stroke_edits, toggle_native_sprite_selection,
        vanilla_overworld_level_for_tile,
    };
    use crate::document_loader::BoundedRead;
    use crate::overworld_editor_render;
    use eframe::egui;

    fn route_link(value: u16) -> OverworldPathLink {
        OverworldPathLink {
            source: OverworldEndpoint {
                x: value,
                y: value + 1,
                submap: 0,
            },
            destination: OverworldEndpoint {
                x: value + 2,
                y: value + 3,
                submap: 1,
            },
            target: OverworldPathTarget {
                x_tile: value as u8,
                y_tile: value as u8,
            },
        }
    }

    #[test]
    fn integrated_route_add_remove_rebases_selection_and_is_failure_atomic() {
        let mut table = OverworldPathLinkTable {
            links: vec![route_link(0), route_link(8)],
        };
        assert_eq!(append_path_link(&mut table, route_link(16)).unwrap(), 2);
        assert_eq!(table.links[2], route_link(16));
        assert_eq!(remove_path_link(&mut table, 2).unwrap(), Some(1));
        assert_eq!(remove_path_link(&mut table, 0).unwrap(), Some(0));
        assert_eq!(remove_path_link(&mut table, 0).unwrap(), None);

        let before = table.clone();
        assert!(remove_path_link(&mut table, 0).is_err());
        assert_eq!(table, before);

        table.links = (0..OverworldPathLinkTable::MAX_LINKS)
            .map(|value| route_link(value as u16))
            .collect();
        let before = table.clone();
        assert!(append_path_link(&mut table, route_link(0xff)).is_err());
        assert_eq!(table, before);
    }

    #[test]
    fn rom_overworld_lifecycle_and_transfer_use_every_typed_key_without_literals() {
        let sources = [
            include_str!("rom_overworld_editor.rs"),
            include_str!("rom_overworld_editor/lifecycle.rs"),
            include_str!("rom_overworld_editor/transfer.rs"),
        ]
        .join("\n");
        for key in lm_app::ExtendedUiTextKey::ALL
            .into_iter()
            .filter(|key| format!("{key:?}").starts_with("RomOverworld"))
        {
            assert!(
                sources.contains(&format!("{key:?}")),
                "missing ROM overworld label {key:?}"
            );
        }
        for child in [
            include_str!("rom_overworld_editor/lifecycle.rs"),
            include_str!("rom_overworld_editor/transfer.rs"),
        ] {
            for literal_widget in [
                "Window::new(\"",
                "ui.heading(\"",
                "ui.label(\"",
                "ui.button(\"",
                "ui.small(\"",
                "Button::new(\"",
            ] {
                assert!(
                    !child.contains(literal_widget),
                    "ROM overworld child surface regressed to fixed widget text: {literal_widget}"
                );
            }
        }
        let main = include_str!("rom_overworld_editor.rs");
        assert_eq!(
            main.matches(concat!(".open(&mut ", "window_open)")).count(),
            2,
            "both primary overworld editor windows must expose a title-bar close button"
        );
        for migrated_literal in [
            "ui.collapsing(\"Visual 8x8 tile picker\"",
            ".text(\"Palette row\")",
            "ui.label(\"The current overworld graphics cannot be previewed.\")",
            "ui.selectable_value(&mut self.layer, 0, \"Layer 1\")",
            "ui.selectable_value(&mut self.layer, 1, \"Layer 2\")",
            "ui.label(\"Map16 tile\")",
            "Button::new(\"Apply layer tile\")",
            "ui.collapsing(\"Rendered graphics destinations\"",
            "ui.collapsing(\"Visual Map16 tile picker\"",
            ".text(\"Map16 page\")",
            ".text(\"Completed event reveals\")",
            "MapPaintTool::Select, \"Select\"",
            "MapPaintTool::Brush, \"Brush\"",
            "MapPaintTool::Rectangle, \"Rectangle\"",
            "MapPaintTool::Fill, \"Fill\"",
            "MapPaintTool::Replace, \"Replace matching\"",
            "MapPaintTool::NativeSprite, \"Place/move native sprite\"",
            "MapPaintTool::RouteSource, \"Set route source\"",
            "MapPaintTool::RouteDestination, \"Set route destination\"",
            ".prefix(\"#\")",
            ".prefix(\"frame $\")",
            "=> \"7.5 fps\"",
            "=> \"15 fps\"",
            "=> \"30 fps\"",
            "=> \"60 fps\"",
        ] {
            assert!(
                !main.contains(migrated_literal),
                "ROM overworld main surface regressed to fixed widget text: {migrated_literal}"
            );
        }
    }

    #[test]
    fn installed_animation_options_and_preview_use_every_typed_key() {
        let source = include_str!("rom_overworld_editor.rs");
        for key in [
            lm_app::ExtendedUiTextKey::OverworldAnimationOptionsHeading,
            lm_app::ExtendedUiTextKey::OverworldAnimationMapSelector,
            lm_app::ExtendedUiTextKey::OverworldAnimationOriginalPalette,
            lm_app::ExtendedUiTextKey::OverworldAnimationOriginalTiles,
            lm_app::ExtendedUiTextKey::OverworldAnimationGlobalFeature,
            lm_app::ExtendedUiTextKey::OverworldAnimationMapFeature,
            lm_app::ExtendedUiTextKey::OverworldAnimationOriginalLightning,
            lm_app::ExtendedUiTextKey::OverworldAnimationOptionsUnsupported,
            lm_app::ExtendedUiTextKey::OverworldAnimationRuntimeRequired,
            lm_app::ExtendedUiTextKey::OverworldAnimationInstallRuntime,
            lm_app::ExtendedUiTextKey::OverworldAnimationInstallRuntimeNotice,
            lm_app::ExtendedUiTextKey::OverworldAnimationInstallBlocked,
            lm_app::ExtendedUiTextKey::OverworldAnimationPreviewHeading,
            lm_app::ExtendedUiTextKey::OverworldAnimationPlay,
            lm_app::ExtendedUiTextKey::OverworldAnimationPause,
            lm_app::ExtendedUiTextKey::OverworldAnimationReset,
            lm_app::ExtendedUiTextKey::OverworldAnimationStepTimer,
            lm_app::ExtendedUiTextKey::OverworldAnimationPhaseTick,
            lm_app::ExtendedUiTextKey::OverworldAnimationTimerNotice,
            lm_app::ExtendedUiTextKey::OverworldAnimationCustom,
            lm_app::ExtendedUiTextKey::OverworldAnimationOneShot,
            lm_app::ExtendedUiTextKey::OverworldAnimationManualFrame,
            lm_app::ExtendedUiTextKey::OverworldAnimationActive,
            lm_app::ExtendedUiTextKey::OverworldAnimationEventPrefix,
            lm_app::ExtendedUiTextKey::OverworldAnimationPassed,
            lm_app::ExtendedUiTextKey::OverworldAnimationEventManualNotice,
            lm_app::ExtendedUiTextKey::OverworldAnimationNoRecordsNotice,
        ] {
            assert!(
                source.contains(&format!("ExtendedUiTextKey::{key:?}")),
                "installed animation UI does not consume {key:?}"
            );
        }
        for bypass in [
            "ui.heading(\"Per-map animation options\")",
            "ui.button(\"Reset\")",
            "egui::Button::new(\"Step timer\")",
            "ui.small(\"No animation records are installed.\")",
        ] {
            assert!(
                !source.contains(bypass),
                "installed animation UI bypasses typed localization: {bypass}"
            );
        }
    }

    #[test]
    fn native_sprite_form_preserves_variable_extensions_and_hex_coordinates() {
        let mut editor = RomOverworldEditor::default();
        editor.native_sprite.id = "2A".into();
        editor.native_sprite.x = "01F8".into();
        editor.native_sprite.y = "0100".into();
        editor.native_sprite.screen = "F8".into();
        editor.native_sprite.extra = "01, aB 7f".into();
        assert_eq!(
            editor.parse_native_sprite().unwrap(),
            lm_overworld::NativeCustomOverworldSprite {
                id: 0x2a,
                x: 0x1f8,
                y: 0x100,
                screen: 0xf8,
                extra: vec![1, 0xab, 0x7f],
            }
        );
    }

    #[test]
    fn native_sprite_canvas_selection_maps_main_and_shared_planes_locally() {
        assert_eq!(native_sprite_canvas_position(0, 63, 63), Some((504, 504)));
        assert_eq!(native_sprite_canvas_position(1, 64, 2), Some((0, 16)));
        assert_eq!(native_sprite_canvas_position(6, 127, 63), Some((504, 504)));
        assert_eq!(native_sprite_canvas_position(0, 64, 0), None);
        assert_eq!(native_sprite_canvas_position(2, 63, 0), None);
        assert_eq!(native_sprite_canvas_position(7, 64, 0), None);
    }

    #[test]
    fn native_sprite_canvas_tool_inserts_at_end_or_replaces_selected_record() {
        let sprite = lm_overworld::NativeCustomOverworldSprite {
            id: 3,
            x: 0,
            y: 0,
            screen: 8,
            extra: vec![0xaa],
        };
        assert!(matches!(
            native_sprite_canvas_edit(1, 4, 4, sprite.clone(), (70, 3)).unwrap(),
            NativeCustomOverworldSpriteEdit::Insert { map: 1, index: 4, sprite }
                if (sprite.x, sprite.y) == (48, 24)
        ));
        assert!(matches!(
            native_sprite_canvas_edit(0, 2, 4, sprite, (10, 5)).unwrap(),
            NativeCustomOverworldSpriteEdit::Replace { map: 0, index: 2, sprite }
                if (sprite.x, sprite.y) == (80, 40)
        ));
    }

    #[test]
    fn native_sprite_selection_toggle_and_marquee_rectangle_are_deterministic() {
        let mut selected = std::collections::BTreeSet::from([1, 4]);
        toggle_native_sprite_selection(&mut selected, 1);
        toggle_native_sprite_selection(&mut selected, 3);
        assert_eq!(selected, std::collections::BTreeSet::from([3, 4]));
        assert_eq!(inclusive_canvas_rect((20, 30), (12, 9)), (12, 9, 21, 31));
        assert_eq!(inclusive_canvas_rect((7, 8), (7, 8)), (7, 8, 8, 9));
        assert_eq!(
            native_sprite_secondary_action(true, Some(5), true),
            Some(NativeSpriteSecondaryAction::EditProperties(5))
        );
        assert_eq!(native_sprite_secondary_action(true, None, true), None);
        assert_eq!(
            native_sprite_secondary_action(false, Some(5), true),
            Some(NativeSpriteSecondaryAction::DuplicateSelection)
        );
        assert_eq!(native_sprite_secondary_action(false, Some(5), false), None);
    }

    #[test]
    fn native_sprite_group_drag_is_one_ordered_constrained_edit_batch() {
        let sprite = |id, x, y| lm_overworld::NativeCustomOverworldSprite {
            id,
            x,
            y,
            screen: id.wrapping_add(0x10),
            extra: vec![id, 0xaa],
        };
        let records = vec![sprite(1, 8, 16), sprite(2, 496, 24), sprite(3, 40, 32)];
        let edits =
            native_sprite_group_move_edits(2, &records, &[2, 0, 2], (520, 16), (544, 40)).unwrap();
        assert_eq!(edits.len(), 2);
        assert!(matches!(
            &edits[0],
            NativeCustomOverworldSpriteEdit::Replace { map: 2, index: 0, sprite }
                if (sprite.x, sprite.y, sprite.screen, sprite.extra.as_slice())
                    == (32, 40, 0x11, &[1, 0xaa])
        ));
        assert!(matches!(
            &edits[1],
            NativeCustomOverworldSpriteEdit::Replace { map: 2, index: 2, sprite }
                if (sprite.x, sprite.y) == (64, 56)
        ));

        let constrained =
            native_sprite_group_move_edits(0, &records, &[0, 1], (8, 8), (80, 8)).unwrap();
        assert!(matches!(
            &constrained[0],
            NativeCustomOverworldSpriteEdit::Replace { sprite, .. } if sprite.x == 16
        ));
        assert!(matches!(
            &constrained[1],
            NativeCustomOverworldSpriteEdit::Replace { sprite, .. } if sprite.x == 504
        ));
        assert!(
            native_sprite_group_move_edits(0, &records, &[0], (8, 8), (9, 9))
                .unwrap()
                .is_empty()
        );
        assert!(native_sprite_group_move_edits(0, &records, &[9], (0, 0), (8, 0)).is_err());
    }

    #[test]
    fn native_sprite_right_drag_duplicates_the_complete_group_and_delete_is_descending() {
        let sprite = |id, x, y| lm_overworld::NativeCustomOverworldSprite {
            id,
            x,
            y,
            screen: id,
            extra: vec![id],
        };
        let records = vec![sprite(1, 16, 24), sprite(2, 40, 8), sprite(3, 80, 80)];
        let edits =
            native_sprite_group_duplicate_edits(1, &records, &[1, 0], (512 + 64, 40)).unwrap();
        assert_eq!(edits.len(), 2);
        assert!(matches!(
            &edits[0],
            NativeCustomOverworldSpriteEdit::Insert { map: 1, index: 3, sprite }
                if (sprite.id, sprite.x, sprite.y, sprite.extra.as_slice())
                    == (1, 64, 40, &[1])
        ));
        assert!(matches!(
            &edits[1],
            NativeCustomOverworldSpriteEdit::Insert { map: 1, index: 4, sprite }
                if (sprite.id, sprite.x, sprite.y) == (2, 88, 24)
        ));
        assert!(native_sprite_group_duplicate_edits(0, &records, &[0], (520, 40)).is_err());
        let full = vec![sprite(4, 0, 0); 24];
        assert!(native_sprite_group_duplicate_edits(0, &full, &[0], (0, 0)).is_err());

        let selected = std::collections::BTreeSet::from([1, 3, 7]);
        let deletes = native_sprite_selection_remove_edits(2, &selected);
        assert!(matches!(
            deletes.as_slice(),
            [
                NativeCustomOverworldSpriteEdit::Remove { map: 2, index: 7 },
                NativeCustomOverworldSpriteEdit::Remove { map: 2, index: 3 },
                NativeCustomOverworldSpriteEdit::Remove { map: 2, index: 1 }
            ]
        ));
    }

    #[test]
    fn native_sprite_canvas_hit_test_selects_topmost_record_on_the_active_plane() {
        let sprite = |id, x, y| lm_overworld::NativeCustomOverworldSprite {
            id,
            x,
            y,
            screen: 0,
            extra: Vec::new(),
        };
        let table = lm_overworld::NativeCustomOverworldSpriteTable {
            maps: [
                vec![sprite(1, 80, 40), sprite(2, 80, 40)],
                vec![sprite(3, 48, 24)],
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
            ],
        };

        assert_eq!(
            overworld_editor_render::native_custom_sprite_hit_test(None, &table, 0, (80, 40)),
            Some(1)
        );
        assert_eq!(
            overworld_editor_render::native_custom_sprite_hit_test(None, &table, 1, (560, 24)),
            Some(0)
        );
        assert_eq!(
            overworld_editor_render::native_custom_sprite_hit_test(None, &table, 0, (560, 24)),
            None
        );
        assert_eq!(
            overworld_editor_render::native_custom_sprite_hit_test(None, &table, 1, (80, 40)),
            None
        );
        assert_eq!(
            overworld_editor_render::native_custom_sprite_hit_test(None, &table, 7, (512, 0)),
            None
        );
    }

    #[test]
    fn overworld_animation_clock_uses_the_authenticated_native_preview_cadence() {
        assert_eq!(
            overworld_animation_preview_tick(f64::NAN, OverworldAnimationRate::Fps15),
            0
        );
        assert_eq!(
            overworld_animation_preview_tick(-1.0, OverworldAnimationRate::Fps15),
            0
        );
        assert_eq!(
            overworld_animation_preview_tick(0.0, OverworldAnimationRate::Fps15),
            0
        );
        for rate in OverworldAnimationRate::ALL {
            let interval = rate.interval_seconds();
            assert_eq!(overworld_animation_preview_tick(interval * 0.99, rate), 0);
            assert_eq!(overworld_animation_preview_tick(interval, rate), 1);
            let callbacks = 64 / rate.substeps_per_tick();
            assert_eq!(overworld_animation_preview_tick(0.960, rate), callbacks);
            assert_eq!(
                rate.substeps_per_tick() * overworld_animation_preview_tick(0.960, rate),
                64
            );
        }
    }

    #[test]
    fn active_complete_transfer_rejects_direct_mutation_entry_point() {
        let mut editor = RomOverworldEditor::default();
        editor
            .transfer_loader
            .start(vec![BoundedRead::new(
                std::env::temp_dir().join(format!(
                    "lm-missing-overworld-transfer-{}",
                    std::process::id()
                )),
                1,
                "missing transfer fixture",
            )])
            .unwrap();
        assert!(editor.transfer_busy());
        editor.apply_many(&[OverworldControllerEdit::SetLayerTile {
            layer: OverworldLayerId::Layer1,
            x: 0,
            y: 0,
            tile: 1,
        }]);
        assert_eq!(
            editor.error.as_deref(),
            Some("overworld editing is disabled during file transfer")
        );
    }

    #[test]
    fn drag_strokes_cover_skipped_grid_cells_in_both_directions() {
        assert_eq!(
            grid_line((1, 2), (5, 2)),
            vec![(1, 2), (2, 2), (3, 2), (4, 2), (5, 2)]
        );
        assert_eq!(
            grid_line((4, 4), (1, 1)),
            vec![(4, 4), (3, 3), (2, 2), (1, 1)]
        );
        assert_eq!(grid_line((3, 7), (3, 7)), vec![(3, 7)]);
    }

    #[test]
    fn stroke_batch_preserves_order_and_omits_unchanged_cells() {
        let edits = stroke_edits(
            OverworldLayerId::Layer2,
            &[(2, 4), (3, 4), (4, 4)],
            0x1234,
            |x, _| (x == 3).then_some(0x1234),
        );
        assert_eq!(
            edits,
            vec![
                OverworldControllerEdit::SetLayerTile {
                    layer: OverworldLayerId::Layer2,
                    x: 2,
                    y: 4,
                    tile: 0x1234,
                },
                OverworldControllerEdit::SetLayerTile {
                    layer: OverworldLayerId::Layer2,
                    x: 4,
                    y: 4,
                    tile: 0x1234,
                },
            ]
        );
    }

    #[test]
    fn rectangle_cells_are_normalized_and_row_major() {
        assert_eq!(
            rectangle_cells((3, 2), (1, 1)),
            vec![(1, 1), (2, 1), (3, 1), (1, 2), (2, 2), (3, 2)]
        );
    }

    #[test]
    fn flood_fill_is_four_connected_bounded_and_row_major() {
        let tiles = [1, 1, 9, 1, 9, 2, 2, 2, 2];
        assert_eq!(
            flood_fill_cells(3, 3, &tiles, (0, 0)),
            vec![(0, 0), (1, 0), (0, 1)]
        );
        assert_eq!(flood_fill_cells(3, 3, &tiles, (2, 0)), vec![(2, 0)]);
        assert!(flood_fill_cells(3, 3, &tiles[..8], (0, 0)).is_empty());
        assert!(flood_fill_cells(3, 3, &tiles, (3, 0)).is_empty());
    }

    #[test]
    fn matching_tile_cells_replace_noncontiguous_occurrences_in_row_major_order() {
        let tiles = [1, 2, 1, 3, 1, 2, 1, 4, 4];
        assert_eq!(
            matching_tile_cells(3, 3, &tiles, (1, 0)),
            vec![(1, 0), (2, 1)]
        );
        assert_eq!(
            matching_tile_cells(3, 3, &tiles, (0, 0)),
            vec![(0, 0), (2, 0), (1, 1), (0, 2)]
        );
        assert!(matching_tile_cells(3, 3, &tiles[..8], (0, 0)).is_empty());
        assert!(matching_tile_cells(3, 3, &tiles, (3, 0)).is_empty());
    }

    #[test]
    fn ctrl_click_samples_only_with_active_terrain_tools() {
        for tool in [
            super::MapPaintTool::Brush,
            super::MapPaintTool::Rectangle,
            super::MapPaintTool::Fill,
            super::MapPaintTool::Replace,
        ] {
            assert!(paint_tool_samples_tile(tool, true, true));
            assert!(!paint_tool_samples_tile(tool, false, true));
            assert!(!paint_tool_samples_tile(tool, true, false));
        }
        for tool in [
            super::MapPaintTool::Select,
            super::MapPaintTool::NativeSprite,
            super::MapPaintTool::RouteSource,
            super::MapPaintTool::RouteDestination,
        ] {
            assert!(!paint_tool_samples_tile(tool, true, true));
        }
    }

    #[test]
    fn integrated_route_form_round_trips_every_native_field() {
        let link = OverworldPathLink {
            source: OverworldEndpoint {
                x: 0x1234,
                y: 0x5678,
                submap: 0x9a,
            },
            destination: OverworldEndpoint {
                x: 0xbcde,
                y: 0xf012,
                submap: 0x34,
            },
            target: OverworldPathTarget {
                x_tile: 0x56,
                y_tile: 0x78,
            },
        };
        let mut form = MainPathLinkForm {
            index: 3,
            ..Default::default()
        };
        form.set(link);
        assert_eq!(form.loaded, Some(3));
        assert_eq!(form.parse().unwrap(), link);
        form.target_x = "100".into();
        assert!(form.parse().is_err());

        form.set(OverworldPathLink {
            destination: OverworldEndpoint {
                x: 0xffff,
                y: 0xffff,
                submap: 0xff,
            },
            ..link
        });
        assert!(form.one_way);
        form.destination_x = "not parsed while one-way".into();
        assert_eq!(form.parse().unwrap().destination.x, 0xffff);
    }

    #[test]
    fn directional_route_canvas_clicks_apply_lunar_magic_edge_offsets() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1024.0, 512.0));
        let position = egui::pos2(320.0, 40.0);
        let cases = [
            (OverworldPathDirection::Up, (328, 40)),
            (OverworldPathDirection::Down, (312, 40)),
            (OverworldPathDirection::Left, (320, 48)),
            (OverworldPathDirection::Right, (320, 32)),
        ];
        for (direction, (x, y)) in cases {
            assert_eq!(
                route_directional_canvas_endpoint(rect, position, 0, direction),
                Some(OverworldEndpoint { x, y, submap: 0 })
            );
        }
    }

    #[test]
    fn retained_lm363_left_to_up_one_way_route_transition_is_exact() {
        let fixture = include_str!(
            "../../../docs/oracle-work/lm363/pristine-us/overworld-path-direction/transition.tsv"
        );
        let fixture_field = |name: &str, column: usize| {
            fixture
                .lines()
                .find(|line| line.starts_with(name))
                .unwrap()
                .split('\t')
                .nth(column)
                .unwrap()
        };
        let record_hex = |column: usize| {
            fixture_field("interleaved_record_hex\t", column)
                .as_bytes()
                .chunks_exact(2)
                .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(fixture_field("rejection_tile_type\t", 1), "00");
        assert_eq!(fixture_field("rejection_title\t", 1), "Wrong type of tile!");
        assert_eq!(
            fixture_field("rejection_body\t", 1),
            "An exit tile must be selected to use this."
        );
        assert_eq!(
            fixture_field("rejection_rom_sha256\t", 1),
            fixture_field("rejection_rom_sha256\t", 2)
        );
        let before = OverworldPathLink {
            source: OverworldEndpoint {
                x: 0x00d8,
                y: 0x00a0,
                submap: 0,
            },
            destination: OverworldEndpoint {
                x: 0x0058,
                y: 0x0150,
                submap: 2,
            },
            target: OverworldPathTarget {
                x_tile: 0x05,
                y_tile: 0x14,
            },
        };
        assert_eq!(
            &OverworldPathLinkTable {
                links: vec![before],
            }
            .encode_native_file()
            .unwrap()[12..],
            record_hex(1)
        );
        let mut form = MainPathLinkForm {
            index: 4,
            direction: OverworldPathDirection::Left,
            ..Default::default()
        };
        form.set(before);
        form.one_way = true;
        form.direction = OverworldPathDirection::Up;
        form.reorient_from(OverworldPathDirection::Left).unwrap();

        let after = form.parse().unwrap();
        assert_eq!(
            after,
            OverworldPathLink {
                source: OverworldEndpoint {
                    x: 0x00e0,
                    y: 0x0098,
                    submap: 0,
                },
                destination: OverworldEndpoint {
                    x: 0xffff,
                    y: 0xffff,
                    submap: 0xff,
                },
                target: before.target,
            }
        );
        assert_eq!(
            &OverworldPathLinkTable { links: vec![after] }
                .encode_native_file()
                .unwrap()[12..],
            record_hex(2)
        );
    }

    #[test]
    fn route_points_map_main_and_shared_submap_runtime_planes() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1024.0, 512.0));
        assert_eq!(
            route_canvas_endpoint(rect, egui::pos2(320.0, 40.0), 6),
            Some(OverworldEndpoint {
                x: 320,
                y: 40,
                submap: 0,
            })
        );
        assert_eq!(
            route_canvas_endpoint(rect, egui::pos2(511.0, 511.0), 6),
            Some(OverworldEndpoint {
                x: 504,
                y: 504,
                submap: 0,
            })
        );
        assert_eq!(
            route_canvas_endpoint(rect, egui::pos2(512.0, 40.0), 4),
            Some(OverworldEndpoint {
                x: 0,
                y: 40,
                submap: 4,
            })
        );
        assert_eq!(
            route_canvas_endpoint(rect, egui::pos2(512.0, 40.0), 0),
            None
        );
        assert_eq!(
            route_endpoint_canvas_pixel(OverworldEndpoint {
                x: 0x140,
                y: 0x28,
                submap: 0,
            }),
            Some((0x140, 0x28))
        );
        assert_eq!(
            route_endpoint_canvas_pixel(OverworldEndpoint {
                x: 0x48,
                y: 0x10,
                submap: 1,
            }),
            Some((0x248, 0x10))
        );
        assert_eq!(
            route_endpoint_canvas_pixel(OverworldEndpoint {
                x: 0x200,
                y: 0x200,
                submap: 3,
            }),
            Some((0x200, 0))
        );
        assert_eq!(
            route_endpoint_canvas_pixel(OverworldEndpoint {
                x: 0,
                y: 0,
                submap: 7,
            }),
            None
        );
    }

    #[test]
    fn composed_canvas_routes_and_vanilla_level_nodes_use_game_coordinates() {
        assert_eq!(
            composed_route_endpoint((9, 5), 0, OverworldPathDirection::Right),
            Some(OverworldEndpoint {
                x: 72,
                y: 32,
                submap: 0,
            })
        );
        assert_eq!(
            composed_route_endpoint((64, 5), 0, OverworldPathDirection::Right),
            None
        );
        assert_eq!(
            composed_route_endpoint((64 + 9, 5), 1, OverworldPathDirection::Right),
            Some(OverworldEndpoint {
                x: 72,
                y: 32,
                submap: 1,
            })
        );
        assert_eq!(
            composed_route_endpoint((63, 5), 1, OverworldPathDirection::Right),
            None
        );
        assert_eq!(parse_vanilla_overworld_level_tile("000").unwrap(), 0x56);
        assert_eq!(parse_vanilla_overworld_level_tile("024").unwrap(), 0x7a);
        assert_eq!(parse_vanilla_overworld_level_tile("101").unwrap(), 0x7b);
        assert_eq!(parse_vanilla_overworld_level_tile("10C").unwrap(), 0x86);
        assert_eq!(vanilla_overworld_level_for_tile(0x56), Some(0x000));
        assert_eq!(vanilla_overworld_level_for_tile(0x86), Some(0x10c));
        assert!(parse_vanilla_overworld_level_tile("1050").is_err());
        assert_eq!(vanilla_overworld_level_for_tile(0x87), None);
    }

    #[test]
    fn warp_pixel_decoders_handle_sentinels_and_packed_coordinates() {
        use super::{OverworldWarpEndpoint, decode_warp_dest_pixel, decode_warp_source_pixel};
        let unused = OverworldWarpEndpoint {
            packed_vertical: 0xffff,
            horizontal_tile: 0xffff,
        };
        assert_eq!(decode_warp_source_pixel(unused), None);
        assert_eq!(decode_warp_dest_pixel(unused), None);
        let invalid_submap = OverworldWarpEndpoint {
            packed_vertical: 0x0700,
            horizontal_tile: 0x0002,
        };
        assert_eq!(decode_warp_source_pixel(invalid_submap), None);
        // Source: submap 3, y tile 5, x tile 9 -> (3, 152, 88).
        let src = OverworldWarpEndpoint {
            packed_vertical: (3 << 8) | 5,
            horizontal_tile: 9,
        };
        assert_eq!(decode_warp_source_pixel(src), Some((3, 152, 88)));
        // Destination: submap 2 (bit 9), y tile 4 (bits 4..8), x tile 7 (bits 4..8) -> (2, 120, 72).
        let dst = OverworldWarpEndpoint {
            packed_vertical: (2 << 9) | (4 << 4),
            horizontal_tile: 7 << 4,
        };
        assert_eq!(decode_warp_dest_pixel(dst), Some((2, 120, 72)));

        // Exact Lunar Magic 3.63 retained transition.tsv bit encodings:
        // record_00: src(0, 7, 0x11) -> (0x0011, 0x0007), dst(2, 0x14, 0x0a) -> (0x04a8, 0x0148)
        let enc_src = super::encode_warp_source_endpoint(0, 7, 0x11).unwrap();
        assert_eq!(enc_src.packed_vertical, 0x0011);
        assert_eq!(enc_src.horizontal_tile, 0x0007);
        assert_eq!(
            decode_warp_source_pixel(enc_src),
            Some((0, 7 * 16 + 8, 0x11 * 16 + 8))
        );

        let enc_dst = super::encode_warp_dest_endpoint(2, 0x14, 0x0a).unwrap();
        assert_eq!(enc_dst.packed_vertical, 0x04a8);
        assert_eq!(enc_dst.horizontal_tile, 0x0148);
        assert_eq!(
            decode_warp_dest_pixel(enc_dst),
            Some((2, 0x14 * 16 + 8, 0x0a * 16 + 8))
        );

        let enc_dst_sub6 = super::encode_warp_dest_endpoint(6, 0x1d, 0x12).unwrap();
        assert_eq!(enc_dst_sub6.packed_vertical, 0x0d28);
        assert_eq!(enc_dst_sub6.horizontal_tile, 0x01d8);
        assert_eq!(super::encode_warp_source_endpoint(7, 0, 0), None);
        assert_eq!(super::encode_warp_dest_endpoint(0, 32, 0), None);
    }

    #[test]
    fn smw_level_name_ascii_codec_round_trips_and_pads_with_blank_glyph() {
        let encoded = super::encode_smw_level_name("Yoshi's Island 1!");
        assert_eq!(encoded.len(), lm_overworld::OverworldLevelName::TILE_COUNT);
        assert_eq!(encoded[0], 24); // 'Y'
        assert_eq!(encoded[5], 0x42); // '\''
        assert_eq!(encoded[15], 0x23); // '1'
        assert_eq!(encoded[16], 0x1a); // '!'
        assert_eq!(encoded[17], 0x1f); // space padding
        assert_eq!(encoded[18], 0x1f);
        assert_eq!(super::decode_smw_level_name(&encoded), "YOSHI'S ISLAND 1!");
    }

    #[test]
    fn layer1_cell_index_and_smw_message_codec_round_trip_cleanly() {
        assert_eq!(super::layer1_cell_index(0, 0), Some(0));
        assert_eq!(super::layer1_cell_index(16, 0), Some(0x100));
        assert_eq!(super::layer1_cell_index(0, 16), Some(0x200));
        assert_eq!(super::layer1_cell_index(32, 0), Some(0x400));
        assert_eq!(super::layer1_cell_index(63, 31), Some(0x7ff));
        assert_eq!(super::layer1_cell_index(64, 0), None);
        assert_eq!(super::layer1_cell_index(0, 32), None);

        let encoded = super::encode_smw_message_text("WELCOME TO\nYOSHI'S ISLAND 1!");
        assert!(!encoded.contains(&0xfe));
        assert_eq!(
            super::decode_smw_message_text(&encoded),
            "WELCOME TO\nYOSHI'S ISLAND 1!"
        );
    }
}
