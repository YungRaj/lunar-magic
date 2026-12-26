use super::*;

impl VanillaLevelEditor {
    pub(super) fn game_preview_camera_origin(
        &self,
        major_tiles: u16,
        minor_tiles: u16,
        vertical: bool,
    ) -> (u16, u16) {
        offset_game_preview_origin(
            game_preview_origin(self.entrance_form, major_tiles, minor_tiles, vertical),
            self.preview_camera_major_offset,
            self.preview_camera_minor_offset,
            major_tiles,
            minor_tiles,
            vertical,
        )
    }

    pub(super) fn pan_game_preview_camera(
        &mut self,
        pointer_delta: egui::Vec2,
        cell: f32,
        major_tiles: u16,
        minor_tiles: u16,
        vertical: bool,
    ) {
        if !cell.is_finite() || cell <= 0.0 || !pointer_delta.is_finite() {
            return;
        }
        self.preview_camera_pan_remainder -= pointer_delta / cell;
        let tile_delta = egui::vec2(
            self.preview_camera_pan_remainder.x.trunc(),
            self.preview_camera_pan_remainder.y.trunc(),
        );
        self.preview_camera_pan_remainder -= tile_delta;
        let entrance = game_preview_origin(self.entrance_form, major_tiles, minor_tiles, vertical);
        let current = self.game_preview_camera_origin(major_tiles, minor_tiles, vertical);
        let maximum = (
            if vertical { minor_tiles } else { major_tiles }.saturating_sub(16),
            if vertical { major_tiles } else { minor_tiles }.saturating_sub(14),
        );
        let next = (
            (i32::from(current.0) + tile_delta.x as i32).clamp(0, i32::from(maximum.0)),
            (i32::from(current.1) + tile_delta.y as i32).clamp(0, i32::from(maximum.1)),
        );
        let x_offset = next.0 - i32::from(entrance.0);
        let y_offset = next.1 - i32::from(entrance.1);
        let (major_offset, minor_offset) = if vertical {
            (y_offset, x_offset)
        } else {
            (x_offset, y_offset)
        };
        self.preview_camera_major_offset = major_offset as i16;
        self.preview_camera_minor_offset = minor_offset as i16;
    }

    pub(super) fn canvas_cell(&self) -> f32 {
        let base = if self.game_preview() {
            16.0
        } else {
            visual_smoke_editor_cell().unwrap_or(ROM_LEVEL_CANVAS_CELL)
        };
        base * f32::from(self.canvas_zoom_percent()) / 100.0
    }

    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    pub(super) fn paint_selection_over_live_frame(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        cell: f32,
        major_tiles: u16,
        minor_tiles: u16,
        vertical: bool,
        level_mode: u8,
        map16_animation_phase: u8,
        animation_phase: u8,
        visibility: crate::application::LevelViewVisibility,
        layer2_records: &[ObjectRecord],
        layer2_placements: &[lm_level::NativeObjectPlacement],
        records: &[ObjectRecord],
        placements: &[lm_level::NativeObjectPlacement],
        sprite_placements: &[lm_level::NativeSpritePlacement],
        custom_sprites: Option<&lm_level::SscResolvedTable>,
        custom_objects: Option<&lm_level::OscResolvedTable>,
        custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
    ) {
        let animation_index = usize::from(map16_animation_phase);
        let variant_start = animation_index * 4;
        let map16_variants = self
            .animated_map16_textures
            .get(variant_start..variant_start + 4);
        let map16_texture = map16_variants
            .and_then(|textures| textures.first())
            .or(self.map16_texture.as_ref());
        let layer2_variants = self
            .animated_layer2_map16_textures
            .get(variant_start..variant_start + 4);
        let layer2_texture = layer2_variants
            .and_then(|textures| textures.first())
            .or(self.layer2_map16_texture.as_ref())
            .or(map16_texture);
        let block_contents = self.block_contents_textures.get(animation_index);
        let object_minor_tiles = native_object_cache_minor_tiles(minor_tiles, vertical);
        let camera = self.game_preview_camera_origin(major_tiles, minor_tiles, vertical);
        let layer1_camera = (i32::from(camera.0) * 16, i32::from(camera.1) * 16);
        let layer2_camera = vanilla_layer2_camera_pixels(self.entrance_form, layer1_camera);
        let layer2_target = rect.translate(egui::vec2(
            screen_pixels_f32(layer1_camera.0 - layer2_camera.0) * cell / 16.0,
            screen_pixels_f32(layer1_camera.1 - layer2_camera.1) * cell / 16.0,
        ));

        if visibility.layer1
            && self.canvas_entity_selection == Some(CanvasEntitySelection::Layer1Object)
        {
            let selected = selected_object_placements(
                placements,
                &self.selected_object_group,
                self.selected_object,
            );
            let bounds = self.draw_object_artwork(
                painter,
                rect,
                cell,
                major_tiles,
                object_minor_tiles,
                vertical,
                records,
                &selected,
                custom_objects,
                custom_map16,
                map16_texture,
                map16_variants,
                block_contents,
                visibility.surface_outline,
                visibility.line_guide_outline,
            );
            draw_object_placement_markers(
                painter,
                None,
                rect,
                vertical,
                records,
                &selected,
                &self.selected_object_group,
                self.selected_object,
                map16_texture,
                &bounds,
                &self.active_object_resize_models(records, custom_objects),
                cell,
                false,
                true,
            );
        }
        if visibility.layer2
            && self.canvas_entity_selection == Some(CanvasEntitySelection::Layer2Object)
        {
            let selected = selected_object_placements(
                layer2_placements,
                &self.selected_layer2_object_group,
                self.selected_layer2_object,
            );
            let bounds = self.draw_object_artwork(
                painter,
                layer2_target,
                cell,
                major_tiles,
                object_minor_tiles,
                vertical,
                layer2_records,
                &selected,
                custom_objects,
                custom_map16,
                layer2_texture,
                layer2_variants,
                block_contents,
                visibility.surface_outline,
                visibility.line_guide_outline,
            );
            draw_object_placement_markers(
                painter,
                None,
                layer2_target,
                vertical,
                layer2_records,
                &selected,
                &self.selected_layer2_object_group,
                self.selected_layer2_object,
                layer2_texture,
                &bounds,
                &self.active_object_resize_models(layer2_records, custom_objects),
                cell,
                false,
                true,
            );
        }
        if visibility.sprites && self.canvas_entity_selection == Some(CanvasEntitySelection::Sprite)
        {
            let _ = draw_sprite_placements(SpritePlacementDraw {
                painter,
                overlay_painter: painter,
                target: rect,
                cell_size: cell,
                texture: self.sprite_texture.as_ref(),
                boss_texture: self.boss_sprite_texture.as_ref(),
                mode7_boss_texture: self
                    .mode7_boss_textures
                    .get(usize::from(animation_phase))
                    .or(self.mode7_boss_texture.as_ref()),
                animated_texture: self
                    .animated_sprite_textures
                    .get(usize::from(animation_phase))
                    .or(self.sprite_texture.as_ref()),
                placements: sprite_placements,
                cursor: None,
                selected_group: &self.selected_sprite_group,
                selected: self.selected_sprite,
                vertical,
                level_mode,
                sprite_tileset: self.form.sprite_tileset,
                sprite_memory_index: self
                    .controller
                    .as_ref()
                    .map_or(0, |controller| controller.level().sprites.header & 0x3f),
                animation_phase,
                silver_pow_active: self.silver_pow_active,
                custom_sprites,
                custom_map16,
                external_textures: &self.external_sprite_textures,
                editor_overlays: false,
                selection_visible: true,
                selected_only: true,
            });
        }
    }

    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    pub(super) fn paint_object_canvas(
        &mut self,
        painter: &egui::Painter,
        response: &egui::Response,
        rect: egui::Rect,
        cell: f32,
        major_tiles: u16,
        minor_tiles: u16,
        vertical: bool,
        level_mode: u8,
        object_tileset: u8,
        map16_animation_phase: u8,
        animation_phase: u8,
        visibility: crate::application::LevelViewVisibility,
        layer2_records: &[ObjectRecord],
        layer2_placements: &[lm_level::NativeObjectPlacement],
        layer2_tilemap: &[u16],
        records: &[ObjectRecord],
        placements: &[lm_level::NativeObjectPlacement],
        sprite_placements: &[lm_level::NativeSpritePlacement],
        custom_sprites: Option<&lm_level::SscResolvedTable>,
        custom_objects: Option<&lm_level::OscResolvedTable>,
        custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
        boss_battle: Option<BossBattleKind>,
    ) {
        // Wendy/Lemmy rooms are ordinary serialized Layer 1/2 levels.  Their
        // controller only owns the three emerging figures; suppressing the
        // level renderer here discarded all twelve authentic room objects and
        // replaced them with a synthetic approximation.
        let render_level_layers = boss_battle.is_none();
        if let Some(kind) = boss_battle {
            paint_boss_battle_arena(
                painter,
                rect,
                cell,
                kind,
                self.boss_sprite_texture.as_ref(),
                self.mode7_boss_texture.as_ref(),
                self.iggy_larry_platform_texture.as_ref(),
                self.foreground_texture.as_ref(),
                self.boss_room_texture.as_ref(),
                self.boss_room_canvas_texture.as_ref(),
                self.map16_texture.as_ref(),
            );
        } else {
            painter.rect_filled(rect, 0.0, canvas_background_color(self.canvas_backdrop));
        }
        let animation_phase_index = usize::from(map16_animation_phase);
        let map16_variant_start = animation_phase_index * 4;
        let map16_texture_variants = self
            .animated_map16_textures
            .get(map16_variant_start..map16_variant_start + 4);
        let map16_texture = map16_texture_variants
            .and_then(|textures| textures.first())
            .or(self.map16_texture.as_ref());
        let block_contents_texture = self.block_contents_textures.get(animation_phase_index);
        let layer2_map16_texture_variants = self
            .animated_layer2_map16_textures
            .get(map16_variant_start..map16_variant_start + 4);
        let layer2_map16_texture = layer2_map16_texture_variants
            .and_then(|textures| textures.first())
            .or(self.layer2_map16_texture.as_ref())
            .or(map16_texture);
        let background_map16_texture = self
            .animated_background_map16_textures
            .get(animation_phase_index)
            .or(self.background_map16_texture.as_ref());
        let background_plane_texture = self
            .animated_background_plane_textures
            .get(animation_phase_index);
        let game_camera = (self.game_preview() && self.snes_viewport())
            .then(|| self.game_preview_camera_origin(major_tiles, minor_tiles, vertical));
        let layer3_position = self.layer3_position.map(|(x, y)| {
            if game_camera.is_some() {
                (x, y)
            } else {
                self.layer3_editor_row_offset
                    .map_or((x, y), |row| (x, row * 16))
            }
        });
        let layer3_camera = game_camera.or_else(|| {
            // Lunar Magic also composites ordinary static Layer 3 backgrounds in its full
            // editor canvas. Some effects need a recovered editor-row override, but the
            // absence of that override does not mean the decoded plane is inactive.
            (!self.game_preview() && layer3_position.is_some()).then(|| {
                (
                    visual_smoke_editor_scroll_column().unwrap_or_default(),
                    visual_smoke_editor_scroll_row()
                        .or(self.initial_vertical_scroll_tiles)
                        .unwrap_or_default(),
                )
            })
        });
        let layer2_target = game_camera.map_or(rect, |camera| {
            let layer1_x = i32::from(camera.0) * 16;
            let layer1_y = i32::from(camera.1) * 16;
            let (layer2_x, layer2_y) =
                vanilla_layer2_camera_pixels(self.entrance_form, (layer1_x, layer1_y));
            rect.translate(egui::vec2(
                screen_pixels_f32(layer1_x - layer2_x) * cell / 16.0,
                screen_pixels_f32(layer1_y - layer2_y) * cell / 16.0,
            ))
        });
        if render_level_layers
            && visibility.layer3
            && !self.layer3_between_background_and_foreground
            && let (Some(texture), Some(position), Some(camera)) = (
                self.layer3_low_texture.as_ref(),
                layer3_position,
                layer3_camera,
            )
        {
            // Low-priority BG3 pixels sit behind BG2 in ordinary level compositing.
            draw_layer3_editor_or_viewport(
                painter,
                rect,
                cell,
                texture,
                position,
                camera,
                major_tiles,
                minor_tiles,
                vertical,
                game_camera.is_some(),
            );
        }
        if render_level_layers && visibility.layer2 && visual_smoke_editor_layer2() {
            draw_layer2_tilemap(
                painter,
                if self.shared_vanilla_background {
                    rect
                } else {
                    layer2_target
                },
                cell,
                layer2_tilemap,
                map16_texture,
                map16_texture_variants,
                background_map16_texture,
                self.shared_vanilla_background
                    .then_some(())
                    .and(background_plane_texture),
                self.foreground_texture.as_ref(),
                custom_map16,
                object_tileset,
                self.entrance_form,
                major_tiles,
                minor_tiles,
                vertical,
                game_camera,
                self.background_512_height,
                self.outline_texture.as_ref(),
                visibility.surface_outline,
                visibility.line_guide_outline,
            );
        }
        if render_level_layers
            && visibility.layer3
            && self.layer3_between_background_and_foreground
            && let (Some(position), Some(camera)) = (layer3_position, layer3_camera)
        {
            for texture in [
                self.layer3_low_texture.as_ref(),
                self.layer3_high_texture.as_ref(),
            ]
            .into_iter()
            .flatten()
            {
                draw_layer3_editor_or_viewport(
                    painter,
                    rect,
                    cell,
                    texture,
                    position,
                    camera,
                    major_tiles,
                    minor_tiles,
                    vertical,
                    game_camera.is_some(),
                );
            }
        }
        // The object cache uses SMW's 0x1B0-byte 16×27 screen pages. The 32×32 Layer 2 plane may
        // enlarge the visible canvas, but its final five rows are not object-cache coordinates.
        let object_minor_tiles = native_object_cache_minor_tiles(minor_tiles, vertical);
        let layer2_artwork_bounds = if render_level_layers && visibility.layer2 {
            self.draw_object_artwork(
                painter,
                layer2_target,
                cell,
                major_tiles,
                object_minor_tiles,
                vertical,
                layer2_records,
                layer2_placements,
                custom_objects,
                custom_map16,
                layer2_map16_texture,
                layer2_map16_texture_variants,
                block_contents_texture,
                visibility.surface_outline,
                visibility.line_guide_outline,
            )
        } else {
            HashMap::new()
        };
        let game_preview = self.game_preview();
        let editor_overlays = !game_preview && visual_smoke_editor_overlays();
        let mut overlay_painter = painter.clone();
        overlay_painter.set_opacity(overlay_opacity(self.translucent_overlays));
        let layer1_artwork_bounds =
            if render_level_layers && visibility.layer1 && visual_smoke_editor_layer1() {
                self.draw_object_artwork(
                    painter,
                    rect,
                    cell,
                    major_tiles,
                    object_minor_tiles,
                    vertical,
                    records,
                    placements,
                    custom_objects,
                    custom_map16,
                    map16_texture,
                    map16_texture_variants,
                    block_contents_texture,
                    visibility.surface_outline,
                    visibility.line_guide_outline,
                )
            } else {
                HashMap::new()
            };
        self.layer1_z_order_bounds =
            object_interactive_bounds(rect, vertical, placements, &layer1_artwork_bounds, cell);
        self.layer2_z_order_bounds = object_interactive_bounds(
            rect,
            vertical,
            layer2_placements,
            &layer2_artwork_bounds,
            cell,
        );
        if render_level_layers
            && visibility.layer3
            && game_camera.is_none()
            && !self.layer3_between_background_and_foreground
            && let (Some(texture), Some(position), Some(camera)) = (
                self.layer3_high_texture.as_ref(),
                layer3_position,
                layer3_camera,
            )
        {
            // Lunar Magic's editor composites every level-art layer before its sprite-preview
            // nodes. Runtime priority remains relevant to the game viewport, but applying BG3
            // high priority here hides previews that cross foreground effects (for example the
            // dolphins at level $002's water line).
            draw_layer3_editor_or_viewport(
                painter,
                rect,
                cell,
                texture,
                position,
                camera,
                major_tiles,
                minor_tiles,
                vertical,
                false,
            );
        }
        if !game_preview && self.conditional_view_state.block_exits {
            if visibility.layer2 {
                draw_block_exit_warnings(
                    painter,
                    layer2_target,
                    cell,
                    major_tiles,
                    object_minor_tiles,
                    vertical,
                    layer2_records,
                    layer2_placements,
                    self.active_standard_object_handler_map(),
                    self.conditional_view_state,
                    level_mode,
                    object_tileset,
                );
            }
            if visibility.layer1 && visual_smoke_editor_layer1() {
                draw_block_exit_warnings(
                    painter,
                    rect,
                    cell,
                    major_tiles,
                    object_minor_tiles,
                    vertical,
                    records,
                    placements,
                    self.active_standard_object_handler_map(),
                    self.conditional_view_state,
                    level_mode,
                    object_tileset,
                );
            }
        }
        let layer2_resize_models = self.active_object_resize_models(layer2_records, custom_objects);
        let layer1_resize_models = self.active_object_resize_models(records, custom_objects);
        let hit_layer2 = if visibility.layer2 {
            draw_object_placement_markers(
                &overlay_painter,
                response.interact_pointer_pos(),
                rect,
                vertical,
                layer2_records,
                layer2_placements,
                &self.selected_layer2_object_group,
                self.selected_layer2_object,
                map16_texture,
                &layer2_artwork_bounds,
                &layer2_resize_models,
                cell,
                editor_overlays,
                matches!(
                    self.canvas_entity_selection,
                    Some(CanvasEntitySelection::Layer2Object)
                ),
            )
        } else {
            Default::default()
        };
        let hit = if visibility.layer1 {
            draw_object_placement_markers(
                &overlay_painter,
                response.interact_pointer_pos(),
                rect,
                vertical,
                records,
                placements,
                &self.selected_object_group,
                self.selected_object,
                map16_texture,
                &layer1_artwork_bounds,
                &layer1_resize_models,
                cell,
                editor_overlays,
                matches!(
                    self.canvas_entity_selection,
                    Some(CanvasEntitySelection::Layer1Object)
                ),
            )
        } else {
            Default::default()
        };
        let sprite_limit = visual_smoke_editor_sprite_limit()
            .unwrap_or(sprite_placements.len())
            .min(sprite_placements.len());
        let sprite_draw = (visibility.sprites && visual_smoke_editor_sprites()).then(|| {
            draw_sprite_placements(SpritePlacementDraw {
                painter,
                overlay_painter: &overlay_painter,
                target: rect,
                cell_size: cell,
                texture: self.sprite_texture.as_ref(),
                boss_texture: self.boss_sprite_texture.as_ref(),
                mode7_boss_texture: self
                    .mode7_boss_textures
                    .get(usize::from(animation_phase))
                    .or(self.mode7_boss_texture.as_ref()),
                animated_texture: self
                    .animated_sprite_textures
                    .get(usize::from(animation_phase))
                    .or(self.sprite_texture.as_ref()),
                placements: &sprite_placements[..sprite_limit],
                cursor: response.interact_pointer_pos(),
                selected_group: &self.selected_sprite_group,
                selected: self.selected_sprite,
                vertical,
                level_mode,
                sprite_tileset: self.form.sprite_tileset,
                sprite_memory_index: self
                    .controller
                    .as_ref()
                    .map_or(0, |controller| controller.level().sprites.header & 0x3f),
                animation_phase,
                silver_pow_active: self.silver_pow_active,
                custom_sprites,
                custom_map16,
                external_textures: &self.external_sprite_textures,
                editor_overlays,
                selection_visible: matches!(
                    self.canvas_entity_selection,
                    Some(CanvasEntitySelection::Sprite)
                ),
                selected_only: false,
            })
        });
        let hit_sprite = sprite_draw.as_ref().and_then(|result| result.hit);
        self.sprite_z_order_bounds = sprite_draw.map_or_else(HashMap::new, |result| result.bounds);
        if render_level_layers
            && visibility.layer3
            && game_camera.is_some()
            && !self.layer3_between_background_and_foreground
            && let (Some(texture), Some(position), Some(camera)) = (
                self.layer3_high_texture.as_ref(),
                layer3_position,
                layer3_camera,
            )
        {
            draw_layer3_editor_or_viewport(
                painter,
                rect,
                cell,
                texture,
                position,
                camera,
                major_tiles,
                minor_tiles,
                vertical,
                game_camera.is_some(),
            );
        }
        // Paint the editor grid after the level artwork. Drawing opaque grid lines underneath
        // transparent Map16 pixels turns SMW's solid backdrop into a misleading checkerboard.
        if editor_overlays {
            if tile_grid_visible(editor_overlays, visibility) {
                draw_object_grid(
                    &overlay_painter,
                    rect,
                    cell,
                    major_tiles,
                    minor_tiles,
                    vertical,
                );
            }
            if visibility.screen_overlay == crate::application::LevelScreenOverlay::ScreenGrid {
                draw_level_screen_grid(
                    &overlay_painter,
                    rect,
                    cell,
                    major_tiles,
                    minor_tiles,
                    vertical,
                );
            }
            if visibility.screen_overlay == crate::application::LevelScreenOverlay::ScreenExits {
                draw_level_screen_exit_annotations(
                    &overlay_painter,
                    rect,
                    cell,
                    major_tiles,
                    minor_tiles,
                    vertical,
                    records,
                    self.secondary_exits.as_ref(),
                );
            }
            if visibility.screen_overlay == crate::application::LevelScreenOverlay::BoundaryGuide {
                draw_level_boundary_guide(
                    &overlay_painter,
                    rect,
                    cell,
                    level_mode,
                    self.game_preview_camera_origin(major_tiles, minor_tiles, vertical),
                    self.display_mario_regions,
                );
            }
            if self.raw_layer1_pc_address.is_none() {
                let alternate_vertical_layout =
                    lm_profile::smw_us_v1_level_mode(level_mode).alternate_layer_layout;
                let level = self.controller.as_ref().map_or(0, |controller| {
                    u16::try_from(controller.level().number).unwrap_or(0)
                });
                let entrances_overlap = self.entrance_form.level_mode_and_screen & 0x1f
                    == self.entrance_form.screen_and_method >> 4;
                if self.entrance_overlay_visibility.primary {
                    draw_primary_entrance_label(
                        &overlay_painter,
                        rect,
                        cell,
                        level,
                        self.entrance_form,
                        vertical,
                        alternate_vertical_layout,
                        entrances_overlap && self.entrance_overlay_visibility.midway,
                    );
                    draw_primary_entrance_position_warning(
                        &overlay_painter,
                        rect,
                        cell,
                        self.entrance_form,
                        vertical,
                    );
                }
                if self.entrance_overlay_visibility.secondary {
                    draw_secondary_entrances(
                        &overlay_painter,
                        rect,
                        cell,
                        level,
                        self.secondary_exits.as_ref(),
                        self.secondary_exit_references.as_deref(),
                        self.entrance_texture.as_ref(),
                        vertical,
                        alternate_vertical_layout,
                    );
                }
                if self.entrance_overlay_visibility.midway && !entrances_overlap {
                    draw_midway_entrance(
                        &overlay_painter,
                        rect,
                        cell,
                        self.entrance_texture.as_ref(),
                        self.entrance_form,
                        vertical,
                        alternate_vertical_layout,
                    );
                }
                if self.entrance_overlay_visibility.primary
                    && let Some(texture) = self.entrance_texture.as_ref()
                {
                    draw_primary_entrance_marker(
                        &overlay_painter,
                        rect,
                        cell,
                        texture,
                        self.entrance_form,
                        vertical,
                        alternate_vertical_layout,
                    );
                }
            }
        }
        if self.handle_main_entrance_drag(
            response,
            rect,
            cell,
            vertical,
            lm_profile::smw_us_v1_level_mode(level_mode).alternate_layer_layout,
        ) {
            return;
        }
        self.handle_canvas_interaction(
            response,
            hit.body,
            hit.resize,
            hit_layer2.body,
            hit_layer2.resize,
            hit_sprite,
            layer2_records,
            records,
            rect,
            cell,
            major_tiles,
            minor_tiles,
            vertical,
            visibility,
        );
    }

    pub(super) fn handle_main_entrance_drag(
        &mut self,
        response: &egui::Response,
        canvas: egui::Rect,
        cell: f32,
        vertical: bool,
        alternate_vertical_layout: bool,
    ) -> bool {
        if self.raw_layer1_pc_address.is_some() || !self.entrance_overlay_visibility.primary {
            self.dragging_main_entrance = false;
            return false;
        }
        let marker = if vertical {
            vertical_primary_entrance_marker_pixels(self.entrance_form, alternate_vertical_layout)
        } else {
            horizontal_primary_entrance_marker_pixels(self.entrance_form)
        };
        let scale = cell / 16.0;
        let marker_rect = egui::Rect::from_min_size(
            canvas.min
                + egui::vec2(
                    f32::from(marker.0) * scale,
                    f32::from(marker.1.saturating_add(2)) * scale,
                ),
            egui::vec2(16.0 * scale, 32.0 * scale),
        );
        let pressed = response.ctx.input(|input| {
            response.hovered()
                && input.pointer.button_pressed(egui::PointerButton::Primary)
                && input
                    .pointer
                    .interact_pos()
                    .is_some_and(|point| marker_rect.contains(point))
        });
        if pressed {
            self.dragging_main_entrance = true;
            response.request_focus();
        }
        if !self.dragging_main_entrance {
            return false;
        }
        if let Some(point) = response.interact_pointer_pos() {
            let x = ((point.x - canvas.min.x) / scale).round().max(0.0) as u16;
            let y = ((point.y - canvas.min.y) / scale).round().max(0.0) as u16;
            self.entrance_form = main_entrance_at_marker(
                self.entrance_form,
                x,
                y.saturating_sub(2),
                vertical,
                alternate_vertical_layout,
            );
        }
        if response
            .ctx
            .input(|input| input.pointer.button_released(egui::PointerButton::Primary))
        {
            self.dragging_main_entrance = false;
            if let Some(controller) = &mut self.entrance_controller {
                controller.set_entrance(self.entrance_form);
            }
        }
        true
    }

    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    pub(super) fn handle_canvas_interaction(
        &mut self,
        response: &egui::Response,
        hit_object: Option<usize>,
        hit_object_resize: Option<usize>,
        hit_layer2_object: Option<usize>,
        hit_layer2_resize: Option<usize>,
        hit_sprite: Option<usize>,
        layer2_records: &[ObjectRecord],
        records: &[ObjectRecord],
        rect: egui::Rect,
        cell: f32,
        major_tiles: u16,
        minor_tiles: u16,
        vertical: bool,
        visibility: crate::application::LevelViewVisibility,
    ) {
        let (primary_down, primary_released) = response.ctx.input(|input| {
            (
                input.pointer.button_down(egui::PointerButton::Primary),
                input.pointer.button_released(egui::PointerButton::Primary),
            )
        });
        if self.preview_camera_primary_pan_active {
            if primary_down {
                response.ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                let pointer_delta = response.ctx.input(|input| input.pointer.delta());
                self.pan_game_preview_camera(
                    pointer_delta,
                    cell,
                    major_tiles,
                    minor_tiles,
                    vertical,
                );
                return;
            }
            if primary_released {
                self.preview_camera_primary_pan_active = false;
                return;
            }
            self.preview_camera_primary_pan_active = false;
        }
        let dedicated_pan_tool = self.canvas_pan_mode
            && self.placement_mode.is_none()
            && self.game_preview()
            && self.snes_viewport()
            && response.hovered();
        if dedicated_pan_tool {
            response.ctx.set_cursor_icon(egui::CursorIcon::Grab);
            if primary_down {
                self.preview_camera_primary_pan_active = true;
                response.ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                let pointer_delta = response.ctx.input(|input| input.pointer.delta());
                self.pan_game_preview_camera(
                    pointer_delta,
                    cell,
                    major_tiles,
                    minor_tiles,
                    vertical,
                );
                return;
            }
        }
        // Select on the physical press, not only on egui's synthesized click at release. A
        // click-and-drag response may cease to qualify as `clicked()` after even a tiny amount of
        // pointer motion (especially through remote-desktop clients), which previously made the
        // canvas appear completely inert. The same press also becomes the anchor if egui later
        // promotes the gesture to a drag.
        let (primary_pressed, additive_selection) = response.ctx.input(|input| {
            (
                response.hovered() && input.pointer.button_pressed(egui::PointerButton::Primary),
                input.modifiers.ctrl,
            )
        });
        let selection_pressed = primary_pressed;
        if selection_pressed {
            response.request_focus();
        }
        let (gesture_at_pointer, duplicate_at_pointer, secondary_released) =
            response.ctx.input(|input| {
                let secondary_pressed = response.hovered()
                    && input.pointer.button_pressed(egui::PointerButton::Secondary);
                let force_gesture =
                    input.modifiers.shift || input.modifiers.alt || input.modifiers.ctrl;
                (
                    secondary_pressed
                        && self.mouse_gestures.unwrap_or(true)
                        && (!self.tools_panel_visible() || force_gesture),
                    secondary_pressed && !input.modifiers.any(),
                    input
                        .pointer
                        .button_released(egui::PointerButton::Secondary),
                )
            });
        if gesture_at_pointer && let Some(position) = response.interact_pointer_pos() {
            response.request_focus();
            self.mouse_gesture_start = Some(LevelMouseGestureStart { position });
            return;
        }
        if duplicate_at_pointer
            && self.placement_mode.is_none()
            && let Some(position) = response.interact_pointer_pos()
        {
            response.request_focus();
            let visible = match self.canvas_entity_selection {
                Some(CanvasEntitySelection::Layer1Object) => visibility.layer1,
                Some(CanvasEntitySelection::Layer2Object) => visibility.layer2,
                Some(CanvasEntitySelection::Sprite) => visibility.sprites,
                None => false,
            };
            if visible {
                self.begin_secondary_duplicate_drag(position, rect, cell, vertical);
                return;
            }
        }
        if secondary_released && self.mouse_gesture_start.is_some() {
            let position = response
                .interact_pointer_pos()
                .or_else(|| response.ctx.pointer_interact_pos());
            let modifiers = response.ctx.input(|input| input.modifiers);
            self.finish_level_mouse_gesture(position, modifiers);
            return;
        }
        if secondary_released && self.secondary_duplicate_drag {
            let position = response
                .interact_pointer_pos()
                .or_else(|| response.ctx.pointer_interact_pos());
            self.finish_secondary_duplicate_drag(position, rect, cell, vertical);
            return;
        }
        let empty_canvas_drag = self.game_preview()
            && self.snes_viewport()
            && self.placement_mode.is_none()
            && hit_object.is_none()
            && hit_object_resize.is_none()
            && hit_layer2_object.is_none()
            && hit_layer2_resize.is_none()
            && hit_sprite.is_none();
        if empty_canvas_drag {
            response.ctx.set_cursor_icon(egui::CursorIcon::Grab);
        }
        if empty_canvas_drag && response.drag_started_by(egui::PointerButton::Primary) {
            self.preview_camera_primary_pan_active = true;
            response.ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            let pointer_delta = response.ctx.input(|input| input.pointer.delta());
            self.pan_game_preview_camera(pointer_delta, cell, major_tiles, minor_tiles, vertical);
            return;
        }
        // Placement must use the physical press edge just like selection above. `clicked()` is
        // emitted only after release and is cancelled by a few pixels of pointer motion, which
        // made catalog objects appear impossible to place with trackpads and remote desktops.
        // Placement mode owns primary press, so inserting here cannot conflict with selection,
        // dragging, or the dedicated pan tool.
        if placement_press_accepted(primary_pressed, self.placement_mode, visibility)
            && let Some(mode) = self.placement_mode
            && let Some(position) = response.interact_pointer_pos()
        {
            match mode {
                CanvasPlacementMode::Object => {
                    self.place_object_at_canvas(position, rect, cell, vertical);
                }
                CanvasPlacementMode::Sprite => {
                    self.place_sprite_at_canvas(position, rect, cell, vertical);
                }
                CanvasPlacementMode::Layer2Object => {
                    self.place_layer2_object_at_canvas(position, rect, cell, vertical);
                }
                CanvasPlacementMode::Layer2Tile => {
                    self.paint_layer2_tile_at_canvas(position, rect, cell);
                }
            }
            return;
        }
        if selection_pressed
            && self.placement_mode.is_none()
            && let Some(index) = hit_object
            && let Some(record) = records.get(index)
            && self.update_canvas_object_group(
                CanvasEntitySelection::Layer1Object,
                index,
                additive_selection,
            )
        {
            self.selected_object = index;
            self.object_form = ObjectForm::from_record(record);
            self.object_placement_template = Some(record.clone());
        }
        if selection_pressed
            && self.placement_mode.is_none()
            && hit_object.is_none()
            && let Some(index) = hit_layer2_object
            && let Some(record) = layer2_records.get(index)
            && self.update_canvas_object_group(
                CanvasEntitySelection::Layer2Object,
                index,
                additive_selection,
            )
        {
            self.selected_layer2_object = index;
            self.layer2_object_form = ObjectForm::from_record(record);
            self.layer2_object_placement_template = Some(record.clone());
        }
        if response.clicked()
            && hit_object.is_none()
            && hit_layer2_object.is_none()
            && hit_sprite.is_none()
            && visibility.layer2
            && let Some(position) = response.interact_pointer_pos()
            && let Some(index) = layer2_tile_at_canvas_position(position, rect, cell)
            && let Some(lm_level::NativeLayer2Data::Tilemap(bytes)) =
                self.controller.as_ref().and_then(LevelController::layer2)
            && let Some(word) = bytes.get(index * 2..index * 2 + 2)
        {
            self.selected_layer2_tile = index;
            self.layer2_word = u16::from_le_bytes([word[0], word[1]]);
        }
        if selection_pressed
            && self.placement_mode.is_none()
            && let Some(index) = hit_sprite
            && let Some(controller) = &self.controller
        {
            let header = controller.level().sprites.header;
            let token = controller.level().sprites.tokens.get(index).cloned();
            if self.update_canvas_sprite_group(index, additive_selection) {
                self.selected_sprite = index;
                self.sprite_form = SpriteForm::from_token(header, token.as_ref());
            }
        }
        if response.drag_started_by(egui::PointerButton::Primary)
            && !additive_selection
            && let Some(index) = hit_sprite
        {
            if self.selected_sprite_group.len() > 1
                && self.selected_sprite_group.contains(&index)
                && let Some(position) = response.interact_pointer_pos()
                && let Some((origin_major, origin_minor)) =
                    object_native_position_at_canvas(position, rect, cell, vertical)
            {
                self.object_group_drag = Some(CanvasObjectGroupDrag {
                    domain: CanvasEntitySelection::Sprite,
                    origin_major,
                    origin_minor,
                    secondary: false,
                });
            } else {
                self.dragging_sprite = Some(index);
            }
        }
        if response.drag_started_by(egui::PointerButton::Primary)
            && !additive_selection
            && hit_sprite.is_none()
            && let Some(index) = hit_object_resize
        {
            self.resizing_object = Some(index);
            self.selected_object = index;
            self.canvas_entity_selection = Some(CanvasEntitySelection::Layer1Object);
            if let Some(record) = records.get(index) {
                self.object_form = ObjectForm::from_record(record);
                self.object_placement_template = Some(record.clone());
            }
        } else if response.drag_started_by(egui::PointerButton::Primary)
            && !additive_selection
            && hit_sprite.is_none()
            && let Some(index) = hit_object
            && let Some(record) = records.get(index)
        {
            if self.selected_object_group.len() > 1
                && self.selected_object_group.contains(&index)
                && let Some(position) = response.interact_pointer_pos()
                && let Some((origin_major, origin_minor)) =
                    object_native_position_at_canvas(position, rect, cell, vertical)
            {
                self.object_group_drag = Some(CanvasObjectGroupDrag {
                    domain: CanvasEntitySelection::Layer1Object,
                    origin_major,
                    origin_minor,
                    secondary: false,
                });
            } else {
                self.dragging_object = Some(index);
            }
            self.selected_object = index;
            self.canvas_entity_selection = Some(CanvasEntitySelection::Layer1Object);
            self.object_form = ObjectForm::from_record(record);
            self.object_placement_template = Some(record.clone());
        }
        if response.drag_started_by(egui::PointerButton::Primary)
            && !additive_selection
            && hit_sprite.is_none()
            && hit_object.is_none()
            && let Some(index) = hit_layer2_resize
        {
            self.resizing_layer2_object = Some(index);
            self.selected_layer2_object = index;
            self.canvas_entity_selection = Some(CanvasEntitySelection::Layer2Object);
            if let Some(record) = layer2_records.get(index) {
                self.layer2_object_form = ObjectForm::from_record(record);
                self.layer2_object_placement_template = Some(record.clone());
            }
        } else if response.drag_started_by(egui::PointerButton::Primary)
            && !additive_selection
            && hit_sprite.is_none()
            && hit_object.is_none()
            && let Some(index) = hit_layer2_object
            && let Some(record) = layer2_records.get(index)
        {
            if self.selected_layer2_object_group.len() > 1
                && self.selected_layer2_object_group.contains(&index)
                && let Some(position) = response.interact_pointer_pos()
                && let Some((origin_major, origin_minor)) =
                    object_native_position_at_canvas(position, rect, cell, vertical)
            {
                self.object_group_drag = Some(CanvasObjectGroupDrag {
                    domain: CanvasEntitySelection::Layer2Object,
                    origin_major,
                    origin_minor,
                    secondary: false,
                });
            } else {
                self.dragging_layer2_object = Some(index);
            }
            self.selected_layer2_object = index;
            self.canvas_entity_selection = Some(CanvasEntitySelection::Layer2Object);
            self.layer2_object_form = ObjectForm::from_record(record);
            self.layer2_object_placement_template = Some(record.clone());
        }
        if response.drag_stopped_by(egui::PointerButton::Primary) {
            if self.object_group_drag.is_some_and(|drag| !drag.secondary) {
                self.finish_object_group_drag(
                    response.interact_pointer_pos(),
                    rect,
                    cell,
                    vertical,
                );
            } else {
                self.finish_canvas_entity_drag(
                    response.interact_pointer_pos(),
                    rect,
                    cell,
                    vertical,
                );
            }
        }
        if self.dragging_object.is_none()
            && self.dragging_layer2_object.is_none()
            && self.dragging_sprite.is_none()
            && self.object_group_drag.is_none()
            && self.resizing_object.is_none()
            && self.resizing_layer2_object.is_none()
        {
            if let Some(shortcut) = canvas_entity_shortcut(response) {
                if shortcut == CanvasEntityShortcut::Insert {
                    if let Some(position) = response
                        .interact_pointer_pos()
                        .or_else(|| response.ctx.pointer_hover_pos())
                    {
                        self.apply_canvas_insert_shortcut(position, rect, cell, vertical);
                    } else {
                        self.error =
                            Some("Insert requires a pointer position on the level canvas".into());
                    }
                } else {
                    self.apply_canvas_entity_shortcut(shortcut);
                }
            } else if self.canvas_entity_selection.is_some()
                && let Some((x_delta, y_delta)) = canvas_entity_nudge(response)
            {
                self.toolbar_nudge_selection(x_delta, y_delta);
            }
        }
    }

    pub(super) fn apply_canvas_insert_shortcut(
        &mut self,
        position: egui::Pos2,
        canvas: egui::Rect,
        cell: f32,
        vertical: bool,
    ) {
        match self.canvas_entity_selection {
            Some(CanvasEntitySelection::Layer1Object) => {
                self.place_object_at_canvas(position, canvas, cell, vertical);
            }
            Some(CanvasEntitySelection::Layer2Object) => {
                self.place_layer2_object_at_canvas(position, canvas, cell, vertical);
            }
            Some(CanvasEntitySelection::Sprite) => {
                self.place_sprite_at_canvas(position, canvas, cell, vertical);
            }
            None => {}
        }
    }

    pub(super) fn update_canvas_object_group(
        &mut self,
        domain: CanvasEntitySelection,
        index: usize,
        additive: bool,
    ) -> bool {
        debug_assert!(matches!(
            domain,
            CanvasEntitySelection::Layer1Object | CanvasEntitySelection::Layer2Object
        ));
        if !additive
            && self.canvas_entity_selection == Some(domain)
            && match domain {
                CanvasEntitySelection::Layer1Object => {
                    self.selected_object_group.len() > 1
                        && self.selected_object_group.contains(&index)
                }
                CanvasEntitySelection::Layer2Object => {
                    self.selected_layer2_object_group.len() > 1
                        && self.selected_layer2_object_group.contains(&index)
                }
                CanvasEntitySelection::Sprite => unreachable!(),
            }
        {
            return true;
        }
        if !additive || self.canvas_entity_selection != Some(domain) {
            self.selected_object_group.clear();
            self.selected_layer2_object_group.clear();
            self.selected_sprite_group.clear();
            match domain {
                CanvasEntitySelection::Layer1Object => self.selected_object_group.push(index),
                CanvasEntitySelection::Layer2Object => {
                    self.selected_layer2_object_group.push(index);
                }
                CanvasEntitySelection::Sprite => unreachable!(),
            }
            self.canvas_entity_selection = Some(domain);
            return true;
        }

        let group = match domain {
            CanvasEntitySelection::Layer1Object => &mut self.selected_object_group,
            CanvasEntitySelection::Layer2Object => &mut self.selected_layer2_object_group,
            CanvasEntitySelection::Sprite => unreachable!(),
        };
        if let Some(position) = group.iter().position(|selected| *selected == index) {
            group.remove(position);
            let replacement = group.last().copied();
            if let Some(replacement) = replacement {
                match domain {
                    CanvasEntitySelection::Layer1Object => {
                        self.selected_object = replacement;
                        self.reload_object_form();
                    }
                    CanvasEntitySelection::Layer2Object => {
                        self.selected_layer2_object = replacement;
                        self.reload_layer2_object_form();
                    }
                    CanvasEntitySelection::Sprite => unreachable!(),
                }
            } else {
                self.canvas_entity_selection = None;
            }
            false
        } else {
            group.push(index);
            true
        }
    }

    pub(super) fn update_canvas_sprite_group(&mut self, index: usize, additive: bool) -> bool {
        if !additive
            && self.canvas_entity_selection == Some(CanvasEntitySelection::Sprite)
            && self.selected_sprite_group.len() > 1
            && self.selected_sprite_group.contains(&index)
        {
            return true;
        }
        if !additive || self.canvas_entity_selection != Some(CanvasEntitySelection::Sprite) {
            self.selected_object_group.clear();
            self.selected_layer2_object_group.clear();
            self.selected_sprite_group.clear();
            self.selected_sprite_group.push(index);
            self.canvas_entity_selection = Some(CanvasEntitySelection::Sprite);
            return true;
        }
        if let Some(position) = self
            .selected_sprite_group
            .iter()
            .position(|selected| *selected == index)
        {
            self.selected_sprite_group.remove(position);
            if let Some(replacement) = self.selected_sprite_group.last().copied() {
                self.selected_sprite = replacement;
                if let Some(controller) = &self.controller {
                    self.sprite_form = SpriteForm::from_token(
                        controller.level().sprites.header,
                        controller.level().sprites.tokens.get(replacement),
                    );
                }
            } else {
                self.canvas_entity_selection = None;
            }
            false
        } else {
            self.selected_sprite_group.push(index);
            true
        }
    }

    pub(super) fn apply_canvas_entity_shortcut(&mut self, shortcut: CanvasEntityShortcut) {
        let Some(selection) = self.canvas_entity_selection else {
            return;
        };
        match (selection, shortcut) {
            (_, CanvasEntityShortcut::Insert) => {}
            (_, CanvasEntityShortcut::DuplicateNextScreen) => {
                self.duplicate_selection_to_next_screen();
            }
            (selection, CanvasEntityShortcut::SelectScreen) => {
                let screen = self.canvas_navigation_screen;
                let Some(controller) = self.controller.as_ref() else {
                    return;
                };
                match selection {
                    CanvasEntitySelection::Layer1Object => {
                        self.selected_object_group = controller
                            .level()
                            .layer1
                            .objects
                            .native_placements()
                            .into_iter()
                            .filter(|placement| placement.major / 16 == screen)
                            .map(|placement| placement.record_index)
                            .collect();
                        if let Some(selected) = self.selected_object_group.first().copied() {
                            self.selected_object = selected;
                            self.reload_object_form();
                        }
                    }
                    CanvasEntitySelection::Layer2Object => {
                        let Some(lm_level::NativeLayer2Data::Objects(layer2)) = controller.layer2()
                        else {
                            return;
                        };
                        self.selected_layer2_object_group = layer2
                            .objects
                            .native_placements()
                            .into_iter()
                            .filter(|placement| placement.major / 16 == screen)
                            .map(|placement| placement.record_index)
                            .collect();
                        if let Some(selected) = self.selected_layer2_object_group.first().copied() {
                            self.selected_layer2_object = selected;
                            self.reload_layer2_object_form();
                        }
                    }
                    CanvasEntitySelection::Sprite => {
                        self.selected_sprite_group = controller
                            .level()
                            .sprites
                            .native_placements()
                            .into_iter()
                            .filter(|placement| placement.major / 16 == screen)
                            .map(|placement| placement.token_index)
                            .collect();
                        if let Some(selected) = self.selected_sprite_group.first().copied() {
                            self.selected_sprite = selected;
                            self.sprite_form = SpriteForm::from_token(
                                controller.level().sprites.header,
                                controller.level().sprites.tokens.get(selected),
                            );
                        }
                    }
                }
                let selected = match selection {
                    CanvasEntitySelection::Layer1Object => !self.selected_object_group.is_empty(),
                    CanvasEntitySelection::Layer2Object => {
                        !self.selected_layer2_object_group.is_empty()
                    }
                    CanvasEntitySelection::Sprite => !self.selected_sprite_group.is_empty(),
                };
                self.error = if selected {
                    None
                } else {
                    Some(format!(
                        "Screen {screen:02X} contains no entities in the active editing domain"
                    ))
                };
            }
            (selection, CanvasEntityShortcut::SelectAll) => {
                let Some(controller) = self.controller.as_ref() else {
                    return;
                };
                match selection {
                    CanvasEntitySelection::Layer1Object => {
                        self.selected_object_group = controller
                            .level()
                            .layer1
                            .objects
                            .native_placements()
                            .into_iter()
                            .map(|placement| placement.record_index)
                            .collect();
                        if let Some(selected) = self.selected_object_group.first().copied() {
                            self.selected_object = selected;
                            self.reload_object_form();
                        }
                    }
                    CanvasEntitySelection::Layer2Object => {
                        let Some(lm_level::NativeLayer2Data::Objects(layer2)) = controller.layer2()
                        else {
                            return;
                        };
                        self.selected_layer2_object_group = layer2
                            .objects
                            .native_placements()
                            .into_iter()
                            .map(|placement| placement.record_index)
                            .collect();
                        if let Some(selected) = self.selected_layer2_object_group.first().copied() {
                            self.selected_layer2_object = selected;
                            self.reload_layer2_object_form();
                        }
                    }
                    CanvasEntitySelection::Sprite => {
                        self.selected_sprite_group = controller
                            .level()
                            .sprites
                            .native_placements()
                            .into_iter()
                            .map(|placement| placement.token_index)
                            .collect();
                        if let Some(selected) = self.selected_sprite_group.first().copied() {
                            self.selected_sprite = selected;
                            self.sprite_form = SpriteForm::from_token(
                                controller.level().sprites.header,
                                controller.level().sprites.tokens.get(selected),
                            );
                        }
                    }
                }
                self.error = None;
            }
            (CanvasEntitySelection::Layer1Object, CanvasEntityShortcut::Duplicate) => {
                if self.selected_object_group.len() > 1 {
                    let selected = self.selected_object_group.clone();
                    let Some(controller) = self.controller.as_mut() else {
                        return;
                    };
                    let mut predicted = controller.level().layer1.objects.clone();
                    let clones = match predicted.duplicate_ordinary_object_group(&selected, 0, 0) {
                        Ok(clones) => clones,
                        Err(error) => {
                            self.error = Some(error.to_string());
                            return;
                        }
                    };
                    self.apply_object_result(Ok(NativeLevelEdit::Objects(vec![
                        ObjectEdit::DuplicateOrdinaryGroup {
                            selected,
                            major_delta: 0,
                            minor_delta: 0,
                        },
                    ])));
                    if self.error.is_none() {
                        self.selected_object_group = clones;
                        self.selected_object = self.selected_object_group[0];
                        self.reload_object_form();
                    }
                    return;
                }
                let Some(record) = self.controller.as_ref().and_then(|controller| {
                    controller
                        .level()
                        .layer1
                        .objects
                        .records
                        .get(self.selected_object)
                        .cloned()
                }) else {
                    return;
                };
                let index = self.selected_object.saturating_add(1);
                let previous = self.selected_object;
                self.selected_object = index;
                self.apply_object_result(Ok(NativeLevelEdit::Objects(vec![ObjectEdit::Insert {
                    index,
                    record,
                }])));
                if self.error.is_some() {
                    self.selected_object = previous;
                    self.reload_object_form();
                }
            }
            (CanvasEntitySelection::Layer1Object, CanvasEntityShortcut::Remove) => {
                if self.selected_object_group.len() > 1 {
                    let mut indexes = self.selected_object_group.clone();
                    indexes.sort_unstable_by(|left, right| right.cmp(left));
                    self.apply_object_result(Ok(NativeLevelEdit::Objects(
                        indexes
                            .into_iter()
                            .map(|index| ObjectEdit::Remove { index })
                            .collect(),
                    )));
                    if self.error.is_none() {
                        self.selected_object_group.clear();
                        self.canvas_entity_selection = None;
                    }
                    return;
                }
                self.apply_object_result(Ok(NativeLevelEdit::Objects(vec![ObjectEdit::Remove {
                    index: self.selected_object,
                }])));
                if self.error.is_none() {
                    self.canvas_entity_selection = None;
                }
            }
            (CanvasEntitySelection::Layer2Object, CanvasEntityShortcut::Duplicate) => {
                if self.selected_layer2_object_group.len() > 1 {
                    let selected = self.selected_layer2_object_group.clone();
                    let Some(controller) = self.controller.as_mut() else {
                        return;
                    };
                    let Some(lm_level::NativeLayer2Data::Objects(layer2)) = controller.layer2()
                    else {
                        return;
                    };
                    let mut predicted = layer2.objects.clone();
                    let clones = match predicted.duplicate_ordinary_object_group(&selected, 0, 0) {
                        Ok(clones) => clones,
                        Err(error) => {
                            self.error = Some(error.to_string());
                            return;
                        }
                    };
                    match controller.apply_layer2_object_edits(&[
                        ObjectEdit::DuplicateOrdinaryGroup {
                            selected,
                            major_delta: 0,
                            minor_delta: 0,
                        },
                    ]) {
                        Ok(()) => {
                            self.selected_layer2_object_group = clones;
                            self.selected_layer2_object = self.selected_layer2_object_group[0];
                            self.reload_layer2_object_form();
                            self.error = None;
                        }
                        Err(error) => self.error = Some(error.to_string()),
                    }
                    return;
                }
                let Some(record) = self.controller.as_ref().and_then(|controller| {
                    let lm_level::NativeLayer2Data::Objects(layer2) = controller.layer2()? else {
                        return None;
                    };
                    layer2
                        .objects
                        .records
                        .get(self.selected_layer2_object)
                        .cloned()
                }) else {
                    return;
                };
                let index = self.selected_layer2_object.saturating_add(1);
                let Some(controller) = self.controller.as_mut() else {
                    return;
                };
                match controller.apply_layer2_object_edits(&[ObjectEdit::Insert { index, record }])
                {
                    Ok(()) => {
                        self.selected_layer2_object = index;
                        self.reload_layer2_object_form();
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
            (CanvasEntitySelection::Layer2Object, CanvasEntityShortcut::Remove) => {
                if self.selected_layer2_object_group.len() > 1 {
                    let mut indexes = self.selected_layer2_object_group.clone();
                    indexes.sort_unstable_by(|left, right| right.cmp(left));
                    let Some(controller) = self.controller.as_mut() else {
                        return;
                    };
                    let edits: Vec<_> = indexes
                        .into_iter()
                        .map(|index| ObjectEdit::Remove { index })
                        .collect();
                    match controller.apply_layer2_object_edits(&edits) {
                        Ok(()) => {
                            self.selected_layer2_object_group.clear();
                            self.canvas_entity_selection = None;
                            self.reload_layer2_object_form();
                            self.error = None;
                        }
                        Err(error) => self.error = Some(error.to_string()),
                    }
                    return;
                }
                let index = self.selected_layer2_object;
                let Some(controller) = self.controller.as_mut() else {
                    return;
                };
                match controller.apply_layer2_object_edits(&[ObjectEdit::Remove { index }]) {
                    Ok(()) => {
                        self.reload_layer2_object_form();
                        self.canvas_entity_selection = None;
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
            (CanvasEntitySelection::Sprite, CanvasEntityShortcut::Duplicate) => {
                if self.selected_sprite_group.len() > 1 {
                    let selected = self.selected_sprite_group.clone();
                    let Some(controller) = self.controller.as_mut() else {
                        return;
                    };
                    let vertical = lm_profile::smw_us_v1_level_mode(
                        controller.level().layer1.header.level_mode(),
                    )
                    .vertical;
                    let mut predicted = controller.level().sprites.clone();
                    let clones = match predicted.duplicate_record_group(
                        &selected,
                        0,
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
                        major_delta: 0,
                        minor_delta: 0,
                    }]) {
                        Ok(()) => {
                            self.selected_sprite_group = clones;
                            self.selected_sprite = self.selected_sprite_group[0];
                            self.sprite_form = SpriteForm::from_token(
                                controller.level().sprites.header,
                                controller.level().sprites.tokens.get(self.selected_sprite),
                            );
                            self.error = None;
                        }
                        Err(error) => self.error = Some(error.to_string()),
                    }
                    return;
                }
                let Some(token) = self.controller.as_ref().and_then(|controller| {
                    controller
                        .level()
                        .sprites
                        .tokens
                        .get(self.selected_sprite)
                        .cloned()
                }) else {
                    return;
                };
                self.insert_canvas_sprite_token(token);
            }
            (CanvasEntitySelection::Sprite, CanvasEntityShortcut::Remove) => {
                if self.selected_sprite_group.len() > 1 {
                    let mut indexes = self.selected_sprite_group.clone();
                    indexes.sort_unstable_by(|left, right| right.cmp(left));
                    let edits: Vec<_> = indexes
                        .into_iter()
                        .map(|index| NativeLevelEdit::RemoveSprite { index })
                        .collect();
                    let Some(controller) = self.controller.as_mut() else {
                        return;
                    };
                    match controller.apply_edits(&edits) {
                        Ok(()) => {
                            self.selected_sprite_group.clear();
                            self.selected_sprite = self
                                .selected_sprite
                                .min(controller.level().sprites.tokens.len().saturating_sub(1));
                            self.sprite_form = SpriteForm::from_token(
                                controller.level().sprites.header,
                                controller.level().sprites.tokens.get(self.selected_sprite),
                            );
                            self.canvas_entity_selection = None;
                            self.error = None;
                        }
                        Err(error) => self.error = Some(error.to_string()),
                    }
                    return;
                }
                let index = self.selected_sprite;
                let Some(controller) = self.controller.as_mut() else {
                    return;
                };
                match controller.apply_edits(&[NativeLevelEdit::RemoveSprite { index }]) {
                    Ok(()) => {
                        self.selected_sprite = self
                            .selected_sprite
                            .min(controller.level().sprites.tokens.len().saturating_sub(1));
                        self.sprite_form = SpriteForm::from_token(
                            controller.level().sprites.header,
                            controller.level().sprites.tokens.get(self.selected_sprite),
                        );
                        self.selected_sprite_group.clear();
                        self.canvas_entity_selection = None;
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
        }
    }

    pub(super) fn finish_level_mouse_gesture(
        &mut self,
        end: Option<egui::Pos2>,
        modifiers: egui::Modifiers,
    ) {
        let Some(start) = self.mouse_gesture_start.take() else {
            return;
        };
        let Some(end) = end else {
            return;
        };
        let Some(action) = classify_level_mouse_gesture(start.position, end, modifiers) else {
            return;
        };
        let command = match action {
            LevelMouseGestureAction::HistoryBack => Some(Command::NavigateLevel(
                lm_app::LevelNavigationDirection::Back,
            )),
            LevelMouseGestureAction::HistoryForward => Some(Command::NavigateLevel(
                lm_app::LevelNavigationDirection::Forward,
            )),
            LevelMouseGestureAction::PreviousLevel => self
                .controller
                .as_ref()
                .and_then(|controller| controller.level().number.checked_sub(1))
                .and_then(|level| u16::try_from(level).ok())
                .map(Command::SelectLevel),
            LevelMouseGestureAction::NextLevel => self
                .controller
                .as_ref()
                .and_then(|controller| controller.level().number.checked_add(1))
                .filter(|level| *level < 0x200)
                .and_then(|level| u16::try_from(level).ok())
                .map(Command::SelectLevel),
            LevelMouseGestureAction::FollowExit => {
                // Gesture transitions share the application's ordinary staged-level boundary so
                // the separate auto-save-on-gesture option can save without presenting a dialog.
                // The toolbar follow command retains its explicit Save/Discard/Cancel workflow.
                match self.screen_exit_command_at_position(start.position) {
                    Ok(command) => command,
                    Err(error) => {
                        self.error = Some(error);
                        None
                    }
                }
            }
        };
        if let Some(command) = command {
            self.pending_mouse_gesture_command = Some(command.clone());
            self.pending_canvas_command = Some(command);
            self.error = None;
        }
    }

    pub(super) fn begin_secondary_duplicate_drag(
        &mut self,
        position: egui::Pos2,
        canvas: egui::Rect,
        cell: f32,
        vertical: bool,
    ) {
        let selection = self.canvas_entity_selection;
        self.duplicate_canvas_selection_at(position, canvas, cell, vertical);
        if self.error.is_some() {
            return;
        }
        match selection {
            Some(CanvasEntitySelection::Layer1Object) => {
                if self.selected_object_group.len() > 1 {
                    let Some((origin_major, origin_minor)) =
                        object_native_position_at_canvas(position, canvas, cell, vertical)
                    else {
                        return;
                    };
                    self.object_group_drag = Some(CanvasObjectGroupDrag {
                        domain: CanvasEntitySelection::Layer1Object,
                        origin_major,
                        origin_minor,
                        secondary: true,
                    });
                } else {
                    self.dragging_object = Some(self.selected_object);
                }
            }
            Some(CanvasEntitySelection::Layer2Object) => {
                if self.selected_layer2_object_group.len() > 1 {
                    let Some((origin_major, origin_minor)) =
                        object_native_position_at_canvas(position, canvas, cell, vertical)
                    else {
                        return;
                    };
                    self.object_group_drag = Some(CanvasObjectGroupDrag {
                        domain: CanvasEntitySelection::Layer2Object,
                        origin_major,
                        origin_minor,
                        secondary: true,
                    });
                } else {
                    self.dragging_layer2_object = Some(self.selected_layer2_object);
                }
            }
            Some(CanvasEntitySelection::Sprite) => {
                if self.selected_sprite_group.len() > 1 {
                    let Some((origin_major, origin_minor)) =
                        object_native_position_at_canvas(position, canvas, cell, vertical)
                    else {
                        return;
                    };
                    self.object_group_drag = Some(CanvasObjectGroupDrag {
                        domain: CanvasEntitySelection::Sprite,
                        origin_major,
                        origin_minor,
                        secondary: true,
                    });
                } else {
                    self.dragging_sprite = Some(self.selected_sprite);
                }
            }
            None => return,
        }
        self.secondary_duplicate_drag = true;
    }

    pub(super) fn finish_canvas_entity_drag(
        &mut self,
        position: Option<egui::Pos2>,
        canvas: egui::Rect,
        cell: f32,
        vertical: bool,
    ) {
        if let (Some(index), Some(position)) = (self.resizing_object.take(), position) {
            self.resize_object_to_canvas(index, position, canvas, cell, vertical);
        } else if let (Some(index), Some(position)) = (self.resizing_layer2_object.take(), position)
        {
            self.resize_layer2_object_to_canvas(index, position, canvas, cell, vertical);
        } else if let (Some(index), Some(position)) = (self.dragging_sprite.take(), position) {
            self.move_sprite_to_canvas(index, position, canvas, cell, vertical);
        } else if let (Some(index), Some(position)) = (self.dragging_object.take(), position) {
            self.move_object_to_canvas(index, position, canvas, cell, vertical);
        } else if let (Some(index), Some(position)) = (self.dragging_layer2_object.take(), position)
        {
            self.move_layer2_object_to_canvas(index, position, canvas, cell, vertical);
        } else if position.is_none() {
            self.dragging_sprite = None;
            self.dragging_object = None;
            self.dragging_layer2_object = None;
            self.resizing_object = None;
            self.resizing_layer2_object = None;
        }
    }

    pub(super) fn finish_secondary_duplicate_drag(
        &mut self,
        position: Option<egui::Pos2>,
        canvas: egui::Rect,
        cell: f32,
        vertical: bool,
    ) {
        if self.object_group_drag.is_some_and(|drag| drag.secondary) {
            self.finish_object_group_drag(position, canvas, cell, vertical);
        } else {
            self.finish_canvas_entity_drag(position, canvas, cell, vertical);
        }
        self.secondary_duplicate_drag = false;
    }

    pub(super) fn clear_z_order_bounds(&mut self) {
        self.layer1_z_order_bounds.clear();
        self.layer2_z_order_bounds.clear();
        self.sprite_z_order_bounds.clear();
    }

    /// Reproduces Lunar Magic's unmodified right-click placement boundary for the one selected
    /// native entity. The original clones the selection before relocating it, so the source stays
    /// in place and the newly inserted record becomes the active selection.
    pub(super) fn duplicate_canvas_selection_at(
        &mut self,
        position: egui::Pos2,
        canvas: egui::Rect,
        cell: f32,
        vertical: bool,
    ) {
        match self.canvas_entity_selection {
            Some(CanvasEntitySelection::Layer1Object) => {
                if self.selected_object_group.len() > 1 {
                    self.duplicate_object_group_at(
                        CanvasEntitySelection::Layer1Object,
                        position,
                        canvas,
                        cell,
                        vertical,
                    );
                } else {
                    self.place_object_at_canvas(position, canvas, cell, vertical);
                }
            }
            Some(CanvasEntitySelection::Layer2Object) => {
                if self.selected_layer2_object_group.len() > 1 {
                    self.duplicate_object_group_at(
                        CanvasEntitySelection::Layer2Object,
                        position,
                        canvas,
                        cell,
                        vertical,
                    );
                } else {
                    self.place_layer2_object_at_canvas(position, canvas, cell, vertical);
                }
            }
            Some(CanvasEntitySelection::Sprite) => {
                if self.selected_sprite_group.len() > 1 {
                    self.duplicate_sprite_group_at(position, canvas, cell, vertical);
                } else {
                    self.place_sprite_at_canvas(position, canvas, cell, vertical);
                }
            }
            None => {}
        }
    }

    pub(super) fn duplicate_object_group_at(
        &mut self,
        domain: CanvasEntitySelection,
        position: egui::Pos2,
        canvas: egui::Rect,
        cell: f32,
        vertical: bool,
    ) {
        let Some((target_major, target_minor)) =
            object_native_position_at_canvas(position, canvas, cell, vertical)
        else {
            self.error = Some("object group placement is outside the native level space".into());
            return;
        };
        let selected = match domain {
            CanvasEntitySelection::Layer1Object => self.selected_object_group.clone(),
            CanvasEntitySelection::Layer2Object => self.selected_layer2_object_group.clone(),
            CanvasEntitySelection::Sprite => return,
        };
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        let stream = match domain {
            CanvasEntitySelection::Layer1Object => &controller.level().layer1.objects,
            CanvasEntitySelection::Layer2Object => {
                let Some(lm_level::NativeLayer2Data::Objects(layer2)) = controller.layer2() else {
                    self.error =
                        Some("the current level does not use object-backed Layer 2".into());
                    return;
                };
                &layer2.objects
            }
            CanvasEntitySelection::Sprite => return,
        };
        let Some((anchor_major, anchor_minor)) = object_group_anchor(stream, &selected) else {
            self.error = Some("selected object group contains no visible native placement".into());
            return;
        };
        let requested_major = target_major - anchor_major;
        let requested_minor = target_minor - anchor_minor;
        let positions: Vec<_> = stream
            .native_placements()
            .into_iter()
            .filter(|placement| selected.contains(&placement.record_index))
            .map(|placement| (i32::from(placement.major), i32::from(placement.minor)))
            .collect();
        let Some((major_delta, minor_delta)) = nearest_valid_group_delta(
            &positions,
            requested_major,
            requested_minor,
            512,
            i32::from(level_minor_tile_limit(vertical)),
        ) else {
            self.error = Some("no nonzero shared object displacement remains in bounds".into());
            return;
        };
        let mut predicted = stream.clone();
        let cloned =
            match predicted.duplicate_ordinary_object_group(&selected, major_delta, minor_delta) {
                Ok(cloned) => cloned,
                Err(error) => {
                    self.error = Some(error.to_string());
                    return;
                }
            };
        let edit = ObjectEdit::DuplicateOrdinaryGroup {
            selected,
            major_delta,
            minor_delta,
        };
        let result = match domain {
            CanvasEntitySelection::Layer1Object => {
                controller.apply_edits(&[NativeLevelEdit::Objects(vec![edit])])
            }
            CanvasEntitySelection::Layer2Object => controller.apply_layer2_object_edits(&[edit]),
            CanvasEntitySelection::Sprite => return,
        };
        match result {
            Ok(()) => {
                match domain {
                    CanvasEntitySelection::Layer1Object => {
                        self.selected_object_group = cloned;
                        self.selected_object = self.selected_object_group[0];
                        self.reload_object_form();
                    }
                    CanvasEntitySelection::Layer2Object => {
                        self.selected_layer2_object_group = cloned;
                        self.selected_layer2_object = self.selected_layer2_object_group[0];
                        self.reload_layer2_object_form();
                    }
                    CanvasEntitySelection::Sprite => return,
                }
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    pub(super) fn duplicate_sprite_group_at(
        &mut self,
        position: egui::Pos2,
        canvas: egui::Rect,
        cell: f32,
        vertical: bool,
    ) {
        let Some((target_major, target_minor)) =
            object_native_position_at_canvas(position, canvas, cell, vertical)
        else {
            self.error = Some("sprite group placement is outside the native level space".into());
            return;
        };
        let selected = self.selected_sprite_group.clone();
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        let stream = &controller.level().sprites;
        let Some((anchor_major, anchor_minor)) = sprite_group_anchor(stream, &selected) else {
            self.error = Some("selected sprite group contains no visible native placement".into());
            return;
        };
        let requested_major = target_major - anchor_major;
        let requested_minor = target_minor - anchor_minor;
        let positions: Vec<_> = stream
            .native_placements()
            .into_iter()
            .filter(|placement| selected.contains(&placement.token_index))
            .map(|placement| (i32::from(placement.major), i32::from(placement.minor)))
            .collect();
        let Some((major_delta, minor_delta)) = nearest_valid_group_delta(
            &positions,
            requested_major,
            requested_minor,
            512,
            i32::from(level_minor_tile_limit(vertical)),
        ) else {
            self.error = Some("no nonzero shared sprite displacement remains in bounds".into());
            return;
        };
        let mut predicted = stream.clone();
        let cloned = match predicted.duplicate_record_group(
            &selected,
            major_delta,
            minor_delta,
            vertical,
            controller.sprite_lengths(),
        ) {
            Ok(cloned) => cloned,
            Err(error) => {
                self.error = Some(error.to_string());
                return;
            }
        };
        match controller.apply_edits(&[NativeLevelEdit::DuplicateSpriteGroup {
            selected,
            major_delta,
            minor_delta,
        }]) {
            Ok(()) => {
                self.selected_sprite_group = cloned;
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

    pub(super) fn finish_object_group_drag(
        &mut self,
        position: Option<egui::Pos2>,
        canvas: egui::Rect,
        cell: f32,
        vertical: bool,
    ) {
        let Some(drag) = self.object_group_drag.take() else {
            return;
        };
        let Some((target_major, target_minor)) = position.and_then(|position| {
            object_native_position_at_canvas(position, canvas, cell, vertical)
        }) else {
            return;
        };
        let requested_major = target_major - drag.origin_major;
        let requested_minor = target_minor - drag.origin_minor;
        if requested_major == 0 && requested_minor == 0 {
            return;
        }
        let selected = match drag.domain {
            CanvasEntitySelection::Layer1Object => self.selected_object_group.clone(),
            CanvasEntitySelection::Layer2Object => self.selected_layer2_object_group.clone(),
            CanvasEntitySelection::Sprite => self.selected_sprite_group.clone(),
        };
        let allow_fragmentation = self.allow_fragmentation();
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        let stream = match drag.domain {
            CanvasEntitySelection::Layer1Object => &controller.level().layer1.objects,
            CanvasEntitySelection::Layer2Object => {
                let Some(lm_level::NativeLayer2Data::Objects(layer2)) = controller.layer2() else {
                    self.error =
                        Some("the current level does not use object-backed Layer 2".into());
                    return;
                };
                &layer2.objects
            }
            CanvasEntitySelection::Sprite => {
                let positions: Vec<_> = controller
                    .level()
                    .sprites
                    .native_placements()
                    .into_iter()
                    .filter(|placement| selected.contains(&placement.token_index))
                    .map(|placement| (i32::from(placement.major), i32::from(placement.minor)))
                    .collect();
                let Some((major_delta, minor_delta)) = nearest_valid_group_delta(
                    &positions,
                    requested_major,
                    requested_minor,
                    512,
                    i32::from(level_minor_tile_limit(vertical)),
                ) else {
                    return;
                };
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
                match controller.apply_edits(&[NativeLevelEdit::RelocateSpriteGroup {
                    selected,
                    major_delta,
                    minor_delta,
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
                return;
            }
        };
        let positions: Vec<_> = stream
            .native_placements()
            .into_iter()
            .filter(|placement| selected.contains(&placement.record_index))
            .map(|placement| (i32::from(placement.major), i32::from(placement.minor)))
            .collect();
        let Some((major_delta, minor_delta)) = nearest_valid_group_delta(
            &positions,
            requested_major,
            requested_minor,
            512,
            i32::from(level_minor_tile_limit(vertical)),
        ) else {
            return;
        };
        let mut predicted = stream.clone();
        let moved = match predicted.relocate_ordinary_object_group_with_fragmentation(
            &selected,
            major_delta,
            minor_delta,
            allow_fragmentation,
        ) {
            Ok(moved) => moved,
            Err(error) => {
                self.error = Some(error.to_string());
                return;
            }
        };
        let edit = ObjectEdit::RelocateOrdinaryGroup {
            selected,
            major_delta,
            minor_delta,
            allow_fragmentation,
        };
        let result = match drag.domain {
            CanvasEntitySelection::Layer1Object => {
                controller.apply_edits(&[NativeLevelEdit::Objects(vec![edit])])
            }
            CanvasEntitySelection::Layer2Object => controller.apply_layer2_object_edits(&[edit]),
            CanvasEntitySelection::Sprite => return,
        };
        match result {
            Ok(()) => {
                match drag.domain {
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
                    CanvasEntitySelection::Sprite => return,
                }
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    pub(super) fn insert_canvas_sprite_token(&mut self, token: SpriteToken) {
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        let index = self.selected_sprite.saturating_add(1);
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
                self.selected_sprite_group.clear();
                self.selected_sprite_group.push(selected);
                self.selected_object_group.clear();
                self.selected_layer2_object_group.clear();
                self.sprite_form = SpriteForm::from_token(
                    controller.level().sprites.header,
                    controller.level().sprites.tokens.get(selected),
                );
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    pub(super) fn paint_layer2_tile_at_canvas(
        &mut self,
        position: egui::Pos2,
        canvas: egui::Rect,
        cell: f32,
    ) {
        if !layer2_tilemap_editable(self.shared_vanilla_background) {
            self.error = Some(
                "shared pristine backgrounds require a copy-on-write Layer 2 runtime installation"
                    .into(),
            );
            return;
        }
        let Some(index) = layer2_tile_at_canvas_position(position, canvas, cell) else {
            self.error = Some("Layer 2 tile lies outside the native 32×32 background".into());
            return;
        };
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        match controller.apply_layer2_tilemap_words(&[(index, self.layer2_word)]) {
            Ok(()) => {
                self.selected_layer2_tile = index;
                self.map16_key = None;
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    pub(super) fn place_object_at_canvas(
        &mut self,
        position: egui::Pos2,
        canvas: egui::Rect,
        cell: f32,
        vertical: bool,
    ) {
        let Some((screen, coordinates, perpendicular_high)) =
            object_placement_at_canvas_position(position, canvas, cell, vertical)
        else {
            self.error = Some("object placement is outside the native 16×512-tile space".into());
            return;
        };
        let record = match self.object_record_for_placement() {
            Ok(record) if record.is_positioned_object() => record,
            Ok(_) => {
                self.error = Some(
                    "canvas placement requires a standard or extended object, not a command-zero control"
                        .into(),
                );
                return;
            }
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        let mut predicted = controller.level().layer1.objects.clone();
        let selected = match predicted.insert_ordinary_object_at_position(
            record.clone(),
            screen,
            coordinates,
            perpendicular_high,
        ) {
            Ok(selected) => selected,
            Err(error) => {
                self.error = Some(error.to_string());
                return;
            }
        };
        match controller.apply_edits(&[NativeLevelEdit::Objects(vec![
            ObjectEdit::InsertOrdinaryAtPosition {
                record,
                screen,
                coordinates,
                perpendicular_high,
            },
        ])]) {
            Ok(()) => {
                self.selected_object = selected;
                self.selected_object_group.clear();
                self.selected_object_group.push(selected);
                self.selected_layer2_object_group.clear();
                self.reload_object_form();
                // Keep the active catalog item armed for repeated placement. The user leaves
                // placement explicitly via Select/Move, Escape, another tool, or another item.
                self.placement_mode = Some(CanvasPlacementMode::Object);
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    pub(super) fn place_layer2_object_at_canvas(
        &mut self,
        position: egui::Pos2,
        canvas: egui::Rect,
        cell: f32,
        vertical: bool,
    ) {
        let Some((screen, coordinates, perpendicular_high)) =
            object_placement_at_canvas_position(position, canvas, cell, vertical)
        else {
            self.error =
                Some("Layer 2 object placement is outside the native 16×512-tile space".into());
            return;
        };
        let record = match self.layer2_object_record_for_placement() {
            Ok(record) if record.is_positioned_object() => record,
            Ok(_) => {
                self.error = Some(
                    "canvas placement requires a standard or extended Layer 2 object, not a command-zero control"
                        .into(),
                );
                return;
            }
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        let Some(lm_level::NativeLayer2Data::Objects(layer2)) = controller.layer2() else {
            self.error = Some("the current level does not use object-backed Layer 2".into());
            return;
        };
        let mut predicted = layer2.objects.clone();
        let selected = match predicted.insert_ordinary_object_at_position(
            record.clone(),
            screen,
            coordinates,
            perpendicular_high,
        ) {
            Ok(selected) => selected,
            Err(error) => {
                self.error = Some(error.to_string());
                return;
            }
        };
        match controller.apply_layer2_object_edits(&[ObjectEdit::InsertOrdinaryAtPosition {
            record: record.clone(),
            screen,
            coordinates,
            perpendicular_high,
        }]) {
            Ok(()) => {
                self.selected_layer2_object = selected;
                self.selected_layer2_object_group.clear();
                self.selected_layer2_object_group.push(selected);
                self.selected_object_group.clear();
                if let Some(lm_level::NativeLayer2Data::Objects(layer2)) = controller.layer2() {
                    self.layer2_object_form =
                        ObjectForm::from_record(&layer2.objects.records[selected]);
                }
                self.layer2_object_placement_template = Some(record);
                self.placement_mode = Some(CanvasPlacementMode::Layer2Object);
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    pub(super) fn layer2_object_record_for_placement(&self) -> Result<ObjectRecord, String> {
        if let Some(mut record) = self.layer2_object_placement_template.clone()
            && record.command_id() == self.layer2_object_form.command_id
            && record.parameter() == self.layer2_object_form.parameter
        {
            record
                .set_coordinate_nibbles(ObjectCoordinateNibbles {
                    first: self.layer2_object_form.first_coordinate,
                    second: self.layer2_object_form.second_coordinate,
                })
                .map_err(|error| error.to_string())?;
            record
                .set_advances_screen(self.layer2_object_form.advances_screen)
                .map_err(|error| error.to_string())?;
            return Ok(record);
        }
        self.layer2_object_form.ordinary_record()
    }

    pub(super) fn object_record_for_placement(&self) -> Result<ObjectRecord, String> {
        if let Some(mut record) = self.object_placement_template.clone()
            && record.command_id() == self.object_form.command_id
            && record.parameter() == self.object_form.parameter
        {
            record
                .set_coordinate_nibbles(ObjectCoordinateNibbles {
                    first: self.object_form.first_coordinate,
                    second: self.object_form.second_coordinate,
                })
                .map_err(|error| error.to_string())?;
            record
                .set_advances_screen(self.object_form.advances_screen)
                .map_err(|error| error.to_string())?;
            return Ok(record);
        }
        self.object_form.ordinary_record()
    }

    pub(super) fn place_sprite_at_canvas(
        &mut self,
        position: egui::Pos2,
        canvas: egui::Rect,
        cell: f32,
        vertical: bool,
    ) {
        let Some(fields) = sprite_fields_at_canvas_position(
            position,
            canvas,
            cell,
            vertical,
            NativeSpriteRecordFields {
                y_low: self.sprite_form.y_low,
                extra_bits: self.sprite_form.extra_bits,
                screen: self.sprite_form.screen,
                x: self.sprite_form.x,
                sprite_number: self.sprite_form.sprite_number,
            },
        ) else {
            self.error = Some("sprite placement is outside the native 32×512-tile space".into());
            return;
        };
        let record = match crate::native_level_document_form::parse_sprite_token(
            &self.sprite_form.encoded,
        ) {
            Ok(SpriteToken::Record(record)) => record,
            Ok(_) => {
                self.error =
                    Some("canvas placement requires a sprite record, not a control".into());
                return;
            }
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        let mut predicted = controller.level().sprites.clone();
        let selected = match predicted.place_record_at_position(
            record.clone(),
            fields.screen,
            fields.x,
            u16::from(fields.y_low),
            vertical,
            controller.sprite_lengths(),
        ) {
            Ok(selected) => selected,
            Err(error) => {
                self.error = Some(error.to_string());
                return;
            }
        };
        match controller.apply_edits(&[NativeLevelEdit::PlaceSpriteAtPosition {
            record,
            screen: fields.screen,
            x: fields.x,
            y: u16::from(fields.y_low),
        }]) {
            Ok(()) => {
                self.selected_sprite = selected;
                self.selected_sprite_group.clear();
                self.selected_sprite_group.push(selected);
                self.selected_object_group.clear();
                self.selected_layer2_object_group.clear();
                self.sprite_form = SpriteForm::from_token(
                    controller.level().sprites.header,
                    controller.level().sprites.tokens.get(selected),
                );
                self.placement_mode = Some(CanvasPlacementMode::Sprite);
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    pub(super) fn move_object_to_canvas(
        &mut self,
        index: usize,
        position: egui::Pos2,
        canvas: egui::Rect,
        cell: f32,
        vertical: bool,
    ) {
        let has_placement = self.controller.as_ref().is_some_and(|controller| {
            controller
                .level()
                .layer1
                .objects
                .native_placements()
                .into_iter()
                .any(|placement| placement.record_index == index)
        });
        if !has_placement {
            self.error = Some("selected object has no visible native placement".into());
            return;
        }
        let Some((screen, coordinates, perpendicular_high)) =
            object_placement_at_canvas_position(position, canvas, cell, vertical)
        else {
            self.error = Some("object drag ended outside the native 16×512-tile space".into());
            return;
        };
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        let mut predicted = controller.level().layer1.objects.clone();
        let new_index = match predicted.relocate_ordinary_object_position(
            index,
            screen,
            coordinates,
            perpendicular_high,
        ) {
            Ok(index) => index,
            Err(error) => {
                self.error = Some(error.to_string());
                return;
            }
        };
        match controller.apply_edits(&[NativeLevelEdit::Objects(vec![
            ObjectEdit::RelocateOrdinaryPosition {
                index,
                screen,
                coordinates,
                perpendicular_high,
            },
        ])]) {
            Ok(()) => {
                self.selected_object = new_index;
                self.selected_object_group.clear();
                self.selected_object_group.push(new_index);
                self.reload_object_form();
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    pub(super) fn resize_object_to_canvas(
        &mut self,
        index: usize,
        position: egui::Pos2,
        canvas: egui::Rect,
        cell: f32,
        vertical: bool,
    ) {
        let result = self.controller.as_ref().and_then(|controller| {
            let record = controller.level().layer1.objects.records.get(index)?;
            let placement = controller
                .level()
                .layer1
                .objects
                .native_placements()
                .into_iter()
                .find(|placement| placement.record_index == index)?;
            let model = self.active_object_resize_model(record, None)?;
            Some(resized_standard_object_record_at_canvas_position(
                record, placement, model, position, canvas, cell, vertical,
            ))
        });
        let Some(result) = result else {
            self.error = Some("selected object has no authenticated resize handle".into());
            return;
        };
        let record = match result {
            Ok(record) => record,
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        match controller.apply_edits(&[NativeLevelEdit::Objects(vec![ObjectEdit::Replace {
            index,
            record,
        }])]) {
            Ok(()) => {
                self.selected_object = index;
                self.reload_object_form();
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    pub(super) fn move_layer2_object_to_canvas(
        &mut self,
        index: usize,
        position: egui::Pos2,
        canvas: egui::Rect,
        cell: f32,
        vertical: bool,
    ) {
        let Some((screen, coordinates, perpendicular_high)) =
            object_placement_at_canvas_position(position, canvas, cell, vertical)
        else {
            self.error =
                Some("Layer 2 object drag ended outside the native 16×512-tile space".into());
            return;
        };
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        let Some(lm_level::NativeLayer2Data::Objects(layer2)) = controller.layer2() else {
            self.error = Some("the current level does not use object-backed Layer 2".into());
            return;
        };
        if !layer2
            .objects
            .native_placements()
            .iter()
            .any(|placement| placement.record_index == index)
        {
            self.error = Some("selected Layer 2 object has no visible native placement".into());
            return;
        }
        let mut predicted = layer2.objects.clone();
        let new_index = match predicted.relocate_ordinary_object_position(
            index,
            screen,
            coordinates,
            perpendicular_high,
        ) {
            Ok(index) => index,
            Err(error) => {
                self.error = Some(error.to_string());
                return;
            }
        };
        match controller.apply_layer2_object_edits(&[ObjectEdit::RelocateOrdinaryPosition {
            index,
            screen,
            coordinates,
            perpendicular_high,
        }]) {
            Ok(()) => {
                self.selected_layer2_object = new_index;
                self.selected_layer2_object_group.clear();
                self.selected_layer2_object_group.push(new_index);
                if let Some(lm_level::NativeLayer2Data::Objects(layer2)) = controller.layer2() {
                    let record = &layer2.objects.records[new_index];
                    self.layer2_object_form = ObjectForm::from_record(record);
                    self.layer2_object_placement_template = Some(record.clone());
                }
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    pub(super) fn resize_layer2_object_to_canvas(
        &mut self,
        index: usize,
        position: egui::Pos2,
        canvas: egui::Rect,
        cell: f32,
        vertical: bool,
    ) {
        let result = self.controller.as_ref().and_then(|controller| {
            let lm_level::NativeLayer2Data::Objects(layer2) = controller.layer2()? else {
                return None;
            };
            let record = layer2.objects.records.get(index)?;
            let placement = layer2
                .objects
                .native_placements()
                .into_iter()
                .find(|placement| placement.record_index == index)?;
            let model = self.active_object_resize_model(record, None)?;
            Some(resized_standard_object_record_at_canvas_position(
                record, placement, model, position, canvas, cell, vertical,
            ))
        });
        let Some(result) = result else {
            self.error = Some("selected Layer 2 object has no authenticated resize handle".into());
            return;
        };
        let record = match result {
            Ok(record) => record,
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        match controller.apply_layer2_object_edits(&[ObjectEdit::Replace { index, record }]) {
            Ok(()) => {
                self.selected_layer2_object = index;
                if let Some(lm_level::NativeLayer2Data::Objects(layer2)) = controller.layer2() {
                    let record = &layer2.objects.records[index];
                    self.layer2_object_form = ObjectForm::from_record(record);
                    self.layer2_object_placement_template = Some(record.clone());
                }
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    pub(super) fn move_sprite_to_canvas(
        &mut self,
        index: usize,
        position: egui::Pos2,
        canvas: egui::Rect,
        cell: f32,
        vertical: bool,
    ) {
        let Some(fields) = sprite_fields_at_canvas_position(
            position,
            canvas,
            cell,
            vertical,
            NativeSpriteRecordFields {
                y_low: self.sprite_form.y_low,
                extra_bits: self.sprite_form.extra_bits,
                screen: self.sprite_form.screen,
                x: self.sprite_form.x,
                sprite_number: self.sprite_form.sprite_number,
            },
        ) else {
            self.error = Some("sprite drag ended outside the native 32×512 tile space".into());
            return;
        };
        self.selected_sprite = index;
        self.sprite_form.y_low = fields.y_low;
        self.sprite_form.screen = fields.screen;
        self.sprite_form.x = fields.x;
        self.apply_dragged_sprite_fields(index);
    }

    pub(super) fn apply_dragged_sprite_fields(&mut self, index: usize) {
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        let screen = self.sprite_form.screen;
        let x = self.sprite_form.x;
        let y = u16::from(self.sprite_form.y_low);
        let vertical =
            lm_profile::smw_us_v1_level_mode(controller.level().layer1.header.level_mode())
                .vertical;
        let mut predicted = controller.level().sprites.clone();
        let selected = match predicted.relocate_record_position(
            index,
            screen,
            x,
            y,
            vertical,
            controller.sprite_lengths(),
        ) {
            Ok(selected) => selected,
            Err(error) => {
                self.error = Some(error.to_string());
                return;
            }
        };
        match controller.apply_edits(&[NativeLevelEdit::RelocateSpritePosition {
            selected: index,
            screen,
            x,
            y,
        }]) {
            Ok(()) => {
                self.selected_sprite = selected;
                self.selected_sprite_group.clear();
                self.selected_sprite_group.push(selected);
                self.sprite_form = SpriteForm::from_token(
                    controller.level().sprites.header,
                    controller.level().sprites.tokens.get(selected),
                );
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_object_artwork(
        &self,
        painter: &egui::Painter,
        target: egui::Rect,
        cell_size: f32,
        major_tiles: u16,
        minor_tiles: u16,
        vertical: bool,
        records: &[ObjectRecord],
        placements: &[lm_level::NativeObjectPlacement],
        custom_objects: Option<&lm_level::OscResolvedTable>,
        custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
        texture: Option<&egui::TextureHandle>,
        texture_variants: Option<&[egui::TextureHandle]>,
        block_contents_texture: Option<&egui::TextureHandle>,
        surface_outline: bool,
        line_guide_outline: bool,
    ) -> HashMap<usize, egui::Rect> {
        let Some(texture) = texture else {
            return HashMap::new();
        };
        draw_ordered_object_tiles(
            painter,
            OrderedObjectDraw {
                texture,
                target,
                cell_size,
                major_tiles,
                minor_tiles,
                vertical,
                records,
                placements,
                handler_map: self.active_standard_object_handler_map(),
                metadata: custom_objects,
                variant: self.active_object_family_index(),
                object_tileset: self.controller.as_ref().map_or(0, |controller| {
                    controller.level().layer1.header.object_tileset()
                }),
                level_mode: self.controller.as_ref().map_or(0, |controller| {
                    controller.level().layer1.header.level_mode()
                }),
                custom_map16,
                foreground_texture: self.foreground_texture.as_ref(),
                texture_variants,
                block_contents_texture,
                outline_texture: self.outline_texture.as_ref(),
                surface_outline,
                line_guide_outline,
                switch_view_state: self.switch_view_state,
                conditional_view_state: self.conditional_view_state,
                blue_pow_active: self.blue_pow_active,
            },
        )
    }

    pub(super) fn active_standard_object_handler_map(&self) -> Option<&[u8; 64]> {
        let family_index = self.active_object_family_index();
        self.standard_object_map
            .as_ref()?
            .family(usize::from(family_index))
    }

    pub(super) fn active_object_resize_model(
        &self,
        record: &ObjectRecord,
        custom_objects: Option<&lm_level::OscResolvedTable>,
    ) -> Option<lm_render::StandardObjectResizeModel> {
        if custom_objects.is_some_and(|metadata| {
            metadata
                .default_display(
                    record.command_id(),
                    record.parameter(),
                    self.active_object_family_index(),
                )
                .is_some()
        }) {
            return None;
        }
        let handler_map = self.active_standard_object_handler_map()?;
        let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
        lm_render::install_lunar_magic_shared_extended_objects(&mut definitions).ok()?;
        lm_render::install_lunar_magic_shared_standard_objects(&mut definitions).ok()?;
        definitions.mapped_resize_model(record, handler_map)
    }

    pub(super) fn active_object_resize_models(
        &self,
        records: &[ObjectRecord],
        custom_objects: Option<&lm_level::OscResolvedTable>,
    ) -> HashMap<usize, lm_render::StandardObjectResizeModel> {
        let Some(handler_map) = self.active_standard_object_handler_map() else {
            return HashMap::new();
        };
        let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
        if lm_render::install_lunar_magic_shared_extended_objects(&mut definitions).is_err()
            || lm_render::install_lunar_magic_shared_standard_objects(&mut definitions).is_err()
        {
            return HashMap::new();
        }
        let variant = self.active_object_family_index();
        records
            .iter()
            .enumerate()
            .filter_map(|(index, record)| {
                if custom_objects.is_some_and(|metadata| {
                    metadata
                        .default_display(record.command_id(), record.parameter(), variant)
                        .is_some()
                }) {
                    return None;
                }
                let model = definitions.mapped_resize_model(record, handler_map)?;
                (model != lm_render::StandardObjectResizeModel::Fixed).then_some((index, model))
            })
            .collect()
    }

    pub(super) fn active_object_family_index(&self) -> u8 {
        let tileset = self.controller.as_ref().map_or(0, |controller| {
            controller.level().layer1.header.object_tileset()
        });
        match lm_profile::smw_us_v1_object_family(tileset) {
            lm_profile::VanillaObjectFamily::Normal => 0,
            lm_profile::VanillaObjectFamily::Castle => 1,
            lm_profile::VanillaObjectFamily::Rope => 2,
            lm_profile::VanillaObjectFamily::Underground => 3,
            lm_profile::VanillaObjectFamily::GhostHouse => 4,
        }
    }

    pub(super) fn canvas_model(&self) -> CanvasModel {
        self.controller
            .as_ref()
            .map(|controller| {
                let vertical =
                    lm_profile::smw_us_v1_level_mode(controller.level().layer1.header.level_mode())
                        .vertical;
                let layer2_objects = match controller.layer2() {
                    Some(lm_level::NativeLayer2Data::Objects(objects)) => Some(objects),
                    Some(lm_level::NativeLayer2Data::Tilemap(_)) | None => None,
                };
                let layer2_tilemap = match controller.layer2() {
                    Some(lm_level::NativeLayer2Data::Tilemap(bytes)) => bytes
                        .chunks_exact(2)
                        .map(|word| u16::from_le_bytes([word[0], word[1]]))
                        .collect(),
                    Some(lm_level::NativeLayer2Data::Objects(_)) | None => Vec::new(),
                };
                CanvasModel {
                    layer1_records: controller.level().layer1.objects.records.clone(),
                    layer1_placements: visual_level_object_placements(
                        &controller.level().layer1.objects,
                        vertical,
                    ),
                    layer2_records: layer2_objects
                        .map_or_else(Vec::new, |layer2| layer2.objects.records.clone()),
                    layer2_placements: layer2_objects.map_or_else(Vec::new, |layer2| {
                        layer2.objects.native_placements_for_orientation(vertical)
                    }),
                    layer2_tilemap,
                    sprite_placements: controller.level().sprites.native_placements(),
                }
            })
            .unwrap_or_default()
    }
}
