use super::*;

pub(super) fn boss_battle_kind(
    level_mode: u8,
    sprites: &[lm_level::NativeSpritePlacement],
    custom_sprites: Option<&lm_level::SscResolvedTable>,
) -> Option<BossBattleKind> {
    let vanilla_controller = |sprite: &&lm_level::NativeSpritePlacement| {
        sprite.extra_bits == 0
            && custom_sprites.is_none_or(|table| {
                table
                    .default_display(sprite.sprite_number, sprite.extra_bits)
                    .is_none()
            })
    };
    if sprites
        .iter()
        .filter(vanilla_controller)
        .any(|sprite| sprite.sprite_number == 0xa9)
    {
        return Some(BossBattleKind::Reznor);
    }
    if sprites
        .iter()
        .filter(vanilla_controller)
        .any(|sprite| sprite.sprite_number == 0xa0)
    {
        return Some(BossBattleKind::Bowser);
    }
    sprites
        .iter()
        .filter(vanilla_controller)
        .find(|sprite| sprite.sprite_number == 0x29 && sprite.first_byte >> 4 <= 6)
        .map(|sprite| BossBattleKind::KoopaKid {
            identity: sprite.first_byte >> 4,
            rotating_platform: level_mode & 0x1f == 0x0b,
        })
}

pub(super) fn boss_sprite_graphics_files(kind: Option<BossBattleKind>) -> Option<[usize; 4]> {
    match kind {
        Some(BossBattleKind::KoopaKid {
            identity: 0..=2, ..
        }) => Some([0x00, 0x01, 0x24, 0x22]),
        // GameMode12_PrepareLevel selects runtime sprite setting 19 for the
        // rotating-platform fights and Reznor. The serialized room header
        // does not reliably describe this runtime substitution.
        Some(BossBattleKind::KoopaKid {
            identity: 3 | 4, ..
        })
        | Some(BossBattleKind::Reznor) => Some([0x00, 0x01, 0x25, 0x22]),
        Some(BossBattleKind::KoopaKid {
            identity: 5 | 6, ..
        }) => Some([0x00, 0x01, 0x0a, 0x22]),
        // Bowser selects runtime sprite setting 24.
        Some(BossBattleKind::Bowser) => Some([0x00, 0x0d, 0x24, 0x22]),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_boss_battle_arena(
    painter: &egui::Painter,
    _world: egui::Rect,
    cell: f32,
    kind: BossBattleKind,
    boss_texture: Option<&egui::TextureHandle>,
    mode7_boss_texture: Option<&egui::TextureHandle>,
    iggy_larry_platform_texture: Option<&egui::TextureHandle>,
    foreground_texture: Option<&egui::TextureHandle>,
    boss_room_texture: Option<&egui::TextureHandle>,
    boss_room_canvas_texture: Option<&egui::TextureHandle>,
    map16_texture: Option<&egui::TextureHandle>,
) {
    let visible = painter.clip_rect();
    let arena_origin = boss_arena_origin(painter, cell);
    let (backdrop, floor, accent) = match kind {
        BossBattleKind::KoopaKid { .. } => (
            egui::Color32::from_rgb(16, 16, 24),
            egui::Color32::from_rgb(104, 80, 64),
            egui::Color32::from_rgb(216, 184, 96),
        ),
        BossBattleKind::Reznor => (
            egui::Color32::from_rgb(8, 8, 16),
            egui::Color32::from_rgb(88, 64, 48),
            egui::Color32::from_rgb(200, 168, 80),
        ),
        BossBattleKind::Bowser => (
            egui::Color32::BLACK,
            egui::Color32::from_rgb(80, 80, 72),
            egui::Color32::from_rgb(184, 184, 152),
        ),
    };
    painter.rect_filled(visible, 0.0, backdrop);
    let floor_y = arena_origin.y + 12.0 * cell;
    painter.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(visible.min.x, floor_y),
            egui::pos2(visible.max.x, floor_y + 2.0 * cell),
        ),
        0.0,
        floor,
    );
    painter.hline(
        visible.x_range(),
        floor_y,
        egui::Stroke::new((cell / 8.0).max(2.0), accent),
    );
    match kind {
        BossBattleKind::KoopaKid {
            identity: _,
            rotating_platform: true,
        } => {
            painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(visible.left(), floor_y + 0.35 * cell),
                    visible.right_bottom(),
                ),
                0.0,
                egui::Color32::from_rgb(184, 48, 24),
            );
            if let Some(texture) = iggy_larry_platform_texture {
                // CODE_03C0C6 writes twenty $C4 large cells at y=$C4. At the
                // neutral representative angle the low-byte X wrap covers the
                // complete 256-pixel screen with sixteen visible cells.
                painter.image(
                    texture.id(),
                    egui::Rect::from_min_size(arena_origin, egui::vec2(16.0 * cell, 14.0 * cell)),
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
        }
        BossBattleKind::KoopaKid {
            identity: 5 | 6, ..
        } => {
            if let Some(texture) = boss_room_canvas_texture {
                painter.image(
                    texture.id(),
                    egui::Rect::from_min_size(arena_origin, egui::vec2(16.0 * cell, 14.0 * cell)),
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            } else {
                // Wendy and Lemmy run on top of the fixed GFX22 castle room. The
                // seven pipes are orange foreground machinery, not ordinary green
                // level pipes. Reproduce the recognizable runtime composition and
                // use the ROM's brace/slab characters instead of editor shapes.
                if let Some(texture) = boss_room_texture {
                    // The pipe arena is a runtime composition, not level $093's
                    // serialized entrance chamber. Fill its castle shell from
                    // the GFX22 brick character used by the boss-room OAM path.
                    for row in 0..12 {
                        for column in 0..16 {
                            paint_boss_room_quad(
                                painter,
                                texture,
                                arena_origin + egui::vec2(column as f32 * cell, row as f32 * cell),
                                cell,
                                [0xa0, 0xa1, 0xb0, 0xb1],
                                2,
                            );
                        }
                    }
                }
                if let Some(texture) = foreground_texture {
                    // Level $093's seven command-$34 objects occupy columns
                    // 1,3,...,13 with encoded top rows 19,20,20,19,18,19,20.
                    // At runtime the boss room displays the same GFX14 pipe
                    // characters through palette row 3 and extends each body to
                    // the lava. Preserve that exact geometry and ROM artwork.
                    for (column, top) in [
                        (1.0_f32, 7.0_f32),
                        (3.0, 8.0),
                        (5.0, 8.0),
                        (7.0, 7.0),
                        (9.0, 6.0),
                        (11.0, 7.0),
                        (13.0, 8.0),
                    ] {
                        paint_lemmy_pipe_map16_pair(
                            painter,
                            texture,
                            arena_origin + egui::vec2(column * cell, top * cell),
                            cell,
                            true,
                        );
                        for row in (top as usize + 1)..12 {
                            paint_lemmy_pipe_map16_pair(
                                painter,
                                texture,
                                arena_origin + egui::vec2(column * cell, row as f32 * cell),
                                cell,
                                false,
                            );
                        }
                    }
                }
                if let Some(texture) = boss_room_texture {
                    for pair in 0..16 {
                        for (subtile, character) in [0x80, 0x81, 0x82, 0x83].into_iter().enumerate()
                        {
                            paint_boss_room_subtile(
                                painter,
                                texture,
                                arena_origin
                                    + egui::vec2(
                                        (pair as f32 + (subtile & 1) as f32 * 0.5) * cell,
                                        (12.0 + (subtile >> 1) as f32 * 0.5) * cell,
                                    ),
                                cell / 2.0,
                                character,
                                3,
                            );
                        }
                    }
                }
            }
        }
        // Morton, Roy, and Ludwig's complete walls and ceiling are OBJ tiles
        // painted below from the runtime OAM tables.  Synthetic side slabs
        // hid those tiles and visibly clipped both sides of Ludwig's room.
        BossBattleKind::KoopaKid { .. } => {}
        BossBattleKind::Reznor => {
            if let Some(texture) = boss_room_texture {
                paint_mode7_boss_fixed_stripes(
                    painter,
                    texture,
                    foreground_texture,
                    map16_texture,
                    arena_origin,
                    cell,
                );
            }
            if let Some(texture) = mode7_boss_texture {
                painter.image(
                    texture.id(),
                    egui::Rect::from_center_size(
                        arena_origin + egui::vec2(8.0 * cell, 7.0 * cell),
                        egui::vec2(8.0 * cell, 8.0 * cell),
                    ),
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
        }
        BossBattleKind::Bowser => {
            for row in 0..2 {
                for column in -1..=16 {
                    let x = column as f32 + if row == 0 { 0.5 } else { 0.0 };
                    painter.rect(
                        egui::Rect::from_min_size(
                            arena_origin + egui::vec2(x * cell, (12 + row) as f32 * cell),
                            egui::vec2(cell, cell),
                        ),
                        0.0,
                        egui::Color32::from_rgb(80, 80, 72),
                        egui::Stroke::new(
                            (cell / 14.0).max(1.0),
                            egui::Color32::from_rgb(24, 32, 32),
                        ),
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
    }
    if let BossBattleKind::KoopaKid { identity, .. } = kind
        && let Some(texture) = boss_texture
    {
        if identity <= 1 {
            paint_mode7_boss_oam_background(painter, texture, arena_origin, cell, identity);
            if let Some(room_texture) = boss_room_texture {
                for row in 1..11 {
                    for column in [0.0_f32, 15.0] {
                        paint_boss_room_quad(
                            painter,
                            room_texture,
                            arena_origin + egui::vec2(column * cell, row as f32 * cell),
                            cell,
                            [0xa0, 0xa1, 0xb0, 0xb1],
                            2,
                        );
                    }
                }
            }
            if let Some(room_texture) = boss_room_texture {
                paint_mode7_boss_fixed_stripes(
                    painter,
                    room_texture,
                    foreground_texture,
                    map16_texture,
                    arena_origin,
                    cell,
                );
            }
        } else if identity == 2 {
            paint_mode7_boss_oam_background(painter, texture, arena_origin, cell, identity);
            if let Some(room_texture) = boss_room_texture {
                paint_mode7_boss_fixed_stripes(
                    painter,
                    room_texture,
                    foreground_texture,
                    map16_texture,
                    arena_origin,
                    cell,
                );
            }
        }
    }
}

pub(super) fn paint_lemmy_pipe_map16_pair(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    origin: egui::Pos2,
    cell: f32,
    cap: bool,
) {
    let tiles = if cap {
        [[0_u16, 16, 1, 17], [2, 18, 3, 19]]
    } else {
        [[32_u16, 32, 33, 33], [34, 34, 35, 35]]
    };
    for (map16_x, subtiles) in tiles.into_iter().enumerate() {
        for (index, tile) in subtiles.into_iter().enumerate() {
            // Vanilla Map16 stores TL, BL, TR, BR (column-major), matching
            // map16_quadrant_offset rather than conventional row-major order.
            let x = map16_x as f32 * cell + (index >> 1) as f32 * cell / 2.0;
            let y = (index & 1) as f32 * cell / 2.0;
            paint_foreground_subtile(
                painter,
                texture,
                origin + egui::vec2(x, y),
                cell / 2.0,
                tile,
                3,
            );
        }
    }
}

pub(super) fn paint_foreground_subtile(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    origin: egui::Pos2,
    side: f32,
    tile: u16,
    palette: usize,
) {
    let atlas_column = f32::from(tile % 32);
    let atlas_row = palette as f32 * 16.0 + f32::from(tile / 32);
    painter.image(
        texture.id(),
        egui::Rect::from_min_size(origin, egui::vec2(side, side)),
        egui::Rect::from_min_max(
            egui::pos2(atlas_column / 32.0, atlas_row / 128.0),
            egui::pos2((atlas_column + 1.0) / 32.0, (atlas_row + 1.0) / 128.0),
        ),
        egui::Color32::WHITE,
    );
}

pub(super) fn paint_mode7_boss_fixed_stripes(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    _foreground_texture: Option<&egui::TextureHandle>,
    _map16_texture: Option<&egui::TextureHandle>,
    origin: egui::Pos2,
    cell: f32,
) {
    // DrawMode7BossArena writes these exact two-row stripes across both
    // 256-pixel screens. Paint the exact active-ROM characters, including the
    // four GFX33 animated-lava tiles composed into the boss-room atlas.
    for pair in 0..16 {
        let x = pair as f32 * cell;
        for (y, characters, palette) in [
            (0.0, [0xa0, 0xa1, 0xb0, 0xb1], 2),
            (11.0, [0xa2, 0xa3, 0xb2, 0xb3], 6),
        ] {
            for (subtile, character) in characters.into_iter().enumerate() {
                let dx = (subtile & 1) as f32 * cell / 2.0;
                let dy = (subtile >> 1) as f32 * cell / 2.0;
                paint_boss_room_subtile(
                    painter,
                    texture,
                    origin + egui::vec2(x + dx, y * cell + dy),
                    cell / 2.0,
                    character,
                    palette,
                );
            }
        }
        for (subtile, character) in [0x80, 0x81, 0x82, 0x83].into_iter().enumerate() {
            paint_boss_room_subtile(
                painter,
                texture,
                origin
                    + egui::vec2(
                        x + (subtile & 1) as f32 * cell / 2.0,
                        (12.0 + (subtile >> 1) as f32 * 0.5) * cell,
                    ),
                cell / 2.0,
                character,
                3,
            );
        }
    }
}

pub(super) fn paint_boss_room_quad(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    origin: egui::Pos2,
    cell: f32,
    characters: [u8; 4],
    palette: usize,
) {
    for (index, character) in characters.into_iter().enumerate() {
        paint_boss_room_subtile(
            painter,
            texture,
            origin
                + egui::vec2(
                    (index & 1) as f32 * cell / 2.0,
                    (index >> 1) as f32 * cell / 2.0,
                ),
            cell / 2.0,
            character,
            palette,
        );
    }
}

pub(super) fn paint_boss_room_subtile(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    origin: egui::Pos2,
    side: f32,
    character: u8,
    palette: usize,
) {
    // These are ten-bit BG tilemap characters ($80..$B3), not OAM's
    // `N cccccccc` addressing. Treating the high range as OBJ name-table 1
    // incorrectly selected the fourth graphics slot.
    let tile = 0x100 + usize::from(character);
    let column = tile % 32;
    let row = palette * 16 + tile / 32;
    painter.image(
        texture.id(),
        egui::Rect::from_min_size(origin, egui::vec2(side, side)),
        egui::Rect::from_min_max(
            egui::pos2(column as f32 / 32.0, row as f32 / 128.0),
            egui::pos2((column + 1) as f32 / 32.0, (row + 1) as f32 / 128.0),
        ),
        egui::Color32::WHITE,
    );
}

pub(super) fn boss_arena_origin(painter: &egui::Painter, cell: f32) -> egui::Pos2 {
    let visible = painter.clip_rect();
    egui::pos2(visible.center().x - 8.0 * cell, visible.top())
}

pub(super) fn paint_mode7_boss_oam_background(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    origin: egui::Pos2,
    cell: f32,
    identity: u8,
) {
    // Exact DATA_028178/DATA_0281CF/DATA_028226 runtime tables. Ludwig uses
    // entries 0..=$38; Morton and Roy set SpriteMisc187B=$01 and use entries
    // $39..=$56. The previous implementation retained only Ludwig's prefix,
    // then invented Morton's room with rectangles.
    const X: [u8; 87] = [
        0xf8, 0x38, 0x78, 0xb8, 0x00, 0x10, 0x20, 0xd0, 0xe0, 0x10, 0x40, 0x80, 0xc0, 0x10, 0x10,
        0x20, 0xb0, 0x20, 0x50, 0x60, 0xc0, 0xf0, 0x80, 0xb0, 0x20, 0x60, 0xa0, 0xe0, 0x70, 0xf0,
        0x70, 0xb0, 0xf0, 0x10, 0x20, 0x50, 0x60, 0x90, 0xa0, 0xd0, 0xe0, 0x10, 0x20, 0x50, 0x60,
        0x90, 0xa0, 0xd0, 0xe0, 0x10, 0x20, 0x50, 0x60, 0x90, 0xa0, 0xd0, 0xe0, 0x50, 0x60, 0xc0,
        0xd0, 0x30, 0x40, 0x70, 0x80, 0xb0, 0xc0, 0x30, 0x40, 0x70, 0x80, 0xb0, 0xc0, 0x40, 0x50,
        0x80, 0x90, 0xc8, 0xd8, 0x30, 0x40, 0xa0, 0xb0, 0x58, 0x68, 0xb0, 0xc0,
    ];
    const Y: [u8; 87] = [
        0x70, 0x70, 0x70, 0x70, 0x20, 0x20, 0x20, 0x20, 0x20, 0x30, 0x30, 0x30, 0x30, 0x70, 0x80,
        0x80, 0x80, 0x90, 0x90, 0x90, 0xa0, 0x50, 0x60, 0x60, 0x70, 0x70, 0x70, 0x70, 0x60, 0x60,
        0x70, 0x70, 0x70, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x50, 0x50, 0x50, 0x50,
        0x50, 0x50, 0x50, 0x50, 0x60, 0x60, 0x60, 0x60, 0x60, 0x60, 0x60, 0x60, 0x30, 0x30, 0x30,
        0x30, 0x48, 0x48, 0x48, 0x48, 0x48, 0x48, 0x58, 0x58, 0x58, 0x58, 0x58, 0x58, 0x70, 0x70,
        0x78, 0x78, 0x70, 0x70, 0x80, 0x80, 0x88, 0x88, 0xa0, 0xa0, 0xa0, 0xa0,
    ];
    const TILE: [u8; 87] = [
        0xe8, 0xe8, 0xe8, 0xe8, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4,
        0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xee, 0xee,
        0xee, 0xee, 0xee, 0xc0, 0xc2, 0xc0, 0xc2, 0xc0, 0xc2, 0xc0, 0xc2, 0xe0, 0xe2, 0xe0, 0xe2,
        0xe0, 0xe2, 0xe0, 0xe2, 0xc4, 0xa4, 0xc4, 0xa4, 0xc4, 0xa4, 0xc4, 0xa4, 0xcc, 0xce, 0xcc,
        0xce, 0xc8, 0xca, 0xc8, 0xca, 0xc8, 0xca, 0xca, 0xc8, 0xca, 0xc8, 0xca, 0xc8, 0xcc, 0xce,
        0xcc, 0xce, 0xcc, 0xce, 0xcc, 0xce, 0xcc, 0xce, 0xcc, 0xce, 0xcc, 0xce,
    ];
    let scale = cell / 16.0;
    let indices = if identity <= 1 { 57..87 } else { 0..57 };
    for index in indices {
        // The runtime writes these bytes directly to OAM X and supplies the
        // ninth X bit through the high table. Values $80..$FF therefore sit
        // on the right half of the 256-pixel room; treating them as signed
        // collapses most of the boss background off the canvas's left edge.
        let x = f32::from(X[index]);
        // The game OAM coordinates include the 16-pixel status-bar region;
        // the editor's game canvas begins below it.
        let y = f32::from(Y[index].wrapping_sub(17));
        paint_authentic_oam_tile(
            painter,
            texture,
            origin + egui::vec2(x * scale, y * scale),
            cell,
            TILE[index],
            0x0d,
            true,
        );
    }
}

pub(super) fn paint_reznor_controller(
    painter: &egui::Painter,
    texture: Option<&egui::TextureHandle>,
    platform_center: egui::Pos2,
    cell: f32,
    sequence: usize,
    animation_phase: u8,
) {
    if let Some(texture) = texture {
        let scale = cell / 16.0;
        let facing_flags = if sequence & 1 == 0 { 0x7f } else { 0x3f };
        for &(x, y, tile) in &[
            (0_i8, -32_i8, 0x40_u8),
            (-16, -32, 0x42),
            (0, -16, 0x60),
            (-16, -16, 0x62),
        ] {
            paint_authentic_oam_tile(
                painter,
                texture,
                platform_center + egui::vec2(f32::from(x) * scale, f32::from(y) * scale),
                cell,
                tile,
                facing_flags,
                true,
            );
        }
        for (x, flags) in [(-16_i8, 0x33_u8), (0, 0x73)] {
            paint_authentic_oam_tile(
                painter,
                texture,
                platform_center + egui::vec2(f32::from(x) * scale, 0.0),
                cell,
                0x4e,
                flags,
                true,
            );
        }
        return;
    }
    let facing = if sequence & 1 == 0 { -1.0 } else { 1.0 };
    let orange = egui::Color32::from_rgb(232, 104, 40);
    let cream = egui::Color32::from_rgb(248, 216, 128);
    let outline = egui::Color32::from_rgb(40, 24, 24);
    let body_center = platform_center + egui::vec2(-0.15 * facing * cell, -1.15 * cell);
    painter.circle_filled(body_center, 0.78 * cell, orange);
    painter.circle_stroke(body_center, 0.78 * cell, egui::Stroke::new(2.0, outline));
    let head_center = body_center + egui::vec2(0.68 * facing * cell, -0.62 * cell);
    painter.circle_filled(head_center, 0.57 * cell, orange);
    painter.circle_stroke(head_center, 0.57 * cell, egui::Stroke::new(2.0, outline));
    let muzzle = head_center + egui::vec2(0.45 * facing * cell, 0.18 * cell);
    painter.circle_filled(muzzle, 0.33 * cell, cream);
    painter.circle_stroke(muzzle, 0.33 * cell, egui::Stroke::new(1.5, outline));
    let eye = head_center + egui::vec2(0.18 * facing * cell, -0.18 * cell);
    painter.circle_filled(eye, 0.11 * cell, egui::Color32::WHITE);
    painter.circle_filled(
        eye + egui::vec2(0.035 * facing * cell, 0.0),
        0.055 * cell,
        outline,
    );
    for offset in [-0.38, 0.08] {
        let foot = body_center + egui::vec2(offset * cell, 0.72 * cell);
        painter.rect_filled(
            egui::Rect::from_center_size(foot, egui::vec2(0.42 * cell, 0.3 * cell)),
            2.0,
            cream,
        );
    }
    let platform = egui::Rect::from_center_size(
        platform_center + egui::vec2(0.0, 0.17 * cell),
        egui::vec2(2.25 * cell, 0.42 * cell),
    );
    painter.rect_filled(platform, 2.0, egui::Color32::from_rgb(224, 184, 64));
    painter.rect_stroke(
        platform,
        2.0,
        egui::Stroke::new(2.0, outline),
        egui::StrokeKind::Inside,
    );
    if animation_phase & 2 != 0 {
        let flame = body_center - egui::vec2(1.0 * facing * cell, 0.1 * cell);
        painter.circle_filled(flame, 0.18 * cell, egui::Color32::YELLOW);
        painter.circle_stroke(
            flame,
            0.18 * cell,
            egui::Stroke::new(2.0, egui::Color32::RED),
        );
    }
}

pub(super) fn paint_boss_controller_marker(
    painter: &egui::Painter,
    marker: egui::Rect,
    sprite_number: u8,
    identity: u8,
) {
    let (label, color) = match sprite_number {
        0x29 => (
            koopa_kid_name(identity.min(6)),
            egui::Color32::from_rgb(112, 200, 96),
        ),
        0xa0 => ("Bowser", egui::Color32::from_rgb(232, 168, 72)),
        0xa9 => ("Reznor", egui::Color32::from_rgb(216, 112, 72)),
        _ => ("Boss", egui::Color32::LIGHT_GRAY),
    };
    let body = marker.expand(marker.width() * if sprite_number == 0x29 { 0.05 } else { 0.4 });
    if sprite_number == 0xa0 {
        let car = body.translate(egui::vec2(0.0, body.height() * 0.18));
        painter.circle_filled(car.center(), car.width() * 0.46, egui::Color32::WHITE);
        painter.circle_stroke(
            car.center(),
            car.width() * 0.46,
            egui::Stroke::new(2.0, egui::Color32::BLACK),
        );
        painter.circle_filled(
            body.center() - egui::vec2(0.0, body.height() * 0.2),
            body.width() * 0.3,
            egui::Color32::from_rgb(56, 152, 64),
        );
        painter.line_segment(
            [
                car.center() - egui::vec2(car.width() * 0.18, 0.0),
                car.center() + egui::vec2(car.width() * 0.18, 0.0),
            ],
            egui::Stroke::new(2.0, egui::Color32::BLACK),
        );
    } else {
        painter.circle_filled(body.center(), body.width() * 0.42, color);
        painter.circle_stroke(
            body.center(),
            body.width() * 0.42,
            egui::Stroke::new(2.0, egui::Color32::BLACK),
        );
        if sprite_number == 0x29 {
            let head = body.center() - egui::vec2(0.0, body.height() * 0.26);
            painter.circle_filled(
                head,
                body.width() * 0.28,
                egui::Color32::from_rgb(232, 192, 96),
            );
            for x in [-0.09, 0.09] {
                painter.circle_filled(
                    head + egui::vec2(x * body.width(), -0.04 * body.height()),
                    body.width() * 0.035,
                    egui::Color32::BLACK,
                );
            }
            let hair = egui::Color32::from_rgb(240, 104, 32);
            for x in [-0.12, 0.0, 0.12] {
                painter.line_segment(
                    [
                        head - egui::vec2(x * body.width(), body.height() * 0.22),
                        head - egui::vec2(x * body.width(), body.height() * 0.36),
                    ],
                    egui::Stroke::new(3.0, hair),
                );
            }
        }
    }
    if sprite_number != 0xa9 {
        painter.text(
            body.center_bottom() + egui::vec2(0.0, 3.0),
            egui::Align2::CENTER_TOP,
            label,
            egui::FontId::proportional((marker.height() * 0.45).clamp(10.0, 16.0)),
            egui::Color32::WHITE,
        );
    }
}

pub(super) fn koopa_kid_name(identity: u8) -> &'static str {
    ["Morton", "Roy", "Ludwig", "Iggy", "Larry", "Lemmy", "Wendy"][identity.min(6) as usize]
}

#[derive(Clone, Copy)]
pub(super) struct SpritePlacementDraw<'a> {
    pub(super) painter: &'a egui::Painter,
    pub(super) overlay_painter: &'a egui::Painter,
    pub(super) target: egui::Rect,
    pub(super) cell_size: f32,
    pub(super) texture: Option<&'a egui::TextureHandle>,
    pub(super) boss_texture: Option<&'a egui::TextureHandle>,
    pub(super) mode7_boss_texture: Option<&'a egui::TextureHandle>,
    pub(super) animated_texture: Option<&'a egui::TextureHandle>,
    pub(super) placements: &'a [lm_level::NativeSpritePlacement],
    pub(super) cursor: Option<egui::Pos2>,
    pub(super) selected_group: &'a [usize],
    pub(super) selected: usize,
    pub(super) vertical: bool,
    pub(super) level_mode: u8,
    pub(super) sprite_tileset: u8,
    pub(super) sprite_memory_index: u8,
    pub(super) animation_phase: u8,
    pub(super) silver_pow_active: bool,
    pub(super) custom_sprites: Option<&'a lm_level::SscResolvedTable>,
    pub(super) custom_map16: Option<&'a lm_app::NativeMap16SidecarDocument>,
    pub(super) external_textures:
        &'a HashMap<lm_render::RemappedCustomSpritePreviewTile, egui::TextureHandle>,
    pub(super) editor_overlays: bool,
    pub(super) selection_visible: bool,
    pub(super) selected_only: bool,
}

#[allow(clippy::too_many_lines)]
pub(super) struct SpritePlacementDrawResult {
    pub(super) hit: Option<usize>,
    pub(super) bounds: HashMap<usize, egui::Rect>,
}

pub(super) fn draw_sprite_placements(
    request: SpritePlacementDraw<'_>,
) -> SpritePlacementDrawResult {
    let SpritePlacementDraw {
        painter,
        overlay_painter,
        target,
        cell_size,
        texture,
        boss_texture,
        mode7_boss_texture,
        animated_texture,
        placements,
        cursor,
        selected_group,
        selected,
        vertical,
        level_mode,
        sprite_tileset,
        sprite_memory_index,
        animation_phase,
        silver_pow_active,
        custom_sprites,
        custom_map16,
        external_textures,
        editor_overlays,
        selection_visible,
        selected_only,
    } = request;
    let mut hit = None;
    let mut bounds = HashMap::with_capacity(placements.len());
    let mut standard_8a_count = 0_u8;
    let mut reznor_controller_count = 0_usize;
    let mut koopa_kid_controller_count = 0_usize;
    let boss_kind = boss_battle_kind(level_mode, placements, custom_sprites);
    for placement in placements {
        let (tile_x, tile_y) = presented_sprite_tile_coordinates(*placement, vertical);
        let custom_display = custom_sprites.and_then(|table| {
            table
                .default_display(placement.sprite_number, placement.extra_bits)
                .map(|sprite| (table, sprite))
        });
        // Custom sprites may deliberately reuse vanilla controller numbers.
        // Only an ordinary three-byte record without an SSC replacement owns
        // the built-in boss expansion path.
        let boss_controller = placement.extra_bits == 0
            && custom_display.is_none()
            && (matches!(placement.sprite_number, 0xa0 | 0xa9)
                || placement.sprite_number == 0x29 && placement.first_byte >> 4 <= 6);
        // Wendy/Lemmy's serialized $B6 records are controller-owned room
        // machinery. Resolving them through the ordinary level sprite sheet
        // produces the large blue platforms seen in the broken preview.
        let boss_runtime_support = placement.extra_bits == 0
            && (placement.sprite_number == 0xb6
                && matches!(
                    boss_kind,
                    Some(BossBattleKind::KoopaKid {
                        identity: 5 | 6,
                        ..
                    })
                )
                // The three $33 records in pristine Iggy/Larry rooms are
                // controller support, not three simultaneous Podoboos in the
                // top margin. Rendering them through the ordinary sprite
                // definition produced the conspicuous repeated fire stacks.
                || placement.sprite_number == 0x33
                    && matches!(
                        boss_kind,
                        Some(BossBattleKind::KoopaKid {
                            identity: 3 | 4,
                            ..
                        })
                    ));
        let mut center = target.min
            + egui::vec2(
                (f32::from(tile_x) + 0.5) * cell_size,
                (f32::from(tile_y) + 0.5) * cell_size,
            );
        if boss_controller {
            let arena_origin = boss_arena_origin(painter, cell_size);
            let (x, y) = match placement.sprite_number {
                0xa9 => {
                    let wheel_positions = [(8.0, 3.5), (11.5, 7.0), (8.0, 10.5), (4.5, 7.0)];
                    let position = wheel_positions[reznor_controller_count % wheel_positions.len()];
                    reznor_controller_count = reznor_controller_count.saturating_add(1);
                    position
                }
                0xa0 => (8.0, 4.5),
                0x29 if matches!(placement.first_byte >> 4, 3 | 4) => (8.0, 3.45),
                0x29 => match placement.first_byte >> 4 {
                    // Neutral legal frames place Morton and Ludwig on the
                    // right-hand floor, as their opening game states do.
                    0 => (13.0, 9.3),
                    2 => (13.0, 9.0),
                    _ => (8.0, 7.5),
                },
                _ => unreachable!("boss controller set is exhaustive"),
            };
            center = arena_origin + egui::vec2(x * cell_size, y * cell_size);
        }
        let marker_scale = match placement.sprite_number {
            0xa0 if boss_controller => 3.0,
            0x29 if boss_controller => 1.5,
            _ => 1.0,
        };
        let marker = egui::Rect::from_center_size(
            center,
            egui::vec2(cell_size.max(9.0), cell_size.max(9.0)) * marker_scale,
        );
        let custom_preview = custom_display.and_then(|(table, sprite)| {
            lm_render::render_atlas_lunar_magic_custom_sprite_with(table, sprite, |index| {
                external_sprite_definition(custom_map16, index)
            })
        });
        let external_preview = custom_display.and_then(|(table, sprite)| {
            lm_render::render_remapped_lunar_magic_custom_sprite_with(table, sprite, |index| {
                external_sprite_definition(custom_map16, index)
            })
        });
        let uses_standard = custom_display.is_none();
        let preview = if boss_controller || boss_runtime_support {
            None
        } else if uses_standard {
            lm_render::render_lunar_magic_standard_sprite_with_mode(placement.sprite_number, {
                let mut mode = standard_sprite_preview_mode(
                    placement,
                    vertical,
                    level_mode,
                    sprite_tileset,
                    sprite_memory_index,
                    animation_phase,
                    standard_8a_count,
                );
                mode.alternate_display = silver_pow_active;
                mode
            })
        } else {
            custom_preview
        };
        if uses_standard && placement.sprite_number == 0x8a {
            standard_8a_count = standard_8a_count.saturating_add(1);
        }
        let is_selected = selected_group.contains(&placement.token_index)
            || selected_group.is_empty() && placement.token_index == selected;
        if selected_only && !is_selected {
            continue;
        }
        let mut interactive_rect = resolved_sprite_preview_bounds(
            marker,
            preview.as_deref(),
            external_preview.as_deref(),
            cell_size,
        );
        if boss_controller && placement.sprite_number == 0xa9 {
            interactive_rect = egui::Rect::from_min_max(
                marker.center() - egui::vec2(1.25 * cell_size, 2.25 * cell_size),
                marker.center() + egui::vec2(1.25 * cell_size, 0.75 * cell_size),
            );
        }
        bounds.insert(placement.token_index, interactive_rect);
        if boss_controller {
            if placement.sprite_number == 0xa9 {
                // One stream controller ($A9) initializes all four runtime
                // Reznors. Draw the complete generated group exactly once.
                if reznor_controller_count == 1 {
                    let arena_origin = boss_arena_origin(painter, cell_size);
                    for (sequence, (x, y)) in REZNOR_RUNTIME_FIGURES.into_iter().enumerate() {
                        paint_reznor_controller(
                            painter,
                            boss_texture,
                            arena_origin + egui::vec2(x * cell_size, y * cell_size),
                            cell_size,
                            sequence,
                            animation_phase.wrapping_add(sequence as u8),
                        );
                    }
                }
            } else if placement.sprite_number == 0x29 && matches!(placement.first_byte >> 4, 5 | 6)
            {
                // Wendy/Lemmy's sole stream controller creates two dummy $29
                // sprites ($03CCE8). Preview the real figure plus both decoys
                // at three deterministic legal spawn columns.
                if koopa_kid_controller_count == 0 {
                    let arena_origin = boss_arena_origin(painter, cell_size);
                    let identity = (placement.first_byte >> 4).min(6);
                    for (sequence, (x, y)) in WENDY_LEMMY_RUNTIME_FIGURES.into_iter().enumerate() {
                        let figure = egui::Rect::from_center_size(
                            arena_origin + egui::vec2(x * cell_size, y * cell_size),
                            egui::vec2(cell_size.max(9.0), cell_size.max(9.0)) * 1.5,
                        );
                        if let Some(texture) = boss_texture.or(texture) {
                            // Pipe foreground masks the lower OAM pieces as
                            // the real boss and puppets emerge.
                            let emergence_painter =
                                painter.with_clip_rect(egui::Rect::from_min_max(
                                    painter.clip_rect().min,
                                    egui::pos2(
                                        painter.clip_rect().max.x,
                                        arena_origin.y + 9.0 * cell_size,
                                    ),
                                ));
                            paint_wendy_lemmy_oam(
                                &emergence_painter,
                                texture,
                                figure.center(),
                                cell_size,
                                identity,
                                sequence,
                            );
                        } else {
                            paint_boss_controller_marker(painter, figure, 0x29, identity);
                        }
                    }
                }
                koopa_kid_controller_count = koopa_kid_controller_count.saturating_add(1);
            } else {
                let identity = (placement.first_byte >> 4).min(6);
                if placement.sprite_number == 0xa0 {
                    if let Some(texture) = mode7_boss_texture {
                        painter.image(
                            texture.id(),
                            egui::Rect::from_center_size(
                                marker.center(),
                                egui::vec2(5.0 * cell_size, 7.5 * cell_size),
                            ),
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                            egui::Color32::WHITE,
                        );
                    } else {
                        paint_boss_controller_marker(
                            painter,
                            marker,
                            placement.sprite_number,
                            identity,
                        );
                    }
                } else if placement.sprite_number == 0x29 && matches!(identity, 3 | 4) {
                    if let Some(texture) = boss_texture {
                        paint_iggy_larry_oam(
                            painter,
                            texture,
                            marker.center() + egui::vec2(0.0, 2.0 * cell_size),
                            cell_size,
                            identity,
                        );
                    } else {
                        paint_boss_controller_marker(
                            painter,
                            marker,
                            placement.sprite_number,
                            identity,
                        );
                    }
                } else if placement.sprite_number == 0x29 && identity <= 2 {
                    if let Some(texture) = mode7_boss_texture {
                        painter.image(
                            texture.id(),
                            egui::Rect::from_center_size(
                                marker.center(),
                                egui::vec2(2.0 * cell_size, 2.0 * cell_size),
                            ),
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                            egui::Color32::WHITE,
                        );
                    } else {
                        paint_boss_controller_marker(
                            painter,
                            marker,
                            placement.sprite_number,
                            identity,
                        );
                    }
                } else {
                    paint_boss_controller_marker(
                        painter,
                        marker,
                        placement.sprite_number,
                        identity,
                    );
                }
            }
        }
        if let (Some(texture), Some(parts)) = (boss_texture.or(texture), preview.as_deref()) {
            for part in parts {
                draw_sprite_preview_definition_tinted(
                    painter,
                    texture,
                    animated_texture,
                    wrap_horizontal_sprite_preview_rect(
                        sprite_preview_part_rect(marker, part.x, part.y, cell_size),
                        target,
                        cell_size,
                        vertical,
                    ),
                    part.subtiles,
                    // Lunar Magic draws $E1's ghost definition at 50% opacity while keeping
                    // its separate $114 star overlay opaque. egui tint colors are premultiplied;
                    // white-with-alpha would gamma-adjust this to roughly 75% opacity.
                    if uses_standard
                        && level_mode == 0x0c
                        && matches!(placement.sprite_number, 0x38..=0x39)
                    {
                        egui::Color32::from_rgba_premultiplied(127, 127, 127, 128)
                    } else {
                        sprite_preview_source_tint(
                            uses_standard.then_some(placement.sprite_number),
                            part.definition_index,
                        )
                    },
                );
            }
        } else if let Some(parts) = external_preview.as_deref()
            && parts
                .iter()
                .all(|part| external_textures.contains_key(part))
        {
            for part in parts {
                let texture = &external_textures[part];
                draw_external_sprite_part(
                    painter,
                    texture,
                    sprite_preview_part_rect(marker, part.x, part.y, cell_size),
                );
            }
        } else if !boss_controller
            && editor_overlays
            && should_draw_unresolved_sprite_marker(uses_standard, placement.sprite_number)
        {
            overlay_painter.rect_filled(
                marker,
                marker.width() / 2.0,
                if is_selected {
                    egui::Color32::LIGHT_RED
                } else {
                    egui::Color32::from_rgb(220, 70, 70)
                },
            );
            overlay_painter.text(
                marker.center(),
                egui::Align2::CENTER_CENTER,
                format!("{:02X}", placement.sprite_number),
                egui::FontId::monospace(7.0),
                egui::Color32::WHITE,
            );
        }
        if (editor_overlays || selection_visible) && is_selected {
            overlay_painter.rect_stroke(
                interactive_rect,
                marker.width() / 2.0,
                egui::Stroke::new(2.0_f32, egui::Color32::YELLOW),
                egui::StrokeKind::Inside,
            );
        }
        if cursor.is_some_and(|position| interactive_rect.contains(position)) {
            hit = Some(placement.token_index);
        }
    }
    SpritePlacementDrawResult { hit, bounds }
}

pub(super) fn paint_wendy_lemmy_oam(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    origin: egui::Pos2,
    cell: f32,
    identity: u8,
    sequence: usize,
) {
    if identity == 5 {
        // CODE_03D484's exact legal emerged composition.  The real Lemmy uses
        // animation frame 0 (five 16x16 pieces); generated dummy sprites use
        // frame $14 (the three-piece Lemmy puppet).  The previous code read
        // poses from a sprite-sheet layout instead of the runtime tables and
        // consequently selected unrelated white/orange characters.
        let scale = cell / 16.0;
        let normal = [
            (-8_i8, 4_i8, 0x20_u8, 0x15_u8, true),
            (8, 4, 0x20, 0x55, true),
            (-8, 20, 0x26, 0x15, true),
            (8, 20, 0x26, 0x55, true),
            (0, 0, 0x08, 0x15, true),
        ];
        let puppet = [
            (-8_i8, 5_i8, 0x4e_u8, 0x17_u8, true),
            (8, 5, 0x4e, 0x57, true),
            (0, 3, 0x60, 0x17, true),
        ];
        let parts: &[(i8, i8, u8, u8, bool)] = if sequence == 0 { &normal } else { &puppet };
        for &(x, y, tile, flags, large) in parts {
            paint_authentic_oam_tile(
                painter,
                texture,
                origin + egui::vec2(f32::from(x) * scale, f32::from(y) * scale),
                cell,
                tile,
                flags,
                large,
            );
        }
        return;
    }
    // Runtime frame $0C from CODE_03D484 is the legal pipe-emergence frame:
    // DATA_03D456/$46D select two entries at frame-base $48, whose exact
    // X/Y/tile/size values are (-8,0,$2A,large) and (8,0,$2A,large).
    // Frame zero is the full standing body and must not be shown floating
    // several tiles above a pipe as the old synthetic preview did.
    let flags = if identity == 6 { 0x09 } else { 0x05 };
    let scale = cell / 16.0;
    for (x, tile_flags) in [(-8_i8, flags), (8, flags | 0x40)] {
        let top_left = origin + egui::vec2(f32::from(x) * scale, 0.0);
        paint_authentic_oam_tile(
            painter,
            texture,
            top_left,
            cell,
            0x2a,
            tile_flags | 0x10,
            true,
        );
    }
}

pub(super) fn paint_iggy_larry_oam(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    origin: egui::Pos2,
    cell: f32,
    identity: u8,
) {
    // Walking frame 0 from Spr029_KoopaKid_IggyLarry_Draw ($01FEBC).
    // Iggy substitutes character $06 for the first entry; Larry uses $00.
    let first_tile = if identity == 3 { 0x06 } else { 0x00 };
    let flags = if identity == 3 { 0x37 } else { 0x3b };
    for &(x, y, tile, large) in &[
        (-9_i8, -6_i8, first_tile, true),
        (-1, -14, 0x0c, false),
        (0, 0, 0x02, true),
        (-8, 9, 0x0a, false),
    ] {
        paint_authentic_oam_tile(
            painter,
            texture,
            origin + egui::vec2(f32::from(x) * cell / 16.0, f32::from(y) * cell / 16.0),
            cell,
            tile,
            flags,
            large,
        );
    }
}

pub(super) fn paint_authentic_oam_tile(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    top_left: egui::Pos2,
    cell: f32,
    character: u8,
    flags: u8,
    large: bool,
) {
    let side = if large { cell } else { cell / 2.0 };
    let target = egui::Rect::from_min_size(top_left, egui::vec2(side, side));
    if !large {
        draw_sprite_atlas_subtile(
            painter,
            texture,
            target,
            authentic_oam_atlas_word(character, flags),
            egui::Color32::WHITE,
        );
        return;
    }
    let flip_x = flags & 0x40 != 0;
    let flip_y = flags & 0x80 != 0;
    for display_y in 0..2_u8 {
        for display_x in 0..2_u8 {
            let source_x = if flip_x { 1 - display_x } else { display_x };
            let source_y = if flip_y { 1 - display_y } else { display_y };
            let subtile = character
                .wrapping_add(source_x)
                .wrapping_add(source_y.wrapping_mul(16));
            let minimum = top_left
                + egui::vec2(
                    f32::from(display_x) * side / 2.0,
                    f32::from(display_y) * side / 2.0,
                );
            draw_sprite_atlas_subtile(
                painter,
                texture,
                egui::Rect::from_min_size(minimum, egui::vec2(side / 2.0, side / 2.0)),
                authentic_oam_atlas_word(subtile, flags),
                egui::Color32::WHITE,
            );
        }
    }
}

pub(super) fn authentic_oam_atlas_word(character: u8, flags: u8) -> u16 {
    // SNES OBJ OAM is `vhoopppN cccccccc`; the editor atlas descriptor is
    // `vh-ppp-N cccccccc`. Drop priority and move the three palette bits one
    // position upward while retaining name-table selection and flips.
    u16::from(character)
        | (u16::from(flags & 0x01) << 8)
        | (u16::from(flags & 0x0e) << 9)
        | (u16::from(flags & 0xc0) << 8)
}

pub(super) fn sprite_preview_part_rect(
    marker: egui::Rect,
    x: i16,
    y: i16,
    cell_size: f32,
) -> egui::Rect {
    marker.translate(egui::vec2(
        f32::from(x) * cell_size / 16.0,
        f32::from(y) * cell_size / 16.0,
    ))
}

pub(super) fn wrap_horizontal_sprite_preview_rect(
    mut part: egui::Rect,
    canvas: egui::Rect,
    cell_size: f32,
    vertical: bool,
) -> egui::Rect {
    if vertical || canvas.height() <= 0.0 || cell_size <= 0.0 {
        return part;
    }
    while part.min.y >= canvas.max.y {
        part = part.translate(egui::vec2(16.0 * cell_size, -canvas.height()));
    }
    part
}

pub(super) fn sprite_preview_bounds(
    marker: egui::Rect,
    offsets: impl IntoIterator<Item = (i16, i16)>,
    cell_size: f32,
) -> egui::Rect {
    offsets.into_iter().fold(marker, |bounds, (x, y)| {
        bounds.union(sprite_preview_part_rect(marker, x, y, cell_size))
    })
}

pub(super) fn resolved_sprite_preview_bounds(
    marker: egui::Rect,
    atlas_parts: Option<&[lm_render::StandardSpritePreviewTile]>,
    remapped_parts: Option<&[lm_render::RemappedCustomSpritePreviewTile]>,
    cell_size: f32,
) -> egui::Rect {
    if let Some(parts) = atlas_parts {
        sprite_preview_bounds(marker, parts.iter().map(|part| (part.x, part.y)), cell_size)
    } else if let Some(parts) = remapped_parts {
        sprite_preview_bounds(marker, parts.iter().map(|part| (part.x, part.y)), cell_size)
    } else {
        marker
    }
}

pub(super) fn should_draw_unresolved_sprite_marker(uses_standard: bool, sprite_number: u8) -> bool {
    !uses_standard
        || lm_render::lunar_magic_standard_sprite_preview_source(sprite_number)
            != lm_render::StandardSpritePreviewSource::NativeEmpty
}

pub(crate) fn standard_sprite_preview_mode(
    placement: &lm_level::NativeSpritePlacement,
    vertical: bool,
    level_mode: u8,
    sprite_tileset: u8,
    sprite_memory_index: u8,
    animation_phase: u8,
    sprite_8a_sequence_index: u8,
) -> lm_render::StandardSpritePreviewMode {
    lm_render::StandardSpritePreviewMode {
        placement_first: placement.packed_display_position(),
        serialized_first_byte: placement.first_byte,
        placement_major: placement.major,
        placement_minor: placement.minor,
        level_mode,
        extra_bits: placement.extra_bits,
        sprite_graphics_mode: sprite_tileset,
        wide_context: if sprite_memory_index == 1 {
            lm_render::StandardSpriteWideContext::ValidLong64
        } else {
            lm_render::StandardSpriteWideContext::ValidShort
        },
        animation_phase,
        sprite_8a_sequence_index,
        level_orientation: if vertical {
            lm_render::StandardLevelOrientation::Vertical
        } else {
            lm_render::StandardLevelOrientation::Horizontal
        },
        ..lm_render::StandardSpritePreviewMode::default()
    }
}

pub(super) fn sprite_animation_phase(seconds: f64) -> u8 {
    if let Ok(phase) = std::env::var("LM_NATIVE_ANIMATION_PHASE")
        && let Ok(phase) = phase.parse::<u8>()
        && phase < 8
    {
        return phase / 2;
    }
    if !seconds.is_finite() || seconds <= 0.0 {
        return 0;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let ticks = (seconds * 8.0).floor() as u64;
    u8::try_from(ticks & 3).expect("two-bit animation phase")
}

pub(super) fn map16_animation_phase(seconds: f64) -> u8 {
    if let Ok(phase) = std::env::var("LM_NATIVE_ANIMATION_PHASE")
        && let Ok(phase) = phase.parse::<u8>()
        && phase < 8
    {
        return phase;
    }
    if !seconds.is_finite() || seconds <= 0.0 {
        return 0;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let ticks = (seconds * (1000.0 / 60.0)).floor() as u64;
    u8::try_from(ticks & 7).expect("three-bit animation phase")
}

pub(super) fn external_sprite_definition(
    document: Option<&lm_app::NativeMap16SidecarDocument>,
    index: u16,
) -> Option<[u16; 4]> {
    let lm_app::NativeMap16SidecarDocument::M16(sidecar) = document? else {
        return None;
    };
    let tile = sidecar.tile(usize::from(index))?;
    Some([
        tile.top_left.0,
        tile.top_right.0,
        tile.bottom_left.0,
        tile.bottom_right.0,
    ])
}

#[cfg(test)]
pub(super) type ObjectDrawLayer<'a> = (&'a [ObjectRecord], &'a [lm_level::NativeObjectPlacement]);

#[cfg(test)]
pub(super) fn object_draw_layers<'a>(
    layer2_records: &'a [ObjectRecord],
    layer2_placements: &'a [lm_level::NativeObjectPlacement],
    layer1_records: &'a [ObjectRecord],
    layer1_placements: &'a [lm_level::NativeObjectPlacement],
) -> [ObjectDrawLayer<'a>; 2] {
    [
        (layer2_records, layer2_placements),
        (layer1_records, layer1_placements),
    ]
}

#[derive(Clone, Copy)]
pub(super) struct SpriteRasterAssets<'a> {
    pub(super) external: &'a lm_graphics::ExternalSpriteAssets,
    pub(super) foreground_tiles: &'a [lm_graphics::IndexedTile],
    pub(super) layer3_tiles: &'a [lm_graphics::IndexedTile],
    pub(super) vanilla_tiles: &'a [lm_graphics::IndexedTile],
    pub(super) vanilla_palette: Option<&'a lm_graphics::Palette>,
}

pub(super) fn ensure_remapped_placement_textures(
    context: &egui::Context,
    textures: &mut HashMap<lm_render::RemappedCustomSpritePreviewTile, egui::TextureHandle>,
    custom_sprites: Option<&lm_level::SscResolvedTable>,
    assets: SpriteRasterAssets<'_>,
    custom_map16: Option<&lm_app::NativeMap16SidecarDocument>,
    placements: &[lm_level::NativeSpritePlacement],
) {
    let Some(table) = custom_sprites else {
        return;
    };
    for placement in placements {
        let Some(sprite) = table.default_display(placement.sprite_number, placement.extra_bits)
        else {
            continue;
        };
        let Some(parts) =
            lm_render::render_remapped_lunar_magic_custom_sprite_with(table, sprite, |index| {
                external_sprite_definition(custom_map16, index)
            })
        else {
            continue;
        };
        ensure_remapped_part_textures(context, textures, &parts, assets);
    }
}

pub(super) fn ensure_remapped_part_textures(
    context: &egui::Context,
    textures: &mut HashMap<lm_render::RemappedCustomSpritePreviewTile, egui::TextureHandle>,
    parts: &[lm_render::RemappedCustomSpritePreviewTile],
    assets: SpriteRasterAssets<'_>,
) {
    for part in parts {
        if textures.contains_key(part) {
            continue;
        }
        let Some(canvas) = lm_render::raster_remapped_custom_sprite_tile_with(
            part,
            |global_tile| resolve_ssc_graphics_tile(assets, global_tile),
            |source, palette, color| match source {
                Some(source) => assets.external.palette_color(source, palette, color),
                None => ordinary_ssc_palette_color(
                    assets.vanilla_palette?,
                    part.graphics_base,
                    palette,
                    color,
                ),
            },
        ) else {
            continue;
        };
        let rgba = canvas
            .pixels()
            .iter()
            .flat_map(|pixel| [pixel.red, pixel.green, pixel.blue, pixel.alpha])
            .collect::<Vec<_>>();
        let image =
            egui::ColorImage::from_rgba_unmultiplied([canvas.width(), canvas.height()], &rgba);
        let texture = context.load_texture(
            format!(
                "ssc-external-{:04X}-{:04X}-{:04X}",
                part.definition_index,
                part.graphics_base,
                part.palette_source.unwrap_or(0)
            ),
            image,
            egui::TextureOptions::NEAREST,
        );
        textures.insert(*part, texture);
    }
}

pub(super) fn resolve_ssc_graphics_tile(
    assets: SpriteRasterAssets<'_>,
    global_tile: u16,
) -> Option<&lm_graphics::IndexedTile> {
    if global_tile >= lm_graphics::EXTERNAL_SPRITE_GRAPHICS_BASE_TILE {
        return assets.external.graphics_tile(global_tile);
    }
    if let Some(layer3_tile) = global_tile.checked_sub(0x900)
        && layer3_tile < 0x400
    {
        return assets.layer3_tiles.get(usize::from(layer3_tile));
    }
    if let Some(sprite_tile) = global_tile.checked_sub(0x400)
        && sprite_tile < 0x400
    {
        return assets.vanilla_tiles.get(usize::from(sprite_tile));
    }
    assets.foreground_tiles.get(usize::from(global_tile))
}

pub(super) fn ordinary_ssc_palette_color(
    palette: &lm_graphics::Palette,
    graphics_base: u16,
    subtile_palette: u8,
    color: u8,
) -> Option<lm_graphics::Rgb8> {
    if subtile_palette > 7 || !(1..=15).contains(&color) {
        return None;
    }
    let base_row = usize::from(graphics_base != 0) * 8;
    let row = base_row.checked_add(usize::from(subtile_palette))?;
    palette
        .colors
        .get(row.checked_mul(16)?.checked_add(usize::from(color))?)
        .copied()
        .map(lm_graphics::Bgr555::to_rgb8)
}

pub(super) fn draw_external_sprite_part(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    target: egui::Rect,
) {
    painter.image(
        texture.id(),
        target,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
}

pub(crate) fn draw_sprite_preview_definition(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    target: egui::Rect,
    subtiles: [u16; 4],
) {
    draw_sprite_preview_definition_tinted(
        painter,
        texture,
        None,
        target,
        subtiles,
        egui::Color32::WHITE,
    );
}

pub(super) fn draw_sprite_preview_definition_tinted(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    animated_texture: Option<&egui::TextureHandle>,
    target: egui::Rect,
    subtiles: [u16; 4],
    tint: egui::Color32,
) {
    for (quadrant, word) in subtiles.into_iter().enumerate() {
        let half = target.size() / 2.0;
        let (x, y) = sprite_definition_quadrant_position(quadrant);
        let minimum = target.min + egui::vec2(f32::from(x) * half.x, f32::from(y) * half.y);
        draw_sprite_atlas_subtile(
            painter,
            sprite_preview_texture(texture, animated_texture, word),
            egui::Rect::from_min_size(minimum, half),
            word,
            tint,
        );
    }
}

pub(super) fn sprite_preview_texture<'a>(
    texture: &'a egui::TextureHandle,
    animated_texture: Option<&'a egui::TextureHandle>,
    word: u16,
) -> &'a egui::TextureHandle {
    // Lunar Magic's decoded animation cache supplies sprite tile page 2. Page 0
    // remains backed by the four ordinary SP slots even when its low tile number
    // overlaps an animation destination. Applying the animated atlas globally
    // turns definition $1CB's page-0 gray blocks into animation-group-$12 lines.
    if sprite_preview_uses_animated_page(word) {
        animated_texture.unwrap_or(texture)
    } else {
        texture
    }
}

pub(super) const fn sprite_preview_uses_animated_page(word: u16) -> bool {
    word & 0x0200 != 0
}

pub(super) const fn standard_sprite_preview_tint(
    sprite_number: u8,
    definition_index: u16,
) -> egui::Color32 {
    if (sprite_number == 0xe1 && definition_index == 0x1b8)
        || (sprite_number == 0x90 && definition_index >= 0x1c0 && definition_index <= 0x1f3)
    {
        egui::Color32::from_rgba_premultiplied(127, 127, 127, 128)
    } else {
        egui::Color32::WHITE
    }
}

pub(super) fn sprite_definition_quadrant_position(quadrant: usize) -> (u16, u16) {
    (
        u16::try_from(quadrant / 2).expect("quadrant x fits u16"),
        u16::try_from(quadrant % 2).expect("quadrant y fits u16"),
    )
}

pub(super) fn draw_sprite_atlas_subtile(
    painter: &egui::Painter,
    texture: &egui::TextureHandle,
    target: egui::Rect,
    word: u16,
    tint: egui::Color32,
) {
    // Bit $200 selects Lunar Magic's separately materialized animated sprite page. The caller
    // has already selected that page's texture, so its UV address is the remaining nine-bit
    // tile index. Keeping the page bit here incorrectly advances into the next palette band.
    let tile = usize::from(word & 0x01ff);
    let palette = usize::from((word >> 10) & 7);
    let slot = tile / 128;
    let within_slot = tile % 128;
    let column = slot % 2 * 16 + within_slot % 16;
    let row = palette * 16 + slot / 2 * 8 + within_slot / 16;
    let column = u16::try_from(column).expect("sprite atlas has 32 columns");
    let row = u16::try_from(row).expect("sprite atlas has 128 rows");
    let mut minimum = egui::pos2(f32::from(column) / 32.0, f32::from(row) / 128.0);
    let mut maximum = egui::pos2(f32::from(column + 1) / 32.0, f32::from(row + 1) / 128.0);
    if word & 0x4000 != 0 {
        std::mem::swap(&mut minimum.x, &mut maximum.x);
    }
    if word & 0x8000 != 0 {
        std::mem::swap(&mut minimum.y, &mut maximum.y);
    }
    let uv = egui::Rect::from_min_max(minimum, maximum);
    painter.image(texture.id(), target, uv, tint);
}

pub(super) fn header_row(ui: &mut egui::Ui, label: &str, value: &mut u8, maximum: u8) {
    ui.label(label);
    ui.add(egui::DragValue::new(value).range(0..=maximum));
    ui.end_row();
}

pub(super) fn sprite_save_constraint(
    ui: &mut egui::Ui,
    catalog: Option<&LocalizationCatalog>,
    controller: Option<&LevelController>,
) {
    let Some(controller) = controller else {
        return;
    };
    match controller.sprite_encoded_lengths() {
        Ok((original, staged)) if staged > original => {
            ui.small(
                vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelSpriteStreamRelocateFormat,
                )
                .replace("{original}", &original.to_string())
                .replace("{staged}", &staged.to_string()),
            );
        }
        Ok((original, staged)) => {
            ui.small(
                vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelSpriteStreamInPlaceFormat,
                )
                .replace("{original}", &original.to_string())
                .replace("{staged}", &staged.to_string()),
            );
        }
        Err(error) => {
            ui.colored_label(
                egui::Color32::RED,
                vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelSpriteStreamErrorFormat,
                )
                .replace("{error}", &error.to_string()),
            );
        }
    }
}

pub(super) fn show_compact_object_fields(
    ui: &mut egui::Ui,
    catalog: Option<&LocalizationCatalog>,
    id: &str,
    form: &mut ObjectForm,
) {
    if form.screen_exit.is_some() || form.screen_jump.is_some() {
        ui.small(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelSelectOrdinaryLayer2Object,
        ));
        return;
    }
    egui::Grid::new(id).show(ui, |ui| {
        header_row(
            ui,
            &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelCommand),
            &mut form.command_id,
            0x3f,
        );
        header_row(
            ui,
            &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelParameter),
            &mut form.parameter,
            0xff,
        );
        header_row(
            ui,
            &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelCoordinateA),
            &mut form.first_coordinate,
            0x0f,
        );
        header_row(
            ui,
            &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelCoordinateB),
            &mut form.second_coordinate,
            0x0f,
        );
        ui.label(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelAdvanceScreen,
        ));
        ui.checkbox(&mut form.advances_screen, "");
        ui.end_row();
    });
}

pub(super) fn show_modeless_sprite_properties(
    ui: &mut egui::Ui,
    catalog: Option<&LocalizationCatalog>,
    form: &mut SpriteForm,
) {
    if !form.semantic_record {
        ui.small(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelSpriteControlNoProperties,
        ));
        return;
    }
    egui::Grid::new("modeless-sprite-properties").show(ui, |ui| {
        header_row(
            ui,
            &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelSpriteNumber),
            &mut form.sprite_number,
            0xff,
        );
        header_row(
            ui,
            &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelScreen),
            &mut form.screen,
            0xff,
        );
        header_row(
            ui,
            &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelX),
            &mut form.x,
            0x0f,
        );
        header_row(
            ui,
            &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelY),
            &mut form.y_low,
            0x0f,
        );
        header_row(
            ui,
            &vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelExtraBits),
            &mut form.extra_bits,
            0x0f,
        );
    });
}

pub(super) fn manual_record_field(
    ui: &mut egui::Ui,
    catalog: Option<&LocalizationCatalog>,
    encoded: &mut String,
) {
    ui.horizontal(|ui| {
        ui.label(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelBytes));
        ui.text_edit_singleline(encoded).on_hover_text(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelNativeBytesHelp,
        ));
    });
    ui.small(vanilla_text(
        catalog,
        ExtendedUiTextKey::VanillaLevelRecordValidationHelp,
    ));
}

pub(super) fn show_raw_object_record(
    ui: &mut egui::Ui,
    catalog: Option<&LocalizationCatalog>,
    id: &str,
    form: &mut ObjectForm,
) {
    egui::CollapsingHeader::new(vanilla_text(
        catalog,
        ExtendedUiTextKey::VanillaLevelRawObjectRecord,
    ))
    .id_salt(id)
    .show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelBytes));
            ui.text_edit_singleline(&mut form.encoded)
                .on_hover_text(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelRawObjectBytesHelp,
                ));
        });
        ui.small(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelRawObjectPreservationHelp,
        ));
    });
}

#[allow(clippy::too_many_lines)]
pub(super) fn show_standard_object_resize_fields(
    ui: &mut egui::Ui,
    catalog: Option<&LocalizationCatalog>,
    model: Option<lm_render::StandardObjectResizeModel>,
    form: &mut ObjectForm,
) {
    let Some(model) = model else {
        return;
    };
    ui.group(|ui| {
        ui.label(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelAuthenticatedObjectSize,
        ));
        egui::Grid::new(("standard-object-resize", ui.id())).show(ui, |ui| match model {
            lm_render::StandardObjectResizeModel::ParameterNibbles => {
                let mut major = (form.parameter >> 4) + 1;
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelMajorAxisTiles,
                ));
                if ui
                    .add(egui::DragValue::new(&mut major).range(1..=16))
                    .changed()
                {
                    form.parameter = set_standard_object_major_tiles(model, form.parameter, major)
                        .expect("bounded major-axis control");
                }
                ui.end_row();
                let mut minor = (form.parameter & 0x0f) + 1;
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelMinorAxisTiles,
                ));
                if ui
                    .add(egui::DragValue::new(&mut minor).range(1..=16))
                    .changed()
                {
                    form.parameter =
                        set_standard_object_minor_tiles(model, form.parameter, u16::from(minor))
                            .expect("bounded minor-axis control");
                }
                ui.end_row();
            }
            lm_render::StandardObjectResizeModel::SwappedParameterNibbles => {
                let mut major = (form.parameter & 0x0f) + 1;
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelMajorAxisTiles,
                ));
                if ui
                    .add(egui::DragValue::new(&mut major).range(1..=16))
                    .changed()
                {
                    form.parameter = set_standard_object_major_tiles(model, form.parameter, major)
                        .expect("bounded swapped major-axis control");
                }
                ui.end_row();
                let mut minor = (form.parameter >> 4) + 1;
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelMinorAxisTiles,
                ));
                if ui
                    .add(egui::DragValue::new(&mut minor).range(1..=16))
                    .changed()
                {
                    form.parameter =
                        set_standard_object_minor_tiles(model, form.parameter, u16::from(minor))
                            .expect("bounded swapped minor-axis control");
                }
                ui.end_row();
            }
            lm_render::StandardObjectResizeModel::MajorNibble => {
                let mut major = (form.parameter >> 4) + 1;
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelMajorAxisTiles,
                ));
                if ui
                    .add(egui::DragValue::new(&mut major).range(1..=16))
                    .changed()
                {
                    form.parameter = set_standard_object_major_tiles(model, form.parameter, major)
                        .expect("bounded major-axis control");
                }
                ui.end_row();
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelMinorAxisTiles,
                ));
                ui.label(
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelFixedFormat)
                        .replace("{count}", "1"),
                );
                ui.end_row();
            }
            lm_render::StandardObjectResizeModel::MinorNibble { fixed_major_tiles } => {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelMajorAxisTiles,
                ));
                ui.label(
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelFixedFormat)
                        .replace("{count}", &fixed_major_tiles.to_string()),
                );
                ui.end_row();
                let mut minor = (form.parameter & 0x0f) + 1;
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelMinorAxisTiles,
                ));
                if ui
                    .add(egui::DragValue::new(&mut minor).range(1..=16))
                    .changed()
                {
                    form.parameter =
                        set_standard_object_minor_tiles(model, form.parameter, u16::from(minor))
                            .expect("bounded minor-axis control");
                }
                ui.end_row();
            }
            lm_render::StandardObjectResizeModel::MajorByte { fixed_minor_tiles } => {
                let mut major = u16::from(form.parameter) + 1;
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelMajorAxisTiles,
                ));
                if ui
                    .add(egui::DragValue::new(&mut major).range(1..=256))
                    .changed()
                {
                    form.parameter = set_standard_object_major_byte_tiles(model, major)
                        .expect("bounded full-byte major-axis control");
                }
                ui.end_row();
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelMinorAxisTiles,
                ));
                ui.label(
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelFixedFormat)
                        .replace("{count}", &fixed_minor_tiles.to_string()),
                );
                ui.end_row();
            }
            lm_render::StandardObjectResizeModel::MinorByte { fixed_major_tiles } => {
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelMajorAxisTiles,
                ));
                ui.label(
                    vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelFixedFormat)
                        .replace("{count}", &fixed_major_tiles.to_string()),
                );
                ui.end_row();
                let mut minor = u16::from(form.parameter) + 1;
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelMinorAxisTiles,
                ));
                if ui
                    .add(egui::DragValue::new(&mut minor).range(1..=256))
                    .changed()
                {
                    form.parameter = set_standard_object_minor_tiles(model, form.parameter, minor)
                        .expect("bounded full-byte minor-axis control");
                }
                ui.end_row();
            }
            lm_render::StandardObjectResizeModel::ExtendedCommand27Axes => {
                let (mut horizontal, mut vertical) = form.extended_command27_size.unwrap_or((1, 1));
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelHorizontalTiles,
                ));
                ui.add(egui::DragValue::new(&mut horizontal).range(1..=128));
                ui.end_row();
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelVerticalTiles,
                ));
                ui.add(egui::DragValue::new(&mut vertical).range(1..=128));
                ui.end_row();
                form.extended_command27_size = Some((horizontal, vertical));
            }
            lm_render::StandardObjectResizeModel::Fixed => {
                ui.label(vanilla_text(catalog, ExtendedUiTextKey::VanillaLevelSize));
                ui.label(vanilla_text(
                    catalog,
                    ExtendedUiTextKey::VanillaLevelFixedByHandler,
                ));
                ui.end_row();
            }
        });
        ui.small(vanilla_text(
            catalog,
            ExtendedUiTextKey::VanillaLevelResizeHelp,
        ));
    });
}

pub(super) fn set_standard_object_major_tiles(
    model: lm_render::StandardObjectResizeModel,
    parameter: u8,
    tiles: u8,
) -> Result<u8, String> {
    if !(1..=16).contains(&tiles) {
        return Err("major-axis object size must be 1–16 tiles".into());
    }
    match model {
        lm_render::StandardObjectResizeModel::ParameterNibbles
        | lm_render::StandardObjectResizeModel::MajorNibble => {
            Ok(((tiles - 1) << 4) | (parameter & 0x0f))
        }
        lm_render::StandardObjectResizeModel::SwappedParameterNibbles => {
            Ok((parameter & 0xf0) | (tiles - 1))
        }
        _ => Err("active object handler does not encode a resizable major axis".into()),
    }
}

pub(super) fn set_standard_object_minor_tiles(
    model: lm_render::StandardObjectResizeModel,
    parameter: u8,
    tiles: u16,
) -> Result<u8, String> {
    match model {
        lm_render::StandardObjectResizeModel::ParameterNibbles
        | lm_render::StandardObjectResizeModel::MinorNibble { .. } => {
            let tiles = u8::try_from(tiles)
                .ok()
                .filter(|tiles| (1..=16).contains(tiles))
                .ok_or_else(|| "minor-axis nibble size must be 1–16 tiles".to_owned())?;
            Ok((parameter & 0xf0) | (tiles - 1))
        }
        lm_render::StandardObjectResizeModel::MinorByte { .. } => {
            let encoded = tiles
                .checked_sub(1)
                .and_then(|tiles| u8::try_from(tiles).ok())
                .ok_or_else(|| "minor-axis byte size must be 1–256 tiles".to_owned())?;
            Ok(encoded)
        }
        lm_render::StandardObjectResizeModel::SwappedParameterNibbles => {
            let tiles = u8::try_from(tiles)
                .ok()
                .filter(|tiles| (1..=16).contains(tiles))
                .ok_or_else(|| "minor-axis nibble size must be 1–16 tiles".to_owned())?;
            Ok(((tiles - 1) << 4) | (parameter & 0x0f))
        }
        _ => Err("active object handler does not encode a resizable minor axis".into()),
    }
}

pub(super) fn set_standard_object_major_byte_tiles(
    model: lm_render::StandardObjectResizeModel,
    tiles: u16,
) -> Result<u8, String> {
    if !matches!(
        model,
        lm_render::StandardObjectResizeModel::MajorByte { .. }
    ) {
        return Err("active object handler does not encode a full-byte major axis".into());
    }
    tiles
        .checked_sub(1)
        .and_then(|tiles| u8::try_from(tiles).ok())
        .ok_or_else(|| "major-axis byte size must be 1–256 tiles".to_owned())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn resized_standard_object_record_at_canvas_position(
    record: &ObjectRecord,
    placement: lm_level::NativeObjectPlacement,
    model: lm_render::StandardObjectResizeModel,
    position: egui::Pos2,
    canvas: egui::Rect,
    cell: f32,
    vertical: bool,
) -> Result<ObjectRecord, String> {
    let mut resized = record.clone();
    if model == lm_render::StandardObjectResizeModel::ExtendedCommand27Axes {
        if cell <= 0.0 || !canvas.contains(position) {
            return Err("object resize ended outside the native level canvas".into());
        }
        #[allow(
            clippy::cast_possible_truncation,
            reason = "validated finite canvas coordinates are intentionally quantized to tile indexes"
        )]
        let target_x = ((position.x - canvas.left()) / cell).floor() as i32;
        #[allow(
            clippy::cast_possible_truncation,
            reason = "validated finite canvas coordinates are intentionally quantized to tile indexes"
        )]
        let target_y = ((position.y - canvas.top()) / cell).floor() as i32;
        let (origin_x, origin_y) = placement.tile_coordinates(vertical);
        let width = target_x - i32::from(origin_x) + 1;
        let height = target_y - i32::from(origin_y) + 1;
        if width < 1 || height < 1 {
            return Err("object resize handle cannot move before the object origin".into());
        }
        resized
            .set_extended_command27_tile_size(
                u8::try_from(width).map_err(|_| "horizontal object size is too large")?,
                u8::try_from(height).map_err(|_| "vertical object size is too large")?,
            )
            .map_err(|error| error.to_string())?;
        return Ok(resized);
    }
    let parameter = resized_standard_object_parameter_at_canvas_position(
        record, placement, model, position, canvas, cell, vertical,
    )?;
    resized
        .set_parameter(parameter)
        .map_err(|error| error.to_string())?;
    Ok(resized)
}

#[allow(
    clippy::too_many_arguments,
    clippy::cast_possible_truncation,
    reason = "validated finite canvas coordinates are intentionally quantized to tile indexes"
)]
pub(super) fn resized_standard_object_parameter_at_canvas_position(
    record: &ObjectRecord,
    placement: lm_level::NativeObjectPlacement,
    model: lm_render::StandardObjectResizeModel,
    position: egui::Pos2,
    canvas: egui::Rect,
    cell: f32,
    vertical: bool,
) -> Result<u8, String> {
    if cell <= 0.0 || !canvas.contains(position) {
        return Err("object resize ended outside the native level canvas".into());
    }
    let target_x = ((position.x - canvas.left()) / cell).floor() as i32;
    let target_y = ((position.y - canvas.top()) / cell).floor() as i32;
    let (origin_x, origin_y) = placement.tile_coordinates(vertical);
    let width = target_x - i32::from(origin_x) + 1;
    let height = target_y - i32::from(origin_y) + 1;
    let (major, minor) = if vertical {
        (height, width)
    } else {
        (width, height)
    };
    let mut parameter = record.parameter();
    match model {
        lm_render::StandardObjectResizeModel::ParameterNibbles
        | lm_render::StandardObjectResizeModel::SwappedParameterNibbles => {
            if major < 1 || minor < 1 {
                return Err("object resize handle cannot move before the object origin".into());
            }
            parameter = set_standard_object_major_tiles(
                model,
                parameter,
                u8::try_from(major).map_err(|_| "major-axis object size is too large")?,
            )?;
            set_standard_object_minor_tiles(
                model,
                parameter,
                u16::try_from(minor).map_err(|_| "minor-axis object size is too large")?,
            )
        }
        lm_render::StandardObjectResizeModel::MajorNibble => {
            if major < 1 {
                return Err(
                    "major-axis object resize handle cannot move before the object origin".into(),
                );
            }
            set_standard_object_major_tiles(
                model,
                parameter,
                u8::try_from(major).map_err(|_| "major-axis object size is too large")?,
            )
        }
        lm_render::StandardObjectResizeModel::MajorByte { .. } => {
            if major < 1 {
                return Err(
                    "major-axis object resize handle cannot move before the object origin".into(),
                );
            }
            set_standard_object_major_byte_tiles(
                model,
                u16::try_from(major).map_err(|_| "major-axis object size is too large")?,
            )
        }
        lm_render::StandardObjectResizeModel::MinorNibble { .. }
        | lm_render::StandardObjectResizeModel::MinorByte { .. } => {
            if minor < 1 {
                return Err(
                    "minor-axis object resize handle cannot move before the object origin".into(),
                );
            }
            set_standard_object_minor_tiles(
                model,
                parameter,
                u16::try_from(minor).map_err(|_| "minor-axis object size is too large")?,
            )
        }
        lm_render::StandardObjectResizeModel::ExtendedCommand27Axes => {
            Err("extended command $27 sizes are edited through their two native fields".into())
        }
        lm_render::StandardObjectResizeModel::Fixed => {
            Err("active object handler has a fixed size".into())
        }
    }
}

pub(super) fn editor_layer2_layout(
    snapshot: &lm_app::ControllerSnapshot,
    level: u16,
) -> Result<Option<lm_project::LevelLayer2RomLayout>, String> {
    let rom =
        RomImage::from_bytes(snapshot.rom_bytes.clone()).map_err(|error| error.to_string())?;
    lm_profile::smw_us_v1_level_layer2_layout(&rom, usize::from(level))
        .map_err(|error| error.to_string())
}

pub(super) fn editor_level_layout(
    snapshot: &lm_app::ControllerSnapshot,
    level: u16,
) -> Result<lm_project::LevelRomLayout, String> {
    let rom =
        RomImage::from_bytes(snapshot.rom_bytes.clone()).map_err(|error| error.to_string())?;
    let mut layout = lm_profile::smw_us_v1_vanilla_level_layout();
    layout.sprites =
        lm_profile::smw_us_v1_sprite_pointer_table(&rom).map_err(|error| error.to_string())?;
    let sprite_pointer = layout
        .sprites
        .read_snes_pointer(&rom, usize::from(level))
        .map_err(|error| error.to_string())?;
    let sprite_offset = sprite_pointer
        .to_pc(layout.mapper)
        .map_err(|error| error.to_string())?;
    let header = rom
        .read(sprite_offset, 1)
        .map_err(|error| error.to_string())?[0];
    layout.expanded_sprites = lm_level::NativeSpriteStream::header_uses_expanded_framing(header);
    Ok(layout)
}

pub(super) const SMW_US_V1_LEGACY_FEATURE_DISABLE_FLAGS_OFFSET: usize = 0x0007_ffe0;

/// Lunar Magic 3.63's `ReportSpriteCountLimitWarning` uses 128 while its level runtime is enabled
/// (the normal/default state), and 255 for SA-1 or a detected third-party sprite program. The
/// historical 84-sprite fallback belongs to Lunar Magic's disabled-runtime compatibility mode;
/// the Rust editor does not expose that unsafe legacy mode and always writes the supported runtime.
pub(super) fn sprite_count_save_limit(
    mapper: lm_rom::Mapper,
    third_party_sprite_program: bool,
) -> usize {
    if mapper == lm_rom::Mapper::Sa1 || third_party_sprite_program {
        255
    } else {
        128
    }
}

pub(super) fn legacy_sprite_program_uses_255_limit(rom_bytes: &[u8]) -> Result<bool, String> {
    let rom = RomImage::from_bytes(rom_bytes.to_vec()).map_err(|error| error.to_string())?;
    let flags = rom
        .read(SMW_US_V1_LEGACY_FEATURE_DISABLE_FLAGS_OFFSET, 1)
        .map_err(|error| error.to_string())?[0];
    Ok(flags & 1 == 0)
}

pub(super) fn ordinary_sprite_count(sprites: &lm_level::NativeSpriteStream) -> usize {
    sprites.native_placements().len()
}

pub(super) fn vertical_fireball_needs_buoyancy_warning(
    sprites: &lm_level::NativeSpriteStream,
) -> bool {
    let header = lm_level::NativeSpriteHeader::from_raw(sprites.header);
    !header.buoyancy_1()
        && !header.buoyancy_2()
        && sprites
            .native_placements()
            .iter()
            .any(|placement| placement.sprite_number == 0x33)
}

pub(super) fn workspace_tool_width(available_width: f32, requested_width: f32) -> f32 {
    let maximum =
        (available_width - ROM_LEVEL_CANVAS_MIN_WIDTH - ROM_LEVEL_WORKSPACE_DIVIDER_WIDTH)
            .max(ROM_LEVEL_TOOL_PANEL_MIN_WIDTH);
    requested_width.clamp(ROM_LEVEL_TOOL_PANEL_MIN_WIDTH, maximum)
}

pub(super) fn load_animation_textures(
    context: &egui::Context,
    name_prefix: &str,
    images: Vec<egui::ColorImage>,
) -> Vec<egui::TextureHandle> {
    images
        .into_iter()
        .enumerate()
        .map(|(phase, image)| {
            context.load_texture(
                format!("{name_prefix}-phase-{phase}"),
                image,
                egui::TextureOptions::NEAREST,
            )
        })
        .collect()
}

pub(super) fn clamped_scroll_offset(
    requested: f32,
    content_extent: f32,
    viewport_extent: f32,
) -> f32 {
    requested.clamp(0.0, (content_extent - viewport_extent).max(0.0))
}

pub(super) fn canvas_navigation_screen(scroll_offset: f32, cell: f32, screen_count: u16) -> u16 {
    if !scroll_offset.is_finite() || !cell.is_finite() || cell <= 0.0 || screen_count == 0 {
        return 0;
    }
    ((scroll_offset.max(0.0) / (cell * 16.0)).floor() as u16).min(screen_count - 1)
}

pub(super) fn fitted_snes_viewport_cell(available: egui::Vec2, zoom_percent: u16) -> f32 {
    const TILE_PIXELS: f32 = 16.0;
    const VIEWPORT_WIDTH: f32 = 256.0;
    const VIEWPORT_HEIGHT: f32 = 224.0;
    let horizontal_scale = available.x.max(1.0) / VIEWPORT_WIDTH;
    // `available` is measured after the toolbar and instruction row have been laid out, so it is
    // already the canvas pane's complete inner rectangle. Reserving caption space here would
    // count that row twice and leave an avoidable border, especially after maximizing the window.
    let vertical_scale = available.y.max(1.0) / VIEWPORT_HEIGHT;
    // Preserve the complete camera frame. Any surplus pane extent shows adjacent level content or
    // the level backdrop on that axis; it must never be obtained by distorting square game pixels.
    let fitted_pixel_scale = horizontal_scale.min(vertical_scale).max(1.0 / TILE_PIXELS);
    let zoom_steps = f32::from(clamp_canvas_zoom(zoom_percent)) / 100.0;
    (fitted_pixel_scale * zoom_steps).max(1.0 / TILE_PIXELS) * TILE_PIXELS
}

pub(super) fn centered_snes_viewport_surplus(
    available: egui::Vec2,
    viewport: egui::Vec2,
) -> egui::Vec2 {
    egui::vec2(
        ((available.x - viewport.x) * 0.5).max(0.0),
        ((available.y - viewport.y) * 0.5).max(0.0),
    )
}

pub(super) fn covering_world_origin(
    canvas: egui::Rect,
    world_size: egui::Vec2,
    preferred: egui::Pos2,
) -> egui::Pos2 {
    let axis = |canvas_min: f32, canvas_max: f32, world_extent: f32, preferred: f32| {
        let canvas_extent = canvas_max - canvas_min;
        if world_extent >= canvas_extent {
            preferred.clamp(canvas_max - world_extent, canvas_min)
        } else {
            canvas_min + (canvas_extent - world_extent) * 0.5
        }
    };
    egui::pos2(
        axis(canvas.min.x, canvas.max.x, world_size.x, preferred.x),
        axis(canvas.min.y, canvas.max.y, world_size.y, preferred.y),
    )
}

pub(super) fn live_frame_rect(canvas: egui::Rect, size: [usize; 2], cell: f32) -> egui::Rect {
    let pixels_per_source_pixel = cell / 16.0;
    egui::Rect::from_center_size(
        canvas.center(),
        egui::vec2(size[0] as f32, size[1] as f32) * pixels_per_source_pixel,
    )
}

pub(super) fn selected_object_placements(
    placements: &[lm_level::NativeObjectPlacement],
    selected_group: &[usize],
    selected: usize,
) -> Vec<lm_level::NativeObjectPlacement> {
    placements
        .iter()
        .copied()
        .filter(|placement| {
            selected_group.contains(&placement.record_index)
                || selected_group.is_empty() && placement.record_index == selected
        })
        .collect()
}

pub(super) fn game_preview_origin(
    entrance: VanillaMainEntrance,
    major_tiles: u16,
    minor_tiles: u16,
    vertical: bool,
) -> (u16, u16) {
    let entrance_screen = u16::from(entrance.level_mode_and_screen & 0x1f);
    if vertical {
        let initial_y =
            u16::from(VANILLA_INITIAL_LAYER1_Y[usize::from((entrance.screen_and_method >> 2) & 3)])
                / 16;
        let y = entrance_screen
            .saturating_mul(16)
            .saturating_add(initial_y)
            .min(major_tiles.saturating_sub(14));
        (0, y)
    } else {
        let x = entrance_screen
            .saturating_mul(16)
            .min(major_tiles.saturating_sub(16));
        let y =
            u16::from(VANILLA_INITIAL_LAYER1_Y[usize::from((entrance.screen_and_method >> 2) & 3)])
                / 16;
        let y = y.min(minor_tiles.saturating_sub(14));
        (x, y)
    }
}

pub(super) fn offset_game_preview_origin(
    entrance_origin: (u16, u16),
    major_offset: i16,
    minor_offset: i16,
    major_tiles: u16,
    minor_tiles: u16,
    vertical: bool,
) -> (u16, u16) {
    let (x_offset, y_offset) = if vertical {
        (minor_offset, major_offset)
    } else {
        (major_offset, minor_offset)
    };
    let max_x = if vertical {
        minor_tiles.saturating_sub(16)
    } else {
        major_tiles.saturating_sub(16)
    };
    let max_y = if vertical {
        major_tiles.saturating_sub(14)
    } else {
        minor_tiles.saturating_sub(14)
    };
    (
        offset_camera_coordinate(entrance_origin.0, x_offset, max_x),
        offset_camera_coordinate(entrance_origin.1, y_offset, max_y),
    )
}

pub(super) fn offset_camera_coordinate(origin: u16, offset: i16, maximum: u16) -> u16 {
    let clamped = i32::from(origin)
        .saturating_add(i32::from(offset))
        .clamp(0, i32::from(maximum));
    u16::try_from(clamped).expect("camera coordinate was clamped to a u16 bound")
}

pub(super) fn camera_screen_offset(
    entrance_origin: (u16, u16),
    screen: u16,
    major_tiles: u16,
    vertical: bool,
) -> i16 {
    let entrance_major = if vertical {
        entrance_origin.1
    } else {
        entrance_origin.0
    };
    let maximum = major_tiles.saturating_sub(if vertical { 14 } else { 16 });
    let requested = screen.saturating_mul(16).min(maximum);
    let delta = i32::from(requested) - i32::from(entrance_major);
    i16::try_from(delta).unwrap_or(if delta < 0 { i16::MIN } else { i16::MAX })
}

#[cfg(feature = "visual-smoke")]
pub(super) fn visual_smoke_camera_offset(axis: &str) -> i16 {
    std::env::var(format!("LM_NATIVE_PREVIEW_CAMERA_{axis}"))
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0)
}

#[cfg(feature = "visual-smoke")]
pub(super) fn visual_smoke_editor_scroll_row() -> Option<u16> {
    std::env::var("LM_NATIVE_EDITOR_SCROLL_ROW")
        .ok()
        .and_then(|value| value.parse().ok())
}

#[cfg(feature = "visual-smoke")]
pub(super) fn visual_smoke_editor_scroll_column() -> Option<u16> {
    std::env::var("LM_NATIVE_EDITOR_SCROLL_COLUMN")
        .ok()
        .and_then(|value| value.parse().ok())
}

#[cfg(feature = "visual-smoke")]
pub(super) fn visual_smoke_editor_scroll_major() -> Option<u16> {
    std::env::var("LM_NATIVE_EDITOR_SCROLL_MAJOR")
        .ok()
        .and_then(|value| value.parse().ok())
}

#[cfg(not(feature = "visual-smoke"))]
pub(super) const fn visual_smoke_editor_scroll_column() -> Option<u16> {
    None
}

#[cfg(not(feature = "visual-smoke"))]
pub(super) const fn visual_smoke_editor_scroll_row() -> Option<u16> {
    None
}

#[cfg(not(feature = "visual-smoke"))]
pub(super) const fn visual_smoke_editor_scroll_major() -> Option<u16> {
    None
}

#[cfg(feature = "visual-smoke")]
pub(super) fn visual_smoke_editor_overlays() -> bool {
    std::env::var("LM_NATIVE_EDITOR_OVERLAYS").map_or(true, |value| value != "0")
}

#[cfg(feature = "visual-smoke")]
pub(super) fn visual_smoke_editor_layer2() -> bool {
    std::env::var("LM_NATIVE_EDITOR_LAYER2").map_or(true, |value| value != "0")
}

#[cfg(feature = "visual-smoke")]
pub(super) fn visual_smoke_editor_layer1() -> bool {
    std::env::var("LM_NATIVE_EDITOR_LAYER1").map_or(true, |value| value != "0")
}

#[cfg(feature = "visual-smoke")]
pub(super) fn visual_smoke_editor_sprites() -> bool {
    std::env::var("LM_NATIVE_EDITOR_SPRITES").map_or(true, |value| value != "0")
}

#[cfg(feature = "visual-smoke")]
pub(super) fn visual_smoke_editor_sprite_limit() -> Option<usize> {
    std::env::var("LM_NATIVE_EDITOR_SPRITE_LIMIT")
        .ok()
        .and_then(|value| value.parse().ok())
}

#[cfg(feature = "visual-smoke")]
pub(super) fn visual_smoke_editor_object_limit() -> Option<usize> {
    std::env::var("LM_NATIVE_EDITOR_OBJECT_LIMIT")
        .ok()
        .and_then(|value| value.parse().ok())
}

#[cfg(not(feature = "visual-smoke"))]
pub(super) const fn visual_smoke_editor_object_limit() -> Option<usize> {
    None
}

#[cfg(not(feature = "visual-smoke"))]
pub(super) const fn visual_smoke_editor_layer1() -> bool {
    true
}

#[cfg(not(feature = "visual-smoke"))]
pub(super) const fn visual_smoke_editor_sprites() -> bool {
    true
}

#[cfg(not(feature = "visual-smoke"))]
pub(super) const fn visual_smoke_editor_sprite_limit() -> Option<usize> {
    None
}

#[cfg(not(feature = "visual-smoke"))]
pub(super) const fn visual_smoke_editor_layer2() -> bool {
    true
}

#[cfg(feature = "visual-smoke")]
pub(super) fn visual_smoke_editor_cell() -> Option<f32> {
    std::env::var("LM_NATIVE_EDITOR_CELL")
        .ok()
        .and_then(|value| value.parse::<f32>().ok())
        .filter(|value| *value > 0.0 && value.is_finite())
}

#[cfg(not(feature = "visual-smoke"))]
pub(super) const fn visual_smoke_editor_cell() -> Option<f32> {
    None
}

#[cfg(not(feature = "visual-smoke"))]
pub(super) const fn visual_smoke_editor_overlays() -> bool {
    true
}

#[cfg(not(feature = "visual-smoke"))]
pub(super) const fn visual_smoke_camera_offset(_axis: &str) -> i16 {
    0
}

pub(super) fn object_field_edits(
    form: &ObjectForm,
    index: usize,
    current: Option<&ObjectRecord>,
) -> Result<Vec<ObjectEdit>, String> {
    if let Some((screen, destination_and_flags)) = form.screen_exit {
        let mut record = current
            .cloned()
            .ok_or_else(|| "selected screen-exit object no longer exists".to_owned())?;
        record
            .set_screen_exit(screen, destination_and_flags)
            .map_err(|error| error.to_string())?;
        return Ok(vec![ObjectEdit::Replace { index, record }]);
    }
    if let Some((_, packed_target)) = form.screen_jump {
        return Ok(vec![ObjectEdit::SetScreenJumpTarget {
            index,
            packed_target,
        }]);
    }
    if let Some((horizontal, vertical)) = form.extended_command27_size {
        let mut record = current
            .cloned()
            .ok_or_else(|| "selected extended command $27 object no longer exists".to_owned())?;
        record
            .set_command_id(form.command_id)
            .and_then(|()| record.set_parameter(form.parameter))
            .and_then(|()| {
                record.set_coordinate_nibbles(ObjectCoordinateNibbles {
                    first: form.first_coordinate,
                    second: form.second_coordinate,
                })
            })
            .and_then(|()| record.set_advances_screen(form.advances_screen))
            .and_then(|()| record.set_extended_command27_tile_size(horizontal, vertical))
            .map_err(|error| error.to_string())?;
        return Ok(vec![ObjectEdit::Replace { index, record }]);
    }
    Ok(vec![
        ObjectEdit::SetCommandId {
            index,
            command_id: form.command_id,
        },
        ObjectEdit::SetParameter {
            index,
            parameter: form.parameter,
        },
        ObjectEdit::SetCoordinateNibbles {
            index,
            coordinates: ObjectCoordinateNibbles {
                first: form.first_coordinate,
                second: form.second_coordinate,
            },
        },
        ObjectEdit::SetAdvancesScreen {
            index,
            advances: form.advances_screen,
        },
    ])
}

#[cfg(test)]
pub(super) fn selected_object_form(
    records: &[ObjectRecord],
    selected: usize,
) -> Option<ObjectForm> {
    records.get(selected).map(ObjectForm::from_record)
}

pub(super) const fn screen_jump_components(
    encoding: lm_level::ScreenJumpEncoding,
    packed_target: u16,
) -> (u8, u8) {
    let [low, high] = packed_target.to_le_bytes();
    match encoding {
        lm_level::ScreenJumpEncoding::FirstLow => (low & 0x1f, high & 0x0f),
        lm_level::ScreenJumpEncoding::FirstHigh => (high & 0x1f, low & 0x0f),
    }
}

pub(super) const fn pack_screen_jump_components(
    encoding: lm_level::ScreenJumpEncoding,
    first: u8,
    second: u8,
) -> u16 {
    match encoding {
        lm_level::ScreenJumpEncoding::FirstLow => u16::from_le_bytes([first & 0x1f, second & 0x0f]),
        lm_level::ScreenJumpEncoding::FirstHigh => {
            u16::from_le_bytes([second & 0x0f, first & 0x1f])
        }
    }
}

pub(super) fn screen_jump_resolution_label(
    encoding: lm_level::ScreenJumpEncoding,
    packed_target: u16,
) -> String {
    let resolved = lm_level::ObjectScreenJump {
        encoding,
        packed_target,
    }
    .resolved_screen();
    if resolved <= 0x1f {
        format!(
            "Packed target: {packed_target:04X}. Resolved screen: {resolved:02X}. The original low/high ordering is preserved."
        )
    } else {
        format!(
            "Packed target: {packed_target:04X}. Resolved screen: {resolved:02X}, outside 00-1F; the raw value is retained losslessly but does not contribute to automatic extent."
        )
    }
}

pub(super) fn is_supported(snapshot: &lm_app::ControllerSnapshot) -> bool {
    snapshot.identity.game == SupportedGame::SuperMarioWorld
        && snapshot.identity.region == Region::NorthAmerica
        && snapshot.identity.revision == 0
        && snapshot.identity.mapper == Mapper::LoRom
}

pub(super) fn validate_builtin_graphics_layout(
    snapshot: &lm_app::ControllerSnapshot,
) -> Result<(), String> {
    let image =
        RomImage::from_bytes(snapshot.rom_bytes.clone()).map_err(|error| error.to_string())?;
    let project = lm_project::Project::new(image);
    for file in 0..0x32 {
        project
            .load_decompressed_graphics_file(file, lm_profile::smw_us_v1_vanilla_graphics_layout())
            .map_err(|error| {
                format!(
                    "the built-in editor requires the pristine SMW-US graphics pointer layout, \
                     but GFX{file:02X} could not be decoded: {error}. Install a matching audited \
                     revision profile for this modified ROM"
                )
            })?;
    }
    let special_layouts =
        lm_profile::smw_us_v1_special_graphics_layouts(&project.rom).map_err(|error| {
            format!(
                "the built-in editor could not authenticate the SMW-US special-graphics startup \
                 layout: {error}. Install a matching audited revision profile for this modified ROM"
            )
        })?;
    for (name, layout) in [
        ("GFX33", special_layouts.gfx33),
        ("GFX32", special_layouts.gfx32),
    ] {
        project
            .load_decompressed_graphics_file(0, layout)
            .map_err(|error| {
                format!(
                    "the built-in editor resolved the SMW-US special-graphics startup layout, but \
                     {name} could not be decoded: {error}. Install a matching audited revision \
                     profile for this modified ROM"
                )
            })?;
    }
    Ok(())
}

pub(super) fn prepare_commit(
    controller: &LevelController,
    snapshot: &lm_app::ControllerSnapshot,
) -> Result<Command, String> {
    prepare_commit_with_auto_screen(controller, snapshot, false)
}

pub(super) fn recovery_mutation_from_command(
    command: Command,
    revision: u64,
) -> Result<lm_project::RomMutation, String> {
    let Command::CommitRomMutation {
        expected_revision,
        mutation,
        ..
    } = command
    else {
        return Err("level recovery expected one prepared ROM mutation".into());
    };
    if expected_revision != revision {
        return Err("level recovery mutation was prepared from a stale revision".into());
    }
    Ok(mutation)
}

pub(super) fn prepare_commit_with_auto_screen(
    controller: &LevelController,
    snapshot: &lm_app::ControllerSnapshot,
    auto_set_screens: bool,
) -> Result<Command, String> {
    let mut auto_controller;
    let controller = if auto_set_screens {
        auto_controller = controller.clone();
        let screen_count = native_level_screen_count(
            &controller.level().layer1.objects,
            &controller.level().sprites,
            LevelScreenExtentMode::Auto,
        );
        auto_controller
            .apply_edits(
                &[NativeLevelEdit::LegacyHeader(LegacyHeaderEdit::LastScreen(
                    screen_count - 1,
                ))],
            )
            .map_err(|error| error.to_string())?;
        &auto_controller
    } else {
        controller
    };
    let image =
        RomImage::from_bytes(snapshot.rom_bytes.clone()).map_err(|error| error.to_string())?;
    let logical_len = image.logical_len();
    if logical_len <= 0x80_000 && controller.layer1_is_modified() {
        return Err("expand the ROM before committing level changes".into());
    }
    let fill_bytes = if logical_len > 0x80_000 {
        vec![0x00, 0xff]
    } else {
        vec![0xff]
    };
    let layout = lm_profile::smw_us_v1_vanilla_level_layout();
    let layer2_layout =
        lm_profile::smw_us_v1_layer2_layout(&image).map_err(|error| error.to_string())?;
    let mut protected = vec![
        ProtectedRange(
            layout.layer1.offset
                ..layout.layer1.offset + layout.layer1.entries * layout.layer1.stride,
        ),
        ProtectedRange(
            snapshot.identity.internal_header_offset
                ..snapshot.identity.internal_header_offset + 0x40,
        ),
        ProtectedRange(
            layer2_layout.pointers.offset
                ..layer2_layout.pointers.offset
                    + layer2_layout.pointers.entries * layer2_layout.pointers.stride,
        ),
    ];
    if let Some(descriptors) = layer2_layout.descriptor_table {
        protected.push(ProtectedRange(
            descriptors.offset..descriptors.offset + descriptors.entries * descriptors.stride,
        ));
    }
    let allocation = AllocationPolicy {
        search: logical_len.min(0x80_000)..logical_len,
        bank_size: Some(0x8000),
        fill_bytes: fill_bytes.clone(),
        protected,
    };
    let sprite_bank = pristine_sprite_bank_range(&image, layout)?;
    let level_options = LevelSaveOptions {
        layer1_allocation: allocation.clone(),
        sprite_allocation: AllocationPolicy {
            search: sprite_bank,
            bank_size: Some(0x8000),
            fill_bytes,
            protected: allocation.protected.clone(),
        },
        previous_layer1: None,
        previous_sprites: None,
        reuse_identical: true,
        erase_fill: 0xff,
    };
    if controller.layer2_is_modified() {
        controller.prepare_commit_with_layer2(
            format!("Edit pristine SMW level {:03X}", controller.level().number),
            &level_options,
            &lm_project::LevelLayer2SaveOptions {
                allocation,
                previous_block: None,
                reuse_identical: true,
                erase_fill: 0xff,
            },
            true,
        )
    } else {
        controller.prepare_commit_with_shared_bank_sprite_relocation(
            format!("Edit pristine SMW level {:03X}", controller.level().number),
            &level_options,
        )
    }
    .map(lm_app::PreparedRomCommit::into_command)
    .map_err(|error| error.to_string())
}

pub(super) fn pristine_sprite_bank_range(
    image: &RomImage,
    layout: lm_project::LevelRomLayout,
) -> Result<std::ops::Range<usize>, String> {
    let lm_project::SpritePointerTable::SplitSharedBank { bank_offset, .. } = layout.sprites else {
        return Err("pristine sprite layout does not use a shared bank".into());
    };
    let bank = *image
        .logical_bytes()
        .get(bank_offset)
        .ok_or_else(|| "shared sprite bank byte lies outside the ROM".to_owned())?;
    let first = SnesPointer24::new((u32::from(bank) << 16) | 0x8000)
        .map_err(|error| error.to_string())?
        .to_pc(layout.mapper)
        .map_err(|error| error.to_string())?;
    let end = first
        .checked_add(0x8000)
        .ok_or_else(|| "shared sprite bank range overflows".to_owned())?;
    if end > image.logical_len() {
        return Err("shared sprite bank is not fully present in the ROM".into());
    }
    Ok(first..end)
}
