use super::*;

pub(super) fn native_sprite_canvas_position(map: usize, x: usize, y: usize) -> Option<(u16, u16)> {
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

pub(super) fn native_sprite_canvas_edit(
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

pub(super) fn toggle_native_sprite_selection(selection: &mut BTreeSet<usize>, index: usize) {
    if !selection.remove(&index) {
        selection.insert(index);
    }
}

pub(super) fn native_sprite_secondary_action(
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

pub(super) fn inclusive_canvas_rect(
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

pub(super) fn native_sprite_group_move_edits(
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

pub(super) fn native_sprite_group_duplicate_edits(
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

pub(super) fn native_sprite_selection_remove_edits(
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

pub(super) fn snapped_pointer_delta(anchor: usize, destination: usize) -> i32 {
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

pub(super) fn constrain_native_sprite_axis(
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

pub(super) fn overworld_animation_preview_tick(
    seconds: f64,
    rate: OverworldAnimationRate,
) -> usize {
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

pub(super) fn grid_line(start: (usize, usize), end: (usize, usize)) -> Vec<(usize, usize)> {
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

pub(super) fn route_endpoint_canvas_pixel(endpoint: OverworldEndpoint) -> Option<(u16, u16)> {
    let plane_x = match endpoint.submap {
        0 => 0,
        1..=6 => 512,
        _ => return None,
    };
    Some((plane_x + (endpoint.x & 0x01ff), endpoint.y & 0x01ff))
}

pub(super) fn route_canvas_endpoint(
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

pub(super) fn route_directional_canvas_endpoint(
    rect: egui::Rect,
    position: egui::Pos2,
    selected_submap: u8,
    direction: OverworldPathDirection,
) -> Option<OverworldEndpoint> {
    route_canvas_endpoint(rect, position, selected_submap)
        .map(|endpoint| direction.offset_directional_point(endpoint))
}

pub(super) fn snapshot_main_workspace(workspace: &MainLayer2Workspace) -> MainOverworldSnapshot {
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

pub(super) fn sync_main_gfx_overrides(workspace: &mut MainLayer2Workspace, submap: usize) {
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

pub(super) fn active_main_palette(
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

pub(super) fn set_active_main_palette(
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

pub(super) fn seed_custom_overworld_palettes(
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

pub(super) fn hit_test_l2_event_placement(
    workspace: &MainLayer2Workspace,
    event_index: usize,
    storage_cell: (usize, usize),
) -> Option<usize> {
    let groups = workspace.layer2_event_groups.as_ref()?;
    let buffer = workspace.layer2_event_tiles.as_ref()?;
    let placements = groups.events.get(event_index)?;
    for (idx, p) in placements.iter().enumerate().rev() {
        let Some((px, py)) = lm_profile::layer2_dest_offset_to_canvas(p.dest_offset) else {
            continue;
        };
        let dim = buffer.block_dimension(p.source_offset);
        if storage_cell.0 >= px
            && storage_cell.0 < px + dim
            && storage_cell.1 >= py
            && storage_cell.1 < py + dim
        {
            return Some(idx);
        }
    }
    None
}

pub(super) fn decode_overworld_palette_file(bytes: &[u8]) -> Result<Palette, String> {
    if bytes.len() == lm_graphics::TplPaletteFile::FILE_LEN
        && bytes.starts_with(&lm_graphics::TplPaletteFile::MAGIC)
    {
        return lm_graphics::TplPaletteFile::decode(bytes)
            .map(|f| f.palette)
            .map_err(|e| e.to_string());
    }
    if bytes.len() == lm_graphics::RawSnesPaletteFile::FILE_LEN {
        let raw = lm_graphics::RawSnesPaletteFile::decode(bytes).map_err(|e| e.to_string())?;
        return Ok(Palette {
            colors: raw.palette.colors.into_iter().take(256).collect(),
        });
    }
    if bytes.len() == 512 {
        return Palette::decode_snes(bytes).map_err(|e| e.to_string());
    }
    if bytes.len() == lm_graphics::RgbPaletteFile::FILE_LEN {
        return lm_graphics::RgbPaletteFile::decode(bytes)
            .map(|f| f.to_snes_palette())
            .map_err(|e| e.to_string());
    }
    Err(format!(
        "unsupported overworld palette file size ({} bytes; expected 512/514 .mw3, 516 .tpl, or 768 .pal)",
        bytes.len()
    ))
}

pub(super) fn encode_overworld_palette_file(
    palette: &Palette,
    path: &std::path::Path,
) -> Result<Vec<u8>, String> {
    let mut colors = palette.colors.clone();
    colors.resize(256, Bgr555(0));
    let pal256 = Palette { colors };
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match ext.as_str() {
        "tpl" => lm_graphics::TplPaletteFile { palette: pal256 }
            .encode()
            .map_err(|e| e.to_string()),
        "pal" => lm_graphics::RgbPaletteFile::from_snes_palette(
            &pal256,
            lm_graphics::RgbChannelExpansion::ReplicatedBits,
        )
        .and_then(|f| f.encode())
        .map_err(|e| e.to_string()),
        _ => {
            // Lunar Magic ExportOverworldPaletteFile ($00542E00): 256 colors + trailing 0x0000 word.
            let mut raw_colors = pal256.colors;
            raw_colors.push(Bgr555(0));
            lm_graphics::RawSnesPaletteFile {
                palette: Palette { colors: raw_colors },
            }
            .encode()
            .map_err(|e| e.to_string())
        }
    }
}

pub(super) fn selected_l2_event_source_offset(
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

pub(super) fn effective_main_layer1(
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

pub(super) fn effective_main_layer2(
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

pub(super) fn vanilla_overworld_palette_region(index: usize) -> Option<&'static str> {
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

pub(super) fn encode_warp_source_endpoint(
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

pub(super) fn encode_warp_dest_endpoint(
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

pub(super) fn decode_warp_source_pixel(
    endpoint: OverworldWarpEndpoint,
) -> Option<(usize, usize, usize)> {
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

pub(super) fn decode_warp_dest_pixel(
    endpoint: OverworldWarpEndpoint,
) -> Option<(usize, usize, usize)> {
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

pub(super) fn push_main_undo(workspace: &mut MainLayer2Workspace) {
    let snapshot = snapshot_main_workspace(workspace);
    push_main_undo_snapshot(workspace, snapshot);
}

pub(super) fn push_main_undo_snapshot(
    workspace: &mut MainLayer2Workspace,
    snapshot: MainOverworldSnapshot,
) {
    workspace.undo_stack.push(snapshot);
    if workspace.undo_stack.len() > MAIN_OVERWORLD_UNDO_LIMIT {
        workspace.undo_stack.remove(0);
    }
    workspace.redo_stack.clear();
}

pub(super) fn composed_route_endpoint(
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

pub(super) fn build_exanimation_record(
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

pub(super) fn layer1_cell_index(x: usize, y: usize) -> Option<usize> {
    if x >= 64 || y >= 32 {
        return None;
    }
    let plane = x / 32;
    let lx = x % 32;
    let screen = (y / 16) * 2 + (lx / 16);
    let within = (y % 16) * 16 + (lx % 16);
    Some(plane * 0x400 + screen * 0x100 + within)
}

pub(super) fn decode_smw_message_text(
    bytes: &[u8; lm_overworld::OverworldMessage::ENCODED_LEN],
) -> String {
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

pub(super) fn encode_smw_message_text(
    text: &str,
) -> [u8; lm_overworld::OverworldMessage::ENCODED_LEN] {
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

pub(super) fn decode_smw_level_name(
    tiles: &[u8; lm_overworld::OverworldLevelName::TILE_COUNT],
) -> String {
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

pub(super) fn encode_smw_level_name(
    text: &str,
) -> [u8; lm_overworld::OverworldLevelName::TILE_COUNT] {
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

pub(super) fn vanilla_overworld_level_for_tile(tile: u16) -> Option<u16> {
    let slot = tile.checked_sub(0x56)?;
    (slot <= 0x30).then(|| if slot <= 0x24 { slot } else { slot + 0xdc })
}

pub(super) fn parse_vanilla_overworld_level_tile(text: &str) -> Result<u16, String> {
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

pub(super) fn stroke_edits(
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

pub(super) fn rectangle_cells(start: (usize, usize), end: (usize, usize)) -> Vec<(usize, usize)> {
    let minimum_x = start.0.min(end.0);
    let maximum_x = start.0.max(end.0);
    let minimum_y = start.1.min(end.1);
    let maximum_y = start.1.max(end.1);
    (minimum_y..=maximum_y)
        .flat_map(|y| (minimum_x..=maximum_x).map(move |x| (x, y)))
        .collect()
}

pub(super) fn matching_tile_cells(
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

pub(super) fn flood_fill_cells(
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
