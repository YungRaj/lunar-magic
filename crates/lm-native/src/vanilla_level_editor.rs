use eframe::egui;
use lm_app::{
    AppState, Command, EditorMode, ExtendedUiTextKey, LevelController, LocalizationCatalog,
    NativeLevelEdit, RomExpansionCommand, VanillaEntranceController,
};
use lm_level::{
    CustomMusicError, CustomMusicTrack, CustomTimeError, CustomTimeSettings,
    Layer1VerticalScrollMode, LegacyHeaderEdit, LevelScreenExtentMode, NativeSpriteRecordFields,
    ObjectCoordinateNibbles, ObjectEdit, ObjectRecord, SecondaryExitTable, SeparateMidwayEntrance,
    SpriteLengthTable, SpriteToken, native_level_screen_count,
};
use lm_project::LevelSaveOptions;
use lm_project::{Project, VanillaMainEntrance};
use lm_rats::{AllocationPolicy, ProtectedRange};
use lm_rom::{Mapper, Region, RomImage, SnesPointer24, SupportedGame};
use std::collections::{BTreeSet, HashMap};

use crate::user_toolbar_images::{
    MainToolbarImageSet, OriginalCatalogAction, OriginalTiledImage, OriginalToolbarImages,
    tiled_surface_canvas_size,
};

mod canvas_interaction;
mod rendering;
mod sprites_and_bosses;
#[cfg(test)]
mod tests;

use rendering::*;
pub(crate) use rendering::{
    draw_custom_map16_tile, horizontal_primary_entrance_label_pixels,
    horizontal_primary_entrance_marker_pixels, midway_entrance_label_pixels,
    midway_entrance_marker_pixels, secondary_entrance_marker_and_label_pixels,
    vertical_primary_entrance_label_pixels, vertical_primary_entrance_marker_pixels,
};
use sprites_and_bosses::*;
pub(crate) use sprites_and_bosses::{draw_sprite_preview_definition, standard_sprite_preview_mode};

const ROM_LEVEL_CANVAS_CELL: f32 = 12.0;
// In game view, 100% means one SNES screen fitted to the pane. Keep that as the
// crisp default, but permit overview scales for tall and multi-screen levels.
const ROM_LEVEL_CANVAS_MIN_ZOOM: u16 = 1;
const ROM_LEVEL_CANVAS_MAX_ZOOM: u16 = 300;
const ROM_LEVEL_CANVAS_ZOOM_STEP: u16 = 10;
const ROM_LEVEL_CANVAS_INITIAL_PREVIOUS_ZOOM: u16 = 200;
const ROM_LEVEL_CANVAS_ZOOM_MENU: [u16; 9] = [25, 50, 75, 100, 125, 150, 200, 250, 300];
const CATALOG_PREVIEW_LOGICAL_SIDE: f32 = 256.0;
const CATALOG_PREVIEW_ZOOM_MENU: [u16; 6] = [100, 200, 300, 400, 600, 800];
const LUNAR_MAGIC_ANIMATION_TICK_SECONDS: f64 = 0.06;
const NATIVE_LEVEL_MINOR_TILES: u16 = 27;
const VERTICAL_LEVEL_MINOR_TILES: u16 = 32;
const VANILLA_EMPTY_MAP16_TILE: u16 = 0x25;
const VANILLA_ENTRANCE_Y_LOW: [u8; 16] = [
    0x00, 0x30, 0x60, 0x80, 0xa0, 0xb0, 0xc0, 0xe0, 0x10, 0x30, 0x50, 0x60, 0x70, 0x90, 0x00, 0x00,
];
const VANILLA_ENTRANCE_Y_HIGH: [u8; 16] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01,
];
const VANILLA_ENTRANCE_X_LOW: [u8; 8] = [0x10, 0x80, 0x00, 0xe0, 0x10, 0x70, 0x00, 0xe0];
const VANILLA_VERTICAL_ENTRANCE_X_HIGH: [u8; 8] = [0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x01, 0x01];
const VANILLA_ALTERNATE_VERTICAL_ENTRANCE_X_HIGH: [u8; 8] = [0; 8];
const VANILLA_LAYER2_VERTICAL_SCROLL: [u8; 16] = [3, 1, 1, 0, 0, 2, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0];
const VANILLA_LAYER2_HORIZONTAL_SCROLL: [u8; 16] = [2, 2, 1, 0, 1, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0];
const VANILLA_INITIAL_LAYER1_Y: [u8; 4] = [0x00, 0x60, 0xc0, 0x00];
const VANILLA_INITIAL_LAYER2_Y: [u8; 4] = [0x60, 0x90, 0xc0, 0x00];
// At the default desktop window size this leaves the one-screen canvas pane close to 256:224.
// The user can drag the workspace divider away from this initial tools-column width.
const ROM_LEVEL_TOOL_PANEL_WIDTH: f32 = 530.0;
const ROM_LEVEL_TOOL_PANEL_MIN_WIDTH: f32 = 140.0;
const ROM_LEVEL_CANVAS_MIN_WIDTH: f32 = 160.0;
const ROM_LEVEL_WORKSPACE_DIVIDER_WIDTH: f32 = 12.0;
const STANDARD_SPRITE_MAX: u8 = 0xed;
const ORIGINAL_GENERAL_OPTIONS_DIALOG_ID: u16 = 0x041f;
const ORIGINAL_SCAN_EXITS_CONTROL_ID: u32 = 0x22a9;
const ORIGINAL_COUNT_SPRITES_CONTROL_ID: u32 = 0x22aa;
const ORIGINAL_OBJECT_PLACEMENT_CONTROL_ID: u32 = 0x22ab;
const ORIGINAL_VERTICAL_FIREBALL_CONTROL_ID: u32 = 0x22ad;

fn original_general_option_text<'a>(
    catalog: Option<&'a LocalizationCatalog>,
    control_id: u32,
    fallback: &'a str,
) -> &'a str {
    catalog
        .and_then(|catalog| {
            catalog.original_dialog_control_text(ORIGINAL_GENERAL_OPTIONS_DIALOG_ID, control_id)
        })
        .unwrap_or(fallback)
}

fn vanilla_text(catalog: Option<&LocalizationCatalog>, key: ExtendedUiTextKey) -> String {
    crate::frontend_ui::extended_localized_text(catalog, key)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LevelToolPanel {
    Settings,
    Layer2,
    Sprites,
    ScreenExits,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EntranceOverlayToggle {
    All,
    Primary,
    Secondary,
    Midway,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct EntranceOverlayVisibility {
    all: bool,
    primary: bool,
    secondary: bool,
    midway: bool,
}

impl Default for EntranceOverlayVisibility {
    fn default() -> Self {
        Self {
            all: true,
            primary: true,
            secondary: true,
            midway: true,
        }
    }
}

impl LevelToolPanel {
    const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct EditorKey {
    revision: u64,
    level: u16,
    sprite_lengths_signature: u64,
}

#[derive(Clone, Copy, Debug, Default)]
struct HeaderForm {
    background_palette: u8,
    last_screen: u8,
    level_mode: u8,
    background_color: u8,
    sprite_tileset: u8,
    default_music_selector: u8,
    custom_music_enabled: bool,
    custom_music_track: u8,
    time_limit_selector: u8,
    custom_time_enabled: bool,
    custom_time_value: u16,
    force_time_reset: bool,
    sprite_palette: u8,
    foreground_palette: u8,
    object_tileset: u8,
    layer1_vertical_scroll: u8,
}

impl HeaderForm {
    fn from_controller(controller: &LevelController) -> Self {
        let header = controller.level().layer1.header;
        let vertical = lm_profile::smw_us_v1_level_mode(header.level_mode()).vertical;
        let custom_time = controller.level().layer1.objects.custom_time(vertical);
        let custom_music = controller.level().layer1.objects.custom_music();
        Self {
            background_palette: header.background_palette(),
            last_screen: header.last_screen(),
            level_mode: header.level_mode(),
            background_color: header.background_color(),
            sprite_tileset: header.sprite_tileset(),
            default_music_selector: header.default_music_selector(),
            custom_music_enabled: custom_music.is_some(),
            custom_music_track: custom_music.map_or(0, CustomMusicTrack::value),
            time_limit_selector: header.time_limit_selector(),
            custom_time_enabled: custom_time.is_some(),
            custom_time_value: custom_time.map_or(300, CustomTimeSettings::value),
            force_time_reset: custom_time.is_some_and(CustomTimeSettings::force_reset),
            sprite_palette: header.sprite_palette(),
            foreground_palette: header.foreground_palette(),
            object_tileset: header.object_tileset(),
            layer1_vertical_scroll: header.layer1_vertical_scroll().raw(),
        }
    }

    fn edits(self) -> Result<Vec<NativeLevelEdit>, HeaderFormError> {
        let custom_time = self
            .custom_time_enabled
            .then(|| CustomTimeSettings::new(self.custom_time_value, self.force_time_reset))
            .transpose()
            .map_err(HeaderFormError::CustomTime)?;
        let custom_music = self
            .custom_music_enabled
            .then(|| CustomMusicTrack::new(self.custom_music_track))
            .transpose()
            .map_err(HeaderFormError::CustomMusic)?;
        Ok(vec![
            NativeLevelEdit::LegacyHeader(LegacyHeaderEdit::BackgroundPalette(
                self.background_palette,
            )),
            NativeLevelEdit::LegacyHeader(LegacyHeaderEdit::LastScreen(self.last_screen)),
            NativeLevelEdit::LegacyHeader(LegacyHeaderEdit::LevelMode(self.level_mode)),
            NativeLevelEdit::LegacyHeader(LegacyHeaderEdit::BackgroundColor(self.background_color)),
            NativeLevelEdit::LegacyHeader(LegacyHeaderEdit::SpriteTileset(self.sprite_tileset)),
            NativeLevelEdit::LegacyHeader(LegacyHeaderEdit::DefaultMusicSelector(
                self.default_music_selector,
            )),
            NativeLevelEdit::LegacyHeader(LegacyHeaderEdit::TimeLimitSelector(
                self.time_limit_selector,
            )),
            NativeLevelEdit::LegacyHeader(LegacyHeaderEdit::SpritePalette(self.sprite_palette)),
            NativeLevelEdit::LegacyHeader(LegacyHeaderEdit::ForegroundPalette(
                self.foreground_palette,
            )),
            NativeLevelEdit::LegacyHeader(LegacyHeaderEdit::ObjectTileset(self.object_tileset)),
            NativeLevelEdit::LegacyHeader(LegacyHeaderEdit::Layer1VerticalScroll(
                Layer1VerticalScrollMode::from_raw(self.layer1_vertical_scroll),
            )),
            NativeLevelEdit::SetCustomTime(custom_time),
            NativeLevelEdit::SetCustomMusic(custom_music),
        ])
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum HeaderFormError {
    CustomTime(CustomTimeError),
    CustomMusic(CustomMusicError),
}

impl std::fmt::Display for HeaderFormError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CustomTime(error) => error.fmt(formatter),
            Self::CustomMusic(error) => error.fmt(formatter),
        }
    }
}

#[derive(Clone, Debug, Default)]
struct ObjectForm {
    encoded: String,
    command_id: u8,
    parameter: u8,
    first_coordinate: u8,
    second_coordinate: u8,
    advances_screen: bool,
    screen_jump: Option<(lm_level::ScreenJumpEncoding, u16)>,
    screen_exit: Option<(u8, u16)>,
    extended_command27_size: Option<(u8, u8)>,
}

#[derive(Clone, Debug)]
struct ConditionalDirectMap16Form {
    flag: String,
    always_show: bool,
    remove_flag_check: bool,
}

#[derive(Clone, Debug, Default)]
struct DirectMap16RemapForm {
    script: String,
}

#[derive(Clone, Copy, Debug)]
struct BackgroundMap16BankForm {
    bank: u8,
}

#[derive(Clone, Debug, Default)]
struct BackgroundTileRemapForm {
    script: String,
    global_offset: i32,
}

#[derive(Clone, Debug, Default)]
struct SpriteForm {
    header: u8,
    sprite_memory: u8,
    sprite_buoyancy_1: bool,
    sprite_buoyancy_2: bool,
    encoded: String,
    y_low: u8,
    extra_bits: u8,
    screen: u8,
    x: u8,
    sprite_number: u8,
    semantic_record: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum EntityPasteTarget {
    Object,
    Layer2Object,
    Sprite,
    DirectMap16Rectangle {
        key: EditorKey,
        controller_revision: u64,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CanvasPlacementMode {
    Object,
    Sprite,
    Layer2Object,
    Layer2Tile,
}

const fn placement_mode_visible(
    mode: CanvasPlacementMode,
    visibility: crate::application::LevelViewVisibility,
) -> bool {
    match mode {
        CanvasPlacementMode::Object => visibility.layer1,
        CanvasPlacementMode::Sprite => visibility.sprites,
        CanvasPlacementMode::Layer2Object | CanvasPlacementMode::Layer2Tile => visibility.layer2,
    }
}

const fn placement_press_accepted(
    primary_pressed: bool,
    mode: Option<CanvasPlacementMode>,
    visibility: crate::application::LevelViewVisibility,
) -> bool {
    primary_pressed
        && match mode {
            Some(mode) => placement_mode_visible(mode, visibility),
            None => false,
        }
}

impl SpriteForm {
    fn from_token(header: u8, token: Option<&SpriteToken>) -> Self {
        let semantic_header = lm_level::NativeSpriteHeader::from_raw(header);
        let encoded = match token {
            Some(SpriteToken::Record(record)) => record
                .encoded
                .iter()
                .map(|byte| format!("{byte:02X}"))
                .collect::<Vec<_>>()
                .join(" "),
            Some(SpriteToken::Screen(value)) => format!("yhigh {value:02X}"),
            Some(SpriteToken::Control(value)) => format!("control {value:02X}"),
            None => String::new(),
        };
        let fields = token
            .and_then(|token| match token {
                SpriteToken::Record(record) => record.native_fields().ok(),
                SpriteToken::Screen(_) | SpriteToken::Control(_) => None,
            })
            .unwrap_or(NativeSpriteRecordFields {
                y_low: 0,
                extra_bits: 0,
                screen: 0,
                x: 0,
                sprite_number: 0,
            });
        Self {
            header,
            sprite_memory: semantic_header.memory(),
            sprite_buoyancy_1: semantic_header.buoyancy_1(),
            sprite_buoyancy_2: semantic_header.buoyancy_2(),
            encoded,
            y_low: fields.y_low,
            extra_bits: fields.extra_bits,
            screen: fields.screen,
            x: fields.x,
            sprite_number: fields.sprite_number,
            semantic_record: token.is_some_and(|token| matches!(token, SpriteToken::Record(_))),
        }
    }

    fn semantic_header(&self) -> Result<u8, String> {
        lm_level::NativeSpriteHeader::from_raw(self.header)
            .with_properties(
                self.sprite_memory,
                self.sprite_buoyancy_1,
                self.sprite_buoyancy_2,
            )
            .map(lm_level::NativeSpriteHeader::raw)
            .map_err(|error| error.to_string())
    }

    fn semantic_edit(
        &self,
        index: usize,
        token: Option<&SpriteToken>,
        _lengths: &SpriteLengthTable,
    ) -> Result<NativeLevelEdit, String> {
        let Some(SpriteToken::Record(_)) = token else {
            return Err("select a sprite record before applying semantic fields".into());
        };
        Ok(NativeLevelEdit::SetSpriteFields {
            index,
            fields: NativeSpriteRecordFields {
                y_low: self.y_low,
                extra_bits: self.extra_bits,
                screen: self.screen,
                x: self.x,
                sprite_number: self.sprite_number,
            },
        })
    }
}

impl ObjectForm {
    fn from_record(record: &ObjectRecord) -> Self {
        let coordinates = record.coordinate_nibbles();
        Self {
            encoded: crate::level_editor_forms::format_bytes(record.encoded()),
            command_id: record.command_id(),
            parameter: record.parameter(),
            first_coordinate: coordinates.first,
            second_coordinate: coordinates.second,
            advances_screen: record.advances_screen(),
            screen_jump: record
                .screen_jump()
                .map(|jump| (jump.encoding, jump.packed_target)),
            screen_exit: record
                .screen_exit()
                .map(|exit| (exit.screen, exit.destination_and_flags)),
            extended_command27_size: record.extended_command27_tile_size(),
        }
    }

    fn ordinary_record(&self) -> Result<ObjectRecord, String> {
        if self.command_id > 0x3f || self.first_coordinate > 0x0f || self.second_coordinate > 0x0f {
            return Err("object command or coordinate is out of range".into());
        }
        let first = self.first_coordinate
            | ((self.command_id & 0x30) << 1)
            | if self.advances_screen { 0x80 } else { 0 };
        let second = self.second_coordinate | ((self.command_id & 0x0f) << 4);
        ObjectRecord::new(vec![first, second, self.parameter]).map_err(|error| error.to_string())
    }

    fn raw_record(&self) -> Result<ObjectRecord, String> {
        let record = crate::level_editor_forms::parse_object(&self.encoded)?;
        let expected = lm_level::encoded_record_length(record.encoded())
            .ok_or_else(|| "raw object record has an incomplete native header".to_owned())?;
        if expected != record.encoded().len() {
            return Err(format!(
                "raw object record has {} bytes, but its native command encoding requires {expected}",
                record.encoded().len()
            ));
        }
        Ok(record)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CanvasEntitySelection {
    Layer1Object,
    Layer2Object,
    Sprite,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum BossBattleKind {
    KoopaKid {
        identity: u8,
        rotating_platform: bool,
    },
    Reznor,
    Bowser,
}

const WENDY_LEMMY_RUNTIME_FIGURES: [(f32, f32); 3] = [(3.5, 7.25), (7.5, 7.25), (11.5, 7.25)];
const REZNOR_RUNTIME_FIGURES: [(f32, f32); 4] = [(8.0, 3.5), (11.5, 7.0), (8.0, 10.5), (4.5, 7.0)];
#[cfg(test)]
const BOWSER_RUNTIME_HELPER_IDS: [u8; 8] = [0xa1, 0xa2, 0xa2, 0x33, 0x33, 0x33, 0x33, 0x7c];

#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum CustomCollectionSelection {
    Objects(Vec<lm_level::ObjectRecord>),
    Sprites(Vec<lm_level::SpriteRecord>, lm_level::SpriteLengthTable),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CanvasEntityShortcut {
    SelectScreen,
    SelectAll,
    Insert,
    Duplicate,
    DuplicateNextScreen,
    Remove,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ZOrderTraversal {
    Forward,
    Backward,
    Front,
    Back,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct CanvasObjectGroupDrag {
    domain: CanvasEntitySelection,
    origin_major: i32,
    origin_minor: i32,
    secondary: bool,
}

#[derive(Clone, Copy, Debug)]
struct LevelCanvasGeometry {
    rect: egui::Rect,
    cell: f32,
    major_tiles: u16,
    minor_tiles: u16,
    vertical: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct LevelMouseGestureStart {
    position: egui::Pos2,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum LevelMouseGestureAction {
    HistoryBack,
    HistoryForward,
    PreviousLevel,
    NextLevel,
    FollowExit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PendingScreenExitFollowSave {
    destination: u16,
    final_revision: u64,
    intermediate_revision: Option<u64>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct PendingEditorTransitionSave {
    command: Command,
    final_revision: u64,
    intermediate_revision: Option<u64>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct InvalidExitScanResult {
    screens: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct InvalidExitSaveWarning {
    screens: Vec<u8>,
    command: Command,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct SpriteCountSaveWarning {
    count: usize,
    limit: usize,
    command: Command,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ObjectPlacementSaveWarning {
    bounds_flags: u8,
    command: Command,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct VerticalFireballSaveWarning {
    command: Command,
}

#[derive(Default)]
pub(crate) struct VanillaLevelEditor {
    key: Option<EditorKey>,
    controller: Option<LevelController>,
    raw_layer1_pc_address: Option<usize>,
    pending_expansion_commit: Option<LevelController>,
    entrance_controller: Option<VanillaEntranceController>,
    secondary_exits: Option<SecondaryExitTable>,
    secondary_exit_references: Option<Vec<bool>>,
    secondary_exits_revision: Option<u64>,
    secondary_exits_error: Option<String>,
    entrance_form: VanillaMainEntrance,
    midway_form: Option<SeparateMidwayEntrance>,
    midway_install_form: SeparateMidwayEntrance,
    entrance_overlay_visibility: EntranceOverlayVisibility,
    form: HeaderForm,
    selected_object: usize,
    selected_object_group: Vec<usize>,
    object_form: ObjectForm,
    dragging_object: Option<usize>,
    dragging_layer2_object: Option<usize>,
    resizing_object: Option<usize>,
    resizing_layer2_object: Option<usize>,
    object_catalog_filter: String,
    extended_object_catalog_filter: String,
    custom_object_catalog_filter: String,
    object_catalog_preview_icons: Option<bool>,
    object_catalog_compatible_only: Option<bool>,
    object_catalog_vertical_layout: Option<bool>,
    object_catalog_preview_area: Option<bool>,
    object_catalog_preview_zoom: Option<u16>,
    object_catalog_preview_selector: Option<lm_level::OscObjectSelector>,
    object_placement_template: Option<ObjectRecord>,
    selected_sprite: usize,
    selected_sprite_group: Vec<usize>,
    sprite_form: SpriteForm,
    dragging_sprite: Option<usize>,
    dragging_main_entrance: bool,
    secondary_duplicate_drag: bool,
    mouse_gestures: Option<bool>,
    convert_berry_gfx_tile: Option<bool>,
    mouse_gesture_start: Option<LevelMouseGestureStart>,
    pending_canvas_command: Option<Command>,
    pending_mouse_gesture_command: Option<Command>,
    auto_confirm_editor_transition_save: bool,
    object_group_drag: Option<CanvasObjectGroupDrag>,
    sprite_catalog_filter: String,
    custom_sprite_catalog_filter: String,
    sprite_catalog_preview_icons: Option<bool>,
    sprite_catalog_compatible_only: Option<bool>,
    sprite_catalog_vertical_layout: Option<bool>,
    sprite_catalog_preview_area: Option<bool>,
    sprite_catalog_preview_zoom: Option<u16>,
    sprite_catalog_preview_selector: Option<lm_level::SscSpriteSelector>,
    canvas_zoom_percent: Option<u16>,
    canvas_previous_zoom_percent: Option<u16>,
    zoom_filter: Option<bool>,
    zoom_popup_open: bool,
    conditional_direct_map16_form: Option<ConditionalDirectMap16Form>,
    direct_map16_remap_form: Option<DirectMap16RemapForm>,
    background_map16_bank_form: Option<BackgroundMap16BankForm>,
    background_tile_remap_form: Option<BackgroundTileRemapForm>,
    properties_window_open: bool,
    manual_edit_dialog_open: bool,
    animation_playing: Option<bool>,
    animation_last_wall_seconds: f64,
    animation_time_offset_seconds: f64,
    animation_frozen_seconds: f64,
    application_active: Option<bool>,
    pause_animation_when_inactive: Option<bool>,
    animation_effectively_playing: Option<bool>,
    switch_view_state: lm_render::LunarMagicSwitchViewState,
    conditional_view_state: lm_render::LunarMagicConditionalViewState,
    exanimation_trigger_view_state: ExAnimationTriggerViewState,
    blue_pow_active: bool,
    silver_pow_active: bool,
    two_bpp_view_mode: u8,
    layer3_16x16_view_mode: u8,
    gfx_display_override: crate::vanilla_map16_preview::GfxDisplayOverride,
    display_mario_regions: bool,
    background_512_height: bool,
    translucent_overlays: bool,
    tools_panel_visible: Option<bool>,
    tool_panel_width: Option<f32>,
    tool_panel_generations: [u64; 4],
    requested_tool_panel: Option<LevelToolPanel>,
    screen_exit_table_form: Option<[Option<u16>; 32]>,
    screen_exit_table_selected: Option<u8>,
    canvas_geometry: Option<LevelCanvasGeometry>,
    last_canvas_native_position: Option<(i32, i32)>,
    screen_exit_follow_prompt: Option<u16>,
    screen_exit_follow_after_save: Option<PendingScreenExitFollowSave>,
    editor_transition_prompt: Option<Command>,
    editor_transition_after_save: Option<PendingEditorTransitionSave>,
    authorized_editor_transition: Option<Command>,
    invalid_exit_scan_result: Option<InvalidExitScanResult>,
    invalid_exit_save_warning: Option<InvalidExitSaveWarning>,
    sprite_count_save_warning: Option<SpriteCountSaveWarning>,
    object_placement_save_warning: Option<ObjectPlacementSaveWarning>,
    vertical_fireball_save_warning: Option<VerticalFireballSaveWarning>,
    fatal_error_corrections: usize,
    game_preview: Option<bool>,
    snes_viewport: Option<bool>,
    draw_selection_over_live: Option<bool>,
    preview_camera_major_offset: i16,
    preview_camera_minor_offset: i16,
    preview_camera_pan_remainder: egui::Vec2,
    preview_camera_primary_pan_active: bool,
    initial_vertical_scroll_tiles: Option<u16>,
    initial_horizontal_scroll_tiles: Option<u16>,
    canvas_navigation_screen: u16,
    open_levels_at_main_entrance: Option<bool>,
    placement_mode: Option<CanvasPlacementMode>,
    canvas_pan_mode: bool,
    canvas_entity_selection: Option<CanvasEntitySelection>,
    auto_deselect_on_editor_select: bool,
    show_add_editor_ids: Option<bool>,
    background_cursor_highlight: Option<bool>,
    scan_exits_on_save: Option<bool>,
    count_sprites_on_save: Option<bool>,
    check_object_placement_on_save: Option<bool>,
    correct_fatal_errors: Option<bool>,
    warn_vertical_fireball_buoyancy: Option<bool>,
    auto_set_screens: Option<bool>,
    allow_fragmentation: Option<bool>,
    deferred_rom_option_save: bool,
    paste_target: Option<EntityPasteTarget>,
    pending_layer2_mode_reset: Option<HeaderForm>,
    error: Option<String>,
    #[allow(clippy::type_complexity)]
    map16_key: Option<(
        u64,
        u16,
        u8,
        u8,
        u8,
        bool,
        bool,
        bool,
        bool,
        lm_render::LunarMagicConditionalViewState,
        (u8, u8, crate::vanilla_map16_preview::GfxDisplayOverride),
    )>,
    map16_texture: Option<egui::TextureHandle>,
    outline_texture: Option<egui::TextureHandle>,
    layer2_map16_texture: Option<egui::TextureHandle>,
    background_map16_texture: Option<egui::TextureHandle>,
    animated_map16_textures: Vec<egui::TextureHandle>,
    block_contents_textures: Vec<egui::TextureHandle>,
    animated_layer2_map16_textures: Vec<egui::TextureHandle>,
    animated_background_map16_textures: Vec<egui::TextureHandle>,
    animated_background_plane_textures: Vec<egui::TextureHandle>,
    shared_vanilla_background: bool,
    sprite_texture: Option<egui::TextureHandle>,
    boss_sprite_texture: Option<egui::TextureHandle>,
    boss_room_texture: Option<egui::TextureHandle>,
    boss_room_canvas_texture: Option<egui::TextureHandle>,
    iggy_larry_platform_texture: Option<egui::TextureHandle>,
    mode7_boss_texture: Option<egui::TextureHandle>,
    mode7_boss_textures: Vec<egui::TextureHandle>,
    animated_sprite_textures: Vec<egui::TextureHandle>,
    entrance_texture: Option<egui::TextureHandle>,
    sprite_tiles: Vec<lm_graphics::IndexedTile>,
    foreground_tiles: Vec<lm_graphics::IndexedTile>,
    layer3_tiles: Vec<lm_graphics::IndexedTile>,
    layer3_low_texture: Option<egui::TextureHandle>,
    layer3_high_texture: Option<egui::TextureHandle>,
    layer3_position: Option<(i16, i16)>,
    layer3_editor_row_offset: Option<i16>,
    layer3_between_background_and_foreground: bool,
    sprite_palette: Option<lm_graphics::Palette>,
    canvas_backdrop: Option<lm_graphics::Bgr555>,
    foreground_texture: Option<egui::TextureHandle>,
    map16_summary: Option<Map16Summary>,
    map16_error: Option<String>,
    standard_object_map: Option<lm_profile::SmwUsV1StandardObjectDefinitionMap>,
    selected_layer2_tile: usize,
    layer2_word: u16,
    selected_layer2_object: usize,
    selected_layer2_object_group: Vec<usize>,
    layer2_object_form: ObjectForm,
    layer2_object_placement_template: Option<ObjectRecord>,
    external_asset_revision: u64,
    external_sprite_textures:
        HashMap<lm_render::RemappedCustomSpritePreviewTile, egui::TextureHandle>,
    layer1_z_order_bounds: HashMap<usize, egui::Rect>,
    layer2_z_order_bounds: HashMap<usize, egui::Rect>,
    sprite_z_order_bounds: HashMap<usize, egui::Rect>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ExAnimationTriggerViewState {
    custom: [bool; 16],
    one_shot: [bool; 32],
    manual_frames: [u8; 16],
    selected_custom: u8,
    selected_one_shot: u8,
    selected_manual: u8,
}

impl ExAnimationTriggerViewState {
    fn select_custom(&mut self, delta: i8) {
        self.selected_custom = wrapping_index(self.selected_custom, delta, 16);
    }

    fn select_one_shot(&mut self, delta: i8) {
        self.selected_one_shot = wrapping_index(self.selected_one_shot, delta, 32);
    }

    fn select_manual(&mut self, delta: i8) {
        self.selected_manual = wrapping_index(self.selected_manual, delta, 16);
    }
}

fn wrapping_index(value: u8, delta: i8, modulus: u8) -> u8 {
    (i16::from(value) + i16::from(delta)).rem_euclid(i16::from(modulus)) as u8
}

impl VanillaLevelEditor {
    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_configure_view(
        &mut self,
        game_preview: bool,
        show_tools: bool,
        camera_major_offset: i16,
    ) {
        self.game_preview = Some(game_preview);
        self.tools_panel_visible = Some(show_tools);
        self.preview_camera_major_offset = camera_major_offset;
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_level_palette_indices(&self) -> (usize, usize, usize) {
        let Some(controller) = self.controller.as_ref() else {
            return (0, 0x08, 0x78);
        };
        let header = controller.level().layer1.header;
        let bg_color = usize::from(header.background_color());
        let bg_pal = 0x08 + usize::from(header.background_palette()) * 12;
        let fg_pal = 0x78 + usize::from(header.foreground_palette()) * 12;
        (bg_color, bg_pal, fg_pal)
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_insert_object_at(
        &mut self,
        command_id: u8,
        parameter: u8,
        screen: u16,
        x: u8,
        y: u8,
    ) -> Option<usize> {
        let controller = self.controller.as_mut()?;
        let before = controller.level().layer1.objects.records.clone();
        let low_y = y & 0x0f;
        let high_y = y >= 0x10;
        let coords = ObjectCoordinateNibbles {
            first: low_y,
            second: x & 0x0f,
        };
        let byte0 = ((command_id & 0x30) << 1) | low_y;
        let byte1 = ((command_id & 0x0f) << 4) | (x & 0x0f);
        let record = ObjectRecord::new(vec![byte0, byte1, parameter]).ok()?;
        controller
            .apply_edits(&[NativeLevelEdit::Objects(vec![
                ObjectEdit::InsertOrdinaryAtPosition {
                    record,
                    screen,
                    coordinates: coords,
                    perpendicular_high: high_y,
                },
            ])])
            .ok()?;
        let after = &controller.level().layer1.objects.records;
        // Find exact index where the new record was inserted in screen-sorted order.
        let inserted = before
            .iter()
            .zip(after.iter())
            .position(|(a, b)| a != b)
            .unwrap_or_else(|| after.len().saturating_sub(1));
        self.selected_object = inserted;
        self.selected_object_group = vec![inserted];
        self.invalidate_graphics_preview();
        Some(inserted)
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_resize_object(&mut self, index: usize, parameter: u8) {
        if let Some(controller) = self.controller.as_mut()
            && controller
                .apply_edits(&[NativeLevelEdit::Objects(vec![ObjectEdit::SetParameter {
                    index,
                    parameter,
                }])])
                .is_ok()
        {
            self.selected_object = index;
            self.selected_object_group = vec![index];
            self.invalidate_graphics_preview();
        }
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_move_object(&mut self, index: usize, screen: u16, x: u8, y: u8) {
        if let Some(controller) = self.controller.as_mut() {
            let coords = ObjectCoordinateNibbles {
                first: y & 0x0f,
                second: x & 0x0f,
            };
            if controller
                .apply_edits(&[NativeLevelEdit::Objects(vec![
                    ObjectEdit::RelocateOrdinaryPosition {
                        index,
                        screen,
                        coordinates: coords,
                        perpendicular_high: y >= 0x10,
                    },
                ])])
                .is_ok()
            {
                self.selected_object = index;
                self.selected_object_group = vec![index];
                self.invalidate_graphics_preview();
            }
        }
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_insert_sprite(
        &mut self,
        sprite_number: u8,
        screen: u8,
        x: u8,
        y: u8,
    ) -> Option<usize> {
        let controller = self.controller.as_mut()?;
        let lengths = SpriteLengthTable::standard();
        let mut record = lm_level::SpriteRecord {
            encoded: vec![0, 0, sprite_number],
        };
        record
            .set_native_fields(
                NativeSpriteRecordFields {
                    sprite_number,
                    screen,
                    x: x & 0x0f,
                    y_low: y & 0x1f,
                    extra_bits: 0,
                },
                &lengths,
            )
            .ok()?;
        let index = controller.level().sprites.tokens.len();
        controller
            .apply_edits(&[NativeLevelEdit::InsertSprite {
                index,
                token: SpriteToken::Record(record),
            }])
            .ok()?;
        self.selected_sprite = index;
        self.selected_sprite_group = vec![index];
        self.invalidate_graphics_preview();
        Some(index)
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_move_sprite(
        &mut self,
        index: usize,
        sprite_number: u8,
        screen: u8,
        x: u8,
        y: u8,
    ) {
        if let Some(controller) = self.controller.as_mut() {
            let lengths = SpriteLengthTable::standard();
            let mut record = lm_level::SpriteRecord {
                encoded: vec![0, 0, sprite_number],
            };
            if record
                .set_native_fields(
                    NativeSpriteRecordFields {
                        sprite_number,
                        screen,
                        x: x & 0x0f,
                        y_low: y & 0x1f,
                        extra_bits: 0,
                    },
                    &lengths,
                )
                .is_ok()
                && controller
                    .apply_edits(&[NativeLevelEdit::ReplaceSprite {
                        index,
                        token: SpriteToken::Record(record),
                    }])
                    .is_ok()
            {
                self.selected_sprite = index;
                self.selected_sprite_group = vec![index];
                self.invalidate_graphics_preview();
            }
        }
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_undo(&mut self) {
        if let Some(controller) = self.controller.as_mut()
            && controller.undo()
        {
            self.invalidate_graphics_preview();
        }
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_redo(&mut self) {
        if let Some(controller) = self.controller.as_mut()
            && controller.redo()
        {
            self.invalidate_graphics_preview();
        }
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_expand_rom_command(&self, app: &AppState) -> Option<Command> {
        let snapshot = app.controller_snapshot().ok()?;
        let img = RomImage::from_bytes(snapshot.rom_bytes).ok()?;
        if img.logical_len() <= 0x80_000 {
            Some(Command::ExpandRom(RomExpansionCommand {
                expected_revision: snapshot.revision,
                mapper: snapshot.identity.mapper,
                target_logical_len: 0x10_0000,
                fill: 0xff,
                checksum_field: snapshot.identity.internal_header_offset + 0x1c,
            }))
        } else {
            None
        }
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_prepare_commit(&self, app: &AppState) -> Result<Option<Command>, String> {
        let snapshot = app.controller_snapshot().map_err(|e| e.to_string())?;
        let Some(controller) = self.controller.as_ref() else {
            return Ok(None);
        };
        prepare_commit_with_auto_screen(controller, &snapshot, true).map(Some)
    }

    pub(crate) fn set_auto_deselect_on_editor_select(&mut self, enabled: bool) {
        self.auto_deselect_on_editor_select = enabled;
    }

    pub(crate) fn set_show_add_editor_ids(&mut self, enabled: bool) {
        self.show_add_editor_ids = Some(enabled);
    }

    pub(crate) fn set_background_cursor_highlight(&mut self, enabled: bool) {
        self.background_cursor_highlight = Some(enabled);
    }

    pub(crate) fn set_scan_exits_on_save(&mut self, enabled: bool) {
        self.scan_exits_on_save = Some(enabled);
    }

    pub(crate) fn set_count_sprites_on_save(&mut self, enabled: bool) {
        self.count_sprites_on_save = Some(enabled);
    }

    pub(crate) fn set_check_object_placement_on_save(&mut self, enabled: bool) {
        self.check_object_placement_on_save = Some(enabled);
        if !enabled {
            self.object_placement_save_warning = None;
        }
    }

    pub(crate) fn set_correct_fatal_errors(&mut self, enabled: bool) {
        self.correct_fatal_errors = Some(enabled);
    }

    pub(crate) fn set_warn_vertical_fireball_buoyancy(&mut self, enabled: bool) {
        self.warn_vertical_fireball_buoyancy = Some(enabled);
        if !enabled {
            self.vertical_fireball_save_warning = None;
        }
    }

    pub(crate) fn editor_selector_selected(&mut self) {
        self.prepare_editor_selector_choice();
    }

    fn prepare_editor_selector_choice(&mut self) {
        if self.auto_deselect_on_editor_select {
            self.selected_object_group.clear();
            self.selected_layer2_object_group.clear();
            self.selected_sprite_group.clear();
            self.canvas_entity_selection = None;
        }
    }

    pub(crate) fn invalidate_graphics_preview(&mut self) {
        self.map16_key = None;
    }

    /// Replaces the staged Layer 1 view from an exact logical PC address without changing the
    /// displayed level number. Other level domains remain hidden and unmodified until the next
    /// ordinary load, matching Lunar Magic's raw-address recovery workflow.
    pub(crate) fn open_layer1_from_pc_address(
        &mut self,
        app: &AppState,
        address: usize,
        custom_sprites: Option<&lm_level::SscResolvedTable>,
    ) -> Result<(), String> {
        let snapshot = app
            .controller_snapshot()
            .map_err(|error| error.to_string())?;
        let EditorMode::Level(level) = snapshot.mode else {
            return Err("opening a level address requires the level editor".into());
        };
        let sprite_lengths = sprite_lengths_from_ssc(custom_sprites)?;
        let layout = editor_level_layout(&snapshot, level)?;
        let controller = LevelController::decode_layer1_from_pc_address(
            &snapshot,
            layout,
            &sprite_lengths,
            address,
        )
        .map_err(|error| error.to_string())?;
        self.clear_z_order_bounds();
        self.key = Some(EditorKey {
            revision: snapshot.revision,
            level,
            sprite_lengths_signature: ssc_sprite_lengths_signature(custom_sprites),
        });
        self.controller = Some(controller);
        self.raw_layer1_pc_address = Some(address);
        self.entrance_controller = None;
        self.midway_form = None;
        self.secondary_exits = None;
        self.secondary_exit_references = None;
        self.shared_vanilla_background = false;
        self.selected_object = 0;
        self.selected_object_group.clear();
        self.selected_layer2_object_group.clear();
        self.selected_sprite_group.clear();
        self.canvas_entity_selection = None;
        self.map16_key = None;
        self.background_map16_texture = None;
        self.animated_background_map16_textures.clear();
        self.animated_background_plane_textures.clear();
        if let Some(controller) = self.controller.as_ref() {
            self.form = HeaderForm::from_controller(controller);
            self.object_form = controller
                .level()
                .layer1
                .objects
                .records
                .first()
                .map_or_else(ObjectForm::default, ObjectForm::from_record);
            self.object_placement_template =
                controller.level().layer1.objects.records.first().cloned();
        }
        self.error = None;
        Ok(())
    }

    pub(crate) fn foreground_texture(&self) -> Option<&egui::TextureHandle> {
        self.foreground_texture.as_ref()
    }

    pub(crate) fn sprite_texture(&self) -> Option<&egui::TextureHandle> {
        self.sprite_texture.as_ref()
    }

    pub(crate) fn handles(app: &AppState) -> bool {
        app.revision_profile().is_none()
            && app.controller_snapshot().is_ok_and(|snapshot| {
                matches!(snapshot.mode, EditorMode::Level(_)) && is_supported(&snapshot)
            })
    }

    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        app: &AppState,
        special_world_passed: bool,
        visibility: crate::application::LevelViewVisibility,
        custom_sprites: Option<&lm_level::SscResolvedTable>,
        external_assets: &lm_graphics::ExternalSpriteAssets,
        external_asset_revision: u64,
        custom_objects: Option<&lm_level::OscResolvedTable>,
        custom_dsc: Option<&lm_level::DscResolvedTable>,
        custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
        live_frame: Option<(egui::TextureId, [usize; 2], bool)>,
        toolbar_images: &MainToolbarImageSet,
        animation_rate: crate::animation_rate::AnimationRate,
    ) -> Option<Command> {
        let snapshot = app.controller_snapshot().ok()?;
        let EditorMode::Level(level) = snapshot.mode else {
            self.clear();
            return None;
        };
        if !is_supported(&snapshot) || app.revision_profile().is_some() {
            self.clear();
            return None;
        }
        let key = EditorKey {
            revision: snapshot.revision,
            level,
            sprite_lengths_signature: ssc_sprite_lengths_signature(custom_sprites),
        };
        if let Some(command) = self.take_screen_exit_follow_after_save(&snapshot) {
            return Some(command);
        }
        if let Some(command) = self.take_editor_transition_after_save(&snapshot) {
            return Some(command);
        }
        match self.take_pending_expansion_commit(&snapshot) {
            Ok(Some(command)) => {
                if let Some(pending) = &mut self.screen_exit_follow_after_save {
                    pending.intermediate_revision = None;
                }
                match self.request_exit_scan_before_save(&snapshot, custom_dsc, command) {
                    Ok(Some(command)) => return Some(command),
                    Ok(None) => {}
                    Err(error) => self.error = Some(error),
                }
            }
            Ok(None) => {}
            Err(error) => self.error = Some(error),
        }
        if self.key != Some(key) {
            self.load(&snapshot, key, custom_sprites);
        }
        self.show_invalid_exit_scan_result(ui.ctx(), app.localization());
        if let Some(command) = self.show_invalid_exit_save_warning(ui.ctx(), app.localization()) {
            match self.request_sprite_count_before_save(&snapshot, command) {
                Ok(Some(command)) => return Some(command),
                Ok(None) => {}
                Err(error) => self.error = Some(error),
            }
        }
        if let Some(command) = self.show_sprite_count_save_warning(ui.ctx(), app.localization()) {
            match self.request_object_placement_before_save(command) {
                Ok(Some(command)) => return Some(command),
                Ok(None) => {}
                Err(error) => self.error = Some(error),
            }
        }
        if let Some(command) = self.show_object_placement_save_warning(ui.ctx(), app.localization())
            && let Some(command) = self.request_vertical_fireball_before_save(command)
        {
            return Some(command);
        }
        if let Some(command) =
            self.show_vertical_fireball_save_warning(ui.ctx(), app.localization())
        {
            return Some(command);
        }
        if let Some(command) =
            self.show_screen_exit_follow_confirmation(ui.ctx(), app.localization(), &snapshot)
        {
            match self.request_exit_scan_before_save(&snapshot, custom_dsc, command) {
                Ok(Some(command)) => return Some(command),
                Ok(None) => {}
                Err(error) => self.error = Some(error),
            }
        }
        if let Some(command) = self.show_editor_transition_confirmation(
            ui.ctx(),
            app.localization(),
            &snapshot,
            custom_dsc,
        ) {
            return Some(command);
        }
        if self.external_asset_revision != external_asset_revision {
            self.external_asset_revision = external_asset_revision;
            self.external_sprite_textures.clear();
        }

        let catalog = app.localization();
        self.show_layer2_mode_reset_confirmation(ui.ctx(), catalog);

        ui.heading(
            vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelEditorTitleFormat)
                .replace("{level}", &format!("{level:03X}")),
        );
        if let Some(address) = self.raw_layer1_pc_address {
            ui.colored_label(
                egui::Color32::YELLOW,
                vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelRawLayer1NoticeFormat,
                )
                .replace("{address}", &format!("{address:X}"))
                .replace("{level}", &format!("{level:03X}")),
            );
        }
        if self.outline_texture.is_none() {
            match crate::level_outline::atlas_image() {
                Ok(image) => {
                    self.outline_texture = Some(ui.ctx().load_texture(
                        "lunar-magic-level-outline-atlas",
                        image,
                        egui::TextureOptions::NEAREST,
                    ));
                }
                Err(error) => self.error = Some(error),
            }
        }
        self.show_zoom_popup(ui.ctx(), catalog);
        self.show_conditional_direct_map16_dialog(ui.ctx(), catalog);
        self.show_direct_map16_remap_dialog(ui.ctx(), catalog);
        self.show_background_map16_bank_dialog(ui.ctx(), catalog);
        self.show_background_tile_remap_dialog(ui.ctx(), catalog);
        self.show_modeless_entity_edit_windows(ui.ctx(), catalog);
        let Some(controller) = self.controller.as_ref() else {
            ui.colored_label(
                egui::Color32::RED,
                self.error.clone().unwrap_or_else(|| {
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelLoadFailed)
                }),
            );
            return None;
        };
        ui.label(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelPristineLayout,
        ));
        if let Some(mode) = controller.normalized_reserved_level_mode() {
            ui.colored_label(
                egui::Color32::YELLOW,
                vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelReservedModeFormat)
                    .replace("{mode}", &format!("{mode:02X}")),
            );
        }
        ui.separator();
        let object_count = controller.level().layer1.objects.records.len();
        let sprite_count = if self.raw_layer1_pc_address.is_some() {
            0
        } else {
            controller.level().sprites.tokens.len()
        };
        let object_tileset = controller.level().layer1.header.object_tileset();
        let object_family = lm_profile::smw_us_v1_object_family(object_tileset);
        self.ensure_map16_assets(
            ui.ctx(),
            &snapshot,
            object_tileset,
            special_world_passed,
            custom_sprites,
        );
        ui.horizontal(|ui| {
            ui.label(
                vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelObjectFamilyFormat)
                    .replace("{family}", object_family.display_name())
                    .replace("{tileset}", &format!("{object_tileset:X}")),
            );
            let tools_visible = self.tools_panel_visible();
            if ui
                .button(if tools_visible {
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelHideTools)
                } else {
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelShowTools)
                })
                .clicked()
            {
                self.tools_panel_visible = Some(!tools_visible);
            }
        });
        let workspace_size = ui.available_size();
        let workspace_left = ui.available_rect_before_wrap().left();
        let divider_id = ui.make_persistent_id("vanilla-level-workspace-divider");
        let pointer_requested_width = ui.ctx().read_response(divider_id).and_then(|response| {
            (response.dragged() || response.drag_stopped())
                .then(|| response.interact_pointer_pos())
                .flatten()
                .map(|pointer| pointer.x - workspace_left)
        });
        let tool_width = workspace_tool_width(
            workspace_size.x,
            pointer_requested_width
                .unwrap_or(self.tool_panel_width.unwrap_or(ROM_LEVEL_TOOL_PANEL_WIDTH)),
        );
        self.tool_panel_width = Some(tool_width);
        let requested_tool_panel = self.requested_tool_panel.take();
        let visibility = if self.raw_layer1_pc_address.is_some() {
            crate::application::LevelViewVisibility {
                layer2: false,
                layer3: false,
                sprites: false,
                ..visibility
            }
        } else {
            visibility
        };
        let mut pending_command = None;
        ui.horizontal_top(|ui| {
            if self.tools_panel_visible() {
                // `allocate_ui_with_layout` permits children to enlarge its requested rectangle.
                // Reserve an exact parent slot first, then paint a clipped child into it so no
                // expanded catalog can ever alter the canvas allocation beside it.
                let (tool_rect, _) = ui.allocate_exact_size(
                    egui::vec2(tool_width, workspace_size.y),
                    egui::Sense::hover(),
                );
                let mut tool_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("vanilla-level-tool-panel-fixed")
                        .max_rect(tool_rect)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                tool_ui.set_clip_rect(tool_rect);
                tool_ui.set_width(tool_width);
                egui::ScrollArea::vertical()
                    .id_salt("vanilla-level-tool-panel")
                    .max_width(tool_width)
                    .auto_shrink([false, false])
                    .show(&mut tool_ui, |ui| {
                        self.show_staged_history(ui, catalog);
                        egui::CollapsingHeader::new(vanilla_text(
                            catalog,
                            ExtendedUiTextKey::VanillaLevelSettingsSection,
                        ))
                        .id_salt((
                            "vanilla-level-settings",
                            self.tool_panel_generations[LevelToolPanel::Settings.index()],
                        ))
                        .default_open(requested_tool_panel == Some(LevelToolPanel::Settings))
                        .show(ui, |ui| {
                            self.show_header_editor(ui, catalog, object_count, sprite_count);
                            if self.raw_layer1_pc_address.is_none() && pending_command.is_none() {
                                pending_command = self.show_entrance_editor(ui, catalog, level);
                            }
                        });
                        if self.raw_layer1_pc_address.is_none() {
                            egui::CollapsingHeader::new(vanilla_text(
                                catalog,
                                ExtendedUiTextKey::VanillaLevelScreenExitsSection,
                            ))
                            .id_salt((
                                "vanilla-screen-exit-table",
                                self.tool_panel_generations[LevelToolPanel::ScreenExits.index()],
                            ))
                            .default_open(requested_tool_panel == Some(LevelToolPanel::ScreenExits))
                            .show(ui, |ui| self.show_screen_exit_table_editor(ui, catalog));
                            self.show_layer2_editor(
                                ui,
                                catalog,
                                custom_objects,
                                custom_map16,
                                toolbar_images,
                                requested_tool_panel == Some(LevelToolPanel::Layer2),
                            );
                        }
                        egui::CollapsingHeader::new(vanilla_text(
                            catalog,
                            ExtendedUiTextKey::VanillaLevelLayer1ObjectsSection,
                        ))
                        .id_salt("vanilla-layer1-tools")
                        .default_open(true)
                        .show(ui, |ui| {
                            self.object_list(ui);
                            self.object_editor(
                                ui,
                                catalog,
                                custom_objects,
                                custom_map16,
                                toolbar_images,
                            );
                        });
                        if self.raw_layer1_pc_address.is_none() {
                            egui::CollapsingHeader::new(vanilla_text(
                                catalog,
                                ExtendedUiTextKey::VanillaLevelEnemiesSpritesSection,
                            ))
                            .id_salt((
                                "vanilla-sprite-tools",
                                self.tool_panel_generations[LevelToolPanel::Sprites.index()],
                            ))
                            .default_open(requested_tool_panel == Some(LevelToolPanel::Sprites))
                            .show(ui, |ui| {
                                self.sprite_list(ui, catalog);
                                self.sprite_editor(
                                    ui,
                                    catalog,
                                    custom_sprites,
                                    external_assets,
                                    custom_map16,
                                    toolbar_images,
                                );
                            });
                        }
                        self.show_map16_preview(ui, object_tileset);
                        if pending_command.is_none() {
                            pending_command =
                                self.show_commit_controls(ui, catalog, &snapshot, custom_dsc);
                        }
                    });
                let (divider_rect, _) = ui.allocate_exact_size(
                    egui::vec2(ROM_LEVEL_WORKSPACE_DIVIDER_WIDTH, workspace_size.y),
                    egui::Sense::hover(),
                );
                let divider_response = ui.interact(divider_rect, divider_id, egui::Sense::drag());
                let divider_color = if divider_response.dragged() || divider_response.hovered() {
                    ui.visuals().widgets.active.bg_fill
                } else {
                    ui.visuals().widgets.noninteractive.bg_stroke.color
                };
                ui.painter().rect_filled(
                    divider_rect.shrink2(egui::vec2(4.0, 0.0)),
                    2.0,
                    divider_color,
                );
                for offset in [-2.0_f32, 2.0] {
                    ui.painter().vline(
                        divider_rect.center().x + offset,
                        divider_rect.y_range().shrink(8.0),
                        egui::Stroke::new(1.0, ui.visuals().widgets.active.fg_stroke.color),
                    );
                }
                let divider_response = divider_response
                    .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
                    .on_hover_text("Drag to resize the tools and level canvas");
                let drag_finished = divider_response.drag_stopped();
                if divider_response.is_pointer_button_down_on()
                    || divider_response.dragged()
                    || drag_finished
                {
                    ui.ctx().request_repaint();
                }
                if drag_finished {
                    // The divider is laid out before its new width can affect the canvas slot.
                    // Guarantee a post-release frame (and a follow-up for ScrollArea viewport
                    // state) so the renderer fills the final allocation after mouse-up.
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(16));
                }
            }
            // As with the tools column, descendants of the canvas (notably its horizontally
            // scrollable toolbar and wrapped help text) may report a larger desired size than
            // the native window currently provides. A regular `allocate_ui_with_layout` then
            // propagates that stale minimum back through the horizontal row after a window
            // shrink, clipping the renderer and everything to its right. Reserve the exact
            // remainder measured for this frame and constrain the complete canvas hierarchy to
            // it, so every subsequent `available_size` reflects the resized window immediately.
            let canvas_slot = ui.available_size();
            let (canvas_rect, _) = ui.allocate_exact_size(canvas_slot, egui::Sense::hover());
            let mut canvas_ui = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("vanilla-level-canvas-fixed")
                    .max_rect(canvas_rect)
                    .layout(egui::Layout::top_down(egui::Align::Center)),
            );
            canvas_ui.set_clip_rect(canvas_rect);
            canvas_ui.set_min_size(canvas_rect.size());
            canvas_ui.set_max_size(canvas_rect.size());
            self.object_canvas(
                &mut canvas_ui,
                catalog,
                visibility,
                custom_sprites,
                external_assets,
                custom_objects,
                custom_map16,
                live_frame,
                toolbar_images,
                animation_rate,
            );
        });
        pending_command.or_else(|| self.pending_canvas_command.take())
    }

    /// Reports the exact built-in editor commit shape used by Lunar Magic's optimized LMSW path.
    pub(crate) fn has_sprite_only_changes(&self) -> bool {
        self.controller.as_ref().is_some_and(|controller| {
            controller.sprites_are_modified()
                && !controller.layer1_is_modified()
                && !controller.layer2_is_modified()
        })
    }

    /// Serializes the staged sprite stream exactly as LMSW receives it: the one-byte level sprite
    /// header is omitted, while legacy/expanded framing and terminators remain intact.
    pub(crate) fn lmsw_sprite_payload(&self) -> Result<Vec<u8>, String> {
        let controller = self
            .controller
            .as_ref()
            .ok_or_else(|| "the built-in level editor is not loaded".to_string())?;
        let encoded = controller
            .level()
            .sprites
            .encode_for_table(controller.sprite_lengths())
            .map_err(|error| error.to_string())?;
        encoded
            .get(1..)
            .map(<[u8]>::to_vec)
            .ok_or_else(|| "serialized sprite stream omitted its header".to_string())
    }

    fn tools_panel_visible(&self) -> bool {
        self.tools_panel_visible.unwrap_or(true)
    }

    fn game_preview(&self) -> bool {
        self.game_preview.unwrap_or_else(|| {
            std::env::var("LM_NATIVE_PREVIEW_STYLE")
                .map_or(true, |style| !style.eq_ignore_ascii_case("editor"))
        })
    }

    fn snes_viewport(&self) -> bool {
        self.snes_viewport.unwrap_or(true)
    }

    pub(crate) fn draw_selection_over_live(&self) -> bool {
        self.draw_selection_over_live.unwrap_or(true)
    }

    pub(crate) fn set_draw_selection_over_live(&mut self, enabled: bool) {
        self.draw_selection_over_live = Some(enabled);
    }

    pub(crate) fn set_deferred_rom_option_save(&mut self, enabled: bool) {
        self.deferred_rom_option_save = enabled;
    }

    pub(crate) fn set_auto_set_screens(&mut self, enabled: bool) {
        self.auto_set_screens = Some(enabled);
    }

    pub(crate) fn set_allow_fragmentation(&mut self, enabled: bool) {
        self.allow_fragmentation = Some(enabled);
    }

    pub(crate) fn set_mouse_gestures(&mut self, enabled: bool) {
        self.mouse_gestures = Some(enabled);
        if !enabled {
            self.mouse_gesture_start = None;
        }
    }

    pub(crate) fn set_convert_berry_gfx_tile(&mut self, enabled: bool) {
        if self.convert_berry_gfx_tile != Some(enabled) {
            self.convert_berry_gfx_tile = Some(enabled);
            self.key = None;
        }
    }

    pub(crate) fn take_mouse_gesture_command(&mut self, command: &Command) -> bool {
        if self.pending_mouse_gesture_command.as_ref() != Some(command) {
            return false;
        }
        self.pending_mouse_gesture_command = None;
        true
    }

    pub(crate) fn auto_confirm_pending_transition_save(&mut self) {
        self.auto_confirm_editor_transition_save = true;
    }

    pub(crate) fn request_save_prompt_transition(&mut self, command: Command) -> bool {
        if self.authorized_editor_transition.as_ref() == Some(&command) {
            self.authorized_editor_transition = None;
            return false;
        }
        if !self
            .controller
            .as_ref()
            .is_some_and(LevelController::is_modified)
        {
            return false;
        }
        self.editor_transition_prompt = Some(command);
        true
    }

    fn allow_fragmentation(&self) -> bool {
        self.allow_fragmentation.unwrap_or(true)
    }

    pub(crate) fn staged_recovery_snapshot(
        &self,
        app: &AppState,
    ) -> Result<Option<lm_app::RecoverySnapshot>, String> {
        let Some(controller) = self.controller.as_ref() else {
            return Ok(app.recovery_snapshot());
        };
        if !controller.is_modified() {
            return Ok(app.recovery_snapshot());
        }
        let snapshot = app
            .controller_snapshot()
            .map_err(|error| error.to_string())?;
        let level = u16::try_from(controller.level().number)
            .map_err(|_| "level recovery number is out of range".to_owned())?;
        let image =
            RomImage::from_bytes(snapshot.rom_bytes.clone()).map_err(|error| error.to_string())?;
        if image.logical_len() <= 0x80_000
            && (controller.layer1_is_modified() || controller.layer2_is_modified())
        {
            let mut staged_project = app
                .project()
                .ok_or("level recovery project is closed")?
                .clone();
            staged_project
                .expand_rom(
                    snapshot.identity.mapper,
                    0x10_0000,
                    0xff,
                    snapshot.identity.internal_header_offset + 0x1c,
                )
                .map_err(|error| error.to_string())?;
            let expanded_snapshot = lm_app::ControllerSnapshot {
                revision: snapshot.revision.saturating_add(1),
                mode: snapshot.mode,
                identity: staged_project
                    .identity
                    .clone()
                    .ok_or("expanded recovery project lost its identity")?,
                document_path: snapshot.document_path,
                rom_bytes: staged_project.rom.as_file_bytes().to_vec(),
            };
            let mut rebased = controller.clone();
            rebased
                .rebase_after_rom_expansion(&expanded_snapshot)
                .map_err(|error| error.to_string())?;
            let mutation = recovery_mutation_from_command(
                prepare_commit(&rebased, &expanded_snapshot)?,
                expanded_snapshot.revision,
            )?;
            staged_project
                .apply_mutation("Stage expanded level for crash recovery", &mutation)
                .map_err(|error| error.to_string())?;
            return app
                .recovery_snapshot_with_current_rom(staged_project.save_snapshot(), Some(level))
                .map_err(|error| error.to_string());
        }
        let mutation = recovery_mutation_from_command(
            prepare_commit(controller, &snapshot)?,
            snapshot.revision,
        )?;
        app.recovery_snapshot_with_mutation(&mutation, Some(level))
            .map_err(|error| error.to_string())
    }

    pub(crate) fn staged_recovery_mutation(
        &self,
        app: &AppState,
    ) -> Result<Option<(lm_project::RomMutation, u16)>, String> {
        let Some(controller) = self.controller.as_ref() else {
            return Ok(None);
        };
        if !controller.is_modified() {
            return Ok(None);
        }
        let snapshot = app
            .controller_snapshot()
            .map_err(|error| error.to_string())?;
        let level = u16::try_from(controller.level().number)
            .map_err(|_| "level recovery number is out of range".to_owned())?;
        let mutation = recovery_mutation_from_command(
            prepare_commit(controller, &snapshot)?,
            snapshot.revision,
        )?;
        Ok(Some((mutation, level)))
    }

    pub(crate) fn recovery_generation(&self, app: &AppState) -> Option<u64> {
        if let Some(controller) = self.controller.as_ref()
            && controller.is_modified()
        {
            // The application and staged-controller revisions advance independently. Mix both
            // so every accepted editor mutation schedules a fresh recovery publication even
            // though the live ROM revision has not changed yet.
            return Some(
                app.project_revision().wrapping_mul(0x9e37_79b9_7f4a_7c15)
                    ^ controller.revision().rotate_left(29),
            );
        }
        matches!(
            app.capabilities().project,
            lm_app::ProjectStatus::OpenModified
        )
        .then(|| app.project_revision())
    }

    pub(crate) fn has_staged_recovery_edits(&self) -> bool {
        self.controller
            .as_ref()
            .is_some_and(LevelController::is_modified)
    }

    pub(crate) fn initialize_draw_selection_over_live(&mut self, enabled: bool) {
        self.draw_selection_over_live.get_or_insert(enabled);
    }

    fn show_commit_controls(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        snapshot: &lm_app::ControllerSnapshot,
        custom_dsc: Option<&lm_level::DscResolvedTable>,
    ) -> Option<Command> {
        ui.separator();
        let expanded = RomImage::from_bytes(snapshot.rom_bytes.clone())
            .is_ok_and(|image| image.logical_len() > 0x80_000);
        let relocation_needed = self.controller.as_ref().is_some_and(|controller| {
            controller.layer1_is_modified() || controller.layer2_is_modified()
        });
        if !expanded && relocation_needed {
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelRelocationNeedsExpansion,
            ));
            if ui
                .button(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelExpandRomOneMib,
                ))
                .clicked()
            {
                self.pending_expansion_commit = self.controller.clone();
                return Some(Command::ExpandRom(RomExpansionCommand {
                    expected_revision: snapshot.revision,
                    mapper: snapshot.identity.mapper,
                    target_logical_len: 0x10_0000,
                    fill: 0xff,
                    checksum_field: snapshot.identity.internal_header_offset + 0x1c,
                }));
            }
        }
        let can_commit = self
            .controller
            .as_ref()
            .is_some_and(LevelController::is_modified)
            || self.deferred_rom_option_save;
        let label = if self.deferred_rom_option_save
            && !self
                .controller
                .as_ref()
                .is_some_and(LevelController::is_modified)
        {
            "Save level and apply pending ROM option"
        } else {
            "Commit level changes to ROM"
        };
        if ui
            .add_enabled(
                (expanded || !relocation_needed) && self.controller.is_some() && can_commit,
                egui::Button::new(label),
            )
            .clicked()
        {
            return match prepare_commit_with_auto_screen(
                self.controller
                    .as_ref()
                    .expect("controller presence checked above"),
                snapshot,
                self.auto_set_screens.unwrap_or(true) && self.raw_layer1_pc_address.is_none(),
            ) {
                Ok(command) => {
                    match self.request_exit_scan_before_save(snapshot, custom_dsc, command) {
                        Ok(command) => command,
                        Err(error) => {
                            self.error = Some(error);
                            None
                        }
                    }
                }
                Err(error) => {
                    self.error = Some(error);
                    None
                }
            };
        }
        None
    }

    fn show_layer2_editor(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        custom_objects: Option<&lm_level::OscResolvedTable>,
        custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
        toolbar_images: &MainToolbarImageSet,
        requested_open: bool,
    ) {
        let Some(layer2) = self
            .controller
            .as_ref()
            .and_then(LevelController::layer2)
            .cloned()
        else {
            return;
        };
        egui::CollapsingHeader::new(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelLayer2))
            .id_salt((
                "vanilla-layer2-tools",
                self.tool_panel_generations[LevelToolPanel::Layer2.index()],
            ))
            .default_open(requested_open)
            .show(ui, |ui| match &layer2 {
                lm_level::NativeLayer2Data::Tilemap(bytes) => {
                    let count = bytes.len() / 2;
                    self.selected_layer2_tile =
                        self.selected_layer2_tile.min(count.saturating_sub(1));
                    ui.label(
                        vanilla_text(
                            catalog,
                            ExtendedUiTextKey::VanillaLevelLayer2TilemapStatusFormat,
                        )
                        .replace("{index}", &self.selected_layer2_tile.to_string()),
                    );
                    if layer2_tilemap_editable(self.shared_vanilla_background) {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(vanilla_text(
                                catalog,
                                ExtendedUiTextKey::VanillaLevelMap16Word,
                            ));
                            ui.add(
                                egui::DragValue::new(&mut self.layer2_word)
                                    .hexadecimal(4, false, true),
                            );
                            if ui
                                .button(vanilla_text(
                                    catalog,
                                    ExtendedUiTextKey::VanillaLevelStageSelectedTile,
                                ))
                                .clicked()
                            {
                                let result = self
                                    .controller
                                    .as_mut()
                                    .expect("controller presence checked above")
                                    .apply_layer2_tilemap_words(&[(
                                        self.selected_layer2_tile,
                                        self.layer2_word,
                                    )]);
                                match result {
                                    Ok(()) => {
                                        self.map16_key = None;
                                        self.error = None;
                                    }
                                    Err(error) => self.error = Some(error.to_string()),
                                }
                            }
                        });
                        ui.small(vanilla_text(
                            catalog,
                            ExtendedUiTextKey::VanillaLevelLayer2PaintHelp,
                        ));
                    } else {
                        ui.small(vanilla_text(
                            catalog,
                            ExtendedUiTextKey::VanillaLevelSharedBackgroundReadOnly,
                        ));
                    }
                    self.show_layer2_tilemap_canvas(ui, catalog, bytes, toolbar_images);
                }
                lm_level::NativeLayer2Data::Objects(objects) => {
                    ui.label(
                        vanilla_text(
                            catalog,
                            ExtendedUiTextKey::VanillaLevelLayer2ObjectCountFormat,
                        )
                        .replace("{count}", &objects.objects.records.len().to_string()),
                    );
                    self.object_catalog(ui, catalog, custom_map16, true);
                    self.extended_object_catalog(ui, catalog, custom_map16, true);
                    self.custom_object_catalog(ui, catalog, custom_objects, custom_map16, true);
                    self.object_catalog_preview_area(ui, custom_objects, custom_map16, true);
                    self.show_layer2_object_editor(
                        ui,
                        catalog,
                        &objects.objects.records,
                        custom_objects,
                    );
                }
            });
    }

    fn show_layer2_tilemap_canvas(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        bytes: &[u8],
        toolbar_images: &MainToolbarImageSet,
    ) {
        let Some(texture) = self.animated_background_plane_textures.first().cloned() else {
            return;
        };
        let display_side = ui.available_width().clamp(128.0, 256.0);
        let image_size = egui::vec2(display_side, display_side);
        let viewport_size = egui::vec2(ui.available_width().max(display_side), 280.0);
        ui.label(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelBackgroundCanvas,
        ));
        egui::ScrollArea::both()
            .id_salt("vanilla-layer2-background-canvas")
            .max_height(viewport_size.y)
            .show(ui, |ui| {
                let canvas_size = tiled_surface_canvas_size(image_size, viewport_size);
                let (canvas_rect, response) =
                    ui.allocate_exact_size(canvas_size, egui::Sense::click());
                let image_rect = egui::Rect::from_min_size(canvas_rect.min, image_size);
                let painter = ui.painter_at(canvas_rect);
                painter.rect_filled(canvas_rect, 0.0, egui::Color32::BLACK);
                toolbar_images.paint_tiled_surface(
                    &painter,
                    OriginalTiledImage::BackgroundCanvas,
                    canvas_rect,
                    egui::pos2(image_rect.max.x, image_rect.min.y),
                );
                painter.image(
                    texture.id(),
                    image_rect,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
                let cell = display_side / 32.0;
                if let Some((x, y)) = layer2_canvas_coordinates(self.selected_layer2_tile) {
                    let selected = egui::Rect::from_min_size(
                        image_rect.min + egui::vec2(x as f32 * cell, y as f32 * cell),
                        egui::vec2(cell, cell),
                    );
                    painter.rect_stroke(
                        selected,
                        0.0,
                        egui::Stroke::new(1.0_f32, egui::Color32::YELLOW),
                        egui::StrokeKind::Inside,
                    );
                }
                if let Some((x, y)) = layer2_hovered_canvas_cell(
                    response.hover_pos(),
                    image_rect,
                    cell,
                    self.background_cursor_highlight.unwrap_or(true),
                    layer2_tilemap_editable(self.shared_vanilla_background),
                ) {
                    let hovered = egui::Rect::from_min_size(
                        image_rect.min + egui::vec2(x as f32 * cell, y as f32 * cell),
                        egui::vec2(cell, cell),
                    );
                    painter.rect_stroke(
                        hovered,
                        0.0,
                        egui::Stroke::new(1.0_f32, egui::Color32::WHITE),
                        egui::StrokeKind::Inside,
                    );
                }
                if response.clicked()
                    && let Some(position) = response.interact_pointer_pos()
                    && let Some(index) = layer2_tile_at_canvas_position(position, image_rect, cell)
                    && let Some(word) = bytes.get(index * 2..index * 2 + 2)
                {
                    self.selected_layer2_tile = index;
                    self.layer2_word = u16::from_le_bytes([word[0], word[1]]);
                }
            });
    }

    #[allow(
        clippy::too_many_lines,
        reason = "keeps the complete Layer 2 object list, semantic fields, and ordered actions together"
    )]
    fn show_layer2_object_editor(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        records: &[ObjectRecord],
        custom_objects: Option<&lm_level::OscResolvedTable>,
    ) {
        self.selected_layer2_object = self
            .selected_layer2_object
            .min(records.len().saturating_sub(1));
        egui::ScrollArea::vertical()
            .id_salt("vanilla-layer2-object-list")
            .max_height(180.0)
            .show(ui, |ui| {
                for (index, record) in records.iter().enumerate() {
                    let encoded = record
                        .encoded()
                        .iter()
                        .map(|byte| format!("{byte:02X}"))
                        .collect::<Vec<_>>()
                        .join(" ");
                    if ui
                        .selectable_label(
                            index == self.selected_layer2_object,
                            format!(
                                "{index:03}: command {:02X} · {encoded}",
                                record.command_id()
                            ),
                        )
                        .clicked()
                    {
                        self.selected_layer2_object = index;
                        self.layer2_object_form = ObjectForm::from_record(record);
                        self.layer2_object_placement_template = Some(record.clone());
                    }
                }
            });
        let resize_model = records
            .get(self.selected_layer2_object)
            .and_then(|record| self.active_object_resize_model(record, custom_objects));
        show_compact_object_fields(
            ui,
            catalog,
            "vanilla-layer2-object-fields",
            &mut self.layer2_object_form,
        );
        show_standard_object_resize_fields(ui, catalog, resize_model, &mut self.layer2_object_form);
        show_raw_object_record(
            ui,
            catalog,
            "vanilla-layer2-raw-object",
            &mut self.layer2_object_form,
        );
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelPlaceOnCanvas,
                ))
                .clicked()
            {
                self.placement_mode = Some(CanvasPlacementMode::Layer2Object);
                self.error = None;
            }
            if ui
                .button(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelInsertAfterSelection,
                ))
                .clicked()
            {
                self.insert_layer2_object_after_selection(records.len());
            }
            let has_selection = self.selected_layer2_object < records.len();
            if ui
                .add_enabled(
                    has_selection,
                    egui::Button::new(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelApplyFields,
                    )),
                )
                .clicked()
            {
                let edits = object_field_edits(
                    &self.layer2_object_form,
                    self.selected_layer2_object,
                    records.get(self.selected_layer2_object),
                );
                self.apply_layer2_object_result(edits);
            }
            if ui
                .add_enabled(
                    has_selection,
                    egui::Button::new(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelApplyRawRecord,
                    )),
                )
                .clicked()
            {
                let edit = self.layer2_object_form.raw_record().map(|record| {
                    vec![ObjectEdit::Replace {
                        index: self.selected_layer2_object,
                        record,
                    }]
                });
                self.apply_layer2_object_result(edit);
            }
            if ui
                .add_enabled(
                    has_selection,
                    egui::Button::new(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelRemoveObject,
                    )),
                )
                .clicked()
            {
                self.apply_layer2_object_result(Ok(vec![ObjectEdit::Remove {
                    index: self.selected_layer2_object,
                }]));
            }
            self.layer2_object_move_buttons(ui, catalog, records.len());
            if ui
                .add_enabled(
                    has_selection,
                    egui::Button::new(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelCopy)),
                )
                .clicked()
                && let Some(record) = records.get(self.selected_layer2_object)
            {
                match crate::native_clipboard::encode_level_object(record) {
                    Ok(text) => ui.ctx().copy_text(text),
                    Err(error) => self.error = Some(error),
                }
            }
            if ui
                .button(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelPasteAfterSelection,
                ))
                .clicked()
            {
                self.paste_target = Some(EntityPasteTarget::Layer2Object);
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            }
        });
        if self.paste_target == Some(EntityPasteTarget::Layer2Object)
            && let Some(text) = pasted_text(ui)
        {
            self.paste_target = None;
            self.paste_layer2_object(&text, records.len());
        }
    }

    fn apply_layer2_object_result(&mut self, edits: Result<Vec<ObjectEdit>, String>) {
        match edits {
            Ok(edits) => {
                let result = self
                    .controller
                    .as_mut()
                    .ok_or_else(|| "level controller is unavailable".to_owned())
                    .and_then(|controller| {
                        controller
                            .apply_layer2_object_edits(&edits)
                            .map_err(|error| error.to_string())
                    });
                match result {
                    Ok(()) => {
                        self.reload_layer2_object_form();
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error),
                }
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn insert_layer2_object_after_selection(&mut self, record_count: usize) {
        let insertion = object_insertion_index(self.selected_layer2_object, record_count);
        let result = self
            .layer2_object_record_for_placement()
            .and_then(|record| {
                self.controller
                    .as_mut()
                    .ok_or_else(|| "level controller is unavailable".to_owned())?
                    .apply_layer2_object_edits(&[ObjectEdit::Insert {
                        index: insertion,
                        record,
                    }])
                    .map_err(|error| error.to_string())
            });
        match result {
            Ok(()) => {
                self.selected_layer2_object = insertion;
                self.reload_layer2_object_form();
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn reload_layer2_object_form(&mut self) {
        let records = self.controller.as_ref().and_then(|controller| {
            controller.layer2().and_then(|layer2| match layer2 {
                lm_level::NativeLayer2Data::Objects(objects) => Some(&objects.objects.records),
                lm_level::NativeLayer2Data::Tilemap(_) => None,
            })
        });
        let Some(records) = records else {
            self.selected_layer2_object = 0;
            self.layer2_object_form = ObjectForm::default();
            self.layer2_object_placement_template = None;
            return;
        };
        self.selected_layer2_object = self
            .selected_layer2_object
            .min(records.len().saturating_sub(1));
        if let Some(record) = records.get(self.selected_layer2_object).cloned() {
            self.layer2_object_form = ObjectForm::from_record(&record);
            self.layer2_object_placement_template = Some(record);
        } else {
            self.layer2_object_form = ObjectForm::default();
            self.layer2_object_placement_template = None;
        }
    }

    fn show_header_editor(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        objects: usize,
        sprites: usize,
    ) {
        ui.label(
            vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelHeaderCountsFormat)
                .replace("{objects}", &objects.to_string())
                .replace("{sprites}", &sprites.to_string()),
        );
        egui::Grid::new("vanilla-level-header").show(ui, |ui| {
            header_row(
                ui,
                &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelMode),
                &mut self.form.level_mode,
                31,
            );
            header_row(
                ui,
                &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelBackgroundPalette),
                &mut self.form.background_palette,
                7,
            );
            header_row(
                ui,
                &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelLastScreen),
                &mut self.form.last_screen,
                31,
            );
            header_row(
                ui,
                &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelBackgroundColor),
                &mut self.form.background_color,
                7,
            );
            header_row(
                ui,
                &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelSpriteTileset),
                &mut self.form.sprite_tileset,
                15,
            );
            header_row(
                ui,
                &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelDefaultMusic),
                &mut self.form.default_music_selector,
                7,
            );
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelCustomMusicBypass,
            ));
            ui.checkbox(
                &mut self.form.custom_music_enabled,
                vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelEnabled),
            );
            ui.end_row();
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelCustomMusicTrack,
            ));
            ui.add_enabled(
                self.form.custom_music_enabled,
                egui::DragValue::new(&mut self.form.custom_music_track)
                    .range(0..=CustomMusicTrack::MAX)
                    .hexadecimal(2, false, true),
            );
            ui.end_row();
            header_row(
                ui,
                &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelTimeLimit),
                &mut self.form.time_limit_selector,
                3,
            );
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelCustomTimeBypass,
            ));
            ui.checkbox(
                &mut self.form.custom_time_enabled,
                vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelEnabled),
            );
            ui.end_row();
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelCustomTime,
            ));
            ui.add_enabled(
                self.form.custom_time_enabled,
                egui::DragValue::new(&mut self.form.custom_time_value)
                    .range(0..=CustomTimeSettings::MAX_VALUE)
                    .hexadecimal(3, false, true),
            );
            ui.end_row();
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelForceTimeReset,
            ));
            ui.add_enabled(
                self.form.custom_time_enabled,
                egui::Checkbox::without_text(&mut self.form.force_time_reset),
            );
            ui.end_row();
            header_row(
                ui,
                &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelForegroundPalette),
                &mut self.form.foreground_palette,
                7,
            );
            header_row(
                ui,
                &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelSpritePalette),
                &mut self.form.sprite_palette,
                7,
            );
            header_row(
                ui,
                &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelObjectTileset),
                &mut self.form.object_tileset,
                15,
            );
            header_row(
                ui,
                &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelLayer1VerticalScroll),
                &mut self.form.layer1_vertical_scroll,
                3,
            );
        });
        if let Some(error) = &self.error {
            ui.colored_label(egui::Color32::RED, error);
        }
        if self.fatal_error_corrections != 0 {
            ui.colored_label(
                egui::Color32::YELLOW,
                format!(
                    "Fatal Error Detected! Corrected {} fatal error{} in the Level Layout Data.",
                    self.fatal_error_corrections,
                    if self.fatal_error_corrections == 1 {
                        ""
                    } else {
                        "s"
                    }
                ),
            );
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelStageHeader,
                ))
                .clicked()
            {
                let controller = self
                    .controller
                    .as_ref()
                    .expect("controller presence checked above");
                let source_mode = controller.level().layer1.header.level_mode();
                let target_mode = lm_level::lunar_magic_canonical_level_mode(self.form.level_mode);
                let resets_layer2 = mode_change_resets_layer2(
                    source_mode,
                    target_mode,
                    controller.layer2().is_some(),
                );
                if resets_layer2 {
                    self.pending_layer2_mode_reset = Some(self.form);
                    return;
                }
                let result = self
                    .form
                    .edits()
                    .map_err(|error| error.to_string())
                    .and_then(|edits| {
                        self.controller
                            .as_mut()
                            .expect("controller presence checked above")
                            .apply_edits(&edits)
                            .map_err(|error| error.to_string())
                    });
                match result {
                    Ok(()) => self.error = None,
                    Err(error) => self.error = Some(error),
                }
            }
            if ui
                .button(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelResetStagedValues,
                ))
                .clicked()
            {
                self.form = HeaderForm::from_controller(
                    self.controller
                        .as_ref()
                        .expect("controller presence checked above"),
                );
                self.error = None;
            }
        });
    }

    fn show_layer2_mode_reset_confirmation(
        &mut self,
        context: &egui::Context,
        catalog: Option<&LocalizationCatalog>,
    ) {
        let Some(form) = self.pending_layer2_mode_reset else {
            return;
        };
        let source_mode = self.controller.as_ref().map_or(0, |controller| {
            controller.level().layer1.header.level_mode()
        });
        let target_mode = lm_level::lunar_magic_canonical_level_mode(form.level_mode);
        egui::Window::new(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelResetLayer2Title,
        ))
        .collapsible(false)
        .resizable(false)
        .show(context, |ui| {
            ui.label(
                vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelResetLayer2Format)
                    .replace("{source}", &format!("{source_mode:02X}"))
                    .replace("{target}", &format!("{target_mode:02X}")),
            );
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelResetLayer2Help,
            ));
            ui.horizontal(|ui| {
                if ui
                    .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelCancel))
                    .clicked()
                {
                    self.pending_layer2_mode_reset = None;
                }
                if ui
                    .button(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelResetLayer2Apply,
                    ))
                    .clicked()
                {
                    let result =
                        form.edits()
                            .map_err(|error| error.to_string())
                            .and_then(|edits| {
                                self.controller
                                    .as_mut()
                                    .ok_or_else(|| "level workspace is closed".to_owned())?
                                    .apply_edits_with_layer2_reset(&edits, true)
                                    .map_err(|error| error.to_string())
                            });
                    self.pending_layer2_mode_reset = None;
                    match result {
                        Ok(()) => {
                            self.error = None;
                            if let Some(controller) = &self.controller {
                                self.form = HeaderForm::from_controller(controller);
                            }
                            self.selected_layer2_tile = 0;
                            self.layer2_word = self
                                .controller
                                .as_ref()
                                .and_then(LevelController::layer2)
                                .and_then(|layer2| match layer2 {
                                    lm_level::NativeLayer2Data::Tilemap(bytes) => bytes
                                        .get(..2)
                                        .map(|word| u16::from_le_bytes([word[0], word[1]])),
                                    lm_level::NativeLayer2Data::Objects(_) => None,
                                })
                                .unwrap_or_default();
                            self.reload_layer2_object_form();
                        }
                        Err(error) => self.error = Some(error),
                    }
                }
            });
        });
    }

    fn show_entrance_editor(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        level: u16,
    ) -> Option<Command> {
        ui.collapsing(
            vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelMainEntrance),
            |ui| {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelEntranceExactRecord,
                ));
                egui::Grid::new("vanilla-main-entrance").show(ui, |ui| {
                    header_row(
                        ui,
                        &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelPosition),
                        &mut self.entrance_form.position,
                        u8::MAX,
                    );
                    let mut layer2_scroll_table = self.entrance_form.position >> 4;
                    ui.label(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelLayer2ScrollPreset,
                    ));
                    if ui
                        .add(egui::DragValue::new(&mut layer2_scroll_table).range(0..=15))
                        .changed()
                    {
                        self.entrance_form.position =
                            self.entrance_form.position & 0x0f | layer2_scroll_table << 4;
                    }
                    ui.end_row();
                    header_row(
                        ui,
                        &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelVerticalSettings),
                        &mut self.entrance_form.vertical_settings,
                        u8::MAX,
                    );
                    header_row(
                        ui,
                        &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelScreenMethod),
                        &mut self.entrance_form.screen_and_method,
                        u8::MAX,
                    );
                    header_row(
                        ui,
                        &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelModeScreen),
                        &mut self.entrance_form.level_mode_and_screen,
                        u8::MAX,
                    );
                });
                if let Some(midway) = &mut self.midway_form {
                    ui.separator();
                    ui.label(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelMidwayInstalled,
                    ));
                    egui::Grid::new("installed-midway-entrance").show(ui, |ui| {
                        header_row(
                            ui,
                            &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelFlags),
                            &mut midway.flags,
                            u8::MAX,
                        );
                        header_row(
                            ui,
                            &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelPosition),
                            &mut midway.position,
                            u8::MAX,
                        );
                        header_row(
                            ui,
                            &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelAdditionalFlags),
                            &mut midway.additional_flags,
                            u8::MAX,
                        );
                        header_row(
                            ui,
                            &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelHighPosition),
                            &mut midway.high_position,
                            u8::MAX,
                        );
                    });
                } else {
                    ui.label(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelMidwayNotInstalled,
                    ));
                    egui::Grid::new("new-midway-entrance").show(ui, |ui| {
                        header_row(
                            ui,
                            &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelFlags),
                            &mut self.midway_install_form.flags,
                            u8::MAX,
                        );
                        header_row(
                            ui,
                            &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelPosition),
                            &mut self.midway_install_form.position,
                            u8::MAX,
                        );
                        header_row(
                            ui,
                            &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelAdditionalFlags),
                            &mut self.midway_install_form.additional_flags,
                            u8::MAX,
                        );
                        header_row(
                            ui,
                            &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelHighPosition),
                            &mut self.midway_install_form.high_position,
                            u8::MAX,
                        );
                    });
                }
            },
        );
        let controller = self.entrance_controller.as_mut()?;
        if self.midway_form.is_none()
            && ui
                .button(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelInstallMidway,
                ))
                .clicked()
        {
            return match controller.prepare_midway_install(self.midway_install_form) {
                Ok(prepared) => Some(prepared.into_command()),
                Err(error) => {
                    self.error = Some(error.to_string());
                    None
                }
            };
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelStageEntrance,
                ))
                .clicked()
            {
                controller.set_entrance(self.entrance_form);
                if let Some(midway) = self.midway_form {
                    controller.set_midway_entrance(midway);
                }
            }
            if ui
                .button(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelResetEntrance,
                ))
                .clicked()
            {
                self.entrance_form = controller.entrance();
                self.midway_form = controller.midway_entrance();
            }
        });
        if ui
            .add_enabled(
                controller.is_modified(),
                egui::Button::new(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelCommitEntrances,
                )),
            )
            .clicked()
        {
            return match controller.prepare_commit(format!("Edit level {level:03X} entrances")) {
                Ok(prepared) => Some(prepared.into_command()),
                Err(error) => {
                    self.error = Some(error.to_string());
                    None
                }
            };
        }
        None
    }

    fn show_staged_history(&mut self, ui: &mut egui::Ui, catalog: Option<&LocalizationCatalog>) {
        let Some(controller) = self.controller.as_ref() else {
            return;
        };
        let can_undo = controller.can_undo();
        let can_redo = controller.can_redo();
        let modified = controller.is_modified();
        let mut undo = false;
        let mut redo = false;
        ui.horizontal_wrapped(|ui| {
            undo = ui
                .add_enabled(
                    can_undo,
                    egui::Button::new(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelUndoStaged,
                    )),
                )
                .clicked();
            redo = ui
                .add_enabled(
                    can_redo,
                    egui::Button::new(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelRedoStaged,
                    )),
                )
                .clicked();
            ui.label(if modified {
                vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelUncommittedStatus)
            } else {
                vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelMatchesRomStatus)
            });
        });
        if undo || redo {
            let changed = if undo {
                self.controller
                    .as_mut()
                    .expect("controller presence checked above")
                    .undo()
            } else {
                self.controller
                    .as_mut()
                    .expect("controller presence checked above")
                    .redo()
            };
            if changed {
                self.refresh_forms_after_history();
                self.error = None;
            }
        }
    }

    fn show_screen_exit_table_editor(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
    ) {
        let Some(controller) = self.controller.as_ref() else {
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelCurrentUnavailable,
            ));
            return;
        };
        let current = screen_exit_table(&controller.level().layer1.objects.records);
        let selected_screen_exit = self.screen_exit_table_selected;
        let form = self.screen_exit_table_form.get_or_insert(current);
        ui.label(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelExitTableHelp,
        ));
        egui::Grid::new("vanilla-screen-exit-table-grid")
            .num_columns(3)
            .striped(true)
            .show(ui, |ui| {
                ui.label(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelScreen));
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelPresent,
                ));
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelDestinationFlags,
                ));
                ui.end_row();
                for (screen, entry) in form.iter_mut().enumerate() {
                    let selected = selected_screen_exit == Some(screen as u8);
                    let response = ui.selectable_label(selected, format!("{screen:02X}"));
                    if selected {
                        response.scroll_to_me(Some(egui::Align::Center));
                    }
                    let mut present = entry.is_some();
                    if ui.checkbox(&mut present, "").changed() {
                        *entry = present.then_some(0);
                    }
                    if let Some(value) = entry {
                        ui.add(egui::DragValue::new(value).hexadecimal(4, false, true));
                    } else {
                        ui.label("—");
                    }
                    ui.end_row();
                }
            });
        let dirty = *form != current;
        let mut apply = false;
        let mut reset = false;
        ui.horizontal_wrapped(|ui| {
            apply = ui
                .add_enabled(
                    dirty,
                    egui::Button::new(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelApplyAllExits,
                    )),
                )
                .clicked();
            reset = ui
                .add_enabled(
                    dirty,
                    egui::Button::new(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelResetExits,
                    )),
                )
                .clicked();
        });
        if reset {
            self.screen_exit_table_form = Some(current);
        } else if apply {
            let exits = *self
                .screen_exit_table_form
                .as_ref()
                .expect("the form was initialized above");
            let result = self
                .controller
                .as_mut()
                .expect("the controller was checked above")
                .apply_edits(&[NativeLevelEdit::Objects(vec![
                    ObjectEdit::ReplaceScreenExitTable { exits },
                ])]);
            match result {
                Ok(()) => {
                    let controller = self.controller.as_ref().expect("apply retained controller");
                    self.screen_exit_table_form = Some(screen_exit_table(
                        &controller.level().layer1.objects.records,
                    ));
                    self.reload_object_form();
                    self.error = None;
                }
                Err(error) => self.error = Some(error.to_string()),
            }
        }
    }

    fn refresh_forms_after_history(&mut self) {
        self.clear_z_order_bounds();
        let Some(controller) = self.controller.as_ref() else {
            return;
        };
        self.screen_exit_table_form = Some(screen_exit_table(
            &controller.level().layer1.objects.records,
        ));
        self.form = HeaderForm::from_controller(controller);
        self.selected_object = self.selected_object.min(
            controller
                .level()
                .layer1
                .objects
                .records
                .len()
                .saturating_sub(1),
        );
        self.object_form = controller
            .level()
            .layer1
            .objects
            .records
            .get(self.selected_object)
            .map_or_else(ObjectForm::default, ObjectForm::from_record);
        self.selected_sprite = self
            .selected_sprite
            .min(controller.level().sprites.tokens.len().saturating_sub(1));
        self.sprite_form = SpriteForm::from_token(
            controller.level().sprites.header,
            controller.level().sprites.tokens.get(self.selected_sprite),
        );
        if let Some(lm_level::NativeLayer2Data::Tilemap(bytes)) = controller.layer2() {
            self.selected_layer2_tile = self
                .selected_layer2_tile
                .min((bytes.len() / 2).saturating_sub(1));
            if let Some(word) =
                bytes.get(self.selected_layer2_tile * 2..self.selected_layer2_tile * 2 + 2)
            {
                self.layer2_word = u16::from_le_bytes([word[0], word[1]]);
            }
        } else if let Some(lm_level::NativeLayer2Data::Objects(objects)) = controller.layer2() {
            self.selected_layer2_object = self
                .selected_layer2_object
                .min(objects.objects.records.len().saturating_sub(1));
            self.layer2_object_form = objects
                .objects
                .records
                .get(self.selected_layer2_object)
                .map_or_else(ObjectForm::default, ObjectForm::from_record);
            self.layer2_object_placement_template = objects
                .objects
                .records
                .get(self.selected_layer2_object)
                .cloned();
        }
        self.object_placement_template = controller
            .level()
            .layer1
            .objects
            .records
            .get(self.selected_object)
            .cloned();
        self.dragging_object = None;
        self.dragging_layer2_object = None;
        self.object_group_drag = None;
        self.selected_object_group.clear();
        self.selected_layer2_object_group.clear();
        self.selected_sprite_group.clear();
        self.resizing_object = None;
        self.resizing_layer2_object = None;
        self.external_sprite_textures.clear();
        self.dragging_sprite = None;
        self.secondary_duplicate_drag = false;
        self.mouse_gesture_start = None;
        self.pending_canvas_command = None;
        self.pending_mouse_gesture_command = None;
    }

    #[allow(
        clippy::too_many_lines,
        reason = "keeps one failure-atomic level, Layer 2, entrance, and visual-asset snapshot load together"
    )]
    fn load(
        &mut self,
        snapshot: &lm_app::ControllerSnapshot,
        key: EditorKey,
        custom_sprites: Option<&lm_level::SscResolvedTable>,
    ) {
        self.raw_layer1_pc_address = None;
        self.clear_z_order_bounds();
        self.screen_exit_table_form = None;
        self.screen_exit_table_selected = None;
        self.canvas_geometry = None;
        self.last_canvas_native_position = None;
        self.screen_exit_follow_prompt = None;
        self.invalid_exit_scan_result = None;
        self.invalid_exit_save_warning = None;
        self.sprite_count_save_warning = None;
        self.object_placement_save_warning = None;
        self.vertical_fireball_save_warning = None;
        self.pending_layer2_mode_reset = None;
        self.canvas_entity_selection = None;
        if let Err(error) = validate_builtin_graphics_layout(snapshot) {
            self.controller = None;
            self.entrance_controller = None;
            self.error = Some(error);
            self.key = Some(key);
            return;
        }
        let sprite_lengths = match sprite_lengths_from_ssc(custom_sprites) {
            Ok(lengths) => lengths,
            Err(error) => {
                self.controller = None;
                self.error = Some(error);
                self.key = Some(key);
                return;
            }
        };
        let layer2_layout = match editor_layer2_layout(snapshot, key.level) {
            Ok(layout) => layout,
            Err(error) => {
                self.controller = None;
                self.error = Some(error);
                self.key = Some(key);
                return;
            }
        };
        let level_layout = match editor_level_layout(snapshot, key.level) {
            Ok(layout) => layout,
            Err(error) => {
                self.controller = None;
                self.entrance_controller = None;
                self.error = Some(error);
                self.key = Some(key);
                return;
            }
        };
        match LevelController::decode_with_layer2(
            snapshot,
            level_layout,
            layer2_layout,
            &sprite_lengths,
        ) {
            Ok(mut controller) => {
                let mut entrance_layout = lm_profile::smw_us_v1_vanilla_entrance_layout();
                entrance_layout.mapper = snapshot.identity.mapper;
                let entrance_error = match VanillaEntranceController::decode_with_midway(
                    snapshot,
                    entrance_layout,
                    lm_profile::smw_us_v1_separate_midway_locator(),
                ) {
                    Ok(entrance) => {
                        self.entrance_controller = Some(entrance);
                        None
                    }
                    Err(error) => {
                        self.entrance_controller = None;
                        Some(error.to_string())
                    }
                };
                self.entrance_form = self.entrance_controller.as_ref().map_or_else(
                    VanillaMainEntrance::default,
                    VanillaEntranceController::entrance,
                );
                let mode =
                    lm_profile::smw_us_v1_level_mode(controller.level().layer1.header.level_mode());
                let (horizontal, vertical) = initial_level_scroll_tiles(
                    self.entrance_form,
                    mode.vertical,
                    mode.alternate_layer_layout,
                    self.open_levels_at_main_entrance.unwrap_or(true),
                );
                self.initial_horizontal_scroll_tiles = horizontal;
                self.initial_vertical_scroll_tiles = visual_smoke_editor_scroll_row().or(vertical);
                self.preview_camera_major_offset = visual_smoke_camera_offset("MAJOR");
                self.preview_camera_minor_offset = visual_smoke_camera_offset("MINOR");
                self.midway_form = self
                    .entrance_controller
                    .as_ref()
                    .and_then(VanillaEntranceController::midway_entrance);
                self.midway_install_form = SeparateMidwayEntrance::default();
                let editor_project = RomImage::from_bytes(snapshot.rom_bytes.clone())
                    .map(Project::new)
                    .map_err(|error| error.to_string());
                if self.secondary_exits_revision != Some(snapshot.revision) {
                    match editor_project.as_ref() {
                        Ok(project) => match project.load_secondary_exit_table_detected(
                            lm_profile::smw_us_v1_secondary_exit_locator(),
                        ) {
                            Ok(loaded) => {
                                self.secondary_exits = Some(loaded.table);
                                match referenced_secondary_exit_slots(project) {
                                    Ok(references) => {
                                        self.secondary_exit_references = Some(references);
                                        self.secondary_exits_error = None;
                                    }
                                    Err(error) => {
                                        self.secondary_exit_references = None;
                                        self.secondary_exits_error = Some(error);
                                    }
                                }
                            }
                            Err(error) => {
                                self.secondary_exits = None;
                                self.secondary_exit_references = None;
                                self.secondary_exits_error = Some(error.to_string());
                            }
                        },
                        Err(error) => {
                            self.secondary_exits = None;
                            self.secondary_exit_references = None;
                            self.secondary_exits_error = Some(error.clone());
                        }
                    }
                    self.secondary_exits_revision = Some(snapshot.revision);
                }
                let secondary_exit_error = self.secondary_exits_error.clone();
                self.standard_object_map = editor_project.as_ref().ok().and_then(|project| {
                    lm_profile::load_smw_us_v1_standard_object_definition_map(&project.rom).ok()
                });
                self.fatal_error_corrections = 0;
                let mut correction_error = None;
                if self.correct_fatal_errors.unwrap_or(true)
                    && let Some(map) = self.standard_object_map.as_ref()
                {
                    match fatal_object_correction_edits(&controller, map) {
                        Ok(edits) if !edits.is_empty() => {
                            let correction_count = edits.len();
                            match controller.apply_edits(&[NativeLevelEdit::Objects(edits)]) {
                                Ok(()) => {
                                    self.fatal_error_corrections = correction_count;
                                }
                                Err(error) => correction_error = Some(error.to_string()),
                            }
                        }
                        Ok(_) => {}
                        Err(error) => correction_error = Some(error),
                    }
                }
                self.shared_vanilla_background = editor_project
                    .as_ref()
                    .ok()
                    .and_then(|project| {
                        lm_profile::smw_us_v1_level_uses_shared_background(
                            &project.rom,
                            controller.level().number,
                        )
                        .ok()
                    })
                    .unwrap_or(false);
                self.selected_layer2_tile = 0;
                self.selected_layer2_object = 0;
                self.layer2_word = controller
                    .layer2()
                    .and_then(|layer2| match layer2 {
                        lm_level::NativeLayer2Data::Tilemap(bytes) => bytes
                            .get(..2)
                            .map(|word| u16::from_le_bytes([word[0], word[1]])),
                        lm_level::NativeLayer2Data::Objects(_) => None,
                    })
                    .unwrap_or_default();
                self.layer2_object_form = controller
                    .layer2()
                    .and_then(|layer2| match layer2 {
                        lm_level::NativeLayer2Data::Objects(objects) => {
                            objects.objects.records.first()
                        }
                        lm_level::NativeLayer2Data::Tilemap(_) => None,
                    })
                    .map_or_else(ObjectForm::default, ObjectForm::from_record);
                self.layer2_object_placement_template =
                    controller.layer2().and_then(|layer2| match layer2 {
                        lm_level::NativeLayer2Data::Objects(objects) => {
                            objects.objects.records.first().cloned()
                        }
                        lm_level::NativeLayer2Data::Tilemap(_) => None,
                    });
                self.form = HeaderForm::from_controller(&controller);
                self.selected_object = 0;
                self.object_form = controller
                    .level()
                    .layer1
                    .objects
                    .records
                    .first()
                    .map_or_else(ObjectForm::default, ObjectForm::from_record);
                self.object_placement_template =
                    controller.level().layer1.objects.records.first().cloned();
                self.selected_sprite = 0;
                self.sprite_form = SpriteForm::from_token(
                    controller.level().sprites.header,
                    controller.level().sprites.tokens.first(),
                );
                self.controller = Some(controller);
                self.error = correction_error.or(entrance_error).or(secondary_exit_error);
            }
            Err(error) => {
                self.controller = None;
                self.entrance_controller = None;
                self.secondary_exits = None;
                self.secondary_exit_references = None;
                self.secondary_exits_revision = None;
                self.secondary_exits_error = None;
                self.midway_form = None;
                self.error = Some(error.to_string());
            }
        }
        self.key = Some(key);
    }

    fn clear(&mut self) {
        self.clear_z_order_bounds();
        self.key = None;
        self.controller = None;
        self.raw_layer1_pc_address = None;
        self.pending_expansion_commit = None;
        self.screen_exit_table_form = None;
        self.screen_exit_table_selected = None;
        self.canvas_geometry = None;
        self.last_canvas_native_position = None;
        self.screen_exit_follow_prompt = None;
        self.screen_exit_follow_after_save = None;
        self.invalid_exit_scan_result = None;
        self.invalid_exit_save_warning = None;
        self.sprite_count_save_warning = None;
        self.object_placement_save_warning = None;
        self.vertical_fireball_save_warning = None;
        self.fatal_error_corrections = 0;
        self.entrance_controller = None;
        self.secondary_exits = None;
        self.secondary_exit_references = None;
        self.secondary_exits_revision = None;
        self.secondary_exits_error = None;
        self.midway_form = None;
        self.midway_install_form = SeparateMidwayEntrance::default();
        self.preview_camera_major_offset = 0;
        self.preview_camera_minor_offset = 0;
        self.preview_camera_pan_remainder = egui::Vec2::ZERO;
        self.preview_camera_primary_pan_active = false;
        self.canvas_pan_mode = false;
        self.pending_layer2_mode_reset = None;
        self.error = None;
        self.map16_key = None;
        self.map16_texture = None;
        self.layer2_map16_texture = None;
        self.background_map16_texture = None;
        self.animated_map16_textures.clear();
        self.block_contents_textures.clear();
        self.animated_layer2_map16_textures.clear();
        self.animated_background_map16_textures.clear();
        self.animated_background_plane_textures.clear();
        self.shared_vanilla_background = false;
        self.sprite_texture = None;
        self.boss_sprite_texture = None;
        self.boss_room_texture = None;
        self.boss_room_canvas_texture = None;
        self.iggy_larry_platform_texture = None;
        self.mode7_boss_texture = None;
        self.mode7_boss_textures.clear();
        self.animated_sprite_textures.clear();
        self.entrance_texture = None;
        self.sprite_tiles.clear();
        self.foreground_tiles.clear();
        self.layer3_tiles.clear();
        self.layer3_low_texture = None;
        self.layer3_high_texture = None;
        self.layer3_position = None;
        self.layer3_editor_row_offset = None;
        self.layer3_between_background_and_foreground = false;
        self.sprite_palette = None;
        self.canvas_backdrop = None;
        self.foreground_texture = None;
        self.map16_summary = None;
        self.map16_error = None;
        self.standard_object_map = None;
        self.object_placement_template = None;
        self.layer2_object_placement_template = None;
        self.paste_target = None;
        self.dragging_sprite = None;
        self.dragging_object = None;
        self.dragging_layer2_object = None;
        self.secondary_duplicate_drag = false;
        self.object_group_drag = None;
        self.selected_object_group.clear();
        self.selected_layer2_object_group.clear();
        self.selected_sprite_group.clear();
        self.resizing_object = None;
        self.resizing_layer2_object = None;
        self.canvas_entity_selection = None;
    }

    fn take_pending_expansion_commit(
        &mut self,
        snapshot: &lm_app::ControllerSnapshot,
    ) -> Result<Option<Command>, String> {
        let Some(mut staged) = self.pending_expansion_commit.take() else {
            return Ok(None);
        };
        staged
            .rebase_after_rom_expansion(snapshot)
            .map_err(|error| error.to_string())?;
        prepare_commit(&staged, snapshot).map(Some)
    }

    #[allow(clippy::too_many_lines)]
    fn show_map16_preview(&mut self, ui: &mut egui::Ui, object_tileset: u8) {
        egui::CollapsingHeader::new(format!(
            "Graphics reference (not a picker) — tileset {object_tileset:X}"
        ))
        .default_open(false)
        .show(ui, |ui| {
            ui.small(
                "Reference atlas only. Add level content with the visual Layer 1 object and Sprite catalogs above.",
            );
            let sprite_tileset = self.form.sprite_tileset;
            if let Some(summary) = self.map16_summary {
                let files = summary.foreground_files;
                let background_files = summary.background_files;
                let sprite_files = summary.sprite_files;
                let common = summary.common_tiles;
                let specific = summary.tileset_tiles;
                ui.label(format!(
                    "GFX{:02X}/GFX{:02X}/GFX{:02X}/GFX{:02X}; {common} common and {specific} tileset-specific definitions",
                    files[0], files[1], files[2], files[3]
                ));
                if background_files != files {
                    ui.label(format!(
                        "Background runtime: GFX{:02X}/GFX{:02X}/GFX{:02X}/GFX{:02X}",
                        background_files[0],
                        background_files[1],
                        background_files[2],
                        background_files[3]
                    ));
                }
                ui.label(format!(
                    "Sprite set {sprite_tileset:X}: SP1 GFX{:02X}, SP2 GFX{:02X}, SP3 GFX{:02X}, SP4 GFX{:02X}",
                    sprite_files[0], sprite_files[1], sprite_files[2], sprite_files[3]
                ));
            }
            if let Some(texture) = &self.map16_texture {
                egui::ScrollArea::horizontal()
                    .id_salt("vanilla-map16-preview")
                    .show(ui, |ui| {
                        ui.image(texture);
                    });
                ui.small(
                    "Decoded 4bpp pixels, level palette, and flip attributes; pink marks tiles outside the four foreground slots.",
                );
                if let Some(sprite_texture) = &self.sprite_texture {
                    ui.image(sprite_texture);
                    ui.small(
                        "Recovered SP1–SP4 graphics assignments, decoded with sprite palette row 8 and used by standard/custom sprite previews below.",
                    );
                }
            } else if let Some(error) = &self.map16_error {
                ui.colored_label(egui::Color32::RED, error);
            }
        });
    }

    #[allow(clippy::too_many_lines)]
    fn ensure_map16_assets(
        &mut self,
        context: &egui::Context,
        snapshot: &lm_app::ControllerSnapshot,
        object_tileset: u8,
        special_world_passed: bool,
        custom_sprites: Option<&lm_level::SscResolvedTable>,
    ) {
        let sprite_tileset = self.form.sprite_tileset;
        let level = self.controller.as_ref().map_or(0, |controller| {
            u16::try_from(controller.level().number).unwrap_or(0)
        });
        let game_runtime = self.game_preview();
        let background_bank = self
            .controller
            .as_ref()
            .and_then(LevelController::layer2_descriptor)
            .map_or(0, lm_level::MwlLayer2Descriptor::active_bank);
        let key = (
            snapshot.revision,
            level,
            background_bank,
            object_tileset,
            sprite_tileset,
            game_runtime,
            special_world_passed,
            self.blue_pow_active,
            self.silver_pow_active,
            self.conditional_view_state,
            (
                self.two_bpp_view_mode,
                self.layer3_16x16_view_mode,
                self.gfx_display_override,
            ),
        );
        if self.map16_key == Some(key) {
            return;
        }
        // Decoding a Layer 2 background can allocate thousands of words. Keep it behind the
        // render-asset cache check so an unchanged level does no background work on ordinary UI
        // frames (pointer movement, scrolling, panel interaction, and window resizing).
        let background_tilemap = self
            .controller
            .as_ref()
            .and_then(LevelController::layer2)
            .and_then(|layer2| match layer2 {
                lm_level::NativeLayer2Data::Tilemap(bytes) => Some(
                    bytes
                        .chunks_exact(2)
                        .map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
                        .collect::<Vec<_>>(),
                ),
                lm_level::NativeLayer2Data::Objects(_) => None,
            });
        self.map16_texture = None;
        self.layer2_map16_texture = None;
        self.background_map16_texture = None;
        self.animated_map16_textures.clear();
        self.block_contents_textures.clear();
        self.animated_layer2_map16_textures.clear();
        self.animated_background_map16_textures.clear();
        self.animated_background_plane_textures.clear();
        self.sprite_texture = None;
        self.boss_sprite_texture = None;
        self.boss_room_texture = None;
        self.boss_room_canvas_texture = None;
        self.iggy_larry_platform_texture = None;
        self.mode7_boss_texture = None;
        self.mode7_boss_textures.clear();
        self.animated_sprite_textures.clear();
        self.entrance_texture = None;
        self.sprite_tiles.clear();
        self.foreground_tiles.clear();
        self.layer3_tiles.clear();
        self.layer3_low_texture = None;
        self.layer3_high_texture = None;
        self.layer3_position = None;
        self.layer3_editor_row_offset = None;
        self.layer3_between_background_and_foreground = false;
        self.sprite_palette = None;
        self.canvas_backdrop = None;
        self.external_sprite_textures.clear();
        self.foreground_texture = None;
        self.map16_summary = None;
        self.map16_error = None;
        match crate::vanilla_map16_preview::render_with_animation_view_state_background_bank_and_berry_conversion(
            snapshot.rom_bytes.clone(),
            level,
            self.controller
                .as_ref()
                .map_or_else(Default::default, |controller| {
                    controller.level().layer1.header
                }),
            game_runtime,
            special_world_passed,
            crate::vanilla_map16_preview::VanillaAnimationViewState {
                blue_pow_active: self.blue_pow_active,
                silver_pow_active: self.silver_pow_active,
                conditional: self.conditional_view_state,
                two_bpp_mode: self.two_bpp_view_mode,
                layer3_16x16_mode: self.layer3_16x16_view_mode,
                gfx_display_override: self.gfx_display_override,
            },
            background_bank,
            background_tilemap,
            self.convert_berry_gfx_tile.unwrap_or(true),
        ) {
            Ok(preview) => {
                let background_planes = (!preview.animated_background_plane_images.is_empty())
                    .then(|| preview.animated_background_plane_images.clone());
                self.map16_summary = Some(Map16Summary {
                    foreground_files: preview.graphics_files,
                    background_files: preview.background_graphics_files,
                    sprite_files: preview.sprite_graphics_files,
                    common_tiles: preview.common_tiles,
                    tileset_tiles: preview.tileset_tiles,
                });
                self.map16_texture = Some(context.load_texture(
                    format!("vanilla-map16-{object_tileset:X}-{}", snapshot.revision),
                    preview.image,
                    egui::TextureOptions::NEAREST,
                ));
                self.layer2_map16_texture = Some(context.load_texture(
                    format!(
                        "vanilla-layer2-map16-{object_tileset:X}-{}",
                        snapshot.revision
                    ),
                    preview.layer2_image,
                    egui::TextureOptions::NEAREST,
                ));
                self.background_map16_texture = Some(context.load_texture(
                    format!(
                        "vanilla-background-map16-{object_tileset:X}-{}",
                        snapshot.revision
                    ),
                    preview.background_image,
                    egui::TextureOptions::NEAREST,
                ));
                self.animated_map16_textures = load_animation_textures(
                    context,
                    &format!("vanilla-map16-{object_tileset:X}-{}", snapshot.revision),
                    preview.animated_images,
                );
                self.block_contents_textures = load_animation_textures(
                    context,
                    &format!(
                        "vanilla-block-contents-{object_tileset:X}-{}",
                        snapshot.revision
                    ),
                    preview.block_contents_images,
                );
                self.animated_layer2_map16_textures = load_animation_textures(
                    context,
                    &format!(
                        "vanilla-layer2-map16-{object_tileset:X}-{}",
                        snapshot.revision
                    ),
                    preview.animated_layer2_images,
                );
                self.animated_background_map16_textures = load_animation_textures(
                    context,
                    &format!(
                        "vanilla-background-map16-{object_tileset:X}-{}",
                        snapshot.revision
                    ),
                    preview.animated_background_images,
                );
                if let Some(images) = background_planes {
                    self.animated_background_plane_textures = load_animation_textures(
                        context,
                        &format!(
                            "vanilla-background-plane-{object_tileset:X}-{}",
                            snapshot.revision
                        ),
                        images,
                    );
                }
                self.sprite_texture = Some(context.load_texture(
                    format!(
                        "vanilla-sprite-gfx-{sprite_tileset:X}-{}",
                        snapshot.revision
                    ),
                    preview.sprite_image,
                    egui::TextureOptions::NEAREST,
                ));
                let boss_kind = self.controller.as_ref().and_then(|controller| {
                    let level = controller.level();
                    boss_battle_kind(
                        level.layer1.header.level_mode(),
                        &level.sprites.native_placements(),
                        custom_sprites,
                    )
                });
                let boss_files = boss_sprite_graphics_files(boss_kind);
                if let Some(files) = boss_files {
                    match crate::vanilla_map16_preview::render_sprite_graphics_files_atlas(
                        snapshot.rom_bytes.clone(),
                        level,
                        self.controller
                            .as_ref()
                            .map_or_else(Default::default, |controller| {
                                controller.level().layer1.header
                            }),
                        files,
                        matches!(
                            boss_kind,
                            Some(BossBattleKind::Reznor | BossBattleKind::Bowser)
                                | Some(BossBattleKind::KoopaKid { identity: 0..=2, .. })
                        ),
                    ) {
                        Ok(image) => {
                            self.boss_sprite_texture = Some(context.load_texture(
                                format!("vanilla-boss-sprite-gfx-{level:03X}-{}", snapshot.revision),
                                image,
                                egui::TextureOptions::NEAREST,
                            ));
                            match crate::vanilla_map16_preview::render_boss_room_graphics_atlas(
                                snapshot.rom_bytes.clone(),
                                level,
                                self.controller
                                    .as_ref()
                                    .map_or_else(Default::default, |controller| {
                                        controller.level().layer1.header
                                    }),
                                files,
                            ) {
                                Ok(image) => {
                                    self.boss_room_texture = Some(context.load_texture(
                                        format!(
                                            "vanilla-boss-room-gfx-{level:03X}-{}",
                                            snapshot.revision
                                        ),
                                        image,
                                        egui::TextureOptions::NEAREST,
                                    ));
                                }
                                Err(error) => self.map16_error = Some(error),
                            }
                        }
                        Err(error) => self.map16_error = Some(error),
                    }
                }
                if matches!(
                    boss_kind,
                    Some(BossBattleKind::KoopaKid { identity: 3 | 4, .. })
                ) {
                    match crate::vanilla_map16_preview::render_iggy_larry_platform_cell(
                        snapshot.rom_bytes.clone(),
                    ) {
                        Ok(image) => {
                            self.iggy_larry_platform_texture = Some(context.load_texture(
                                format!(
                                    "vanilla-iggy-larry-platform-{level:03X}-{}",
                                    snapshot.revision
                                ),
                                image,
                                egui::TextureOptions::NEAREST,
                            ));
                        }
                        Err(error) => self.map16_error = Some(error),
                    }
                }
                if let Some(BossBattleKind::KoopaKid { identity: 0..=2, .. }) = boss_kind {
                    match crate::vanilla_map16_preview::render_mode7_koopa_boss_frames(
                        snapshot.rom_bytes.clone(),
                        level,
                        self.controller
                            .as_ref()
                            .map_or_else(Default::default, |controller| {
                                controller.level().layer1.header
                            }),
                        match boss_kind {
                            Some(BossBattleKind::KoopaKid { identity, .. }) => identity,
                            _ => unreachable!(),
                        },
                    ) {
                        Ok(images) => {
                            self.mode7_boss_textures = load_animation_textures(
                                context,
                                &format!(
                                    "vanilla-mode7-boss-{level:03X}-{}",
                                    snapshot.revision
                                ),
                                images,
                            );
                            self.mode7_boss_texture = self.mode7_boss_textures.first().cloned();
                        }
                        Err(error) => self.map16_error = Some(error),
                    }
                } else if matches!(
                    boss_kind,
                    Some(BossBattleKind::KoopaKid { identity: 5 | 6, .. })
                ) {
                    match crate::vanilla_map16_preview::render_lemmy_wendy_room(
                        snapshot.rom_bytes.clone(),
                        level,
                    ) {
                        Ok(image) => {
                            self.boss_room_canvas_texture = Some(context.load_texture(
                                format!(
                                    "vanilla-pipe-boss-room-{level:03X}-{}",
                                    snapshot.revision
                                ),
                                image,
                                egui::TextureOptions::NEAREST,
                            ));
                        }
                        Err(error) => self.map16_error = Some(error),
                    }
                } else if matches!(boss_kind, Some(BossBattleKind::Bowser)) {
                    match crate::vanilla_map16_preview::render_mode7_bowser_frame(
                        snapshot.rom_bytes.clone(),
                    ) {
                        Ok(image) => {
                            self.mode7_boss_texture = Some(context.load_texture(
                                format!(
                                    "vanilla-mode7-bowser-{level:03X}-{}",
                                    snapshot.revision
                                ),
                                image,
                                egui::TextureOptions::NEAREST,
                            ));
                        }
                        Err(error) => self.map16_error = Some(error),
                    }
                } else if matches!(boss_kind, Some(BossBattleKind::Reznor)) {
                    match crate::vanilla_map16_preview::render_mode7_reznor_frame(
                        snapshot.rom_bytes.clone(),
                    ) {
                        Ok(image) => {
                            self.mode7_boss_texture = Some(context.load_texture(
                                format!("vanilla-mode7-reznor-{level:03X}-{}", snapshot.revision),
                                image,
                                egui::TextureOptions::NEAREST,
                            ));
                        }
                        Err(error) => self.map16_error = Some(error),
                    }
                }
                self.animated_sprite_textures = load_animation_textures(
                    context,
                    &format!(
                        "vanilla-sprite-gfx-{sprite_tileset:X}-{}",
                        snapshot.revision
                    ),
                    preview.animated_sprite_images,
                );
                self.entrance_texture = Some(context.load_texture(
                    format!("vanilla-entrance-{}", snapshot.revision),
                    preview.entrance_image,
                    egui::TextureOptions::NEAREST,
                ));
                self.foreground_texture = Some(context.load_texture(
                    format!(
                        "vanilla-foreground-gfx-{object_tileset:X}-{}",
                        snapshot.revision
                    ),
                    preview.foreground_image,
                    egui::TextureOptions::NEAREST,
                ));
                self.sprite_tiles = preview.sprite_tiles;
                self.foreground_tiles = preview.foreground_tiles;
                self.layer3_tiles = preview.layer3_tiles;
                self.layer3_low_texture = preview.layer3_low_image.map(|image| {
                    context.load_texture(
                        format!(
                            "vanilla-layer3-low-{level:03X}-{}-{}",
                            snapshot.revision, self.layer3_16x16_view_mode
                        ),
                        image,
                        egui::TextureOptions::NEAREST,
                    )
                });
                self.layer3_high_texture = preview.layer3_high_image.map(|image| {
                    context.load_texture(
                        format!(
                            "vanilla-layer3-high-{level:03X}-{}-{}",
                            snapshot.revision, self.layer3_16x16_view_mode
                        ),
                        image,
                        egui::TextureOptions::NEAREST,
                    )
                });
                self.layer3_position = preview.layer3_position;
                self.layer3_editor_row_offset = preview.layer3_editor_row_offset;
                self.layer3_between_background_and_foreground =
                    preview.layer3_between_background_and_foreground;
                self.canvas_backdrop = Some(preview.backdrop);
                self.sprite_palette = Some(preview.palette);
            }
            Err(error) => self.map16_error = Some(error),
        }
        self.map16_key = Some(key);
    }

    fn object_list(&mut self, ui: &mut egui::Ui) {
        let Some(controller) = &self.controller else {
            return;
        };
        let family =
            lm_profile::smw_us_v1_object_family(controller.level().layer1.header.object_tileset());
        let count = controller.level().layer1.objects.records.len();
        egui::CollapsingHeader::new(format!(
            "Existing objects ({count}) — {}",
            family.display_name()
        ))
        .id_salt("vanilla-existing-layer1-objects")
        .default_open(false)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .max_height(240.0)
                .show(ui, |ui| {
                    for (index, record) in
                        controller.level().layer1.objects.records.iter().enumerate()
                    {
                        let encoded = record
                            .encoded()
                            .iter()
                            .map(|byte| format!("{byte:02X}"))
                            .collect::<Vec<_>>()
                            .join(" ");
                        if ui
                            .selectable_label(
                                index == self.selected_object,
                                format!(
                                    "{index:03}: command {:02X} · {encoded}",
                                    record.command_id()
                                ),
                            )
                            .clicked()
                        {
                            self.selected_object = index;
                            self.object_form = ObjectForm::from_record(record);
                            self.object_placement_template = Some(record.clone());
                        }
                    }
                });
        });
    }

    #[allow(clippy::too_many_lines, clippy::too_many_arguments)]
    fn object_canvas(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        visibility: crate::application::LevelViewVisibility,
        custom_sprites: Option<&lm_level::SscResolvedTable>,
        external_assets: &lm_graphics::ExternalSpriteAssets,
        custom_objects: Option<&lm_level::OscResolvedTable>,
        custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
        live_frame: Option<(egui::TextureId, [usize; 2], bool)>,
        toolbar_images: &MainToolbarImageSet,
        animation_rate: crate::animation_rate::AnimationRate,
    ) {
        let CanvasModel {
            layer1_records: records,
            layer1_placements: placements,
            layer2_records,
            layer2_placements,
            layer2_tilemap,
            sprite_placements,
        } = self.canvas_model();
        let vertical = self.controller.as_ref().is_some_and(|controller| {
            lm_profile::smw_us_v1_level_mode(controller.level().layer1.header.level_mode()).vertical
        });
        let level_mode = self.controller.as_ref().map_or(0, |controller| {
            controller.level().layer1.header.level_mode()
        });
        let object_tileset = self.controller.as_ref().map_or(0, |controller| {
            controller.level().layer1.header.object_tileset()
        });
        let animation_seconds =
            animation_rate.quantize_seconds(self.animation_seconds(ui.input(|input| input.time)));
        let map16_animation_phase = map16_animation_phase(animation_seconds);
        let animation_phase = sprite_animation_phase(animation_seconds);
        ui.ctx().request_repaint_after(animation_rate.interval());
        ensure_remapped_placement_textures(
            ui.ctx(),
            &mut self.external_sprite_textures,
            custom_sprites,
            SpriteRasterAssets {
                external: external_assets,
                foreground_tiles: &self.foreground_tiles,
                layer3_tiles: &self.layer3_tiles,
                vanilla_tiles: &self.sprite_tiles,
                vanilla_palette: self.sprite_palette.as_ref(),
            },
            custom_map16,
            &sprite_placements,
        );
        if sprite_placements
            .iter()
            .any(|placement| placement.sprite_number == 0xa6)
        {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(125));
        }
        let visible_objects = layer2_placements
            .iter()
            .chain(&placements)
            .copied()
            .collect::<Vec<_>>();
        let mut major_tiles = canvas_major_tiles(&visible_objects, &sprite_placements);
        let declared_major_tiles = self.controller.as_ref().map_or(16, |controller| {
            (u16::from(controller.level().layer1.header.last_screen()) + 1).saturating_mul(16)
        });
        let mode_major_tiles =
            u16::from(lm_profile::smw_us_v1_level_mode(level_mode).editor_major_screens)
                .saturating_mul(16);
        major_tiles = major_tiles.max(declared_major_tiles).max(mode_major_tiles);
        // Resizable objects are rendered into a 32-screen cache, so a shape that reaches the
        // cache boundary can report a 512-tile extent even when the level header declares a much
        // shorter level. Keep genuinely staged placements visible, but do not turn that clipped
        // renderer extent into scrollable blank screens beyond the declared level.
        let placement_major_tiles = major_tiles;
        // A horizontal SMW screen is 16×27 tiles. Byte 0 bit $10 places objects in its lower
        // 11-tile region; parameter nibbles describe command geometry and are not canvas bounds.
        let mut minor_tiles = if vertical {
            VERTICAL_LEVEL_MINOR_TILES
        } else {
            NATIVE_LEVEL_MINOR_TILES
        };
        for (records, placements) in [
            (records.as_slice(), placements.as_slice()),
            (layer2_records.as_slice(), layer2_placements.as_slice()),
        ] {
            let resize_models = self.active_object_resize_models(records, custom_objects);
            let (extended_major, extended_minor) =
                extended_command27_canvas_extent(records, placements, &resize_models, vertical);
            major_tiles = major_tiles.max(extended_major);
            minor_tiles = minor_tiles.max(extended_minor);
            if let Some(handler_map) = self.active_standard_object_handler_map()
                && let Some((rendered_major, rendered_minor)) =
                    rendered_standard_object_canvas_extent(records, handler_map, vertical)
            {
                major_tiles = major_tiles.max(rendered_major);
                minor_tiles = minor_tiles.max(rendered_minor);
            }
        }
        let canvas_major_ceiling = if !layer2_tilemap.is_empty() {
            // The SNES background plane is 32×32 and wraps while the camera traverses the level.
            // It guarantees one screen-pair along the level's major axis, but its off-viewport
            // second half must not double the editable minor axis of an ordinary level.
            major_tiles = major_tiles.max(32);
            placement_major_tiles.max(32)
        } else {
            placement_major_tiles
        };
        major_tiles = major_tiles.min(canvas_major_ceiling);
        let game_preview = self.game_preview();
        let snes_viewport = game_preview && self.snes_viewport();
        self.show_canvas_tools(
            ui,
            catalog,
            major_tiles,
            minor_tiles,
            vertical,
            live_frame.is_some(),
        );
        if self.placement_mode.is_some() {
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelCanvasPlaceHelp,
            ));
        } else {
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelCanvasSelectHelp,
            ));
        }
        let mut toolbar_shortcut = None;
        let mut toolbar_nudge = None;
        if let Some(selection) = self.canvas_entity_selection {
            let selected_count = match selection {
                CanvasEntitySelection::Layer1Object => {
                    selected_indexes(&self.selected_object_group, self.selected_object).len()
                }
                CanvasEntitySelection::Layer2Object => selected_indexes(
                    &self.selected_layer2_object_group,
                    self.selected_layer2_object,
                )
                .len(),
                CanvasEntitySelection::Sprite => {
                    selected_indexes(&self.selected_sprite_group, self.selected_sprite).len()
                }
            };
            let description = match selection {
                CanvasEntitySelection::Layer1Object => {
                    format!("Layer 1: {selected_count} selected")
                }
                CanvasEntitySelection::Layer2Object => {
                    format!("Layer 2: {selected_count} selected")
                }
                CanvasEntitySelection::Sprite => {
                    format!("Sprites: {selected_count} selected")
                }
            };
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(egui::Color32::YELLOW, description);
                if ui
                    .button(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelSelectScreen,
                    ))
                    .clicked()
                {
                    toolbar_shortcut = Some(CanvasEntityShortcut::SelectScreen);
                }
                if ui
                    .button(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelSelectAll,
                    ))
                    .clicked()
                {
                    toolbar_shortcut = Some(CanvasEntityShortcut::SelectAll);
                }
                if ui
                    .button(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelDuplicateSelected,
                    ))
                    .clicked()
                {
                    toolbar_shortcut = Some(CanvasEntityShortcut::Duplicate);
                }
                if ui
                    .button(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelDuplicateNextScreen,
                    ))
                    .clicked()
                {
                    toolbar_shortcut = Some(CanvasEntityShortcut::DuplicateNextScreen);
                }
                if ui
                    .button(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelDeleteSelected,
                    ))
                    .clicked()
                {
                    toolbar_shortcut = Some(CanvasEntityShortcut::Remove);
                }
                ui.separator();
                for (label, delta) in [("←", (-1, 0)), ("→", (1, 0)), ("↑", (0, -1)), ("↓", (0, 1))]
                {
                    if ui.small_button(label).clicked() {
                        toolbar_nudge = Some(delta);
                    }
                }
            });
        }
        if let Some(shortcut) = toolbar_shortcut {
            self.apply_canvas_entity_shortcut(shortcut);
        }
        if let Some((x_delta, y_delta)) = toolbar_nudge {
            self.toolbar_nudge_selection(x_delta, y_delta);
        }
        let canvas_available = ui.available_size();
        let boss_battle = boss_battle_kind(level_mode, &sprite_placements, custom_sprites);
        let cell = if boss_battle.is_some() || snes_viewport {
            fitted_snes_viewport_cell(canvas_available, self.canvas_zoom_percent())
        } else {
            self.canvas_cell()
        };
        let world_size = rom_canvas_size(major_tiles, minor_tiles, vertical, cell);
        let canvas_size = if snes_viewport || boss_battle.is_some() {
            // The editing surface follows the pane itself on every native window resize. Keep
            // square SNES pixels and retain the complete 256×224 camera frame. Surplus pane
            // space reveals adjacent level content where it exists and otherwise uses the level
            // backdrop without shifting the selected camera away from the centered frame.
            canvas_available
        } else {
            tiled_surface_canvas_size(world_size, canvas_available)
        };
        let audit_scroll = visual_smoke_editor_scroll_column().is_some()
            || visual_smoke_editor_scroll_row().is_some();
        let scroll_id = if audit_scroll {
            "vanilla-rom-level-canvas-audit"
        } else {
            "vanilla-rom-level-canvas"
        };
        let mut scroll_area = egui::ScrollArea::both()
            .id_salt(scroll_id)
            .max_height(ui.available_height().max(160.0))
            .auto_shrink([false, false]);
        let requested_major_scroll = visual_smoke_editor_scroll_major();
        let requested_horizontal_scroll = visual_smoke_editor_scroll_column()
            .or_else(|| (!vertical).then_some(requested_major_scroll).flatten())
            .or(self.initial_horizontal_scroll_tiles)
            .map(|column| f32::from(column) * cell);
        let requested_vertical_scroll = visual_smoke_editor_scroll_row()
            .or_else(|| vertical.then_some(requested_major_scroll).flatten())
            .or(self.initial_vertical_scroll_tiles)
            .map(|row| f32::from(row) * cell);
        if !snes_viewport && let Some(offset) = requested_horizontal_scroll {
            scroll_area = scroll_area.horizontal_scroll_offset(offset);
        }
        if !snes_viewport && let Some(offset) = requested_vertical_scroll {
            scroll_area = scroll_area.vertical_scroll_offset(offset);
        }
        let mut paint_canvas = |ui: &mut egui::Ui| {
            let (rect, response) =
                ui.allocate_exact_size(canvas_size, egui::Sense::click_and_drag());
            let painter = ui.painter_at(rect);
            let (paint_rect, game_viewport_rect) = if boss_battle.is_some() {
                let arena = egui::Rect::from_min_size(
                    egui::pos2(rect.center().x - 8.0 * cell, rect.top()),
                    egui::vec2(16.0 * cell, 14.0 * cell),
                );
                (arena, arena)
            } else if snes_viewport {
                let (origin_x, origin_y) =
                    self.game_preview_camera_origin(major_tiles, minor_tiles, vertical);
                let rendered_viewport = egui::vec2(16.0 * cell, 14.0 * cell);
                let centered_surplus =
                    centered_snes_viewport_surplus(rect.size(), rendered_viewport);
                let camera_offset =
                    egui::vec2(f32::from(origin_x) * cell, f32::from(origin_y) * cell);
                let world_origin = covering_world_origin(
                    rect,
                    world_size,
                    rect.min + centered_surplus - camera_offset,
                );
                (
                    egui::Rect::from_min_size(world_origin, world_size),
                    egui::Rect::from_min_size(world_origin + camera_offset, rendered_viewport),
                )
            } else {
                (egui::Rect::from_min_size(rect.min, world_size), rect)
            };
            self.canvas_geometry = Some(LevelCanvasGeometry {
                rect: paint_rect,
                cell,
                major_tiles,
                minor_tiles,
                vertical,
            });
            if response.hovered()
                && let Some(position) = response.interact_pointer_pos()
            {
                self.last_canvas_native_position =
                    object_native_position_at_canvas(position, paint_rect, cell, vertical);
            }
            painter.rect_filled(
                rect,
                0.0,
                if snes_viewport {
                    canvas_background_color(self.canvas_backdrop)
                } else {
                    egui::Color32::BLACK
                },
            );
            if !snes_viewport {
                let tiled_origin = if vertical {
                    egui::pos2(paint_rect.max.x, paint_rect.min.y)
                } else {
                    egui::pos2(paint_rect.min.x, paint_rect.max.y)
                };
                toolbar_images.paint_tiled_surface(
                    &painter,
                    OriginalTiledImage::LevelCanvas,
                    rect,
                    tiled_origin,
                );
            }
            self.paint_object_canvas(
                &painter,
                &response,
                paint_rect,
                cell,
                major_tiles,
                minor_tiles,
                vertical,
                level_mode,
                object_tileset,
                map16_animation_phase,
                animation_phase,
                visibility,
                &layer2_records,
                &layer2_placements,
                &layer2_tilemap,
                &records,
                &placements,
                &sprite_placements,
                custom_sprites,
                custom_objects,
                custom_map16,
                boss_battle,
            );
            if snes_viewport && let Some((texture, size, translucent)) = live_frame {
                let live_rect = live_frame_rect(game_viewport_rect, size, cell);
                painter.image(
                    texture,
                    live_rect,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                    live_frame_tint(translucent),
                );
                if self.draw_selection_over_live() {
                    self.paint_selection_over_live_frame(
                        &painter,
                        paint_rect,
                        cell,
                        major_tiles,
                        minor_tiles,
                        vertical,
                        level_mode,
                        map16_animation_phase,
                        animation_phase,
                        visibility,
                        &layer2_records,
                        &layer2_placements,
                        &records,
                        &placements,
                        &sprite_placements,
                        custom_sprites,
                        custom_objects,
                        custom_map16,
                    );
                }
            }
        };
        if snes_viewport {
            // Paint directly so scroll-area frame padding cannot become a visible bezel.
            paint_canvas(ui);
            return;
        }
        let scroll_output = scroll_area.show(ui, |ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), paint_canvas)
                .inner
        });
        if !snes_viewport && let Some(requested) = requested_vertical_scroll {
            let target = clamped_scroll_offset(
                requested,
                scroll_output.content_size.y,
                scroll_output.inner_rect.height(),
            );
            if (scroll_output.state.offset.y - target).abs() < 0.5 {
                self.initial_vertical_scroll_tiles = None;
            }
        }
        if !snes_viewport && let Some(requested) = requested_horizontal_scroll {
            let target = clamped_scroll_offset(
                requested,
                scroll_output.content_size.x,
                scroll_output.inner_rect.width(),
            );
            if (scroll_output.state.offset.x - target).abs() < 0.5 {
                self.initial_horizontal_scroll_tiles = None;
            }
        }
        let major_offset = if vertical {
            scroll_output.state.offset.y
        } else {
            scroll_output.state.offset.x
        };
        self.canvas_navigation_screen =
            canvas_navigation_screen(major_offset, cell, major_tiles.div_ceil(16).max(1));
        draw_canvas_caption(ui, vertical);
    }

    fn show_canvas_tools(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        major_tiles: u16,
        minor_tiles: u16,
        vertical: bool,
        live_frame_available: bool,
    ) {
        // Reflow the complete toolbar inside the canvas column. A horizontally scrolling single
        // row made compact windows look clipped and left important editing buttons off-screen;
        // wrapping keeps every control visible and clickable as the native window changes size.
        ui.horizontal_wrapped(|ui| {
            let mut game_preview = self.game_preview();
            if ui
                .toggle_value(
                    &mut game_preview,
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelGamePixels),
                )
                .changed()
            {
                self.game_preview = Some(game_preview);
            }
            if game_preview {
                let mut snes_viewport = self.snes_viewport();
                if ui
                    .toggle_value(
                        &mut snes_viewport,
                        vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelViewport),
                    )
                    .changed()
                {
                    self.snes_viewport = Some(snes_viewport);
                }
                if snes_viewport {
                    if live_frame_available {
                        let mut draw_selection = self.draw_selection_over_live();
                        if ui
                            .toggle_value(
                                &mut draw_selection,
                                vanilla_text(
                                    catalog,
                                    ExtendedUiTextKey::VanillaLevelSelectionOverGame,
                                ),
                            )
                            .on_hover_text(vanilla_text(
                                catalog,
                                ExtendedUiTextKey::VanillaLevelSelectionOverGameHelp,
                            ))
                            .changed()
                        {
                            self.draw_selection_over_live = Some(draw_selection);
                        }
                    }
                    self.show_preview_camera_tools(ui, catalog, major_tiles, minor_tiles, vertical);
                }
            }
            ui.separator();
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelCanvasTool,
            ));
            if ui
                .selectable_label(
                    self.placement_mode.is_none() && !self.canvas_pan_mode,
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelSelectMove),
                )
                .clicked()
            {
                self.placement_mode = None;
                self.canvas_pan_mode = false;
            }
            if ui.selectable_label(self.canvas_pan_mode, "Pan").clicked() {
                self.activate_canvas_pan_tool();
            }
            if ui
                .selectable_value(
                    &mut self.placement_mode,
                    Some(CanvasPlacementMode::Object),
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelPlaceObject),
                )
                .clicked()
            {
                self.canvas_pan_mode = false;
            }
            if ui
                .selectable_value(
                    &mut self.placement_mode,
                    Some(CanvasPlacementMode::Sprite),
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelPlaceSprite),
                )
                .clicked()
            {
                self.canvas_pan_mode = false;
            }
            if matches!(
                self.controller.as_ref().and_then(LevelController::layer2),
                Some(lm_level::NativeLayer2Data::Tilemap(_))
            ) && layer2_tilemap_editable(self.shared_vanilla_background)
            {
                if ui
                    .selectable_value(
                        &mut self.placement_mode,
                        Some(CanvasPlacementMode::Layer2Tile),
                        vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelPaintLayer2Tile),
                    )
                    .clicked()
                {
                    self.canvas_pan_mode = false;
                }
            } else if matches!(
                self.controller.as_ref().and_then(LevelController::layer2),
                Some(lm_level::NativeLayer2Data::Objects(_))
            ) && ui
                .selectable_value(
                    &mut self.placement_mode,
                    Some(CanvasPlacementMode::Layer2Object),
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelPlaceLayer2Object),
                )
                .clicked()
            {
                self.canvas_pan_mode = false;
            }
            ui.end_row();
            // Keep the zoom widgets together when the outer toolbar wraps. Splitting the minus,
            // slider, reset, and plus controls across arbitrary rows made the compact toolbar
            // difficult to read and operate.
            ui.horizontal(|ui| {
                ui.label(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelZoom));
                let mut zoom = self.canvas_zoom_percent();
                if ui.small_button("−").clicked() {
                    zoom = zoom.saturating_sub(ROM_LEVEL_CANVAS_ZOOM_STEP);
                }
                let slider = egui::Slider::new(
                    &mut zoom,
                    ROM_LEVEL_CANVAS_MIN_ZOOM..=ROM_LEVEL_CANVAS_MAX_ZOOM,
                )
                .show_value(false)
                // The slider permits exact integer percentages; the +/- buttons use the
                // coarser ten-point step. Aligning the slider itself to ten from a minimum of
                // one would turn the default 100% into 101%.
                .step_by(1.0);
                ui.add_sized(egui::vec2(92.0, ui.spacing().interact_size.y), slider);
                ui.add_sized(
                    egui::vec2(58.0, ui.spacing().interact_size.y),
                    egui::DragValue::new(&mut zoom)
                        .range(ROM_LEVEL_CANVAS_MIN_ZOOM..=ROM_LEVEL_CANVAS_MAX_ZOOM)
                        .suffix("%")
                        .speed(1),
                )
                .on_hover_text("Click the value and type an exact zoom percentage");
                if ui
                    .small_button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelReset))
                    .clicked()
                {
                    zoom = 100;
                }
                if ui.small_button("+").clicked() {
                    zoom = zoom.saturating_add(ROM_LEVEL_CANVAS_ZOOM_STEP);
                }
                let zoom = clamp_canvas_zoom(zoom);
                self.canvas_zoom_percent = Some(zoom);
                if zoom != 100 {
                    self.canvas_previous_zoom_percent = Some(zoom);
                }
            });
            if !(self.game_preview() && self.snes_viewport()) {
                ui.separator();
                ui.label(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelScreen));
                let screen_count = major_tiles.div_ceil(16).max(1);
                self.canvas_navigation_screen = self.canvas_navigation_screen.min(screen_count - 1);
                let changed = ui
                    .add(
                        egui::DragValue::new(&mut self.canvas_navigation_screen)
                            .range(0..=screen_count - 1)
                            .hexadecimal(2, false, true),
                    )
                    .changed();
                if changed {
                    let tile = self.canvas_navigation_screen.saturating_mul(16);
                    if vertical {
                        self.initial_vertical_scroll_tiles = Some(tile);
                    } else {
                        self.initial_horizontal_scroll_tiles = Some(tile);
                    }
                }
            }
        });
    }

    fn show_preview_camera_tools(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        major_tiles: u16,
        minor_tiles: u16,
        vertical: bool,
    ) {
        ui.separator();
        ui.label(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelCamera));
        let entrance_origin =
            game_preview_origin(self.entrance_form, major_tiles, minor_tiles, vertical);
        let (camera_x, camera_y) =
            self.game_preview_camera_origin(major_tiles, minor_tiles, vertical);
        let screen_count = major_tiles.div_ceil(16).max(1);
        let mut camera_screen =
            (if vertical { camera_y } else { camera_x } / 16).min(screen_count - 1);
        ui.label(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelScreen));
        if ui
            .add(
                egui::DragValue::new(&mut camera_screen)
                    .range(0..=screen_count - 1)
                    .hexadecimal(2, false, true),
            )
            .on_hover_text("Absolute level screen shown by the game camera")
            .changed()
        {
            self.preview_camera_major_offset =
                camera_screen_offset(entrance_origin, camera_screen, major_tiles, vertical);
        }
        for (label, major_delta, minor_delta) in [
            (
                vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelScreenMinus),
                -16,
                0,
            ),
            ("←".to_owned(), -1, 0),
            ("→".to_owned(), 1, 0),
            (
                vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelScreenPlus),
                16,
                0,
            ),
            ("↑".to_owned(), 0, -1),
            ("↓".to_owned(), 0, 1),
        ] {
            if ui.small_button(label).clicked() {
                self.preview_camera_major_offset =
                    self.preview_camera_major_offset.saturating_add(major_delta);
                self.preview_camera_minor_offset =
                    self.preview_camera_minor_offset.saturating_add(minor_delta);
            }
        }
        if ui
            .small_button(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelEntrance,
            ))
            .clicked()
        {
            self.preview_camera_major_offset = 0;
            self.preview_camera_minor_offset = 0;
            self.preview_camera_pan_remainder = egui::Vec2::ZERO;
            self.preview_camera_primary_pan_active = false;
        }
        let (x, y) = self.game_preview_camera_origin(major_tiles, minor_tiles, vertical);
        ui.monospace(format!("({x},{y})"));
        ui.label("Drag empty canvas, or choose Pan to drag anywhere");
    }

    fn canvas_zoom_percent(&self) -> u16 {
        clamp_canvas_zoom(self.canvas_zoom_percent.unwrap_or(100))
    }

    fn zoom_filter(&self) -> bool {
        self.zoom_filter.unwrap_or(true)
    }

    pub(crate) fn toolbar_zoom_popup(&mut self) {
        self.zoom_popup_open = true;
    }

    pub(crate) fn toolbar_open_tool_panel(&mut self, panel: LevelToolPanel) {
        self.tools_panel_visible = Some(true);
        let generation = &mut self.tool_panel_generations[panel.index()];
        *generation = generation.wrapping_add(1);
        self.requested_tool_panel = Some(panel);
    }

    /// Mirrors Lunar Magic command `$26FF`: resolve the current mouse cell against the level
    /// canvas, preselect that source screen, and open the same complete editor as `$2523`.
    pub(crate) fn toolbar_open_screen_exit_at_pointer(&mut self, context: &egui::Context) -> bool {
        let Some(position) = context.pointer_hover_pos() else {
            return false;
        };
        let Some(geometry) = self.canvas_geometry else {
            return false;
        };
        let Some(screen) = screen_at_canvas_position(position, geometry) else {
            return false;
        };
        self.screen_exit_table_selected = Some(screen);
        self.toolbar_open_tool_panel(LevelToolPanel::ScreenExits);
        true
    }

    /// Mirrors Lunar Magic command `$26FE`: resolve the screen exit under the current canvas
    /// pointer and navigate immediately only when the staged level is clean. Modified levels enter
    /// the original Save/Discard/Cancel boundary first.
    pub(crate) fn toolbar_follow_screen_exit_at_pointer(
        &mut self,
        context: &egui::Context,
    ) -> Result<Option<Command>, String> {
        let Some(position) = context.pointer_hover_pos() else {
            return Ok(None);
        };
        self.follow_screen_exit_at_position(position)
    }

    fn follow_screen_exit_at_position(
        &mut self,
        position: egui::Pos2,
    ) -> Result<Option<Command>, String> {
        let Some(command) = self.screen_exit_command_at_position(position)? else {
            return Ok(None);
        };
        let Command::SelectLevel(destination) = command else {
            unreachable!("screen-exit resolution only produces level selection")
        };
        let controller = self
            .controller
            .as_ref()
            .ok_or_else(|| "the current level is unavailable".to_owned())?;
        if controller.is_modified() {
            self.screen_exit_follow_prompt = Some(destination);
            Ok(None)
        } else {
            Ok(Some(Command::SelectLevel(destination)))
        }
    }

    fn screen_exit_command_at_position(
        &self,
        position: egui::Pos2,
    ) -> Result<Option<Command>, String> {
        let Some(geometry) = self.canvas_geometry else {
            return Ok(None);
        };
        let Some(screen) = screen_at_canvas_position(position, geometry) else {
            return Ok(None);
        };
        let controller = self
            .controller
            .as_ref()
            .ok_or_else(|| "the current level is unavailable".to_owned())?;
        let destination = screen_exit_follow_destination(
            &controller.level().layer1.objects.records,
            self.secondary_exits.as_ref(),
            screen,
        )?;
        Ok(Some(Command::SelectLevel(destination)))
    }

    pub(crate) fn toolbar_scan_invalid_exits(
        &mut self,
        snapshot: &lm_app::ControllerSnapshot,
        custom_dsc: Option<&lm_level::DscResolvedTable>,
    ) -> Result<(), String> {
        self.invalid_exit_scan_result = None;
        self.error = None;
        let screens = self.scan_invalid_exit_destinations(snapshot, custom_dsc)?;
        self.invalid_exit_scan_result = Some(InvalidExitScanResult { screens });
        Ok(())
    }

    fn scan_invalid_exit_destinations(
        &self,
        snapshot: &lm_app::ControllerSnapshot,
        custom_dsc: Option<&lm_level::DscResolvedTable>,
    ) -> Result<Vec<u8>, String> {
        let controller = self
            .controller
            .as_ref()
            .ok_or_else(|| "the current level is unavailable".to_owned())?;
        let handler_map = self
            .active_standard_object_handler_map()
            .ok_or_else(|| "the active standard-object handler map is unavailable".to_owned())?;
        let vertical = controller.level().layer1.header.is_vertical();
        let major_tiles = (u16::from(controller.level().layer1.header.last_screen()) + 1) * 16;
        let minor_tiles = level_minor_tile_limit(vertical);
        let layout = lm_render::NativeLevelMap16Layout {
            width: usize::from(if vertical { minor_tiles } else { major_tiles }),
            height: usize::from(if vertical { major_tiles } else { minor_tiles }),
            page_stride: 0x1b0,
            base_cell: 0,
            vertical,
        };
        let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
        lm_render::install_lunar_magic_shared_extended_objects(&mut definitions)
            .map_err(|error| error.to_string())?;
        lm_render::install_lunar_magic_tileset_extended_objects(
            &mut definitions,
            controller.level().layer1.header.object_tileset(),
        )
        .map_err(|error| error.to_string())?;
        lm_render::install_lunar_magic_shared_standard_objects(&mut definitions)
            .map_err(|error| error.to_string())?;
        let project = Project::new(
            RomImage::from_bytes(snapshot.rom_bytes.clone()).map_err(|error| error.to_string())?,
        );
        let map16 = lm_profile::load_smw_us_v1_primary_map16(&project)
            .map_err(|error| error.to_string())?;
        let exits = screen_exit_table(&controller.level().layer1.objects.records);
        let mut screens = BTreeSet::new();
        let layer2 = controller.layer2().and_then(|layer| match layer {
            lm_level::NativeLayer2Data::Objects(data) => Some(&data.objects),
            lm_level::NativeLayer2Data::Tilemap(_) => None,
        });
        let visual_layer1 = visual_level_object_stream(&controller.level().layer1.objects.records);
        for stream in std::iter::once(&visual_layer1).chain(layer2) {
            if stream.records.is_empty() {
                continue;
            }
            let report = lm_render::render_mapped_standard_object_stream(
                stream,
                &definitions,
                handler_map,
                layout,
                VANILLA_EMPTY_MAP16_TILE,
            )
            .map_err(|error| error.to_string())?;
            mark_invalid_exit_screens(
                &report.cache,
                layout,
                &map16.acts_like,
                custom_dsc,
                controller.level().layer1.header.level_mode(),
                &exits,
                self.secondary_exits.as_ref(),
                &mut screens,
            );
        }
        Ok(screens.into_iter().collect())
    }

    fn request_exit_scan_before_save(
        &mut self,
        snapshot: &lm_app::ControllerSnapshot,
        custom_dsc: Option<&lm_level::DscResolvedTable>,
        command: Command,
    ) -> Result<Option<Command>, String> {
        if !self.scan_exits_on_save.unwrap_or(true) {
            return self.request_sprite_count_before_save(snapshot, command);
        }
        let screens = self.scan_invalid_exit_destinations(snapshot, custom_dsc)?;
        let command = self.gate_invalid_exit_save_result(screens, command);
        match command {
            Some(command) => self.request_sprite_count_before_save(snapshot, command),
            None => Ok(None),
        }
    }

    fn request_sprite_count_before_save(
        &mut self,
        snapshot: &lm_app::ControllerSnapshot,
        command: Command,
    ) -> Result<Option<Command>, String> {
        if !self.count_sprites_on_save.unwrap_or(true) {
            return self.request_object_placement_before_save(command);
        }
        let controller = self
            .controller
            .as_ref()
            .ok_or_else(|| "the current level is unavailable".to_owned())?;
        let count = ordinary_sprite_count(&controller.level().sprites);
        let limit = sprite_count_save_limit(
            snapshot.identity.mapper,
            legacy_sprite_program_uses_255_limit(&snapshot.rom_bytes)?,
        );
        Ok(
            match self.gate_sprite_count_save_result(count, limit, command) {
                Some(command) => self.request_object_placement_before_save(command)?,
                None => None,
            },
        )
    }

    fn scan_object_placement_bounds(&self) -> Result<u8, String> {
        let controller = self
            .controller
            .as_ref()
            .ok_or_else(|| "the current level is unavailable".to_owned())?;
        let handler_map = self
            .active_standard_object_handler_map()
            .ok_or_else(|| "the active standard-object handler map is unavailable".to_owned())?;
        let vertical = controller.level().layer1.header.is_vertical();
        let major_tiles = (u16::from(controller.level().layer1.header.last_screen()) + 1) * 16;
        let minor_tiles = level_minor_tile_limit(vertical);
        let layout = lm_render::NativeLevelMap16Layout {
            width: usize::from(if vertical { minor_tiles } else { major_tiles }),
            height: usize::from(if vertical { major_tiles } else { minor_tiles }),
            page_stride: 0x1b0,
            base_cell: 0,
            vertical,
        };
        let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
        lm_render::install_lunar_magic_shared_extended_objects(&mut definitions)
            .map_err(|error| error.to_string())?;
        lm_render::install_lunar_magic_tileset_extended_objects(
            &mut definitions,
            controller.level().layer1.header.object_tileset(),
        )
        .map_err(|error| error.to_string())?;
        lm_render::install_lunar_magic_shared_standard_objects(&mut definitions)
            .map_err(|error| error.to_string())?;
        let layer2 = controller.layer2().and_then(|layer| match layer {
            lm_level::NativeLayer2Data::Objects(data) => Some(&data.objects),
            lm_level::NativeLayer2Data::Tilemap(_) => None,
        });
        let visual_layer1 = visual_level_object_stream(&controller.level().layer1.objects.records);
        let mut bounds_flags = 0;
        for stream in std::iter::once(&visual_layer1).chain(layer2) {
            if stream.records.is_empty() {
                continue;
            }
            let report = lm_render::render_mapped_standard_object_stream(
                stream,
                &definitions,
                handler_map,
                layout,
                VANILLA_EMPTY_MAP16_TILE,
            )
            .map_err(|error| error.to_string())?;
            bounds_flags |= report.cache.bounds_flags();
        }
        Ok(bounds_flags)
    }

    fn request_object_placement_before_save(
        &mut self,
        command: Command,
    ) -> Result<Option<Command>, String> {
        if !self.check_object_placement_on_save.unwrap_or(true) {
            return Ok(self.request_vertical_fireball_before_save(command));
        }
        let bounds_flags = self.scan_object_placement_bounds()?;
        if bounds_flags == 0 {
            return Ok(self.request_vertical_fireball_before_save(command));
        }
        self.object_placement_save_warning = Some(ObjectPlacementSaveWarning {
            bounds_flags,
            command,
        });
        Ok(None)
    }

    fn resolve_object_placement_save_warning(&mut self, save_anyway: bool) -> Option<Command> {
        let warning = self.object_placement_save_warning.take()?;
        if save_anyway {
            return Some(warning.command);
        }
        self.screen_exit_follow_after_save = None;
        self.editor_transition_after_save = None;
        self.pending_expansion_commit = None;
        None
    }

    fn show_object_placement_save_warning(
        &mut self,
        context: &egui::Context,
        catalog: Option<&LocalizationCatalog>,
    ) -> Option<Command> {
        let warning = self.object_placement_save_warning.clone()?;
        let edge = if warning.bounds_flags & 1 != 0 {
            "top or left side of the first"
        } else {
            "bottom or right side of the last"
        };
        let mut save_anyway = false;
        let mut cancel = false;
        let option = original_general_option_text(
            catalog,
            ORIGINAL_OBJECT_PLACEMENT_CONTROL_ID,
            "Check Object Placement on Save to ROM",
        );
        egui::Window::new(option)
            .collapsible(false)
            .resizable(false)
            .show(context, |ui| {
                ui.label(
                    vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelObjectPlacementWarningFormat,
                    )
                    .replace("{edge}", edge),
                );
                ui.label(
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelDisableWarningFormat)
                        .replace("{option}", option),
                );
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelSaveAnywayQuestion,
                ));
                ui.horizontal(|ui| {
                    if ui
                        .button(vanilla_text(
                            catalog,
                            ExtendedUiTextKey::VanillaLevelSaveAnyway,
                        ))
                        .clicked()
                    {
                        save_anyway = true;
                    }
                    if ui
                        .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelCancel))
                        .clicked()
                    {
                        cancel = true;
                    }
                });
            });
        if save_anyway {
            return self.resolve_object_placement_save_warning(true);
        }
        if cancel {
            return self.resolve_object_placement_save_warning(false);
        }
        None
    }

    fn gate_sprite_count_save_result(
        &mut self,
        count: usize,
        limit: usize,
        command: Command,
    ) -> Option<Command> {
        if count <= limit {
            return Some(command);
        }
        self.sprite_count_save_warning = Some(SpriteCountSaveWarning {
            count,
            limit,
            command,
        });
        None
    }

    fn resolve_sprite_count_save_warning(&mut self, save_anyway: bool) -> Option<Command> {
        let warning = self.sprite_count_save_warning.take()?;
        if save_anyway {
            Some(warning.command)
        } else {
            self.screen_exit_follow_after_save = None;
            self.editor_transition_after_save = None;
            self.pending_expansion_commit = None;
            None
        }
    }

    fn show_sprite_count_save_warning(
        &mut self,
        context: &egui::Context,
        catalog: Option<&LocalizationCatalog>,
    ) -> Option<Command> {
        let warning = self.sprite_count_save_warning.clone()?;
        let mut save_anyway = false;
        let mut cancel = false;
        let option = original_general_option_text(
            catalog,
            ORIGINAL_COUNT_SPRITES_CONTROL_ID,
            "Count Sprites on Save to ROM",
        );
        egui::Window::new(option)
            .collapsible(false)
            .resizable(false)
            .show(context, |ui| {
                ui.label(
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelSpriteCountFormat)
                        .replace("{count}", &warning.count.to_string())
                        .replace("{limit}", &warning.limit.to_string()),
                );
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelSpriteCountWarning,
                ));
                ui.label(
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelDisableWarningFormat)
                        .replace("{option}", option),
                );
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelSaveAnywayQuestion,
                ));
                ui.horizontal(|ui| {
                    if ui
                        .button(vanilla_text(
                            catalog,
                            ExtendedUiTextKey::VanillaLevelSaveAnyway,
                        ))
                        .clicked()
                    {
                        save_anyway = true;
                    }
                    if ui
                        .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelCancel))
                        .clicked()
                    {
                        cancel = true;
                    }
                });
            });
        if save_anyway {
            return self.resolve_sprite_count_save_warning(true);
        }
        if cancel {
            return self.resolve_sprite_count_save_warning(false);
        }
        None
    }

    fn request_vertical_fireball_before_save(&mut self, command: Command) -> Option<Command> {
        if !self.warn_vertical_fireball_buoyancy.unwrap_or(true) {
            return Some(command);
        }
        let Some(controller) = self.controller.as_ref() else {
            return Some(command);
        };
        if !vertical_fireball_needs_buoyancy_warning(&controller.level().sprites) {
            return Some(command);
        }
        self.vertical_fireball_save_warning = Some(VerticalFireballSaveWarning { command });
        None
    }

    fn resolve_vertical_fireball_save_warning(&mut self, save_anyway: bool) -> Option<Command> {
        let warning = self.vertical_fireball_save_warning.take()?;
        if save_anyway {
            return Some(warning.command);
        }
        self.screen_exit_follow_after_save = None;
        self.editor_transition_after_save = None;
        self.pending_expansion_commit = None;
        None
    }

    fn show_vertical_fireball_save_warning(
        &mut self,
        context: &egui::Context,
        catalog: Option<&LocalizationCatalog>,
    ) -> Option<Command> {
        self.vertical_fireball_save_warning.as_ref()?;
        let mut save_anyway = false;
        let mut cancel = false;
        let option = original_general_option_text(
            catalog,
            ORIGINAL_VERTICAL_FIREBALL_CONTROL_ID,
            "Check if Vertical Fireball has Buoyancy",
        );
        egui::Window::new(option)
            .collapsible(false)
            .resizable(false)
            .show(context, |ui| {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelVerticalFireballWarning,
                ));
                ui.label(
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelDisableWarningFormat)
                        .replace("{option}", option),
                );
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelSaveAnywayQuestion,
                ));
                ui.horizontal(|ui| {
                    if ui
                        .button(vanilla_text(
                            catalog,
                            ExtendedUiTextKey::VanillaLevelSaveAnyway,
                        ))
                        .clicked()
                    {
                        save_anyway = true;
                    }
                    if ui
                        .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelCancel))
                        .clicked()
                    {
                        cancel = true;
                    }
                });
            });
        if save_anyway {
            return self.resolve_vertical_fireball_save_warning(true);
        }
        if cancel {
            return self.resolve_vertical_fireball_save_warning(false);
        }
        None
    }

    fn gate_invalid_exit_save_result(
        &mut self,
        screens: Vec<u8>,
        command: Command,
    ) -> Option<Command> {
        if screens.is_empty() {
            return Some(command);
        }
        self.invalid_exit_save_warning = Some(InvalidExitSaveWarning { screens, command });
        None
    }

    fn resolve_invalid_exit_save_warning(&mut self, save_anyway: bool) -> Option<Command> {
        let warning = self.invalid_exit_save_warning.take()?;
        if save_anyway {
            Some(warning.command)
        } else {
            self.screen_exit_follow_after_save = None;
            self.editor_transition_after_save = None;
            self.pending_expansion_commit = None;
            None
        }
    }

    fn show_invalid_exit_save_warning(
        &mut self,
        context: &egui::Context,
        catalog: Option<&LocalizationCatalog>,
    ) -> Option<Command> {
        let warning = self.invalid_exit_save_warning.clone()?;
        let mut save_anyway = false;
        let mut cancel = false;
        let option = original_general_option_text(
            catalog,
            ORIGINAL_SCAN_EXITS_CONTROL_ID,
            "Scan Exits on Save to ROM",
        );
        egui::Window::new(option)
            .collapsible(false)
            .resizable(false)
            .show(context, |ui| {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelInvalidExitScreens,
                ));
                ui.monospace(
                    warning
                        .screens
                        .iter()
                        .map(|screen| format!("{screen:02X}"))
                        .collect::<Vec<_>>()
                        .join(", "),
                );
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelInvalidExitSaveHelp,
                ));
                ui.label(
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelDisableWarningFormat)
                        .replace("{option}", option),
                );
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelSaveAnywayQuestion,
                ));
                ui.horizontal(|ui| {
                    if ui
                        .button(vanilla_text(
                            catalog,
                            ExtendedUiTextKey::VanillaLevelSaveAnyway,
                        ))
                        .clicked()
                    {
                        save_anyway = true;
                    }
                    if ui
                        .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelCancel))
                        .clicked()
                    {
                        cancel = true;
                    }
                });
            });
        if save_anyway {
            return self.resolve_invalid_exit_save_warning(true);
        }
        if cancel {
            return self.resolve_invalid_exit_save_warning(false);
        }
        None
    }

    fn show_invalid_exit_scan_result(
        &mut self,
        context: &egui::Context,
        catalog: Option<&LocalizationCatalog>,
    ) {
        let Some(result) = self.invalid_exit_scan_result.clone() else {
            return;
        };
        let mut close = false;
        egui::Window::new(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelScanExitsTitle,
        ))
        .collapsible(false)
        .resizable(false)
        .show(context, |ui| {
            if result.screens.is_empty() {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelNoInvalidExits,
                ));
            } else {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelInvalidExitScreens,
                ));
                ui.monospace(
                    result
                        .screens
                        .iter()
                        .map(|screen| format!("{screen:02X}"))
                        .collect::<Vec<_>>()
                        .join(", "),
                );
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelInvalidExitFixHelp,
                ));
            }
            if ui
                .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelOk))
                .clicked()
            {
                close = true;
            }
        });
        if close {
            self.invalid_exit_scan_result = None;
        }
    }

    fn take_screen_exit_follow_after_save(
        &mut self,
        snapshot: &lm_app::ControllerSnapshot,
    ) -> Option<Command> {
        let pending = self.screen_exit_follow_after_save?;
        if snapshot.revision == pending.final_revision {
            self.screen_exit_follow_after_save = None;
            return Some(Command::SelectLevel(pending.destination));
        }
        if pending.intermediate_revision == Some(snapshot.revision)
            && self.pending_expansion_commit.is_some()
        {
            return None;
        }
        self.screen_exit_follow_after_save = None;
        self.pending_expansion_commit = None;
        None
    }

    fn take_editor_transition_after_save(
        &mut self,
        snapshot: &lm_app::ControllerSnapshot,
    ) -> Option<Command> {
        let pending = self.editor_transition_after_save.as_ref()?;
        if snapshot.revision == pending.final_revision {
            let command = self
                .editor_transition_after_save
                .take()
                .map(|pending| pending.command)?;
            self.authorized_editor_transition = Some(command.clone());
            return Some(command);
        }
        if pending.intermediate_revision == Some(snapshot.revision)
            && self.pending_expansion_commit.is_some()
        {
            return None;
        }
        self.editor_transition_after_save = None;
        self.pending_expansion_commit = None;
        None
    }

    fn show_editor_transition_confirmation(
        &mut self,
        context: &egui::Context,
        catalog: Option<&LocalizationCatalog>,
        snapshot: &lm_app::ControllerSnapshot,
        custom_dsc: Option<&lm_level::DscResolvedTable>,
    ) -> Option<Command> {
        self.editor_transition_prompt.as_ref()?;
        if self.auto_confirm_editor_transition_save {
            self.auto_confirm_editor_transition_save = false;
            return self.resolve_editor_transition_choice(Some(0), snapshot, custom_dsc);
        }
        let mut choice = None;
        egui::Window::new(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelSaveTitle,
        ))
        .collapsible(false)
        .resizable(false)
        .show(context, |ui| {
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelSaveBeforeContinuing,
            ));
            ui.horizontal(|ui| {
                if ui
                    .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelSave))
                    .clicked()
                {
                    choice = Some(0_u8);
                }
                if ui
                    .button(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelDiscard,
                    ))
                    .clicked()
                {
                    choice = Some(1);
                }
                if ui
                    .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelCancel))
                    .clicked()
                {
                    choice = Some(2);
                }
            });
        });
        self.resolve_editor_transition_choice(choice, snapshot, custom_dsc)
    }

    fn resolve_editor_transition_choice(
        &mut self,
        choice: Option<u8>,
        snapshot: &lm_app::ControllerSnapshot,
        custom_dsc: Option<&lm_level::DscResolvedTable>,
    ) -> Option<Command> {
        let transition = self.editor_transition_prompt.clone()?;
        match choice {
            Some(0) => {
                let controller = self.controller.as_ref()?.clone();
                let expanded = RomImage::from_bytes(snapshot.rom_bytes.clone())
                    .is_ok_and(|image| image.logical_len() > 0x80_000);
                let relocation_needed =
                    controller.layer1_is_modified() || controller.layer2_is_modified();
                let expansion = !expanded && relocation_needed;
                let steps = if expansion { 2 } else { 1 };
                let Some(final_revision) = snapshot.revision.checked_add(steps) else {
                    self.error = Some("project revision overflow".into());
                    return None;
                };
                self.editor_transition_prompt = None;
                self.editor_transition_after_save = Some(PendingEditorTransitionSave {
                    command: transition,
                    final_revision,
                    intermediate_revision: expansion.then(|| snapshot.revision + 1),
                });
                if expansion {
                    self.pending_expansion_commit = Some(controller.clone());
                    Some(Command::ExpandRom(RomExpansionCommand {
                        expected_revision: snapshot.revision,
                        mapper: snapshot.identity.mapper,
                        target_logical_len: 0x10_0000,
                        fill: 0xff,
                        checksum_field: snapshot.identity.internal_header_offset + 0x1c,
                    }))
                } else {
                    match prepare_commit_with_auto_screen(
                        &controller,
                        snapshot,
                        self.auto_set_screens.unwrap_or(true)
                            && self.raw_layer1_pc_address.is_none(),
                    )
                    .and_then(|command| {
                        self.request_exit_scan_before_save(snapshot, custom_dsc, command)
                    }) {
                        Ok(command) => command,
                        Err(error) => {
                            self.editor_transition_after_save = None;
                            self.error = Some(error);
                            None
                        }
                    }
                }
            }
            Some(1) => {
                self.auto_confirm_editor_transition_save = false;
                self.editor_transition_prompt = None;
                self.key = None;
                self.authorized_editor_transition = Some(transition.clone());
                Some(transition)
            }
            Some(2) => {
                self.auto_confirm_editor_transition_save = false;
                self.editor_transition_prompt = None;
                None
            }
            _ => None,
        }
    }

    fn show_screen_exit_follow_confirmation(
        &mut self,
        context: &egui::Context,
        catalog: Option<&LocalizationCatalog>,
        snapshot: &lm_app::ControllerSnapshot,
    ) -> Option<Command> {
        let destination = self.screen_exit_follow_prompt?;
        let mut choice = None;
        egui::Window::new(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelSaveTitle,
        ))
        .collapsible(false)
        .resizable(false)
        .show(context, |ui| {
            ui.label(
                vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelSaveBeforeExitFormat)
                    .replace("{destination}", &format!("{destination:03X}")),
            );
            ui.horizontal(|ui| {
                if ui
                    .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelSave))
                    .clicked()
                {
                    choice = Some(0_u8);
                }
                if ui
                    .button(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelDiscard,
                    ))
                    .clicked()
                {
                    choice = Some(1);
                }
                if ui
                    .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelCancel))
                    .clicked()
                {
                    choice = Some(2);
                }
            });
        });
        match choice {
            Some(0) => {
                let controller = self.controller.as_ref()?;
                let expanded = RomImage::from_bytes(snapshot.rom_bytes.clone())
                    .is_ok_and(|image| image.logical_len() > 0x80_000);
                let relocation_needed =
                    controller.layer1_is_modified() || controller.layer2_is_modified();
                let expansion = !expanded && relocation_needed;
                let steps = if expansion { 2 } else { 1 };
                let Some(final_revision) = snapshot.revision.checked_add(steps) else {
                    self.error = Some("project revision overflow".into());
                    return None;
                };
                self.screen_exit_follow_prompt = None;
                self.screen_exit_follow_after_save = Some(PendingScreenExitFollowSave {
                    destination,
                    final_revision,
                    intermediate_revision: expansion.then(|| snapshot.revision + 1),
                });
                if expansion {
                    self.pending_expansion_commit = Some(controller.clone());
                    Some(Command::ExpandRom(RomExpansionCommand {
                        expected_revision: snapshot.revision,
                        mapper: snapshot.identity.mapper,
                        target_logical_len: 0x10_0000,
                        fill: 0xff,
                        checksum_field: snapshot.identity.internal_header_offset + 0x1c,
                    }))
                } else {
                    match prepare_commit(controller, snapshot) {
                        Ok(command) => Some(command),
                        Err(error) => {
                            self.screen_exit_follow_after_save = None;
                            self.error = Some(error);
                            None
                        }
                    }
                }
            }
            Some(1) => {
                self.screen_exit_follow_prompt = None;
                self.key = None;
                Some(Command::SelectLevel(destination))
            }
            Some(2) => {
                self.screen_exit_follow_prompt = None;
                None
            }
            _ => None,
        }
    }

    /// Mirrors Lunar Magic 3.63's four entrance-view commands. The aggregate command owns an
    /// independent check state (`DAT_005e7b0e`) and writes all three renderer flags; changing an
    /// individual flag does not recompute that aggregate state.
    pub(crate) fn toolbar_toggle_entrance_overlay(&mut self, toggle: EntranceOverlayToggle) {
        match toggle {
            EntranceOverlayToggle::All => {
                let visible = !self.entrance_overlay_visibility.all;
                self.entrance_overlay_visibility = EntranceOverlayVisibility {
                    all: visible,
                    primary: visible,
                    secondary: visible,
                    midway: visible,
                };
            }
            EntranceOverlayToggle::Primary => {
                self.entrance_overlay_visibility.primary =
                    !self.entrance_overlay_visibility.primary;
            }
            EntranceOverlayToggle::Secondary => {
                self.entrance_overlay_visibility.secondary =
                    !self.entrance_overlay_visibility.secondary;
            }
            EntranceOverlayToggle::Midway => {
                self.entrance_overlay_visibility.midway = !self.entrance_overlay_visibility.midway;
            }
        }
    }

    pub(crate) fn toolbar_place_object(&mut self) {
        self.tools_panel_visible = Some(true);
        self.placement_mode = Some(CanvasPlacementMode::Object);
        self.error = None;
    }

    pub(crate) fn toolbar_place_sprite(&mut self) {
        self.tools_panel_visible = Some(true);
        self.placement_mode = Some(CanvasPlacementMode::Sprite);
        self.error = None;
    }

    pub(crate) fn toolbar_select_all(&mut self) {
        self.apply_canvas_entity_shortcut(CanvasEntityShortcut::SelectAll);
    }

    pub(crate) fn toolbar_insert_at_pointer(&mut self, context: &egui::Context) {
        if let (Some(geometry), Some(position)) =
            (self.canvas_geometry, context.pointer_hover_pos())
            && let Some(native) = object_native_position_at_canvas(
                position,
                geometry.rect,
                geometry.cell,
                geometry.vertical,
            )
        {
            self.last_canvas_native_position = Some(native);
        }
        let Some((major, minor)) = self.last_canvas_native_position else {
            self.error = Some("Insert requires a pointer position on the level canvas".into());
            return;
        };
        let Some(geometry) = self.canvas_geometry else {
            self.error = Some("Insert requires a rendered level canvas".into());
            return;
        };
        let (column, row) = if geometry.vertical {
            (minor, major)
        } else {
            (major, minor)
        };
        let position = geometry.rect.min
            + egui::vec2(
                (column as f32 + 0.5) * geometry.cell,
                (row as f32 + 0.5) * geometry.cell,
            );
        self.apply_canvas_insert_shortcut(
            position,
            geometry.rect,
            geometry.cell,
            geometry.vertical,
        );
    }

    pub(crate) fn toolbar_delete_selection(&mut self) {
        self.apply_canvas_entity_shortcut(CanvasEntityShortcut::Remove);
    }

    pub(crate) fn toolbar_delete_all(&mut self) {
        self.toolbar_select_all();
        self.toolbar_delete_selection();
    }

    pub(crate) fn toolbar_truncate_beyond_mode_limit(
        &mut self,
    ) -> Result<(usize, usize, usize), &'static str> {
        let controller = self
            .controller
            .as_mut()
            .ok_or("no editable level is loaded")?;
        let mode = lm_profile::smw_us_v1_level_mode(controller.level().layer1.header.level_mode());
        if mode.editor_major_screens == 0 {
            return Err("the current level mode has no editable canvas");
        }
        let removed = controller.truncate_beyond_screen_limit(mode.editor_major_screens);
        self.refresh_forms_after_history();
        self.invalidate_graphics_preview();
        Ok(removed)
    }

    pub(crate) fn toolbar_edit_conditional_direct_map16(&mut self) {
        let selected = match self.selected_direct_map16_records() {
            Ok(selected) => selected,
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        let common = selected
            .first()
            .and_then(|(_, record)| record.direct_map16_condition())
            .filter(|condition| {
                selected
                    .iter()
                    .all(|(_, record)| record.direct_map16_condition() == Some(*condition))
            });
        self.conditional_direct_map16_form = Some(ConditionalDirectMap16Form {
            flag: common.map_or_else(|| "0".into(), |condition| format!("{:X}", condition.flag)),
            always_show: common.is_some_and(|condition| condition.always_show),
            remove_flag_check: false,
        });
        self.error = None;
    }

    pub(crate) fn toolbar_remap_direct_map16(&mut self) {
        if self.controller.is_none() {
            self.error = Some("Direct Map16 remapping requires an open level".into());
            return;
        }
        self.direct_map16_remap_form = Some(DirectMap16RemapForm::default());
        self.error = None;
    }

    pub(crate) fn toolbar_change_background_map16_bank(&mut self) {
        let Some(controller) = self.controller.as_ref() else {
            self.error = Some("background Map16 bank editing requires an open level".into());
            return;
        };
        let Some(descriptor) = controller.layer2_descriptor() else {
            self.error = Some(
                "this background has no installed Lunar Magic descriptor for a persistent Map16 bank"
                    .into(),
            );
            return;
        };
        self.background_map16_bank_form = Some(BackgroundMap16BankForm {
            bank: descriptor.active_bank(),
        });
        self.error = None;
    }

    pub(crate) fn toolbar_remap_background_tiles(&mut self) {
        let Some(controller) = self.controller.as_ref() else {
            self.error = Some("background tile remapping requires an open level".into());
            return;
        };
        if !matches!(
            controller.layer2(),
            Some(lm_level::NativeLayer2Data::Tilemap(_))
        ) {
            self.error = Some("the current level does not use a tilemap background".into());
            return;
        }
        self.background_tile_remap_form = Some(BackgroundTileRemapForm::default());
        self.error = None;
    }

    pub(crate) fn toolbar_toggle_properties_window(&mut self) {
        self.properties_window_open = !self.properties_window_open;
    }

    pub(crate) fn toolbar_open_manual_edit_dialog(&mut self) {
        self.manual_edit_dialog_open = true;
    }

    pub(crate) fn set_gfx_display_override(
        &mut self,
        value: crate::vanilla_map16_preview::GfxDisplayOverride,
    ) {
        if self.gfx_display_override != value {
            self.gfx_display_override = value;
            self.map16_key = None;
        }
    }

    fn selected_direct_map16_records(&self) -> Result<Vec<(usize, ObjectRecord)>, String> {
        let controller = self
            .controller
            .as_ref()
            .ok_or_else(|| "conditional Direct Map16 editing requires an open level".to_owned())?;
        let (records, indexes): (&[ObjectRecord], Vec<usize>) = match self.canvas_entity_selection {
            Some(CanvasEntitySelection::Layer1Object) => {
                let records = &controller.level().layer1.objects.records;
                let indexes = selected_indexes(&self.selected_object_group, self.selected_object);
                (records, indexes)
            }
            Some(CanvasEntitySelection::Layer2Object) => {
                let Some(lm_level::NativeLayer2Data::Objects(objects)) = controller.layer2() else {
                    return Err("the current Layer 2 is not object-backed".into());
                };
                let records = &objects.objects.records;
                let indexes = selected_indexes(
                    &self.selected_layer2_object_group,
                    self.selected_layer2_object,
                );
                (records, indexes)
            }
            Some(CanvasEntitySelection::Sprite) => {
                return Err(
                    "conditional Direct Map16 attributes cannot be applied to sprites".into(),
                );
            }
            None => return Err("select one or more Direct Map16 Access objects first".into()),
        };
        let selected: Vec<_> = indexes
            .into_iter()
            .filter_map(|index| {
                records
                    .get(index)
                    .filter(|record| record.direct_map16_fields().is_some())
                    .cloned()
                    .map(|record| (index, record))
            })
            .collect();
        if selected.is_empty() {
            Err("none of the selected objects use Direct Map16 Access".into())
        } else {
            Ok(selected)
        }
    }

    fn apply_conditional_direct_map16_form(
        &mut self,
        form: &ConditionalDirectMap16Form,
    ) -> Result<usize, String> {
        let condition = if form.remove_flag_check {
            None
        } else {
            let flag = u8::from_str_radix(form.flag.trim().trim_start_matches('$'), 16)
                .map_err(|_| "flag number must be hexadecimal $00–$7F".to_owned())?;
            if flag > 0x7f {
                return Err("flag number must be hexadecimal $00–$7F".into());
            }
            Some(lm_level::DirectMap16Condition {
                flag,
                always_show: form.always_show,
            })
        };
        let selected = self.selected_direct_map16_records()?;
        let mut edits = Vec::new();
        for (index, mut record) in selected {
            if record.direct_map16_condition() != condition {
                record
                    .set_direct_map16_condition(condition)
                    .map_err(|error| error.to_string())?;
                edits.push(ObjectEdit::Replace { index, record });
            }
        }
        if edits.is_empty() {
            return Ok(0);
        }
        let changed = edits.len();
        match self.canvas_entity_selection {
            Some(CanvasEntitySelection::Layer1Object) => {
                self.apply_object_result(Ok(NativeLevelEdit::Objects(edits)))
            }
            Some(CanvasEntitySelection::Layer2Object) => self.apply_layer2_object_result(Ok(edits)),
            Some(CanvasEntitySelection::Sprite) | None => unreachable!(),
        }
        if self.error.is_some() {
            Err(self.error.clone().unwrap_or_default())
        } else {
            Ok(changed)
        }
    }

    pub(crate) fn toolbar_escape(&mut self) {
        self.placement_mode = None;
        self.clear_canvas_entity_selection();
        self.error = None;
    }

    fn activate_canvas_pan_tool(&mut self) {
        self.canvas_pan_mode = true;
        self.placement_mode = None;
        self.clear_canvas_entity_selection();
    }

    fn clear_canvas_entity_selection(&mut self) {
        self.canvas_entity_selection = None;
        self.selected_object_group.clear();
        self.selected_layer2_object_group.clear();
        self.selected_sprite_group.clear();
        self.dragging_object = None;
        self.dragging_layer2_object = None;
        self.dragging_sprite = None;
        self.resizing_object = None;
        self.resizing_layer2_object = None;
        self.object_group_drag = None;
        self.secondary_duplicate_drag = false;
    }

    pub(crate) fn toolbar_edit_layer1(&mut self) {
        self.tools_panel_visible = Some(true);
        self.placement_mode = None;
        let selected = self.controller.as_ref().and_then(|controller| {
            controller
                .level()
                .layer1
                .objects
                .native_placements()
                .into_iter()
                .map(|placement| placement.record_index)
                .find(|index| *index == self.selected_object)
                .or_else(|| {
                    controller
                        .level()
                        .layer1
                        .objects
                        .native_placements()
                        .first()
                        .map(|placement| placement.record_index)
                })
        });
        self.selected_object_group.clear();
        if let Some(selected) = selected {
            self.selected_object = selected;
            self.selected_object_group.push(selected);
            self.canvas_entity_selection = Some(CanvasEntitySelection::Layer1Object);
            self.reload_object_form();
        } else {
            self.canvas_entity_selection = None;
        }
        self.error = None;
    }

    pub(crate) fn toolbar_edit_layer2(&mut self) {
        self.tools_panel_visible = Some(true);
        self.placement_mode = None;
        let selected = self.controller.as_ref().and_then(|controller| {
            let lm_level::NativeLayer2Data::Objects(layer2) = controller.layer2()? else {
                return None;
            };
            layer2
                .objects
                .native_placements()
                .into_iter()
                .map(|placement| placement.record_index)
                .find(|index| *index == self.selected_layer2_object)
                .or_else(|| {
                    layer2
                        .objects
                        .native_placements()
                        .first()
                        .map(|placement| placement.record_index)
                })
        });
        self.selected_layer2_object_group.clear();
        if let Some(selected) = selected {
            self.selected_layer2_object = selected;
            self.selected_layer2_object_group.push(selected);
            self.canvas_entity_selection = Some(CanvasEntitySelection::Layer2Object);
            self.reload_layer2_object_form();
        } else {
            self.canvas_entity_selection = None;
        }
        self.error = None;
    }

    pub(crate) fn toolbar_edit_sprites(&mut self) {
        self.tools_panel_visible = Some(true);
        self.placement_mode = None;
        let selected = self.controller.as_ref().and_then(|controller| {
            controller
                .level()
                .sprites
                .native_placements()
                .into_iter()
                .map(|placement| placement.token_index)
                .find(|index| *index == self.selected_sprite)
                .or_else(|| {
                    controller
                        .level()
                        .sprites
                        .native_placements()
                        .first()
                        .map(|placement| placement.token_index)
                })
        });
        self.selected_sprite_group.clear();
        if let Some(selected) = selected {
            self.selected_sprite = selected;
            self.selected_sprite_group.push(selected);
            self.canvas_entity_selection = Some(CanvasEntitySelection::Sprite);
            if let Some(controller) = self.controller.as_ref() {
                self.sprite_form = SpriteForm::from_token(
                    controller.level().sprites.header,
                    controller.level().sprites.tokens.get(selected),
                );
            }
        } else {
            self.canvas_entity_selection = None;
        }
        self.error = None;
    }

    pub(crate) fn toolbar_copy_selection(&mut self) -> Result<String, String> {
        let selection = self
            .canvas_entity_selection
            .ok_or_else(|| "Copy requires an object or sprite canvas selection".to_owned())?;
        let controller = self
            .controller
            .as_ref()
            .ok_or_else(|| "level controller is unavailable".to_owned())?;
        match selection {
            CanvasEntitySelection::Layer1Object => {
                let indexes = selected_indexes(&self.selected_object_group, self.selected_object);
                let records = indexes
                    .into_iter()
                    .map(|index| {
                        controller
                            .level()
                            .layer1
                            .objects
                            .records
                            .get(index)
                            .cloned()
                            .ok_or_else(|| {
                                format!("selected Layer 1 object {index} is unavailable")
                            })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                crate::native_clipboard::encode_level_objects(&records)
            }
            CanvasEntitySelection::Layer2Object => {
                let lm_level::NativeLayer2Data::Objects(layer2) = controller
                    .layer2()
                    .ok_or_else(|| "the current level has no Layer 2 data".to_owned())?
                else {
                    return Err("the current level does not use object-backed Layer 2".into());
                };
                let indexes = selected_indexes(
                    &self.selected_layer2_object_group,
                    self.selected_layer2_object,
                );
                let records = indexes
                    .into_iter()
                    .map(|index| {
                        layer2.objects.records.get(index).cloned().ok_or_else(|| {
                            format!("selected Layer 2 object {index} is unavailable")
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                crate::native_clipboard::encode_level_objects(&records)
            }
            CanvasEntitySelection::Sprite => {
                let indexes = selected_indexes(&self.selected_sprite_group, self.selected_sprite);
                let records = indexes
                    .into_iter()
                    .map(|index| match controller.level().sprites.tokens.get(index) {
                        Some(SpriteToken::Record(record)) => Ok(record.clone()),
                        Some(SpriteToken::Screen(_) | SpriteToken::Control(_)) => Err(format!(
                            "selected sprite token {index} is not a sprite record"
                        )),
                        None => Err(format!("selected sprite token {index} is unavailable")),
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                crate::native_clipboard::encode_level_sprites(&records)
            }
        }
    }

    /// Clones the active Layer 1 object or sprite selection into Lunar Magic's custom-collection
    /// coordinate space. The selected group is rebased to its native anchor through the same
    /// relocation engines used by canvas dragging, so screen boundaries, vertical levels, and
    /// extension bytes retain their canonical encodings.
    pub(crate) fn custom_collection_selection(&self) -> Result<CustomCollectionSelection, String> {
        let selection = self
            .canvas_entity_selection
            .ok_or_else(|| "Nothing selected or couldn't open file.".to_owned())?;
        let controller = self
            .controller
            .as_ref()
            .ok_or_else(|| "Nothing selected or couldn't open file.".to_owned())?;
        let vertical = controller.level().layer1.header.is_vertical();
        match selection {
            CanvasEntitySelection::Layer1Object => {
                let selected = selected_indexes(&self.selected_object_group, self.selected_object);
                let stream = &controller.level().layer1.objects;
                let placements = stream.native_placements_for_orientation(vertical);
                let selected_placements = placements
                    .iter()
                    .filter(|placement| selected.contains(&placement.record_index))
                    .collect::<Vec<_>>();
                let anchor_major = selected_placements
                    .iter()
                    .map(|placement| placement.major)
                    .min()
                    .ok_or_else(|| "Nothing selected or couldn't open file.".to_owned())?;
                let anchor_minor = selected_placements
                    .iter()
                    .map(|placement| placement.minor)
                    .min()
                    .ok_or_else(|| "Nothing selected or couldn't open file.".to_owned())?;
                let records = selected
                    .into_iter()
                    .map(|index| {
                        let placement = placements
                            .iter()
                            .find(|placement| placement.record_index == index)
                            .ok_or_else(|| "Nothing selected or couldn't open file.".to_owned())?;
                        let relative_major = placement.major - anchor_major;
                        let relative_minor = placement.minor - anchor_minor;
                        if relative_major > 0x0f || relative_minor > 0x1f {
                            return Err("Nothing selected or couldn't open file.".to_owned());
                        }
                        let mut record =
                            stream.records.get(index).cloned().ok_or_else(|| {
                                "Nothing selected or couldn't open file.".to_owned()
                            })?;
                        record
                            .set_coordinate_nibbles(ObjectCoordinateNibbles {
                                first: relative_minor & 0x0f,
                                second: relative_major.to_le_bytes()[0],
                            })
                            .and_then(|()| {
                                record.set_perpendicular_high_coordinate(relative_minor >= 0x10)
                            })
                            .map_err(|_| "Nothing selected or couldn't open file.".to_owned())?;
                        Ok(record)
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(CustomCollectionSelection::Objects(records))
            }
            CanvasEntitySelection::Sprite => {
                let selected = selected_indexes(&self.selected_sprite_group, self.selected_sprite);
                let stream = &controller.level().sprites;
                let placements = stream.native_placements();
                let selected_placements = placements
                    .iter()
                    .filter(|placement| selected.contains(&placement.token_index))
                    .collect::<Vec<_>>();
                let anchor_major = selected_placements
                    .iter()
                    .map(|placement| placement.major)
                    .min()
                    .ok_or_else(|| "Nothing selected or couldn't open file.".to_owned())?;
                let anchor_minor = selected_placements
                    .iter()
                    .map(|placement| placement.minor)
                    .min()
                    .ok_or_else(|| "Nothing selected or couldn't open file.".to_owned())?;
                let records = selected
                    .into_iter()
                    .map(|index| {
                        let placement = placements
                            .iter()
                            .find(|placement| placement.token_index == index)
                            .ok_or_else(|| "Nothing selected or couldn't open file.".to_owned())?;
                        let relative_major = placement.major - anchor_major;
                        let relative_minor = placement.minor - anchor_minor;
                        if relative_major > 0x1ff || relative_minor > 0x1f {
                            return Err("Nothing selected or couldn't open file.".to_owned());
                        }
                        let Some(SpriteToken::Record(mut record)) =
                            stream.tokens.get(index).cloned()
                        else {
                            return Err("Nothing selected or couldn't open file.".to_owned());
                        };
                        let mut fields = record
                            .native_fields()
                            .map_err(|_| "Nothing selected or couldn't open file.".to_owned())?;
                        fields.screen = (relative_major / 16).to_le_bytes()[0];
                        fields.x = (relative_major % 16).to_le_bytes()[0];
                        fields.y_low = relative_minor.to_le_bytes()[0];
                        record
                            .set_native_fields(fields, controller.sprite_lengths())
                            .map_err(|_| "Nothing selected or couldn't open file.".to_owned())?;
                        Ok(record)
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(CustomCollectionSelection::Sprites(
                    records,
                    controller.sprite_lengths().clone(),
                ))
            }
            CanvasEntitySelection::Layer2Object => {
                Err("Nothing selected or couldn't open file.".to_owned())
            }
        }
    }

    pub(crate) fn toolbar_cut_selection(&mut self) -> Result<String, String> {
        let text = self.toolbar_copy_selection()?;
        self.toolbar_delete_selection();
        if let Some(error) = self.error.clone() {
            return Err(error);
        }
        Ok(text)
    }

    pub(crate) fn toolbar_request_paste(&mut self, context: &egui::Context) {
        self.paste_target = match self.canvas_entity_selection {
            Some(CanvasEntitySelection::Layer1Object) => Some(EntityPasteTarget::Object),
            Some(CanvasEntitySelection::Layer2Object) => Some(EntityPasteTarget::Layer2Object),
            Some(CanvasEntitySelection::Sprite) => Some(EntityPasteTarget::Sprite),
            None => {
                self.error =
                    Some("Paste requires an active object or sprite editing domain".into());
                return;
            }
        };
        self.error = None;
        context.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
    }

    /// Moves the active selection in screen-space tiles. Vertical levels swap the native stream's
    /// major/minor axes, but Lunar Magic's coordinate commands remain X/Y oriented.
    pub(crate) fn toolbar_nudge_selection(&mut self, x_delta: i32, y_delta: i32) {
        let Some(domain) = self.canvas_entity_selection else {
            self.error =
                Some("Coordinate adjustment requires an object or sprite selection".into());
            return;
        };
        let Some(controller) = self.controller.as_ref() else {
            self.error = Some("level controller is unavailable".into());
            return;
        };
        let vertical =
            lm_profile::smw_us_v1_level_mode(controller.level().layer1.header.level_mode())
                .vertical;
        let (major_delta, minor_delta) = screen_nudge_delta(vertical, x_delta, y_delta);
        if major_delta == 0 && minor_delta == 0 {
            return;
        }
        match domain {
            CanvasEntitySelection::Layer1Object => {
                let selected = selected_indexes(&self.selected_object_group, self.selected_object);
                self.relocate_selected_objects(domain, selected, major_delta, minor_delta);
            }
            CanvasEntitySelection::Layer2Object => {
                let selected = selected_indexes(
                    &self.selected_layer2_object_group,
                    self.selected_layer2_object,
                );
                self.relocate_selected_objects(domain, selected, major_delta, minor_delta);
            }
            CanvasEntitySelection::Sprite => {
                let selected = selected_indexes(&self.selected_sprite_group, self.selected_sprite);
                let controller = self
                    .controller
                    .as_mut()
                    .expect("controller presence checked above");
                let mut predicted = controller.level().sprites.clone();
                let moved = match predicted.relocate_record_group(
                    &selected,
                    major_delta,
                    minor_delta,
                    vertical,
                    controller.sprite_lengths(),
                ) {
                    Ok(moved) => moved,
                    Err(error) => {
                        self.error = Some(error.to_string());
                        return;
                    }
                };
                let result = controller.apply_edits(&[NativeLevelEdit::RelocateSpriteGroup {
                    selected: selected.clone(),
                    major_delta,
                    minor_delta,
                }]);
                match result {
                    Ok(()) => {
                        self.selected_sprite_group = moved;
                        self.selected_sprite = self.selected_sprite_group[0];
                        if let Some(controller) = self.controller.as_ref() {
                            self.sprite_form = SpriteForm::from_token(
                                controller.level().sprites.header,
                                controller.level().sprites.tokens.get(self.selected_sprite),
                            );
                        }
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
        }
    }

    fn duplicate_selection_to_next_screen(&mut self) {
        let Some(domain) = self.canvas_entity_selection else {
            self.error = Some("Duplication requires an object or sprite selection".into());
            return;
        };
        let Some(controller) = self.controller.as_mut() else {
            self.error = Some("level controller is unavailable".into());
            return;
        };
        const MAJOR_DELTA: i32 = 16;
        match domain {
            CanvasEntitySelection::Layer1Object => {
                let selected = selected_indexes(&self.selected_object_group, self.selected_object);
                let mut predicted = controller.level().layer1.objects.clone();
                let clones =
                    match predicted.duplicate_ordinary_object_group(&selected, MAJOR_DELTA, 0) {
                        Ok(clones) => clones,
                        Err(error) => {
                            self.error = Some(error.to_string());
                            return;
                        }
                    };
                let result = controller.apply_edits(&[NativeLevelEdit::Objects(vec![
                    ObjectEdit::DuplicateOrdinaryGroup {
                        selected,
                        major_delta: MAJOR_DELTA,
                        minor_delta: 0,
                    },
                ])]);
                match result {
                    Ok(()) => {
                        self.selected_object_group = clones;
                        self.selected_object = self.selected_object_group[0];
                        self.reload_object_form();
                        self.canvas_navigation_screen =
                            self.canvas_navigation_screen.saturating_add(1).min(31);
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
            CanvasEntitySelection::Layer2Object => {
                let selected = selected_indexes(
                    &self.selected_layer2_object_group,
                    self.selected_layer2_object,
                );
                let Some(lm_level::NativeLayer2Data::Objects(layer2)) = controller.layer2() else {
                    self.error =
                        Some("the current level does not use object-backed Layer 2".into());
                    return;
                };
                let mut predicted = layer2.objects.clone();
                let clones =
                    match predicted.duplicate_ordinary_object_group(&selected, MAJOR_DELTA, 0) {
                        Ok(clones) => clones,
                        Err(error) => {
                            self.error = Some(error.to_string());
                            return;
                        }
                    };
                match controller.apply_layer2_object_edits(&[ObjectEdit::DuplicateOrdinaryGroup {
                    selected,
                    major_delta: MAJOR_DELTA,
                    minor_delta: 0,
                }]) {
                    Ok(()) => {
                        self.selected_layer2_object_group = clones;
                        self.selected_layer2_object = self.selected_layer2_object_group[0];
                        self.reload_layer2_object_form();
                        self.canvas_navigation_screen =
                            self.canvas_navigation_screen.saturating_add(1).min(31);
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
            CanvasEntitySelection::Sprite => {
                let selected = selected_indexes(&self.selected_sprite_group, self.selected_sprite);
                let vertical =
                    lm_profile::smw_us_v1_level_mode(controller.level().layer1.header.level_mode())
                        .vertical;
                let mut predicted = controller.level().sprites.clone();
                let clones = match predicted.duplicate_record_group(
                    &selected,
                    MAJOR_DELTA,
                    0,
                    vertical,
                    controller.sprite_lengths(),
                ) {
                    Ok(clones) => clones,
                    Err(error) => {
                        self.error = Some(error.to_string());
                        return;
                    }
                };
                match controller.apply_edits(&[NativeLevelEdit::DuplicateSpriteGroup {
                    selected,
                    major_delta: MAJOR_DELTA,
                    minor_delta: 0,
                }]) {
                    Ok(()) => {
                        self.selected_sprite_group = clones;
                        self.selected_sprite = self.selected_sprite_group[0];
                        self.sprite_form = SpriteForm::from_token(
                            controller.level().sprites.header,
                            controller.level().sprites.tokens.get(self.selected_sprite),
                        );
                        self.canvas_navigation_screen =
                            self.canvas_navigation_screen.saturating_add(1).min(31);
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
        }
    }

    fn relocate_selected_objects(
        &mut self,
        domain: CanvasEntitySelection,
        selected: Vec<usize>,
        major_delta: i32,
        minor_delta: i32,
    ) {
        let allow_fragmentation = self.allow_fragmentation();
        let edit = ObjectEdit::RelocateOrdinaryGroup {
            selected: selected.clone(),
            major_delta,
            minor_delta,
            allow_fragmentation,
        };
        let controller = self
            .controller
            .as_mut()
            .expect("toolbar nudge requires a loaded controller");
        let moved = match domain {
            CanvasEntitySelection::Layer1Object => {
                let mut predicted = controller.level().layer1.objects.clone();
                predicted.relocate_ordinary_object_group_with_fragmentation(
                    &selected,
                    major_delta,
                    minor_delta,
                    allow_fragmentation,
                )
            }
            CanvasEntitySelection::Layer2Object => {
                let Some(lm_level::NativeLayer2Data::Objects(layer2)) = controller.layer2() else {
                    self.error =
                        Some("the current level does not use object-backed Layer 2".into());
                    return;
                };
                let mut predicted = layer2.objects.clone();
                predicted.relocate_ordinary_object_group_with_fragmentation(
                    &selected,
                    major_delta,
                    minor_delta,
                    allow_fragmentation,
                )
            }
            CanvasEntitySelection::Sprite => unreachable!("sprite nudge has a dedicated edit"),
        };
        let moved = match moved {
            Ok(moved) => moved,
            Err(error) => {
                self.error = Some(error.to_string());
                return;
            }
        };
        let result = match domain {
            CanvasEntitySelection::Layer1Object => {
                controller.apply_edits(&[NativeLevelEdit::Objects(vec![edit])])
            }
            CanvasEntitySelection::Layer2Object => controller.apply_layer2_object_edits(&[edit]),
            CanvasEntitySelection::Sprite => unreachable!("sprite nudge has a dedicated edit"),
        };
        match result {
            Ok(()) => {
                match domain {
                    CanvasEntitySelection::Layer1Object => {
                        self.selected_object_group = moved;
                        self.selected_object = self.selected_object_group[0];
                        self.reload_object_form();
                    }
                    CanvasEntitySelection::Layer2Object => {
                        self.selected_layer2_object_group = moved;
                        self.selected_layer2_object = self.selected_layer2_object_group[0];
                        self.reload_layer2_object_form();
                    }
                    CanvasEntitySelection::Sprite => unreachable!(),
                }
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// Applies Lunar Magic's legacy Increase/Decrease Z Order operation: one stable creation-order
    /// step, independent of overlap. The newer forward/back commands use different overlap-aware
    /// semantics and intentionally do not route here.
    pub(crate) fn toolbar_z_order_step(&mut self, increase: bool) {
        let Some(domain) = self.canvas_entity_selection else {
            self.error = Some("Z-order adjustment requires an object or sprite selection".into());
            return;
        };
        let allow_fragmentation = self.allow_fragmentation();
        let Some(controller) = self.controller.as_mut() else {
            self.error = Some("level controller is unavailable".into());
            return;
        };
        match domain {
            CanvasEntitySelection::Layer1Object => {
                let selected = selected_indexes(&self.selected_object_group, self.selected_object);
                let mut predicted = controller.level().layer1.objects.clone();
                let moved = predicted.adjust_ordinary_object_z_order_with_fragmentation(
                    &selected,
                    increase,
                    allow_fragmentation,
                );
                let moved = match moved {
                    Ok(moved) => moved,
                    Err(error) => {
                        self.error = Some(error.to_string());
                        return;
                    }
                };
                match controller.apply_edits(&[NativeLevelEdit::Objects(vec![
                    ObjectEdit::AdjustOrdinaryZOrder {
                        selected,
                        increase,
                        allow_fragmentation,
                    },
                ])]) {
                    Ok(()) => {
                        self.selected_object_group = moved;
                        self.selected_object = self.selected_object_group[0];
                        self.reload_object_form();
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
            CanvasEntitySelection::Layer2Object => {
                let selected = selected_indexes(
                    &self.selected_layer2_object_group,
                    self.selected_layer2_object,
                );
                let Some(lm_level::NativeLayer2Data::Objects(layer2)) = controller.layer2() else {
                    self.error =
                        Some("the current level does not use object-backed Layer 2".into());
                    return;
                };
                let mut predicted = layer2.objects.clone();
                let moved = match predicted.adjust_ordinary_object_z_order_with_fragmentation(
                    &selected,
                    increase,
                    allow_fragmentation,
                ) {
                    Ok(moved) => moved,
                    Err(error) => {
                        self.error = Some(error.to_string());
                        return;
                    }
                };
                match controller.apply_layer2_object_edits(&[ObjectEdit::AdjustOrdinaryZOrder {
                    selected,
                    increase,
                    allow_fragmentation,
                }]) {
                    Ok(()) => {
                        self.selected_layer2_object_group = moved;
                        self.selected_layer2_object = self.selected_layer2_object_group[0];
                        self.reload_layer2_object_form();
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
            CanvasEntitySelection::Sprite => {
                let selected = selected_indexes(&self.selected_sprite_group, self.selected_sprite);
                let vertical =
                    lm_profile::smw_us_v1_level_mode(controller.level().layer1.header.level_mode())
                        .vertical;
                let mut predicted = controller.level().sprites.clone();
                let moved = match predicted.adjust_record_z_order(&selected, increase, vertical) {
                    Ok(moved) => moved,
                    Err(error) => {
                        self.error = Some(error.to_string());
                        return;
                    }
                };
                match controller
                    .apply_edits(&[NativeLevelEdit::AdjustSpriteZOrder { selected, increase }])
                {
                    Ok(()) => {
                        self.selected_sprite_group = moved;
                        self.selected_sprite = self.selected_sprite_group[0];
                        self.sprite_form = SpriteForm::from_token(
                            controller.level().sprites.header,
                            controller.level().sprites.tokens.get(self.selected_sprite),
                        );
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
        }
    }

    pub(crate) fn toolbar_overlap_z_order(&mut self, traversal: ZOrderTraversal) {
        let Some(domain) = self.canvas_entity_selection else {
            self.error = Some("Z-order adjustment requires an object or sprite selection".into());
            return;
        };
        let allow_fragmentation = self.allow_fragmentation();
        let Some(controller) = self.controller.as_mut() else {
            self.error = Some("level controller is unavailable".into());
            return;
        };
        match domain {
            CanvasEntitySelection::Layer1Object | CanvasEntitySelection::Layer2Object => {
                let (selected, bounds, stream) = match domain {
                    CanvasEntitySelection::Layer1Object => (
                        selected_indexes(&self.selected_object_group, self.selected_object),
                        &self.layer1_z_order_bounds,
                        &controller.level().layer1.objects,
                    ),
                    CanvasEntitySelection::Layer2Object => {
                        let Some(lm_level::NativeLayer2Data::Objects(layer2)) = controller.layer2()
                        else {
                            self.error =
                                Some("the current level does not use object-backed Layer 2".into());
                            return;
                        };
                        (
                            selected_indexes(
                                &self.selected_layer2_object_group,
                                self.selected_layer2_object,
                            ),
                            &self.layer2_z_order_bounds,
                            &layer2.objects,
                        )
                    }
                    CanvasEntitySelection::Sprite => unreachable!(),
                };
                let placements = stream.native_placements();
                let screen_by_record = placements
                    .iter()
                    .map(|placement| (placement.record_index, placement.screen))
                    .collect::<HashMap<_, _>>();
                let order = placements
                    .into_iter()
                    .map(|placement| placement.record_index)
                    .collect::<Vec<_>>();
                let reordered = match overlap_z_order_permutation(
                    &order,
                    &selected,
                    bounds,
                    traversal,
                    |left, right| {
                        allow_fragmentation
                            || screen_by_record.get(left) == screen_by_record.get(right)
                    },
                ) {
                    Ok(reordered) => reordered,
                    Err(error) => {
                        self.error = Some(error);
                        return;
                    }
                };
                if reordered == order {
                    self.error = None;
                    return;
                }
                let mut predicted = stream.clone();
                let moved = match predicted.reorder_ordinary_objects_with_fragmentation(
                    &reordered,
                    &selected,
                    allow_fragmentation,
                ) {
                    Ok(moved) => moved,
                    Err(error) => {
                        self.error = Some(error.to_string());
                        return;
                    }
                };
                let edit = ObjectEdit::ReorderOrdinaryZOrder {
                    order: reordered,
                    selected,
                    allow_fragmentation,
                };
                let result = match domain {
                    CanvasEntitySelection::Layer1Object => {
                        controller.apply_edits(&[NativeLevelEdit::Objects(vec![edit])])
                    }
                    CanvasEntitySelection::Layer2Object => {
                        controller.apply_layer2_object_edits(&[edit])
                    }
                    CanvasEntitySelection::Sprite => unreachable!(),
                };
                match result {
                    Ok(()) => {
                        match domain {
                            CanvasEntitySelection::Layer1Object => {
                                self.selected_object_group = moved;
                                self.selected_object = self.selected_object_group[0];
                                self.reload_object_form();
                            }
                            CanvasEntitySelection::Layer2Object => {
                                self.selected_layer2_object_group = moved;
                                self.selected_layer2_object = self.selected_layer2_object_group[0];
                                self.reload_layer2_object_form();
                            }
                            CanvasEntitySelection::Sprite => unreachable!(),
                        }
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
            CanvasEntitySelection::Sprite => {
                let selected = selected_indexes(&self.selected_sprite_group, self.selected_sprite);
                let vertical =
                    lm_profile::smw_us_v1_level_mode(controller.level().layer1.header.level_mode())
                        .vertical;
                let expanded = controller.level().sprites.expanded;
                let placements = controller.level().sprites.native_placements();
                let groups = placements
                    .iter()
                    .map(|placement| {
                        (
                            placement.token_index,
                            (
                                placement.screen,
                                if expanded { placement.minor / 32 } else { 0 },
                                if expanded && vertical {
                                    placement.minor & 0x0f
                                } else {
                                    0
                                },
                            ),
                        )
                    })
                    .collect::<HashMap<_, _>>();
                let order = placements
                    .iter()
                    .map(|placement| placement.token_index)
                    .collect::<Vec<_>>();
                let reordered = match overlap_z_order_permutation(
                    &order,
                    &selected,
                    &self.sprite_z_order_bounds,
                    traversal,
                    |left, right| groups.get(left) == groups.get(right),
                ) {
                    Ok(reordered) => reordered,
                    Err(error) => {
                        self.error = Some(error);
                        return;
                    }
                };
                if reordered == order {
                    self.error = None;
                    return;
                }
                let mut predicted = controller.level().sprites.clone();
                let moved =
                    match predicted.reorder_records_for_z_order(&reordered, &selected, vertical) {
                        Ok(moved) => moved,
                        Err(error) => {
                            self.error = Some(error.to_string());
                            return;
                        }
                    };
                match controller.apply_edits(&[NativeLevelEdit::ReorderSpriteZOrder {
                    order: reordered,
                    selected,
                }]) {
                    Ok(()) => {
                        self.selected_sprite_group = moved;
                        self.selected_sprite = self.selected_sprite_group[0];
                        self.sprite_form = SpriteForm::from_token(
                            controller.level().sprites.header,
                            controller.level().sprites.tokens.get(self.selected_sprite),
                        );
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
        }
    }

    pub(crate) fn toolbar_zoom_filter_toggle(&mut self) {
        self.zoom_filter = Some(!self.zoom_filter());
        self.invalidate_graphics_preview();
    }

    fn toolbar_zoom_set(&mut self, percent: u16) {
        let percent = clamp_canvas_zoom(percent);
        self.canvas_zoom_percent = Some(percent);
        if percent != 100 {
            self.canvas_previous_zoom_percent = Some(percent);
        }
    }

    fn show_zoom_popup(&mut self, context: &egui::Context, catalog: Option<&LocalizationCatalog>) {
        if !self.zoom_popup_open {
            return;
        }
        let mut open = true;
        let mut selected = None;
        let mut delta = 0_i16;
        let mut toggle_filter = false;
        let filter_enabled = self.zoom_filter();
        egui::Window::new(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelZoomTitle,
        ))
        .id(egui::Id::new("lunar-magic-level-zoom-popup"))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(context, |ui| {
            for percent in ROM_LEVEL_CANVAS_ZOOM_MENU {
                if ui
                    .selectable_label(self.canvas_zoom_percent() == percent, format!("{percent}%"))
                    .clicked()
                {
                    selected = Some(percent);
                }
            }
            ui.separator();
            if ui
                .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelZoomIn))
                .clicked()
            {
                delta = i16::try_from(ROM_LEVEL_CANVAS_ZOOM_STEP).unwrap_or(100);
            }
            if ui
                .button(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelZoomOut,
                ))
                .clicked()
            {
                delta = -i16::try_from(ROM_LEVEL_CANVAS_ZOOM_STEP).unwrap_or(100);
            }
            ui.separator();
            let mut filter = filter_enabled;
            if ui
                .checkbox(
                    &mut filter,
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelZoomFilter),
                )
                .clicked()
            {
                toggle_filter = true;
            }
        });
        if let Some(percent) = selected {
            self.toolbar_zoom_set(percent);
            open = false;
        } else if delta != 0 {
            self.toolbar_zoom_adjust(delta);
            open = false;
        }
        if toggle_filter {
            self.toolbar_zoom_filter_toggle();
            open = false;
        }
        self.zoom_popup_open = open;
    }

    fn show_conditional_direct_map16_dialog(
        &mut self,
        context: &egui::Context,
        catalog: Option<&LocalizationCatalog>,
    ) {
        let Some(mut form) = self.conditional_direct_map16_form.take() else {
            return;
        };
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        egui::Window::new(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelConditionalMap16Title,
        ))
        .id(egui::Id::new("conditional-direct-map16-dialog"))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(context, |ui| {
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelConditionalMap16RuntimeFlag,
            ));
            ui.add_enabled(
                !form.remove_flag_check,
                egui::TextEdit::singleline(&mut form.flag).desired_width(80.0),
            );
            ui.add_enabled(
                !form.remove_flag_check,
                egui::Checkbox::new(
                    &mut form.always_show,
                    vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelConditionalMap16AlwaysShow,
                    ),
                ),
            );
            ui.checkbox(
                &mut form.remove_flag_check,
                vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelConditionalMap16RemoveFlag,
                ),
            );
            ui.horizontal(|ui| {
                apply = ui
                    .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelApply))
                    .clicked();
                cancel = ui
                    .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelCancel))
                    .clicked();
            });
        });
        if apply {
            match self.apply_conditional_direct_map16_form(&form) {
                Ok(changed) => {
                    self.error = Some(format!(
                        "Changed {changed} Direct Map16 Access object{}.",
                        if changed == 1 { "" } else { "s" }
                    ));
                    open = false;
                }
                Err(error) => self.error = Some(error),
            }
        }
        if cancel {
            open = false;
        }
        if open {
            self.conditional_direct_map16_form = Some(form);
        }
    }

    fn show_direct_map16_remap_dialog(
        &mut self,
        context: &egui::Context,
        catalog: Option<&LocalizationCatalog>,
    ) {
        let Some(mut form) = self.direct_map16_remap_form.take() else {
            return;
        };
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        egui::Window::new(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelDirectMap16RemapTitle,
        ))
        .id(egui::Id::new("direct-map16-remap-dialog"))
        .collapsible(false)
        .default_width(460.0)
        .open(&mut open)
        .show(context, |ui| {
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelHexSourceDestinationPairs,
            ));
            ui.add(
                egui::TextEdit::multiline(&mut form.script)
                    .desired_rows(8)
                    .hint_text("100-10F,M200\nR300-311,M400\n500,+20"),
            );
            ui.small(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelDirectMap16RemapHelp,
            ));
            ui.horizontal(|ui| {
                apply = ui
                    .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelApply))
                    .clicked();
                cancel = ui
                    .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelCancel))
                    .clicked();
            });
        });
        if apply {
            let result = lm_level::DirectMap16RemapProgram::parse(&form.script)
                .map_err(|error| error.to_string())
                .and_then(|program| {
                    self.controller
                        .as_mut()
                        .ok_or_else(|| "level controller is unavailable".to_owned())?
                        .remap_direct_map16_objects(&program)
                        .map_err(|error| error.to_string())
                });
            match result {
                Ok(0) => {
                    self.error = Some("No Direct Map16 Access objects matched the pattern.".into());
                    open = false;
                }
                Ok(changed) => {
                    self.reload_object_form();
                    self.reload_layer2_object_form();
                    self.error = Some(format!(
                        "Changed {changed} Direct Map16 Access object{}.",
                        if changed == 1 { "" } else { "s" }
                    ));
                    open = false;
                }
                Err(error) => self.error = Some(error),
            }
        }
        if cancel {
            open = false;
        }
        if open {
            self.direct_map16_remap_form = Some(form);
        }
    }

    fn show_background_map16_bank_dialog(
        &mut self,
        context: &egui::Context,
        catalog: Option<&LocalizationCatalog>,
    ) {
        let Some(mut form) = self.background_map16_bank_form.take() else {
            return;
        };
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        egui::Window::new(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelBackgroundMap16BankTitle,
        ))
        .id(egui::Id::new("background-map16-bank-dialog"))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(context, |ui| {
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelBackgroundMap16BankHelp,
            ));
            ui.horizontal(|ui| {
                ui.label(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelBank));
                ui.add(
                    egui::DragValue::new(&mut form.bank)
                        .range(0..=7)
                        .hexadecimal(1, false, true),
                );
                ui.label(format!(
                    "pages ${:02X}-${:02X}",
                    0x40 + u16::from(form.bank) * 0x10,
                    0x4f + u16::from(form.bank) * 0x10
                ));
            });
            ui.horizontal(|ui| {
                apply = ui
                    .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelOk))
                    .clicked();
                cancel = ui
                    .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelCancel))
                    .clicked();
            });
        });
        if apply {
            match self
                .controller
                .as_mut()
                .ok_or_else(|| "level controller is unavailable".to_owned())
                .and_then(|controller| {
                    controller
                        .set_layer2_map16_bank(form.bank)
                        .map_err(|error| error.to_string())
                }) {
                Ok(()) => {
                    self.map16_key = None;
                    self.error = Some(format!(
                        "Background Map16 bank changed to ${:X}.",
                        form.bank
                    ));
                    open = false;
                }
                Err(error) => self.error = Some(error),
            }
        }
        if cancel {
            open = false;
        }
        if open {
            self.background_map16_bank_form = Some(form);
        }
    }

    fn show_background_tile_remap_dialog(
        &mut self,
        context: &egui::Context,
        catalog: Option<&LocalizationCatalog>,
    ) {
        let Some(mut form) = self.background_tile_remap_form.take() else {
            return;
        };
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        egui::Window::new(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelBackgroundTileRemapTitle,
        ))
        .id(egui::Id::new("background-tile-remap-dialog"))
        .collapsible(false)
        .default_width(500.0)
        .open(&mut open)
        .show(context, |ui| {
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelHexSourceDestinationPairs,
            ));
            ui.add(
                egui::TextEdit::multiline(&mut form.script)
                    .desired_rows(9)
                    .hint_text("100,25\n100-101,+25\n100-101,M125\nR100-111,M25"),
            );
            ui.horizontal(|ui| {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelBackgroundTileOffset,
                ));
                ui.add(
                    egui::DragValue::new(&mut form.global_offset)
                        .range(-0x7fff..=0x7fff)
                        .hexadecimal(4, true, true),
                );
            });
            ui.small(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelBackgroundTileRemapHelp,
            ));
            ui.horizontal(|ui| {
                apply = ui
                    .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelApply))
                    .clicked();
                cancel = ui
                    .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelCancel))
                    .clicked();
            });
        });
        if apply {
            let result = self
                .controller
                .as_mut()
                .ok_or_else(|| "level controller is unavailable".to_owned())
                .and_then(|controller| {
                    controller
                        .remap_layer2_tilemap(&form.script, form.global_offset, None)
                        .map_err(|error| error.to_string())
                });
            match result {
                Ok(changed) => {
                    self.map16_key = None;
                    self.error = Some(format!(
                        "Remapped {changed} background tile{}.",
                        if changed == 1 { "" } else { "s" }
                    ));
                    open = false;
                }
                Err(error) => self.error = Some(error),
            }
        }
        if cancel {
            open = false;
        }
        if open {
            self.background_tile_remap_form = Some(form);
        }
    }

    fn show_modeless_entity_edit_windows(
        &mut self,
        context: &egui::Context,
        catalog: Option<&LocalizationCatalog>,
    ) {
        if self.properties_window_open {
            let mut open = true;
            egui::Window::new(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelPropertiesTitle,
            ))
            .id(egui::Id::new("level-entity-properties-window"))
            .open(&mut open)
            .resizable(true)
            .show(context, |ui| {
                self.show_selected_entity_properties(ui, catalog)
            });
            self.properties_window_open = open;
        }
        if self.manual_edit_dialog_open {
            let mut open = true;
            egui::Window::new(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelManualEditTitle,
            ))
            .id(egui::Id::new("level-entity-manual-edit-window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .show(context, |ui| {
                self.show_selected_entity_manual_editor(ui, catalog)
            });
            self.manual_edit_dialog_open = open;
        }
    }

    fn show_selected_entity_properties(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
    ) {
        match self.canvas_entity_selection {
            Some(CanvasEntitySelection::Layer1Object) => {
                ui.label(
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelLayer1ObjectFormat)
                        .replace("{index}", &self.selected_object.to_string()),
                );
                show_compact_object_fields(
                    ui,
                    catalog,
                    "modeless-layer1-object-properties",
                    &mut self.object_form,
                );
                if ui
                    .button(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelApplyProperties,
                    ))
                    .clicked()
                {
                    let edit = self
                        .selected_object_field_edits()
                        .map(NativeLevelEdit::Objects);
                    self.apply_object_result(edit);
                }
            }
            Some(CanvasEntitySelection::Layer2Object) => {
                ui.label(
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelLayer2ObjectFormat)
                        .replace("{index}", &self.selected_layer2_object.to_string()),
                );
                show_compact_object_fields(
                    ui,
                    catalog,
                    "modeless-layer2-object-properties",
                    &mut self.layer2_object_form,
                );
                if ui
                    .button(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelApplyProperties,
                    ))
                    .clicked()
                {
                    let current = self.controller.as_ref().and_then(|controller| {
                        controller.layer2().and_then(|layer2| match layer2 {
                            lm_level::NativeLayer2Data::Objects(objects) => {
                                objects.objects.records.get(self.selected_layer2_object)
                            }
                            lm_level::NativeLayer2Data::Tilemap(_) => None,
                        })
                    });
                    let edits = object_field_edits(
                        &self.layer2_object_form,
                        self.selected_layer2_object,
                        current,
                    );
                    self.apply_layer2_object_result(edits);
                }
            }
            Some(CanvasEntitySelection::Sprite) => {
                ui.label(
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelSpriteRecordFormat)
                        .replace("{index}", &self.selected_sprite.to_string()),
                );
                show_modeless_sprite_properties(ui, catalog, &mut self.sprite_form);
                if ui
                    .add_enabled(
                        self.sprite_form.semantic_record,
                        egui::Button::new(vanilla_text(
                            catalog,
                            ExtendedUiTextKey::VanillaLevelApplyProperties,
                        )),
                    )
                    .clicked()
                {
                    self.apply_sprite_semantic_fields();
                }
            }
            None => {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelSelectEntityForProperties,
                ));
            }
        }
    }

    fn show_selected_entity_manual_editor(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
    ) {
        let selection_count = match self.canvas_entity_selection {
            Some(CanvasEntitySelection::Layer1Object) => self.selected_object_group.len().max(1),
            Some(CanvasEntitySelection::Layer2Object) => {
                self.selected_layer2_object_group.len().max(1)
            }
            Some(CanvasEntitySelection::Sprite) => self.selected_sprite_group.len().max(1),
            None => 0,
        };
        if selection_count > 1 {
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelManualSingleSelection,
            ));
            return;
        }
        match self.canvas_entity_selection {
            Some(CanvasEntitySelection::Layer1Object) => {
                ui.label(
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelLayer1ObjectFormat)
                        .replace("{index}", &self.selected_object.to_string()),
                );
                manual_record_field(ui, catalog, &mut self.object_form.encoded);
                if ui
                    .button(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelApplyCompleteRecord,
                    ))
                    .clicked()
                {
                    let edit = self.object_form.raw_record().map(|record| {
                        NativeLevelEdit::Objects(vec![ObjectEdit::Replace {
                            index: self.selected_object,
                            record,
                        }])
                    });
                    self.apply_object_result(edit);
                }
            }
            Some(CanvasEntitySelection::Layer2Object) => {
                ui.label(
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelLayer2ObjectFormat)
                        .replace("{index}", &self.selected_layer2_object.to_string()),
                );
                manual_record_field(ui, catalog, &mut self.layer2_object_form.encoded);
                if ui
                    .button(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelApplyCompleteRecord,
                    ))
                    .clicked()
                {
                    let edit = self.layer2_object_form.raw_record().map(|record| {
                        vec![ObjectEdit::Replace {
                            index: self.selected_layer2_object,
                            record,
                        }]
                    });
                    self.apply_layer2_object_result(edit);
                }
            }
            Some(CanvasEntitySelection::Sprite) => {
                ui.label(
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelSpriteTokenFormat)
                        .replace("{index}", &self.selected_sprite.to_string()),
                );
                manual_record_field(ui, catalog, &mut self.sprite_form.encoded);
                if ui
                    .button(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelApplyCompleteRecord,
                    ))
                    .clicked()
                {
                    let edit = crate::native_level_document_form::parse_sprite_token(
                        &self.sprite_form.encoded,
                    )
                    .map(|token| NativeLevelEdit::ReplaceSprite {
                        index: self.selected_sprite,
                        token,
                    });
                    self.apply_sprite_result(edit);
                }
            }
            None => {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelSelectEntityForManualEdit,
                ));
            }
        }
    }

    pub(crate) fn toolbar_zoom_toggle(&mut self) {
        let current = self.canvas_zoom_percent();
        if current == 100 {
            self.canvas_zoom_percent = Some(clamp_canvas_zoom(
                self.canvas_previous_zoom_percent
                    .unwrap_or(ROM_LEVEL_CANVAS_INITIAL_PREVIOUS_ZOOM),
            ));
        } else {
            self.canvas_previous_zoom_percent = Some(current);
            self.canvas_zoom_percent = Some(100);
        }
    }

    pub(crate) fn toolbar_zoom_default(&mut self) {
        let current = self.canvas_zoom_percent();
        if current != 100 {
            self.canvas_previous_zoom_percent = Some(current);
        }
        self.canvas_zoom_percent = Some(100);
    }

    pub(crate) fn toolbar_zoom_adjust(&mut self, delta: i16) {
        let current = i32::from(self.canvas_zoom_percent());
        let next = current.saturating_add(i32::from(delta)).clamp(
            i32::from(ROM_LEVEL_CANVAS_MIN_ZOOM),
            i32::from(ROM_LEVEL_CANVAS_MAX_ZOOM),
        ) as u16;
        self.canvas_zoom_percent = Some(next);
        if next != 100 {
            self.canvas_previous_zoom_percent = Some(next);
        }
    }

    pub(crate) fn animation_playing(&self) -> bool {
        self.animation_playing.unwrap_or(true)
    }

    pub(crate) fn set_application_animation_state(&mut self, active: bool, pause: bool) {
        self.application_active = Some(active);
        self.pause_animation_when_inactive = Some(pause);
    }

    pub(crate) fn set_open_levels_at_main_entrance(&mut self, enabled: bool) {
        self.open_levels_at_main_entrance = Some(enabled);
    }

    fn animation_seconds(&mut self, wall_seconds: f64) -> f64 {
        let playing = self.animation_playing()
            && (!self.pause_animation_when_inactive.unwrap_or(true)
                || self.application_active.unwrap_or(true));
        if let Some(previous) = self.animation_effectively_playing
            && previous != playing
        {
            if playing {
                self.animation_time_offset_seconds = self.animation_frozen_seconds - wall_seconds;
            } else {
                self.animation_frozen_seconds = wall_seconds + self.animation_time_offset_seconds;
            }
        }
        self.animation_effectively_playing = Some(playing);
        self.animation_last_wall_seconds = wall_seconds;
        if playing {
            wall_seconds + self.animation_time_offset_seconds
        } else {
            self.animation_frozen_seconds
        }
    }

    pub(crate) fn toolbar_animation_toggle(&mut self) {
        if self.animation_playing() {
            self.animation_frozen_seconds =
                self.animation_last_wall_seconds + self.animation_time_offset_seconds;
            self.animation_playing = Some(false);
            self.animation_effectively_playing = Some(false);
        } else {
            self.animation_time_offset_seconds =
                self.animation_frozen_seconds - self.animation_last_wall_seconds;
            self.animation_playing = Some(true);
            self.animation_effectively_playing = Some(true);
        }
    }

    pub(crate) fn toolbar_animation_step(&mut self) {
        if self.animation_playing() {
            self.animation_time_offset_seconds += LUNAR_MAGIC_ANIMATION_TICK_SECONDS;
        } else {
            self.animation_frozen_seconds += LUNAR_MAGIC_ANIMATION_TICK_SECONDS;
        }
    }

    pub(crate) fn toolbar_animation_reset(&mut self) {
        self.invalidate_graphics_preview();
    }

    pub(crate) fn toolbar_switch_view_toggle(&mut self, switch: u8) {
        match switch {
            0 => self.switch_view_state.green = !self.switch_view_state.green,
            1 => self.switch_view_state.yellow = !self.switch_view_state.yellow,
            2 => self.switch_view_state.blue = !self.switch_view_state.blue,
            3 => self.switch_view_state.red = !self.switch_view_state.red,
            _ => unreachable!("the toolbar exposes exactly four switch-state commands"),
        }
    }

    pub(crate) fn toolbar_silver_pow_toggle(&mut self) {
        self.silver_pow_active = !self.silver_pow_active;
    }

    pub(crate) fn toolbar_blue_pow_toggle(&mut self) {
        self.blue_pow_active = !self.blue_pow_active;
    }

    pub(crate) fn toolbar_cycle_two_bpp_view_mode(&mut self) -> String {
        self.two_bpp_view_mode = (self.two_bpp_view_mode + 1) % 3;
        self.invalidate_graphics_preview();
        format!("2bpp view mode set to {:X}", self.two_bpp_view_mode)
    }

    pub(crate) const fn two_bpp_view_mode(&self) -> u8 {
        self.two_bpp_view_mode
    }

    pub(crate) fn toolbar_cycle_layer3_16x16_view_mode(&mut self) -> &'static str {
        self.layer3_16x16_view_mode = (self.layer3_16x16_view_mode + 1) % 3;
        self.invalidate_graphics_preview();
        match self.layer3_16x16_view_mode {
            0 => "Layer 3 GFX set to normal.",
            1 => "Layer 3 16x16 tile 512x512 tilemap setting enable.",
            2 => "Layer 3 16x16 tile 1024x1024 tilemap setting enable.",
            _ => unreachable!("Layer 3 16x16 mode cycles modulo three"),
        }
    }

    #[cfg(test)]
    pub(crate) const fn layer3_16x16_view_mode(&self) -> u8 {
        self.layer3_16x16_view_mode
    }

    pub(crate) fn toolbar_toggle_mario_regions(&mut self) -> &'static str {
        self.display_mario_regions = !self.display_mario_regions;
        if self.display_mario_regions {
            "Display Mario regions on."
        } else {
            "Display Mario regions off."
        }
    }

    #[cfg(test)]
    pub(crate) const fn displays_mario_regions(&self) -> bool {
        self.display_mario_regions
    }

    pub(crate) fn toolbar_invisible_pow_objects_toggle(&mut self) {
        self.conditional_view_state.invisible_pow_objects =
            !self.conditional_view_state.invisible_pow_objects;
    }

    pub(crate) fn toolbar_other_invisible_objects_toggle(&mut self) {
        self.conditional_view_state.other_invisible_objects =
            !self.conditional_view_state.other_invisible_objects;
    }

    pub(crate) fn toolbar_on_off_switch_toggle(&mut self) {
        self.conditional_view_state.on_off_switch_on =
            !self.conditional_view_state.on_off_switch_on;
    }

    pub(crate) fn toolbar_conditional_direct_map16_toggle(&mut self) {
        self.conditional_view_state.conditional_direct_map16 =
            !self.conditional_view_state.conditional_direct_map16;
    }

    pub(crate) fn toolbar_block_contents_toggle(&mut self) {
        self.conditional_view_state.block_contents = !self.conditional_view_state.block_contents;
    }

    pub(crate) fn toolbar_block_exits_toggle(&mut self) {
        self.conditional_view_state.block_exits = !self.conditional_view_state.block_exits;
    }

    pub(crate) fn toolbar_have_star_toggle(&mut self) {
        self.conditional_view_state.have_star = !self.conditional_view_state.have_star;
        self.invalidate_graphics_preview();
    }

    pub(crate) fn toolbar_time_100_toggle(&mut self) {
        self.conditional_view_state.time_100 = !self.conditional_view_state.time_100;
        self.invalidate_graphics_preview();
    }

    pub(crate) fn toolbar_five_yoshi_coins_toggle(&mut self) {
        self.conditional_view_state.five_yoshi_coins =
            !self.conditional_view_state.five_yoshi_coins;
        self.invalidate_graphics_preview();
    }

    pub(crate) fn toolbar_custom_trigger_toggle(&mut self, trigger: u8) {
        let state = &mut self.exanimation_trigger_view_state.custom[usize::from(trigger & 0x0f)];
        *state = !*state;
        self.invalidate_graphics_preview();
    }

    pub(crate) fn toolbar_one_shot_trigger_toggle(&mut self, trigger: u8) {
        let state = &mut self.exanimation_trigger_view_state.one_shot[usize::from(trigger & 0x1f)];
        *state = !*state;
        self.invalidate_graphics_preview();
    }

    pub(crate) fn toolbar_manual_trigger_adjust(&mut self, trigger: u8, delta: i8) {
        let frame =
            &mut self.exanimation_trigger_view_state.manual_frames[usize::from(trigger & 0x0f)];
        *frame = frame.wrapping_add_signed(delta);
        self.invalidate_graphics_preview();
    }

    pub(crate) fn toolbar_trigger_selection_adjust(&mut self, family: u8, delta: i8) {
        match family {
            0 => self.exanimation_trigger_view_state.select_custom(delta),
            1 => self.exanimation_trigger_view_state.select_one_shot(delta),
            2 => self.exanimation_trigger_view_state.select_manual(delta),
            _ => unreachable!("the toolbar exposes exactly three trigger selectors"),
        }
    }

    pub(crate) fn toolbar_current_trigger_action(&mut self, family: u8, delta: i8) {
        match family {
            0 => self
                .toolbar_custom_trigger_toggle(self.exanimation_trigger_view_state.selected_custom),
            1 => self.toolbar_one_shot_trigger_toggle(
                self.exanimation_trigger_view_state.selected_one_shot,
            ),
            2 => self.toolbar_manual_trigger_adjust(
                self.exanimation_trigger_view_state.selected_manual,
                delta,
            ),
            _ => unreachable!("the toolbar exposes exactly three current-trigger actions"),
        }
    }

    pub(crate) fn toolbar_background_512_height_toggle(&mut self) {
        self.background_512_height = !self.background_512_height;
    }

    pub(crate) fn toolbar_translucent_overlays_toggle(&mut self) {
        self.translucent_overlays = !self.translucent_overlays;
    }

    fn object_editor(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        custom_objects: Option<&lm_level::OscResolvedTable>,
        custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
        toolbar_images: &MainToolbarImageSet,
    ) {
        let record_count = self.controller.as_ref().map_or(0, |controller| {
            controller.level().layer1.objects.records.len()
        });
        let has_selection = self.selected_object < record_count;
        let resize_model = self
            .controller
            .as_ref()
            .and_then(|controller| {
                controller
                    .level()
                    .layer1
                    .objects
                    .records
                    .get(self.selected_object)
            })
            .and_then(|record| self.active_object_resize_model(record, custom_objects));
        if has_selection {
            ui.label(
                vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelObjectFormat)
                    .replace("{index}", &self.selected_object.to_string()),
            );
        } else {
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelNoSelectedObject,
            ));
        }
        self.catalog_presentation_toolbar(
            ui,
            catalog,
            toolbar_images,
            OriginalToolbarImages::AddObject,
            true,
        );
        self.object_catalog(ui, catalog, custom_map16, false);
        self.extended_object_catalog(ui, catalog, custom_map16, false);
        self.custom_object_catalog(ui, catalog, custom_objects, custom_map16, false);
        self.object_catalog_preview_area(ui, custom_objects, custom_map16, false);
        if let Some((screen, destination_and_flags)) = &mut self.object_form.screen_exit {
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelNativeScreenExit,
            ));
            egui::Grid::new("vanilla-screen-exit-fields").show(ui, |ui| {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelSourceScreen,
                ));
                ui.add(egui::DragValue::new(screen).range(0..=0x1f));
                ui.end_row();
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelDestinationFlags,
                ));
                ui.add(
                    egui::DragValue::new(destination_and_flags)
                        .range(0..=u16::MAX)
                        .hexadecimal(4, false, true),
                );
                ui.end_row();
            });
            ui.small(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelScreenExitEncodingHelp,
            ));
        } else if let Some((encoding, target)) = &mut self.object_form.screen_jump {
            let order = match encoding {
                lm_level::ScreenJumpEncoding::FirstLow => {
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelLowByteFirst)
                }
                lm_level::ScreenJumpEncoding::FirstHigh => {
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelHighByteFirst)
                }
            };
            ui.label(
                vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelScreenJumpFormat)
                    .replace("{order}", &order),
            );
            let (mut first, mut second) = screen_jump_components(*encoding, *target);
            egui::Grid::new("vanilla-screen-jump-fields").show(ui, |ui| {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelFirstEncodedComponent,
                ));
                ui.add(
                    egui::DragValue::new(&mut first)
                        .range(0..=0x1f)
                        .hexadecimal(2, false, true),
                );
                ui.end_row();
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelSecondEncodedComponent,
                ));
                ui.add(
                    egui::DragValue::new(&mut second)
                        .range(0..=0x0f)
                        .hexadecimal(2, false, true),
                );
                ui.end_row();
            });
            *target = pack_screen_jump_components(*encoding, first, second);
            ui.small(screen_jump_resolution_label(*encoding, *target));
        } else {
            egui::Grid::new("vanilla-object-fields").show(ui, |ui| {
                header_row(ui, "Command", &mut self.object_form.command_id, 0x3f);
                header_row(ui, "Parameter", &mut self.object_form.parameter, 0xff);
                header_row(
                    ui,
                    "Coordinate A",
                    &mut self.object_form.first_coordinate,
                    0x0f,
                );
                header_row(
                    ui,
                    "Coordinate B",
                    &mut self.object_form.second_coordinate,
                    0x0f,
                );
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelAdvanceScreen,
                ));
                ui.checkbox(&mut self.object_form.advances_screen, "");
                ui.end_row();
            });
            show_standard_object_resize_fields(ui, catalog, resize_model, &mut self.object_form);
        }
        show_raw_object_record(
            ui,
            catalog,
            "vanilla-layer1-raw-object",
            &mut self.object_form,
        );
        self.object_action_buttons(ui, catalog, record_count, has_selection);
        self.handle_object_paste(ui, record_count);
    }

    fn catalog_presentation_toolbar(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        images: &MainToolbarImageSet,
        kind: OriginalToolbarImages,
        objects: bool,
    ) {
        let (mut previews, mut compatible_only, mut vertical, mut preview_area, mut zoom) =
            if objects {
                (
                    self.object_catalog_preview_icons.unwrap_or(true),
                    self.object_catalog_compatible_only.unwrap_or(false),
                    self.object_catalog_vertical_layout.unwrap_or(false),
                    self.object_catalog_preview_area.unwrap_or(true),
                    self.object_catalog_preview_zoom.unwrap_or(100),
                )
            } else {
                (
                    self.sprite_catalog_preview_icons.unwrap_or(true),
                    self.sprite_catalog_compatible_only.unwrap_or(false),
                    self.sprite_catalog_vertical_layout.unwrap_or(false),
                    self.sprite_catalog_preview_area.unwrap_or(true),
                    self.sprite_catalog_preview_zoom.unwrap_or(100),
                )
            };
        // These labels are intentionally descriptive, so laying all five controls into one
        // wrapping row can strand a button in a few pixels and break its text into single
        // letters after a window shrink. Give every catalog action its own row; the surrounding
        // tool pane already scrolls vertically and this remains readable at its minimum width.
        ui.vertical(|ui| {
            if images
                .original_catalog_button(
                    ui,
                    kind,
                    OriginalCatalogAction::PreviewIcons,
                    "Preview icons",
                    previews,
                )
                .clicked()
            {
                previews = !previews;
            }
            if images
                .original_catalog_button(
                    ui,
                    kind,
                    OriginalCatalogAction::CompatibleGraphicsOnly,
                    if objects {
                        "Compatible object graphics only"
                    } else {
                        "Compatible sprite graphics only"
                    },
                    compatible_only,
                )
                .clicked()
            {
                compatible_only = !compatible_only;
            }
            ui.add_enabled_ui(preview_area, |ui| {
                if images
                    .original_catalog_button(
                        ui,
                        kind,
                        OriginalCatalogAction::VerticalLayout,
                        "Vertical layout",
                        vertical,
                    )
                    .clicked()
                {
                    vertical = !vertical;
                }
                let zoom_response = images.original_catalog_button(
                    ui,
                    kind,
                    OriginalCatalogAction::Zoom,
                    &format!("Preview zoom: {zoom}%"),
                    zoom != 100,
                );
                let popup_id = ui.make_persistent_id(if objects {
                    "object-catalog-preview-zoom"
                } else {
                    "sprite-catalog-preview-zoom"
                });
                if zoom_response.clicked() {
                    ui.memory_mut(|memory| memory.toggle_popup(popup_id));
                }
                egui::popup::popup_below_widget(
                    ui,
                    popup_id,
                    &zoom_response,
                    egui::popup::PopupCloseBehavior::CloseOnClickOutside,
                    |ui| {
                        for preset in CATALOG_PREVIEW_ZOOM_MENU {
                            if ui
                                .selectable_label(zoom == preset, format!("{preset}%"))
                                .clicked()
                            {
                                zoom = preset;
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        if ui
                            .button(vanilla_text(
                                catalog,
                                ExtendedUiTextKey::VanillaLevelPreviewZoomOut,
                            ))
                            .clicked()
                        {
                            zoom = change_catalog_preview_zoom(zoom, -100);
                        }
                        if ui
                            .button(vanilla_text(
                                catalog,
                                ExtendedUiTextKey::VanillaLevelPreviewZoomIn,
                            ))
                            .clicked()
                        {
                            zoom = change_catalog_preview_zoom(zoom, 100);
                        }
                        if ui
                            .button(vanilla_text(
                                catalog,
                                ExtendedUiTextKey::VanillaLevelPreviewZoomDefault,
                            ))
                            .clicked()
                        {
                            zoom = 100;
                            ui.close_menu();
                        }
                    },
                );
            });
            if images
                .original_catalog_button(
                    ui,
                    kind,
                    OriginalCatalogAction::PreviewArea,
                    "Show preview area",
                    preview_area,
                )
                .clicked()
            {
                preview_area = !preview_area;
            }
        });
        if objects {
            self.object_catalog_preview_icons = Some(previews);
            self.object_catalog_compatible_only = Some(compatible_only);
            self.object_catalog_vertical_layout = Some(vertical);
            self.object_catalog_preview_area = Some(preview_area);
            self.object_catalog_preview_zoom = Some(zoom);
        } else {
            self.sprite_catalog_preview_icons = Some(previews);
            self.sprite_catalog_compatible_only = Some(compatible_only);
            self.sprite_catalog_vertical_layout = Some(vertical);
            self.sprite_catalog_preview_area = Some(preview_area);
            self.sprite_catalog_preview_zoom = Some(zoom);
        }
    }

    fn object_catalog_preview_area(
        &self,
        ui: &mut egui::Ui,
        custom_objects: Option<&lm_level::OscResolvedTable>,
        custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
        layer2: bool,
    ) {
        if !self.object_catalog_preview_area.unwrap_or(true) {
            return;
        }
        let zoom = self
            .object_catalog_preview_zoom
            .unwrap_or(100)
            .clamp(100, 5_000);
        ui.separator();
        ui.label(format!("Object preview · {zoom}%"));
        let side = catalog_preview_side(zoom);
        egui::ScrollArea::both()
            .id_salt("vanilla-object-catalog-preview-area")
            .max_height(320.0)
            .show(ui, |ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
                let painter = ui.painter_at(rect);
                draw_catalog_background(&painter, rect, false);
                let scale = f32::from(zoom) / 100.0;
                if let Some(object) = self
                    .object_catalog_preview_selector
                    .and_then(|selector| custom_objects.and_then(|table| table.get(selector)))
                    && let Some(parts) =
                        lm_render::render_resolved_lunar_magic_custom_object(object)
                {
                    draw_fitted_custom_object_preview(
                        &painter,
                        self.map16_texture.as_ref(),
                        self.foreground_texture.as_ref(),
                        custom_map16,
                        rect,
                        &parts,
                        scale,
                    );
                    return;
                }

                let record = if layer2 {
                    self.layer2_object_placement_template
                        .clone()
                        .or_else(|| self.layer2_object_form.ordinary_record().ok())
                } else {
                    self.object_placement_template
                        .clone()
                        .or_else(|| self.object_form.ordinary_record().ok())
                };
                let object_tileset = self.controller.as_ref().map_or(0, |controller| {
                    controller.level().layer1.header.object_tileset()
                });
                let Some(mut definitions) = standard_object_definitions_for_tileset(object_tileset)
                else {
                    draw_catalog_preview_unavailable(&painter, rect);
                    return;
                };
                if definitions
                    .apply_lunar_magic_switch_view_state(self.switch_view_state)
                    .is_err()
                {
                    draw_catalog_preview_unavailable(&painter, rect);
                    return;
                }
                let Some(tiles) = record.as_ref().and_then(|record| {
                    self.active_standard_object_handler_map()
                        .and_then(|handlers| {
                            object_catalog_record_tiles(record, handlers, &definitions)
                        })
                }) else {
                    draw_catalog_preview_unavailable(&painter, rect);
                    return;
                };
                draw_fitted_object_catalog_preview(
                    &painter,
                    self.map16_texture.as_ref(),
                    self.foreground_texture.as_ref(),
                    custom_map16,
                    rect,
                    &tiles,
                    16.0 * scale,
                );
            });
    }

    fn handle_object_paste(&mut self, ui: &egui::Ui, record_count: usize) {
        if self.paste_target == Some(EntityPasteTarget::Object)
            && let Some(text) = pasted_text(ui)
        {
            self.paste_target = None;
            self.paste_object(&text, record_count);
        }
        if let Some(EntityPasteTarget::DirectMap16Rectangle {
            key,
            controller_revision,
        }) = self.paste_target
            && let Some(text) = pasted_text(ui)
        {
            self.paste_target = None;
            self.stage_direct_map16_rectangle(&text, key, controller_revision);
        }
    }

    fn object_catalog(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
        layer2: bool,
    ) {
        egui::CollapsingHeader::new(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelAddStructures,
        ))
        .id_salt(if layer2 {
            "vanilla-layer2-standard-object-catalog"
        } else {
            "vanilla-standard-object-catalog"
        })
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelHexFilter,
                ));
                ui.text_edit_singleline(&mut self.object_catalog_filter);
                if ui
                    .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelClear))
                    .clicked()
                {
                    self.object_catalog_filter.clear();
                }
            });
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelChooseStandardObject,
            ));
            let object_tileset = self.controller.as_ref().map_or(0, |controller| {
                controller.level().layer1.header.object_tileset()
            });
            let commands = filter_standard_object_catalog_for_graphics(
                object_catalog_commands(&self.object_catalog_filter),
                self.object_catalog_compatible_only.unwrap_or(false),
                self.active_object_family_index(),
                object_tileset,
                self.map16_summary.map(|summary| summary.foreground_files),
            );
            let texture = self.map16_texture.clone();
            let foreground_texture = self.foreground_texture.clone();
            let handler_map = self.active_standard_object_handler_map().copied();
            let Some(handler_map) = handler_map else {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelHandlerMapUnavailable,
                ));
                return;
            };
            let Some(mut definitions) = standard_object_definitions() else {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelStandardDefinitionsUnavailable,
                ));
                return;
            };
            if definitions
                .apply_lunar_magic_switch_view_state(self.switch_view_state)
                .is_err()
            {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelSwitchPreviewsUnavailable,
                ));
                return;
            }
            let selected_command = if layer2 {
                self.layer2_object_form.command_id
            } else {
                self.object_form.command_id
            };
            let preview_icons = self.object_catalog_preview_icons.unwrap_or(true);
            let vertical_layout = self.object_catalog_vertical_layout.unwrap_or(false);
            let show_ids = self.show_add_editor_ids.unwrap_or(true);
            let mut chosen = None;
            egui::ScrollArea::vertical()
                .id_salt(if layer2 {
                    "vanilla-layer2-standard-object-catalog-scroll"
                } else {
                    "vanilla-standard-object-catalog-scroll"
                })
                .max_height(280.0)
                .show(ui, |ui| {
                    catalog_entry_layout(ui, vertical_layout, |ui| {
                        for command in commands {
                            let response = if preview_icons {
                                draw_object_catalog_entry(
                                    ui,
                                    texture.as_ref(),
                                    foreground_texture.as_ref(),
                                    custom_map16,
                                    command,
                                    &handler_map,
                                    &definitions,
                                    command == selected_command,
                                    show_ids,
                                )
                            } else {
                                ui.selectable_label(
                                    command == selected_command,
                                    if show_ids {
                                        format!(
                                            "{} ${command:02X}",
                                            vanilla_text(
                                                catalog,
                                                ExtendedUiTextKey::VanillaLevelStandardObject
                                            )
                                        )
                                    } else {
                                        vanilla_text(
                                            catalog,
                                            ExtendedUiTextKey::VanillaLevelStandardObject,
                                        )
                                    },
                                )
                            };
                            if response.clicked() {
                                chosen = Some(command);
                            }
                        }
                    });
                });
            if let Some(command) = chosen {
                self.select_standard_object_from_catalog(command, layer2);
            }
        });
    }

    fn select_standard_object_from_catalog(&mut self, command: u8, layer2: bool) {
        self.prepare_editor_selector_choice();
        self.object_catalog_preview_selector = None;
        let form = if layer2 {
            &mut self.layer2_object_form
        } else {
            &mut self.object_form
        };
        form.command_id = command;
        form.parameter = 0;
        form.advances_screen = false;
        if layer2 {
            self.layer2_object_placement_template = None;
            self.placement_mode = Some(CanvasPlacementMode::Layer2Object);
        } else {
            self.object_placement_template = None;
            self.placement_mode = Some(CanvasPlacementMode::Object);
        }
        self.error = None;
    }

    fn custom_object_catalog(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        custom_objects: Option<&lm_level::OscResolvedTable>,
        custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
        layer2: bool,
    ) {
        let Some(custom_objects) = custom_objects else {
            return;
        };
        egui::CollapsingHeader::new(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelAddCustomOscObject,
        ))
        .id_salt(if layer2 {
            "vanilla-layer2-custom-object-catalog"
        } else {
            "vanilla-custom-object-catalog"
        })
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelHexNameFilter,
                ));
                ui.text_edit_singleline(&mut self.custom_object_catalog_filter);
                if ui
                    .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelClear))
                    .clicked()
                {
                    self.custom_object_catalog_filter.clear();
                }
            });
            let variant = self.active_object_family_index();
            let entries = custom_object_catalog_entries(
                custom_objects,
                variant,
                &self.custom_object_catalog_filter,
            );
            let map16_texture = self.map16_texture.clone();
            let foreground_texture = self.foreground_texture.clone();
            let preview_icons = self.object_catalog_preview_icons.unwrap_or(true);
            let vertical_layout = self.object_catalog_vertical_layout.unwrap_or(false);
            let show_ids = self.show_add_editor_ids.unwrap_or(true);
            let mut chosen = None;
            egui::ScrollArea::vertical()
                .id_salt(if layer2 {
                    "vanilla-layer2-custom-object-catalog-scroll"
                } else {
                    "vanilla-custom-object-catalog-scroll"
                })
                .max_height(280.0)
                .show(ui, |ui| {
                    catalog_entry_layout(ui, vertical_layout, |ui| {
                        for entry in entries {
                            let fallback =
                                vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelCustomObject);
                            let response = if preview_icons {
                                draw_custom_object_catalog_entry(
                                    ui,
                                    map16_texture.as_ref(),
                                    foreground_texture.as_ref(),
                                    custom_map16,
                                    entry,
                                    show_ids,
                                )
                            } else {
                                ui.selectable_label(
                                    false,
                                    if show_ids {
                                        format!(
                                            "${:02X}/${:02X} {}",
                                            entry.selector.object_type,
                                            entry.selector.parameter,
                                            entry.description.as_deref().unwrap_or(&fallback)
                                        )
                                    } else {
                                        entry.description.as_deref().unwrap_or(&fallback).to_owned()
                                    },
                                )
                            };
                            if response.clicked() {
                                chosen = Some(entry.selector);
                            }
                        }
                    });
                });
            if let Some(selector) = chosen {
                self.select_custom_object_from_catalog(selector, layer2);
            }
        });
    }

    fn select_custom_object_from_catalog(
        &mut self,
        selector: lm_level::OscObjectSelector,
        layer2: bool,
    ) {
        self.prepare_editor_selector_choice();
        match custom_object_native_record(selector) {
            Ok(record) if layer2 => {
                self.object_catalog_preview_selector = Some(selector);
                self.layer2_object_form = ObjectForm::from_record(&record);
                self.layer2_object_placement_template = Some(record);
                self.placement_mode = Some(CanvasPlacementMode::Layer2Object);
                self.error = None;
            }
            Ok(record) => {
                self.object_catalog_preview_selector = Some(selector);
                self.object_form = ObjectForm::from_record(&record);
                self.object_placement_template = Some(record);
                self.placement_mode = Some(CanvasPlacementMode::Object);
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn extended_object_catalog(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
        layer2: bool,
    ) {
        egui::CollapsingHeader::new(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelAddExtendedObjects,
        ))
        .id_salt(if layer2 {
            "vanilla-layer2-extended-object-catalog"
        } else {
            "vanilla-extended-object-catalog"
        })
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelHexFilter,
                ));
                ui.text_edit_singleline(&mut self.extended_object_catalog_filter);
                if ui
                    .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelClear))
                    .clicked()
                {
                    self.extended_object_catalog_filter.clear();
                }
            });
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelChooseExtendedObject,
            ));
            let object_tileset = self.controller.as_ref().map_or(0, |controller| {
                controller.level().layer1.header.object_tileset()
            });
            let Some(mut definitions) = standard_object_definitions_for_tileset(object_tileset)
            else {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelExtendedDefinitionsUnavailable,
                ));
                return;
            };
            if definitions
                .apply_lunar_magic_switch_view_state(self.switch_view_state)
                .is_err()
            {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelSwitchPreviewsUnavailable,
                ));
                return;
            }
            let selectors = filter_extended_object_catalog_for_graphics(
                extended_object_catalog_selectors(
                    &definitions,
                    &self.extended_object_catalog_filter,
                ),
                self.object_catalog_compatible_only.unwrap_or(false),
                object_tileset,
                self.map16_summary.map(|summary| summary.foreground_files),
            );
            let texture = self.map16_texture.clone();
            let foreground_texture = self.foreground_texture.clone();
            let handler_map = self.active_standard_object_handler_map().copied();
            let Some(handler_map) = handler_map else {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelHandlerMapUnavailable,
                ));
                return;
            };
            let selected = if layer2 {
                &self.layer2_object_form
            } else {
                &self.object_form
            };
            let selected = (selected.command_id, selected.parameter);
            let preview_icons = self.object_catalog_preview_icons.unwrap_or(true);
            let vertical_layout = self.object_catalog_vertical_layout.unwrap_or(false);
            let show_ids = self.show_add_editor_ids.unwrap_or(true);
            let mut chosen = None;
            egui::ScrollArea::vertical()
                .id_salt(if layer2 {
                    "vanilla-layer2-extended-object-catalog-scroll"
                } else {
                    "vanilla-extended-object-catalog-scroll"
                })
                .max_height(280.0)
                .show(ui, |ui| {
                    catalog_entry_layout(ui, vertical_layout, |ui| {
                        for selector in selectors {
                            let response = if preview_icons {
                                draw_extended_object_catalog_entry(
                                    ui,
                                    texture.as_ref(),
                                    foreground_texture.as_ref(),
                                    custom_map16,
                                    selector,
                                    &handler_map,
                                    &definitions,
                                    selected == (0, selector),
                                    show_ids,
                                )
                            } else {
                                ui.selectable_label(
                                    selected == (0, selector),
                                    if show_ids {
                                        format!(
                                            "{} $00/${selector:02X}",
                                            vanilla_text(
                                                catalog,
                                                ExtendedUiTextKey::VanillaLevelExtendedObject
                                            )
                                        )
                                    } else {
                                        vanilla_text(
                                            catalog,
                                            ExtendedUiTextKey::VanillaLevelExtendedObject,
                                        )
                                    },
                                )
                            };
                            if response.clicked() {
                                chosen = Some(selector);
                            }
                        }
                    });
                });
            if let Some(selector) = chosen {
                self.select_extended_object_from_catalog(selector, layer2);
            }
        });
    }

    fn select_extended_object_from_catalog(&mut self, selector: u8, layer2: bool) {
        self.prepare_editor_selector_choice();
        self.object_catalog_preview_selector = None;
        let record = ObjectRecord::new(vec![0, 0, selector])
            .expect("extended catalog selectors always encode three-byte objects");
        if layer2 {
            self.layer2_object_form = ObjectForm::from_record(&record);
            self.layer2_object_placement_template = Some(record);
            self.placement_mode = Some(CanvasPlacementMode::Layer2Object);
        } else {
            self.object_form = ObjectForm::from_record(&record);
            self.object_placement_template = Some(record);
            self.placement_mode = Some(CanvasPlacementMode::Object);
        }
        self.error = None;
    }

    fn object_action_buttons(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        record_count: usize,
        has_selection: bool,
    ) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelInsertAfterSelection,
                ))
                .clicked()
            {
                self.insert_object_after_selection(record_count);
            }
            if ui
                .add_enabled(
                    has_selection,
                    egui::Button::new(if self.object_form.screen_jump.is_some() {
                        vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelApplyScreenJump)
                    } else if self.object_form.screen_exit.is_some() {
                        vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelApplyScreenExit)
                    } else {
                        vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelApplyObjectFields)
                    }),
                )
                .clicked()
            {
                let edits = match self.selected_object_field_edits() {
                    Ok(edits) => edits,
                    Err(error) => {
                        self.error = Some(error);
                        return;
                    }
                };
                if let Some(controller) = self.controller.as_mut() {
                    match controller.apply_edits(&[NativeLevelEdit::Objects(edits)]) {
                        Ok(()) => {
                            self.reload_object_form();
                            self.error = None;
                        }
                        Err(error) => self.error = Some(error.to_string()),
                    }
                }
            }
            if ui
                .add_enabled(
                    has_selection,
                    egui::Button::new(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelApplyRawRecord,
                    )),
                )
                .clicked()
            {
                let edit = self.object_form.raw_record().map(|record| {
                    NativeLevelEdit::Objects(vec![ObjectEdit::Replace {
                        index: self.selected_object,
                        record,
                    }])
                });
                self.apply_object_result(edit);
            }
            if ui
                .add_enabled(
                    has_selection,
                    egui::Button::new(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelRemoveObject,
                    )),
                )
                .clicked()
            {
                self.apply_object_result(Ok(NativeLevelEdit::Objects(vec![ObjectEdit::Remove {
                    index: self.selected_object,
                }])));
            }
            self.object_move_buttons(ui, catalog, record_count);
            if ui
                .add_enabled(
                    has_selection,
                    egui::Button::new(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelCopy)),
                )
                .clicked()
            {
                self.copy_object(ui);
            }
            if ui
                .button(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelPasteAfterSelection,
                ))
                .clicked()
            {
                self.paste_target = Some(EntityPasteTarget::Object);
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            }
            if ui
                .button(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelPasteMap16Rectangle,
                ))
                .clicked()
            {
                match (self.key, self.controller.as_ref()) {
                    (Some(key), Some(controller)) => {
                        self.paste_target = Some(EntityPasteTarget::DirectMap16Rectangle {
                            key,
                            controller_revision: controller.revision(),
                        });
                        ui.ctx()
                            .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                    }
                    _ => self.error = Some("level controller is unavailable".into()),
                }
            }
        });
    }

    fn stage_direct_map16_rectangle(
        &mut self,
        text: &str,
        requested_key: EditorKey,
        requested_controller_revision: u64,
    ) {
        let request_is_current = self.key == Some(requested_key)
            && self
                .controller
                .as_ref()
                .is_some_and(|controller| controller.revision() == requested_controller_revision);
        if !request_is_current {
            self.error = Some(
                "Map16 rectangle paste was discarded because the level changed while reading the clipboard"
                    .into(),
            );
            return;
        }
        match direct_map16_rectangle_from_clipboard(text) {
            Ok(record) => {
                self.object_form = ObjectForm::from_record(&record);
                self.object_placement_template = Some(record);
                self.placement_mode = Some(CanvasPlacementMode::Object);
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn selected_object_field_edits(&self) -> Result<Vec<ObjectEdit>, String> {
        let current = self.controller.as_ref().and_then(|controller| {
            controller
                .level()
                .layer1
                .objects
                .records
                .get(self.selected_object)
        });
        object_field_edits(&self.object_form, self.selected_object, current)
    }

    fn insert_object_after_selection(&mut self, record_count: usize) {
        let insertion = object_insertion_index(self.selected_object, record_count);
        let edit = self.object_record_for_placement().map(|record| {
            NativeLevelEdit::Objects(vec![ObjectEdit::Insert {
                index: insertion,
                record,
            }])
        });
        let previous_selection = self.selected_object;
        self.selected_object = insertion;
        self.apply_object_result(edit);
        if self.error.is_some() {
            self.selected_object = previous_selection;
        }
    }

    fn apply_object_result(&mut self, edit: Result<NativeLevelEdit, String>) {
        match edit {
            Ok(edit) => {
                let Some(controller) = self.controller.as_mut() else {
                    self.error = Some("level controller is unavailable".into());
                    return;
                };
                match controller.apply_edits(&[edit]) {
                    Ok(()) => {
                        self.reload_object_form();
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn reload_object_form(&mut self) {
        let records = self
            .controller
            .as_ref()
            .map(|controller| &controller.level().layer1.objects.records);
        let Some(records) = records else {
            self.selected_object = 0;
            self.object_form = ObjectForm::default();
            self.object_placement_template = None;
            return;
        };
        self.selected_object = self.selected_object.min(records.len().saturating_sub(1));
        if let Some(record) = records.get(self.selected_object).cloned() {
            self.object_form = ObjectForm::from_record(&record);
            self.object_placement_template = Some(record);
        } else {
            self.object_form = ObjectForm::default();
            self.object_placement_template = None;
        }
    }

    fn sprite_list(&mut self, ui: &mut egui::Ui, catalog: Option<&LocalizationCatalog>) {
        let animation_phase =
            sprite_animation_phase(self.animation_seconds(ui.input(|input| input.time)));
        let Some(controller) = &self.controller else {
            return;
        };
        let header = controller.level().sprites.header;
        let tokens = controller.level().sprites.tokens.clone();
        let count = tokens.len();
        let placements = controller.level().sprites.native_placements();
        let texture = self.sprite_texture.clone();
        let animated_texture = self
            .animated_sprite_textures
            .get(usize::from(animation_phase))
            .cloned()
            .or_else(|| texture.clone());
        let level_header = &controller.level().layer1.header;
        let vertical = lm_profile::smw_us_v1_level_mode(level_header.level_mode()).vertical;
        let level_mode = level_header.level_mode();
        let sprite_tileset = self.form.sprite_tileset;
        egui::CollapsingHeader::new(
            vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelExistingSpritesFormat)
                .replace("{count}", &count.to_string()),
        )
            .id_salt("vanilla-existing-sprites")
            .default_open(false)
            .show(ui, |ui| {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelChooseExistingSprite,
                ));
                let selected_placement = placements
                    .iter()
                    .find(|placement| placement.token_index == self.selected_sprite);
                let selected_text = selected_placement.map_or_else(
                    || vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelChooseExistingSpritePlaceholder),
                    |placement| {
                        format!(
                            "${:02X} · record {} · screen {}",
                            placement.sprite_number, placement.token_index, placement.screen
                        )
                    },
                );
                let mut chosen = None;
                egui::ComboBox::from_id_salt("vanilla-existing-sprite-picture-picker")
                    .selected_text(selected_text)
                    .width(ui.available_width().min(320.0))
                    .show_ui(ui, |ui| {
                        ui.set_min_width(280.0);
                        egui::ScrollArea::vertical()
                            .id_salt("vanilla-existing-sprite-picture-list")
                            .max_height(280.0)
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    for placement in &placements {
                                        let index = placement.token_index;
                                        let Some(token) = tokens.get(index) else {
                                            continue;
                                        };
                                        let form = SpriteForm::from_token(header, Some(token));
                                        let mut mode = sprite_catalog_preview_mode(
                                            &form,
                                            vertical,
                                            level_mode,
                                            sprite_tileset,
                                        );
                                        mode.alternate_display = self.silver_pow_active;
                                        let response = draw_sprite_catalog_entry(
                                            ui,
                                            texture.as_ref(),
                                            animated_texture.as_ref(),
                                            placement.sprite_number,
                                            mode,
                                            index == self.selected_sprite,
                                            self.show_add_editor_ids.unwrap_or(true),
                                        )
                                        .on_hover_text(format!(
                                            "Existing record {index}\nScreen {}, tile ${:X},{}\nSelect to place a copy",
                                            placement.screen,
                                            placement.major & 0x0f,
                                            placement.minor
                                        ));
                                        if response.clicked() {
                                            chosen = Some((index, form));
                                            ui.close_menu();
                                        }
                                    }
                                });
                            });
                    });
                if let Some((index, form)) = chosen {
                    self.prepare_editor_selector_choice();
                    self.selected_sprite = index;
                    self.sprite_form = form;
                    self.placement_mode = Some(CanvasPlacementMode::Sprite);
                    self.error = None;
                }
                if self.placement_mode == Some(CanvasPlacementMode::Sprite) {
                    ui.label(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelPlacementActive,
                    ));
                }
                egui::CollapsingHeader::new(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelRawSpriteStream,
                ))
                    .id_salt("vanilla-existing-sprite-raw-list")
                    .show(ui, |ui| {
                        for (index, token) in tokens.iter().enumerate() {
                            let text = SpriteForm::from_token(header, Some(token)).encoded;
                            if ui
                                .selectable_label(
                                    index == self.selected_sprite,
                                    format!("{index:03}: {text}"),
                                )
                                .clicked()
                            {
                                self.selected_sprite = index;
                                self.sprite_form = SpriteForm::from_token(header, Some(token));
                            }
                        }
                    });
            });
    }

    fn sprite_editor(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        custom_sprites: Option<&lm_level::SscResolvedTable>,
        external_assets: &lm_graphics::ExternalSpriteAssets,
        custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
        toolbar_images: &MainToolbarImageSet,
    ) {
        let token_count = self
            .controller
            .as_ref()
            .map_or(0, |controller| controller.level().sprites.tokens.len());
        ui.label(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelSpritesStored,
        ));
        self.catalog_presentation_toolbar(
            ui,
            catalog,
            toolbar_images,
            OriginalToolbarImages::AddSprite,
            false,
        );
        self.sprite_catalog(ui, catalog);
        self.custom_sprite_catalog(ui, catalog, custom_sprites, external_assets, custom_map16);
        self.sprite_catalog_preview_area(ui, custom_sprites, external_assets, custom_map16);
        self.show_boss_fight_editor(ui);
        self.sprite_form_controls(ui, catalog);
        sprite_save_constraint(ui, catalog, self.controller.as_ref());
        self.sprite_editor_actions(ui, catalog, token_count);
        if self.paste_target == Some(EntityPasteTarget::Sprite)
            && let Some(text) = pasted_text(ui)
        {
            self.paste_target = None;
            self.paste_sprite(&text, token_count);
        }
    }

    fn show_boss_fight_editor(&mut self, ui: &mut egui::Ui) {
        let boss = self.controller.as_ref().and_then(|controller| {
            let mode = controller.level().layer1.header.level_mode();
            controller
                .level()
                .sprites
                .tokens
                .iter()
                .enumerate()
                .find_map(|(index, token)| match token {
                    SpriteToken::Record(record) => record
                        .native_fields()
                        .ok()
                        .filter(|fields| matches!(fields.sprite_number, 0x29 | 0xa0 | 0xa9))
                        .map(|fields| (mode, index, fields)),
                    SpriteToken::Screen(_) | SpriteToken::Control(_) => None,
                })
        });
        let Some((mode, index, fields)) = boss else {
            return;
        };
        let kind = match fields.sprite_number {
            0x29 => koopa_kid_name(fields.y_low.min(6)),
            0xa0 => "Bowser",
            0xa9 => "Reznor",
            _ => "Boss",
        };
        let mut selected_identity = fields.y_low.min(6);
        let mut apply_identity = false;
        let mut select_controller = false;
        egui::CollapsingHeader::new(format!("Boss fight — {kind}"))
            .id_salt("vanilla-boss-fight-editor")
            .default_open(true)
            .show(ui, |ui| {
                ui.label(format!(
                    "Boss mode ${:02X}; controller sprite ${:02X}",
                    mode & 0x1f,
                    fields.sprite_number
                ));
                if fields.sprite_number == 0x29 {
                    egui::ComboBox::from_id_salt("vanilla-koopa-kid-identity")
                        .selected_text(koopa_kid_name(selected_identity))
                        .show_ui(ui, |ui| {
                            for identity in 0..=6 {
                                ui.selectable_value(
                                    &mut selected_identity,
                                    identity,
                                    koopa_kid_name(identity),
                                );
                            }
                        });
                    apply_identity = ui
                        .add_enabled(
                            selected_identity != fields.y_low,
                            egui::Button::new("Apply boss identity"),
                        )
                        .clicked();
                }
                select_controller = ui.button("Select boss controller sprite").clicked();
                ui.label(
                    "Move the selected controller on the canvas or use the semantic sprite fields below; changes remain staged until the level is saved.",
                );
            });
        if apply_identity {
            let mut edited = fields;
            edited.y_low = selected_identity;
            if let Some(controller) = self.controller.as_mut() {
                match controller.apply_edits(&[NativeLevelEdit::SetSpriteFields {
                    index,
                    fields: edited,
                }]) {
                    Ok(()) => {
                        self.selected_sprite = index;
                        self.sprite_form = SpriteForm::from_token(
                            controller.level().sprites.header,
                            controller.level().sprites.tokens.get(index),
                        );
                        self.canvas_entity_selection = Some(CanvasEntitySelection::Sprite);
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
        } else if select_controller && let Some(controller) = self.controller.as_ref() {
            self.selected_sprite = index;
            self.sprite_form = SpriteForm::from_token(
                controller.level().sprites.header,
                controller.level().sprites.tokens.get(index),
            );
            self.canvas_entity_selection = Some(CanvasEntitySelection::Sprite);
        }
    }

    fn sprite_editor_actions(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        token_count: usize,
    ) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelStageSpriteHeader,
                ))
                .clicked()
                && let Some(controller) = self.controller.as_mut()
            {
                let result = self.sprite_form.semantic_header().and_then(|header| {
                    controller
                        .apply_edits(&[NativeLevelEdit::SetSpriteHeader(header)])
                        .map_err(|error| error.to_string())
                });
                match result {
                    Ok(()) => {
                        let level = controller.level();
                        self.sprite_form = SpriteForm::from_token(
                            level.sprites.header,
                            level.sprites.tokens.get(self.selected_sprite),
                        );
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error),
                }
            }
            if ui
                .button(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelInsertAfterSelection,
                ))
                .clicked()
            {
                self.insert_sprite(token_count);
            }
            if ui
                .add_enabled(
                    self.selected_sprite < token_count,
                    egui::Button::new(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelReplaceRecord,
                    )),
                )
                .clicked()
            {
                let edit = crate::native_level_document_form::parse_sprite_token(
                    &self.sprite_form.encoded,
                )
                .map(|token| NativeLevelEdit::ReplaceSprite {
                    index: self.selected_sprite,
                    token,
                });
                self.apply_sprite_result(edit);
            }
            if ui
                .add_enabled(
                    self.selected_sprite < token_count && self.sprite_form.semantic_record,
                    egui::Button::new(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelApplySpriteFields,
                    )),
                )
                .clicked()
            {
                self.apply_sprite_semantic_fields();
            }
            if ui
                .add_enabled(
                    self.selected_sprite < token_count,
                    egui::Button::new(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelRemoveSprite,
                    )),
                )
                .clicked()
                && let Some(controller) = self.controller.as_mut()
            {
                match controller.apply_edits(&[NativeLevelEdit::RemoveSprite {
                    index: self.selected_sprite,
                }]) {
                    Ok(()) => {
                        self.selected_sprite =
                            self.selected_sprite.min(token_count.saturating_sub(2));
                        self.sprite_form = SpriteForm::from_token(
                            controller.level().sprites.header,
                            controller.level().sprites.tokens.get(self.selected_sprite),
                        );
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
            self.sprite_move_buttons(ui, catalog, token_count);
            let selected_record = self
                .controller
                .as_ref()
                .and_then(|controller| controller.level().sprites.tokens.get(self.selected_sprite))
                .and_then(|token| match token {
                    SpriteToken::Record(record) => Some(record),
                    SpriteToken::Screen(_) | SpriteToken::Control(_) => None,
                });
            if ui
                .add_enabled(
                    selected_record.is_some(),
                    egui::Button::new(vanilla_text(
                        catalog,
                        ExtendedUiTextKey::VanillaLevelCopyRecord,
                    )),
                )
                .clicked()
                && let Some(record) = selected_record
            {
                match crate::native_clipboard::encode_level_sprite(record) {
                    Ok(text) => ui.ctx().copy_text(text),
                    Err(error) => self.error = Some(error),
                }
            }
            if ui
                .button(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelPasteRecordAfterSelection,
                ))
                .clicked()
            {
                self.paste_target = Some(EntityPasteTarget::Sprite);
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            }
        });
    }

    fn sprite_catalog(&mut self, ui: &mut egui::Ui, catalog: Option<&LocalizationCatalog>) {
        let animation_phase =
            sprite_animation_phase(self.animation_seconds(ui.input(|input| input.time)));
        egui::CollapsingHeader::new(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelAddStandardSprites,
        ))
        .id_salt("vanilla-standard-sprite-catalog")
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelHexFilter,
                ));
                ui.text_edit_singleline(&mut self.sprite_catalog_filter);
                if ui
                    .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelClear))
                    .clicked()
                {
                    self.sprite_catalog_filter.clear();
                }
            });
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelChooseStandardSprite,
            ));
            let ids = filter_standard_sprite_catalog_for_graphics(
                sprite_catalog_ids(&self.sprite_catalog_filter),
                self.sprite_catalog_compatible_only.unwrap_or(false),
                self.form.sprite_tileset,
                self.map16_summary.map(|summary| summary.sprite_files),
            );
            let texture = self.sprite_texture.clone();
            let animated_texture = self
                .animated_sprite_textures
                .get(usize::from(animation_phase))
                .cloned()
                .or_else(|| texture.clone());
            let (vertical, level_mode) =
                self.controller.as_ref().map_or((false, 0), |controller| {
                    let header = &controller.level().layer1.header;
                    (
                        lm_profile::smw_us_v1_level_mode(header.level_mode()).vertical,
                        header.level_mode(),
                    )
                });
            let mut mode = sprite_catalog_preview_mode(
                &self.sprite_form,
                vertical,
                level_mode,
                self.form.sprite_tileset,
            );
            mode.alternate_display = self.silver_pow_active;
            let preview_icons = self.sprite_catalog_preview_icons.unwrap_or(true);
            let vertical_layout = self.sprite_catalog_vertical_layout.unwrap_or(false);
            let show_ids = self.show_add_editor_ids.unwrap_or(true);
            let mut chosen = None;
            egui::ScrollArea::vertical()
                .id_salt("vanilla-standard-sprite-catalog-scroll")
                .max_height(280.0)
                .show(ui, |ui| {
                    catalog_entry_layout(ui, vertical_layout, |ui| {
                        for id in ids {
                            let response = if preview_icons {
                                draw_sprite_catalog_entry(
                                    ui,
                                    texture.as_ref(),
                                    animated_texture.as_ref(),
                                    id,
                                    mode,
                                    id == self.sprite_form.sprite_number,
                                    show_ids,
                                )
                            } else {
                                ui.selectable_label(
                                    id == self.sprite_form.sprite_number,
                                    if show_ids {
                                        format!(
                                            "{} ${id:02X}",
                                            vanilla_text(
                                                catalog,
                                                ExtendedUiTextKey::VanillaLevelStandardSprite
                                            )
                                        )
                                    } else {
                                        vanilla_text(
                                            catalog,
                                            ExtendedUiTextKey::VanillaLevelStandardSprite,
                                        )
                                    },
                                )
                            };
                            if response.clicked() {
                                chosen = Some(id);
                            }
                        }
                    });
                });
            if let Some(id) = chosen {
                self.choose_standard_sprite(id);
            }
        });
    }

    fn custom_sprite_catalog(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        custom_sprites: Option<&lm_level::SscResolvedTable>,
        external_assets: &lm_graphics::ExternalSpriteAssets,
        custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
    ) {
        let animation_phase =
            sprite_animation_phase(self.animation_seconds(ui.input(|input| input.time)));
        let Some(custom_sprites) = custom_sprites else {
            return;
        };
        egui::CollapsingHeader::new(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelAddCustomSprites,
        ))
        .id_salt("vanilla-custom-sprite-catalog")
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelHexNameFilter,
                ));
                ui.text_edit_singleline(&mut self.custom_sprite_catalog_filter);
                if ui
                    .button(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelClear))
                    .clicked()
                {
                    self.custom_sprite_catalog_filter.clear();
                }
            });
            let entries =
                custom_sprite_catalog_entries(custom_sprites, &self.custom_sprite_catalog_filter);
            let texture = self.sprite_texture.clone();
            let animated_texture = self
                .animated_sprite_textures
                .get(usize::from(animation_phase))
                .cloned()
                .or_else(|| texture.clone());
            let preview_icons = self.sprite_catalog_preview_icons.unwrap_or(true);
            let vertical_layout = self.sprite_catalog_vertical_layout.unwrap_or(false);
            let show_ids = self.show_add_editor_ids.unwrap_or(true);
            let mut chosen = None;
            egui::ScrollArea::vertical()
                .id_salt("vanilla-custom-sprite-catalog-scroll")
                .max_height(280.0)
                .show(ui, |ui| {
                    catalog_entry_layout(ui, vertical_layout, |ui| {
                        for entry in entries {
                            let response = if preview_icons {
                                let atlas_parts =
                                    lm_render::render_atlas_lunar_magic_custom_sprite_with(
                                        custom_sprites,
                                        entry,
                                        |index| external_sprite_definition(custom_map16, index),
                                    );
                                let external_parts =
                                    lm_render::render_remapped_lunar_magic_custom_sprite_with(
                                        custom_sprites,
                                        entry,
                                        |index| external_sprite_definition(custom_map16, index),
                                    );
                                if let Some(parts) = external_parts.as_deref() {
                                    ensure_remapped_part_textures(
                                        ui.ctx(),
                                        &mut self.external_sprite_textures,
                                        parts,
                                        SpriteRasterAssets {
                                            external: external_assets,
                                            foreground_tiles: &self.foreground_tiles,
                                            layer3_tiles: &self.layer3_tiles,
                                            vanilla_tiles: &self.sprite_tiles,
                                            vanilla_palette: self.sprite_palette.as_ref(),
                                        },
                                    );
                                }
                                draw_custom_sprite_catalog_entry(
                                    ui,
                                    texture.as_ref(),
                                    animated_texture.as_ref(),
                                    entry,
                                    atlas_parts.as_deref(),
                                    external_parts.as_deref(),
                                    &self.external_sprite_textures,
                                    show_ids,
                                )
                            } else {
                                ui.selectable_label(
                                    false,
                                    if show_ids {
                                        format!(
                                            "${:02X} · E{} {}",
                                            entry.selector.sprite_number,
                                            entry.selector.extra_bits,
                                            entry.description.as_deref().unwrap_or("custom sprite")
                                        )
                                    } else {
                                        entry
                                            .description
                                            .as_deref()
                                            .unwrap_or("custom sprite")
                                            .to_owned()
                                    },
                                )
                            };
                            if response.clicked() {
                                chosen = Some(entry.selector);
                            }
                        }
                    });
                });
            if let Some(selector) = chosen {
                self.choose_custom_sprite(selector);
            }
        });
    }

    fn sprite_catalog_preview_area(
        &mut self,
        ui: &mut egui::Ui,
        custom_sprites: Option<&lm_level::SscResolvedTable>,
        external_assets: &lm_graphics::ExternalSpriteAssets,
        custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
    ) {
        if !self.sprite_catalog_preview_area.unwrap_or(true) {
            return;
        }
        let zoom = self
            .sprite_catalog_preview_zoom
            .unwrap_or(100)
            .clamp(100, 5_000);
        let scale = f32::from(zoom) / 100.0;
        let side = catalog_preview_side(zoom);
        let animation_phase =
            sprite_animation_phase(self.animation_seconds(ui.input(|input| input.time)));
        let texture = self.sprite_texture.clone();
        let animated_texture = self
            .animated_sprite_textures
            .get(usize::from(animation_phase))
            .cloned()
            .or_else(|| texture.clone());
        let custom = self
            .sprite_catalog_preview_selector
            .and_then(|selector| custom_sprites.and_then(|table| table.get(selector)));
        let (atlas_parts, external_parts) = custom.map_or((None, None), |entry| {
            (
                lm_render::render_atlas_lunar_magic_custom_sprite_with(
                    custom_sprites.expect("custom entry requires its table"),
                    entry,
                    |index| external_sprite_definition(custom_map16, index),
                ),
                lm_render::render_remapped_lunar_magic_custom_sprite_with(
                    custom_sprites.expect("custom entry requires its table"),
                    entry,
                    |index| external_sprite_definition(custom_map16, index),
                ),
            )
        });
        if let Some(parts) = external_parts.as_deref() {
            ensure_remapped_part_textures(
                ui.ctx(),
                &mut self.external_sprite_textures,
                parts,
                SpriteRasterAssets {
                    external: external_assets,
                    foreground_tiles: &self.foreground_tiles,
                    layer3_tiles: &self.layer3_tiles,
                    vanilla_tiles: &self.sprite_tiles,
                    vanilla_palette: self.sprite_palette.as_ref(),
                },
            );
        }

        ui.separator();
        ui.label(format!("Sprite preview · {zoom}%"));
        egui::ScrollArea::both()
            .id_salt("vanilla-sprite-catalog-preview-area")
            .max_height(320.0)
            .show(ui, |ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
                let painter = ui.painter_at(rect);
                draw_catalog_background(&painter, rect, false);
                if custom.is_some()
                    && let (Some(texture), Some(parts)) = (texture.as_ref(), atlas_parts.as_deref())
                {
                    draw_fitted_sprite_catalog_preview(
                        &painter,
                        texture,
                        animated_texture.as_ref(),
                        None,
                        rect,
                        parts,
                        scale,
                    );
                    return;
                }
                if custom.is_some()
                    && let Some(parts) = external_parts.as_deref()
                    && parts
                        .iter()
                        .all(|part| self.external_sprite_textures.contains_key(part))
                {
                    draw_fitted_external_sprite_catalog_preview(
                        &painter,
                        rect,
                        parts,
                        &self.external_sprite_textures,
                        scale,
                    );
                    return;
                }

                let Some(texture) = texture.as_ref() else {
                    draw_catalog_preview_unavailable(&painter, rect);
                    return;
                };
                let (vertical, level_mode) =
                    self.controller.as_ref().map_or((false, 0), |controller| {
                        let header = &controller.level().layer1.header;
                        (
                            lm_profile::smw_us_v1_level_mode(header.level_mode()).vertical,
                            header.level_mode(),
                        )
                    });
                let mut mode = sprite_catalog_preview_mode(
                    &self.sprite_form,
                    vertical,
                    level_mode,
                    self.form.sprite_tileset,
                );
                mode.alternate_display = self.silver_pow_active;
                let Some(parts) = lm_render::render_lunar_magic_standard_sprite_with_mode(
                    self.sprite_form.sprite_number,
                    mode,
                ) else {
                    draw_catalog_preview_unavailable(&painter, rect);
                    return;
                };
                draw_fitted_sprite_catalog_preview(
                    &painter,
                    texture,
                    animated_texture.as_ref(),
                    Some(self.sprite_form.sprite_number),
                    rect,
                    &parts,
                    scale,
                );
            });
    }

    fn choose_custom_sprite(&mut self, selector: lm_level::SscSpriteSelector) {
        self.prepare_editor_selector_choice();
        let Some(controller) = self.controller.as_ref() else {
            self.error = Some("native level controller is unavailable".into());
            return;
        };
        let fields = NativeSpriteRecordFields {
            y_low: self.sprite_form.y_low,
            extra_bits: selector.extra_bits,
            screen: self.sprite_form.screen,
            x: self.sprite_form.x,
            sprite_number: selector.sprite_number,
        };
        match custom_sprite_token(fields, controller.sprite_lengths()) {
            Ok(token) => {
                self.sprite_catalog_preview_selector = Some(selector);
                self.sprite_form = SpriteForm::from_token(self.sprite_form.header, Some(&token));
                self.placement_mode = Some(CanvasPlacementMode::Sprite);
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn choose_standard_sprite(&mut self, sprite_number: u8) {
        self.prepare_editor_selector_choice();
        self.sprite_catalog_preview_selector = None;
        let fields = NativeSpriteRecordFields {
            y_low: self.sprite_form.y_low,
            extra_bits: self.sprite_form.extra_bits,
            screen: self.sprite_form.screen,
            x: self.sprite_form.x,
            sprite_number,
        };
        let lengths = self
            .controller
            .as_ref()
            .map_or_else(SpriteLengthTable::standard, |controller| {
                controller.sprite_lengths().clone()
            });
        match standard_sprite_token(fields, &lengths) {
            Ok(token) => {
                self.sprite_form = SpriteForm::from_token(self.sprite_form.header, Some(&token));
                self.placement_mode = Some(CanvasPlacementMode::Sprite);
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn sprite_form_controls(&mut self, ui: &mut egui::Ui, catalog: Option<&LocalizationCatalog>) {
        egui::Grid::new("vanilla-sprite-fields").show(ui, |ui| {
            header_row(
                ui,
                &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelSpriteMemory),
                &mut self.sprite_form.sprite_memory,
                lm_level::NativeSpriteHeader::MAX_MEMORY,
            );
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelSpriteBuoyancy1,
            ));
            ui.checkbox(
                &mut self.sprite_form.sprite_buoyancy_1,
                vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelWaterLavaInteraction),
            );
            ui.end_row();
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelSpriteBuoyancy2,
            ));
            ui.checkbox(
                &mut self.sprite_form.sprite_buoyancy_2,
                vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelWaterLavaDisableLayerInteraction,
                ),
            );
            ui.end_row();
            ui.label(vanilla_text(
                catalog,
                ExtendedUiTextKey::VanillaLevelRecordBytes,
            ));
            ui.text_edit_singleline(&mut self.sprite_form.encoded);
            ui.end_row();
            header_row(
                ui,
                &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelSpriteNumber),
                &mut self.sprite_form.sprite_number,
                0xff,
            );
            header_row(
                ui,
                &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelScreen),
                &mut self.sprite_form.screen,
                0x1f,
            );
            header_row(
                ui,
                &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelX),
                &mut self.sprite_form.x,
                0x0f,
            );
            header_row(
                ui,
                &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelYLowBits),
                &mut self.sprite_form.y_low,
                0x1f,
            );
            header_row(
                ui,
                &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelExtraBits),
                &mut self.sprite_form.extra_bits,
                3,
            );
        });
    }

    fn apply_sprite_semantic_fields(&mut self) {
        let edit = self.controller.as_ref().map_or_else(
            || Err("native level controller is unavailable".into()),
            |controller| {
                self.sprite_form.semantic_edit(
                    self.selected_sprite,
                    controller.level().sprites.tokens.get(self.selected_sprite),
                    controller.sprite_lengths(),
                )
            },
        );
        let edit = match edit {
            Ok(edit) => edit,
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        let Some(controller) = self.controller.as_mut() else {
            self.error = Some("native level controller is unavailable".into());
            return;
        };
        let NativeLevelEdit::SetSpriteFields { index, fields } = edit else {
            unreachable!("semantic sprite edit is always typed fields");
        };
        let vertical =
            lm_profile::smw_us_v1_level_mode(controller.level().layer1.header.level_mode())
                .vertical;
        let mut predicted = controller.level().sprites.clone();
        let selected =
            match predicted.set_record_fields(index, fields, vertical, controller.sprite_lengths())
            {
                Ok(selected) => selected,
                Err(error) => {
                    self.error = Some(error.to_string());
                    return;
                }
            };
        match controller.apply_edits(&[NativeLevelEdit::SetSpriteFields { index, fields }]) {
            Ok(()) => {
                self.selected_sprite = selected;
                self.sprite_form = SpriteForm::from_token(
                    controller.level().sprites.header,
                    controller.level().sprites.tokens.get(selected),
                );
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn apply_sprite_result(&mut self, edit: Result<NativeLevelEdit, String>) {
        match edit {
            Ok(edit) => {
                if let Some(controller) = self.controller.as_mut() {
                    let selected = if !controller.level().sprites.expanded
                        && let NativeLevelEdit::ReplaceSprite { index, token } = &edit
                    {
                        let mut predicted = controller.level().sprites.clone();
                        predicted.tokens[*index] = token.clone();
                        match predicted.sort_legacy_records_by_screen(*index) {
                            Ok(selected) => selected,
                            Err(error) => {
                                self.error = Some(error.to_string());
                                return;
                            }
                        }
                    } else {
                        self.selected_sprite
                    };
                    match controller.apply_edits(&[edit]) {
                        Ok(()) => {
                            self.selected_sprite = selected;
                            self.sprite_form = SpriteForm::from_token(
                                controller.level().sprites.header,
                                controller.level().sprites.tokens.get(selected),
                            );
                            self.error = None;
                        }
                        Err(error) => self.error = Some(error.to_string()),
                    }
                }
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn insert_sprite(&mut self, token_count: usize) {
        let token = match crate::native_level_document_form::parse_sprite_token(
            &self.sprite_form.encoded,
        ) {
            Ok(token) => token,
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        let index = sprite_insertion_index(self.selected_sprite, token_count);
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        let selected = if controller.level().sprites.expanded {
            index
        } else {
            let mut predicted = controller.level().sprites.clone();
            if let Err(error) = predicted.insert(index, token.clone()) {
                self.error = Some(error.to_string());
                return;
            }
            match predicted.sort_legacy_records_by_screen(index) {
                Ok(selected) => selected,
                Err(error) => {
                    self.error = Some(error.to_string());
                    return;
                }
            }
        };
        match controller.apply_edits(&[NativeLevelEdit::InsertSprite { index, token }]) {
            Ok(()) => {
                self.selected_sprite = selected;
                self.sprite_form = SpriteForm::from_token(
                    controller.level().sprites.header,
                    controller.level().sprites.tokens.get(selected),
                );
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn copy_object(&mut self, ui: &egui::Ui) {
        let Some(record) = self.controller.as_ref().and_then(|controller| {
            controller
                .level()
                .layer1
                .objects
                .records
                .get(self.selected_object)
        }) else {
            return;
        };
        match crate::native_clipboard::encode_level_object(record) {
            Ok(text) => ui.ctx().copy_text(text),
            Err(error) => self.error = Some(error),
        }
    }

    fn paste_object(&mut self, text: &str, record_count: usize) {
        let index = object_insertion_index(self.selected_object, record_count);
        let records = match crate::native_clipboard::decode_level_objects(text) {
            Ok(records) if !records.is_empty() => records,
            Ok(_) => {
                self.error = Some("level-object paste requires at least one object".into());
                return;
            }
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        let inserted = index..index + records.len();
        let edits = records
            .into_iter()
            .enumerate()
            .map(|(offset, record)| ObjectEdit::Insert {
                index: index + offset,
                record,
            })
            .collect();
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        match controller.apply_edits(&[NativeLevelEdit::Objects(edits)]) {
            Ok(()) => {
                self.selected_object = index;
                self.selected_object_group = inserted.collect();
                self.canvas_entity_selection = Some(CanvasEntitySelection::Layer1Object);
                self.reload_object_form();
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn paste_layer2_object(&mut self, text: &str, record_count: usize) {
        let index = object_insertion_index(self.selected_layer2_object, record_count);
        let records = match crate::native_clipboard::decode_level_objects(text) {
            Ok(records) if !records.is_empty() => records,
            Ok(_) => {
                self.error = Some("Layer 2 object paste requires at least one object".into());
                return;
            }
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        let inserted = index..index + records.len();
        let edits = records
            .into_iter()
            .enumerate()
            .map(|(offset, record)| ObjectEdit::Insert {
                index: index + offset,
                record,
            })
            .collect::<Vec<_>>();
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        match controller.apply_layer2_object_edits(&edits) {
            Ok(()) => {
                self.selected_layer2_object = index;
                self.selected_layer2_object_group = inserted.collect();
                self.canvas_entity_selection = Some(CanvasEntitySelection::Layer2Object);
                if let Some(lm_level::NativeLayer2Data::Objects(layer2)) = controller.layer2()
                    && let Some(record) = layer2.objects.records.get(index)
                {
                    self.layer2_object_form = ObjectForm::from_record(record);
                    self.layer2_object_placement_template = Some(record.clone());
                }
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn paste_sprite(&mut self, text: &str, token_count: usize) {
        let index = sprite_insertion_index(self.selected_sprite, token_count);
        let records = match crate::native_clipboard::decode_level_sprites(text) {
            Ok(records) if !records.is_empty() => records,
            Ok(_) => {
                self.error = Some("level-sprite paste requires at least one sprite".into());
                return;
            }
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        let last_inserted = index + records.len() - 1;
        let mut edits = records
            .into_iter()
            .enumerate()
            .map(|(offset, record)| NativeLevelEdit::InsertSprite {
                index: index + offset,
                token: SpriteToken::Record(record),
            })
            .collect::<Vec<_>>();
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        let selected = if controller.level().sprites.expanded {
            last_inserted
        } else {
            let mut predicted = controller.level().sprites.clone();
            for edit in &edits {
                let NativeLevelEdit::InsertSprite { index, token } = edit else {
                    unreachable!("pasted sprite edits are insertions");
                };
                if let Err(error) = predicted.insert(*index, token.clone()) {
                    self.error = Some(error.to_string());
                    return;
                }
            }
            let selected = match predicted.sort_legacy_records_by_screen(last_inserted) {
                Ok(selected) => selected,
                Err(error) => {
                    self.error = Some(error.to_string());
                    return;
                }
            };
            edits.push(NativeLevelEdit::SortLegacySpritesByScreen {
                selected: last_inserted,
            });
            selected
        };
        match controller.apply_edits(&edits) {
            Ok(()) => {
                self.selected_sprite = selected;
                self.selected_sprite_group.clear();
                self.selected_sprite_group.push(selected);
                self.canvas_entity_selection = Some(CanvasEntitySelection::Sprite);
                self.sprite_form = SpriteForm::from_token(
                    controller.level().sprites.header,
                    controller.level().sprites.tokens.get(selected),
                );
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn move_object(&mut self, record_count: usize, down: bool) {
        let Some((before, selected)) =
            move_before_indexes(self.selected_object, record_count, down)
        else {
            return;
        };
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        match controller.apply_edits(&[NativeLevelEdit::Objects(vec![ObjectEdit::MoveBefore {
            from: self.selected_object,
            before,
        }])]) {
            Ok(()) => {
                self.selected_object = selected;
                self.reload_object_form();
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn object_move_buttons(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        record_count: usize,
    ) {
        if ui
            .add_enabled(
                self.selected_object > 0,
                egui::Button::new(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelMoveUp)),
            )
            .clicked()
        {
            self.move_object(record_count, false);
        }
        if ui
            .add_enabled(
                self.selected_object.saturating_add(1) < record_count,
                egui::Button::new(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelMoveDown,
                )),
            )
            .clicked()
        {
            self.move_object(record_count, true);
        }
    }

    fn move_layer2_object(&mut self, record_count: usize, down: bool) {
        let Some((before, selected)) =
            move_before_indexes(self.selected_layer2_object, record_count, down)
        else {
            return;
        };
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        match controller.apply_layer2_object_edits(&[ObjectEdit::MoveBefore {
            from: self.selected_layer2_object,
            before,
        }]) {
            Ok(()) => {
                self.selected_layer2_object = selected;
                if let Some(lm_level::NativeLayer2Data::Objects(layer2)) = controller.layer2()
                    && let Some(record) = layer2.objects.records.get(selected)
                {
                    self.layer2_object_form = ObjectForm::from_record(record);
                    self.layer2_object_placement_template = Some(record.clone());
                }
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn layer2_object_move_buttons(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        record_count: usize,
    ) {
        if ui
            .add_enabled(
                self.selected_layer2_object > 0,
                egui::Button::new(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelMoveUp)),
            )
            .clicked()
        {
            self.move_layer2_object(record_count, false);
        }
        if ui
            .add_enabled(
                self.selected_layer2_object.saturating_add(1) < record_count,
                egui::Button::new(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelMoveDown,
                )),
            )
            .clicked()
        {
            self.move_layer2_object(record_count, true);
        }
    }

    fn move_sprite(&mut self, token_count: usize, down: bool) {
        let Some((before, selected)) = move_before_indexes(self.selected_sprite, token_count, down)
        else {
            return;
        };
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        match controller.apply_edits(&[NativeLevelEdit::MoveSpriteBefore {
            from: self.selected_sprite,
            before,
        }]) {
            Ok(()) => {
                self.selected_sprite = selected;
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn sprite_move_buttons(
        &mut self,
        ui: &mut egui::Ui,
        catalog: Option<&LocalizationCatalog>,
        token_count: usize,
    ) {
        if ui
            .add_enabled(
                self.selected_sprite > 0,
                egui::Button::new(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelMoveUp)),
            )
            .clicked()
        {
            self.move_sprite(token_count, false);
        }
        if ui
            .add_enabled(
                self.selected_sprite.saturating_add(1) < token_count,
                egui::Button::new(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelMoveDown,
                )),
            )
            .clicked()
        {
            self.move_sprite(token_count, true);
        }
    }
}
