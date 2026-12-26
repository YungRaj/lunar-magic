use super::*;

pub(super) fn canvas_entity_shortcut(response: &egui::Response) -> Option<CanvasEntityShortcut> {
    if !response.has_focus() {
        return None;
    }
    response.ctx.input_mut(|input| {
        let modifiers = input.modifiers;
        if modifiers.ctrl && !modifiers.shift && !modifiers.alt && !modifiers.mac_cmd {
            return input
                .consume_key(modifiers, egui::Key::A)
                .then_some(CanvasEntityShortcut::SelectAll);
        }
        if modifiers.any() {
            return None;
        }
        if input.consume_key(modifiers, egui::Key::Insert) {
            Some(CanvasEntityShortcut::Insert)
        } else if input.consume_key(modifiers, egui::Key::Delete)
            || input.consume_key(modifiers, egui::Key::Backspace)
        {
            Some(CanvasEntityShortcut::Remove)
        } else {
            None
        }
    })
}

pub(super) fn canvas_entity_nudge(response: &egui::Response) -> Option<(i32, i32)> {
    if !response.has_focus() {
        return None;
    }
    response.ctx.input_mut(|input| {
        let modifiers = input.modifiers;
        if modifiers.ctrl || modifiers.alt || modifiers.mac_cmd {
            return None;
        }
        for key in [
            egui::Key::ArrowLeft,
            egui::Key::ArrowRight,
            egui::Key::ArrowUp,
            egui::Key::ArrowDown,
        ] {
            if input.consume_key(modifiers, key) {
                return canvas_nudge_delta(key, modifiers.shift);
            }
        }
        None
    })
}

pub(super) fn canvas_nudge_delta(key: egui::Key, full_screen: bool) -> Option<(i32, i32)> {
    let distance = if full_screen { 16 } else { 1 };
    match key {
        egui::Key::ArrowLeft => Some((-distance, 0)),
        egui::Key::ArrowRight => Some((distance, 0)),
        egui::Key::ArrowUp => Some((0, -distance)),
        egui::Key::ArrowDown => Some((0, distance)),
        _ => None,
    }
}

pub(super) fn mode_change_resets_layer2(
    source_mode: u8,
    target_mode: u8,
    layer2_loaded: bool,
) -> bool {
    layer2_loaded
        && lm_level::level_mode_layer2_storage(source_mode)
            != lm_level::level_mode_layer2_storage(target_mode)
}

pub(super) const fn layer2_tilemap_editable(shared_vanilla_background: bool) -> bool {
    !shared_vanilla_background
}

pub(super) const fn sprite_insertion_index(selected: usize, token_count: usize) -> usize {
    if selected < token_count {
        selected + 1
    } else {
        token_count
    }
}

pub(super) fn selected_indexes(group: &[usize], fallback: usize) -> Vec<usize> {
    let mut indexes = if group.is_empty() {
        vec![fallback]
    } else {
        group.to_vec()
    };
    indexes.sort_unstable();
    indexes.dedup();
    indexes
}

pub(super) fn screen_nudge_delta(vertical: bool, x_delta: i32, y_delta: i32) -> (i32, i32) {
    if vertical {
        (y_delta, x_delta)
    } else {
        (x_delta, y_delta)
    }
}

pub(super) fn overlap_z_order_permutation(
    order: &[usize],
    selected: &[usize],
    bounds: &HashMap<usize, egui::Rect>,
    traversal: ZOrderTraversal,
    can_cross: impl Fn(&usize, &usize) -> bool,
) -> Result<Vec<usize>, String> {
    if selected.is_empty() {
        return Err("Z-order adjustment requires a nonempty selection".into());
    }
    let selected_set = selected
        .iter()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    for &identity in &selected_set {
        if !order.contains(&identity) {
            return Err(format!("selected Z-order record {identity} is unavailable"));
        }
        if !bounds.contains_key(&identity) {
            return Err("render the active canvas before changing overlap-aware Z order".into());
        }
    }
    let increase = matches!(traversal, ZOrderTraversal::Forward | ZOrderTraversal::Front);
    let farthest = matches!(traversal, ZOrderTraversal::Front | ZOrderTraversal::Back);
    let selected_iteration = if increase {
        selected.iter().rev().copied().collect::<Vec<_>>()
    } else {
        selected.to_vec()
    };
    let mut reordered = order.to_vec();
    for identity in selected_iteration {
        let Some(position) = reordered.iter().position(|value| *value == identity) else {
            continue;
        };
        let source_bounds = bounds[&identity];
        let candidates = if increase {
            reordered[position + 1..].to_vec()
        } else {
            reordered[..position]
                .iter()
                .rev()
                .copied()
                .collect::<Vec<_>>()
        };
        let mut matches = candidates.into_iter().filter(|candidate| {
            !selected_set.contains(candidate)
                && can_cross(&identity, candidate)
                && bounds.get(candidate).is_some_and(|candidate_bounds| {
                    strict_rect_overlap(source_bounds, *candidate_bounds)
                })
        });
        let target = if farthest {
            matches.last()
        } else {
            matches.next()
        };
        let Some(target) = target else {
            continue;
        };
        reordered.remove(position);
        let target_position = reordered
            .iter()
            .position(|value| *value == target)
            .expect("overlap target remains after removing a selected identity");
        reordered.insert(
            if increase {
                target_position + 1
            } else {
                target_position
            },
            identity,
        );
    }
    Ok(reordered)
}

pub(super) fn strict_rect_overlap(left: egui::Rect, right: egui::Rect) -> bool {
    left.min.x < right.max.x
        && right.min.x < left.max.x
        && left.min.y < right.max.y
        && right.min.y < left.max.y
}

pub(super) fn object_insertion_index(selected: usize, record_count: usize) -> usize {
    selected.saturating_add(1).min(record_count)
}

#[cfg(test)]
pub(super) fn pasted_object_edit(text: &str, index: usize) -> Result<NativeLevelEdit, String> {
    crate::native_clipboard::decode_level_object(text)
        .map(|record| NativeLevelEdit::Objects(vec![ObjectEdit::Insert { index, record }]))
}

pub(super) fn direct_map16_rectangle_from_clipboard(text: &str) -> Result<ObjectRecord, String> {
    let rectangle = crate::native_clipboard::decode_native_map16_rectangle(text)?;
    let source_tile = u16::try_from(rectangle.source_index)
        .map_err(|_| "Map16 rectangle source lies outside the Direct Map16 namespace".to_owned())?;
    let width = u8::try_from(rectangle.width).map_err(|_| {
        "Map16 rectangle width is not representable by a Direct Map16 object".to_owned()
    })?;
    let height = u8::try_from(rectangle.height).map_err(|_| {
        "Map16 rectangle height is not representable by a Direct Map16 object".to_owned()
    })?;
    ObjectRecord::direct_map16_rectangle(source_tile, width, height)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
pub(super) fn pasted_sprite_edit(text: &str, index: usize) -> Result<NativeLevelEdit, String> {
    crate::native_clipboard::decode_level_sprite(text).map(|record| NativeLevelEdit::InsertSprite {
        index,
        token: SpriteToken::Record(record),
    })
}

pub(super) const fn move_before_indexes(
    selected: usize,
    count: usize,
    down: bool,
) -> Option<(usize, usize)> {
    if down {
        if selected.saturating_add(1) < count {
            Some((selected + 2, selected + 1))
        } else {
            None
        }
    } else if selected > 0 && selected < count {
        Some((selected - 1, selected - 1))
    } else {
        None
    }
}

pub(super) fn draw_object_grid(
    painter: &egui::Painter,
    rect: egui::Rect,
    cell: f32,
    major_tiles: u16,
    minor_tiles: u16,
    vertical: bool,
) {
    let (columns, rows) = if vertical {
        (minor_tiles, major_tiles)
    } else {
        (major_tiles, minor_tiles)
    };
    for column in 0..=columns {
        draw_grid_line(painter, rect, cell, column, true);
    }
    for row in 0..=rows {
        draw_grid_line(painter, rect, cell, row, false);
    }
}

pub(super) fn tile_grid_visible(
    editor_overlays: bool,
    visibility: crate::application::LevelViewVisibility,
) -> bool {
    editor_overlays && visibility.tile_grid
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct LevelScreenGridRegion {
    pub(super) x: u16,
    pub(super) y: u16,
    pub(super) width: u16,
    pub(super) height: u16,
    pub(super) label: String,
}

pub(super) fn level_screen_grid_regions(
    major_tiles: u16,
    minor_tiles: u16,
    vertical: bool,
) -> Vec<LevelScreenGridRegion> {
    let screens = major_tiles.div_ceil(16);
    let secondary_regions = minor_tiles.div_ceil(16);
    let mut regions = Vec::with_capacity(usize::from(screens * secondary_regions));
    for screen in 0..screens {
        for secondary in 0..secondary_regions {
            let secondary_start = secondary * 16;
            let secondary_size = (minor_tiles - secondary_start).min(16);
            let (x, y, width, height, side) = if vertical {
                (
                    secondary_start,
                    screen * 16,
                    secondary_size,
                    (major_tiles - screen * 16).min(16),
                    if secondary == 0 { "Left" } else { "Right" },
                )
            } else {
                (
                    screen * 16,
                    secondary_start,
                    (major_tiles - screen * 16).min(16),
                    secondary_size,
                    if secondary == 0 { "Top" } else { "Bottom" },
                )
            };
            regions.push(LevelScreenGridRegion {
                x,
                y,
                width,
                height,
                label: format!("{screen:02X} : {side}"),
            });
        }
    }
    regions
}

pub(super) fn draw_level_screen_grid(
    painter: &egui::Painter,
    canvas: egui::Rect,
    cell: f32,
    major_tiles: u16,
    minor_tiles: u16,
    vertical: bool,
) {
    let outline = egui::Color32::from_rgb(0, 160, 0);
    for region in level_screen_grid_regions(major_tiles, minor_tiles, vertical) {
        let min = canvas.min + egui::vec2(f32::from(region.x) * cell, f32::from(region.y) * cell);
        let size = egui::vec2(
            f32::from(region.width) * cell,
            f32::from(region.height) * cell,
        );
        let rect = egui::Rect::from_min_size(min, size).intersect(canvas);
        painter.rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.5_f32, outline),
            egui::StrokeKind::Inside,
        );
        let label_at = rect.min + egui::vec2(4.0, 4.0);
        painter.text(
            label_at,
            egui::Align2::LEFT_TOP,
            region.label,
            egui::FontId::monospace((cell * 0.75).clamp(8.0, 16.0)),
            egui::Color32::WHITE,
        );
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct LevelScreenExitAnnotation {
    pub(super) x: u16,
    pub(super) y: u16,
    pub(super) width: u16,
    pub(super) height: u16,
    pub(super) label: String,
}

pub(super) fn screen_exit_table(records: &[ObjectRecord]) -> [Option<u16>; 32] {
    let mut exits = [None; 32];
    for exit in records.iter().filter_map(ObjectRecord::screen_exit) {
        exits[usize::from(exit.screen)] = Some(exit.destination_and_flags);
    }
    exits
}

pub(super) fn classify_level_mouse_gesture(
    start: egui::Pos2,
    end: egui::Pos2,
    modifiers: egui::Modifiers,
) -> Option<LevelMouseGestureAction> {
    if modifiers.ctrl {
        return None;
    }
    let horizontal = end.x - start.x;
    let vertical = end.y - start.y;
    if horizontal == 0.0 || horizontal.abs() <= vertical.abs() {
        return None;
    }
    if modifiers.shift && modifiers.alt {
        return Some(if horizontal > 0.0 {
            LevelMouseGestureAction::NextLevel
        } else {
            LevelMouseGestureAction::PreviousLevel
        });
    }
    if modifiers.alt && horizontal > 0.0 {
        return Some(LevelMouseGestureAction::FollowExit);
    }
    Some(if horizontal > 0.0 {
        LevelMouseGestureAction::HistoryForward
    } else {
        LevelMouseGestureAction::HistoryBack
    })
}

pub(super) fn screen_at_canvas_position(
    position: egui::Pos2,
    geometry: LevelCanvasGeometry,
) -> Option<u8> {
    if !geometry.rect.contains(position) || !geometry.cell.is_finite() || geometry.cell <= 0.0 {
        return None;
    }
    let column = ((position.x - geometry.rect.left()) / geometry.cell).floor();
    let row = ((position.y - geometry.rect.top()) / geometry.cell).floor();
    if column < 0.0 || row < 0.0 {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (major, minor) = if geometry.vertical {
        (row as u16, column as u16)
    } else {
        (column as u16, row as u16)
    };
    if major >= geometry.major_tiles || minor >= geometry.minor_tiles {
        return None;
    }
    u8::try_from(major / 16).ok().filter(|screen| *screen < 32)
}

pub(super) fn screen_exit_follow_destination(
    records: &[ObjectRecord],
    secondary_exits: Option<&SecondaryExitTable>,
    screen: u8,
) -> Result<u16, String> {
    let destination_and_flags = screen_exit_table(records)[usize::from(screen)]
        .ok_or_else(|| "No exit on this screen.".to_owned())?;
    // BuildPackedScreenExitArrayFromObjects @ $0043ACD0 adds `$10000` as an out-of-band
    // presence marker. It does not promote compact `$00xx` destinations into bank `$01xx`.
    let destination = (destination_and_flags >> 3) & 0x1e00 | destination_and_flags & 0x01ff;
    if destination_and_flags & 0x0200 == 0 {
        return (destination < 0x200)
            .then_some(destination)
            .ok_or_else(|| format!("Level destination {destination:04X} is out of range."));
    }
    let exit = secondary_exits
        .and_then(|table| table.entries.get(usize::from(destination)))
        .ok_or_else(|| format!("Secondary exit {destination:04X} is unavailable."))?;
    if exit.x_and_overworld_flags & 0x80 != 0 {
        return Err("Destination is for overworld, not level.".into());
    }
    Ok(exit.destination_level)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn mark_invalid_exit_screens(
    cache: &lm_render::NativeLevelMap16Cache,
    layout: lm_render::NativeLevelMap16Layout,
    acts_like: &[u16],
    custom_dsc: Option<&lm_level::DscResolvedTable>,
    level_mode: u8,
    exits: &[Option<u16>; 32],
    secondary_exits: Option<&SecondaryExitTable>,
    screens: &mut BTreeSet<u8>,
) {
    for y in 0..layout.height {
        for x in 0..layout.width {
            let index = lm_render::NativeLevelMap16Cache::cell_index(layout, x, y);
            let Some(&encoded_tile) = cache.cells().get(index) else {
                continue;
            };
            let tile = encoded_tile & 0x7fff;
            let root = resolve_acts_like_root(tile, acts_like);
            let dsc_exit = custom_dsc.is_some_and(|table| {
                table
                    .get(tile)
                    .is_some_and(|entry| entry.native_flags & 8 != 0)
                    || table
                        .get(root)
                        .is_some_and(|entry| entry.native_flags & 8 != 0)
            });
            if !lm_level::lunar_magic_block_exit_marker(root, level_mode) && !dsc_exit {
                continue;
            }
            let screen = if layout.vertical { y / 16 } else { x / 16 };
            let Ok(screen) = u8::try_from(screen) else {
                continue;
            };
            let Some(destination_and_flags) = exits.get(usize::from(screen)).copied().flatten()
            else {
                continue;
            };
            let mut destination =
                (destination_and_flags >> 3) & 0x1e00 | destination_and_flags & 0x01ff;
            if destination_and_flags & 0x0200 != 0 {
                let Some(exit) =
                    secondary_exits.and_then(|table| table.entries.get(usize::from(destination)))
                else {
                    destination = 0;
                    if matches!(destination, 0 | 0x100) {
                        screens.insert(screen);
                    }
                    continue;
                };
                if exit.x_and_overworld_flags & 0x80 != 0 {
                    continue;
                }
                destination = exit.destination_level;
            }
            if matches!(destination, 0 | 0x100) {
                screens.insert(screen);
            }
        }
    }
}

pub(super) fn resolve_acts_like_root(tile: u16, acts_like: &[u16]) -> u16 {
    let mut current = tile & 0x7fff;
    for _ in 0..acts_like.len().min(0x8000) {
        let Some(&next) = acts_like.get(usize::from(current)) else {
            return current;
        };
        let next = next & 0x7fff;
        if next <= 0x1ff || next == current {
            return next;
        }
        current = next;
    }
    current
}

pub(super) fn level_screen_exit_annotations(
    major_tiles: u16,
    minor_tiles: u16,
    vertical: bool,
    records: &[ObjectRecord],
    secondary_exits: Option<&SecondaryExitTable>,
) -> Vec<LevelScreenExitAnnotation> {
    let mut exits = [None; 32];
    for exit in records.iter().filter_map(ObjectRecord::screen_exit) {
        exits[usize::from(exit.screen)] = Some(exit.destination_and_flags);
    }
    let screens = major_tiles.div_ceil(16).min(32);
    (0..screens)
        .map(|screen| {
            let (x, y, width, height) = if vertical {
                (
                    0,
                    screen * 16,
                    minor_tiles,
                    (major_tiles - screen * 16).min(16),
                )
            } else {
                (
                    screen * 16,
                    0,
                    (major_tiles - screen * 16).min(16),
                    minor_tiles,
                )
            };
            let label = exits[usize::from(screen)].map_or_else(
                || format!("{screen:02X}"),
                |destination_and_flags| {
                    screen_exit_annotation_label(screen, destination_and_flags, secondary_exits)
                },
            );
            LevelScreenExitAnnotation {
                x,
                y,
                width,
                height,
                label,
            }
        })
        .collect()
}

pub(super) fn screen_exit_annotation_label(
    screen: u16,
    destination_and_flags: u16,
    secondary_exits: Option<&SecondaryExitTable>,
) -> String {
    let destination = (destination_and_flags >> 3) & 0x1e00 | destination_and_flags & 0x01ff;
    if destination_and_flags & 0x0200 != 0 {
        let resolved = secondary_exits
            .and_then(|table| table.entries.get(usize::from(destination)))
            .copied();
        if resolved.is_some_and(|exit| exit.x_and_overworld_flags & 0x80 != 0) {
            format!("{screen:02X} : Secondary Exit {destination:X} to OV")
        } else if let Some(exit) = resolved {
            format!(
                "{screen:02X} : Secondary Exit {destination:X} to {:X}",
                exit.destination_level
            )
        } else {
            format!("{screen:02X} : Secondary Exit {destination:X}")
        }
    } else if destination_and_flags & 0x0800 != 0 {
        format!("{screen:02X} : Midway Exit to Level {destination:X}")
    } else {
        format!("{screen:02X} : Exit to Level {destination:X}")
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_level_screen_exit_annotations(
    painter: &egui::Painter,
    canvas: egui::Rect,
    cell: f32,
    major_tiles: u16,
    minor_tiles: u16,
    vertical: bool,
    records: &[ObjectRecord],
    secondary_exits: Option<&SecondaryExitTable>,
) {
    let outline = egui::Color32::from_rgb(255, 0, 0);
    for annotation in
        level_screen_exit_annotations(major_tiles, minor_tiles, vertical, records, secondary_exits)
    {
        let min = canvas.min
            + egui::vec2(
                f32::from(annotation.x) * cell,
                f32::from(annotation.y) * cell,
            );
        let rect = egui::Rect::from_min_size(
            min,
            egui::vec2(
                f32::from(annotation.width) * cell,
                f32::from(annotation.height) * cell,
            ),
        )
        .intersect(canvas);
        painter.rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.5_f32, outline),
            egui::StrokeKind::Inside,
        );
        painter.text(
            rect.min + egui::vec2(4.0, 4.0),
            egui::Align2::LEFT_TOP,
            annotation.label,
            egui::FontId::monospace((cell * 0.75).clamp(8.0, 16.0)),
            egui::Color32::WHITE,
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LevelBoundaryGuideGeometry {
    pub(super) x_tiles: f32,
    pub(super) y_tiles: f32,
    pub(super) width_tiles: f32,
    pub(super) height_tiles: f32,
}

pub(super) fn level_boundary_guide_geometry(
    level_mode: u8,
    camera: (u16, u16),
) -> LevelBoundaryGuideGeometry {
    let mode = lm_profile::smw_us_v1_level_mode(level_mode);
    let (width_pixels, height_pixels) = match (mode.alternate_layer_layout, mode.vertical) {
        (true, true) => (448.0_f32, 224.0_f32),
        (true, false) => (352.0_f32, 232.0_f32),
        _ => (256.0_f32, 232.0_f32),
    };
    LevelBoundaryGuideGeometry {
        x_tiles: f32::from(camera.0),
        y_tiles: f32::from(camera.1),
        width_tiles: width_pixels / 16.0,
        height_tiles: height_pixels / 16.0,
    }
}

pub(super) fn draw_level_boundary_guide(
    painter: &egui::Painter,
    canvas: egui::Rect,
    cell: f32,
    level_mode: u8,
    camera: (u16, u16),
    display_mario_regions: bool,
) {
    let geometry = level_boundary_guide_geometry(level_mode, camera);
    let margin = cell / 4.0;
    let min = canvas.min
        + egui::vec2(
            geometry.x_tiles * cell - margin,
            geometry.y_tiles * cell - margin,
        );
    let size = egui::vec2(
        geometry.width_tiles * cell + margin * 2.0,
        geometry.height_tiles * cell + margin * 2.0,
    );
    painter.rect_stroke(
        egui::Rect::from_min_size(min, size).intersect(canvas),
        0.0,
        egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(0, 224, 224)),
        egui::StrokeKind::Inside,
    );
    if display_mario_regions {
        draw_mario_region_overlay(painter, canvas, cell, level_mode, camera);
    }
}

pub(super) fn mario_region_rectangles(level_mode: u8, camera: (u16, u16)) -> [egui::Rect; 6] {
    let boundary = level_boundary_guide_geometry(level_mode, camera);
    let origin = egui::pos2(boundary.x_tiles, boundary.y_tiles);
    let center_x = boundary.width_tiles * 0.5;
    let vertical_offset = if boundary.height_tiles == 14.0 {
        0.25
    } else {
        0.0
    };
    let vertical_height = if boundary.height_tiles == 14.0 {
        13.5
    } else {
        14.0
    };
    [
        egui::Rect::from_min_size(
            origin + egui::vec2(0.0, 7.5),
            egui::vec2(boundary.width_tiles, 1.0),
        ),
        egui::Rect::from_min_size(
            origin + egui::vec2(0.0, 9.0),
            egui::vec2(boundary.width_tiles, 1.0),
        ),
        egui::Rect::from_min_size(
            origin + egui::vec2(center_x - 5.5, vertical_offset),
            egui::vec2(1.0, vertical_height),
        ),
        egui::Rect::from_min_size(
            origin + egui::vec2(center_x - 1.5, vertical_offset),
            egui::vec2(1.0, vertical_height),
        ),
        egui::Rect::from_min_size(
            origin + egui::vec2(center_x + 0.5, vertical_offset),
            egui::vec2(1.0, vertical_height),
        ),
        egui::Rect::from_min_size(
            origin + egui::vec2(center_x + 4.5, vertical_offset),
            egui::vec2(1.0, vertical_height),
        ),
    ]
}

pub(super) fn draw_mario_region_overlay(
    painter: &egui::Painter,
    canvas: egui::Rect,
    cell: f32,
    level_mode: u8,
    camera: (u16, u16),
) {
    let fill = egui::Color32::from_rgba_unmultiplied(255, 224, 0, 30);
    let stroke = egui::Stroke::new(
        1.0_f32,
        egui::Color32::from_rgba_unmultiplied(255, 255, 0, 180),
    );
    for region in mario_region_rectangles(level_mode, camera) {
        let screen = egui::Rect::from_min_max(
            canvas.min + region.min.to_vec2() * cell,
            canvas.min + region.max.to_vec2() * cell,
        )
        .intersect(canvas);
        painter.rect_filled(screen, 0.0, fill);
        painter.extend(egui::Shape::dashed_line(
            &[
                screen.left_top(),
                screen.right_top(),
                screen.right_bottom(),
                screen.left_bottom(),
                screen.left_top(),
            ],
            stroke,
            4.0,
            4.0,
        ));
    }
}

pub(super) fn pasted_text(ui: &egui::Ui) -> Option<String> {
    ui.input(|input| {
        input.events.iter().find_map(|event| match event {
            egui::Event::Paste(text) => Some(text.clone()),
            _ => None,
        })
    })
}

pub(super) fn draw_grid_line(
    painter: &egui::Painter,
    rect: egui::Rect,
    cell: f32,
    index: u16,
    column: bool,
) {
    let coordinate = f32::from(index) * cell;
    let stroke = grid_line_stroke(index);
    let points = if column {
        let x = rect.left() + coordinate;
        [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())]
    } else {
        let y = rect.top() + coordinate;
        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)]
    };
    painter.line_segment(points, stroke);
}

pub(super) fn grid_line_stroke(index: u16) -> egui::Stroke {
    if index % 16 == 0 {
        egui::Stroke::new(
            1.5_f32,
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 72),
        )
    } else {
        egui::Stroke::new(
            0.5_f32,
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 24),
        )
    }
}

pub(super) fn canvas_major_tiles(
    objects: &[lm_level::NativeObjectPlacement],
    sprites: &[lm_level::NativeSpritePlacement],
) -> u16 {
    let object_end = objects
        .iter()
        .map(|placement| {
            placement
                .major
                .saturating_add(u16::from(placement.major_span))
        })
        .max()
        .unwrap_or(16);
    let sprite_end = sprites
        .iter()
        .map(|placement| placement.major.saturating_add(1))
        .max()
        .unwrap_or(16);
    object_end.max(sprite_end).clamp(16, 512)
}

pub(super) fn object_stream_major_tiles(records: &[ObjectRecord]) -> u16 {
    let stream = lm_level::ObjectStream {
        records: records.to_vec(),
    };
    let furthest_screen = stream
        .native_placements()
        .into_iter()
        .map(|placement| placement.screen)
        .chain(
            records
                .iter()
                .filter_map(ObjectRecord::screen_jump)
                .map(lm_level::ObjectScreenJump::resolved_screen),
        )
        .max()
        .unwrap_or(0)
        .min(31);
    furthest_screen.saturating_add(1).saturating_mul(16)
}

pub(super) fn extended_command27_canvas_extent(
    records: &[ObjectRecord],
    placements: &[lm_level::NativeObjectPlacement],
    resize_models: &HashMap<usize, lm_render::StandardObjectResizeModel>,
    vertical: bool,
) -> (u16, u16) {
    let (major, minor) = placements
        .iter()
        .filter_map(|placement| {
            (resize_models.get(&placement.record_index)
                == Some(&lm_render::StandardObjectResizeModel::ExtendedCommand27Axes))
            .then_some(())?;
            let record = records.get(placement.record_index)?;
            let (width, height) = record.extended_command27_tile_size()?;
            let (x, y) = placement.tile_coordinates(vertical);
            let x_end = x.saturating_add(u16::from(width));
            let y_end = y.saturating_add(u16::from(height));
            Some(if vertical {
                (y_end, x_end)
            } else {
                (x_end, y_end)
            })
        })
        .fold((16, 16), |(major, minor), (next_major, next_minor)| {
            (major.max(next_major), minor.max(next_minor))
        });
    (major.clamp(16, 512), minor.clamp(16, 32))
}

pub(super) fn rendered_standard_object_canvas_extent(
    records: &[ObjectRecord],
    handler_map: &[u8; 64],
    vertical: bool,
) -> Option<(u16, u16)> {
    let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
    lm_render::install_lunar_magic_shared_extended_objects(&mut definitions).ok()?;
    lm_render::install_lunar_magic_shared_standard_objects(&mut definitions).ok()?;
    let layout = lm_render::NativeLevelMap16Layout {
        width: if vertical {
            usize::from(VERTICAL_LEVEL_MINOR_TILES)
        } else {
            512
        },
        height: if vertical {
            512
        } else {
            usize::from(NATIVE_LEVEL_MINOR_TILES)
        },
        page_stride: 0x1b0,
        base_cell: 0,
        vertical,
    };
    let stream = visual_level_object_stream(records);
    let report = lm_render::render_mapped_standard_object_stream(
        &stream,
        &definitions,
        handler_map,
        layout,
        VANILLA_EMPTY_MAP16_TILE,
    )
    .ok()?;
    let mut major_end = 16_u16;
    let mut minor_end = 16_u16;
    for y in 0..layout.height {
        for x in 0..layout.width {
            let index = lm_render::NativeLevelMap16Cache::cell_index(layout, x, y);
            if !report.cache.was_written(index) {
                continue;
            }
            let (major, minor) = if vertical { (y, x) } else { (x, y) };
            major_end = major_end.max(u16::try_from(major + 1).ok()?);
            minor_end = minor_end.max(u16::try_from(minor + 1).ok()?);
        }
    }
    Some((
        major_end
            .min(object_stream_major_tiles(records))
            .clamp(16, 512),
        minor_end.clamp(16, 32),
    ))
}

pub(super) fn clamp_canvas_zoom(zoom: u16) -> u16 {
    zoom.clamp(ROM_LEVEL_CANVAS_MIN_ZOOM, ROM_LEVEL_CANVAS_MAX_ZOOM)
}

pub(super) fn change_catalog_preview_zoom(current: u16, delta: i16) -> u16 {
    i32::from(current)
        .saturating_add(i32::from(delta))
        .clamp(100, 5_000) as u16
}

pub(super) fn catalog_preview_side(zoom: u16) -> f32 {
    CATALOG_PREVIEW_LOGICAL_SIDE * f32::from(zoom.clamp(100, 5_000)) / 100.0
}

pub(super) fn rom_canvas_size(
    major_tiles: u16,
    minor_tiles: u16,
    vertical: bool,
    cell: f32,
) -> egui::Vec2 {
    let major = f32::from(major_tiles) * cell;
    let minor = f32::from(minor_tiles) * cell;
    if vertical {
        egui::vec2(minor, major)
    } else {
        egui::vec2(major, minor)
    }
}

pub(super) fn object_catalog_commands(filter: &str) -> Vec<u8> {
    let filter = filter.trim().to_ascii_uppercase();
    (1..=0x3f)
        .filter(|command| filter.is_empty() || format!("{command:02X}").contains(&filter))
        .collect()
}

pub(super) fn filter_standard_object_catalog_for_graphics(
    commands: Vec<u8>,
    compatible_only: bool,
    family: u8,
    object_tileset: u8,
    foreground_files: Option<[usize; 4]>,
) -> Vec<u8> {
    if !compatible_only {
        return commands;
    }
    let Some(foreground_files) = foreground_files else {
        return commands;
    };
    commands
        .into_iter()
        .filter(|&command| {
            crate::catalog_graphics_compatibility::standard_object_is_graphics_compatible(
                command,
                family,
                object_tileset,
                foreground_files,
            )
        })
        .collect()
}

pub(super) fn filter_extended_object_catalog_for_graphics(
    selectors: Vec<u8>,
    compatible_only: bool,
    object_tileset: u8,
    foreground_files: Option<[usize; 4]>,
) -> Vec<u8> {
    if !compatible_only {
        return selectors;
    }
    let Some(foreground_files) = foreground_files else {
        return selectors;
    };
    selectors
        .into_iter()
        .filter(|&selector| {
            crate::catalog_graphics_compatibility::extended_object_is_graphics_compatible(
                selector,
                object_tileset,
                foreground_files,
            )
        })
        .collect()
}

pub(super) fn extended_object_catalog_selectors(
    definitions: &lm_render::StandardObjectDefinitionSet,
    filter: &str,
) -> Vec<u8> {
    let filter = filter.trim().to_ascii_uppercase();
    (4..=u8::MAX)
        .filter(|selector| definitions.get_extended(*selector).is_some())
        .filter(|selector| filter.is_empty() || format!("{selector:02X}").contains(&filter))
        .collect()
}

pub(super) fn custom_object_catalog_entries<'a>(
    table: &'a lm_level::OscResolvedTable,
    variant: u8,
    filter: &str,
) -> Vec<&'a lm_level::OscResolvedObject> {
    let filter = filter.trim().to_ascii_lowercase();
    let mut entries = Vec::new();
    for object in table.objects() {
        let selector = object.selector;
        if selector.object_type == 0 || selector.variant != variant || object.display.is_none() {
            continue;
        }
        if entries.iter().any(|entry: &&lm_level::OscResolvedObject| {
            entry.selector.object_type == selector.object_type
                && entry.selector.parameter == selector.parameter
        }) {
            continue;
        }
        let label = format!("{:02x}/{:02x}", selector.object_type, selector.parameter);
        let description_matches = object
            .description
            .as_deref()
            .is_some_and(|description| description.to_ascii_lowercase().contains(&filter));
        if filter.is_empty() || label.contains(&filter) || description_matches {
            entries.push(object);
        }
    }
    entries
}

pub(super) fn custom_object_native_record(
    selector: lm_level::OscObjectSelector,
) -> Result<ObjectRecord, String> {
    if selector.object_type == 0 || selector.object_type > 0x3f {
        return Err(format!(
            "OSC object type {:02X} is not an ordinary placeable command",
            selector.object_type
        ));
    }
    let command = selector.object_type;
    let mut encoded = vec![
        (command & 0x30) << 1,
        (command & 0x0f) << 4,
        selector.parameter,
        0,
        0,
        0,
        0,
        0,
    ];
    let length = lm_level::encoded_record_length(&encoded)
        .ok_or_else(|| "OSC object has no representable native record shape".to_string())?;
    if !(3..=8).contains(&length) {
        return Err(format!(
            "OSC object requires unsupported native record length {length}"
        ));
    }
    encoded.truncate(length);
    ObjectRecord::new(encoded).map_err(|error| error.to_string())
}

pub(super) fn draw_custom_object_catalog_entry(
    ui: &mut egui::Ui,
    map16_texture: Option<&egui::TextureHandle>,
    foreground_texture: Option<&egui::TextureHandle>,
    custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
    object: &lm_level::OscResolvedObject,
    show_ids: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(78.0, 70.0), egui::Sense::click());
    let painter = ui.painter_at(rect);
    draw_catalog_background(&painter, rect, false);
    let preview_rect = egui::Rect::from_min_max(
        rect.min + egui::vec2(3.0, 3.0),
        rect.max - egui::vec2(3.0, 22.0),
    );
    let parts = lm_render::render_resolved_lunar_magic_custom_object(object);
    if let Some(parts) = parts {
        draw_fitted_custom_object_preview(
            &painter,
            map16_texture,
            foreground_texture,
            custom_map16,
            preview_rect,
            &parts,
            1.0,
        );
    }
    if show_ids {
        painter.text(
            egui::pos2(rect.center().x, rect.bottom() - 12.0),
            egui::Align2::CENTER_CENTER,
            format!(
                "${:02X}/${:02X}",
                object.selector.object_type, object.selector.parameter
            ),
            egui::FontId::monospace(9.0),
            egui::Color32::WHITE,
        );
    }
    let description = object.description.as_deref().unwrap_or("custom OSC object");
    if show_ids {
        response.on_hover_text(format!(
            "{description}\nObject ${:02X}, parameter ${:02X}, variant {}",
            object.selector.object_type, object.selector.parameter, object.selector.variant
        ))
    } else {
        response.on_hover_text(description)
    }
}

pub(super) fn draw_fitted_custom_object_preview(
    painter: &egui::Painter,
    map16_texture: Option<&egui::TextureHandle>,
    foreground_texture: Option<&egui::TextureHandle>,
    custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
    target: egui::Rect,
    parts: &[lm_render::CustomObjectPreviewTile],
    max_scale: f32,
) {
    let min_x = parts.iter().map(|part| part.x).min().unwrap_or(0);
    let min_y = parts.iter().map(|part| part.y).min().unwrap_or(0);
    let max_x = parts
        .iter()
        .map(|part| part.x.saturating_add(16))
        .max()
        .unwrap_or(16);
    let max_y = parts
        .iter()
        .map(|part| part.y.saturating_add(16))
        .max()
        .unwrap_or(16);
    let width = f32::from(max_x.saturating_sub(min_x).max(1));
    let height = f32::from(max_y.saturating_sub(min_y).max(1));
    let scale = (target.width() / width)
        .min(target.height() / height)
        .min(max_scale);
    let origin = target.center() - egui::vec2(width * scale, height * scale) / 2.0;
    for part in parts {
        let position = origin
            + egui::vec2(
                f32::from(part.x.saturating_sub(min_x)) * scale,
                f32::from(part.y.saturating_sub(min_y)) * scale,
            );
        let tile_rect = egui::Rect::from_min_size(position, egui::vec2(16.0 * scale, 16.0 * scale));
        match map16_paint_source(part.tile, custom_map16) {
            Map16PaintSource::Base(tile) => {
                if let Some(texture) = map16_texture {
                    draw_map16_atlas_tile(painter, texture, tile_rect, tile);
                } else {
                    draw_unresolved_map16_paint(painter, tile_rect, part.tile);
                }
            }
            Map16PaintSource::Custom(definition) => {
                if let Some(texture) = foreground_texture {
                    draw_custom_map16_tile(painter, texture, tile_rect, definition);
                } else {
                    draw_unresolved_map16_paint(painter, tile_rect, part.tile);
                }
            }
            Map16PaintSource::Unresolved => {
                draw_unresolved_map16_paint(painter, tile_rect, part.tile);
            }
        }
    }
}

pub(super) fn standard_object_definitions() -> Option<lm_render::StandardObjectDefinitionSet> {
    let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
    lm_render::install_lunar_magic_shared_extended_objects(&mut definitions).ok()?;
    lm_render::install_lunar_magic_shared_standard_objects(&mut definitions).ok()?;
    Some(definitions)
}

pub(super) fn standard_object_definitions_for_tileset(
    object_tileset: u8,
) -> Option<lm_render::StandardObjectDefinitionSet> {
    let mut definitions = standard_object_definitions()?;
    lm_render::install_lunar_magic_tileset_extended_objects(&mut definitions, object_tileset)
        .ok()?;
    Some(definitions)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_object_catalog_entry(
    ui: &mut egui::Ui,
    map16_texture: Option<&egui::TextureHandle>,
    foreground_texture: Option<&egui::TextureHandle>,
    custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
    command: u8,
    handler_map: &[u8; 64],
    definitions: &lm_render::StandardObjectDefinitionSet,
    selected: bool,
    show_ids: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(62.0, 62.0), egui::Sense::click());
    let painter = ui.painter_at(rect);
    draw_catalog_background(&painter, rect, selected);
    let preview_rect = egui::Rect::from_min_max(
        rect.min + egui::vec2(3.0, 3.0),
        rect.max - egui::vec2(3.0, 15.0),
    );
    let tiles = object_catalog_tiles(command, handler_map, definitions);
    if let Some(tiles) = tiles.as_ref() {
        draw_fitted_object_catalog_preview(
            &painter,
            map16_texture,
            foreground_texture,
            custom_map16,
            preview_rect,
            tiles,
            16.0,
        );
    } else if show_ids {
        painter.text(
            preview_rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("{command:02X}"),
            egui::FontId::monospace(12.0),
            egui::Color32::LIGHT_BLUE,
        );
    } else {
        draw_catalog_preview_unavailable(&painter, preview_rect);
    }
    if show_ids {
        painter.text(
            egui::pos2(rect.center().x, rect.bottom() - 7.0),
            egui::Align2::CENTER_CENTER,
            format!("{command:02X}"),
            egui::FontId::monospace(10.0),
            egui::Color32::WHITE,
        );
    }
    if show_ids {
        let size = tiles
            .as_deref()
            .and_then(object_catalog_dimensions)
            .map_or_else(
                || "size unavailable".to_owned(),
                |(width, height)| format!("{width}x{height} tiles"),
            );
        response.on_hover_text(format!("Standard object ${command:02X}\nSize: {size}"))
    } else {
        response
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_extended_object_catalog_entry(
    ui: &mut egui::Ui,
    map16_texture: Option<&egui::TextureHandle>,
    foreground_texture: Option<&egui::TextureHandle>,
    custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
    selector: u8,
    handler_map: &[u8; 64],
    definitions: &lm_render::StandardObjectDefinitionSet,
    selected: bool,
    show_ids: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(62.0, 62.0), egui::Sense::click());
    let painter = ui.painter_at(rect);
    draw_catalog_background(&painter, rect, selected);
    let preview_rect = egui::Rect::from_min_max(
        rect.min + egui::vec2(3.0, 3.0),
        rect.max - egui::vec2(3.0, 15.0),
    );
    let record = ObjectRecord::new(vec![0, 0, selector])
        .expect("extended catalog selectors always encode three-byte objects");
    let tiles = object_catalog_record_tiles(&record, handler_map, definitions);
    if let Some(tiles) = tiles.as_ref() {
        draw_fitted_object_catalog_preview(
            &painter,
            map16_texture,
            foreground_texture,
            custom_map16,
            preview_rect,
            tiles,
            16.0,
        );
    } else if show_ids {
        painter.text(
            preview_rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("{selector:02X}"),
            egui::FontId::monospace(12.0),
            egui::Color32::LIGHT_BLUE,
        );
    } else {
        draw_catalog_preview_unavailable(&painter, preview_rect);
    }
    if show_ids {
        painter.text(
            egui::pos2(rect.center().x, rect.bottom() - 7.0),
            egui::Align2::CENTER_CENTER,
            format!("{selector:02X}"),
            egui::FontId::monospace(10.0),
            egui::Color32::WHITE,
        );
    }
    if show_ids {
        let size = tiles
            .as_deref()
            .and_then(object_catalog_dimensions)
            .map_or_else(
                || "size unavailable".to_owned(),
                |(width, height)| format!("{width}x{height} tiles"),
            );
        response.on_hover_text(format!("Extended object ${selector:02X}\nSize: {size}"))
    } else {
        response
    }
}

pub(super) fn draw_catalog_background(painter: &egui::Painter, rect: egui::Rect, selected: bool) {
    painter.rect_filled(
        rect,
        3.0,
        if selected {
            egui::Color32::from_rgb(65, 72, 45)
        } else {
            egui::Color32::from_gray(28)
        },
    );
    painter.rect_stroke(
        rect,
        3.0,
        egui::Stroke::new(
            if selected { 2.0_f32 } else { 1.0_f32 },
            if selected {
                egui::Color32::YELLOW
            } else {
                egui::Color32::from_gray(70)
            },
        ),
        egui::StrokeKind::Inside,
    );
}

pub(super) fn draw_catalog_preview_unavailable(painter: &egui::Painter, rect: egui::Rect) {
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "preview unavailable",
        egui::FontId::monospace(12.0),
        egui::Color32::GRAY,
    );
}

pub(super) fn catalog_entry_layout(
    ui: &mut egui::Ui,
    vertical: bool,
    add_entries: impl FnOnce(&mut egui::Ui),
) {
    if vertical {
        ui.vertical(add_entries);
    } else {
        ui.horizontal_wrapped(add_entries);
    }
}

pub(super) fn object_catalog_tiles(
    command: u8,
    handler_map: &[u8; 64],
    definitions: &lm_render::StandardObjectDefinitionSet,
) -> Option<Vec<(usize, usize, u16)>> {
    let record = ObjectForm {
        command_id: command,
        ..ObjectForm::default()
    }
    .ordinary_record()
    .ok()?;
    object_catalog_record_tiles(&record, handler_map, definitions)
}

pub(super) fn object_catalog_dimensions(tiles: &[(usize, usize, u16)]) -> Option<(usize, usize)> {
    let min_x = tiles.iter().map(|(x, _, _)| *x).min()?;
    let max_x = tiles.iter().map(|(x, _, _)| *x).max()?;
    let min_y = tiles.iter().map(|(_, y, _)| *y).min()?;
    let max_y = tiles.iter().map(|(_, y, _)| *y).max()?;
    Some((max_x - min_x + 1, max_y - min_y + 1))
}

pub(super) fn object_catalog_record_tiles(
    record: &ObjectRecord,
    handler_map: &[u8; 64],
    definitions: &lm_render::StandardObjectDefinitionSet,
) -> Option<Vec<(usize, usize, u16)>> {
    let layout = lm_render::NativeLevelMap16Layout {
        width: 16,
        height: 16,
        page_stride: 0x1b0,
        base_cell: 0,
        vertical: false,
    };
    let report = lm_render::render_mapped_standard_object_stream(
        &lm_level::ObjectStream {
            records: vec![record.clone()],
        },
        definitions,
        handler_map,
        layout,
        u16::MAX,
    )
    .ok()?;
    (report.rendered_objects == 1)
        .then(|| {
            let mut tiles = Vec::new();
            for y in 0..layout.height {
                for x in 0..layout.width {
                    let index = lm_render::NativeLevelMap16Cache::cell_index(layout, x, y);
                    let tile = report.cache.cells()[index];
                    if tile != u16::MAX {
                        tiles.push((x, y, tile));
                    }
                }
            }
            tiles
        })
        .filter(|tiles| !tiles.is_empty())
}

pub(super) fn draw_fitted_object_catalog_preview(
    painter: &egui::Painter,
    map16_texture: Option<&egui::TextureHandle>,
    foreground_texture: Option<&egui::TextureHandle>,
    custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
    target: egui::Rect,
    tiles: &[(usize, usize, u16)],
    max_cell: f32,
) {
    let Some(min_x) = tiles.iter().map(|(x, _, _)| *x).min() else {
        return;
    };
    let min_y = tiles.iter().map(|(_, y, _)| *y).min().unwrap_or(0);
    let max_x = tiles.iter().map(|(x, _, _)| *x).max().unwrap_or(min_x);
    let max_y = tiles.iter().map(|(_, y, _)| *y).max().unwrap_or(min_y);
    let width = f32::from(u16::try_from(max_x - min_x + 1).expect("catalog width is at most 16"));
    let height = f32::from(u16::try_from(max_y - min_y + 1).expect("catalog height is at most 16"));
    let cell = (target.width() / width)
        .min(target.height() / height)
        .min(max_cell);
    let origin = target.center() - egui::vec2(width * cell, height * cell) / 2.0;
    for &(x, y, tile) in tiles {
        let relative_x = u16::try_from(x - min_x).expect("catalog x is at most 15");
        let relative_y = u16::try_from(y - min_y).expect("catalog y is at most 15");
        let position =
            origin + egui::vec2(f32::from(relative_x) * cell, f32::from(relative_y) * cell);
        let tile_rect = egui::Rect::from_min_size(position, egui::vec2(cell, cell));
        match map16_paint_source(tile, custom_map16) {
            Map16PaintSource::Base(tile) => {
                if let Some(texture) = map16_texture {
                    draw_map16_atlas_tile(painter, texture, tile_rect, tile);
                } else {
                    draw_unresolved_map16_paint(painter, tile_rect, tile);
                }
            }
            Map16PaintSource::Custom(definition) => {
                if let Some(texture) = foreground_texture {
                    draw_custom_map16_tile(painter, texture, tile_rect, definition);
                } else {
                    draw_unresolved_map16_paint(painter, tile_rect, tile);
                }
            }
            Map16PaintSource::Unresolved => {
                draw_unresolved_map16_paint(painter, tile_rect, tile);
            }
        }
    }
}

pub(super) fn sprite_catalog_ids(filter: &str) -> Vec<u8> {
    let filter = filter.trim().to_ascii_uppercase();
    (0..=STANDARD_SPRITE_MAX)
        .filter(|id| filter.is_empty() || format!("{id:02X}").contains(&filter))
        .collect()
}

pub(super) fn filter_standard_sprite_catalog_for_graphics(
    mut ids: Vec<u8>,
    enabled: bool,
    graphics_mode: u8,
    sprite_files: Option<[usize; 4]>,
) -> Vec<u8> {
    if enabled && let Some(sprite_files) = sprite_files {
        ids.retain(|sprite| {
            crate::catalog_graphics_compatibility::standard_sprite_is_graphics_compatible(
                *sprite,
                graphics_mode,
                sprite_files,
            )
        });
    }
    ids
}

pub(super) fn custom_sprite_catalog_entries<'a>(
    table: &'a lm_level::SscResolvedTable,
    filter: &str,
) -> Vec<&'a lm_level::SscResolvedSprite> {
    let filter = filter.trim().to_ascii_lowercase();
    let mut entries = Vec::new();
    for sprite in table.sprites() {
        let selector = sprite.selector;
        if selector.alternate || sprite.display.is_none() {
            continue;
        }
        if entries.iter().any(|entry: &&lm_level::SscResolvedSprite| {
            entry.selector.sprite_number == selector.sprite_number
                && entry.selector.extra_bits == selector.extra_bits
        }) {
            continue;
        }
        let label = format!("{:02x}/{:x}", selector.sprite_number, selector.extra_bits);
        let description_matches = sprite
            .description
            .as_deref()
            .is_some_and(|description| description.to_ascii_lowercase().contains(&filter));
        if filter.is_empty() || label.contains(&filter) || description_matches {
            entries.push(sprite);
        }
    }
    entries
}

pub(super) fn ssc_sprite_lengths_signature(table: Option<&lm_level::SscResolvedTable>) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = OFFSET;
    if let Some(table) = table {
        for sprite in table.sprites() {
            for byte in [
                sprite.selector.sprite_number,
                sprite.selector.extra_bits,
                sprite.selector.record_length.unwrap_or(0),
                u8::from(sprite.selector.alternate),
            ] {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(PRIME);
            }
        }
    }
    hash
}

pub(super) fn sprite_lengths_from_ssc(
    table: Option<&lm_level::SscResolvedTable>,
) -> Result<SpriteLengthTable, String> {
    let mut lengths = SpriteLengthTable::standard();
    let mut assigned = [None; SpriteLengthTable::ENCODED_LEN];
    let Some(table) = table else {
        return Ok(lengths);
    };
    for sprite in table.sprites() {
        let selector = sprite.selector;
        let Some(record_length) = selector.record_length else {
            continue;
        };
        let index = usize::from(selector.extra_bits) * 256 + usize::from(selector.sprite_number);
        let Some(slot) = assigned.get_mut(index) else {
            return Err(format!(
                "SSC sprite {:02X} uses invalid extra-bit table {}",
                selector.sprite_number, selector.extra_bits
            ));
        };
        if let Some(previous) = *slot
            && previous != record_length
        {
            return Err(format!(
                "SSC sprite {:02X} table {} declares conflicting record lengths {} and {}",
                selector.sprite_number, selector.extra_bits, previous, record_length
            ));
        }
        *slot = Some(record_length);
        lengths
            .set(selector.extra_bits, selector.sprite_number, record_length)
            .map_err(|error| error.to_string())?;
    }
    Ok(lengths)
}

pub(super) fn standard_sprite_token(
    fields: NativeSpriteRecordFields,
    lengths: &SpriteLengthTable,
) -> Result<SpriteToken, String> {
    let mut record = lm_level::SpriteRecord {
        encoded: vec![0, 0, fields.sprite_number],
    };
    record
        .set_native_fields(fields, lengths)
        .map_err(|error| error.to_string())?;
    Ok(SpriteToken::Record(record))
}

pub(super) fn custom_sprite_token(
    fields: NativeSpriteRecordFields,
    lengths: &SpriteLengthTable,
) -> Result<SpriteToken, String> {
    let first = packed_sprite_first(fields);
    let record_length = lengths
        .record_len(&[first, 0, fields.sprite_number])
        .ok_or_else(|| "custom sprite has no valid native record length".to_string())?;
    let mut record = lm_level::SpriteRecord {
        encoded: vec![0; record_length],
    };
    record.encoded[2] = fields.sprite_number;
    record
        .set_native_fields(fields, lengths)
        .map_err(|error| error.to_string())?;
    Ok(SpriteToken::Record(record))
}

pub(super) const fn packed_sprite_first(fields: NativeSpriteRecordFields) -> u8 {
    (fields.y_low & 0x0f) << 4
        | (fields.extra_bits & 3) << 2
        | (fields.screen >> 4) << 1
        | fields.y_low >> 4
}

pub(super) fn sprite_catalog_preview_mode(
    form: &SpriteForm,
    vertical: bool,
    level_mode: u8,
    sprite_tileset: u8,
) -> lm_render::StandardSpritePreviewMode {
    let placement_first = (form.y_low & 0x0f) << 4 | (form.x & 0x0f);
    lm_render::StandardSpritePreviewMode {
        placement_first,
        placement_major: u16::from(form.screen)
            .saturating_mul(16)
            .saturating_add(u16::from(form.x)),
        placement_minor: u16::from(form.y_low),
        level_mode,
        sprite_graphics_mode: sprite_tileset,
        placement_preview_mode: true,
        level_orientation: if vertical {
            lm_render::StandardLevelOrientation::Vertical
        } else {
            lm_render::StandardLevelOrientation::Horizontal
        },
        ..lm_render::StandardSpritePreviewMode::default()
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_custom_sprite_catalog_entry(
    ui: &mut egui::Ui,
    texture: Option<&egui::TextureHandle>,
    animated_texture: Option<&egui::TextureHandle>,
    sprite: &lm_level::SscResolvedSprite,
    parts: Option<&[lm_render::StandardSpritePreviewTile]>,
    external_parts: Option<&[lm_render::RemappedCustomSpritePreviewTile]>,
    external_textures: &HashMap<lm_render::RemappedCustomSpritePreviewTile, egui::TextureHandle>,
    show_ids: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(78.0, 70.0), egui::Sense::click());
    let painter = ui.painter_at(rect);
    draw_catalog_background(&painter, rect, false);
    let preview_rect = egui::Rect::from_min_max(
        rect.min + egui::vec2(3.0, 3.0),
        rect.max - egui::vec2(3.0, 22.0),
    );
    if let (Some(texture), Some(parts)) = (texture, parts) {
        draw_fitted_sprite_catalog_preview(
            &painter,
            texture,
            animated_texture,
            None,
            preview_rect,
            parts,
            1.0,
        );
    } else if let Some(parts) = external_parts
        && parts
            .iter()
            .all(|part| external_textures.contains_key(part))
    {
        draw_fitted_external_sprite_catalog_preview(
            &painter,
            preview_rect,
            parts,
            external_textures,
            1.0,
        );
    } else if show_ids {
        painter.text(
            preview_rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("{:02X}", sprite.selector.sprite_number),
            egui::FontId::monospace(12.0),
            egui::Color32::LIGHT_RED,
        );
    } else {
        draw_catalog_preview_unavailable(&painter, preview_rect);
    }
    if show_ids {
        painter.text(
            egui::pos2(rect.center().x, rect.bottom() - 12.0),
            egui::Align2::CENTER_CENTER,
            format!(
                "${:02X} · E{}",
                sprite.selector.sprite_number, sprite.selector.extra_bits
            ),
            egui::FontId::monospace(9.0),
            egui::Color32::WHITE,
        );
    }
    let description = sprite.description.as_deref().unwrap_or("custom SSC sprite");
    if show_ids {
        response.on_hover_text(format!(
            "{description}\nSprite ${:02X}, extra bits {}, record length {}",
            sprite.selector.sprite_number,
            sprite.selector.extra_bits,
            sprite
                .selector
                .record_length
                .map_or_else(|| "default".into(), |length| length.to_string())
        ))
    } else {
        response.on_hover_text(description)
    }
}

pub(super) fn draw_fitted_external_sprite_catalog_preview(
    painter: &egui::Painter,
    target: egui::Rect,
    parts: &[lm_render::RemappedCustomSpritePreviewTile],
    textures: &HashMap<lm_render::RemappedCustomSpritePreviewTile, egui::TextureHandle>,
    max_scale: f32,
) {
    let min_x = parts.iter().map(|part| part.x).min().unwrap_or(0);
    let min_y = parts.iter().map(|part| part.y).min().unwrap_or(0);
    let max_x = parts
        .iter()
        .map(|part| part.x.saturating_add(16))
        .max()
        .unwrap_or(16);
    let max_y = parts
        .iter()
        .map(|part| part.y.saturating_add(16))
        .max()
        .unwrap_or(16);
    let width = f32::from(max_x.saturating_sub(min_x).max(1));
    let height = f32::from(max_y.saturating_sub(min_y).max(1));
    let scale = (target.width() / width)
        .min(target.height() / height)
        .min(max_scale);
    let origin = target.center() - egui::vec2(width * scale, height * scale) / 2.0;
    for part in parts {
        let Some(texture) = textures.get(part) else {
            continue;
        };
        let position = origin
            + egui::vec2(
                f32::from(part.x.saturating_sub(min_x)) * scale,
                f32::from(part.y.saturating_sub(min_y)) * scale,
            );
        draw_external_sprite_part(
            painter,
            texture,
            egui::Rect::from_min_size(position, egui::vec2(16.0 * scale, 16.0 * scale)),
        );
    }
}

pub(super) fn draw_sprite_catalog_entry(
    ui: &mut egui::Ui,
    texture: Option<&egui::TextureHandle>,
    animated_texture: Option<&egui::TextureHandle>,
    sprite_number: u8,
    mode: lm_render::StandardSpritePreviewMode,
    selected: bool,
    show_ids: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(62.0, 62.0), egui::Sense::click());
    let painter = ui.painter_at(rect);
    draw_catalog_background(&painter, rect, selected);
    let preview_rect = egui::Rect::from_min_max(
        rect.min + egui::vec2(3.0, 3.0),
        rect.max - egui::vec2(3.0, 15.0),
    );
    let parts = lm_render::render_lunar_magic_standard_sprite_with_mode(sprite_number, mode);
    if let (Some(texture), Some(parts)) = (texture, parts) {
        draw_fitted_sprite_catalog_preview(
            &painter,
            texture,
            animated_texture,
            Some(sprite_number),
            preview_rect,
            &parts,
            1.0,
        );
    } else if lm_render::lunar_magic_standard_sprite_preview_source(sprite_number)
        == lm_render::StandardSpritePreviewSource::NativeEmpty
    {
        painter.text(
            preview_rect.center(),
            egui::Align2::CENTER_CENTER,
            "native\nempty",
            egui::FontId::monospace(9.0),
            egui::Color32::GRAY,
        );
    } else if show_ids {
        painter.text(
            preview_rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("{sprite_number:02X}"),
            egui::FontId::monospace(12.0),
            egui::Color32::LIGHT_RED,
        );
    } else {
        draw_catalog_preview_unavailable(&painter, preview_rect);
    }
    if show_ids {
        painter.text(
            egui::pos2(rect.center().x, rect.bottom() - 7.0),
            egui::Align2::CENTER_CENTER,
            format!("{sprite_number:02X}"),
            egui::FontId::monospace(10.0),
            egui::Color32::WHITE,
        );
    }
    let source = lm_render::lunar_magic_standard_sprite_preview_source(sprite_number);
    if show_ids {
        response.on_hover_text(format!(
            "Standard sprite ${sprite_number:02X}\nPreview source: {source:?}"
        ))
    } else {
        response
    }
}

pub(super) fn draw_fitted_sprite_catalog_preview(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    animated_texture: Option<&egui::TextureHandle>,
    standard_sprite_number: Option<u8>,
    target: egui::Rect,
    parts: &[lm_render::StandardSpritePreviewTile],
    max_scale: f32,
) {
    let min_x = parts.iter().map(|part| part.x).min().unwrap_or(0);
    let min_y = parts.iter().map(|part| part.y).min().unwrap_or(0);
    let max_x = parts
        .iter()
        .map(|part| part.x.saturating_add(16))
        .max()
        .unwrap_or(16);
    let max_y = parts
        .iter()
        .map(|part| part.y.saturating_add(16))
        .max()
        .unwrap_or(16);
    let width = f32::from(max_x.saturating_sub(min_x).max(1));
    let height = f32::from(max_y.saturating_sub(min_y).max(1));
    let scale = (target.width() / width)
        .min(target.height() / height)
        .min(max_scale);
    let origin = target.center() - egui::vec2(width * scale, height * scale) / 2.0;
    for part in parts {
        let position = origin
            + egui::vec2(
                f32::from(part.x.saturating_sub(min_x)) * scale,
                f32::from(part.y.saturating_sub(min_y)) * scale,
            );
        draw_sprite_preview_definition_tinted(
            painter,
            texture,
            animated_texture,
            egui::Rect::from_min_size(position, egui::vec2(16.0 * scale, 16.0 * scale)),
            part.subtiles,
            sprite_preview_source_tint(standard_sprite_number, part.definition_index),
        );
    }
}

pub(super) fn sprite_preview_source_tint(
    standard_sprite_number: Option<u8>,
    definition_index: u16,
) -> egui::Color32 {
    standard_sprite_number.map_or(egui::Color32::WHITE, |sprite_number| {
        standard_sprite_preview_tint(sprite_number, definition_index)
    })
}

pub(super) fn sprite_fields_at_canvas_position(
    position: egui::Pos2,
    canvas: egui::Rect,
    cell: f32,
    vertical: bool,
    mut fields: NativeSpriteRecordFields,
) -> Option<NativeSpriteRecordFields> {
    if !canvas.contains(position) || !cell.is_finite() || cell <= 0.0 {
        return None;
    }
    let column = ((position.x - canvas.left()) / cell).floor();
    let row = ((position.y - canvas.top()) / cell).floor();
    if !(0.0..=f32::from(u16::MAX)).contains(&column) || !(0.0..=f32::from(u16::MAX)).contains(&row)
    {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (major, minor) = if vertical {
        (row as u16, column as u16)
    } else {
        (column as u16, row as u16)
    };
    if major >= 0x200 || minor >= level_minor_tile_limit(vertical) {
        return None;
    }
    fields.screen = u8::try_from(major / 16).ok()?;
    fields.x = u8::try_from(major % 16).ok()?;
    fields.y_low = u8::try_from(minor).ok()?;
    Some(fields)
}

/// Reproduces Lunar Magic's horizontal-level entrance scroll calculation in
/// `FinalizeLoadedLevelEditorState`: the entrance Y table selects the 16-tile page, with a
/// three-tile correction only for low positions `$E0` and `$F0`.
pub(super) fn vanilla_horizontal_entrance_scroll_row(entrance: VanillaMainEntrance) -> u16 {
    let index = usize::from(entrance.position & 0x0f);
    let low = VANILLA_ENTRANCE_Y_LOW[index];
    let mut row = u16::from(VANILLA_ENTRANCE_Y_HIGH[index]) * 16;
    if low >> 4 > 0x0d {
        row += 3;
    }
    row
}

pub(super) fn initial_level_scroll_tiles(
    entrance: VanillaMainEntrance,
    vertical: bool,
    alternate_vertical_layout: bool,
    open_at_main_entrance: bool,
) -> (Option<u16>, Option<u16>) {
    if !open_at_main_entrance {
        return (
            None,
            (!vertical).then(|| vanilla_horizontal_entrance_scroll_row(entrance)),
        );
    }
    let marker = if vertical {
        vertical_primary_entrance_marker_pixels(entrance, alternate_vertical_layout)
    } else {
        horizontal_primary_entrance_marker_pixels(entrance)
    };
    (Some(marker.0 / 16), Some(marker.1 / 16))
}

/// Returns Lunar Magic's label anchor in level pixels for the ordinary main entrance.
///
/// The two coordinate tables are the live arrays used by
/// `DrawPrimaryOrMidwayEntranceLabel` at `00452920`. The entrance pose changes the horizontal
/// label clearance from 18 to 24 pixels; the marker itself is rendered immediately to its left.
pub(crate) fn horizontal_primary_entrance_label_pixels(
    entrance: VanillaMainEntrance,
) -> (u16, u16) {
    horizontal_entrance_label_pixels(entrance, u16::from(entrance.level_mode_and_screen & 0x1f))
}

pub(super) fn horizontal_entrance_label_pixels(
    entrance: VanillaMainEntrance,
    screen: u16,
) -> (u16, u16) {
    let screen = screen * 0x100;
    let x_setting = usize::from(entrance.vertical_settings & 7);
    let y_setting = usize::from(entrance.position & 0x0f);
    let x = screen + u16::from(VANILLA_ENTRANCE_X_LOW[x_setting]);
    let y = u16::from(VANILLA_ENTRANCE_Y_HIGH[y_setting]) * 0x100
        + u16::from(VANILLA_ENTRANCE_Y_LOW[y_setting]);
    let pose = entrance.vertical_settings >> 3 & 7;
    let label_clearance = if pose < 3 || pose == 5 { 18 } else { 24 };
    (x.saturating_add(label_clearance), y)
}

pub(crate) fn horizontal_primary_entrance_marker_pixels(
    entrance: VanillaMainEntrance,
) -> (u16, u16) {
    horizontal_entrance_marker_pixels(entrance, u16::from(entrance.level_mode_and_screen & 0x1f))
}

pub(super) fn horizontal_entrance_marker_pixels(
    entrance: VanillaMainEntrance,
    screen: u16,
) -> (u16, u16) {
    let screen = screen * 0x100;
    let x_setting = usize::from(entrance.vertical_settings & 7);
    let y_setting = usize::from(entrance.position & 0x0f);
    (
        screen + u16::from(VANILLA_ENTRANCE_X_LOW[x_setting]),
        u16::from(VANILLA_ENTRANCE_Y_HIGH[y_setting]) * 0x100
            + u16::from(VANILLA_ENTRANCE_Y_LOW[y_setting]),
    )
}

pub(crate) fn vertical_primary_entrance_marker_pixels(
    entrance: VanillaMainEntrance,
    alternate_layout: bool,
) -> (u16, u16) {
    let y_setting = usize::from(entrance.position & 0x0f);
    let screen = if entrance.level_mode_and_screen & 0x20 != 0 {
        u16::from(entrance.level_mode_and_screen & 0x1f)
    } else {
        // With vertical entrance positioning disabled, Lunar Magic retains the legacy entrance
        // table's page and emits the "Turn on vertical entrance positioning" warning.
        u16::from(VANILLA_ENTRANCE_Y_HIGH[y_setting])
    };
    vertical_entrance_marker_pixels(entrance, screen, alternate_layout)
}

/// Returns Lunar Magic's marker and label anchors for a secondary entrance targeting the
/// current level. This follows `DrawSecondaryEntranceLabels` at `$00452D10`, including its
/// ordinary horizontal/vertical tables and the expanded-coordinate flag-$40 path.
pub(crate) fn secondary_entrance_marker_and_label_pixels(
    exit: lm_level::SecondaryExit,
    vertical: bool,
    alternate_vertical_layout: bool,
) -> ((u16, u16), (u16, u16)) {
    let position = usize::from(exit.position_and_method & 0x0f);
    let vertical_position = usize::from(exit.y & 7);
    let (marker_x, marker_y) = if exit.destination_flags & 0x40 == 0 {
        if vertical {
            let x_high = if alternate_vertical_layout {
                VANILLA_ALTERNATE_VERTICAL_ENTRANCE_X_HIGH[vertical_position]
            } else {
                VANILLA_VERTICAL_ENTRANCE_X_HIGH[vertical_position]
            };
            (
                u16::from(x_high) * 0x100 + u16::from(VANILLA_ENTRANCE_X_LOW[vertical_position]),
                u16::from(exit.screen) * 0x100 + u16::from(VANILLA_ENTRANCE_Y_LOW[position]),
            )
        } else {
            (
                u16::from(exit.screen) * 0x100
                    + u16::from(VANILLA_ENTRANCE_X_LOW[vertical_position]),
                u16::from(VANILLA_ENTRANCE_Y_HIGH[position]) * 0x100
                    + u16::from(VANILLA_ENTRANCE_Y_LOW[position]),
            )
        }
    } else {
        let packed_x = exit.x_and_overworld_flags | exit.x;
        let mut x =
            (u16::from(exit.position_and_method & 0x0f) + u16::from(packed_x & 0x3f) * 0x10) * 0x10;
        let mut y = (u16::from(exit.destination_flags >> 1 & 0x18) + u16::from(exit.y)) * 0x10;
        if vertical {
            x = u16::from(exit.screen) * 0x100 + (x & 0xf0);
        } else {
            y = u16::from(exit.screen) * 0x100 + (y & 0xf0);
        }
        (y, x)
    };
    let pose = exit.destination_flags & 7;
    let mut clearance = if pose < 3 || pose == 5 { 18 } else { 24 };
    if exit.additional_flags & 0x40 != 0 && pose == 6 {
        clearance += 10;
    }
    (
        (marker_x, marker_y),
        (marker_x.saturating_add(clearance), marker_y),
    )
}

pub(super) fn referenced_secondary_exit_slots(project: &Project) -> Result<Vec<bool>, String> {
    let mut referenced = vec![false; SecondaryExitTable::ENTRY_COUNT];
    for level_number in 0..0x200 {
        let level = project
            .load_level_slot(
                level_number,
                lm_profile::smw_us_v1_vanilla_level_layout(),
                &SpriteLengthTable::standard(),
            )
            .map_err(|error| error.to_string())?;
        for record in &level.layer1.objects.records {
            let Some(exit) = record.screen_exit() else {
                continue;
            };
            let index = usize::from(
                exit.destination_and_flags & 0x00ff | (exit.destination_and_flags & 0x0200) >> 1,
            );
            referenced[index] = true;
        }
    }
    Ok(referenced)
}

pub(super) fn secondary_entrance_destination(index: usize, exit: lm_level::SecondaryExit) -> u16 {
    if index < 0x200 {
        exit.destination_level & 0x00ff | u16::try_from(index & 0x100).unwrap_or(0)
    } else {
        exit.destination_level
    }
}

pub(super) fn secondary_entrance_is_empty(exit: lm_level::SecondaryExit) -> bool {
    exit.position_and_method == 0
        && exit.screen == 0
        && exit.x == 0
        && exit.y == 0
        && exit.destination_flags == 0
        && exit.x_and_overworld_flags == 0
        && exit.additional_flags == 0
}

pub(super) fn vertical_entrance_marker_pixels(
    entrance: VanillaMainEntrance,
    screen: u16,
    alternate_layout: bool,
) -> (u16, u16) {
    let x_setting = usize::from(entrance.vertical_settings & 7);
    let y_setting = usize::from(entrance.position & 0x0f);
    let x_high = if alternate_layout {
        VANILLA_ALTERNATE_VERTICAL_ENTRANCE_X_HIGH[x_setting]
    } else {
        VANILLA_VERTICAL_ENTRANCE_X_HIGH[x_setting]
    };
    (
        u16::from(x_high) * 0x100 + u16::from(VANILLA_ENTRANCE_X_LOW[x_setting]),
        screen * 0x100 + u16::from(VANILLA_ENTRANCE_Y_LOW[y_setting]),
    )
}

pub(super) fn nearest_selector(target: u16, values: &[u16]) -> u8 {
    values
        .iter()
        .enumerate()
        .min_by_key(|(index, value)| (target.abs_diff(**value), *index))
        .map_or(0, |(index, _)| u8::try_from(index).unwrap_or(0))
}

pub(super) fn main_entrance_at_marker(
    mut entrance: VanillaMainEntrance,
    x: u16,
    y: u16,
    vertical: bool,
    alternate_vertical_layout: bool,
) -> VanillaMainEntrance {
    let y_values = std::array::from_fn::<_, 16, _>(|index| {
        u16::from(VANILLA_ENTRANCE_Y_HIGH[index]) * 0x100 + u16::from(VANILLA_ENTRANCE_Y_LOW[index])
    });
    let (screen, x_target, y_target) = if vertical {
        (y / 0x100, x, y % 0x100)
    } else {
        (x / 0x100, x % 0x100, y)
    };
    let x_values = std::array::from_fn::<_, 8, _>(|index| {
        let high = if vertical {
            if alternate_vertical_layout {
                VANILLA_ALTERNATE_VERTICAL_ENTRANCE_X_HIGH[index]
            } else {
                VANILLA_VERTICAL_ENTRANCE_X_HIGH[index]
            }
        } else {
            0
        };
        u16::from(high) * 0x100 + u16::from(VANILLA_ENTRANCE_X_LOW[index])
    });
    let y_selector = if vertical {
        nearest_selector(y_target, &VANILLA_ENTRANCE_Y_LOW.map(u16::from))
    } else {
        nearest_selector(y_target, &y_values)
    };
    entrance.position = entrance.position & 0xf0 | y_selector;
    entrance.vertical_settings =
        entrance.vertical_settings & 0xf8 | nearest_selector(x_target, &x_values);
    entrance.level_mode_and_screen = entrance.level_mode_and_screen & 0xc0
        | if vertical { 0x20 } else { 0 }
        | u8::try_from(screen.min(0x1f)).unwrap_or(0x1f);
    entrance
}

/// Returns the vanilla midway entrance marker. In an untouched SMW ROM, midway entrances share
/// the main entrance's X/Y and pose settings; the high nibble of `$05:D7A1` selects their screen.
/// This is the `DAT_00600246 >> 4` path in Lunar Magic 3.63's
/// `DrawPrimaryOrMidwayEntranceLabel` at `00452920`.
pub(crate) fn midway_entrance_marker_pixels(
    entrance: VanillaMainEntrance,
    vertical: bool,
    alternate_vertical_layout: bool,
) -> (u16, u16) {
    let screen = u16::from(entrance.screen_and_method >> 4);
    if vertical {
        vertical_entrance_marker_pixels(entrance, screen, alternate_vertical_layout)
    } else {
        horizontal_entrance_marker_pixels(entrance, screen)
    }
}

pub(crate) fn midway_entrance_label_pixels(
    entrance: VanillaMainEntrance,
    vertical: bool,
    alternate_vertical_layout: bool,
) -> (u16, u16) {
    let screen = u16::from(entrance.screen_and_method >> 4);
    let (x, y) = if vertical {
        vertical_entrance_marker_pixels(entrance, screen, alternate_vertical_layout)
    } else {
        horizontal_entrance_marker_pixels(entrance, screen)
    };
    let pose = entrance.vertical_settings >> 3 & 7;
    let label_clearance = if pose < 3 || pose == 5 { 18 } else { 24 };
    (x.saturating_add(label_clearance), y)
}

pub(crate) fn vertical_primary_entrance_label_pixels(
    entrance: VanillaMainEntrance,
    alternate_layout: bool,
) -> (u16, u16) {
    let (x, y) = vertical_primary_entrance_marker_pixels(entrance, alternate_layout);
    let pose = entrance.vertical_settings >> 3 & 7;
    let label_clearance = if pose < 3 || pose == 5 { 18 } else { 24 };
    (x.saturating_add(label_clearance), y)
}

pub(super) fn draw_primary_entrance_marker(
    painter: &egui::Painter,
    canvas: egui::Rect,
    cell_size: f32,
    texture: &egui::TextureHandle,
    entrance: VanillaMainEntrance,
    vertical: bool,
    alternate_vertical_layout: bool,
) {
    let (x, y) = if vertical {
        vertical_primary_entrance_marker_pixels(entrance, alternate_vertical_layout)
    } else {
        horizontal_primary_entrance_marker_pixels(entrance)
    };
    let scale = cell_size / 16.0;
    let target = egui::Rect::from_min_size(
        canvas.min + egui::vec2(f32::from(x) * scale, f32::from(y.saturating_add(2)) * scale),
        egui::vec2(16.0 * scale, 32.0 * scale),
    );
    painter.image(
        texture.id(),
        target,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_primary_entrance_label(
    painter: &egui::Painter,
    canvas: egui::Rect,
    cell_size: f32,
    level: u16,
    entrance: VanillaMainEntrance,
    vertical: bool,
    alternate_vertical_layout: bool,
    shared_with_midway: bool,
) {
    let (x, y) = if vertical {
        vertical_primary_entrance_label_pixels(entrance, alternate_vertical_layout)
    } else {
        horizontal_primary_entrance_label_pixels(entrance)
    };
    let scale = cell_size / 16.0;
    let position = canvas.min + egui::vec2(f32::from(x) * scale, f32::from(y) * scale);
    let font_size = (cell_size * 0.625).max(7.0);
    let galley = painter.layout_no_wrap(
        format!(
            "{}Entrance to level {level:X}",
            if shared_with_midway { ">" } else { "" }
        ),
        egui::FontId::monospace(font_size),
        egui::Color32::WHITE,
    );
    let background =
        egui::Rect::from_min_size(position, galley.size()).expand2(egui::vec2(1.0, 0.0));
    painter.rect_filled(
        background,
        0.0,
        egui::Color32::from_rgba_unmultiplied(0, 116, 44, 220),
    );
    painter.galley(position, galley, egui::Color32::WHITE);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_secondary_entrances(
    painter: &egui::Painter,
    canvas: egui::Rect,
    cell_size: f32,
    level: u16,
    exits: Option<&SecondaryExitTable>,
    referenced: Option<&[bool]>,
    texture: Option<&egui::TextureHandle>,
    vertical: bool,
    alternate_vertical_layout: bool,
) {
    let (Some(exits), Some(referenced)) = (exits, referenced) else {
        return;
    };
    for (index, exit) in visible_secondary_entrances(level, exits, referenced) {
        let (marker, label) =
            secondary_entrance_marker_and_label_pixels(exit, vertical, alternate_vertical_layout);
        if let Some(texture) = texture {
            draw_entrance_marker_at(painter, canvas, cell_size, texture, marker);
        }
        draw_entrance_label_at(
            painter,
            canvas,
            cell_size,
            label,
            format!("Secondary Entrance #{index:03X}"),
        );
    }
}

pub(super) fn visible_secondary_entrances(
    level: u16,
    exits: &SecondaryExitTable,
    referenced: &[bool],
) -> Vec<(usize, lm_level::SecondaryExit)> {
    exits
        .entries
        .iter()
        .copied()
        .enumerate()
        .filter(|(index, exit)| {
            secondary_entrance_destination(*index, *exit) == level
                && exit.x_and_overworld_flags & 0x80 == 0
                && referenced.get(*index).copied().unwrap_or(false)
                && (!matches!(level, 0x000 | 0x100) || !secondary_entrance_is_empty(*exit))
        })
        .collect()
}

pub(super) fn draw_midway_entrance(
    painter: &egui::Painter,
    canvas: egui::Rect,
    cell_size: f32,
    texture: Option<&egui::TextureHandle>,
    entrance: VanillaMainEntrance,
    vertical: bool,
    alternate_vertical_layout: bool,
) {
    let marker = midway_entrance_marker_pixels(entrance, vertical, alternate_vertical_layout);
    if let Some(texture) = texture {
        draw_entrance_marker_at(painter, canvas, cell_size, texture, marker);
    }
    draw_entrance_label_at(
        painter,
        canvas,
        cell_size,
        midway_entrance_label_pixels(entrance, vertical, alternate_vertical_layout),
        "Midway Entrance".into(),
    );
}

pub(super) fn draw_entrance_marker_at(
    painter: &egui::Painter,
    canvas: egui::Rect,
    cell_size: f32,
    texture: &egui::TextureHandle,
    (x, y): (u16, u16),
) {
    let scale = cell_size / 16.0;
    let target = egui::Rect::from_min_size(
        canvas.min + egui::vec2(f32::from(x) * scale, f32::from(y.saturating_add(2)) * scale),
        egui::vec2(16.0 * scale, 32.0 * scale),
    );
    painter.image(
        texture.id(),
        target,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
}

pub(super) fn draw_entrance_label_at(
    painter: &egui::Painter,
    canvas: egui::Rect,
    cell_size: f32,
    (x, y): (u16, u16),
    text: String,
) {
    let scale = cell_size / 16.0;
    let position = canvas.min + egui::vec2(f32::from(x) * scale, f32::from(y) * scale);
    let font_size = (cell_size * 0.625).max(7.0);
    let galley = painter.layout_no_wrap(
        text,
        egui::FontId::monospace(font_size),
        egui::Color32::WHITE,
    );
    let background =
        egui::Rect::from_min_size(position, galley.size()).expand2(egui::vec2(1.0, 0.0));
    painter.rect_filled(
        background,
        0.0,
        egui::Color32::from_rgba_unmultiplied(0, 116, 44, 220),
    );
    painter.galley(position, galley, egui::Color32::WHITE);
}

pub(super) fn draw_primary_entrance_position_warning(
    painter: &egui::Painter,
    canvas: egui::Rect,
    cell_size: f32,
    entrance: VanillaMainEntrance,
    vertical: bool,
) {
    // RenderConfiguredLevelEntrance at 004cc660 emits this warning when a vertical level still
    // has the entrance-positioning bit disabled. Its first label starts one tile right and
    // twenty pixels below the entrance's world anchor.
    if !vertical || entrance.level_mode_and_screen & 0x20 != 0 {
        return;
    }
    let y_setting = usize::from(entrance.position & 0x0f);
    let marker_y = u16::from(VANILLA_ENTRANCE_Y_HIGH[y_setting]) * 0x100
        + u16::from(VANILLA_ENTRANCE_Y_LOW[y_setting]);
    let scale = cell_size / 16.0;
    let position =
        canvas.min + egui::vec2(32.0 * scale, f32::from(marker_y.saturating_add(20)) * scale);
    let font_size = (cell_size * 0.625).max(7.0);
    let line_height = font_size + 1.0;
    for (line, offset) in [
        ("Warning:Turn on vertical", 0.0),
        ("entrance positioning!!", line_height),
    ] {
        let line_position = position + egui::vec2(0.0, offset);
        let galley = painter.layout_no_wrap(
            line.to_owned(),
            egui::FontId::monospace(font_size),
            egui::Color32::WHITE,
        );
        painter.rect_filled(
            egui::Rect::from_min_size(line_position, galley.size()),
            0.0,
            egui::Color32::from_rgb(0, 0, 128),
        );
        painter.galley(line_position, galley, egui::Color32::WHITE);
    }
}

pub(super) const fn presented_sprite_minor(placement: lm_level::NativeSpritePlacement) -> u16 {
    placement.minor
}

pub(super) const fn presented_sprite_tile_coordinates(
    placement: lm_level::NativeSpritePlacement,
    vertical: bool,
) -> (u16, u16) {
    if vertical {
        (presented_sprite_minor(placement), placement.major)
    } else {
        (placement.major, presented_sprite_minor(placement))
    }
}

pub(super) fn object_placement_at_canvas_position(
    position: egui::Pos2,
    canvas: egui::Rect,
    cell: f32,
    vertical: bool,
) -> Option<(u16, ObjectCoordinateNibbles, bool)> {
    if !canvas.contains(position) || !cell.is_finite() || cell <= 0.0 {
        return None;
    }
    let column = ((position.x - canvas.left()) / cell).floor();
    let row = ((position.y - canvas.top()) / cell).floor();
    if !(0.0..=f32::from(u16::MAX)).contains(&column) || !(0.0..=f32::from(u16::MAX)).contains(&row)
    {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (major, minor) = if vertical {
        (row as u16, column as u16)
    } else {
        (column as u16, row as u16)
    };
    let screen = major / 16;
    if screen >= 32 || minor >= level_minor_tile_limit(vertical) {
        return None;
    }
    let (first, second) = if vertical {
        (
            u8::try_from(major % 16).ok()?,
            u8::try_from(minor % 16).ok()?,
        )
    } else {
        (
            u8::try_from(minor % 16).ok()?,
            u8::try_from(major % 16).ok()?,
        )
    };
    Some((
        screen,
        ObjectCoordinateNibbles { first, second },
        minor >= 16,
    ))
}

pub(super) fn object_native_position_at_canvas(
    position: egui::Pos2,
    canvas: egui::Rect,
    cell: f32,
    vertical: bool,
) -> Option<(i32, i32)> {
    if !canvas.contains(position) || !cell.is_finite() || cell <= 0.0 {
        return None;
    }
    let column = ((position.x - canvas.left()) / cell).floor();
    let row = ((position.y - canvas.top()) / cell).floor();
    let (major, minor) = if vertical {
        (row, column)
    } else {
        (column, row)
    };
    if !(0.0..512.0).contains(&major)
        || !(0.0..f32::from(level_minor_tile_limit(vertical))).contains(&minor)
    {
        return None;
    }
    #[allow(clippy::cast_possible_truncation)]
    Some((major as i32, minor as i32))
}

pub(super) fn object_group_anchor(
    stream: &lm_level::ObjectStream,
    selected: &[usize],
) -> Option<(i32, i32)> {
    stream
        .native_placements()
        .into_iter()
        .filter(|placement| selected.contains(&placement.record_index))
        .min_by_key(|placement| u16::from(placement.minor).saturating_add(placement.major))
        .map(|placement| (i32::from(placement.major), i32::from(placement.minor)))
}

pub(super) fn sprite_group_anchor(
    stream: &lm_level::NativeSpriteStream,
    selected: &[usize],
) -> Option<(i32, i32)> {
    stream
        .native_placements()
        .into_iter()
        .filter(|placement| selected.contains(&placement.token_index))
        .min_by_key(|placement| placement.major.saturating_add(placement.minor))
        .map(|placement| (i32::from(placement.major), i32::from(placement.minor)))
}

pub(super) fn nearest_valid_group_delta(
    positions: &[(i32, i32)],
    requested_major: i32,
    requested_minor: i32,
    major_limit: i32,
    minor_limit: i32,
) -> Option<(i32, i32)> {
    let valid = |(major, minor): (i32, i32), major_delta: i32, minor_delta: i32| {
        (0..major_limit).contains(&(major + major_delta))
            && (0..minor_limit).contains(&(minor + minor_delta))
    };
    if positions
        .iter()
        .copied()
        .all(|position| valid(position, requested_major, requested_minor))
    {
        return Some((requested_major, requested_minor));
    }

    let mut major_delta = requested_major;
    let mut minor_delta = requested_minor;
    loop {
        let offending = positions
            .iter()
            .copied()
            .find(|position| !valid(*position, major_delta, minor_delta))?;
        let major_step = if major_delta < 0 { 1 } else { -1 };
        let minor_step = if minor_delta < 0 { 1 } else { -1 };
        let mut candidate_minor = minor_delta;
        let mut corrected = None;
        while candidate_minor != minor_step {
            let mut candidate_major = major_delta;
            while candidate_major != major_step {
                if (candidate_major != 0 || candidate_minor != 0)
                    && valid(offending, candidate_major, candidate_minor)
                {
                    corrected = Some((candidate_major, candidate_minor));
                    break;
                }
                candidate_major += major_step;
            }
            if corrected.is_some() {
                break;
            }
            candidate_minor += minor_step;
        }
        let corrected = corrected?;
        major_delta = corrected.0;
        minor_delta = corrected.1;
        if positions
            .iter()
            .copied()
            .all(|position| valid(position, major_delta, minor_delta))
        {
            return Some((major_delta, minor_delta));
        }
    }
}

pub(super) fn layer2_tile_at_canvas_position(
    position: egui::Pos2,
    canvas: egui::Rect,
    cell: f32,
) -> Option<usize> {
    if !canvas.contains(position) || !cell.is_finite() || cell <= 0.0 {
        return None;
    }
    let x = ((position.x - canvas.left()) / cell).floor();
    let y = ((position.y - canvas.top()) / cell).floor();
    if !(0.0..32.0).contains(&x) || !(0.0..32.0).contains(&y) {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    lm_level::native_layer2_tilemap_index(x as usize, y as usize)
}

pub(super) fn layer2_hovered_canvas_cell(
    position: Option<egui::Pos2>,
    canvas: egui::Rect,
    cell: f32,
    highlight_enabled: bool,
    editing_enabled: bool,
) -> Option<(usize, usize)> {
    if !highlight_enabled || !editing_enabled {
        return None;
    }
    layer2_tile_at_canvas_position(position?, canvas, cell).and_then(layer2_canvas_coordinates)
}

pub(super) fn layer2_canvas_coordinates(index: usize) -> Option<(usize, usize)> {
    if index >= 32 * 32 {
        return None;
    }
    let plane = index / (16 * 32);
    let within_plane = index % (16 * 32);
    Some((plane * 16 + within_plane % 16, within_plane / 16))
}

pub(super) fn draw_map16_atlas_tile(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    target: egui::Rect,
    tile: u16,
) {
    draw_map16_atlas_tile_tinted(painter, texture, target, tile, egui::Color32::WHITE);
}

pub(super) fn draw_map16_atlas_tile_for_tileset(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    target: egui::Rect,
    tile: u16,
    object_tileset: u8,
) {
    // RenderMap16TileToPixelBuffer @ $0044EAF0 applies the half-alpha path only
    // to tiles $027-$02A in the underground object family. The same Map16 IDs
    // are ordinary opaque artwork in other families.
    draw_map16_atlas_tile_tinted(
        painter,
        texture,
        target,
        tile,
        vanilla_map16_atlas_tint(object_tileset, tile),
    );
}

pub(super) const fn vanilla_map16_atlas_tint(object_tileset: u8, tile: u16) -> egui::Color32 {
    if object_tileset == 4 && tile >= 0x027 && tile <= 0x02a {
        egui::Color32::from_rgba_premultiplied(127, 127, 127, 128)
    } else {
        egui::Color32::WHITE
    }
}

pub(super) fn draw_map16_atlas_tile_tinted(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    target: egui::Rect,
    tile: u16,
    tint: egui::Color32,
) {
    painter.image(
        texture.id(),
        target,
        map16_atlas_uv(tile, false, false),
        tint,
    );
}

pub(super) fn draw_map16_atlas_word(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    target: egui::Rect,
    word: u16,
    tint: egui::Color32,
) {
    painter.image(
        texture.id(),
        target,
        map16_atlas_uv(word & 0x3fff, word & 0x4000 != 0, word & 0x8000 != 0),
        tint,
    );
}

pub(super) fn map16_atlas_uv(tile: u16, x_flip: bool, y_flip: bool) -> egui::Rect {
    let column = f32::from(tile % 32);
    let row = f32::from(tile / 32);
    let (left, right) = if x_flip {
        ((column + 1.0) / 32.0, column / 32.0)
    } else {
        (column / 32.0, (column + 1.0) / 32.0)
    };
    let (top, bottom) = if y_flip {
        ((row + 1.0) / 16.0, row / 16.0)
    } else {
        (row / 16.0, (row + 1.0) / 16.0)
    };
    egui::Rect::from_min_max(egui::pos2(left, top), egui::pos2(right, bottom))
}

pub(super) fn canvas_background_color(backdrop: Option<lm_graphics::Bgr555>) -> egui::Color32 {
    backdrop.map_or_else(
        || egui::Color32::from_gray(20),
        |color| {
            let color = color.to_rgb8();
            egui::Color32::from_rgb(color.red, color.green, color.blue)
        },
    )
}

#[derive(Default)]
pub(super) struct CanvasModel {
    pub(super) layer1_records: Vec<ObjectRecord>,
    pub(super) layer1_placements: Vec<lm_level::NativeObjectPlacement>,
    pub(super) layer2_records: Vec<ObjectRecord>,
    pub(super) layer2_placements: Vec<lm_level::NativeObjectPlacement>,
    pub(super) layer2_tilemap: Vec<u16>,
    pub(super) sprite_placements: Vec<lm_level::NativeSpritePlacement>,
}

pub(super) fn trailing_level_setting_control_indices(
    records: &[ObjectRecord],
) -> std::ops::Range<usize> {
    let mut start = records.len();
    let mut phase = 0_u8;
    while start > 0 {
        let command = records[start - 1].command_id();
        match (phase, command) {
            (0, 0x28) => start -= 1,
            (0, 0x26) => {
                phase = 1;
                start -= 1;
            }
            (1, 0x26) => start -= 1,
            _ => break,
        }
    }
    start..records.len()
}

pub(super) fn visual_level_object_stream(records: &[ObjectRecord]) -> lm_level::ObjectStream {
    let ignored = trailing_level_setting_control_indices(records);
    lm_level::ObjectStream {
        records: records
            .iter()
            .enumerate()
            .map(|(index, record)| {
                if ignored.contains(&index) {
                    ObjectRecord::new(vec![0, 0, 0]).expect("canonical nonvisual control")
                } else {
                    record.clone()
                }
            })
            .collect(),
    }
}

pub(super) fn visual_level_object_placements(
    stream: &lm_level::ObjectStream,
    vertical: bool,
) -> Vec<lm_level::NativeObjectPlacement> {
    let ignored = trailing_level_setting_control_indices(&stream.records);
    stream
        .native_placements_for_orientation(vertical)
        .into_iter()
        .filter(|placement| !ignored.contains(&placement.record_index))
        .collect()
}

#[derive(Clone, Copy)]
pub(super) struct Map16Summary {
    pub(super) foreground_files: [usize; 4],
    pub(super) background_files: [usize; 4],
    pub(super) sprite_files: [usize; 4],
    pub(super) common_tiles: usize,
    pub(super) tileset_tiles: usize,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_layer2_tilemap(
    painter: &egui::Painter,
    target: egui::Rect,
    cell_size: f32,
    tilemap: &[u16],
    map16_texture: Option<&egui::TextureHandle>,
    map16_texture_variants: Option<&[egui::TextureHandle]>,
    background_map16_texture: Option<&egui::TextureHandle>,
    background_plane_texture: Option<&egui::TextureHandle>,
    foreground_texture: Option<&egui::TextureHandle>,
    custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
    object_tileset: u8,
    entrance: VanillaMainEntrance,
    major_tiles: u16,
    minor_tiles: u16,
    vertical: bool,
    game_camera: Option<(u16, u16)>,
    background_512_height: bool,
    outline_texture: Option<&egui::TextureHandle>,
    surface_outline: bool,
    line_guide_outline: bool,
) {
    if let (Some(texture), Some(camera)) = (background_plane_texture, game_camera) {
        draw_wrapped_background_viewport(
            painter,
            target,
            cell_size,
            texture,
            entrance,
            camera,
            background_512_height,
        );
        return;
    }
    let (columns, rows) = if vertical {
        (usize::from(minor_tiles), usize::from(major_tiles))
    } else {
        (usize::from(major_tiles), usize::from(minor_tiles))
    };
    for y in 0..rows {
        for x in 0..columns {
            let shared_background = background_map16_texture.is_some();
            let (background_x, background_y) = if shared_background {
                game_camera.map_or_else(
                    || vanilla_shared_background_coordinates(x, y, entrance),
                    |camera| {
                        vanilla_game_background_coordinates(
                            x,
                            y,
                            entrance,
                            camera,
                            background_512_height,
                        )
                    },
                )
            } else {
                (x, y)
            };
            let Some(&word) =
                presented_layer2_tilemap_index(background_x, background_y, shared_background)
                    .and_then(|index| tilemap.get(index))
            else {
                continue;
            };
            let tile = word & 0x3fff;
            let x_offset = native_canvas_tile_offset(x, cell_size);
            let y_offset = native_canvas_tile_offset(y, cell_size);
            let cell = egui::Rect::from_min_size(
                target.min + egui::vec2(x_offset, y_offset),
                egui::vec2(cell_size, cell_size),
            );
            let definition = match custom_map16 {
                Some(lm_app::NativeMap16SidecarDocument::M16(sidecar)) => {
                    sidecar.tile(usize::from(tile))
                }
                Some(lm_app::NativeMap16SidecarDocument::S16(_)) | None => None,
            };
            if let (Some(definition), Some(texture)) = (definition, foreground_texture) {
                draw_custom_map16_tile_with_outer_flips(
                    painter,
                    texture,
                    cell,
                    definition,
                    word & 0x4000 != 0,
                    word & 0x8000 != 0,
                );
            } else if background_map16_texture.is_some()
                && tile < 0x200
                && let Some(texture) = background_map16_texture
            {
                draw_map16_atlas_word(painter, texture, cell, word, egui::Color32::WHITE);
            } else if tile < 0x200
                && let Some(texture) = map16_texture_variants
                    .and_then(|textures| textures.get(map16_screen_variant(x, y, vertical)))
                    .or(map16_texture)
            {
                draw_map16_atlas_word(
                    painter,
                    texture,
                    cell,
                    word,
                    vanilla_map16_atlas_tint(object_tileset, tile),
                );
            }
            draw_map16_outline_tile(
                painter,
                outline_texture,
                cell,
                tile,
                object_tileset,
                custom_map16,
                surface_outline,
                line_guide_outline,
            );
        }
    }
}

pub(super) fn native_canvas_tile_offset(tile: usize, cell_size: f32) -> f32 {
    f32::from(u16::try_from(tile).expect("native level canvas coordinate fits u16")) * cell_size
}

pub(super) fn draw_wrapped_background_viewport(
    painter: &egui::Painter,
    world: egui::Rect,
    cell_size: f32,
    texture: &egui::TextureHandle,
    entrance: VanillaMainEntrance,
    camera: (u16, u16),
    background_512_height: bool,
) {
    const PLANE_WIDTH_PIXELS: i32 = 512;
    let layer1_camera = (i32::from(camera.0) * 16, i32::from(camera.1) * 16);
    let (source_x, source_y) = vanilla_layer2_camera_pixels(entrance, layer1_camera);
    let plane_height_pixels = background_plane_height_pixels(background_512_height);
    let viewport_min = world.min
        + egui::vec2(
            f32::from(camera.0) * cell_size,
            f32::from(camera.1) * cell_size,
        );
    let visible = painter.clip_rect().intersect(world);
    if !visible.is_positive() {
        return;
    }
    let pixels_per_screen_pixel = cell_size / 16.0;
    let (output_x_range, output_y_range) =
        background_output_pixel_bounds(visible, viewport_min, pixels_per_screen_pixel);
    let mut output_y = output_y_range.start;
    while output_y < output_y_range.end {
        let plane_y = (source_y + output_y).rem_euclid(plane_height_pixels);
        let rows = (plane_height_pixels - plane_y).min(output_y_range.end - output_y);
        let mut output_x = output_x_range.start;
        while output_x < output_x_range.end {
            let plane_x = (source_x + output_x).rem_euclid(PLANE_WIDTH_PIXELS);
            let columns = (PLANE_WIDTH_PIXELS - plane_x).min(output_x_range.end - output_x);
            let target = egui::Rect::from_min_size(
                viewport_min
                    + egui::vec2(
                        screen_pixels_f32(output_x) * cell_size / 16.0,
                        screen_pixels_f32(output_y) * cell_size / 16.0,
                    ),
                egui::vec2(
                    screen_pixels_f32(columns) * cell_size / 16.0,
                    screen_pixels_f32(rows) * cell_size / 16.0,
                ),
            );
            let uv = egui::Rect::from_min_max(
                egui::pos2(
                    screen_pixels_f32(plane_x) / 512.0,
                    screen_pixels_f32(plane_y) / 512.0,
                ),
                egui::pos2(
                    screen_pixels_f32(plane_x + columns) / 512.0,
                    screen_pixels_f32(plane_y + rows) / 512.0,
                ),
            );
            painter.image(texture.id(), target, uv, egui::Color32::WHITE);
            output_x += columns;
        }
        output_y += rows;
    }
}

pub(super) fn background_output_pixel_bounds(
    visible: egui::Rect,
    viewport_min: egui::Pos2,
    scale: f32,
) -> (std::ops::Range<i32>, std::ops::Range<i32>) {
    let scale = scale.max(f32::EPSILON);
    let bounds = |minimum: f32, maximum: f32, origin: f32| {
        (((minimum - origin) / scale).floor() as i32)..(((maximum - origin) / scale).ceil() as i32)
    };
    (
        bounds(visible.min.x, visible.max.x, viewport_min.x),
        bounds(visible.min.y, visible.max.y, viewport_min.y),
    )
}

pub(super) const fn background_plane_height_pixels(background_512_height: bool) -> i32 {
    if background_512_height { 512 } else { 432 }
}

pub(super) const fn overlay_opacity(translucent: bool) -> f32 {
    if translucent { 0.5 } else { 1.0 }
}

pub(super) fn live_frame_tint(translucent: bool) -> egui::Color32 {
    if translucent {
        egui::Color32::from_white_alpha(128)
    } else {
        egui::Color32::WHITE
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_layer3_editor_or_viewport(
    painter: &egui::Painter,
    world: egui::Rect,
    cell_size: f32,
    texture: &egui::TextureHandle,
    position: (i16, i16),
    camera: (u16, u16),
    major_tiles: u16,
    minor_tiles: u16,
    vertical: bool,
    single_viewport: bool,
) {
    if single_viewport {
        draw_wrapped_layer3_region(
            painter,
            world,
            cell_size,
            texture,
            position,
            camera,
            (256, 224),
        );
        return;
    }
    let (width, height) = if vertical {
        (minor_tiles, major_tiles)
    } else {
        (major_tiles, minor_tiles)
    };
    let pixel_scale = cell_size / 16.0;
    let world_width = i32::from(width) * 16;
    let world_height = i32::from(height) * 16;
    let plane_pixels = i32::try_from(texture.size()[0]).unwrap_or(512);
    // RenderLayer3TilemapCellAtCoordinates @ $004502C0 masks coordinates into Lunar Magic's
    // active BG3 plane while traversing vertical editor worlds. Horizontal editors retain the
    // native single Y origin; normalizing a negative position backward by 512 pixels leaks the
    // plane's tail into the top of levels such as $127.
    let target_y_origins = layer3_plane_y_origins(position.1, world_height, vertical, plane_pixels);
    for target_y in target_y_origins {
        for target_x in repeating_layer3_plane_origins(position.0, world_width, plane_pixels) {
            let target = egui::Rect::from_min_size(
                world.min
                    + egui::vec2(
                        screen_pixels_f32(target_x) * pixel_scale,
                        screen_pixels_f32(target_y) * pixel_scale,
                    ),
                egui::vec2(
                    screen_pixels_f32(plane_pixels) * pixel_scale,
                    screen_pixels_f32(plane_pixels) * pixel_scale,
                ),
            );
            painter.image(
                texture.id(),
                target,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
    }
}

pub(super) fn repeating_layer3_plane_origins(
    position: i16,
    world_extent: i32,
    plane_pixels: i32,
) -> Vec<i32> {
    let mut origin = -i32::from(position);
    while origin > 0 {
        origin -= plane_pixels;
    }
    while origin + plane_pixels <= 0 {
        origin += plane_pixels;
    }
    let mut origins = Vec::new();
    while origin < world_extent {
        origins.push(origin);
        origin += plane_pixels;
    }
    origins
}

pub(super) fn layer3_plane_y_origins(
    position: i16,
    world_extent: i32,
    vertical: bool,
    plane_pixels: i32,
) -> Vec<i32> {
    if vertical {
        repeating_layer3_plane_origins(position, world_extent, plane_pixels)
    } else {
        vec![-i32::from(position)]
    }
}

pub(super) fn draw_wrapped_layer3_region(
    painter: &egui::Painter,
    world: egui::Rect,
    cell_size: f32,
    texture: &egui::TextureHandle,
    position: (i16, i16),
    camera: (u16, u16),
    view_pixels: (i32, i32),
) {
    let plane_pixels = i32::try_from(texture.size()[0]).unwrap_or(512);
    let viewport = egui::Rect::from_min_size(
        world.min
            + egui::vec2(
                f32::from(camera.0) * cell_size,
                f32::from(camera.1) * cell_size,
            ),
        egui::vec2(
            screen_pixels_f32(view_pixels.0) * cell_size / 16.0,
            screen_pixels_f32(view_pixels.1) * cell_size / 16.0,
        ),
    );
    let pixel_scale = cell_size / 16.0;
    let source_x = i32::from(position.0).rem_euclid(plane_pixels);
    let source_y = i32::from(position.1).rem_euclid(plane_pixels);
    let mut output_y = 0;
    while output_y < view_pixels.1 {
        let plane_y = (source_y + output_y).rem_euclid(plane_pixels);
        let rows = (plane_pixels - plane_y).min(view_pixels.1 - output_y);
        let mut output_x = 0;
        while output_x < view_pixels.0 {
            let plane_x = (source_x + output_x).rem_euclid(plane_pixels);
            let columns = (plane_pixels - plane_x).min(view_pixels.0 - output_x);
            let pixels = |value| f32::from(u16::try_from(value).unwrap_or_default());
            let plane_extent = pixels(plane_pixels);
            let target = egui::Rect::from_min_size(
                viewport.min
                    + egui::vec2(
                        pixels(output_x) * pixel_scale,
                        pixels(output_y) * pixel_scale,
                    ),
                egui::vec2(pixels(columns) * pixel_scale, pixels(rows) * pixel_scale),
            );
            let uv = egui::Rect::from_min_max(
                egui::pos2(
                    pixels(plane_x) / plane_extent,
                    pixels(plane_y) / plane_extent,
                ),
                egui::pos2(
                    pixels(plane_x + columns) / plane_extent,
                    pixels(plane_y + rows) / plane_extent,
                ),
            );
            painter.image(texture.id(), target, uv, egui::Color32::WHITE);
            output_x += columns;
        }
        output_y += rows;
    }
}

pub(super) fn vanilla_game_background_coordinates(
    layer1_x: usize,
    layer1_y: usize,
    entrance: VanillaMainEntrance,
    camera: (u16, u16),
    background_512_height: bool,
) -> (usize, usize) {
    let setting = usize::from(entrance.position >> 4);
    let camera_x = usize::from(camera.0);
    let camera_y = usize::from(camera.1);
    let initial_layer1_y =
        usize::from(VANILLA_INITIAL_LAYER1_Y[usize::from((entrance.screen_and_method >> 2) & 3)])
            / 16;
    let initial_layer2_y =
        usize::from(VANILLA_INITIAL_LAYER2_Y[usize::from(entrance.screen_and_method & 3)]) / 16;
    let layer2_camera_x = scale_layer2_camera(camera_x, VANILLA_LAYER2_HORIZONTAL_SCROLL[setting]);
    let vertical_scroll = VANILLA_LAYER2_VERTICAL_SCROLL[setting];
    let layer2_camera_y = i64::try_from(initial_layer2_y).unwrap_or_default()
        + i64::try_from(scale_layer2_camera(camera_y, vertical_scroll)).unwrap_or_default()
        - i64::try_from(scale_layer2_camera(initial_layer1_y, vertical_scroll)).unwrap_or_default();

    let source_x = i64::try_from(layer2_camera_x).unwrap_or_default()
        + i64::try_from(layer1_x).unwrap_or_default()
        - i64::try_from(camera_x).unwrap_or_default();
    let source_y = layer2_camera_y + i64::try_from(layer1_y).unwrap_or_default()
        - i64::try_from(camera_y).unwrap_or_default();
    (
        usize::try_from(source_x.rem_euclid(32)).unwrap_or_default(),
        usize::try_from(source_y.rem_euclid(if background_512_height { 32 } else { 27 }))
            .unwrap_or_default(),
    )
}

pub(super) fn vanilla_layer2_camera_pixels(
    entrance: VanillaMainEntrance,
    layer1_camera: (i32, i32),
) -> (i32, i32) {
    let setting = usize::from(entrance.position >> 4);
    let horizontal = VANILLA_LAYER2_HORIZONTAL_SCROLL[setting];
    let layer2_x = match horizontal {
        0 => 0,
        1 => layer1_camera.0,
        _ => layer1_camera.0 / 2,
    };
    let vertical = VANILLA_LAYER2_VERTICAL_SCROLL[setting];
    let initial_layer1 =
        i32::from(VANILLA_INITIAL_LAYER1_Y[usize::from((entrance.screen_and_method >> 2) & 3)]);
    let initial_layer2 =
        i32::from(VANILLA_INITIAL_LAYER2_Y[usize::from(entrance.screen_and_method & 3)]);
    let layer2_y = match vertical {
        0 => initial_layer2,
        1 => initial_layer2 - initial_layer1 + layer1_camera.1,
        2 => initial_layer2 - initial_layer1 / 2 + layer1_camera.1 / 2,
        // GameMode11_LoadSublevel initializes setting 3 relative to L1/8,
        // while HandleStandardLevelCameraScroll subsequently applies L1/32.
        _ => initial_layer2 - initial_layer1 / 8 + layer1_camera.1 / 32,
    };
    (layer2_x, layer2_y)
}

pub(super) fn screen_pixels_f32(value: i32) -> f32 {
    f32::from(
        i16::try_from(value)
            .expect("SMW layer planes and level-camera coordinates fit signed 16-bit pixels"),
    )
}

pub(super) const fn scale_layer2_camera(position: usize, scroll_setting: u8) -> usize {
    match scroll_setting {
        0 => 0,
        1 => position,
        2 => position / 2,
        _ => position / 32,
    }
}

pub(super) fn presented_layer2_tilemap_index(
    x: usize,
    y: usize,
    _shared_background: bool,
) -> Option<usize> {
    lm_level::native_layer2_tilemap_index(x % 32, y % 32)
}

pub(super) fn vanilla_shared_background_coordinates(
    layer1_x: usize,
    layer1_y: usize,
    _entrance: VanillaMainEntrance,
) -> (usize, usize) {
    // Lunar Magic's active editor compositor indexes the materialized 32×32 background plane
    // directly. Entrance-relative scroll rates belong only to the separate game-camera preview.
    (layer1_x, layer1_y)
}

pub(super) const fn native_object_cache_minor_tiles(
    canvas_minor_tiles: u16,
    vertical: bool,
) -> u16 {
    let native_minor_tiles = level_minor_tile_limit(vertical);
    if canvas_minor_tiles < native_minor_tiles {
        canvas_minor_tiles
    } else {
        native_minor_tiles
    }
}

pub(super) const fn level_minor_tile_limit(vertical: bool) -> u16 {
    if vertical {
        VERTICAL_LEVEL_MINOR_TILES
    } else {
        NATIVE_LEVEL_MINOR_TILES
    }
}

pub(super) fn fatal_object_correction_edits(
    controller: &LevelController,
    map: &lm_profile::SmwUsV1StandardObjectDefinitionMap,
) -> Result<Vec<ObjectEdit>, String> {
    let tileset = controller.level().layer1.header.object_tileset();
    let family = match lm_profile::smw_us_v1_object_family(tileset) {
        lm_profile::VanillaObjectFamily::Normal => 0,
        lm_profile::VanillaObjectFamily::Castle => 1,
        lm_profile::VanillaObjectFamily::Rope => 2,
        lm_profile::VanillaObjectFamily::Underground => 3,
        lm_profile::VanillaObjectFamily::GhostHouse => 4,
    };
    let handler_map = map
        .family(family)
        .ok_or_else(|| "fatal-error correction has no active object family".to_owned())?;
    let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
    lm_render::install_lunar_magic_shared_extended_objects(&mut definitions)
        .map_err(|error| error.to_string())?;
    lm_render::install_lunar_magic_tileset_extended_objects(&mut definitions, tileset)
        .map_err(|error| error.to_string())?;
    lm_render::install_lunar_magic_shared_standard_objects(&mut definitions)
        .map_err(|error| error.to_string())?;
    Ok(lm_render::lunar_magic_fatal_object_corrections(
        &controller.level().layer1.objects,
        &definitions,
        handler_map,
    )
    .into_iter()
    .map(|correction| {
        let record = &controller.level().layer1.objects.records[correction.record_index];
        if record.command_id() == correction.command_id {
            ObjectEdit::SetParameter {
                index: correction.record_index,
                parameter: correction.parameter,
            }
        } else {
            ObjectEdit::SetCommandId {
                index: correction.record_index,
                command_id: correction.command_id,
            }
        }
    })
    .collect())
}

#[derive(Clone, Copy)]
pub(super) struct OrderedObjectDraw<'a> {
    pub(super) texture: &'a egui::TextureHandle,
    pub(super) texture_variants: Option<&'a [egui::TextureHandle]>,
    pub(super) block_contents_texture: Option<&'a egui::TextureHandle>,
    pub(super) target: egui::Rect,
    pub(super) cell_size: f32,
    pub(super) major_tiles: u16,
    pub(super) minor_tiles: u16,
    pub(super) vertical: bool,
    pub(super) records: &'a [ObjectRecord],
    pub(super) placements: &'a [lm_level::NativeObjectPlacement],
    pub(super) handler_map: Option<&'a [u8; 64]>,
    pub(super) metadata: Option<&'a lm_level::OscResolvedTable>,
    pub(super) variant: u8,
    pub(super) object_tileset: u8,
    pub(super) level_mode: u8,
    pub(super) custom_map16: Option<&'a lm_app::NativeMap16SidecarDocument>,
    pub(super) foreground_texture: Option<&'a egui::TextureHandle>,
    pub(super) outline_texture: Option<&'a egui::TextureHandle>,
    pub(super) surface_outline: bool,
    pub(super) line_guide_outline: bool,
    pub(super) switch_view_state: lm_render::LunarMagicSwitchViewState,
    pub(super) conditional_view_state: lm_render::LunarMagicConditionalViewState,
    pub(super) blue_pow_active: bool,
}

pub(super) fn draw_canvas_caption(ui: &mut egui::Ui, vertical: bool) {
    ui.label(format!(
        "Screen-aware {} layout: recovered object and sprite artwork; red markers identify missing custom displays, while native empty handlers remain artwork-free; stronger lines mark screen boundaries.",
        if vertical { "vertical" } else { "horizontal" }
    ));
}

#[allow(clippy::too_many_lines)]
pub(super) fn draw_ordered_object_tiles(
    painter: &egui::Painter,
    request: OrderedObjectDraw<'_>,
) -> HashMap<usize, egui::Rect> {
    let record_limit = visual_smoke_editor_object_limit()
        .unwrap_or(request.records.len())
        .min(request.records.len());
    let mut artwork_bounds = HashMap::new();
    let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
    if lm_render::install_lunar_magic_shared_extended_objects(&mut definitions).is_err()
        || lm_render::install_lunar_magic_tileset_extended_objects(
            &mut definitions,
            request.object_tileset,
        )
        .is_err()
        || lm_render::install_lunar_magic_shared_standard_objects(&mut definitions).is_err()
        || definitions
            .apply_lunar_magic_switch_view_state(request.switch_view_state)
            .is_err()
    {
        return artwork_bounds;
    }
    let layout = lm_render::NativeLevelMap16Layout {
        width: if request.vertical {
            usize::from(request.minor_tiles)
        } else {
            usize::from(request.major_tiles)
        },
        height: if request.vertical {
            usize::from(request.major_tiles)
        } else {
            usize::from(request.minor_tiles)
        },
        page_stride: 0x1b0,
        base_cell: 0,
        vertical: request.vertical,
    };
    let has_custom_displays = request.placements.iter().any(|placement| {
        request
            .records
            .get(placement.record_index)
            .is_some_and(|record| {
                request.metadata.is_some_and(|metadata| {
                    resolved_custom_object_parts(record, metadata, request.variant).is_some()
                })
            })
    });
    let has_direct_map16 = request.records[..record_limit]
        .iter()
        .any(|record| record.direct_map16_fields().is_some());
    let shared_standard_cache = if has_custom_displays || has_direct_map16 {
        false
    } else {
        request.handler_map.is_some_and(|handler_map| {
            let stream = visual_level_object_stream(&request.records[..record_limit]);
            lm_render::render_mapped_standard_object_stream(
                &stream,
                &definitions,
                handler_map,
                layout,
                VANILLA_EMPTY_MAP16_TILE,
            )
            .is_ok_and(|report| {
                draw_standard_object_cache(painter, request, layout, &report.cache);
                true
            })
        })
    };
    for placement in request.placements {
        if placement.record_index >= record_limit {
            continue;
        }
        let Some(record) = request.records.get(placement.record_index) else {
            continue;
        };
        if let Some(parts) = request
            .metadata
            .and_then(|metadata| resolved_custom_object_parts(record, metadata, request.variant))
        {
            draw_custom_object_parts(painter, request, *placement, &parts);
            let encoded = encoded_object_rect(
                request.target,
                *placement,
                request.vertical,
                request.cell_size,
            );
            let (tile_x, tile_y) = placement.tile_coordinates(request.vertical);
            let origin = request.target.min
                + egui::vec2(
                    f32::from(tile_x) * request.cell_size,
                    f32::from(tile_y) * request.cell_size,
                );
            artwork_bounds.insert(
                placement.record_index,
                custom_object_display_rect(encoded, origin, &parts, request.cell_size),
            );
            continue;
        }
        let Some(handler_map) = request.handler_map else {
            continue;
        };
        let Ok(Some(cache)) = lm_render::render_mapped_standard_object_placement_with_view_state(
            record,
            *placement,
            &definitions,
            handler_map,
            layout,
            VANILLA_EMPTY_MAP16_TILE,
            request.conditional_view_state,
        ) else {
            continue;
        };
        if !shared_standard_cache {
            draw_standard_object_cache(painter, request, layout, &cache);
        }
        artwork_bounds.insert(
            placement.record_index,
            standard_object_cache_display_rect(
                encoded_object_rect(
                    request.target,
                    *placement,
                    request.vertical,
                    request.cell_size,
                ),
                request.target,
                layout,
                &cache,
                request.cell_size,
            ),
        );
    }
    artwork_bounds
}

pub(super) fn draw_standard_object_cache(
    painter: &egui::Painter,
    request: OrderedObjectDraw<'_>,
    layout: lm_render::NativeLevelMap16Layout,
    cache: &lm_render::NativeLevelMap16Cache,
) {
    for y in 0..layout.height {
        for x in 0..layout.width {
            let index = lm_render::NativeLevelMap16Cache::cell_index(layout, x, y);
            let Some(&tile) = cache.cells().get(index) else {
                continue;
            };
            if !cache.was_written(index) {
                continue;
            }
            let Ok(tile_x) = u16::try_from(x) else {
                continue;
            };
            let Ok(tile_y) = u16::try_from(y) else {
                continue;
            };
            let tile_rect = egui::Rect::from_min_size(
                request.target.min
                    + egui::vec2(
                        f32::from(tile_x) * request.cell_size,
                        f32::from(tile_y) * request.cell_size,
                    ),
                egui::vec2(request.cell_size, request.cell_size),
            );
            match map16_paint_source(tile, request.custom_map16) {
                Map16PaintSource::Base(tile) => {
                    draw_map16_atlas_tile_for_tileset(
                        painter,
                        map16_texture_for_cell(request, x, y),
                        tile_rect,
                        tile,
                        request.object_tileset,
                    );
                }
                Map16PaintSource::Custom(definition) => {
                    if let Some(texture) = request.foreground_texture {
                        draw_custom_map16_tile(painter, texture, tile_rect, definition);
                    } else {
                        draw_unresolved_map16_paint(painter, tile_rect, tile);
                    }
                }
                Map16PaintSource::Unresolved => {
                    draw_unresolved_map16_paint(painter, tile_rect, tile);
                }
            }
            if request.conditional_view_state.block_contents
                && let Some(texture) = request.block_contents_texture
            {
                let mapping = lm_level::lunar_magic_block_contents_mapping(
                    tile & 0x3fff,
                    index,
                    lm_level::DscDisplayContext {
                        first_feature_enabled: request.blue_pow_active,
                        first_feature_suppressed: false,
                        second_feature_enabled: request.conditional_view_state.on_off_switch_on,
                    },
                    request.level_mode,
                );
                if mapping != 0 {
                    draw_block_contents_overlay(painter, texture, tile_rect, mapping);
                }
            }
            draw_map16_outline(painter, request, tile_rect, tile);
        }
    }
}

pub(super) fn draw_block_contents_overlay(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    target: egui::Rect,
    mapping: u16,
) {
    let alpha = block_contents_overlay_alpha(mapping);
    let tint = egui::Color32::from_rgba_premultiplied(alpha - 1, alpha - 1, alpha - 1, alpha);
    let tile = mapping & 0x3fff;
    let column = f32::from(tile % 32);
    let row = f32::from(tile / 32);
    painter.image(
        texture.id(),
        target,
        egui::Rect::from_min_max(
            egui::pos2(column / 32.0, row / 32.0),
            egui::pos2((column + 1.0) / 32.0, (row + 1.0) / 32.0),
        ),
        tint,
    );
}

pub(super) const fn block_contents_overlay_alpha(mapping: u16) -> u8 {
    if mapping & 0x8000 != 0 { 128 } else { 192 }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_block_exit_warnings(
    painter: &egui::Painter,
    target: egui::Rect,
    cell_size: f32,
    major_tiles: u16,
    minor_tiles: u16,
    vertical: bool,
    records: &[ObjectRecord],
    placements: &[lm_level::NativeObjectPlacement],
    handler_map: Option<&[u8; 64]>,
    view_state: lm_render::LunarMagicConditionalViewState,
    level_mode: u8,
    object_tileset: u8,
) {
    let Some(handler_map) = handler_map else {
        return;
    };
    let layout = lm_render::NativeLevelMap16Layout {
        width: if vertical {
            usize::from(minor_tiles)
        } else {
            usize::from(major_tiles)
        },
        height: if vertical {
            usize::from(major_tiles)
        } else {
            usize::from(minor_tiles)
        },
        page_stride: 0x1b0,
        base_cell: 0,
        vertical,
    };
    let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
    if lm_render::install_lunar_magic_shared_extended_objects(&mut definitions).is_err()
        || lm_render::install_lunar_magic_tileset_extended_objects(&mut definitions, object_tileset)
            .is_err()
        || lm_render::install_lunar_magic_shared_standard_objects(&mut definitions).is_err()
    {
        return;
    }
    let mut cache = lm_render::NativeLevelMap16Cache::filled(VANILLA_EMPTY_MAP16_TILE);
    for placement in placements {
        let Some(record) = records.get(placement.record_index) else {
            continue;
        };
        let Ok(Some(rendered)) = lm_render::render_mapped_standard_object_placement_with_view_state(
            record,
            *placement,
            &definitions,
            handler_map,
            layout,
            VANILLA_EMPTY_MAP16_TILE,
            view_state,
        ) else {
            continue;
        };
        cache.overlay_written_cells(&rendered);
    }
    for (x, y) in block_exit_warning_cells(&cache, layout, level_mode) {
        let rect = egui::Rect::from_min_size(
            target.min
                + egui::vec2(
                    f32::from(u16::try_from(x).expect("native level width fits u16")) * cell_size,
                    f32::from(u16::try_from(y).expect("native level height fits u16")) * cell_size,
                ),
            egui::vec2(cell_size, cell_size),
        );
        draw_block_exit_outline(painter, rect);
    }
}

pub(super) fn block_exit_warning_cells(
    cache: &lm_render::NativeLevelMap16Cache,
    layout: lm_render::NativeLevelMap16Layout,
    level_mode: u8,
) -> Vec<(usize, usize)> {
    let mut cells = Vec::new();
    for y in 0..layout.height {
        for x in 0..layout.width {
            let index = lm_render::NativeLevelMap16Cache::cell_index(layout, x, y);
            if cache.was_written(index)
                && cache.cells().get(index).is_some_and(|tile| {
                    lm_level::lunar_magic_block_exit_marker(tile & 0x3fff, level_mode)
                })
            {
                cells.push((x, y));
            }
        }
    }
    cells
}

pub(super) fn draw_block_exit_outline(painter: &egui::Painter, rect: egui::Rect) {
    // DrawEditorSelectionOutline @ $00450B30 receives outer color 0 and inner color $FF0000.
    // For a 16×16 warning cell it writes black lines at offsets 0, 3, 12, and 15 and red lines at
    // offsets 1, 2, 13, and 14 on both axes. Scale those logical pixels with the canvas cell.
    let pixel = rect.width().min(rect.height()) / 16.0;
    for (offset, color) in block_exit_outline_stripes() {
        let offset = f32::from(offset) * pixel;
        let vertical = egui::Rect::from_min_size(
            rect.min + egui::vec2(offset, 0.0),
            egui::vec2(pixel, rect.height()),
        );
        let horizontal = egui::Rect::from_min_size(
            rect.min + egui::vec2(0.0, offset),
            egui::vec2(rect.width(), pixel),
        );
        painter.rect_filled(vertical, 0.0, color);
        painter.rect_filled(horizontal, 0.0, color);
    }
}

pub(super) const fn block_exit_outline_stripes() -> [(u8, egui::Color32); 8] {
    let black = egui::Color32::BLACK;
    let red = egui::Color32::from_rgb(255, 0, 0);
    [
        (0, black),
        (3, black),
        (12, black),
        (15, black),
        (1, red),
        (2, red),
        (13, red),
        (14, red),
    ]
}

pub(super) fn draw_map16_outline(
    painter: &egui::Painter,
    request: OrderedObjectDraw<'_>,
    target: egui::Rect,
    tile: u16,
) {
    draw_map16_outline_tile(
        painter,
        request.outline_texture,
        target,
        tile,
        request.object_tileset,
        request.custom_map16,
        request.surface_outline,
        request.line_guide_outline,
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_map16_outline_tile(
    painter: &egui::Painter,
    texture: Option<&egui::TextureHandle>,
    target: egui::Rect,
    tile: u16,
    object_tileset: u8,
    custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
    surface_outline: bool,
    line_guide_outline: bool,
) {
    let Some(texture) = texture else { return };
    let Some(glyph) = crate::level_outline::glyph_for_tile(
        tile,
        object_tileset,
        custom_map16,
        surface_outline,
        line_guide_outline,
    ) else {
        return;
    };
    const GLYPHS: f32 = 113.0;
    let left = f32::from(glyph) / GLYPHS;
    let right = (f32::from(glyph) + 1.0) / GLYPHS;
    painter.image(
        texture.id(),
        target,
        egui::Rect::from_min_max(egui::pos2(left, 0.0), egui::pos2(right, 1.0)),
        egui::Color32::WHITE,
    );
}

pub(super) fn map16_texture_for_cell<'a>(
    request: OrderedObjectDraw<'a>,
    x: usize,
    y: usize,
) -> &'a egui::TextureHandle {
    request
        .texture_variants
        .and_then(|textures| textures.get(map16_screen_variant(x, y, request.vertical)))
        .unwrap_or(request.texture)
}

pub(super) const fn map16_screen_variant(x: usize, y: usize, vertical: bool) -> usize {
    let major = if vertical { y } else { x };
    (major >> 4) & 3
}

pub(super) fn resolved_custom_object_parts(
    record: &ObjectRecord,
    metadata: &lm_level::OscResolvedTable,
    variant: u8,
) -> Option<Vec<lm_render::CustomObjectPreviewTile>> {
    let object = metadata.default_display(record.command_id(), record.parameter(), variant)?;
    lm_render::render_resolved_lunar_magic_custom_object(object)
}

pub(super) fn draw_custom_object_parts(
    painter: &egui::Painter,
    request: OrderedObjectDraw<'_>,
    placement: lm_level::NativeObjectPlacement,
    parts: &[lm_render::CustomObjectPreviewTile],
) {
    let (tile_x, tile_y) = placement.tile_coordinates(request.vertical);
    let origin = request.target.min
        + egui::vec2(
            f32::from(tile_x) * request.cell_size,
            f32::from(tile_y) * request.cell_size,
        );
    for part in parts {
        let offset = egui::vec2(
            f32::from(part.x) * request.cell_size / 16.0,
            f32::from(part.y) * request.cell_size / 16.0,
        );
        let target = egui::Rect::from_min_size(
            origin + offset,
            egui::vec2(request.cell_size, request.cell_size),
        );
        match map16_paint_source(part.tile, request.custom_map16) {
            Map16PaintSource::Base(tile) => {
                let x = usize::try_from(
                    i32::from(tile_x)
                        .saturating_add(i32::from(part.x) / 16)
                        .max(0),
                )
                .unwrap_or_default();
                let y = usize::try_from(
                    i32::from(tile_y)
                        .saturating_add(i32::from(part.y) / 16)
                        .max(0),
                )
                .unwrap_or_default();
                draw_map16_atlas_tile_for_tileset(
                    painter,
                    map16_texture_for_cell(request, x, y),
                    target,
                    tile,
                    request.object_tileset,
                );
            }
            Map16PaintSource::Custom(definition) => {
                if let Some(texture) = request.foreground_texture {
                    draw_custom_map16_tile(painter, texture, target, definition);
                } else {
                    draw_unresolved_map16_paint(painter, target, part.tile);
                }
            }
            Map16PaintSource::Unresolved => {
                draw_unresolved_map16_paint(painter, target, part.tile);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Map16PaintSource {
    Base(u16),
    Custom(lm_level::Map16Tile),
    Unresolved,
}

pub(super) fn map16_paint_source(
    tile: u16,
    custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
) -> Map16PaintSource {
    if tile < 0x200 {
        return Map16PaintSource::Base(tile);
    }
    let Some(lm_app::NativeMap16SidecarDocument::M16(sidecar)) = custom_map16 else {
        return Map16PaintSource::Unresolved;
    };
    sidecar
        .tile(usize::from(tile))
        .map_or(Map16PaintSource::Unresolved, Map16PaintSource::Custom)
}

pub(super) fn draw_unresolved_map16_paint(painter: &egui::Painter, target: egui::Rect, tile: u16) {
    painter.rect_filled(
        target.shrink(1.0),
        1.0,
        egui::Color32::from_rgb(220, 70, 70),
    );
    painter.text(
        target.center(),
        egui::Align2::CENTER_CENTER,
        unresolved_map16_label(tile),
        egui::FontId::monospace(6.0),
        egui::Color32::WHITE,
    );
}

pub(super) fn unresolved_map16_label(tile: u16) -> String {
    format!("{tile:04X}")
}

pub(crate) fn draw_custom_map16_tile(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    target: egui::Rect,
    definition: lm_level::Map16Tile,
) {
    draw_custom_map16_tile_with_outer_flips(painter, texture, target, definition, false, false);
}

pub(super) fn draw_custom_map16_tile_with_outer_flips(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    target: egui::Rect,
    definition: lm_level::Map16Tile,
    outer_x_flip: bool,
    outer_y_flip: bool,
) {
    let half = target.size() / 2.0;
    for (visual_quadrant, subtile) in map16_visual_subtiles(definition, outer_x_flip, outer_y_flip)
        .into_iter()
        .enumerate()
    {
        let output_x = visual_quadrant % 2;
        let output_y = visual_quadrant / 2;
        let position = target.min
            + egui::vec2(
                if output_x == 0 { 0.0 } else { half.x },
                if output_y == 0 { 0.0 } else { half.y },
            );
        let quadrant = egui::Rect::from_min_size(position, half);
        draw_foreground_subtile(painter, texture, quadrant, subtile);
    }
}

pub(super) fn map16_visual_subtiles(
    definition: lm_level::Map16Tile,
    outer_x_flip: bool,
    outer_y_flip: bool,
) -> [lm_level::Subtile; 4] {
    let source = [
        definition.top_left,
        definition.top_right,
        definition.bottom_left,
        definition.bottom_right,
    ];
    std::array::from_fn(|visual_quadrant| {
        let output_x = visual_quadrant % 2;
        let output_y = visual_quadrant / 2;
        let source_x = output_x ^ usize::from(outer_x_flip);
        let source_y = output_y ^ usize::from(outer_y_flip);
        let mut subtile = source[source_y * 2 + source_x];
        subtile.0 ^= if outer_x_flip { 0x4000 } else { 0 };
        subtile.0 ^= if outer_y_flip { 0x8000 } else { 0 };
        subtile
    })
}

pub(super) fn draw_foreground_subtile(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    target: egui::Rect,
    subtile: lm_level::Subtile,
) {
    const COLUMNS: f32 = 32.0;
    const ROWS: f32 = 128.0;
    let tile = subtile.tile_number();
    let column = f32::from(tile % 32);
    let row = f32::from(subtile.palette()) * 16.0 + f32::from(tile / 32);
    let (left, right) = if subtile.x_flip() {
        ((column + 1.0) / COLUMNS, column / COLUMNS)
    } else {
        (column / COLUMNS, (column + 1.0) / COLUMNS)
    };
    let (top, bottom) = if subtile.y_flip() {
        ((row + 1.0) / ROWS, row / ROWS)
    } else {
        (row / ROWS, (row + 1.0) / ROWS)
    };
    painter.image(
        texture.id(),
        target,
        egui::Rect::from_min_max(egui::pos2(left, top), egui::pos2(right, bottom)),
        egui::Color32::WHITE,
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_object_placement_markers(
    painter: &egui::Painter,
    cursor: Option<egui::Pos2>,
    canvas: egui::Rect,
    vertical: bool,
    records: &[ObjectRecord],
    placements: &[lm_level::NativeObjectPlacement],
    selected_group: &[usize],
    selected: usize,
    map16_texture: Option<&egui::TextureHandle>,
    artwork_bounds: &HashMap<usize, egui::Rect>,
    resize_models: &HashMap<usize, lm_render::StandardObjectResizeModel>,
    cell: f32,
    editor_overlays: bool,
    selection_visible: bool,
) -> ObjectPlacementHits {
    let mut hits = ObjectPlacementHits::default();
    for placement in placements {
        let index = placement.record_index;
        let Some(record) = records.get(index) else {
            continue;
        };
        let artwork_rect = artwork_bounds.get(&index).copied();
        let object_rect =
            artwork_rect.unwrap_or_else(|| encoded_object_rect(canvas, *placement, vertical, cell));
        let selected_visible = (selected_group.contains(&index)
            || selected_group.is_empty() && index == selected)
            && (editor_overlays || selection_visible);
        if editor_overlays || selected_visible {
            draw_object_marker(
                painter,
                map16_texture,
                object_rect,
                record,
                selected_visible,
                artwork_rect.is_some(),
            );
        }
        if editor_overlays
            && index == selected
            && let Some(&model) = resize_models.get(&index)
            && let Some(handle) =
                standard_object_resize_handle(canvas, *placement, record, model, vertical, cell)
        {
            painter.rect_filled(handle, 1.0, egui::Color32::YELLOW);
            painter.rect_stroke(
                handle,
                1.0,
                egui::Stroke::new(1.0_f32, egui::Color32::BLACK),
                egui::StrokeKind::Inside,
            );
            if cursor.is_some_and(|position| handle.contains(position)) {
                hits.resize = Some(index);
            }
        }
        if cursor.is_some_and(|position| object_rect.contains(position)) {
            hits.body = Some(index);
        }
    }
    hits
}

pub(super) fn object_interactive_bounds(
    canvas: egui::Rect,
    vertical: bool,
    placements: &[lm_level::NativeObjectPlacement],
    artwork_bounds: &HashMap<usize, egui::Rect>,
    cell: f32,
) -> HashMap<usize, egui::Rect> {
    placements
        .iter()
        .map(|placement| {
            (
                placement.record_index,
                artwork_bounds
                    .get(&placement.record_index)
                    .copied()
                    .unwrap_or_else(|| encoded_object_rect(canvas, *placement, vertical, cell)),
            )
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct ObjectPlacementHits {
    pub(super) body: Option<usize>,
    pub(super) resize: Option<usize>,
}

pub(super) fn standard_object_resize_handle(
    canvas: egui::Rect,
    placement: lm_level::NativeObjectPlacement,
    record: &ObjectRecord,
    model: lm_render::StandardObjectResizeModel,
    vertical: bool,
    cell: f32,
) -> Option<egui::Rect> {
    use lm_render::StandardObjectResizeModel::{
        ExtendedCommand27Axes, Fixed, MajorByte, MajorNibble, MinorByte, MinorNibble,
        ParameterNibbles, SwappedParameterNibbles,
    };
    let encoded =
        authenticated_standard_object_rect(canvas, placement, record, model, vertical, cell)?;
    let center = match model {
        ParameterNibbles | SwappedParameterNibbles | ExtendedCommand27Axes => encoded.max,
        MajorNibble | MajorByte { .. } if vertical => {
            egui::pos2(encoded.center().x, encoded.bottom())
        }
        MajorNibble | MajorByte { .. } => egui::pos2(encoded.right(), encoded.center().y),
        MinorNibble { .. } | MinorByte { .. } if vertical => {
            egui::pos2(encoded.right(), encoded.center().y)
        }
        MinorNibble { .. } | MinorByte { .. } => egui::pos2(encoded.center().x, encoded.bottom()),
        Fixed => return None,
    };
    Some(egui::Rect::from_center_size(center, egui::vec2(8.0, 8.0)))
}

pub(super) fn authenticated_standard_object_rect(
    canvas: egui::Rect,
    placement: lm_level::NativeObjectPlacement,
    record: &ObjectRecord,
    model: lm_render::StandardObjectResizeModel,
    vertical: bool,
    cell: f32,
) -> Option<egui::Rect> {
    use lm_render::StandardObjectResizeModel::{
        ExtendedCommand27Axes, Fixed, MajorByte, MajorNibble, MinorByte, MinorNibble,
        ParameterNibbles, SwappedParameterNibbles,
    };
    if model == ExtendedCommand27Axes {
        let (width, height) = record.extended_command27_tile_size()?;
        let (tile_x, tile_y) = placement.tile_coordinates(vertical);
        return Some(egui::Rect::from_min_size(
            canvas.min + egui::vec2(f32::from(tile_x) * cell, f32::from(tile_y) * cell),
            egui::vec2(f32::from(width) * cell, f32::from(height) * cell),
        ));
    }
    let (major_span, minor_span) = match model {
        ParameterNibbles => (
            u16::from(placement.major_span),
            u16::from(placement.minor_span),
        ),
        SwappedParameterNibbles => (
            u16::from(placement.minor_span),
            u16::from(placement.major_span),
        ),
        MajorNibble => (u16::from(placement.major_span), 1),
        MajorByte { fixed_minor_tiles } => (
            u16::from(record.parameter()) + 1,
            u16::from(fixed_minor_tiles),
        ),
        MinorNibble { fixed_major_tiles } => (
            u16::from(fixed_major_tiles),
            u16::from(placement.minor_span),
        ),
        MinorByte { fixed_major_tiles } => (
            u16::from(fixed_major_tiles),
            u16::from(record.parameter()) + 1,
        ),
        ExtendedCommand27Axes => unreachable!("handled above"),
        Fixed => return None,
    };
    let (tile_x, tile_y) = placement.tile_coordinates(vertical);
    let position = canvas.min + egui::vec2(f32::from(tile_x) * cell, f32::from(tile_y) * cell);
    let (tile_width, tile_height) = if vertical {
        (minor_span, major_span)
    } else {
        (major_span, minor_span)
    };
    Some(egui::Rect::from_min_size(
        position,
        egui::vec2(f32::from(tile_width) * cell, f32::from(tile_height) * cell),
    ))
}

pub(super) fn encoded_object_rect(
    canvas: egui::Rect,
    placement: lm_level::NativeObjectPlacement,
    vertical: bool,
    cell: f32,
) -> egui::Rect {
    let (tile_x, tile_y) = placement.tile_coordinates(vertical);
    let position = canvas.min + egui::vec2(f32::from(tile_x) * cell, f32::from(tile_y) * cell);
    let (tile_width, tile_height) = if vertical {
        (placement.minor_span, placement.major_span)
    } else {
        (placement.major_span, placement.minor_span)
    };
    egui::Rect::from_min_size(
        position,
        egui::vec2(
            (f32::from(tile_width) * cell).max(8.0),
            (f32::from(tile_height) * cell).max(8.0),
        ),
    )
}

pub(super) fn standard_object_cache_display_rect(
    encoded_rect: egui::Rect,
    canvas: egui::Rect,
    layout: lm_render::NativeLevelMap16Layout,
    cache: &lm_render::NativeLevelMap16Cache,
    cell: f32,
) -> egui::Rect {
    let mut bounds = encoded_rect;
    for y in 0..layout.height {
        for x in 0..layout.width {
            let index = lm_render::NativeLevelMap16Cache::cell_index(layout, x, y);
            if !cache.was_written(index) {
                continue;
            }
            let Ok(x) = u16::try_from(x) else {
                continue;
            };
            let Ok(y) = u16::try_from(y) else {
                continue;
            };
            bounds = bounds.union(egui::Rect::from_min_size(
                canvas.min + egui::vec2(f32::from(x) * cell, f32::from(y) * cell),
                egui::vec2(cell, cell),
            ));
        }
    }
    bounds
}

pub(super) fn custom_object_display_rect(
    encoded_rect: egui::Rect,
    origin: egui::Pos2,
    parts: &[lm_render::CustomObjectPreviewTile],
    cell: f32,
) -> egui::Rect {
    parts.iter().fold(encoded_rect, |bounds, part| {
        let part_min = origin
            + egui::vec2(
                f32::from(part.x) * cell / 16.0,
                f32::from(part.y) * cell / 16.0,
            );
        bounds.union(egui::Rect::from_min_size(part_min, egui::vec2(cell, cell)))
    })
}

pub(super) fn draw_object_marker(
    painter: &egui::Painter,
    texture: Option<&egui::TextureHandle>,
    target: egui::Rect,
    record: &ObjectRecord,
    selected: bool,
    artwork_rendered: bool,
) {
    if let (Some(tile), Some(texture)) = (marker_fallback_tile(record, artwork_rendered), texture) {
        draw_map16_atlas_tile(painter, texture, target.shrink(1.0), tile);
    } else if !artwork_rendered {
        painter.rect_filled(
            target.shrink(1.0),
            1.0,
            egui::Color32::from_rgb(80, 170, 230),
        );
        painter.text(
            target.center(),
            egui::Align2::CENTER_CENTER,
            format!("{:X}", record.command_id()),
            egui::FontId::monospace(8.0),
            egui::Color32::BLACK,
        );
    }
    if selected {
        painter.rect_stroke(
            target,
            1.0,
            egui::Stroke::new(2.0_f32, egui::Color32::YELLOW),
            egui::StrokeKind::Inside,
        );
    }
}

pub(super) fn marker_fallback_tile(record: &ObjectRecord, artwork_rendered: bool) -> Option<u16> {
    (!artwork_rendered && record.command_id() == 0)
        .then(|| lm_render::lunar_magic_shared_extended_object_tile(record.parameter()))
        .flatten()
}
