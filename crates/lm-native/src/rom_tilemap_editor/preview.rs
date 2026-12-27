use super::form::TileForm;
use super::workspace::{TilemapKind, TilemapWorkspace};
use eframe::egui;
use lm_graphics::{Bgr555, IndexedTile};
use lm_project::Project;

pub(super) struct TilemapPreviewAssets {
    pub(super) tiles: Vec<IndexedTile>,
    pub(super) palette: [Bgr555; 32],
    pub(super) has_rom_graphics: bool,
}

impl TilemapPreviewAssets {
    pub(super) fn load(kind: TilemapKind, project: &Project) -> Self {
        let blank = IndexedTile::new([0; IndexedTile::PIXEL_COUNT]);
        let mut tiles = vec![blank.clone(); 512];
        let mut has_rom_graphics = false;

        let mapper = lm_rom::detect_identity(&project.rom)
            .map(|id| id.mapper)
            .unwrap_or(lm_rom::Mapper::LoRom);
        let mut graphics_layout = lm_profile::smw_us_v1_vanilla_graphics_layout();
        graphics_layout.mapper = mapper;
        if let Ok(mode) = lm_profile::detect_smw_us_v1_graphics_compression_mode(&project.rom) {
            graphics_layout.compression = match mode {
                lm_profile::SmwUsV1GraphicsCompressionMode::Lz3 => {
                    lm_project::GraphicsCompression::Lz3
                }
                _ => lm_project::GraphicsCompression::Lz2,
            };
        }

        // Ghidra LoadTitleScreenLayer3Graphics ($004C0940) / LoadCreditsLayer3Graphics ($004C15C0):
        // Default 2bpp Layer 3 slots 0..3 map to GFX28, GFX29, GFX2A, GFX2B (DAT_005E76FC reverse).
        // When Level $C7's installed expanded header has bit 14 ($4000) set, fields[15 - slot]
        // override LG1..LG4. Only read expanded settings when the runtime table is actually
        // installed (not uninitialized 0xFF bytes in a freshly expanded ROM).
        let default_slots: [u16; 4] = [0x28, 0x29, 0x2a, 0x2b];
        let mut slots = default_slots;
        if kind == TilemapKind::Title
            && let Ok(Some(settings_layout)) =
                lm_profile::smw_us_v1_installed_expanded_settings_layout(project)
            && let Ok(record) = project.load_expanded_level_settings(0x00c7, settings_layout)
        {
            let header = lm_level::ExpandedLevelHeader::from(&record);
            if header.fields[0] & 0x4000 != 0 {
                for (slot, dest) in slots.iter_mut().enumerate() {
                    let file = header.fields[15 - slot] & 0x0fff;
                    if file != 0x7f {
                        *dest = file;
                    }
                }
            }
        }

        for (slot, file) in slots.into_iter().enumerate() {
            let bytes = load_layer3_graphics_bytes(project, graphics_layout, mapper, file)
                .or_else(|| {
                    (file != default_slots[slot])
                        .then(|| {
                            load_layer3_graphics_bytes(
                                project,
                                graphics_layout,
                                mapper,
                                default_slots[slot],
                            )
                        })
                        .flatten()
                });
            if let Some(bytes) = bytes
                && let Some(slice) = bytes.get(..0x0800)
                && let Ok(mut decoded) = lm_graphics::decode_planar_tiles(slice, 2)
            {
                decoded.truncate(128);
                decoded.resize(128, blank.clone());
                tiles[slot * 128..(slot + 1) * 128].clone_from_slice(&decoded);
                has_rom_graphics = true;
            }
        }

        // Ghidra LoadCreditsLayer3Graphics ($004C15C0):
        // Overlays GFX2F (up to 0x1400 bytes = 320 2bpp tiles) at byte offset 0x0C00 (tile $0C0).
        if kind == TilemapKind::Credits
            && let Some(bytes) = load_layer3_graphics_bytes(project, graphics_layout, mapper, 0x2f)
            && !bytes.is_empty()
        {
            let capped = bytes.len().min(0x1400) & !0x0f;
            if capped > 0
                && let Ok(decoded) = lm_graphics::decode_planar_tiles(&bytes[..capped], 2)
            {
                for (offset, tile) in decoded.into_iter().enumerate() {
                    let target = 0xc0 + offset;
                    if target < tiles.len() {
                        tiles[target] = tile;
                    }
                }
                has_rom_graphics = true;
            }
        }

        let palette = load_layer3_palette(project);
        Self {
            tiles,
            palette,
            has_rom_graphics,
        }
    }
}

fn load_layer3_graphics_bytes(
    project: &Project,
    graphics_layout: lm_project::GraphicsRomLayout,
    mapper: lm_rom::Mapper,
    file: u16,
) -> Option<Vec<u8>> {
    if file == 0x7f {
        return None;
    }
    let slot = usize::from(file);
    if slot < graphics_layout.pointers.entries {
        return project
            .load_decompressed_graphics_file(slot, graphics_layout)
            .ok();
    }
    if !(0x80..=0xfff).contains(&file) {
        return None;
    }
    let route = lm_profile::smw_us_v1_exgraphics_pointer_in_rom(&project.rom, file, mapper).ok()?;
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

fn load_layer3_palette(project: &Project) -> [Bgr555; 32] {
    let header = project
        .load_level_slot(
            0x00c7,
            lm_profile::smw_us_v1_vanilla_level_layout(),
            &lm_level::SpriteLengthTable::standard(),
        )
        .map(|level| level.layer1.header)
        .unwrap_or_default();
    if let Ok(composed) = lm_profile::compose_smw_us_v1_level_palette(project, 0x00c7, header, 0)
        && composed.palette.colors.len() >= 32
    {
        return std::array::from_fn(|index| composed.palette.colors[index]);
    }
    // Clean deterministic fallback 2bpp 8x4 palette for synthetic ROMs without shared palette data.
    std::array::from_fn(|index| match index & 3 {
        0 => Bgr555(0x0000),
        1 => Bgr555(0x294a),
        2 => Bgr555(0x56b5),
        _ => Bgr555(0x7fff),
    })
}

pub(super) struct TilemapPreviewState {
    pub(super) assets: Option<TilemapPreviewAssets>,
    pub(super) canvas_texture: Option<egui::TextureHandle>,
    pub(super) picker_texture: Option<egui::TextureHandle>,
    pub(super) canvas_key: Option<(usize, u64)>,
    pub(super) picker_palette: Option<u8>,
    pub(super) content_version: u64,
    pub(super) zoom: u8,
    pub(super) show_grid: bool,
    pub(super) paint_mode: bool,
    pub(super) show_picker: bool,
}

impl Default for TilemapPreviewState {
    fn default() -> Self {
        Self {
            assets: None,
            canvas_texture: None,
            picker_texture: None,
            canvas_key: None,
            picker_palette: None,
            content_version: 0,
            zoom: 2,
            show_grid: false,
            paint_mode: false,
            show_picker: false,
        }
    }
}

impl TilemapPreviewState {
    pub(super) fn clear(&mut self) {
        self.assets = None;
        self.canvas_texture = None;
        self.picker_texture = None;
        self.canvas_key = None;
        self.picker_palette = None;
        self.content_version = 0;
    }

    pub(super) fn bump(&mut self) {
        self.content_version = self.content_version.wrapping_add(1);
    }
}

pub(super) fn render_tilemap_image(
    workspace: &TilemapWorkspace,
    plane: usize,
    assets: &TilemapPreviewAssets,
) -> egui::ColorImage {
    let kind = workspace.kind();
    let cols = kind.columns();
    let rows = kind.rows();
    let width = cols * 8;
    let height = rows * 8;
    let mut pixels = vec![egui::Color32::from_rgb(16, 20, 32); width * height];
    for row in 0..rows {
        for col in 0..cols {
            let word = workspace.word((plane, row, col)).unwrap_or(0x38fc);
            let tile_idx = usize::from(word & 0x03ff);
            let pal = usize::from((word >> 10) & 7);
            let x_flip = word & 0x4000 != 0;
            let y_flip = word & 0x8000 != 0;
            let Some(tile) = assets.tiles.get(tile_idx) else {
                continue;
            };
            for py in 0..8 {
                let sy = if y_flip { 7 - py } else { py };
                for px in 0..8 {
                    let sx = if x_flip { 7 - px } else { px };
                    let color_idx = usize::from(tile.pixels()[sy * 8 + sx] & 3);
                    if color_idx == 0 {
                        continue;
                    }
                    let rgb = assets.palette[pal * 4 + color_idx].to_rgb8();
                    pixels[(row * 8 + py) * width + col * 8 + px] =
                        egui::Color32::from_rgb(rgb.red, rgb.green, rgb.blue);
                }
            }
        }
    }
    egui::ColorImage {
        size: [width, height],
        pixels,
    }
}

pub(super) fn render_tile_picker_image(
    assets: &TilemapPreviewAssets,
    palette_row: u8,
) -> egui::ColorImage {
    const COLS: usize = 16;
    const ROWS: usize = 32;
    let width = COLS * 8;
    let height = ROWS * 8;
    let pal = usize::from(palette_row & 7);
    let mut pixels = vec![egui::Color32::from_rgb(16, 20, 32); width * height];
    for index in 0..(COLS * ROWS).min(assets.tiles.len()) {
        let tile = &assets.tiles[index];
        let tile_x = index % COLS;
        let tile_y = index / COLS;
        for py in 0..8 {
            for px in 0..8 {
                let color_idx = usize::from(tile.pixels()[py * 8 + px] & 3);
                if color_idx == 0 {
                    continue;
                }
                let rgb = assets.palette[pal * 4 + color_idx].to_rgb8();
                pixels[(tile_y * 8 + py) * width + tile_x * 8 + px] =
                    egui::Color32::from_rgb(rgb.red, rgb.green, rgb.blue);
            }
        }
    }
    egui::ColorImage {
        size: [width, height],
        pixels,
    }
}

pub(super) fn show_interactive_tilemap_editor(
    ui: &mut egui::Ui,
    workspace: &mut TilemapWorkspace,
    form: &mut TileForm,
    preview: &mut TilemapPreviewState,
    stale: bool,
) {
    let Some(has_rom_graphics) = preview.assets.as_ref().map(|a| a.has_rom_graphics) else {
        return;
    };
    let kind = workspace.kind();
    let plane = form.plane.min(kind.planes().saturating_sub(1));

    // Toolbar: zoom, grid, paint mode, picker toggle.
    ui.horizontal_wrapped(|ui| {
        ui.small("Zoom:");
        for z in [1_u8, 2, 3] {
            ui.selectable_value(&mut preview.zoom, z, format!("{z}x"));
        }
        ui.checkbox(&mut preview.show_grid, "8×8 grid");
        ui.add_enabled(
            !stale,
            egui::Checkbox::new(&mut preview.paint_mode, "Paint on drag"),
        );
        ui.checkbox(&mut preview.show_picker, "8×8 tile picker");
        if !has_rom_graphics {
            ui.small("(fallback blank 2bpp tiles)");
        }
    });

    // Decode current form word into structured SNES 2bpp Layer 3 attributes.
    let mut word = u16::from_str_radix(form.value.trim(), 16).unwrap_or(0x38fc);
    let mut tile_id = word & 0x03ff;
    let mut pal = ((word >> 10) & 7) as u8;
    let mut priority = word & 0x2000 != 0;
    let mut x_flip = word & 0x4000 != 0;
    let mut y_flip = word & 0x8000 != 0;
    let mut attr_changed = false;

    ui.horizontal_wrapped(|ui| {
        ui.small("Tile:");
        attr_changed |= ui
            .add(
                egui::DragValue::new(&mut tile_id)
                    .range(0..=0x3ff)
                    .hexadecimal(3, false, true),
            )
            .changed();
        ui.small("Pal:");
        attr_changed |= ui
            .add(egui::DragValue::new(&mut pal).range(0..=7))
            .changed();
        attr_changed |= ui.checkbox(&mut priority, "Pri").changed();
        attr_changed |= ui.checkbox(&mut x_flip, "X").changed();
        attr_changed |= ui.checkbox(&mut y_flip, "Y").changed();
    });
    if attr_changed {
        word = (tile_id & 0x03ff)
            | (u16::from(pal & 7) << 10)
            | if priority { 0x2000 } else { 0 }
            | if x_flip { 0x4000 } else { 0 }
            | if y_flip { 0x8000 } else { 0 };
        form.value = format!("{word:04X}");
    }

    // Refresh canvas texture when plane or tilemap version changes.
    let desired_key = (plane, preview.content_version);
    if (preview.canvas_key != Some(desired_key) || preview.canvas_texture.is_none())
        && let Some(assets) = preview.assets.as_ref()
    {
        let image = render_tilemap_image(workspace, plane, assets);
        preview.canvas_texture = Some(ui.ctx().load_texture(
            format!("rom-tilemap-canvas-{kind:?}"),
            image,
            egui::TextureOptions::NEAREST,
        ));
        preview.canvas_key = Some(desired_key);
    }

    let selected_cell = form.selection(kind).ok().filter(|(p, _, _)| *p == plane);
    let scale = f32::from(preview.zoom.max(1));
    let cols = kind.columns();
    let rows = kind.rows();
    let canvas_size = egui::vec2(cols as f32 * 8.0 * scale, rows as f32 * 8.0 * scale);
    let max_h = if kind == TilemapKind::Credits {
        360.0
    } else {
        (canvas_size.y + 8.0).min(480.0)
    };

    egui::ScrollArea::both()
        .id_salt(format!("rom-tilemap-scroll-{kind:?}"))
        .max_height(max_h)
        .show(ui, |ui| {
            let (rect, response) =
                ui.allocate_exact_size(canvas_size, egui::Sense::click_and_drag());
            let painter = ui.painter_at(rect);
            if let Some(tex) = preview.canvas_texture.as_ref() {
                painter.image(
                    tex.id(),
                    rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
            let cell_px = 8.0 * scale;
            if preview.show_grid {
                let stroke = egui::Stroke::new(
                    1.0,
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 48),
                );
                for c in 1..cols {
                    let x = rect.left() + c as f32 * cell_px;
                    painter.line_segment(
                        [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                        stroke,
                    );
                }
                for r in 1..rows {
                    let y = rect.top() + r as f32 * cell_px;
                    painter.line_segment(
                        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                        stroke,
                    );
                }
            }
            if let Some((_, sel_r, sel_c)) = selected_cell {
                let sel_rect = egui::Rect::from_min_size(
                    egui::pos2(
                        rect.left() + sel_c as f32 * cell_px,
                        rect.top() + sel_r as f32 * cell_px,
                    ),
                    egui::vec2(cell_px, cell_px),
                );
                painter.rect_stroke(
                    sel_rect,
                    0.0,
                    egui::Stroke::new(2.0, egui::Color32::YELLOW),
                    egui::StrokeKind::Inside,
                );
            }

            let pointer_cell = response.interact_pointer_pos().and_then(|pos| {
                if !rect.contains(pos) {
                    return None;
                }
                let col = ((pos.x - rect.left()) / cell_px).floor() as usize;
                let row = ((pos.y - rect.top()) / cell_px).floor() as usize;
                (col < cols && row < rows).then_some((row, col))
            });

            if let Some((row, col)) = pointer_cell {
                if response.secondary_clicked() {
                    // Right-click samples tile word + selects cell.
                    form.row = format!("{row:02X}");
                    form.column = format!("{col:02X}");
                    let _ = form.load(workspace);
                } else if !stale
                    && preview.paint_mode
                    && (response.clicked() || response.dragged_by(egui::PointerButton::Primary))
                {
                    form.row = format!("{row:02X}");
                    form.column = format!("{col:02X}");
                    let _ = form.load(workspace);
                    form.value = format!("{word:04X}");
                    if workspace.set_word((plane, row, col), word).is_ok() {
                        preview.bump();
                    }
                } else if response.clicked() {
                    form.row = format!("{row:02X}");
                    form.column = format!("{col:02X}");
                    let _ = form.load(workspace);
                }
            }
        });

    if preview.show_picker {
        ui.separator();
        if (preview.picker_palette != Some(pal) || preview.picker_texture.is_none())
            && let Some(assets) = preview.assets.as_ref()
        {
            let picker_img = render_tile_picker_image(assets, pal);
            preview.picker_texture = Some(ui.ctx().load_texture(
                format!("rom-tilemap-picker-{kind:?}"),
                picker_img,
                egui::TextureOptions::NEAREST,
            ));
            preview.picker_palette = Some(pal);
        }
        let picker_scale = 2.0_f32;
        let picker_size = egui::vec2(128.0 * picker_scale, 256.0 * picker_scale);
        egui::ScrollArea::vertical()
            .id_salt(format!("rom-tilemap-picker-scroll-{kind:?}"))
            .max_height(220.0)
            .show(ui, |ui| {
                let (rect, response) = ui.allocate_exact_size(picker_size, egui::Sense::click());
                let painter = ui.painter_at(rect);
                if let Some(tex) = preview.picker_texture.as_ref() {
                    painter.image(
                        tex.id(),
                        rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                }
                let cell = 8.0 * picker_scale;
                let cur_tile = usize::from(tile_id & 0x1ff);
                let tx = cur_tile % 16;
                let ty = cur_tile / 16;
                painter.rect_stroke(
                    egui::Rect::from_min_size(
                        egui::pos2(
                            rect.left() + tx as f32 * cell,
                            rect.top() + ty as f32 * cell,
                        ),
                        egui::vec2(cell, cell),
                    ),
                    0.0,
                    egui::Stroke::new(2.0, egui::Color32::YELLOW),
                    egui::StrokeKind::Inside,
                );
                if response.clicked()
                    && let Some(pos) = response.interact_pointer_pos()
                    && rect.contains(pos)
                {
                    let c = ((pos.x - rect.left()) / cell).floor() as usize;
                    let r = ((pos.y - rect.top()) / cell).floor() as usize;
                    if c < 16 && r < 32 {
                        let picked = (r * 16 + c) as u16;
                        let updated = (word & !0x03ff) | picked;
                        form.value = format!("{updated:04X}");
                    }
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilemap_preview_renders_title_and_credits_dimensions_cleanly() {
        let title_ws = TilemapWorkspace::blank_for_test(TilemapKind::Title);
        let credits_ws = TilemapWorkspace::blank_for_test(TilemapKind::Credits);
        let mut tiles = vec![IndexedTile::new([0; IndexedTile::PIXEL_COUNT]); 512];
        tiles[1] = IndexedTile::new([3; IndexedTile::PIXEL_COUNT]);
        let assets = TilemapPreviewAssets {
            tiles,
            palette: std::array::from_fn(|i| Bgr555((i as u16) * 0x0421)),
            has_rom_graphics: true,
        };
        let title_img = render_tilemap_image(&title_ws, 0, &assets);
        assert_eq!(
            title_img.size,
            [
                TilemapKind::Title.columns() * 8,
                TilemapKind::Title.rows() * 8
            ]
        );
        let credits_img = render_tilemap_image(&credits_ws, 0, &assets);
        assert_eq!(
            credits_img.size,
            [
                TilemapKind::Credits.columns() * 8,
                TilemapKind::Credits.rows() * 8
            ]
        );
        let picker_img = render_tile_picker_image(&assets, 0);
        assert_eq!(picker_img.size, [128, 256]);
    }
}
