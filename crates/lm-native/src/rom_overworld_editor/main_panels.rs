use super::*;

impl RomOverworldEditor {
    pub(super) fn main_layer1_map16_definition_editor(&mut self, ui: &mut egui::Ui, stale: bool) {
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

    pub(super) fn main_submap_palette_editor(&mut self, ui: &mut egui::Ui, stale: bool) {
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
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!stale && !self.transfer_busy(), egui::Button::new("Import…"))
                    .on_hover_text("Import .mw3, .tpl, or .pal into the active submap palette (enables custom palettes)")
                    .clicked()
                    && let Some(path) = crate::dialogs::choose_overworld_palette_import_path()
                {
                    match crate::dialogs::read_regular_bounded(
                        &path,
                        4096,
                        "overworld palette file",
                    )
                    .map_err(|e| e.to_string())
                    .and_then(|bytes| decode_overworld_palette_file(&bytes))
                    {
                        Ok(imported) => {
                            if let Some(workspace) = self.main_layer2_workspace.as_mut() {
                                push_main_undo(workspace);
                                if workspace.custom_palettes.is_none() {
                                    workspace.custom_palettes =
                                        Some(seed_custom_overworld_palettes(workspace));
                                }
                                set_active_main_palette(workspace, map, special_world, imported);
                                self.rendered_key = None;
                                self.raw_rendered_key = None;
                                self.map16_rendered_key = None;
                                self.direct_tile_rendered_map = None;
                            }
                        }
                        Err(error) => self.error = Some(error),
                    }
                }
                if ui
                    .add_enabled(!self.transfer_busy(), egui::Button::new("Export…"))
                    .on_hover_text("Export the active 256-color submap palette as .mw3, .tpl, or .pal")
                    .clicked()
                    && let Some(path) =
                        crate::dialogs::choose_overworld_palette_export_path(map, special_world)
                {
                    match encode_overworld_palette_file(&palette, &path).and_then(|bytes| {
                        let target = crate::persistence_worker::PersistenceTarget::save_as(path)?;
                        self.transfer_persistence
                            .start(map as u64, target, bytes)
                    }) {
                        Ok(()) => {}
                        Err(error) => self.error = Some(error),
                    }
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
                if self.palette_interp_anchor == Some(index) {
                    painter.rect_stroke(
                        cell,
                        0.0,
                        egui::Stroke::new(1.5, egui::Color32::LIGHT_BLUE),
                        egui::StrokeKind::Inside,
                    );
                } else if index == self.selected_palette_color {
                    painter.rect_stroke(
                        cell,
                        0.0,
                        egui::Stroke::new(1.5, egui::Color32::WHITE),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            let pointer_swatch = response.interact_pointer_pos().and_then(|pos| {
                let rel = pos - rect.min;
                let col = (rel.x / (swatch + spacing)).floor() as isize;
                let row = (rel.y / (swatch + spacing)).floor() as isize;
                if (0..cols as isize).contains(&col) && (0..rows as isize).contains(&row) {
                    let idx = (row as usize) * cols + (col as usize);
                    (idx < color_count).then_some(idx)
                } else {
                    None
                }
            });
            if response.clicked()
                && let Some(idx) = pointer_swatch
            {
                self.selected_palette_color = idx;
            }
            if !stale
                && response.secondary_clicked()
                && let Some(idx) = pointer_swatch
                && ui.input(|input| input.modifiers.alt)
            {
                let modifiers = ui.input(|input| input.modifiers);
                if let Some(start) = self.palette_interp_anchor.take() {
                    let linear_rgb = ui.input(|input| input.key_down(egui::Key::Z));
                    if let Some(changes) =
                        crate::rom_palette_editor::tools::interpolate_palette_range_with_predicate(
                            &palette.colors,
                            |i| custom_enabled || vanilla_overworld_palette_region(i).is_some(),
                            start,
                            idx,
                            modifiers.shift,
                            linear_rgb,
                        )
                        && let Some(workspace) = self.main_layer2_workspace.as_mut()
                    {
                        push_main_undo(workspace);
                        let mut updated = palette.clone();
                        for change in changes {
                            if let Some(slot_color) = updated.colors.get_mut(change.index) {
                                *slot_color = change.color;
                            }
                        }
                        set_active_main_palette(workspace, map, special_world, updated);
                        self.rendered_key = None;
                        self.raw_rendered_key = None;
                        self.map16_rendered_key = None;
                        self.direct_tile_rendered_map = None;
                    }
                } else {
                    self.palette_interp_anchor = Some(idx);
                }
            }
            if let Some(anchor) = self.palette_interp_anchor {
                ui.horizontal(|ui| {
                    ui.colored_label(
                        egui::Color32::LIGHT_BLUE,
                        format!("Gradient start: #{anchor:02X} · Alt+RMB end (Z=RGB, Shift=col)"),
                    );
                    if ui.small_button("Cancel").clicked() {
                        self.palette_interp_anchor = None;
                    }
                });
            } else {
                ui.small("Tip: Alt+Right-Click two swatches to interpolate gradient (OKLab; Z=RGB, Shift=col)");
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
            let snes_edited = crate::rom_palette_editor::tools::show_snes_5bit_color_controls(
                ui,
                !stale && editable,
                current,
            );
            let next_bgr = snes_edited.unwrap_or_else(|| {
                Bgr555::from_rgb8(Rgb8 {
                    red: srgb[0],
                    green: srgb[1],
                    blue: srgb[2],
                })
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

    pub(super) fn main_image_import_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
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

    pub(super) fn poll_main_image_import(&mut self, context: &egui::Context, revision: u64) {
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

    pub(super) fn main_submap_exgfx_bypass_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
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

    pub(super) fn main_submap_layer3_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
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
                let has_border = self
                    .main_layer2_workspace
                    .as_ref()
                    .and_then(|w| w.assets.layer3_border.as_ref())
                    .is_some_and(|b| b.tilemap.len() >= 32 * 28);
                if has_border {
                    ui.separator();
                    ui.small("Layer 3 border preview tilemap (32×28):");
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::DragValue::new(&mut self.layer3_border_cell_x)
                                .range(0..=31)
                                .prefix("X "),
                        );
                        ui.add(
                            egui::DragValue::new(&mut self.layer3_border_cell_y)
                                .range(0..=27)
                                .prefix("Y "),
                        );
                        let cell_idx = self.layer3_border_cell_y * 32 + self.layer3_border_cell_x;
                        if let Some(word) = self
                            .main_layer2_workspace
                            .as_ref()
                            .and_then(|w| w.assets.layer3_border.as_ref())
                            .and_then(|b| b.tilemap.get(cell_idx))
                            .copied()
                        {
                            let mut tile_num = word & 0x03ff;
                            let mut pal = (word >> 10) & 7;
                            let mut prio = (word & 0x2000) != 0;
                            let mut xflip = (word & 0x4000) != 0;
                            let mut yflip = (word & 0x8000) != 0;
                            let mut changed = false;
                            ui.add_enabled_ui(!stale, |ui| {
                                changed |= ui
                                    .add(
                                        egui::DragValue::new(&mut tile_num)
                                            .range(0..=0x03ff)
                                            .hexadecimal(3, false, true)
                                            .prefix("Tile "),
                                    )
                                    .changed();
                                changed |= ui
                                    .add(egui::DragValue::new(&mut pal).range(0..=7).prefix("Pal "))
                                    .changed();
                                changed |= ui.checkbox(&mut prio, "P").changed();
                                changed |= ui.checkbox(&mut xflip, "X").changed();
                                changed |= ui.checkbox(&mut yflip, "Y").changed();
                            });
                            if changed
                                && let Some(workspace) = self.main_layer2_workspace.as_mut()
                                && let Some(border) = workspace.assets.layer3_border.as_mut()
                            {
                                let next_word = (tile_num & 0x03ff)
                                    | ((pal & 7) << 10)
                                    | (u16::from(prio) << 13)
                                    | (u16::from(xflip) << 14)
                                    | (u16::from(yflip) << 15);
                                border.tilemap[cell_idx] = next_word;
                                self.rendered_key = None;
                            }
                        }
                    });
                }
            });
    }

    pub(super) fn main_special_event_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
        let Some(entry) = self
            .main_layer2_workspace
            .as_ref()
            .and_then(|w| w.special_events.as_ref())
            .map(|t| {
                let idx = self
                    .selected_special_event
                    .min(t.reveals.len().saturating_sub(1));
                (idx, t.reveals[idx], t.directions[idx])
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

    pub(super) fn main_event_reveal_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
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

    pub(super) fn main_sprite_hit_test(
        &self,
        map: usize,
        local_px: (usize, usize),
    ) -> Option<usize> {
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

    pub(super) fn finish_main_sprite_drag(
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

    pub(super) fn delete_main_sprite_selection(&mut self) -> Result<(), String> {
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

    pub(super) fn main_native_sprite_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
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

    pub(super) fn load_main_warp_link(&mut self) {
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

    pub(super) fn apply_main_warp_link(&mut self) -> Result<(), String> {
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

    pub(super) fn add_main_warp_link(&mut self) -> Result<(), String> {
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

    pub(super) fn remove_main_warp_link(&mut self) -> Result<(), String> {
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

    pub(super) fn main_warp_link_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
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

    pub(super) fn main_animation_option_controls(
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

    pub(super) fn main_submap_exanimation_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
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

    pub(super) fn main_overworld_music_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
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

    pub(super) fn main_overworld_gameplay_options_controls(
        &mut self,
        ui: &mut egui::Ui,
        stale: bool,
    ) {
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
                    ui.checkbox(
                        &mut edited.merge_fg12_sp34_vram,
                        "Merge FG1-2 and SP3-4 VRAM (overworld graphics)",
                    );
                    ui.checkbox(
                        &mut edited.save_after_sprite19_intro,
                        "Save after intro message from sprite 19 even if start moved",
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

    pub(super) fn main_layer2_event_tiles_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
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

    pub(super) fn main_silent_events_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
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
                if !is_grouped
                    && !pending_upgrade
                    && ui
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

    pub(super) fn main_player_start_controls(&mut self, ui: &mut egui::Ui, stale: bool) {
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

    pub(super) fn main_subeditor_launcher(&mut self, ui: &mut egui::Ui) {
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
                ("8×8 Graphics", OverworldSubeditor::Graphics),
            ] {
                if ui.small_button(label).clicked() {
                    self.pending_subeditor = Some(target);
                }
            }
        });
    }
}
