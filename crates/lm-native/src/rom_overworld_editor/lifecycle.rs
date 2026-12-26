use super::{
    AppState, MainLayer2Workspace, PendingClose, PendingLoad, PendingOpen, RomOverworldEditor,
    Workspace, egui,
};
use crate::{
    document_loader::{BoundedRead, LoadedDocument},
    level_editor_forms,
};
use lm_app::{
    ExtendedUiTextKey as Key, LocalizationCatalog, PaletteOwnershipFile, RevisionProfileControllers,
};
use lm_graphics::{Bgr555, GraphicsFile4bpp, GraphicsInterchangeFile, IndexedTile};
use lm_level::Map16SetFile;
use lm_project::Project;
use lm_rom::{RomImage, detect_identity};

const OVERWORLD_GRAPHICS_FILES: [usize; 4] = [0x1c, 0x1d, 0x1e, 0x1f];
const TILES_PER_NATIVE_GRAPHICS_SLOT: usize = 0x80;
const NATIVE_SPRITE_CACHE_TILES: usize = 0x3100;
const NATIVE_BASE_SUBMAP_STRIDE: usize = 0x400;
const NATIVE_SPRITE_SUBMAP_BASE: usize = 0x1c00;
const NATIVE_SPRITE_SUBMAP_STRIDE: usize = 0x200;
const NATIVE_ANIMATED_SUBMAP_BASE: usize = 0x2a00;
const NATIVE_ANIMATED_SUBMAP_STRIDE: usize = 0x100;
const VANILLA_SHARED_PALETTE_TABLE_OFFSET: usize = 0x30a0;
const VANILLA_LEVEL_DOT_CYCLE_OFFSETS: [usize; 2] = [0x56c, 0x57c];
/// Headerless LoROM PC offset of SMW US v1's overworld Layer 3 stripe-image 24-bit pointer
/// (SNES `$00:84D6`, verified from Lunar Magic `LoadOverworldLayer3Tilemap` + descriptor `+0x8A4`).
const VANILLA_OVERWORLD_LAYER3_STRIPE_POINTER_OFFSET: usize = 0x00_04d6;

pub(super) const fn mapper_rom_offset(mapper: lm_rom::Mapper, lorom_offset: usize) -> usize {
    if matches!(mapper, lm_rom::Mapper::ExLoRom) {
        0x40_0000 + lorom_offset
    } else {
        lorom_offset
    }
}

impl RomOverworldEditor {
    pub(crate) fn handles(app: &AppState) -> bool {
        let Some(identity) = app.project().and_then(|project| project.identity.as_ref()) else {
            return false;
        };
        matches!(app.mode, lm_app::EditorMode::Overworld)
            && identity.game == lm_rom::SupportedGame::SuperMarioWorld
            && identity.region == lm_rom::Region::NorthAmerica
            && identity.revision == 0
            && matches!(
                identity.mapper,
                lm_rom::Mapper::LoRom | lm_rom::Mapper::ExLoRom | lm_rom::Mapper::Sa1
            )
    }

    pub(crate) fn is_open(&self) -> bool {
        self.workspace.is_some()
            || self.main_layer2_workspace.is_some()
            || self.pending_open.is_some()
            || self.loader.is_running()
    }

    pub(crate) fn open(&mut self, app: &AppState) {
        if self.is_open() {
            return;
        }
        match app.profiled_controller_snapshot() {
            Ok(profiled) if profiled.snapshot.mode == lm_app::EditorMode::Overworld => {
                self.pending_open = Some(PendingOpen {
                    profiled,
                    slot: "0".into(),
                    rom_path: app.document_path.clone(),
                });
            }
            Ok(_) => self.error = Some("switch to overworld mode before opening the editor".into()),
            Err(profile_error) => match app
                .controller_snapshot()
                .map_err(|error| error.to_string())
                .and_then(decode_main_layer2_workspace)
            {
                Ok(workspace) => {
                    let (start, end) = default_main_search_range_for_mapper(
                        workspace.controller.mapper(),
                        workspace.image.logical_len(),
                    );
                    self.main_layer2_workspace = Some(workspace);
                    self.exgfx_form_submap = None;
                    self.layer3_form_submap = None;
                    self.event_reveal_loaded = None;
                    self.special_event_loaded = None;
                    self.level_meta_loaded = None;
                    self.main_exanim_slot_loaded = None;
                    self.ghost_events_loaded = false;
                    self.search_start = start;
                    self.search_end = end;
                    self.layer = 1;
                    self.x = 0;
                    self.y = 0;
                    self.paint_anchor = None;
                    self.brush_undo_captured = false;
                    self.tile_selection = None;
                    self.tile_clipboard = None;
                    self.dragging_player_start = None;
                    self.native_sprite_selection.clear();
                    self.native_sprite_drag = None;
                    self.native_sprite_marquee = None;
                    self.native_sprite_property_dialog = None;
                    self.animation_preview_paused = true;
                    self.map16_page = 0;
                    self.main_path = Default::default();
                    self.load_main_path_link();
                    self.main_warp = Default::default();
                    self.load_main_warp_link();
                    self.invalidate();
                }
                Err(native_error) => {
                    self.error = Some(format!(
                        "{profile_error}; built-in playable Layer 2 open also failed: {native_error}"
                    ));
                }
            },
        }
    }

    pub(crate) fn request_close(&mut self, application: bool) -> bool {
        if self.manifest_loader.is_running()
            || self.loader.is_running()
            || self.image_loader.is_running()
            || self.transfer_loader.is_running()
            || self.transfer_persistence.is_running()
        {
            self.error = Some("wait for overworld file work to finish before closing".into());
            return false;
        }
        if self.pending_open.is_some() {
            self.pending_open = None;
            return true;
        }
        if !self.has_staged_changes() {
            self.clear();
            return true;
        }
        self.pending_close = Some(if application {
            PendingClose::Application
        } else {
            PendingClose::Editor
        });
        false
    }

    pub(super) fn open_dialog(
        &mut self,
        context: &egui::Context,
        catalog: Option<&LocalizationCatalog>,
    ) {
        if self.pending_open.is_none() {
            return;
        }
        egui::Window::new(super::ow_text(catalog, Key::RomOverworldOpenTitle))
            .collapsible(false)
            .resizable(false)
            .show(context, |ui| {
                ui.label(super::ow_text(catalog, Key::RomOverworldOpenSlot));
                if let Some(pending) = self.pending_open.as_mut() {
                    ui.text_edit_singleline(&mut pending.slot);
                }
                ui.horizontal(|ui| {
                    if ui
                        .button(super::ow_text(catalog, Key::RomOverworldCancel))
                        .clicked()
                    {
                        self.pending_open = None;
                    }
                    if ui
                        .button(super::ow_text(catalog, Key::RomOverworldOpen))
                        .clicked()
                    {
                        self.finish_open();
                    }
                });
            });
    }

    fn finish_open(&mut self) {
        let Some(pending) = self.pending_open.take() else {
            return;
        };
        let slot = match parse_slot(&pending.slot) {
            Ok(slot) => slot,
            Err(error) => {
                self.error = Some(error);
                self.pending_open = Some(pending);
                return;
            }
        };
        let Some(path) = crate::dialogs::choose_palette_ownership() else {
            self.pending_open = Some(pending);
            return;
        };
        let mut requests = vec![BoundedRead::new(
            path,
            u64::try_from(PaletteOwnershipFile::MAX_FILE_LEN).unwrap_or(u64::MAX),
            "palette ownership evidence",
        )];
        if let Some(rom_path) = pending.rom_path.as_ref() {
            requests.push(BoundedRead::optional(
                rom_path.with_extension("sscov"),
                u64::try_from(lm_overworld::SSCOV_MAX_BYTES).unwrap_or(u64::MAX),
                "ROM-adjacent native overworld sprite display definitions",
            ));
            requests.push(BoundedRead::optional(
                rom_path.with_extension("s16ov"),
                u64::try_from(lm_level::S16OvSidecar::CAPACITY).unwrap_or(u64::MAX),
                "ROM-adjacent native overworld Sprite Map16 definitions",
            ));
            requests.extend(crate::ssc_sidecar_editor::external_sprite_requests(
                &rom_path.with_extension("sscov"),
            ));
        }
        match self.loader.start(requests) {
            Ok(()) => {
                self.pending_load = Some(PendingLoad {
                    open: pending,
                    slot,
                });
            }
            Err(error) => {
                self.error = Some(error);
                self.pending_open = Some(pending);
            }
        }
    }

    pub(super) fn finish_ownership_load(
        &mut self,
        result: Result<LoadedDocument, String>,
        current_revision: u64,
    ) {
        let Some(pending) = self.pending_load.take() else {
            self.error = Some("overworld ownership load lost its open request".into());
            return;
        };
        match result.and_then(|loaded| decode_loaded(&pending, loaded, current_revision)) {
            Ok(workspace) => {
                self.native_sprite.map = usize::from(workspace.slot).min(6);
                self.native_sprite.index = 0;
                self.workspace = Some(workspace);
                self.search_start.clear();
                self.search_end.clear();
                self.x = 0;
                self.y = 0;
                self.paint_anchor = None;
                self.map16_page = 0;
                self.invalidate();
            }
            Err(error) => {
                self.error = Some(error);
                self.pending_open = Some(pending.open);
            }
        }
    }

    pub(super) fn close_confirmation(
        &mut self,
        context: &egui::Context,
        catalog: Option<&LocalizationCatalog>,
    ) -> bool {
        let Some(pending) = self.pending_close else {
            return false;
        };
        let mut approved = false;
        egui::Window::new(super::ow_text(catalog, Key::RomOverworldDiscardTitle))
            .collapsible(false)
            .resizable(false)
            .show(context, |ui| {
                ui.label(if self.main_layer2_workspace.is_some() {
                    super::ow_text(catalog, Key::RomOverworldDiscardPlayableNotice)
                } else {
                    super::ow_text(catalog, Key::RomOverworldDiscardCompleteNotice)
                });
                ui.horizontal(|ui| {
                    if ui
                        .button(super::ow_text(catalog, Key::RomOverworldCancel))
                        .clicked()
                    {
                        self.pending_close = None;
                    }
                    if ui
                        .button(super::ow_text(catalog, Key::RomOverworldDiscard))
                        .clicked()
                    {
                        self.clear();
                        approved = pending == PendingClose::Application;
                    }
                });
            });
        approved
    }

    pub(super) fn show_error(
        &mut self,
        context: &egui::Context,
        catalog: Option<&LocalizationCatalog>,
    ) {
        if let Some(error) = self.error.clone() {
            egui::Window::new(super::ow_text(catalog, Key::RomOverworldErrorTitle)).show(
                context,
                |ui| {
                    ui.label(error);
                    if ui
                        .button(super::ow_text(catalog, Key::RomOverworldOk))
                        .clicked()
                    {
                        self.error = None;
                    }
                },
            );
        }
    }

    pub(super) fn clear(&mut self) {
        self.workspace = None;
        self.main_layer2_workspace = None;
        self.pending_open = None;
        self.pending_load = None;
        self.pending_close = None;
        self.transfer_kind = None;
        self.paint_anchor = None;
        self.brush_undo_captured = false;
        self.hover_cell = None;
        self.tile_selection = None;
        self.tile_clipboard = None;
        self.dragging_player_start = None;
        self.pending_subeditor = None;
        self.exgfx_form_submap = None;
        self.event_reveal_loaded = None;
        self.image_import.last_summary = None;
        self.image_loader = crate::document_loader::DocumentLoader::default();
        self.auto_confirm_editor_transition_save = false;
        self.texture = None;
        self.raw_texture = None;
        self.raw_rendered_key = None;
        self.map16_texture = None;
        self.direct_tile_texture = None;
        self.direct_tile_rendered_palette = None;
        self.direct_tile_rendered_map = None;
        self.invalidate();
    }

    pub(crate) fn commit_succeeded(&mut self) {
        let pending_transition = self.editor_transition_after_save.take();
        self.clear();
        self.editor_transition_after_save = pending_transition;
    }

    pub(crate) fn commit_succeeded_and_refresh(&mut self, app: &AppState) {
        let leaves_overworld = self
            .editor_transition_after_save
            .as_ref()
            .is_some_and(|pending| {
                !matches!(
                    pending.transition,
                    lm_app::Command::Save | lm_app::Command::SaveAs
                )
            });
        if leaves_overworld || self.main_layer2_workspace.is_none() {
            self.commit_succeeded();
            return;
        }
        let pending_transition = self.editor_transition_after_save.take();
        let saved_start = self.search_start.clone();
        let saved_end = self.search_end.clone();
        let saved_path_index = self.main_path.index;
        match app
            .controller_snapshot()
            .map_err(|error| error.to_string())
            .and_then(decode_main_layer2_workspace)
        {
            Ok(workspace) => {
                let logical_len = workspace.image.logical_len();
                let (default_start, default_end) = default_main_search_range_for_mapper(
                    workspace.controller.mapper(),
                    logical_len,
                );
                let preserved_range =
                    crate::rom_allocation::parse_search_range(&saved_start, &saved_end).ok();
                if let Some(range) = preserved_range
                    && range.end >= logical_len
                {
                    self.search_start = saved_start;
                    self.search_end = saved_end;
                } else {
                    self.search_start = default_start;
                    self.search_end = default_end;
                }
                let max_path = workspace.paths.links.len().saturating_sub(1);
                let saved_warp_index = self.main_warp.index;
                let max_warp = workspace
                    .warps
                    .as_ref()
                    .map_or(0, |w| w.links.len().saturating_sub(1));
                self.main_layer2_workspace = Some(workspace);
                self.exgfx_form_submap = None;
                self.layer3_form_submap = None;
                self.event_reveal_loaded = None;
                self.special_event_loaded = None;
                self.level_meta_loaded = None;
                self.main_exanim_slot_loaded = None;
                self.ghost_events_loaded = false;
                self.main_path.index = saved_path_index.min(max_path);
                self.main_path.loaded = None;
                self.load_main_path_link();
                self.main_warp.index = saved_warp_index.min(max_warp);
                self.main_warp.loaded = None;
                self.load_main_warp_link();
                self.paint_anchor = None;
                self.brush_undo_captured = false;
                self.hover_cell = None;
                self.native_sprite_selection.clear();
                self.native_sprite_drag = None;
                self.native_sprite_marquee = None;
                self.native_sprite_property_dialog = None;
                self.auto_confirm_editor_transition_save = false;
                self.editor_transition_after_save = pending_transition;
                self.invalidate();
            }
            Err(_) => {
                self.clear();
                self.editor_transition_after_save = pending_transition;
            }
        }
    }
}

pub(super) fn default_main_search_range(logical_len: usize) -> (String, String) {
    if logical_len <= 0x80_000 {
        ("80000".into(), "100000".into())
    } else {
        ("80000".into(), format!("{logical_len:X}"))
    }
}

pub(super) fn default_main_search_range_for_mapper(
    mapper: lm_rom::Mapper,
    logical_len: usize,
) -> (String, String) {
    if mapper == lm_rom::Mapper::ExLoRom && logical_len > 0x48_0000 {
        ("480000".into(), format!("{logical_len:X}"))
    } else {
        default_main_search_range(logical_len)
    }
}

pub(super) fn path_patch_locator_for_mapper(
    mapper: lm_rom::Mapper,
) -> lm_project::OverworldPathPatchLocator {
    let mut locator = lm_profile::smw_us_v1_overworld_path_patch_locator();
    locator.mapper = mapper;
    locator.hook_offset = mapper_rom_offset(mapper, locator.hook_offset);
    locator.fixed.mapper = mapper;
    locator.fixed.source_offset = mapper_rom_offset(mapper, locator.fixed.source_offset);
    locator.fixed.destination_offset = mapper_rom_offset(mapper, locator.fixed.destination_offset);
    locator.fixed.target_offset = mapper_rom_offset(mapper, locator.fixed.target_offset);
    locator
}

pub(super) fn player_start_layout_for_mapper(
    mapper: lm_rom::Mapper,
) -> lm_project::OverworldPlayerStartRomLayout {
    let mut layout = lm_profile::smw_us_v1_overworld_player_start_layout();
    layout.mapper = mapper;
    layout.options_offset = mapper_rom_offset(mapper, layout.options_offset);
    layout.custom_start_patch_offset = mapper_rom_offset(mapper, layout.custom_start_patch_offset);
    layout
}

pub(super) fn warp_patch_locator_for_mapper(
    mapper: lm_rom::Mapper,
) -> lm_project::OverworldWarpPatchLocator {
    let mut locator = lm_profile::smw_us_v1_overworld_warp_patch_locator();
    locator.mapper = mapper;
    locator.entry_hook_offset = mapper_rom_offset(mapper, locator.entry_hook_offset);
    locator.return_hook_offset = mapper_rom_offset(mapper, locator.return_hook_offset);
    locator.fixed.mapper = mapper;
    locator.fixed.source_vertical_offset =
        mapper_rom_offset(mapper, locator.fixed.source_vertical_offset);
    locator.fixed.source_horizontal_offset =
        mapper_rom_offset(mapper, locator.fixed.source_horizontal_offset);
    locator.fixed.destination_vertical_offset =
        mapper_rom_offset(mapper, locator.fixed.destination_vertical_offset);
    locator.fixed.destination_horizontal_offset =
        mapper_rom_offset(mapper, locator.fixed.destination_horizontal_offset);
    locator
}

pub(super) fn event_number_map_locator_for_mapper(
    mapper: lm_rom::Mapper,
) -> lm_project::OverworldEventNumberMapLocator {
    let mut locator = lm_profile::smw_us_v1_overworld_event_number_map_locator();
    locator.mapper = mapper;
    locator.legacy_probe_offset = mapper_rom_offset(mapper, locator.legacy_probe_offset);
    locator.legacy_pairs_offset = mapper_rom_offset(mapper, locator.legacy_pairs_offset);
    locator.hook_offset = mapper_rom_offset(mapper, locator.hook_offset);
    locator.runtime_offset = mapper_rom_offset(mapper, locator.runtime_offset);
    locator.fixed_map_offset = mapper_rom_offset(mapper, locator.fixed_map_offset);
    locator.extended_map_offset = mapper_rom_offset(mapper, locator.extended_map_offset);
    locator
}

pub(super) fn level_name_locator_for_mapper(
    mapper: lm_rom::Mapper,
) -> lm_project::OverworldLevelNameLocator {
    let mut locator = lm_profile::smw_us_v1_overworld_level_name_locator();
    locator.mapper = mapper;
    locator.primary_hook_offset = mapper_rom_offset(mapper, locator.primary_hook_offset);
    locator.secondary_hook_offset = mapper_rom_offset(mapper, locator.secondary_hook_offset);
    locator.fixed_runtime_offset = mapper_rom_offset(mapper, locator.fixed_runtime_offset);
    locator.vanilla_codes_offset = mapper_rom_offset(mapper, locator.vanilla_codes_offset);
    locator.vanilla_offsets_offset = mapper_rom_offset(mapper, locator.vanilla_offsets_offset);
    locator.vanilla_text_offset = mapper_rom_offset(mapper, locator.vanilla_text_offset);
    locator
}

pub(super) fn smw_exanimation_double_size_modes() -> [bool; 256] {
    let mut modes = [false; 256];
    modes[1..=3].fill(true);
    modes
}

pub(super) fn special_event_reveal_locator_for_mapper(
    mapper: lm_rom::Mapper,
) -> lm_project::SpecialEventRevealPatchLocator {
    let mut locator = lm_profile::smw_us_v1_special_event_reveal_locator();
    locator.mapper = mapper;
    locator.source_operand = mapper_rom_offset(mapper, locator.source_operand);
    locator.destination_operand = mapper_rom_offset(mapper, locator.destination_operand);
    locator.direction_operand = mapper_rom_offset(mapper, locator.direction_operand);
    locator.fixed_source = mapper_rom_offset(mapper, locator.fixed_source);
    locator.fixed_destination = mapper_rom_offset(mapper, locator.fixed_destination);
    locator.fixed_directions = mapper_rom_offset(mapper, locator.fixed_directions);
    locator.full_hook = mapper_rom_offset(mapper, locator.full_hook);
    locator.secondary_hook = mapper_rom_offset(mapper, locator.secondary_hook);
    locator.opcode_patch = mapper_rom_offset(mapper, locator.opcode_patch);
    locator.nop_patch = mapper_rom_offset(mapper, locator.nop_patch);
    locator.inline_patch = mapper_rom_offset(mapper, locator.inline_patch);
    locator.pointer_hooks = [
        mapper_rom_offset(mapper, locator.pointer_hooks[0]),
        mapper_rom_offset(mapper, locator.pointer_hooks[1]),
    ];
    locator.helper_offset = mapper_rom_offset(mapper, locator.helper_offset);
    locator
}

pub(super) fn event_reveal_locator_for_mapper(
    mapper: lm_rom::Mapper,
) -> lm_project::OverworldEventRevealLocator {
    let mut locator = lm_profile::smw_us_v1_overworld_event_reveal_locator();
    locator.mapper = mapper;
    locator.source_operand_offset = mapper_rom_offset(mapper, locator.source_operand_offset);
    locator.destination_operand_offset =
        mapper_rom_offset(mapper, locator.destination_operand_offset);
    locator
}

fn decode_main_layer2_workspace(
    snapshot: lm_app::ControllerSnapshot,
) -> Result<MainLayer2Workspace, String> {
    if snapshot.mode != lm_app::EditorMode::Overworld {
        return Err("switch to overworld mode before opening the editor".into());
    }
    let controller = lm_app::SmwMainOverworldLayer2Controller::decode(&snapshot)
        .map_err(|error| error.to_string())?;
    let mapper = snapshot.identity.mapper;
    let image =
        RomImage::from_bytes(snapshot.rom_bytes.clone()).map_err(|error| error.to_string())?;
    let project = Project::new(image.clone());
    let paths = project
        .load_overworld_path_links_detected(path_patch_locator_for_mapper(mapper))
        .map_err(|error| format!("could not load gameplay route links: {error}"))?
        .table;
    let player_starts = project
        .load_overworld_player_starts(player_start_layout_for_mapper(mapper))
        .ok();
    let warps = project
        .load_overworld_warp_links_detected(warp_patch_locator_for_mapper(mapper))
        .ok()
        .map(|loaded| loaded.table);
    let event_numbers = project
        .load_overworld_event_number_map_detected(event_number_map_locator_for_mapper(mapper))
        .ok()
        .map(|loaded| loaded.map);
    let level_names = project
        .load_overworld_level_names_detected(
            level_name_locator_for_mapper(mapper),
            lm_profile::smw_us_v1_overworld_level_name_runtime(),
        )
        .ok()
        .map(|loaded| loaded.table);
    let event_tilemaps = lm_profile::load_smw_us_v1_event_tilemaps_for_mapper(&project, mapper)
        .ok()
        .map(|loaded| loaded.buffers);
    let special_events = project
        .load_special_event_reveals_detected(special_event_reveal_locator_for_mapper(mapper))
        .ok()
        .map(|loaded| loaded.table);
    let messages = if mapper == lm_rom::Mapper::LoRom {
        lm_profile::load_smw_us_v1_overworld_messages(&project)
            .ok()
            .map(|loaded| loaded.messages)
    } else {
        None
    };
    let event_reveals = project
        .load_overworld_event_reveals_detected(event_reveal_locator_for_mapper(mapper))
        .ok()
        .map(|loaded| loaded.table);
    let native_sprite_layout = lm_profile::smw_us_v1_native_custom_overworld_sprite_layout(
        &image,
        snapshot.identity.game,
        mapper,
    )
    .ok();
    let native_sprites = native_sprite_layout.as_ref().and_then(|layout| {
        lm_app::NativeCustomOverworldSpriteController::decode(
            &snapshot,
            layout.stream,
            layout.record_sizes,
        )
        .ok()
    });
    let mut map16_snapshot = snapshot.clone();
    map16_snapshot.mode = lm_app::EditorMode::Map16;
    let map16_set = match lm_app::SmwMap16Controller::decode(&map16_snapshot) {
        Ok(controller) => controller.set().clone(),
        Err(_) if mapper != lm_rom::Mapper::LoRom => lm_level::Map16Set::default(),
        Err(error) => return Err(error.to_string()),
    };
    let graphics_layout = lm_profile::smw_us_v1_vanilla_graphics_layout_for_mapper(mapper);
    let native_sprite_graphics_cache =
        load_native_sprite_graphics_cache(&project, graphics_layout)?;
    let (overworld_settings, overworld_settings_installed) =
        match lm_profile::load_smw_us_v1_overworld_settings(&project) {
            Ok(loaded) => (loaded.settings, loaded.installed),
            Err(_) => (
                lm_level::ExpandedOverworldSettings {
                    records: std::array::from_fn(|_| {
                        lm_profile::smw_us_v1_default_special_expanded_settings_record()
                    }),
                },
                false,
            ),
        };
    let baseline_tiles = load_vanilla_yoshi_island_bg_vram(&project, graphics_layout)?;
    let baseline_gfx1c1d: Vec<IndexedTile> = baseline_tiles.iter().take(512).cloned().collect();
    let empty_exgfx = std::collections::BTreeMap::new();
    let mut tiles = baseline_tiles;
    let resolved_submap0 = resolve_submap_bg_vram(
        &project,
        graphics_layout,
        snapshot.identity.mapper,
        &baseline_gfx1c1d,
        &overworld_settings,
        0,
        &empty_exgfx,
    );
    tiles[..512].clone_from_slice(&resolved_submap0[..512]);
    let palette = load_vanilla_overworld_palette(&image, mapper, 1)?;
    let (layer1, layer1_map16) = load_vanilla_overworld_layer1(&image, mapper)?;
    let (gfx32, gfx33) = load_overworld_special_graphics(&project, graphics_layout)?;
    let layer3_border = load_overworld_layer3_border(
        &project,
        graphics_layout,
        snapshot.identity.mapper,
        &overworld_settings,
        0,
    );
    let loaded_animation_options = project
        .load_installed_overworld_animation_options(
            lm_profile::smw_us_v1_overworld_animation_options_layout_for_mapper(mapper),
        )
        .unwrap_or(lm_project::LoadedOverworldAnimationOptions {
            feature_bytes: [0; 7],
            lightning_disable_mask: 0xf7,
            runtime_installed: false,
        });
    let animation_options = crate::overworld_editor_render::decode_overworld_animation_options(
        loaded_animation_options.feature_bytes,
        loaded_animation_options.lightning_disable_mask,
    );
    let double_size_modes = smw_exanimation_double_size_modes();
    let mapper_runtime = lm_profile::smw_us_v1_expanded_exanimation_uses_mapper_runtime(
        image.logical_bytes(),
        mapper,
    )
    .unwrap_or(false);
    let detected_ow_anim = lm_profile::detect_smw_us_v1_overworld_animation_runtime_for_mapper(
        image.logical_bytes(),
        mapper,
        mapper_runtime,
    )
    .ok()
    .flatten();
    let overworld_animation_auxiliary = detected_ow_anim.as_ref().map(|rt| rt.auxiliary.clone());
    let submap_exanimation_blocks: [Option<lm_rats::RatsBlock>; 7] =
        detected_ow_anim.as_ref().map_or_else(
            || std::array::from_fn(|_| None),
            |rt| rt.submap_animations.clone(),
        );
    let submap_exanimations: [Option<lm_graphics::CompactExAnimation>; 7] =
        std::array::from_fn(|submap| {
            let block = submap_exanimation_blocks[submap].as_ref()?;
            let payload = image.logical_bytes().get(block.payload.clone())?;
            lm_graphics::CompactExAnimation::decode(payload, 32, &double_size_modes)
                .ok()
                .map(|(anim, _)| anim)
        });
    let overworld_music =
        lm_profile::load_smw_us_v1_overworld_music_for_mapper(&image, mapper).ok();
    let gameplay_options =
        lm_profile::load_smw_us_v1_overworld_gameplay_options_for_mapper(&image, mapper).ok();
    let custom_palettes =
        lm_profile::load_smw_us_v1_custom_overworld_palettes_for_mapper(&image, mapper)
            .ok()
            .and_then(|(table, _)| table);
    let loaded_silent_events =
        lm_profile::load_smw_us_v1_overworld_silent_events_for_mapper(&image, mapper).ok();
    let silent_events_grouped = loaded_silent_events.as_ref().is_some_and(|(_, storage)| {
        matches!(
            storage,
            lm_profile::SmwUsV1OverworldSilentEventStorage::Grouped { .. }
        )
    });
    let silent_events = loaded_silent_events.map(|(table, _)| table);
    let layer2_event_tiles =
        lm_profile::load_smw_us_v1_overworld_layer2_event_tiles_for_mapper(&image, mapper).ok();
    let layer2_event_groups =
        lm_profile::load_smw_us_v1_overworld_layer2_event_groups_for_mapper(&image, mapper).ok();
    let event_reveal_rules =
        lm_profile::load_smw_us_v1_overworld_event_reveal_rules_for_mapper(&image, mapper).ok();
    Ok(MainLayer2Workspace {
        image,
        controller,
        original_paths: paths.clone(),
        paths,
        paths_revision: 0,
        baseline_player_starts: player_starts.clone(),
        player_starts,
        player_starts_revision: 0,
        baseline_warps: warps.clone(),
        warps,
        warps_revision: 0,
        baseline_event_numbers: event_numbers.clone(),
        event_numbers,
        event_numbers_revision: 0,
        baseline_level_names: level_names.clone(),
        level_names,
        level_names_revision: 0,
        baseline_event_tilemaps: event_tilemaps.clone(),
        event_tilemaps,
        event_tilemaps_revision: 0,
        baseline_special_events: special_events.clone(),
        special_events,
        special_events_revision: 0,
        baseline_messages: messages.clone(),
        messages,
        messages_revision: 0,
        baseline_event_reveals: event_reveals.clone(),
        event_reveals,
        event_reveals_revision: 0,
        native_sprite_layout,
        native_sprites,
        native_sprites_revision: 0,
        palette,
        palette_overrides: std::array::from_fn(|_| None),
        baseline_custom_palettes: custom_palettes.clone(),
        custom_palettes,
        palette_revision: 0,
        baseline_silent_events: silent_events.clone(),
        silent_events,
        silent_events_grouped,
        silent_events_upgrade_grouped: false,
        silent_events_revision: 0,
        baseline_layer2_event_tiles: layer2_event_tiles.clone(),
        layer2_event_tiles,
        layer2_event_tiles_revision: 0,
        baseline_layer2_event_groups: layer2_event_groups.clone(),
        layer2_event_groups,
        layer2_event_groups_revision: 0,
        event_reveal_rules,
        baseline_layer1: layer1.clone(),
        layer1,
        layer1_revision: 0,
        baseline_layer1_map16: layer1_map16.clone(),
        layer1_map16,
        layer1_map16_revision: 0,
        baseline_gfx1c1d,
        gfx1c_override: None,
        gfx1d_override: None,
        gfx1e_override: None,
        baseline_overworld_settings: overworld_settings.clone(),
        overworld_settings,
        overworld_settings_installed,
        overworld_settings_revision: 0,
        exgfx_overrides: std::collections::BTreeMap::new(),
        active_vram_submap: 0,
        gfx_revision: 0,
        baseline_animation_options: animation_options,
        animation_options_revision: 0,
        baseline_submap_exanimations: submap_exanimations.clone(),
        submap_exanimation_blocks,
        overworld_animation_auxiliary,
        submap_exanimations_revision: 0,
        baseline_overworld_music: overworld_music,
        overworld_music,
        overworld_music_revision: 0,
        baseline_gameplay_options: gameplay_options.clone(),
        gameplay_options,
        gameplay_options_revision: 0,
        undo_stack: Vec::new(),
        redo_stack: Vec::new(),
        assets: crate::overworld_editor_render::OverworldAssets {
            map16: Map16SetFile { set: map16_set },
            graphics: GraphicsInterchangeFile {
                source_slot: u16::try_from(OVERWORLD_GRAPHICS_FILES[0]).unwrap_or_default(),
                graphics: GraphicsFile4bpp { tiles },
            },
            native_sprite_graphics_cache,
            external_sprite_assets: lm_graphics::ExternalSpriteAssets::default(),
            gfx32,
            gfx33,
            built_in_animation_addresses: load_builtin_overworld_animation_addresses(&project)?,
            built_in_level_dot_palette: load_builtin_overworld_level_dot_palette(&project)?,
            built_in_lightning: load_builtin_overworld_lightning(&project)?,
            animation_options,
            animation_options_runtime_installed: loaded_animation_options.runtime_installed,
            animation_options_layout_supported: true,
            animation_lightning_unused_low_bit: loaded_animation_options.lightning_disable_mask & 1
                != 0,
            global_animation: None,
            submap_exanimations,
            layer3_border,
        },
    })
}

fn load_vanilla_overworld_layer1(
    image: &RomImage,
    mapper: lm_rom::Mapper,
) -> Result<(lm_overworld::OverworldLayer, Map16SetFile), String> {
    // SNES $0C:F7DF and $05:D000 converted to headerless LoROM file offsets (shifted on ExLoROM).
    let tilemap_offset = mapper_rom_offset(mapper, 0x06_77df);
    let map16_offset = mapper_rom_offset(mapper, 0x02_d000);
    let tilemap = image
        .read(tilemap_offset, 0x800)
        .map_err(|error| error.to_string())?;
    // The ROM stores four 16x16-tile SNES screens consecutively, not as one
    // row-major 32x32 editor surface. Reassemble those screens before rendering.
    let mut tiles = vec![0_u16; 64 * 32];
    for plane in 0..2 {
        for y in 0..32 {
            for x in 0..32 {
                let screen = (y / 16) * 2 + x / 16;
                let within = (y % 16) * 16 + x % 16;
                tiles[y * 64 + plane * 32 + x] =
                    u16::from(tilemap[plane * 0x400 + screen * 0x100 + within]);
            }
        }
    }
    let layer = lm_overworld::OverworldLayer::new(64, 32, tiles)
        .map_err(|_| "could not assemble vanilla overworld Layer 1".to_string())?;
    let bytes = image
        .read(map16_offset, 772 * 2)
        .map_err(|error| error.to_string())?;
    let mut page = lm_level::Map16Page::new(vec![lm_level::Map16Tile::default(); 256])
        .map_err(|_| "could not allocate vanilla overworld Map16 page".to_string())?;
    for (index, chunk) in bytes.chunks_exact(8).enumerate() {
        page.tiles[index] = lm_level::Map16Tile {
            top_left: lm_level::Subtile(u16::from_le_bytes([chunk[0], chunk[1]])),
            bottom_left: lm_level::Subtile(u16::from_le_bytes([chunk[2], chunk[3]])),
            top_right: lm_level::Subtile(u16::from_le_bytes([chunk[4], chunk[5]])),
            bottom_right: lm_level::Subtile(u16::from_le_bytes([chunk[6], chunk[7]])),
            acts_like: 0,
        };
    }
    Ok((
        layer,
        Map16SetFile {
            set: lm_level::Map16Set { pages: vec![page] },
        },
    ))
}

fn load_vanilla_yoshi_island_bg_vram(
    project: &Project,
    layout: lm_project::GraphicsRomLayout,
) -> Result<Vec<IndexedTile>, String> {
    // UploadGraphicsFiles ($00A9DA), tileset $12. The editor renderer's graphics interchange is
    // relative to BG VRAM $100, so the four vanilla slots begin at tile zero here. Some vanilla
    // streams decompress into padded $1000-byte buffers, but the original non-LM upload loop
    // consumes the first $C00 bytes as 128 3bpp tiles and expands them into 4bpp VRAM.
    let blank = IndexedTile::new([0; IndexedTile::PIXEL_COUNT]);
    let mut result = vec![blank.clone(); 0x400];
    for (file, destination, high_palette_half) in [
        (0x1c, 0x000, false),
        (0x1d, 0x080, false),
        (0x08, 0x100, true),
        (0x1e, 0x180, true),
    ] {
        let decoded = project
            .load_decompressed_graphics_file(file, layout)
            .map_err(|error| format!("could not load Yoshi's Island GFX{file:02X}: {error}"))?;
        let consumed = decoded.get(..0x0c00).ok_or_else(|| {
            format!("Yoshi's Island GFX{file:02X} is shorter than its vanilla $C00-byte upload")
        })?;
        let mut tiles = lm_graphics::decode_planar_tiles(consumed, 3)
            .map_err(|error| format!("could not decode Yoshi's Island GFX{file:02X}: {error}"))?;
        if high_palette_half {
            // UploadGraphicsFiles_UploadGFXFile ($00AA6B) synthesizes plane 3 as the OR of
            // planes 0-2 for GFX08/GFX1E. Equivalently, every nonzero indexed pixel gains bit 3.
            for tile in &mut tiles {
                let pixels = std::array::from_fn(|index| {
                    let pixel = tile.pixels()[index];
                    if pixel == 0 { 0 } else { pixel | 8 }
                });
                *tile = IndexedTile::new(pixels);
            }
        }
        if tiles.len() > 0x80 {
            return Err(format!(
                "Yoshi's Island GFX{file:02X} exceeds its $80-tile VRAM slot"
            ));
        }
        tiles.resize(0x80, blank.clone());
        result[destination..destination + 0x80].clone_from_slice(&tiles);
    }
    Ok(result)
}

fn decode_overworld_gfx_bytes(
    bytes: &[u8],
    high_palette_half: bool,
    prefer_4bpp: bool,
) -> Option<Vec<IndexedTile>> {
    let blank = IndexedTile::new([0; IndexedTile::PIXEL_COUNT]);
    let mut tiles = if prefer_4bpp && bytes.len() >= 0x1000 {
        lm_graphics::decode_planar_tiles(&bytes[..0x1000], 4).ok()?
    } else if bytes.len() >= 0x0c00 {
        let mut decoded = lm_graphics::decode_planar_tiles(&bytes[..0x0c00], 3).ok()?;
        if high_palette_half {
            for tile in &mut decoded {
                let pixels = std::array::from_fn(|index| {
                    let pixel = tile.pixels()[index] & 7;
                    if pixel == 0 { 0 } else { pixel | 8 }
                });
                *tile = IndexedTile::new(pixels);
            }
        }
        decoded
    } else if bytes.len() >= 0x0800 {
        lm_graphics::decode_planar_tiles(&bytes[..0x0800], 2).ok()?
    } else {
        return None;
    };
    tiles.truncate(0x80);
    tiles.resize(0x80, blank);
    Some(tiles)
}

pub(super) fn load_overworld_graphics_slot(
    project: &Project,
    graphics_layout: lm_project::GraphicsRomLayout,
    mapper: lm_rom::Mapper,
    file_number: u16,
    high_palette_half: bool,
) -> Option<Vec<IndexedTile>> {
    if file_number == 0x7f {
        return None;
    }
    let has_4bpp = lm_profile::has_smw_us_v1_4bpp_graphics_prerequisite(&project.rom);
    let slot = usize::from(file_number);
    if slot < graphics_layout.pointers.entries {
        let decoded = project
            .load_decompressed_graphics_file(slot, graphics_layout)
            .ok()?;
        return decode_overworld_gfx_bytes(&decoded, high_palette_half, has_4bpp);
    }
    if !(0x80..=0xfff).contains(&file_number) {
        return None;
    }
    let route =
        lm_profile::smw_us_v1_exgraphics_pointer_in_rom(&project.rom, file_number, mapper).ok()?;
    let pointer = project.rom.read(route.pointer_offset, 3).ok()?;
    if pointer == [0, 0, 0] || pointer == [0xff, 0xff, 0xff] {
        return None;
    }
    let single_layout = lm_project::GraphicsRomLayout {
        mapper,
        pointers: lm_project::LevelPointerTable {
            offset: route.pointer_offset,
            entries: 1,
            stride: 3,
        },
        split_pointer_planes: None,
        compression: graphics_layout.compression,
        maximum_compressed_len: graphics_layout.maximum_compressed_len,
        maximum_decompressed_len: graphics_layout.maximum_decompressed_len,
    };
    let decoded = project
        .load_decompressed_graphics_file(0, single_layout)
        .ok()?;
    let prefer_4bpp = has_4bpp || file_number >= 0xe00;
    decode_overworld_gfx_bytes(&decoded, high_palette_half, prefer_4bpp)
}

pub(super) fn resolve_submap_bg_vram(
    project: &Project,
    graphics_layout: lm_project::GraphicsRomLayout,
    mapper: lm_rom::Mapper,
    baseline_vanilla: &[IndexedTile],
    settings: &lm_level::ExpandedOverworldSettings,
    submap: usize,
    exgfx_overrides: &std::collections::BTreeMap<u16, Vec<IndexedTile>>,
) -> Vec<IndexedTile> {
    let blank = IndexedTile::new([0; IndexedTile::PIXEL_COUNT]);
    let mut result = vec![blank.clone(); 512];
    for (index, tile) in baseline_vanilla.iter().take(512).enumerate() {
        result[index] = tile.clone();
    }
    let Some(record) = settings.records.get(submap) else {
        return result;
    };
    let bypass = lm_level::ExpandedLevelHeader::from(record).super_graphics_bypass();
    if !bypass.enabled {
        return result;
    }
    for (slot_index, (destination, high_half)) in [
        (0x000usize, false),
        (0x080, false),
        (0x100, true),
        (0x180, true),
    ]
    .into_iter()
    .enumerate()
    {
        let file = bypass.foreground_background[slot_index];
        if file == 0x7f {
            continue;
        }
        if let Some(staged) = exgfx_overrides.get(&file) {
            for i in 0..0x80 {
                let raw = staged.get(i).cloned().unwrap_or_else(|| blank.clone());
                result[destination + i] = if high_half {
                    let pixels = std::array::from_fn(|p| {
                        let v = raw.pixels()[p] & 7;
                        if v == 0 { 0 } else { v | 8 }
                    });
                    IndexedTile::new(pixels)
                } else {
                    raw
                };
            }
        } else if let Some(loaded) =
            load_overworld_graphics_slot(project, graphics_layout, mapper, file, high_half)
        {
            result[destination..destination + 0x80].clone_from_slice(&loaded[..0x80]);
        }
    }
    result
}

fn load_raw_graphics_or_exgfx_bytes(
    project: &Project,
    graphics_layout: lm_project::GraphicsRomLayout,
    mapper: lm_rom::Mapper,
    file_number: u16,
) -> Option<Vec<u8>> {
    if file_number == 0x7f {
        return None;
    }
    let slot = usize::from(file_number);
    if slot < graphics_layout.pointers.entries {
        return project
            .load_decompressed_graphics_file(slot, graphics_layout)
            .ok();
    }
    if !(0x80..=0xfff).contains(&file_number) {
        return None;
    }
    let route =
        lm_profile::smw_us_v1_exgraphics_pointer_in_rom(&project.rom, file_number, mapper).ok()?;
    let pointer = project.rom.read(route.pointer_offset, 3).ok()?;
    if pointer == [0, 0, 0] || pointer == [0xff, 0xff, 0xff] {
        return None;
    }
    let single_layout = lm_project::GraphicsRomLayout {
        mapper,
        pointers: lm_project::LevelPointerTable {
            offset: route.pointer_offset,
            entries: 1,
            stride: 3,
        },
        split_pointer_planes: None,
        compression: graphics_layout.compression,
        maximum_compressed_len: graphics_layout.maximum_compressed_len,
        maximum_decompressed_len: graphics_layout.maximum_decompressed_len,
    };
    project
        .load_decompressed_graphics_file(0, single_layout)
        .ok()
}

pub(super) fn decode_stripe_tilemap_to_vram5000(
    rom: &RomImage,
    start_offset: usize,
) -> Option<Vec<u16>> {
    const BLANK: u16 = 0x38fc;
    let mut tilemap = vec![BLANK; 0x1000];
    let mut cursor = start_offset;
    let mut wrote_any = false;
    let mut consumed = 0usize;
    while consumed < 0x8000 {
        let header = rom.read(cursor, 1).ok()?;
        if header[0] & 0x80 != 0 {
            break;
        }
        let header = rom.read(cursor, 4).ok()?;
        let address = usize::from(u16::from_be_bytes([header[0] & 0x7f, header[1]]));
        let vertical = header[2] & 0x80 != 0;
        let rle = header[2] & 0x40 != 0;
        let raw_len = usize::from(u16::from_be_bytes([header[2] & 0x3f, header[3]]));
        let increment = if vertical { 32 } else { 1 };
        cursor = cursor.checked_add(4)?;
        if rle {
            let byte_len = raw_len + 2;
            let words = byte_len / 2;
            let data = rom.read(cursor, 2).ok()?;
            let word = u16::from_le_bytes([data[0], data[1]]);
            cursor = cursor.checked_add(2)?;
            consumed += 6;
            for i in 0..words {
                let target = (address + i * increment) & 0x7fff;
                if (0x5000..0x6000).contains(&target) {
                    tilemap[target - 0x5000] = word;
                    if word != BLANK {
                        wrote_any = true;
                    }
                }
            }
        } else {
            let byte_len = raw_len + 1;
            let words = byte_len / 2;
            let data = rom.read(cursor, byte_len).ok()?;
            cursor = cursor.checked_add(byte_len)?;
            consumed += 4 + byte_len;
            for i in 0..words {
                let word = u16::from_le_bytes([data[i * 2], data[i * 2 + 1]]);
                let target = (address + i * increment) & 0x7fff;
                if (0x5000..0x6000).contains(&target) {
                    tilemap[target - 0x5000] = word;
                    if word != BLANK {
                        wrote_any = true;
                    }
                }
            }
        }
    }
    wrote_any.then_some(tilemap)
}

pub(super) fn load_overworld_layer3_border(
    project: &Project,
    graphics_layout: lm_project::GraphicsRomLayout,
    mapper: lm_rom::Mapper,
    settings: &lm_level::ExpandedOverworldSettings,
    submap: usize,
) -> Option<crate::overworld_editor_render::OverworldLayer3Border> {
    let record_bytes = settings.records.get(submap).map(|r| *r.encoded());
    let l3_record = record_bytes.map(lm_overworld::OverworldLayer3SettingsRecord::from_bytes);
    let defaults: [u16; 4] = [0x28, 0x29, 0x2a, 0x2b];
    let blank = IndexedTile::new([0; IndexedTile::PIXEL_COUNT]);
    let mut tiles = vec![blank.clone(); 512];
    let mut loaded_any_gfx = false;
    for (slot, default_file) in defaults.into_iter().enumerate() {
        let file = l3_record
            .as_ref()
            .filter(|r| r.uses_custom_graphics())
            .and_then(|r| r.graphics_file(3 - slot))
            .filter(|&f| f != 0x7f)
            .unwrap_or(default_file);
        if let Some(bytes) =
            load_raw_graphics_or_exgfx_bytes(project, graphics_layout, mapper, file)
            && let Some(slice) = bytes.get(..0x0800)
            && let Ok(mut decoded) = lm_graphics::decode_planar_tiles(slice, 2)
        {
            decoded.truncate(128);
            decoded.resize(128, blank.clone());
            tiles[slot * 128..(slot + 1) * 128].clone_from_slice(&decoded);
            loaded_any_gfx = true;
        }
    }
    if !loaded_any_gfx {
        return None;
    }
    let tilemap = if let Some(record) = l3_record.as_ref().filter(|r| r.uses_custom_tilemap()) {
        const POS_WORDS: [usize; 4] = [0x0000, 0x0000, 0x0000, 0x0800];
        const SIZE_BYTES: [usize; 4] = [0x2000, 0x1000, 0x0800, 0x0000];
        let word_offset = POS_WORDS[usize::from(record.tilemap_position() & 3)];
        let byte_len =
            SIZE_BYTES[usize::from(record.tilemap_size() & 3)].min((0x1000 - word_offset) * 2);
        let bytes = load_raw_graphics_or_exgfx_bytes(
            project,
            graphics_layout,
            mapper,
            record.tilemap_file(),
        )?;
        let mut map = vec![0x38fc_u16; 0x1000];
        for (i, chunk) in bytes[..byte_len.min(bytes.len())]
            .chunks_exact(2)
            .enumerate()
        {
            if let Some(slot) = map.get_mut(word_offset + i) {
                *slot = u16::from_le_bytes([chunk[0], chunk[1]]);
            }
        }
        map
    } else {
        let ptr_offset = mapper_rom_offset(mapper, VANILLA_OVERWORLD_LAYER3_STRIPE_POINTER_OFFSET);
        let ptr = project.rom.read(ptr_offset, 3).ok()?;
        if ptr == [0, 0, 0] || ptr == [0xff, 0xff, 0xff] {
            return None;
        }
        let snes = u32::from_le_bytes([ptr[0], ptr[1], ptr[2], 0]);
        let pc = lm_rom::snes_to_pc(mapper, snes).ok()?;
        decode_stripe_tilemap_to_vram5000(&project.rom, pc)?
    };
    Some(crate::overworld_editor_render::OverworldLayer3Border {
        tilemap: tilemap[..0x400].to_vec(),
        tiles,
    })
}

pub(super) fn load_vanilla_overworld_palette(
    image: &RomImage,
    mapper: lm_rom::Mapper,
    submap: usize,
) -> Result<lm_graphics::Palette, String> {
    load_vanilla_overworld_palette_for_mode(image, mapper, submap, false)
}

pub(super) fn load_vanilla_overworld_palette_for_mode(
    image: &RomImage,
    mapper: lm_rom::Mapper,
    submap: usize,
    special_world: bool,
) -> Result<lm_graphics::Palette, String> {
    // BufferPalettesRoutines_Overworld ($00AD25) & InitializeDefaultOverworldPalette ($004C0540).
    const AREA_SELECT: [usize; 7] = [1, 0, 3, 4, 3, 5, 2];
    // SNES bank-$00 addresses converted to headerless LoROM file offsets (shifted on ExLoROM).
    let base_area = if special_world {
        lm_profile::SMW_US_V1_VANILLA_OVERWORLD_SPECIAL_PALETTE_OFFSET
    } else {
        0x00_33d8
    };
    let area_offset = mapper_rom_offset(mapper, base_area);
    let object_offset = mapper_rom_offset(mapper, 0x00_3528);
    let sprite_offset = mapper_rom_offset(mapper, 0x00_357c);
    let layer3_offset = mapper_rom_offset(mapper, 0x00_35ec);
    let area = *AREA_SELECT
        .get(submap)
        .ok_or("overworld submap palette index is out of range")?;
    let mut colors = vec![lm_graphics::Bgr555(0); 256];
    let mut copy_rows =
        |source: usize, destination: usize, width: usize, rows: usize| -> Result<(), String> {
            let bytes = image
                .read(source, width * rows * 2)
                .map_err(|error| error.to_string())?;
            for row in 0..rows {
                for column in 0..width {
                    let at = (row * width + column) * 2;
                    colors[destination + row * 16 + column] =
                        lm_graphics::Bgr555(u16::from_le_bytes([bytes[at], bytes[at + 1]]));
                }
            }
            Ok(())
        };
    // The 65c816 routine's width/row arguments are inclusive loop counters.
    copy_rows(area_offset + area * 28 * 2, 65, 7, 4)?;
    copy_rows(object_offset, 41, 7, 6)?;
    copy_rows(sprite_offset, 129, 7, 8)?;
    copy_rows(layer3_offset, 8, 8, 2)?;
    colors[0] = lm_graphics::Bgr555(0x01fe);
    Ok(lm_graphics::Palette { colors })
}

pub(super) fn save_vanilla_overworld_palette_for_mode(
    rom: &mut RomImage,
    mapper: lm_rom::Mapper,
    submap: usize,
    special_world: bool,
    palette: &lm_graphics::Palette,
) -> Result<(), String> {
    const AREA_SELECT: [usize; 7] = [1, 0, 3, 4, 3, 5, 2];
    let base_area = if special_world {
        lm_profile::SMW_US_V1_VANILLA_OVERWORLD_SPECIAL_PALETTE_OFFSET
    } else {
        0x00_33d8
    };
    let area_offset = mapper_rom_offset(mapper, base_area);
    let object_offset = mapper_rom_offset(mapper, 0x00_3528);
    let sprite_offset = mapper_rom_offset(mapper, 0x00_357c);
    let layer3_offset = mapper_rom_offset(mapper, 0x00_35ec);
    let area = *AREA_SELECT
        .get(submap)
        .ok_or("overworld submap palette index is out of range")?;
    let mut write_rows = |destination: usize,
                          source_index: usize,
                          width: usize,
                          rows: usize|
     -> Result<(), String> {
        let mut bytes = Vec::with_capacity(width * rows * 2);
        for row in 0..rows {
            for column in 0..width {
                let color = palette
                    .colors
                    .get(source_index + row * 16 + column)
                    .copied()
                    .ok_or("overworld palette is truncated")?;
                bytes.extend_from_slice(&color.0.to_le_bytes());
            }
        }
        rom.write(destination, &bytes)
            .map_err(|error| error.to_string())
    };
    write_rows(area_offset + area * 28 * 2, 65, 7, 4)?;
    write_rows(object_offset, 41, 7, 6)?;
    write_rows(sprite_offset, 129, 7, 8)?;
    write_rows(layer3_offset, 8, 8, 2)?;
    Ok(())
}

fn parse_slot(value: &str) -> Result<u16, String> {
    level_editor_forms::parse_hex_u16(value, "overworld slot")
}

fn decode_loaded(
    pending: &PendingLoad,
    loaded: LoadedDocument,
    current_revision: u64,
) -> Result<Workspace, String> {
    crate::rom_load::ensure_current_revision(
        pending.open.profiled.snapshot.revision,
        current_revision,
        "overworld ownership evidence",
    )?;
    let mut files = loaded.files.into_iter();
    let (_, bytes) = files
        .next()
        .ok_or("overworld ownership loader omitted its required first input")?;
    let ownership = PaletteOwnershipFile::decode(&bytes)
        .map_err(|error| error.to_string())?
        .ownership;
    let profiled = pending.open.profiled.clone();
    let controller = profiled
        .profile
        .decode_overworld(
            &profiled.snapshot,
            usize::from(pending.slot),
            ownership.clone(),
        )
        .map_err(|error| error.to_string())?;
    let image = RomImage::from_bytes(profiled.snapshot.rom_bytes.clone())
        .map_err(|error| error.to_string())?;
    let native_sprite_layout = lm_profile::smw_us_v1_native_custom_overworld_sprite_layout(
        &image,
        profiled.snapshot.identity.game,
        profiled.snapshot.identity.mapper,
    )
    .map_err(|error| error.to_string())?;
    let native_sprites = lm_app::NativeCustomOverworldSpriteController::decode(
        &profiled.snapshot,
        native_sprite_layout.stream,
        native_sprite_layout.record_sizes,
    )
    .map_err(|error| error.to_string())?;
    let mut assets = decode_overworld_assets(&profiled)?;
    let definitions_path = pending
        .open
        .rom_path
        .as_ref()
        .map(|path| path.with_extension("sscov"));
    let map16_path = pending
        .open
        .rom_path
        .as_ref()
        .map(|path| path.with_extension("s16ov"));
    let (native_files, external_files): (Vec<_>, Vec<_>) = files.partition(|(path, _)| {
        Some(path) == definitions_path.as_ref() || Some(path) == map16_path.as_ref()
    });
    let native_appearances =
        decode_native_appearance_siblings(pending.open.rom_path.as_deref(), native_files)?;
    assets.external_sprite_assets =
        crate::ssc_sidecar_editor::decode_external_sprite_assets(external_files.into_iter())?;
    let baseline_animation_options = assets.animation_options;
    Ok(Workspace {
        controller,
        profiled,
        slot: pending.slot,
        image,
        ownership,
        assets,
        baseline_animation_options,
        native_appearances,
        native_sprites,
        native_sprite_layout,
    })
}

fn decode_native_appearance_siblings(
    rom_path: Option<&std::path::Path>,
    files: Vec<(std::path::PathBuf, Vec<u8>)>,
) -> Result<Option<lm_render::NativeOverworldAppearancePair>, String> {
    let Some(rom_path) = rom_path else {
        if files.is_empty() {
            return Ok(None);
        }
        return Err("overworld loader returned native sidecars without a ROM document path".into());
    };
    let definitions_path = rom_path.with_extension("sscov");
    let map16_path = rom_path.with_extension("s16ov");
    let mut definitions = None;
    let mut map16 = None;
    for (path, bytes) in files {
        if path == definitions_path && definitions.is_none() {
            definitions = Some(bytes);
        } else if path == map16_path && map16.is_none() {
            map16 = Some(bytes);
        } else {
            return Err(format!(
                "overworld loader returned an unexpected or duplicate sidecar: {}",
                path.display()
            ));
        }
    }
    if definitions.is_none() && map16.is_none() {
        return Ok(None);
    }
    Ok(Some(lm_render::NativeOverworldAppearancePair {
        definitions: lm_overworld::NativeOverworldSpriteSidecar::decode(
            definitions.as_deref().unwrap_or_default(),
        )
        .map_err(|error| error.to_string())?,
        sprite_map16: lm_level::S16OvSidecar::decode(map16.as_deref().unwrap_or_default())
            .map_err(|error| error.to_string())?,
    }))
}

fn decode_overworld_assets(
    profiled: &lm_app::ProfiledControllerSnapshot,
) -> Result<crate::overworld_editor_render::OverworldAssets, String> {
    let map16 = profiled
        .profile
        .decode_map16(&profiled.snapshot)
        .map_err(|error| error.to_string())?;
    let image = RomImage::from_bytes(profiled.snapshot.rom_bytes.clone())
        .map_err(|error| error.to_string())?;
    let project = Project::new(image);
    let mut tiles =
        Vec::with_capacity(OVERWORLD_GRAPHICS_FILES.len() * TILES_PER_NATIVE_GRAPHICS_SLOT);
    for file_number in OVERWORLD_GRAPHICS_FILES {
        let slot = project
            .load_graphics_file(file_number, profiled.profile.graphics)
            .map_err(|error| format!("could not load overworld GFX{file_number:02X}: {error}"))?
            .tiles;
        append_overworld_graphics_slot(&mut tiles, file_number, slot)?;
    }
    let (gfx32, gfx33) = load_overworld_special_graphics(&project, profiled.profile.graphics)?;
    let animation_options_layout_supported = profiled.profile.game
        == lm_rom::SupportedGame::SuperMarioWorld
        && profiled.profile.region == lm_rom::Region::NorthAmerica
        && profiled.profile.revision == 0;
    let animation_options = if animation_options_layout_supported {
        let mapper = profiled.snapshot.identity.mapper;
        let mapper_runtime = lm_profile::smw_us_v1_expanded_exanimation_uses_mapper_runtime(
            project.rom.logical_bytes(),
            mapper,
        )
        .map_err(|error| error.to_string())?;
        lm_profile::detect_smw_us_v1_overworld_animation_runtime_for_mapper(
            project.rom.logical_bytes(),
            mapper,
            mapper_runtime,
        )
        .map_err(|error| format!("could not authenticate overworld animation runtime: {error}"))?;
        project
            .load_installed_overworld_animation_options(
                lm_profile::smw_us_v1_overworld_animation_options_layout_for_mapper(mapper),
            )
            .map_err(|error| error.to_string())?
    } else {
        lm_project::LoadedOverworldAnimationOptions {
            feature_bytes: [0; 7],
            lightning_disable_mask: 0xf7,
            runtime_installed: false,
        }
    };
    Ok(crate::overworld_editor_render::OverworldAssets {
        map16: Map16SetFile {
            set: map16.set().clone(),
        },
        graphics: GraphicsInterchangeFile {
            source_slot: u16::try_from(OVERWORLD_GRAPHICS_FILES[0]).unwrap_or_default(),
            graphics: GraphicsFile4bpp { tiles },
        },
        native_sprite_graphics_cache: load_native_sprite_graphics_cache(
            &project,
            profiled.profile.graphics,
        )?,
        external_sprite_assets: lm_graphics::ExternalSpriteAssets::default(),
        gfx32,
        gfx33,
        built_in_animation_addresses: load_builtin_overworld_animation_addresses(&project)?,
        built_in_level_dot_palette: load_builtin_overworld_level_dot_palette(&project)?,
        built_in_lightning: load_builtin_overworld_lightning(&project)?,
        animation_options: crate::overworld_editor_render::decode_overworld_animation_options(
            animation_options.feature_bytes,
            animation_options.lightning_disable_mask,
        ),
        animation_options_runtime_installed: animation_options.runtime_installed,
        animation_options_layout_supported,
        animation_lightning_unused_low_bit: animation_options.lightning_disable_mask & 1 != 0,
        global_animation: load_global_overworld_exanimation(&project, &profiled.profile)?,
        submap_exanimations: std::array::from_fn(|_| None),
        layer3_border: None,
    })
}

fn load_global_overworld_exanimation(
    project: &Project,
    profile: &lm_profile::RevisionProfile,
) -> Result<Option<lm_graphics::CompactExAnimation>, String> {
    match project.load_installed_global_exanimation(
        profile.exanimation_installation,
        &profile.exanimation_double_size_modes,
    ) {
        Ok(lm_project::InstalledAsset::Present(animation)) => Ok(Some(animation)),
        Ok(lm_project::InstalledAsset::SubsystemAbsent | lm_project::InstalledAsset::SlotEmpty) => {
            Ok(None)
        }
        Err(lm_project::ExAnimationIoError::GlobalPointerLocatorUnavailable) => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

fn load_builtin_overworld_level_dot_palette(
    project: &Project,
) -> Result<Option<[[Bgr555; 8]; 2]>, String> {
    let logical = project.rom.logical_bytes();
    let mut cycles = [[Bgr555(0); 8]; 2];
    for (cycle, relative) in cycles.iter_mut().zip(VANILLA_LEVEL_DOT_CYCLE_OFFSETS) {
        let start = VANILLA_SHARED_PALETTE_TABLE_OFFSET + relative;
        let bytes = logical
            .get(start..start + 16)
            .ok_or("vanilla overworld level-dot palette cycle is outside the ROM")?;
        for (color, pair) in cycle.iter_mut().zip(bytes.chunks_exact(2)) {
            *color = Bgr555(u16::from_le_bytes([pair[0], pair[1]]));
        }
    }
    // The descriptor's shared-palette block is relocatable in installed ROMs. Until that
    // descriptor is modeled, authenticate the vanilla table shape instead of animating from an
    // unrelated region at the old address.
    if cycles.iter().flatten().any(|color| color.0 & 0x8000 != 0)
        || cycles
            .iter()
            .any(|cycle| cycle.iter().all(|color| *color == cycle[0]))
    {
        Ok(None)
    } else {
        Ok(Some(cycles))
    }
}

fn load_builtin_overworld_lightning(
    project: &Project,
) -> Result<Option<crate::overworld_editor_render::BuiltInOverworldLightning>, String> {
    let identity = project
        .identity
        .clone()
        .or_else(|| detect_identity(&project.rom).ok())
        .ok_or("built-in overworld lightning requires an authenticated ROM identity")?;
    lm_profile::probe_builtin_overworld_lightning_sources(
        &project.rom,
        identity.game,
        identity.region,
        identity.mapper,
    )
    .map(|sources| {
        sources.map(
            |lm_profile::BuiltInOverworldLightningSources {
                 selectors,
                 delays,
                 initial_colors,
                 ..
             }| crate::overworld_editor_render::BuiltInOverworldLightning {
                selectors,
                delays,
                initial_colors,
            },
        )
    })
    .map_err(|error| format!("cannot load built-in overworld lightning: {error}"))
}

fn load_builtin_overworld_animation_addresses(project: &Project) -> Result<Vec<u16>, String> {
    let identity = project
        .identity
        .clone()
        .or_else(|| detect_identity(&project.rom).ok())
        .ok_or("built-in overworld animation table requires an authenticated ROM identity")?;
    lm_profile::load_builtin_overworld_animation_table(&project.rom, identity.game, identity.mapper)
        .map(|table| table.addresses.to_vec())
        .map_err(|error| error.to_string())
}

fn load_overworld_special_graphics(
    project: &Project,
    layout: lm_project::GraphicsRomLayout,
) -> Result<(Vec<IndexedTile>, Vec<IndexedTile>), String> {
    let entries = layout
        .split_pointer_planes
        .map_or(layout.pointers.entries, |planes| planes.entries);
    let (gfx33_file, gfx32_file, gfx33_layout, gfx32_layout) = if entries > 0x33 {
        (0x33, 0x32, layout, layout)
    } else {
        let special =
            lm_profile::smw_us_v1_special_graphics_layouts_for_mapper(&project.rom, layout.mapper)
                .map_err(|error| {
                    format!("could not resolve overworld special graphics: {error}")
                })?;
        (0, 0, special.gfx33, special.gfx32)
    };
    let gfx33 = project
        .load_decompressed_graphics_file(gfx33_file, gfx33_layout)
        .map_err(|error| format!("could not load overworld ExAnimation GFX33: {error}"))?;
    let gfx33 = lm_graphics::decode_planar_tiles(&gfx33, 3)
        .map_err(|error| format!("could not decode overworld ExAnimation GFX33: {error}"))?;
    let gfx32 = project
        .load_decompressed_graphics_file(gfx32_file, gfx32_layout)
        .map_err(|error| format!("could not load overworld ExAnimation GFX32: {error}"))?;
    let gfx32 = lm_graphics::decode_planar_tiles(&gfx32, 4)
        .map_err(|error| format!("could not decode overworld ExAnimation GFX32: {error}"))?;
    Ok((gfx32, gfx33))
}

fn load_native_sprite_graphics_cache(
    project: &Project,
    graphics_layout: lm_project::GraphicsRomLayout,
) -> Result<Vec<IndexedTile>, String> {
    let settings = match lm_profile::load_smw_us_v1_overworld_settings(project) {
        Ok(loaded) => loaded.settings,
        Err(lm_profile::SmwUsV1OverworldSettingsLoadError::UnsupportedMapper(_)) => {
            lm_level::ExpandedOverworldSettings {
                records: std::array::from_fn(|_| {
                    lm_profile::smw_us_v1_default_special_expanded_settings_record()
                }),
            }
        }
        Err(error) => {
            return Err(format!(
                "could not load overworld graphics settings: {error}"
            ));
        }
    };
    let blank = IndexedTile::new([0; IndexedTile::PIXEL_COUNT]);
    let mut cache = vec![blank.clone(); NATIVE_SPRITE_CACHE_TILES];
    for (submap, record) in settings.records.iter().enumerate() {
        let base = submap * NATIVE_BASE_SUBMAP_STRIDE;
        for (slot, file_number) in native_base_graphics_files(record)?.into_iter().enumerate() {
            load_native_graphics_cache_slot(
                project,
                graphics_layout,
                &mut cache,
                &blank,
                submap,
                "base",
                file_number,
                base + slot * TILES_PER_NATIVE_GRAPHICS_SLOT,
                TILES_PER_NATIVE_GRAPHICS_SLOT,
            )?;
        }
        let base = NATIVE_SPRITE_SUBMAP_BASE + submap * NATIVE_SPRITE_SUBMAP_STRIDE;
        for (slot, file_number) in native_sprite_graphics_files(record)?
            .into_iter()
            .enumerate()
        {
            load_native_graphics_cache_slot(
                project,
                graphics_layout,
                &mut cache,
                &blank,
                submap,
                "sprite",
                file_number,
                base + slot * TILES_PER_NATIVE_GRAPHICS_SLOT,
                TILES_PER_NATIVE_GRAPHICS_SLOT,
            )?;
        }
        load_native_graphics_cache_slot(
            project,
            graphics_layout,
            &mut cache,
            &blank,
            submap,
            "animated",
            usize::from(record.word(0).map_err(|error| error.to_string())? & 0x0fff),
            NATIVE_ANIMATED_SUBMAP_BASE + submap * NATIVE_ANIMATED_SUBMAP_STRIDE,
            NATIVE_ANIMATED_SUBMAP_STRIDE,
        )?;
    }
    Ok(cache)
}

#[allow(clippy::too_many_arguments)]
fn load_native_graphics_cache_slot(
    project: &Project,
    graphics_layout: lm_project::GraphicsRomLayout,
    cache: &mut [IndexedTile],
    blank: &IndexedTile,
    submap: usize,
    domain: &str,
    file_number: usize,
    start: usize,
    capacity: usize,
) -> Result<(), String> {
    if file_number == 0x7f || file_number >= graphics_layout.pointers.entries {
        return Ok(());
    }
    let mut tiles = project
        .load_graphics_file(file_number, graphics_layout)
        .map_err(|error| {
            format!(
                "could not load overworld submap {submap} {domain} GFX{file_number:02X}: {error}"
            )
        })?
        .tiles;
    if tiles.len() > capacity {
        return Err(format!(
            "overworld submap {submap} {domain} GFX{file_number:02X} has {} tiles; expected at most {capacity}",
            tiles.len()
        ));
    }
    tiles.resize(capacity, blank.clone());
    let destination = cache
        .get_mut(start..start + capacity)
        .ok_or("internal native overworld graphics cache layout overflow")?;
    destination.clone_from_slice(&tiles);
    Ok(())
}

fn native_base_graphics_files(
    record: &lm_level::ExpandedLevelSettingsRecord,
) -> Result<[usize; 8], String> {
    let mut files = [0; 8];
    for (slot, word) in (0_usize..=7).rev().enumerate() {
        files[slot] = usize::from(record.word(word).map_err(|error| error.to_string())? & 0x0fff);
    }
    Ok(files)
}

fn native_sprite_graphics_files(
    record: &lm_level::ExpandedLevelSettingsRecord,
) -> Result<[usize; 4], String> {
    let mut files = [0; 4];
    for (slot, word) in [11_usize, 10, 9, 8].into_iter().enumerate() {
        files[slot] = usize::from(record.word(word).map_err(|error| error.to_string())? & 0x0fff);
    }
    Ok(files)
}

fn append_overworld_graphics_slot(
    destination: &mut Vec<IndexedTile>,
    file_number: usize,
    mut slot: Vec<IndexedTile>,
) -> Result<(), String> {
    if slot.len() > TILES_PER_NATIVE_GRAPHICS_SLOT {
        return Err(format!(
            "overworld GFX{file_number:02X} has {} tiles; expected at most {TILES_PER_NATIVE_GRAPHICS_SLOT}",
            slot.len()
        ));
    }
    slot.resize_with(TILES_PER_NATIVE_GRAPHICS_SLOT, || {
        IndexedTile::new([0; IndexedTile::PIXEL_COUNT])
    });
    destination.extend(slot);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        TILES_PER_NATIVE_GRAPHICS_SLOT, append_overworld_graphics_slot,
        decode_main_layer2_workspace, decode_native_appearance_siblings,
        load_builtin_overworld_animation_addresses, load_builtin_overworld_level_dot_palette,
        load_builtin_overworld_lightning, native_base_graphics_files, native_sprite_graphics_files,
        parse_slot,
    };
    use lm_graphics::IndexedTile;
    use lm_project::Project;
    use lm_rom::{Mapper, RomImage, SupportedGame, detect_identity};
    use std::{fs, path::Path};

    #[test]
    fn configured_overworld_slot_is_bound_as_hexadecimal() {
        assert_eq!(parse_slot("0").unwrap(), 0);
        assert_eq!(parse_slot("01ff").unwrap(), 0x01ff);
        assert!(parse_slot("").is_err());
        assert!(parse_slot("10000").is_err());
        assert!(parse_slot("not-a-slot").is_err());
    }

    #[test]
    fn native_overworld_sprite_slots_follow_recovered_reverse_word_order() {
        let record = lm_profile::smw_us_v1_default_special_expanded_settings_record();
        assert_eq!(
            native_base_graphics_files(&record).unwrap(),
            [0x1c, 0x1d, 0x08, 0x1e, 0x7f, 0x7f, 0x7f, 0x14]
        );
        assert_eq!(
            native_sprite_graphics_files(&record).unwrap(),
            [0x10, 0x0f, 0x1c, 0x1d]
        );
    }

    #[test]
    fn native_overworld_graphics_slots_keep_vram_boundaries() {
        let marked = IndexedTile::new([7; IndexedTile::PIXEL_COUNT]);
        let mut tiles = Vec::new();
        append_overworld_graphics_slot(&mut tiles, 0x1c, vec![marked.clone()]).unwrap();
        append_overworld_graphics_slot(&mut tiles, 0x1d, vec![marked.clone(); 2]).unwrap();
        assert_eq!(tiles.len(), TILES_PER_NATIVE_GRAPHICS_SLOT * 2);
        assert_eq!(tiles[0], marked);
        assert_eq!(
            tiles[TILES_PER_NATIVE_GRAPHICS_SLOT],
            IndexedTile::new([7; IndexedTile::PIXEL_COUNT])
        );
        assert!(tiles[1].pixels().iter().all(|pixel| *pixel == 0));
        assert!(
            append_overworld_graphics_slot(
                &mut tiles,
                0x1e,
                vec![
                    IndexedTile::new([0; IndexedTile::PIXEL_COUNT]);
                    TILES_PER_NATIVE_GRAPHICS_SLOT + 1
                ],
            )
            .is_err()
        );
    }

    #[test]
    fn rom_adjacent_native_appearance_siblings_are_optional_independent_and_lossless() {
        let rom = Path::new("World 日本語.smc");
        assert_eq!(
            decode_native_appearance_siblings(Some(rom), Vec::new()).unwrap(),
            None
        );
        let definitions = b"05\t3\t-2,4,8400\n10000\t12\t400-4FF,1234\n".to_vec();
        let pair = decode_native_appearance_siblings(
            Some(rom),
            vec![(rom.with_extension("sscov"), definitions)],
        )
        .unwrap()
        .unwrap();
        assert!(pair.definitions.appearances[&5].shadow);
        assert_eq!(pair.sprite_map16.loaded_len(), 0);

        let pair = decode_native_appearance_siblings(
            Some(rom),
            vec![(rom.with_extension("s16ov"), vec![1, 0, 0, 0, 2])],
        )
        .unwrap()
        .unwrap();
        assert!(pair.definitions.appearances.is_empty());
        assert_eq!(pair.sprite_map16.loaded_len(), 5);
    }

    #[test]
    fn rom_adjacent_native_appearance_group_rejects_unknown_duplicate_and_malformed_files() {
        let rom = Path::new("World.smc");
        assert!(
            decode_native_appearance_siblings(
                Some(rom),
                vec![(rom.with_extension("other"), Vec::new())],
            )
            .is_err()
        );
        assert!(
            decode_native_appearance_siblings(
                Some(rom),
                vec![
                    (rom.with_extension("sscov"), Vec::new()),
                    (rom.with_extension("sscov"), Vec::new()),
                ],
            )
            .is_err()
        );
        assert!(
            decode_native_appearance_siblings(
                Some(rom),
                vec![(rom.with_extension("sscov"), b"05\t3\t0,0,D00\n".to_vec())],
            )
            .is_err()
        );
        assert!(
            decode_native_appearance_siblings(None, vec![("x.sscov".into(), Vec::new())]).is_err()
        );
    }

    #[test]
    fn authentic_lunar_magic_rom_opens_and_renders_profile_free_playable_layer2_workspace() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("oracle-work/lm363/pristine-us/overworld-transfer-positive/after.smc");
        let physical = fs::read(fixture).unwrap();
        let physical_image = RomImage::from_bytes(physical.clone()).unwrap();
        let variants = [physical, physical_image.logical_bytes().to_vec()];
        let mut logical_results = Vec::new();
        let mut rendered_pixels = None;

        for original_bytes in variants {
            let original_image = RomImage::from_bytes(original_bytes.clone()).unwrap();
            let original_header = original_image.copier_header_bytes().map(<[u8]>::to_vec);
            let mut app = lm_app::AppState::default();
            app.load_rom(original_bytes.clone()).unwrap();
            app.dispatch(lm_app::Command::ShowOverworld).unwrap();
            let mut workspace =
                decode_main_layer2_workspace(app.controller_snapshot().unwrap()).unwrap();
            assert_eq!(
                (
                    workspace.controller.layer().width,
                    workspace.controller.layer().height,
                ),
                (128, 64)
            );
            assert_eq!(workspace.assets.map16.set.pages.len(), 0x100);
            assert_eq!(workspace.assets.graphics.graphics.tiles.len(), 0x400);
            assert_eq!(workspace.assets.built_in_animation_addresses.len(), 67);
            assert!(workspace.assets.built_in_level_dot_palette.is_some());
            assert!(workspace.assets.built_in_lightning.is_some());
            assert_eq!(workspace.paths, workspace.original_paths);
            assert!(!workspace.paths.links.is_empty());
            let canvas = lm_render::render_smw_overworld_layer2_tilemap(
                workspace.controller.layer(),
                &workspace.assets.graphics,
                &workspace.palette,
            )
            .unwrap();
            assert_eq!((canvas.width(), canvas.height()), (1024, 512));
            if rendered_pixels.is_none()
                && let Some(path) = std::env::var_os("LM_OVERWORLD_LAYER2_SCREENSHOT_TO")
            {
                fs::write(path, lm_render::encode_png(&canvas).unwrap()).unwrap();
            }
            assert!(
                canvas
                    .pixels()
                    .iter()
                    .any(|pixel| pixel.red != 0 || pixel.green != 0 || pixel.blue != 0)
            );
            let pixels = canvas.pixels().to_vec();
            if let Some(expected) = rendered_pixels.as_ref() {
                assert_eq!(&pixels, expected);
            } else {
                rendered_pixels = Some(pixels);
            }

            let original_tile = workspace.controller.layer().tile(12, 9).unwrap();
            let replacement = original_tile ^ 1;
            let cells = [(12, 9), (13, 9), (12, 10), (13, 10)];
            let edits = cells
                .into_iter()
                .map(|(x, y)| lm_app::OverworldControllerEdit::SetLayerTile {
                    layer: lm_app::OverworldLayerId::Layer2,
                    x,
                    y,
                    tile: replacement,
                })
                .collect::<Vec<_>>();
            workspace.controller.apply_edits(&edits).unwrap();
            let command = workspace
                .controller
                .prepare_commit(
                    "visual Layer 2 paint regression",
                    lm_rats::AllocationPolicy {
                        search: 0x0e_0000..0x0f_0000,
                        bank_size: Some(0x8000),
                        fill_bytes: vec![0xff, 0],
                        protected: vec![
                            lm_rats::ProtectedRange(
                                lm_profile::SMW_US_V1_MAIN_OVERWORLD_LAYER2_LOW_WORD
                                    ..lm_profile::SMW_US_V1_MAIN_OVERWORLD_LAYER2_LOW_WORD + 2,
                            ),
                            lm_rats::ProtectedRange(
                                lm_profile::SMW_US_V1_MAIN_OVERWORLD_LAYER2_BANK
                                    ..lm_profile::SMW_US_V1_MAIN_OVERWORLD_LAYER2_BANK + 1,
                            ),
                            lm_rats::ProtectedRange(
                                lm_profile::SMW_US_V1_MAIN_OVERWORLD_LAYER2_HIGH_WORD
                                    ..lm_profile::SMW_US_V1_MAIN_OVERWORLD_LAYER2_HIGH_WORD + 2,
                            ),
                            lm_rats::ProtectedRange(0x7fdc..0x7fe0),
                        ],
                    },
                )
                .unwrap()
                .into_command();
            app.dispatch(command).unwrap();

            let original_paths = workspace.paths.clone();
            workspace.paths.links[0].destination.x ^= 1;
            workspace.paths.links[0].target.x_tile ^= 1;
            app.dispatch(lm_app::Command::ReplaceNativeOverworldPathLinks {
                rev: app.project_revision(),
                table: Box::new(workspace.paths.clone()),
            })
            .unwrap();

            let project = app.project().unwrap();
            let reopened = lm_profile::load_smw_us_v1_main_overworld_layer2(project).unwrap();
            for (x, y) in cells {
                assert_eq!(reopened.layer.tile(x, y).unwrap(), replacement);
            }
            assert_eq!(
                project
                    .load_overworld_path_links_detected(
                        lm_profile::smw_us_v1_overworld_path_patch_locator(),
                    )
                    .unwrap()
                    .table,
                workspace.paths
            );
            let result = RomImage::from_bytes(project.save_snapshot()).unwrap();
            assert_eq!(
                result.copier_header_bytes().map(<[u8]>::to_vec),
                original_header
            );
            assert!(lm_rom::detect_identity(&result).unwrap().checksum_matches());
            logical_results.push(result.logical_bytes().to_vec());

            app.dispatch(lm_app::Command::Undo).unwrap();
            assert_eq!(
                app.project()
                    .unwrap()
                    .load_overworld_path_links_detected(
                        lm_profile::smw_us_v1_overworld_path_patch_locator(),
                    )
                    .unwrap()
                    .table,
                original_paths
            );
            app.dispatch(lm_app::Command::Undo).unwrap();
            assert_eq!(app.project().unwrap().save_snapshot(), original_bytes);
            app.dispatch(lm_app::Command::Redo).unwrap();
            app.dispatch(lm_app::Command::Redo).unwrap();
            assert_eq!(
                app.project().unwrap().rom.logical_bytes(),
                logical_results.last().unwrap()
            );
        }
        assert_eq!(logical_results[0], logical_results[1]);
    }

    #[test]
    fn vanilla_composed_layer1_edit_commits_and_reopens_at_the_same_editor_coordinate() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("artifacts/vanilla-production/sysLMRestore/smwOrig.smc");
        let mut app = lm_app::AppState::default();
        app.load_rom(fs::read(fixture).unwrap()).unwrap();
        app.dispatch(lm_app::Command::ShowOverworld).unwrap();
        let mut editor = super::RomOverworldEditor {
            main_layer2_workspace: Some(
                decode_main_layer2_workspace(app.controller_snapshot().unwrap()).unwrap(),
            ),
            ..Default::default()
        };
        let workspace = editor.main_layer2_workspace.as_mut().unwrap();
        // X 0..31 is the main map and X 32..63 is the shared submap plane.
        let shared_x = 38;
        let main_x = 6;
        let shared_original = workspace.layer1.tile(shared_x, 10).unwrap();
        let main_original = workspace.layer1.tile(main_x, 10).unwrap();
        let shared_replacement = if shared_original == 1 { 2 } else { 1 };
        let main_replacement = if main_original == 1 { 2 } else { 1 };
        workspace
            .layer1
            .set_tile(shared_x, 10, shared_replacement)
            .unwrap();
        workspace
            .layer1
            .set_tile(main_x, 10, main_replacement)
            .unwrap();
        workspace.layer1_revision += 1;
        workspace.paths.links[0].destination.x ^= 1;
        let expected_paths = workspace.paths.clone();
        editor.search_start = "E0000".into();
        editor.search_end = "F0000".into();
        app.dispatch(editor.prepare_main_layer2_commit().unwrap())
            .unwrap();

        let reopened = decode_main_layer2_workspace(app.controller_snapshot().unwrap()).unwrap();
        assert_eq!(
            reopened.layer1.tile(shared_x, 10).unwrap(),
            shared_replacement
        );
        assert_eq!(reopened.layer1.tile(main_x, 10).unwrap(), main_replacement);
        assert_eq!(reopened.paths, expected_paths);
        // Shared-submap screen-order storage: screen 0, row 10, column 6.
        let image = app.project().unwrap().rom.clone();
        assert_eq!(
            image.read(0x06_7bdf + 10 * 16 + 6, 1).unwrap(),
            [shared_replacement as u8]
        );
        // Main-overworld screen-order storage uses the preceding $400-byte half.
        assert_eq!(
            image.read(0x06_77df + 10 * 16 + 6, 1).unwrap(),
            [main_replacement as u8]
        );
    }

    #[test]
    fn vanilla_yoshi_island_graphics_decode_all_four_vram_slots() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("artifacts/vanilla-production/sysLMRestore/smwOrig.smc");
        let image = RomImage::from_bytes(fs::read(fixture).unwrap()).unwrap();
        let project = Project::new(image);
        let tiles = super::load_vanilla_yoshi_island_bg_vram(
            &project,
            lm_profile::smw_us_v1_vanilla_graphics_layout(),
        )
        .unwrap();
        assert_eq!(tiles.len(), 0x400);
        for start in [0x000, 0x080, 0x100, 0x180] {
            assert!(
                tiles[start..start + 0x80]
                    .iter()
                    .any(|tile| tile.pixels().iter().any(|&pixel| pixel != 0))
            );
        }
    }

    #[test]
    fn staged_playable_overworld_terrain_is_recovered_without_live_commit() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("oracle-work/lm363/pristine-us/overworld-transfer-positive/after.smc");
        let original = fs::read(fixture).unwrap();
        let mut app = lm_app::AppState::default();
        app.load_rom(original.clone()).unwrap();
        app.dispatch(lm_app::Command::ShowOverworld).unwrap();
        let mut workspace =
            decode_main_layer2_workspace(app.controller_snapshot().unwrap()).unwrap();
        let original_tile = workspace.controller.layer().tile(12, 9).unwrap();
        let replacement = original_tile ^ 1;
        workspace
            .controller
            .apply_edits(&[lm_app::OverworldControllerEdit::SetLayerTile {
                layer: lm_app::OverworldLayerId::Layer2,
                x: 12,
                y: 9,
                tile: replacement,
            }])
            .unwrap();
        let editor = super::RomOverworldEditor {
            main_layer2_workspace: Some(workspace),
            search_start: "E0000".into(),
            search_end: "F0000".into(),
            ..super::RomOverworldEditor::default()
        };

        assert!(editor.staged_recovery_generation(&app).is_some());
        let recovery = editor.staged_recovery_snapshot(&app).unwrap().unwrap();
        assert_eq!(app.capabilities().project, lm_app::ProjectStatus::OpenClean);
        assert_eq!(app.project().unwrap().history.undo_len(), 0);
        assert_eq!(app.project().unwrap().save_snapshot(), original);

        let mut reopened = lm_app::AppState::default();
        reopened.load_recovery(recovery).unwrap();
        let terrain =
            lm_profile::load_smw_us_v1_main_overworld_layer2(reopened.project().unwrap()).unwrap();
        assert_eq!(terrain.layer.tile(12, 9).unwrap(), replacement);

        let mut routes = decode_main_layer2_workspace(app.controller_snapshot().unwrap()).unwrap();
        routes.paths.links[0].destination.x ^= 1;
        let route_editor = super::RomOverworldEditor {
            main_layer2_workspace: Some(routes),
            ..super::RomOverworldEditor::default()
        };
        let route_recovery = route_editor
            .staged_recovery_snapshot(&app)
            .unwrap()
            .unwrap();
        let mut route_reopened = lm_app::AppState::default();
        route_reopened.load_recovery(route_recovery).unwrap();
        let route_table =
            route_reopened
                .project()
                .unwrap()
                .load_overworld_path_links_detected(
                    lm_profile::smw_us_v1_overworld_path_patch_locator(),
                )
                .unwrap()
                .table;
        assert_eq!(
            route_table,
            route_editor.main_layer2_workspace.as_ref().unwrap().paths
        );

        let mut combined =
            decode_main_layer2_workspace(app.controller_snapshot().unwrap()).unwrap();
        combined.paths.links[0].target.x_tile ^= 1;
        combined
            .controller
            .apply_edits(&[lm_app::OverworldControllerEdit::SetLayerTile {
                layer: lm_app::OverworldLayerId::Layer2,
                x: 12,
                y: 9,
                tile: replacement,
            }])
            .unwrap();
        let combined_editor = super::RomOverworldEditor {
            main_layer2_workspace: Some(combined),
            search_start: "E0000".into(),
            search_end: "F0000".into(),
            ..super::RomOverworldEditor::default()
        };
        let combined_recovery = combined_editor
            .staged_recovery_snapshot(&app)
            .unwrap()
            .unwrap();
        let mut combined_reopened = lm_app::AppState::default();
        combined_reopened.load_recovery(combined_recovery).unwrap();
        let combined_project = combined_reopened.project().unwrap();
        let combined_terrain =
            lm_profile::load_smw_us_v1_main_overworld_layer2(combined_project).unwrap();
        assert_eq!(combined_terrain.layer.tile(12, 9).unwrap(), replacement);
        assert_eq!(
            combined_project
                .load_overworld_path_links_detected(
                    lm_profile::smw_us_v1_overworld_path_patch_locator(),
                )
                .unwrap()
                .table,
            combined_editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .paths
        );
    }

    #[test]
    fn staged_overworld_transition_prompt_saves_discards_or_cancels_route_edits() {
        fn staged_editor() -> (lm_app::AppState, super::RomOverworldEditor) {
            let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join("oracle-work/lm363/pristine-us/overworld-transfer-positive/after.smc");
            let mut app = lm_app::AppState::default();
            app.load_rom(fs::read(fixture).unwrap()).unwrap();
            app.dispatch(lm_app::Command::ShowOverworld).unwrap();
            let mut workspace =
                decode_main_layer2_workspace(app.controller_snapshot().unwrap()).unwrap();
            workspace.paths.links[0].destination.x ^= 1;
            let editor = super::RomOverworldEditor {
                main_layer2_workspace: Some(workspace),
                ..Default::default()
            };
            (app, editor)
        }

        let transition = lm_app::Command::SelectLevel(0x105);

        let (app, mut cancel) = staged_editor();
        assert!(cancel.request_save_prompt_transition(transition.clone()));
        assert_eq!(
            cancel.resolve_editor_transition_choice(Some(2), app.project_revision()),
            None
        );
        assert!(cancel.has_staged_changes());

        let (app, mut discard) = staged_editor();
        assert!(discard.request_save_prompt_transition(transition.clone()));
        assert_eq!(
            discard.resolve_editor_transition_choice(Some(1), app.project_revision()),
            Some(transition.clone())
        );
        assert!(!discard.is_open());
        assert!(!discard.request_save_prompt_transition(transition.clone()));

        let (mut app, mut save) = staged_editor();
        let revision = app.project_revision();
        assert!(save.request_save_prompt_transition(transition.clone()));
        let commit = save
            .resolve_editor_transition_choice(Some(0), revision)
            .expect("Save must emit the staged route commit");
        app.dispatch(commit).unwrap();
        save.commit_succeeded();
        assert_eq!(
            save.take_editor_transition_after_save(app.project_revision()),
            Some(transition.clone())
        );
        assert!(!save.request_save_prompt_transition(transition));

        let (mut app, mut combined) = staged_editor();
        let workspace = combined.main_layer2_workspace.as_mut().unwrap();
        let original = workspace.controller.layer().tile(12, 9).unwrap();
        workspace
            .controller
            .apply_edits(&[lm_app::OverworldControllerEdit::SetLayerTile {
                layer: lm_app::OverworldLayerId::Layer2,
                x: 12,
                y: 9,
                tile: original ^ 1,
            }])
            .unwrap();
        combined.search_start = "E0000".into();
        combined.search_end = "F0000".into();
        let transition = lm_app::Command::SelectLevel(0x106);
        let revision = app.project_revision();
        assert!(combined.request_save_prompt_transition(transition.clone()));
        let terrain_commit = combined
            .resolve_editor_transition_choice(Some(0), revision)
            .expect("combined save must emit terrain first");
        app.dispatch(terrain_commit).unwrap();
        combined.commit_succeeded();
        assert_eq!(
            combined.take_editor_transition_after_save(app.project_revision()),
            Some(transition)
        );
    }

    #[test]
    fn main_overworld_defaults_allocation_and_keeps_layer1_only_commit_open() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("artifacts/vanilla-production/sysLMRestore/smwOrig.smc");
        let mut app = lm_app::AppState::default();
        app.load_rom(fs::read(fixture).unwrap()).unwrap();
        app.dispatch(lm_app::Command::ShowOverworld).unwrap();
        let mut editor = super::RomOverworldEditor::default();
        editor.open(&app);
        assert_eq!(editor.search_start, "80000");
        assert_eq!(editor.search_end, "100000");

        // Reject Layer 1 tile >= 0x100 immediately without mutating state.
        editor.apply(lm_app::OverworldControllerEdit::SetLayerTile {
            layer: lm_app::OverworldLayerId::Layer1,
            x: 4,
            y: 4,
            tile: 0x100,
        });
        assert!(!editor.has_staged_changes());
        assert!(editor.error.is_some());
        editor.error = None;

        // Valid Layer 1 edit triggers close guard and does not require allocation bounds.
        let original = editor
            .main_layer2_workspace
            .as_ref()
            .unwrap()
            .layer1
            .tile(4, 4)
            .unwrap();
        let replacement = if original == 1 { 2 } else { 1 };
        editor.apply(lm_app::OverworldControllerEdit::SetLayerTile {
            layer: lm_app::OverworldLayerId::Layer1,
            x: 4,
            y: 4,
            tile: replacement,
        });
        assert!(!editor.request_close(false));
        assert!(editor.is_open());
        editor.pending_close = None;

        // Fill/Replace work on 64x32 Layer 1 and undo/redo restores state & updates recovery gen.
        let gen1 = editor.staged_recovery_generation(&app).unwrap();
        editor.layer = 0;
        editor.active_tile = format!("{:04X}", replacement ^ 1);
        editor.fill_at((4, 4));
        let gen2 = editor.staged_recovery_generation(&app).unwrap();
        assert_ne!(gen1, gen2);
        editor.undo_main_overworld();
        assert_eq!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .layer1
                .tile(4, 4)
                .unwrap(),
            replacement
        );

        // Layer-1-only commit works with empty allocation bounds and keeps editor open.
        editor.search_start.clear();
        editor.search_end.clear();
        editor.composed_map = 2;
        let commit = editor.prepare_main_layer2_commit().unwrap();
        app.dispatch(commit).unwrap();
        editor.commit_succeeded_and_refresh(&app);
        assert!(editor.is_open());
        assert!(!editor.has_staged_changes());
        assert_eq!(editor.composed_map, 2);
        assert_eq!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .layer1
                .tile(4, 4)
                .unwrap(),
            replacement
        );
    }

    #[test]
    fn main_overworld_layer2_commit_auto_expands_pristine_rom_and_groups_brush_undo() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("artifacts/vanilla-production/sysLMRestore/smwOrig.smc");
        let mut app = lm_app::AppState::default();
        app.load_rom(fs::read(fixture).unwrap()).unwrap();
        assert_eq!(app.project().unwrap().rom.logical_len(), 0x80_000);
        app.dispatch(lm_app::Command::ShowOverworld).unwrap();
        let mut editor = super::RomOverworldEditor::default();
        editor.open(&app);

        let before0 = editor
            .main_layer2_workspace
            .as_ref()
            .unwrap()
            .controller
            .layer()
            .tile(10, 10)
            .unwrap();
        let before1 = editor
            .main_layer2_workspace
            .as_ref()
            .unwrap()
            .controller
            .layer()
            .tile(11, 10)
            .unwrap();
        let painted = before0 ^ 1;
        editor.layer = 1;
        editor.active_tile = format!("{painted:04X}");
        editor.paint_to((10, 10));
        editor.paint_to((11, 10));
        editor.paint_anchor = None;
        editor.brush_undo_captured = false;
        assert_eq!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .undo_stack
                .len(),
            1
        );
        editor.undo_main_overworld();
        assert_eq!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .controller
                .layer()
                .tile(10, 10)
                .unwrap(),
            before0
        );
        assert_eq!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .controller
                .layer()
                .tile(11, 10)
                .unwrap(),
            before1
        );
        editor.redo_main_overworld();

        // Auto-confirm transition for File -> Save emits the commit immediately.
        assert!(editor.request_save_prompt_transition(lm_app::Command::Save));
        editor.auto_confirm_pending_transition_save();
        let commit = editor
            .show_editor_transition_confirmation(
                &eframe::egui::Context::default(),
                app.project_revision(),
                None,
            )
            .expect("auto-confirm must emit commit");
        app.dispatch(commit).unwrap();
        assert_eq!(app.project().unwrap().rom.logical_len(), 0x10_0000);
        editor.commit_succeeded_and_refresh(&app);
        assert!(editor.is_open());
        assert_eq!(
            editor.take_editor_transition_after_save(app.project_revision()),
            Some(lm_app::Command::Save)
        );
    }

    #[test]
    fn default_main_search_range_covers_pristine_and_expanded_roms() {
        assert_eq!(
            super::default_main_search_range(0x80_000),
            ("80000".into(), "100000".into())
        );
        assert_eq!(
            super::default_main_search_range(0x10_0000),
            ("80000".into(), "100000".into())
        );
        assert_eq!(
            super::default_main_search_range(0x20_0000),
            ("80000".into(), "200000".into())
        );
    }

    fn synthetic_main_overworld_workspace() -> (lm_app::AppState, super::MainLayer2Workspace) {
        let mut bytes = vec![0xff_u8; 0x80_000];
        bytes[0x7fc0..0x7fd5].copy_from_slice(b"SUPER MARIOWORLD     ");
        bytes[0x7fd5] = 0x20; // LoROM
        bytes[0x7fd6] = 0x02; // ROM + RAM + Battery
        bytes[0x7fd7] = 0x09; // 512 KiB
        bytes[0x7fd8] = 0x01; // 2 KiB SRAM
        bytes[0x7fd9] = 1; // North America
        bytes[0x7fda] = 0x01; // Nintendo
        bytes[0x7fdb] = 0; // Revision 0
        // Pristine Layer 2 split pointers ($04:A533 -> PC 0x22533, $04:C02B -> PC 0x2402B).
        bytes[lm_profile::SMW_US_V1_MAIN_OVERWORLD_LAYER2_LOW_WORD
            ..lm_profile::SMW_US_V1_MAIN_OVERWORLD_LAYER2_LOW_WORD + 2]
            .copy_from_slice(&0xa533_u16.to_le_bytes());
        bytes[lm_profile::SMW_US_V1_MAIN_OVERWORLD_LAYER2_BANK] = 0x04;
        bytes[lm_profile::SMW_US_V1_MAIN_OVERWORLD_LAYER2_HIGH_WORD
            ..lm_profile::SMW_US_V1_MAIN_OVERWORLD_LAYER2_HIGH_WORD + 2]
            .copy_from_slice(&0xc02b_u16.to_le_bytes());
        // 64 * 128 = 8192 (0x2000) zero bytes in sized RLE (0xFF = repeat 128, 0x00 = byte).
        for i in 0..64 {
            bytes[0x22533 + i * 2] = 0xff;
            bytes[0x22533 + i * 2 + 1] = 0x00;
            bytes[0x2402b + i * 2] = 0xff;
            bytes[0x2402b + i * 2 + 1] = 0x00;
        }
        // Clear Layer 1 tilemap area.
        bytes[0x06_77df..0x06_77df + 0x800].fill(0);
        let checksum = lm_rom::compute_snes_checksum(&bytes, 0x7fdc).unwrap();
        bytes[0x7fdc..0x7fe0].copy_from_slice(&checksum.encoded());

        let mut app = lm_app::AppState::default();
        app.load_rom(bytes).unwrap();
        app.dispatch(lm_app::Command::ShowOverworld).unwrap();
        let snapshot = app.controller_snapshot().unwrap();
        let image = RomImage::from_bytes(snapshot.rom_bytes.clone()).unwrap();
        let controller = lm_app::SmwMainOverworldLayer2Controller::decode(&snapshot).unwrap();
        let layer1 = lm_overworld::OverworldLayer::new(64, 32, vec![0_u16; 64 * 32]).unwrap();
        let empty_paths = lm_overworld::OverworldPathLinkTable { links: Vec::new() };
        let blank_tile = IndexedTile::new([0; IndexedTile::PIXEL_COUNT]);
        let page = lm_level::Map16Page::new(vec![lm_level::Map16Tile::default(); 256]).unwrap();
        let workspace = super::MainLayer2Workspace {
            image,
            controller,
            original_paths: empty_paths.clone(),
            paths: empty_paths,
            paths_revision: 0,
            baseline_player_starts: None,
            player_starts: None,
            player_starts_revision: 0,
            baseline_warps: None,
            warps: None,
            warps_revision: 0,
            baseline_event_numbers: None,
            event_numbers: None,
            event_numbers_revision: 0,
            baseline_level_names: None,
            level_names: None,
            level_names_revision: 0,
            baseline_event_tilemaps: None,
            event_tilemaps: None,
            event_tilemaps_revision: 0,
            baseline_special_events: None,
            special_events: None,
            special_events_revision: 0,
            baseline_messages: None,
            messages: None,
            messages_revision: 0,
            baseline_event_reveals: None,
            event_reveals: None,
            event_reveals_revision: 0,
            native_sprite_layout: None,
            native_sprites: None,
            native_sprites_revision: 0,
            palette: lm_graphics::Palette {
                colors: vec![lm_graphics::Bgr555(0); 256],
            },
            palette_overrides: std::array::from_fn(|_| None),
            baseline_custom_palettes: None,
            custom_palettes: None,
            palette_revision: 0,
            baseline_silent_events: None,
            silent_events: None,
            silent_events_grouped: false,
            silent_events_upgrade_grouped: false,
            silent_events_revision: 0,
            baseline_layer2_event_tiles: None,
            layer2_event_tiles: None,
            layer2_event_tiles_revision: 0,
            baseline_layer2_event_groups: None,
            layer2_event_groups: None,
            layer2_event_groups_revision: 0,
            event_reveal_rules: None,
            baseline_layer1: layer1.clone(),
            layer1,
            layer1_revision: 0,
            baseline_layer1_map16: lm_level::Map16SetFile {
                set: lm_level::Map16Set {
                    pages: vec![page.clone()],
                },
            },
            layer1_map16: lm_level::Map16SetFile {
                set: lm_level::Map16Set { pages: vec![page] },
            },
            layer1_map16_revision: 0,
            baseline_gfx1c1d: vec![blank_tile.clone(); 512],
            gfx1c_override: None,
            gfx1d_override: None,
            gfx1e_override: None,
            baseline_overworld_settings: lm_level::ExpandedOverworldSettings {
                records: std::array::from_fn(|_| {
                    lm_profile::smw_us_v1_default_special_expanded_settings_record()
                }),
            },
            overworld_settings: lm_level::ExpandedOverworldSettings {
                records: std::array::from_fn(|_| {
                    lm_profile::smw_us_v1_default_special_expanded_settings_record()
                }),
            },
            overworld_settings_installed: false,
            overworld_settings_revision: 0,
            exgfx_overrides: std::collections::BTreeMap::new(),
            active_vram_submap: 0,
            gfx_revision: 0,
            baseline_animation_options:
                crate::overworld_editor_render::vanilla_overworld_animation_options(),
            animation_options_revision: 0,
            baseline_submap_exanimations: std::array::from_fn(|_| None),
            submap_exanimation_blocks: std::array::from_fn(|_| None),
            overworld_animation_auxiliary: None,
            submap_exanimations_revision: 0,
            baseline_overworld_music: None,
            overworld_music: None,
            overworld_music_revision: 0,
            baseline_gameplay_options: None,
            gameplay_options: None,
            gameplay_options_revision: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            assets: crate::overworld_editor_render::OverworldAssets {
                map16: lm_level::Map16SetFile {
                    set: lm_level::Map16Set { pages: Vec::new() },
                },
                graphics: lm_graphics::GraphicsInterchangeFile {
                    source_slot: 0x1c,
                    graphics: lm_graphics::GraphicsFile4bpp {
                        tiles: vec![blank_tile],
                    },
                },
                native_sprite_graphics_cache: Vec::new(),
                external_sprite_assets: lm_graphics::ExternalSpriteAssets::default(),
                gfx32: Vec::new(),
                gfx33: Vec::new(),
                built_in_animation_addresses: Vec::new(),
                built_in_level_dot_palette: None,
                built_in_lightning: None,
                animation_options:
                    crate::overworld_editor_render::vanilla_overworld_animation_options(),
                animation_options_runtime_installed: false,
                animation_options_layout_supported: true,
                animation_lightning_unused_low_bit: true,
                global_animation: None,
                submap_exanimations: std::array::from_fn(|_| None),
                layer3_border: None,
            },
        };
        (app, workspace)
    }

    #[test]
    fn synthetic_main_overworld_edit_undo_fill_validation_and_commit() {
        let (mut app, workspace) = synthetic_main_overworld_workspace();
        let mut editor = super::RomOverworldEditor {
            main_layer2_workspace: Some(workspace),
            ..Default::default()
        };

        // 1. Reject Layer 1 tile >= 0x100 immediately.
        editor.apply(lm_app::OverworldControllerEdit::SetLayerTile {
            layer: lm_app::OverworldLayerId::Layer1,
            x: 2,
            y: 3,
            tile: 0x100,
        });
        assert!(!editor.has_staged_changes());
        assert!(editor.error.take().is_some());

        // 2. Valid Layer 1 edit blocks silent close and supports empty-range commit.
        editor.apply(lm_app::OverworldControllerEdit::SetLayerTile {
            layer: lm_app::OverworldLayerId::Layer1,
            x: 38,
            y: 10,
            tile: 0x56,
        });
        assert!(!editor.request_close(false));
        assert!(editor.is_open());
        editor.pending_close = None;
        let gen1 = editor.staged_recovery_generation(&app).unwrap();

        // 3. Layer 1 64x32 fill_at and replace_matching_at work (previously used 32x32).
        editor.layer = 0;
        editor.active_tile = "0057".into();
        editor.fill_at((38, 10));
        assert_eq!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .layer1
                .tile(38, 10)
                .unwrap(),
            0x57
        );
        editor.active_tile = "0058".into();
        editor.replace_matching_at((38, 10));
        assert_eq!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .layer1
                .tile(38, 10)
                .unwrap(),
            0x58
        );
        let gen2 = editor.staged_recovery_generation(&app).unwrap();
        assert_ne!(gen1, gen2);
        editor.undo_main_overworld();
        assert_eq!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .layer1
                .tile(38, 10)
                .unwrap(),
            0x57
        );
        editor.redo_main_overworld();
        assert_eq!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .layer1
                .tile(38, 10)
                .unwrap(),
            0x58
        );

        // Layer-1-only commit works even when search_start/search_end are empty.
        assert!(editor.search_start.is_empty() && editor.search_end.is_empty());
        let l1_commit = editor.prepare_main_layer2_commit().unwrap();
        assert!(matches!(
            l1_commit,
            lm_app::Command::CommitRomMutation { .. }
        ));

        // 4. Brush stroke groups into one undo entry and updates edit_revision.
        let before_undo_len = editor
            .main_layer2_workspace
            .as_ref()
            .unwrap()
            .undo_stack
            .len();
        editor.layer = 1;
        editor.active_tile = "002A".into();
        editor.paint_to((10, 10));
        editor.paint_to((11, 10));
        editor.paint_anchor = None;
        editor.brush_undo_captured = false;
        assert_eq!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .undo_stack
                .len(),
            before_undo_len + 1
        );
        editor.undo_main_overworld();
        assert_eq!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .controller
                .layer()
                .tile(10, 10)
                .unwrap(),
            0
        );
        assert_eq!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .controller
                .layer()
                .tile(11, 10)
                .unwrap(),
            0
        );
        editor.redo_main_overworld();
        assert_eq!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .controller
                .layer()
                .tile(11, 10)
                .unwrap(),
            0x002a
        );

        // 5. Layer 2 commit auto-expands pristine 512 KiB ROM to 1 MiB and reopens cleanly.
        let (start, end) = super::default_main_search_range(0x80_000);
        editor.search_start = start;
        editor.search_end = end;
        assert!(editor.request_save_prompt_transition(lm_app::Command::Save));
        editor.auto_confirm_pending_transition_save();
        let commit = editor
            .show_editor_transition_confirmation(
                &eframe::egui::Context::default(),
                app.project_revision(),
                None,
            )
            .expect("auto-confirm must emit commit");
        app.dispatch(commit).unwrap();
        assert_eq!(app.project().unwrap().rom.logical_len(), 0x10_0000);
        let reopened =
            lm_profile::load_smw_us_v1_main_overworld_layer2(app.project().unwrap()).unwrap();
        assert_eq!(reopened.layer.tile(10, 10).unwrap(), 0x002a);
        assert_eq!(reopened.layer.tile(11, 10).unwrap(), 0x002a);
        assert_eq!(
            app.project()
                .unwrap()
                .rom
                .read(0x06_7bdf + 10 * 16 + 6, 1)
                .unwrap(),
            [0x58]
        );

        // 6. Repeated Layer 2 save reclaims the previous RATS block without growing the ROM.
        let lm_profile::SmwUsV1MainOverworldLayer2Storage::Installed(first_block) =
            reopened.storage
        else {
            panic!("expected installed RATS block after first commit");
        };
        let second_snap = app.controller_snapshot().unwrap();
        let second_image = RomImage::from_bytes(second_snap.rom_bytes.clone()).unwrap();
        let second_controller =
            lm_app::SmwMainOverworldLayer2Controller::decode(&second_snap).unwrap();
        let ws = editor.main_layer2_workspace.as_mut().unwrap();
        ws.image = second_image;
        ws.controller = second_controller;
        ws.baseline_layer1 = ws.layer1.clone();
        // Edit Layer 1 Map16 tile 0x05, submap 0 palette color 65 (area[1], PC 0x33d8 + 28*2),
        // and perform a Layer 2 marquee copy + flip + paste.
        editor.layer = 1;
        editor.tile_selection = Some(super::super::TileSelection {
            layer: 1,
            anchor: (10, 10),
            current: (11, 10),
        });
        editor.copy_marquee_selection();
        editor.hover_cell = Some((12, 10));
        editor.paste_tile_clipboard();
        editor.flip_active_or_selection(true);
        assert_eq!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .controller
                .layer()
                .tile(12, 10)
                .unwrap(),
            0x002a ^ 0x4000
        );
        {
            let ws = editor.main_layer2_workspace.as_mut().unwrap();
            ws.layer1_map16.set.pages[0].tiles[5] = lm_level::Map16Tile {
                top_left: lm_level::Subtile(0x1111),
                top_right: lm_level::Subtile(0x2222),
                bottom_left: lm_level::Subtile(0x3333),
                bottom_right: lm_level::Subtile(0x4444),
                acts_like: 0,
            };
            ws.layer1_map16_revision += 1;
            let mut pal = super::super::active_main_palette(ws, 0, false);
            pal.colors[65] = lm_graphics::Bgr555(0x1234);
            ws.palette_overrides[0] = Some(pal);
            ws.palette_revision += 1;
        }
        let (start2, end2) = super::default_main_search_range(0x10_0000);
        editor.search_start = start2;
        editor.search_end = end2;
        let second_commit = editor.prepare_main_layer2_commit().unwrap();
        app.dispatch(second_commit).unwrap();
        let rom = &app.project().unwrap().rom;
        assert_eq!(rom.logical_len(), 0x10_0000);
        let reopened2 =
            lm_profile::load_smw_us_v1_main_overworld_layer2(app.project().unwrap()).unwrap();
        assert_eq!(reopened2.layer.tile(12, 10).unwrap(), 0x402a);
        let lm_profile::SmwUsV1MainOverworldLayer2Storage::Installed(second_block) =
            reopened2.storage
        else {
            panic!("expected installed RATS block after second commit");
        };
        if second_block.header_offset != first_block.header_offset {
            assert_eq!(
                rom.read(first_block.header_offset, 4).unwrap(),
                [0xff, 0xff, 0xff, 0xff]
            );
        }
        // Vanilla Layer 1 Map16 tile 5 at 0x02_d000 + 5*8 in [TL, BL, TR, BR] order.
        assert_eq!(
            rom.read(0x02_d000 + 5 * 8, 8).unwrap(),
            [0x11, 0x11, 0x33, 0x33, 0x22, 0x22, 0x44, 0x44]
        );
        // Submap 0 uses AREA_SELECT[0] = 1 -> 0x00_33d8 + 28 * 2.
        assert_eq!(
            rom.read(0x00_33d8 + 28 * 2, 2).unwrap(),
            0x1234_u16.to_le_bytes()
        );

        // 7. Import PNG image -> undo/redo -> commit -> reload LZ2 GFX1C (3072 bytes = 128 3bpp tiles).
        let third_snap = app.controller_snapshot().unwrap();
        {
            let ws = editor.main_layer2_workspace.as_mut().unwrap();
            ws.image = RomImage::from_bytes(third_snap.rom_bytes.clone()).unwrap();
            ws.controller = lm_app::SmwMainOverworldLayer2Controller::decode(&third_snap).unwrap();
            ws.baseline_layer1 = ws.layer1.clone();
            ws.baseline_layer1_map16 = ws.layer1_map16.clone();
            ws.palette_overrides = std::array::from_fn(|_| None);
        }
        let mut png_bytes = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png_bytes, 8, 8);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header()
                .unwrap()
                .write_image_data(&[255, 200, 44, 255].repeat(64))
                .unwrap();
        }
        editor.image_import.mode = super::super::image_import::ImageImportMode::TileSheetOnly;
        editor.image_import.gfx_target = super::super::image_import::ImageGfxTarget::Gfx1cOnly;
        editor.image_import.palette_mode =
            super::super::image_import::ImagePaletteMode::AutoSingleRow;
        editor.import_overworld_image_bytes(&png_bytes).unwrap();
        assert!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .gfx1c_override
                .is_some()
        );
        editor.undo_main_overworld();
        assert!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .gfx1c_override
                .is_none()
        );
        editor.redo_main_overworld();
        assert!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .gfx1c_override
                .is_some()
        );
        let gfx_commit = editor.prepare_main_layer2_commit().unwrap();
        app.dispatch(gfx_commit).unwrap();
        let reloaded_gfx1c = app
            .project()
            .unwrap()
            .load_decompressed_graphics_file(0x1c, lm_profile::smw_us_v1_vanilla_graphics_layout())
            .unwrap();
        assert_eq!(reloaded_gfx1c.len(), 0x0c00);
        assert!(reloaded_gfx1c[24..48].iter().any(|&b| b != 0));
    }

    #[test]
    fn authentic_pristine_rom_loads_vanilla_overworld_animation_address_table() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("oracle-work/lm363/pristine-us/headered.smc");
        let project = Project::new(RomImage::from_bytes(fs::read(fixture).unwrap()).unwrap());
        let addresses = load_builtin_overworld_animation_addresses(&project).unwrap();
        assert_eq!(addresses.len(), 67);
        assert_eq!(&addresses[..4], &[0xb480, 0xb498, 0xb4b0, 0xb300]);
        assert_eq!(addresses[4] - addresses[3], 0x18);
    }

    #[test]
    fn native_lifecycle_uses_selected_identity_animation_table_without_mirror_fallback() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("oracle-work/lm363/pristine-us/headered.smc");
        let source = RomImage::from_bytes(fs::read(fixture).unwrap()).unwrap();
        let mut identity = detect_identity(&source).unwrap();
        let source_offset = lm_profile::builtin_overworld_animation_table_offset(
            SupportedGame::SuperMarioWorld,
            Mapper::LoRom,
        );
        let table_len = lm_profile::SMW_US_V1_BUILT_IN_OVERWORLD_ANIMATION_WORDS * 2;
        let source_table = source.read(source_offset, table_len).unwrap().to_vec();

        for (game, mapper) in [
            (SupportedGame::SuperMarioWorld, Mapper::ExLoRom),
            (SupportedGame::SuperMarioWorld, Mapper::Sa1),
            (SupportedGame::AllStarsAndWorld, Mapper::LoRom),
        ] {
            let selected_offset =
                lm_profile::builtin_overworld_animation_table_offset(game, mapper);
            let mut logical = source.logical_bytes().to_vec();
            logical.resize(0x80_0000, 0xff);
            // ExLoROM and All-Stars cases retain the valid ordinary table as an explicit decoy.
            logical[selected_offset..selected_offset + table_len].copy_from_slice(&source_table);
            identity.game = game;
            identity.mapper = mapper;
            let mut project = Project::new(RomImage::from_bytes(logical).unwrap());
            project.identity = Some(identity.clone());
            let selected = load_builtin_overworld_animation_addresses(&project).unwrap();
            assert_eq!(&selected[..4], &[0xb480, 0xb498, 0xb4b0, 0xb300]);

            project
                .rom
                .write(selected_offset, &0x1fff_u16.to_le_bytes())
                .unwrap();
            let error = load_builtin_overworld_animation_addresses(&project).unwrap_err();
            assert!(error.contains("source 0 is $1FFF"), "{error}");
        }
    }

    #[test]
    fn native_lifecycle_loads_every_descriptor_lightning_family_and_rejects_selected_corruption() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("oracle-work/lm363/pristine-us/headered.smc");
        let source = RomImage::from_bytes(fs::read(fixture).unwrap()).unwrap();
        let mut identity = detect_identity(&source).unwrap();
        let source_layout = lm_profile::builtin_overworld_lightning_layout(
            SupportedGame::SuperMarioWorld,
            lm_rom::Region::NorthAmerica,
            Mapper::LoRom,
        );
        let source_family = source
            .read(source_layout.delays_offset, 16 + 128)
            .unwrap()
            .to_vec();

        for (game, region, mapper) in [
            (
                SupportedGame::SuperMarioWorld,
                lm_rom::Region::Japan,
                Mapper::LoRom,
            ),
            (
                SupportedGame::SuperMarioWorld,
                lm_rom::Region::NorthAmerica,
                Mapper::Sa1,
            ),
            (
                SupportedGame::SuperMarioWorld,
                lm_rom::Region::NorthAmerica,
                Mapper::ExLoRom,
            ),
            (
                SupportedGame::AllStarsAndWorld,
                lm_rom::Region::NorthAmerica,
                Mapper::LoRom,
            ),
        ] {
            let selected_layout =
                lm_profile::builtin_overworld_lightning_layout(game, region, mapper);
            let mut logical = source.logical_bytes().to_vec();
            logical.resize(0x80_0000, 0xff);
            logical[selected_layout.delays_offset..selected_layout.delays_offset + 16 + 128]
                .copy_from_slice(&source_family);
            identity.game = game;
            identity.region = region;
            identity.mapper = mapper;
            let mut project = Project::new(RomImage::from_bytes(logical).unwrap());
            project.identity = Some(identity.clone());
            let selected = load_builtin_overworld_lightning(&project).unwrap().unwrap();
            assert_eq!(selected.delays[0], 0x20);
            assert_eq!(selected.initial_colors, [7, 5, 6, 7, 4, 6, 7, 5]);

            project
                .rom
                .write(selected_layout.selectors_offset, &[0])
                .unwrap();
            assert!(
                load_builtin_overworld_lightning(&project)
                    .unwrap()
                    .is_none()
            );
        }
    }

    #[test]
    fn authentic_pristine_rom_loads_exact_overworld_palette_animation_tables() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("oracle-work/lm363/pristine-us/headered.smc");
        let project = Project::new(RomImage::from_bytes(fs::read(fixture).unwrap()).unwrap());
        let dots = load_builtin_overworld_level_dot_palette(&project)
            .unwrap()
            .unwrap();
        assert_eq!(
            dots[0].map(|color| color.0),
            [
                0x02df, 0x035f, 0x27ff, 0x5fff, 0x73ff, 0x5fff, 0x27ff, 0x035f,
            ]
        );
        assert_eq!(
            dots[1].map(|color| color.0),
            [
                0x01bf, 0x001f, 0x001b, 0x0018, 0x0018, 0x001b, 0x001f, 0x01bf,
            ]
        );
        let lightning = load_builtin_overworld_lightning(&project).unwrap().unwrap();
        assert_eq!(
            lightning.delays,
            [0x20, 0x58, 0x43, 0xcf, 0x18, 0x34, 0xa2, 0x5e]
        );
        assert_eq!(lightning.initial_colors, [7, 5, 6, 7, 4, 6, 7, 5]);
        assert_eq!(
            &lightning.selectors[..8],
            &[0xa9, 0xf7, 0x20, 0x82, 0xf8, 0xd0, 0x5f, 0xac]
        );
    }

    #[test]
    fn exgfx_bypass_resolves_staged_per_submap_and_preserves_vanilla_others() {
        let project = Project::new(RomImage::from_bytes(vec![0; 0x80_000]).unwrap());
        let layout = lm_profile::smw_us_v1_vanilla_graphics_layout();
        let vanilla_tile = IndexedTile::new([1; IndexedTile::PIXEL_COUNT]);
        let baseline = vec![vanilla_tile.clone(); 512];
        let mut settings = lm_level::ExpandedOverworldSettings {
            records: std::array::from_fn(|_| {
                lm_profile::smw_us_v1_default_special_expanded_settings_record()
            }),
        };
        let mut header = lm_level::ExpandedLevelHeader::from(&settings.records[1]);
        let mut bypass = header.super_graphics_bypass();
        bypass.enabled = true;
        bypass.foreground_background[0] = 0x104; // FG1 -> VRAM 0x000 (low half)
        bypass.foreground_background[1] = 0x07f; // unchanged
        bypass.foreground_background[3] = 0x106; // FG3 -> VRAM 0x180 (high half, | 8)
        header.set_super_graphics_bypass(bypass).unwrap();
        settings.records[1] = lm_level::ExpandedLevelSettingsRecord::from(header);

        let mut staged = std::collections::BTreeMap::new();
        staged.insert(
            0x104,
            vec![IndexedTile::new([3; IndexedTile::PIXEL_COUNT]); 128],
        );
        let mut fg3_pixels = [0u8; IndexedTile::PIXEL_COUNT];
        fg3_pixels[0] = 0; // stays transparent
        fg3_pixels[1] = 5; // becomes 5 | 8 = 13
        staged.insert(0x106, vec![IndexedTile::new(fg3_pixels); 128]);

        let sub0 = super::resolve_submap_bg_vram(
            &project,
            layout,
            lm_rom::Mapper::LoRom,
            &baseline,
            &settings,
            0,
            &staged,
        );
        assert_eq!(sub0[0].pixels()[0], 1);
        assert_eq!(sub0[0x180].pixels()[1], 1);

        let sub1 = super::resolve_submap_bg_vram(
            &project,
            layout,
            lm_rom::Mapper::LoRom,
            &baseline,
            &settings,
            1,
            &staged,
        );
        assert_eq!(sub1[0].pixels()[0], 3);
        assert_eq!(sub1[0x80].pixels()[0], 1); // 0x7f unchanged
        assert_eq!(sub1[0x180].pixels()[0], 0);
        assert_eq!(sub1[0x180].pixels()[1], 13);
    }

    #[test]
    fn stripe_decoder_and_layer3_border_composite_honor_flips_and_blank_sentinel() {
        // Literal command at VRAM $5000: 2 words (byte_len=4 -> raw_len=3):
        //   word 0 = tile 1, palette 2 (0x0801)
        //   word 1 = blank sentinel (0x38fc)
        // RLE command at VRAM $5002: 2 words (byte_len=4 -> raw_len=2, rle=0x40):
        //   word = tile 1, palette 2, x_flip (0x4801)
        // Terminator: 0xff
        let mut bytes = vec![0u8; 0x8000];
        let stream: [u8; 15] = [
            0x50, 0x00, 0x00, 0x03, 0x01, 0x08, 0xfc, 0x38, 0x50, 0x02, 0x40, 0x02, 0x01, 0x48,
            0xff,
        ];
        bytes[0x100..0x100 + stream.len()].copy_from_slice(&stream);
        let rom = RomImage::from_bytes(bytes).unwrap();
        let tilemap = super::decode_stripe_tilemap_to_vram5000(&rom, 0x100).unwrap();
        assert_eq!(tilemap[0], 0x0801);
        assert_eq!(tilemap[1], 0x38fc);
        assert_eq!(tilemap[2], 0x4801);
        assert_eq!(tilemap[3], 0x4801);

        let mut tile1_pixels = [0u8; IndexedTile::PIXEL_COUNT];
        tile1_pixels[0] = 2; // top-left pixel = color index 2 in palette 2 -> CGRAM 10
        let mut tiles = vec![IndexedTile::new([0; IndexedTile::PIXEL_COUNT]); 4];
        tiles[1] = IndexedTile::new(tile1_pixels);
        let mut colors = vec![lm_graphics::Bgr555(0); 256];
        colors[10] = lm_graphics::Bgr555(0x001f); // pure red
        let palette = lm_graphics::Palette { colors };
        let bg = lm_render::Rgba {
            red: 10,
            green: 20,
            blue: 30,
            alpha: 255,
        };
        let mut frame = vec![bg; 256 * 224];
        let border = crate::overworld_editor_render::OverworldLayer3Border { tilemap, tiles };
        crate::overworld_editor_render::composite_layer3_border_onto_viewport(
            &mut frame, &border, &palette,
        );
        // Tile 0 (x=0,y=0) -> red
        assert_eq!(frame[0].red, 255);
        assert_eq!(frame[0].green, 0);
        // Tile 1 (blank sentinel 0x38fc) -> untouched bg
        assert_eq!(frame[8], bg);
        // Tile 2 (x_flip) -> top-left moves to x=16+7=23
        assert_eq!(frame[16], bg);
        assert_eq!(frame[23].red, 255);
    }

    #[test]
    fn mapper_offsets_and_search_ranges_shift_for_exlorom_and_keep_sa1() {
        assert_eq!(
            super::mapper_rom_offset(lm_rom::Mapper::LoRom, 0x06_77df),
            0x06_77df
        );
        assert_eq!(
            super::mapper_rom_offset(lm_rom::Mapper::Sa1, 0x06_77df),
            0x06_77df
        );
        assert_eq!(
            super::mapper_rom_offset(lm_rom::Mapper::ExLoRom, 0x06_77df),
            0x46_77df
        );
        let ex_reveal = super::event_reveal_locator_for_mapper(lm_rom::Mapper::ExLoRom);
        assert_eq!(ex_reveal.mapper, lm_rom::Mapper::ExLoRom);
        assert_eq!(
            ex_reveal.source_operand_offset,
            0x40_0000 + lm_profile::SMW_US_V1_OVERWORLD_EVENT_SOURCE_OPERAND_OFFSET
        );
        assert_eq!(
            super::default_main_search_range_for_mapper(lm_rom::Mapper::ExLoRom, 0x60_0000),
            ("480000".into(), "600000".into())
        );
        assert_eq!(
            super::default_main_search_range_for_mapper(lm_rom::Mapper::Sa1, 0x20_0000),
            ("80000".into(), "200000".into())
        );
    }

    #[test]
    fn event_reveal_edit_updates_dirty_state_and_recovery_generation() {
        let mut editor = super::super::RomOverworldEditor::default();
        let (app, mut workspace) = synthetic_main_overworld_workspace();
        let table = lm_overworld::EventRevealTable {
            entries: vec![lm_overworld::EventReveal {
                source_tile: 0x001,
                destination_tile: lm_overworld::encode_main_overworld_event_tile_index(10, 12)
                    .unwrap()
                    << 1,
            }],
        };
        workspace.baseline_event_reveals = Some(table.clone());
        workspace.event_reveals = Some(table);
        editor.main_layer2_workspace = Some(workspace);
        assert!(!editor.has_staged_changes());
        {
            let ws = editor.main_layer2_workspace.as_mut().unwrap();
            super::super::push_main_undo(ws);
            ws.event_reveals.as_mut().unwrap().entries[0].source_tile = 0x042;
            ws.event_reveals_revision += 1;
        }
        assert!(editor.has_staged_changes());
        assert!(editor.staged_recovery_generation(&app).is_some());
        editor.undo_main_overworld();
        assert!(!editor.has_staged_changes());
        assert_eq!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .event_reveals
                .as_ref()
                .unwrap()
                .entries[0]
                .source_tile,
            0x001
        );
    }

    #[test]
    fn playable_overworld_sprites_edit_drag_duplicate_delete_undo_and_commit_atomically() {
        let (mut app, mut workspace) = synthetic_main_overworld_workspace();
        let snapshot = app.controller_snapshot().unwrap();
        let layout = lm_profile::smw_us_v1_native_custom_overworld_sprite_layout(
            &workspace.image,
            snapshot.identity.game,
            snapshot.identity.mapper,
        )
        .unwrap();
        let controller = lm_app::NativeCustomOverworldSpriteController::decode(
            &snapshot,
            layout.stream,
            layout.record_sizes,
        )
        .unwrap();
        workspace.native_sprite_layout = Some(layout.clone());
        workspace.native_sprites = Some(controller);
        let mut editor = super::super::RomOverworldEditor {
            search_start: "80000".into(),
            search_end: "100000".into(),
            main_layer2_workspace: Some(workspace),
            ..Default::default()
        };
        assert!(!editor.has_staged_changes());

        // Insert a sprite on submap 0
        {
            let ws = editor.main_layer2_workspace.as_mut().unwrap();
            let snap = super::super::snapshot_main_workspace(ws);
            ws.native_sprites
                .as_mut()
                .unwrap()
                .apply_edits(&[lm_app::NativeCustomOverworldSpriteEdit::Insert {
                    map: 0,
                    index: 0,
                    sprite: lm_overworld::NativeCustomOverworldSprite {
                        id: 0x05,
                        x: 0x40,
                        y: 0x60,
                        screen: 0,
                        extra: vec![0xaa],
                    },
                }])
                .unwrap();
            super::super::push_main_undo_snapshot(ws, snap);
            ws.native_sprites_revision += 1;
        }
        assert!(editor.has_staged_changes());
        assert!(editor.staged_recovery_generation(&app).is_some());
        assert_eq!(editor.main_sprite_hit_test(0, (0x44, 0x64)), Some(0));
        assert_eq!(editor.main_sprite_hit_test(0, (0x10, 0x10)), None);

        // Move drag (+16, +8)
        editor.native_sprite_selection.insert(0);
        let move_drag = super::super::NativeSpriteDrag {
            map: 0,
            anchor: (0x40, 0x60),
            selected: vec![0],
            kind: super::super::NativeSpriteDragKind::Move,
        };
        editor
            .finish_main_sprite_drag(&move_drag, (0x50, 0x68))
            .unwrap();
        let moved = &editor
            .main_layer2_workspace
            .as_ref()
            .unwrap()
            .native_sprites
            .as_ref()
            .unwrap()
            .table()
            .maps[0][0];
        assert_eq!((moved.x, moved.y), (0x50, 0x68));

        // Duplicate drag
        let dup_drag = super::super::NativeSpriteDrag {
            map: 0,
            anchor: (0x50, 0x68),
            selected: vec![0],
            kind: super::super::NativeSpriteDragKind::Duplicate,
        };
        editor
            .finish_main_sprite_drag(&dup_drag, (0x80, 0x90))
            .unwrap();
        assert_eq!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .native_sprites
                .as_ref()
                .unwrap()
                .table()
                .maps[0]
                .len(),
            2
        );

        // Delete selection (removes duplicate)
        editor.delete_main_sprite_selection().unwrap();
        assert_eq!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .native_sprites
                .as_ref()
                .unwrap()
                .table()
                .maps[0]
                .len(),
            1
        );

        // Undo delete restores 2 sprites, then commit atomically and reopen from ROM!
        editor.undo_main_overworld();
        assert_eq!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .native_sprites
                .as_ref()
                .unwrap()
                .table()
                .maps[0]
                .len(),
            2
        );
        let command = editor.prepare_main_layer2_commit().unwrap();
        app.dispatch(command).unwrap();
        let reopened = app
            .project()
            .unwrap()
            .load_native_custom_overworld_sprites(layout.stream, &layout.record_sizes)
            .unwrap();
        assert_eq!(reopened.table.maps[0].len(), 2);
        assert_eq!(reopened.table.maps[0][0].id, 0x05);
        assert_eq!(
            (reopened.table.maps[0][0].x, reopened.table.maps[0][0].y),
            (0x50, 0x68)
        );
    }

    #[test]
    fn playable_overworld_warps_level_metadata_animation_options_and_png_export() {
        let (mut app, mut workspace) = synthetic_main_overworld_workspace();
        let warps = lm_overworld::OverworldWarpLinkTable {
            links: vec![lm_overworld::OverworldWarpLink {
                source: lm_overworld::OverworldWarpEndpoint {
                    packed_vertical: 0x0011,
                    horizontal_tile: 0x0007,
                },
                destination: lm_overworld::OverworldWarpEndpoint {
                    packed_vertical: 0x04a8,
                    horizontal_tile: 0x0148,
                },
            }],
        };
        workspace.baseline_warps = Some(warps.clone());
        workspace.warps = Some(warps);
        let events = lm_overworld::EventNumberMap::default();
        workspace.baseline_event_numbers = Some(events.clone());
        workspace.event_numbers = Some(events);
        let names = lm_overworld::NativeOverworldLevelNameTable {
            names: vec![lm_overworld::OverworldLevelName {
                level: 0x000,
                tiles: super::super::encode_smw_level_name("YOSHI'S ISLAND"),
                raw_flags: 0,
            }],
        };
        workspace.baseline_level_names = Some(names.clone());
        workspace.level_names = Some(names);
        let mut editor = super::super::RomOverworldEditor {
            main_layer2_workspace: Some(workspace),
            ..Default::default()
        };
        editor.load_main_warp_link();

        // Add & undo warp link
        editor.main_warp.source_vertical = "000A".into();
        editor.main_warp.source_horizontal = "0003".into();
        editor.main_warp.destination_vertical = "FFFF".into();
        editor.main_warp.destination_horizontal = "FFFF".into();
        editor.add_main_warp_link().unwrap();
        assert_eq!(
            editor
                .main_layer2_workspace
                .as_ref()
                .unwrap()
                .warps
                .as_ref()
                .unwrap()
                .links
                .len(),
            2
        );
        assert!(editor.has_staged_changes());
        assert!(editor.staged_recovery_generation(&app).is_some());
        editor.undo_main_overworld();
        assert!(!editor.has_staged_changes());

        // Toggle pristine lightning option, commit atomically, and reopen from ROM
        {
            let ws = editor.main_layer2_workspace.as_mut().unwrap();
            super::super::push_main_undo(ws);
            ws.assets.animation_options[0].original_lightning = true;
            ws.animation_options_revision += 1;
        }
        assert!(editor.has_staged_changes());
        let command = editor.prepare_main_layer2_commit().unwrap();
        app.dispatch(command).unwrap();
        let reopened_opts = app
            .project()
            .unwrap()
            .load_installed_overworld_animation_options(
                lm_profile::smw_us_v1_overworld_animation_options_layout_for_mapper(
                    lm_rom::Mapper::LoRom,
                ),
            )
            .unwrap();
        // Map 0 is bit 7 cleared -> 0xf7 & !0x80 == 0x77
        assert_eq!(reopened_opts.lightning_disable_mask, 0x77);

        // PNG export produces valid 256x224 viewport and 512x512 full map PNGs
        editor.composed_main_overview = false;
        let viewport_png = editor.render_main_overworld_png().unwrap();
        assert_eq!(&viewport_png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(
            u32::from_be_bytes(viewport_png[16..20].try_into().unwrap()),
            256
        );
        assert_eq!(
            u32::from_be_bytes(viewport_png[20..24].try_into().unwrap()),
            224
        );

        editor.composed_main_overview = true;
        let full_png = editor.render_main_overworld_png().unwrap();
        assert_eq!(&full_png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(
            u32::from_be_bytes(full_png[16..20].try_into().unwrap()),
            512
        );
        assert_eq!(
            u32::from_be_bytes(full_png[20..24].try_into().unwrap()),
            512
        );
    }

    #[test]
    fn playable_overworld_event_tilemaps_special_events_messages_layer3_and_exanimation_undo_and_render()
     {
        let (app, mut workspace) = synthetic_main_overworld_workspace();
        let tilemaps = lm_overworld::EventTilemapBuffers::default();
        workspace.baseline_event_tilemaps = Some(tilemaps.clone());
        workspace.event_tilemaps = Some(tilemaps);
        let specials = lm_overworld::SpecialEventRevealTable::default();
        workspace.baseline_special_events = Some(specials.clone());
        workspace.special_events = Some(specials);
        let messages = vec![lm_overworld::OverworldMessage([0x1f; 144]); 194];
        workspace.baseline_messages = Some(messages.clone());
        workspace.messages = Some(messages);
        let mut editor = super::super::RomOverworldEditor {
            main_layer2_workspace: Some(workspace),
            ..Default::default()
        };
        assert!(!editor.has_staged_changes());

        // Edit event tilemap cell, special event, message, Layer 3 settings, and submap ExAnimation
        {
            let ws = editor.main_layer2_workspace.as_mut().unwrap();
            super::super::push_main_undo(ws);
            let cell = super::super::layer1_cell_index(4, 3).unwrap();
            ws.event_tilemaps.as_mut().unwrap().primary_bytes_mut()[cell] = 0x12;
            ws.event_tilemaps_revision += 1;
            ws.special_events.as_mut().unwrap().directions[0] = 0x05;
            ws.special_events_revision += 1;
            ws.messages.as_mut().unwrap()[0].0 =
                super::super::encode_smw_message_text("HELLO WORLD!");
            ws.messages_revision += 1;
            let mut l3 = lm_overworld::OverworldLayer3SettingsRecord::from_bytes(
                *ws.overworld_settings.records[0].encoded(),
            );
            l3.set_uses_custom_tilemap(true);
            l3.set_tilemap_file(0x123).unwrap();
            ws.overworld_settings.records[0] =
                lm_level::ExpandedLevelSettingsRecord::from_encoded(*l3.encoded());
            ws.overworld_settings_revision += 1;
            let rec =
                super::super::build_exanimation_record("13", "00", "0001", false, "1F 00 00 7C")
                    .unwrap();
            ws.assets.submap_exanimations[0] = Some(lm_graphics::CompactExAnimation {
                header_value: 0,
                setting: 0,
                trigger_mask: 0,
                trigger_values: [0; 16],
                records: vec![rec],
            });
            ws.submap_exanimations_revision += 1;
        }
        assert!(editor.has_staged_changes());
        assert!(editor.staged_recovery_generation(&app).is_some());

        // Verify live ExAnimation rendering on the composed overworld PNG works without error
        editor.animation_preview_paused = false;
        editor.animation_preview_tick = 2;
        let animated_png = editor.render_main_overworld_png().unwrap();
        assert_eq!(&animated_png[..8], b"\x89PNG\r\n\x1a\n");

        // Undo restores all five domains cleanly
        editor.undo_main_overworld();
        assert!(!editor.has_staged_changes());
        assert!(editor.staged_recovery_generation(&app).is_none());
    }

    #[test]
    fn playable_overworld_music_and_gameplay_options_commit_reopen_and_undo() {
        let (mut app, mut workspace) = synthetic_main_overworld_workspace();
        let music = lm_profile::OverworldSubmapMusicTable::default();
        workspace.baseline_overworld_music = Some(music);
        workspace.overworld_music = Some(music);
        let opts = lm_profile::OverworldGameplayOptions::default();
        workspace.baseline_gameplay_options = Some(opts.clone());
        workspace.gameplay_options = Some(opts);
        let mut editor = super::super::RomOverworldEditor {
            main_layer2_workspace: Some(workspace),
            ..Default::default()
        };
        assert!(!editor.has_staged_changes());

        {
            let ws = editor.main_layer2_workspace.as_mut().unwrap();
            super::super::push_main_undo(ws);
            let m = ws.overworld_music.as_mut().unwrap();
            m.normal[0] = 0x08;
            m.special_world[1] = 0x09;
            ws.overworld_music_revision += 1;
            let o = ws.gameplay_options.as_mut().unwrap();
            o.allow_start_select_exit = false;
            o.allow_main_map_start_scroll = false;
            ws.gameplay_options_revision += 1;
        }
        assert!(editor.has_staged_changes());
        assert!(editor.staged_recovery_generation(&app).is_some());

        let command = editor.prepare_main_layer2_commit().unwrap();
        app.dispatch(command).unwrap();
        let reopened_music = lm_profile::load_smw_us_v1_overworld_music_for_mapper(
            &app.project().unwrap().rom,
            lm_rom::Mapper::LoRom,
        )
        .unwrap();
        assert_eq!(reopened_music.normal[0], 0x08);
        assert_eq!(reopened_music.special_world[1], 0x09);
        let reopened_opts = lm_profile::load_smw_us_v1_overworld_gameplay_options_for_mapper(
            &app.project().unwrap().rom,
            lm_rom::Mapper::LoRom,
        )
        .unwrap();
        assert!(!reopened_opts.allow_start_select_exit);
        assert!(!reopened_opts.allow_main_map_start_scroll);

        editor.undo_main_overworld();
        assert!(!editor.has_staged_changes());
    }

    #[test]
    fn playable_overworld_custom_palettes_silent_events_and_extended_options_commit_reopen_and_undo()
     {
        let (mut app, mut workspace) = synthetic_main_overworld_workspace();
        let opts = lm_profile::OverworldGameplayOptions::default();
        workspace.baseline_gameplay_options = Some(opts.clone());
        workspace.gameplay_options = Some(opts);
        let silent = lm_profile::OverworldSilentEventTable::default();
        workspace.baseline_silent_events = Some(silent.clone());
        workspace.silent_events = Some(silent);
        let mut editor = super::super::RomOverworldEditor {
            main_layer2_workspace: Some(workspace),
            ..Default::default()
        };
        assert!(!editor.has_staged_changes());

        // Enable custom palettes ($1C00), edit Normal & Special World colors, add a Layer 1 silent
        // event, enable Grouped silent events, and toggle Layer 2 fade + speed + Lightning shared palette.
        {
            let ws = editor.main_layer2_workspace.as_mut().unwrap();
            super::super::push_main_undo(ws);
            let mut custom = super::super::seed_custom_overworld_palettes(ws);
            custom.palette_for_mut(0, false)[1] = 0x7fff;
            custom.palette_for_mut(0, true)[1] = 0x03e0;
            ws.custom_palettes = Some(custom);
            ws.palette_revision += 1;

            ws.silent_events.as_mut().unwrap().records.push(
                lm_profile::OverworldSilentEventRecord {
                    event_index: 0x01,
                    flags: 0x00,
                    source_tile: 0x0055,
                    destination_tile: super::super::layer1_cell_index(2, 1).unwrap() as u16,
                },
            );
            ws.silent_events_upgrade_grouped = true;
            ws.silent_events_revision += 1;

            let o = ws.gameplay_options.as_mut().unwrap();
            o.disable_layer2_path_fade = true;
            o.layer2_path_reveal_speed = 32;
            o.lightning_uses_shared_palette = true;
            ws.gameplay_options_revision += 1;
        }
        assert!(editor.has_staged_changes());
        assert!(editor.staged_recovery_generation(&app).is_some());

        // Verify live event preview simulation transforms Layer 1 cell (2, 1) when event 01 is passed.
        let ws_ref = editor.main_layer2_workspace.as_ref().unwrap();
        let eff_before = super::super::effective_main_layer1(ws_ref, Some(1));
        assert_ne!(eff_before.tiles[64 + 2], 0x0055);
        let eff_after = super::super::effective_main_layer1(ws_ref, Some(2));
        assert_eq!(eff_after.tiles[64 + 2], 0x0055);

        // Verify Special World palette preview renders a valid PNG without error.
        editor.special_world_palette = true;
        editor.preview_event_reveals_up_to = true;
        editor.selected_event_reveal = 1;
        let sw_png = editor.render_main_overworld_png().unwrap();
        assert_eq!(&sw_png[..8], b"\x89PNG\r\n\x1a\n");

        // Commit atomically and verify ROM reopen across all three Wave 4 domains.
        let command = editor.prepare_main_layer2_commit().unwrap();
        app.dispatch(command).unwrap();
        let rom = &app.project().unwrap().rom;
        let (reopened_custom, pal_storage) =
            lm_profile::load_smw_us_v1_custom_overworld_palettes_for_mapper(
                rom,
                lm_rom::Mapper::LoRom,
            )
            .unwrap();
        assert!(matches!(
            pal_storage,
            lm_profile::SmwUsV1CustomOverworldPaletteStorage::Installed { .. }
        ));
        let reopened_custom = reopened_custom.unwrap();
        assert_eq!(reopened_custom.palette_for(0, false)[1], 0x7fff);
        assert_eq!(reopened_custom.palette_for(0, true)[1], 0x03e0);

        let (reopened_silent, silent_storage) =
            lm_profile::load_smw_us_v1_overworld_silent_events_for_mapper(
                rom,
                lm_rom::Mapper::LoRom,
            )
            .unwrap();
        assert!(matches!(
            silent_storage,
            lm_profile::SmwUsV1OverworldSilentEventStorage::Grouped { .. }
        ));
        assert_eq!(reopened_silent.records.len(), 1);
        assert_eq!(reopened_silent.records[0].source_tile, 0x0055);

        let reopened_opts = lm_profile::load_smw_us_v1_overworld_gameplay_options_for_mapper(
            rom,
            lm_rom::Mapper::LoRom,
        )
        .unwrap();
        assert!(reopened_opts.disable_layer2_path_fade);
        assert_eq!(reopened_opts.layer2_path_reveal_speed, 32);
        assert!(reopened_opts.lightning_uses_shared_palette);

        // Undo restores staged state cleanly.
        editor.undo_main_overworld();
        assert!(!editor.has_staged_changes());
    }

    #[test]
    fn playable_overworld_layer2_event_tiles_groups_and_live_preview_commit_reopen_and_undo() {
        let (mut app, mut workspace) = synthetic_main_overworld_workspace();
        let buffer = lm_profile::OverworldLayer2EventTileBuffer::default();
        workspace.baseline_layer2_event_tiles = Some(buffer.clone());
        workspace.layer2_event_tiles = Some(buffer);
        let groups = lm_profile::OverworldLayer2EventGroups::default();
        workspace.baseline_layer2_event_groups = Some(groups.clone());
        workspace.layer2_event_groups = Some(groups);
        let mut editor = super::super::RomOverworldEditor {
            main_layer2_workspace: Some(workspace),
            ..Default::default()
        };
        assert!(!editor.has_staged_changes());

        // Edit a 6x6 event tile block cell and stamp it onto event 00 at Layer 2 cell (6, 4).
        let dest_offset = lm_profile::layer2_canvas_to_dest_offset(6, 4).unwrap();
        {
            let ws = editor.main_layer2_workspace.as_mut().unwrap();
            super::super::push_main_undo(ws);
            let buf = ws.layer2_event_tiles.as_mut().unwrap();
            buf.tiles[0] = 0x1000;
            buf.tiles[35] = 0x5000;
            ws.layer2_event_tiles_revision += 1;
            ws.layer2_event_groups.as_mut().unwrap().events[0].push(
                lm_profile::OverworldLayer2EventPlacement {
                    source_offset: 0,
                    dest_offset,
                },
            );
            ws.layer2_event_groups_revision += 1;
        }
        assert!(editor.has_staged_changes());
        assert!(editor.staged_recovery_generation(&app).is_some());

        // Verify live Layer 2 event preview applies the 6x6 block when event 00 is passed.
        let ws_ref = editor.main_layer2_workspace.as_ref().unwrap();
        let eff_before = super::super::effective_main_layer2(ws_ref, Some(0));
        assert_ne!(eff_before.tiles[4 * 128 + 6], 0x1000);
        let eff_after = super::super::effective_main_layer2(ws_ref, Some(1));
        assert_eq!(eff_after.tiles[4 * 128 + 6], 0x1000);
        assert_eq!(eff_after.tiles[9 * 128 + 11], 0x5000);

        // Verify composed PNG renders cleanly with live Layer 2 event preview enabled.
        editor.preview_event_reveals_up_to = true;
        editor.selected_event_reveal = 0;
        let png = editor.render_main_overworld_png().unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");

        // Commit atomically (auto-expands pristine 512 KiB ROM to 1 MiB) and reopen both domains.
        let command = editor.prepare_main_layer2_commit().unwrap();
        app.dispatch(command).unwrap();
        let rom = &app.project().unwrap().rom;
        assert_eq!(rom.logical_len(), 0x10_0000);
        let reopened_buf = lm_profile::load_smw_us_v1_overworld_layer2_event_tiles_for_mapper(
            rom,
            lm_rom::Mapper::LoRom,
        )
        .unwrap();
        assert_eq!(reopened_buf.tiles[0], 0x1000);
        assert_eq!(reopened_buf.tiles[35], 0x5000);
        let reopened_groups = lm_profile::load_smw_us_v1_overworld_layer2_event_groups_for_mapper(
            rom,
            lm_rom::Mapper::LoRom,
        )
        .unwrap();
        assert_eq!(reopened_groups.events[0].len(), 1);
        assert_eq!(reopened_groups.events[0][0].dest_offset, dest_offset);

        // Undo restores staged state cleanly.
        editor.undo_main_overworld();
        assert!(!editor.has_staged_changes());
    }

    #[test]
    fn overworld_palette_file_codecs_and_l2_event_hit_test_work() {
        let mut colors = vec![lm_graphics::Bgr555(0); 256];
        colors[0] = lm_graphics::Bgr555(0x01fe);
        colors[65] = lm_graphics::Bgr555(0x7fff);
        colors[255] = lm_graphics::Bgr555(0x03e0);
        let pal = lm_graphics::Palette { colors };

        for name in ["test.mw3", "test.tpl", "test.pal"] {
            let encoded =
                super::super::encode_overworld_palette_file(&pal, std::path::Path::new(name))
                    .unwrap();
            let decoded = super::super::decode_overworld_palette_file(&encoded).unwrap();
            assert_eq!(decoded.colors.len(), 256);
            assert_eq!(decoded.colors[0], pal.colors[0], "{name}");
            assert_eq!(decoded.colors[65], pal.colors[65], "{name}");
            assert_eq!(decoded.colors[255], pal.colors[255], "{name}");
        }

        // Verify hit_test_l2_event_placement selects topmost overlapping 6x6 / 2x2 placement.
        let (_, mut ws) = synthetic_main_overworld_workspace();
        ws.layer2_event_tiles = Some(lm_profile::OverworldLayer2EventTileBuffer::default());
        let mut groups = lm_profile::OverworldLayer2EventGroups::default();
        groups.events[0].push(lm_profile::OverworldLayer2EventPlacement {
            source_offset: 0, // 6x6
            dest_offset: lm_profile::layer2_canvas_to_dest_offset(10, 10).unwrap(),
        });
        groups.events[0].push(lm_profile::OverworldLayer2EventPlacement {
            source_offset: 0x1680, // 2x2
            dest_offset: lm_profile::layer2_canvas_to_dest_offset(12, 12).unwrap(),
        });
        ws.layer2_event_groups = Some(groups);
        assert_eq!(
            super::super::hit_test_l2_event_placement(&ws, 0, (10, 10)),
            Some(0)
        );
        assert_eq!(
            super::super::hit_test_l2_event_placement(&ws, 0, (12, 12)),
            Some(1)
        );
        assert_eq!(
            super::super::hit_test_l2_event_placement(&ws, 0, (20, 20)),
            None
        );
    }
}
