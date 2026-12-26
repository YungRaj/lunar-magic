use super::*;

impl RomOverworldEditor {
    pub(super) fn composed_world_canvas(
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
                    MapPaintTool::Layer2EventTile if !stale => {
                        if let Some(dest_offset) =
                            lm_profile::layer2_canvas_to_dest_offset(raw_storage.0, raw_storage.1)
                        {
                            if primary_started {
                                let hit = self.main_layer2_workspace.as_ref().and_then(|w| {
                                    hit_test_l2_event_placement(
                                        w,
                                        self.l2_event_active_event,
                                        raw_storage,
                                    )
                                });
                                if let Some(idx) = hit {
                                    self.l2_event_selected_placement = Some(idx);
                                    self.l2_event_dragging_placement = Some((idx, false, false));
                                }
                            } else if secondary_started {
                                let hit = self.main_layer2_workspace.as_ref().and_then(|w| {
                                    hit_test_l2_event_placement(
                                        w,
                                        self.l2_event_active_event,
                                        raw_storage,
                                    )
                                });
                                if let Some(idx) = hit {
                                    self.l2_event_selected_placement = Some(idx);
                                    self.l2_event_dragging_placement = Some((idx, true, false));
                                }
                            } else if primary_dragged
                                && let Some((idx, false, undo_captured)) =
                                    self.l2_event_dragging_placement
                                && let Some(workspace) = self.main_layer2_workspace.as_mut()
                                && let Some(groups) = workspace.layer2_event_groups.as_ref()
                                && let Some(cur) = groups
                                    .events
                                    .get(self.l2_event_active_event)
                                    .and_then(|v| v.get(idx))
                                && cur.dest_offset != dest_offset
                            {
                                if !undo_captured {
                                    push_main_undo(workspace);
                                    self.l2_event_dragging_placement = Some((idx, false, true));
                                }
                                workspace
                                    .layer2_event_groups
                                    .as_mut()
                                    .expect("checked")
                                    .events[self.l2_event_active_event][idx]
                                    .dest_offset = dest_offset;
                                workspace.layer2_event_groups_revision =
                                    workspace.layer2_event_groups_revision.wrapping_add(1);
                                self.rendered_key = None;
                            } else if secondary_stopped
                                && let Some((idx, true, _)) =
                                    self.l2_event_dragging_placement.take()
                                && let Some(workspace) = self.main_layer2_workspace.as_mut()
                                && let Some(groups) = workspace.layer2_event_groups.as_ref()
                                && let Some(&orig) = groups
                                    .events
                                    .get(self.l2_event_active_event)
                                    .and_then(|v| v.get(idx))
                                && groups.total_placements()
                                    < lm_profile::OVERWORLD_L2_EVENT_MAX_PLACEMENTS
                            {
                                let dup = lm_profile::OverworldLayer2EventPlacement {
                                    source_offset: orig.source_offset,
                                    dest_offset,
                                };
                                push_main_undo(workspace);
                                let list = &mut workspace
                                    .layer2_event_groups
                                    .as_mut()
                                    .expect("checked")
                                    .events[self.l2_event_active_event];
                                list.push(dup);
                                self.l2_event_selected_placement = Some(list.len() - 1);
                                workspace.layer2_event_groups_revision =
                                    workspace.layer2_event_groups_revision.wrapping_add(1);
                                self.rendered_key = None;
                            } else if primary_stopped {
                                self.l2_event_dragging_placement = None;
                            } else if primary_clicked {
                                let hit = self.main_layer2_workspace.as_ref().and_then(|w| {
                                    hit_test_l2_event_placement(
                                        w,
                                        self.l2_event_active_event,
                                        raw_storage,
                                    )
                                });
                                if let Some(idx) = hit {
                                    self.l2_event_selected_placement = Some(idx);
                                } else if let Some(workspace) = self.main_layer2_workspace.as_mut()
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
                                        let list = &mut workspace
                                            .layer2_event_groups
                                            .as_mut()
                                            .expect("checked")
                                            .events[self.l2_event_active_event];
                                        list.push(placement);
                                        self.l2_event_selected_placement = Some(list.len() - 1);
                                        workspace.layer2_event_groups_revision =
                                            workspace.layer2_event_groups_revision.wrapping_add(1);
                                        self.rendered_key = None;
                                    }
                                }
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
                let is_selected = self.l2_event_selected_placement == Some(idx);
                painter.rect_stroke(
                    rect,
                    1.0,
                    if is_selected {
                        egui::Stroke::new(2.5, egui::Color32::WHITE)
                    } else {
                        egui::Stroke::new(1.5, egui::Color32::from_rgb(255, 190, 60))
                    },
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
}
