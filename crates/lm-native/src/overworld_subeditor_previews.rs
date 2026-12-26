use eframe::egui;
use lm_level::SecondaryExitTable;
use lm_overworld::{
    EventNumberMap, EventRevealTable, EventTilemapBuffers, NativeOverworldLevelNameTable,
    NativeOverworldPlayerStarts, OverworldLevelName, OverworldMessage, OverworldPathLinkTable,
    OverworldWarpLinkTable, SpecialEventRevealTable,
};

/// Exact 71-entry single-byte display definition table shared by Lunar Magic's
/// `OverworldLevelNameEditorDialogProc` ($0053C4D0 / `$005E4D08`) and
/// `OverworldMessageEditorDialogProc` ($0053D830 / `$005E4E98`).
const DISPLAY_MAP: &[(u8, char)] = &[
    (0x00, 'A'),
    (0x01, 'B'),
    (0x02, 'C'),
    (0x03, 'D'),
    (0x04, 'E'),
    (0x05, 'F'),
    (0x06, 'G'),
    (0x07, 'H'),
    (0x08, 'I'),
    (0x09, 'J'),
    (0x0a, 'K'),
    (0x0b, 'L'),
    (0x0c, 'M'),
    (0x0d, 'N'),
    (0x0e, 'O'),
    (0x0f, 'P'),
    (0x10, 'Q'),
    (0x11, 'R'),
    (0x12, 'S'),
    (0x13, 'T'),
    (0x14, 'U'),
    (0x15, 'V'),
    (0x16, 'W'),
    (0x17, 'X'),
    (0x18, 'Y'),
    (0x19, 'Z'),
    (0x1a, '!'),
    (0x1b, '.'),
    (0x1c, '-'),
    (0x1d, ','),
    (0x1e, '?'),
    (0x1f, ' '),
    (0x40, 'a'),
    (0x41, 'b'),
    (0x42, 'c'),
    (0x43, 'd'),
    (0x44, 'e'),
    (0x45, 'f'),
    (0x46, 'g'),
    (0x47, 'h'),
    (0x48, 'i'),
    (0x49, 'j'),
    (0x4a, 'k'),
    (0x4b, 'l'),
    (0x4c, 'm'),
    (0x4d, 'n'),
    (0x4e, 'o'),
    (0x4f, 'p'),
    (0x50, 'q'),
    (0x51, 'r'),
    (0x52, 's'),
    (0x53, 't'),
    (0x54, 'u'),
    (0x55, 'v'),
    (0x56, 'w'),
    (0x57, 'x'),
    (0x58, 'y'),
    (0x59, 'z'),
    (0x5a, '#'),
    (0x5b, '('),
    (0x5c, ')'),
    (0x5d, '\''),
    (0x64, '1'),
    (0x65, '2'),
    (0x66, '3'),
    (0x67, '4'),
    (0x68, '5'),
    (0x69, '6'),
    (0x6a, '7'),
    (0x6b, '0'),
    (0xae, '8'),
    (0xaf, '9'),
];

/// Multi-byte ligatures from `$005E4D08` (`OverworldLevelNameEditorDialogProc`).
const LEVEL_NAME_LIGATURES: &[(&[u8], &str)] = &[
    (&[0x32, 0x33, 0x34, 0x35, 0x36, 0x37], " ILLUSI"),
    (&[0x38, 0x39, 0x3a, 0x3b, 0x3c], "YELLOW"),
];

const BLANK_TILE: u8 = 0x1f;

pub(crate) fn decode_display_tile(tile: u8) -> char {
    DISPLAY_MAP
        .iter()
        .find_map(|&(byte, ch)| (byte == tile).then_some(ch))
        .unwrap_or('·')
}

pub(crate) fn encode_display_char(ch: char) -> u8 {
    DISPLAY_MAP
        .iter()
        .find_map(|&(byte, c)| (c == ch).then_some(byte))
        .unwrap_or(BLANK_TILE)
}

/// Decodes a 19-tile SMW level name using `$005E4D08` (including `ILLUSI` and `YELLOW` ligatures).
pub(crate) fn decode_level_name_text(tiles: &[u8; OverworldLevelName::TILE_COUNT]) -> String {
    let mut out = String::with_capacity(OverworldLevelName::TILE_COUNT);
    let mut i = 0;
    while i < tiles.len() {
        let mut matched = false;
        for &(seq, text) in LEVEL_NAME_LIGATURES {
            if tiles[i..].starts_with(seq) {
                out.push_str(text);
                i += seq.len();
                matched = true;
                break;
            }
        }
        if !matched {
            out.push(decode_display_tile(tiles[i]));
            i += 1;
        }
    }
    out.trim_end().to_owned()
}

/// Encodes ASCII text into a 19-tile SMW level name using `$005E4D08` (preserving ligatures).
pub(crate) fn encode_level_name_text(text: &str) -> [u8; OverworldLevelName::TILE_COUNT] {
    let mut tiles = [BLANK_TILE; OverworldLevelName::TILE_COUNT];
    let mut out_idx = 0;
    let mut rest = text;
    while !rest.is_empty() && out_idx < OverworldLevelName::TILE_COUNT {
        let mut matched = false;
        for &(seq, lig) in LEVEL_NAME_LIGATURES {
            if rest.starts_with(lig) && out_idx + seq.len() <= OverworldLevelName::TILE_COUNT {
                tiles[out_idx..out_idx + seq.len()].copy_from_slice(seq);
                out_idx += seq.len();
                rest = &rest[lig.len()..];
                matched = true;
                break;
            }
        }
        if !matched {
            let mut chars = rest.chars();
            if let Some(ch) = chars.next() {
                tiles[out_idx] = encode_display_char(ch);
                out_idx += 1;
                rest = chars.as_str();
            }
        }
    }
    tiles
}

pub(crate) fn decode_overworld_message_text(message: &OverworldMessage) -> String {
    let mut lines = Vec::with_capacity(OverworldMessage::ROWS);
    for row in 0..OverworldMessage::ROWS {
        let line: String = (0..OverworldMessage::COLUMNS)
            .map(|col| decode_display_tile(message.0[row * OverworldMessage::COLUMNS + col]))
            .collect();
        lines.push(line.trim_end().to_owned());
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines.join("\n")
}

pub(crate) fn encode_overworld_message_text(text: &str) -> OverworldMessage {
    let mut bytes = [BLANK_TILE; OverworldMessage::ENCODED_LEN];
    let mut raw_lines = text.lines();
    for row in 0..OverworldMessage::ROWS {
        let mut chars = raw_lines.next().unwrap_or("").chars();
        for col in 0..OverworldMessage::COLUMNS {
            let tile = chars.next().map_or(BLANK_TILE, encode_display_char);
            bytes[row * OverworldMessage::COLUMNS + col] =
                if tile == 0xfe { BLANK_TILE } else { tile };
        }
    }
    OverworldMessage(bytes)
}

#[derive(Default)]
pub(crate) struct LevelNamePreviewState {
    filter: String,
    loaded_slot: Option<usize>,
    text_draft: String,
}

impl LevelNamePreviewState {
    pub(crate) fn clear(&mut self) {
        self.filter.clear();
        self.loaded_slot = None;
        self.text_draft.clear();
    }

    pub(crate) fn invalidate(&mut self) {
        self.loaded_slot = None;
    }
}

pub(crate) enum LevelNamePreviewAction {
    Select {
        slot: usize,
        tile: usize,
    },
    ApplyText {
        slot: usize,
        tiles: [u8; OverworldLevelName::TILE_COUNT],
    },
}

pub(crate) fn show_level_name_interactive_panel(
    ui: &mut egui::Ui,
    table: &NativeOverworldLevelNameTable,
    current_slot: usize,
    current_tile: usize,
    state: &mut LevelNamePreviewState,
    stale: bool,
) -> Option<LevelNamePreviewAction> {
    let mut action = None;
    let clamped_slot = current_slot.min(0xff);
    let current_tiles = table
        .names
        .get(clamped_slot)
        .map_or([BLANK_TILE; OverworldLevelName::TILE_COUNT], |n| n.tiles);
    if state.loaded_slot != Some(clamped_slot) {
        state.loaded_slot = Some(clamped_slot);
        state.text_draft = decode_level_name_text(&current_tiles);
    }

    ui.separator();
    ui.horizontal(|ui| {
        ui.small("Text (19 tiles):");
        let edit = ui.add_enabled(
            !stale,
            egui::TextEdit::singleline(&mut state.text_draft)
                .font(egui::TextStyle::Monospace)
                .char_limit(OverworldLevelName::TILE_COUNT)
                .desired_width(180.0),
        );
        if edit.changed() {
            action = Some(LevelNamePreviewAction::ApplyText {
                slot: clamped_slot,
                tiles: encode_level_name_text(&state.text_draft),
            });
        }
        if ui
            .add_enabled(!stale, egui::Button::new("Clear name"))
            .on_hover_text("Clear this level name to spaces ($1F)")
            .clicked()
        {
            state.text_draft.clear();
            action = Some(LevelNamePreviewAction::ApplyText {
                slot: clamped_slot,
                tiles: [BLANK_TILE; OverworldLevelName::TILE_COUNT],
            });
        }
    });

    // Clickable 19-tile strip
    egui::Frame::canvas(ui.style())
        .fill(egui::Color32::from_rgb(16, 20, 32))
        .show(ui, |ui| {
            let cell = egui::vec2(13.0, 18.0);
            let strip_size = egui::vec2(OverworldLevelName::TILE_COUNT as f32 * cell.x, cell.y);
            let (rect, response) = ui.allocate_exact_size(strip_size, egui::Sense::click());
            let painter = ui.painter_at(rect);
            for (idx, &byte) in current_tiles.iter().enumerate() {
                let cell_rect = egui::Rect::from_min_size(
                    egui::pos2(rect.left() + idx as f32 * cell.x, rect.top()),
                    cell,
                );
                if idx == current_tile {
                    painter.rect_filled(cell_rect, 0.0, egui::Color32::from_rgb(80, 64, 24));
                }
                painter.text(
                    cell_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    decode_display_tile(byte).to_string(),
                    egui::FontId::monospace(12.0),
                    egui::Color32::WHITE,
                );
            }
            if response.clicked()
                && let Some(pos) = response.interact_pointer_pos()
                && rect.contains(pos)
            {
                let idx = ((pos.x - rect.left()) / cell.x).floor() as usize;
                if idx < OverworldLevelName::TILE_COUNT {
                    action = Some(LevelNamePreviewAction::Select {
                        slot: clamped_slot,
                        tile: idx,
                    });
                }
            }
        });

    ui.horizontal(|ui| {
        ui.small("Filter levels:");
        ui.add(
            egui::TextEdit::singleline(&mut state.filter)
                .desired_width(140.0)
                .hint_text("hex or name…"),
        );
    });
    let filter_lower = state.filter.trim().to_ascii_lowercase();
    egui::ScrollArea::vertical()
        .id_salt("rom-level-name-browser")
        .max_height(150.0)
        .show(ui, |ui| {
            let count = table.names.len().max(96);
            for slot in 0..count {
                let Some(level_num) = NativeOverworldLevelNameTable::level_for_slot(slot) else {
                    continue;
                };
                let decoded = table
                    .names
                    .get(slot)
                    .map(|n| decode_level_name_text(&n.tiles))
                    .unwrap_or_default();
                let label = format!("{level_num:03X}  {decoded}");
                if !filter_lower.is_empty() && !label.to_ascii_lowercase().contains(&filter_lower) {
                    continue;
                }
                if ui.selectable_label(slot == clamped_slot, label).clicked() {
                    action = Some(LevelNamePreviewAction::Select { slot, tile: 0 });
                }
            }
        });

    action
}

#[derive(Default)]
pub(crate) struct OverworldMessagePreviewState {
    filter: String,
    loaded_message: Option<usize>,
    text_draft: String,
}

impl OverworldMessagePreviewState {
    pub(crate) fn clear(&mut self) {
        self.filter.clear();
        self.loaded_message = None;
        self.text_draft.clear();
    }

    pub(crate) fn invalidate(&mut self) {
        self.loaded_message = None;
    }
}

pub(crate) enum OverworldMessagePreviewAction {
    SelectCell {
        message: usize,
        row: usize,
        column: usize,
    },
    ApplyMessage {
        message: usize,
        encoded: OverworldMessage,
    },
}

pub(crate) fn show_overworld_message_interactive_panel(
    ui: &mut egui::Ui,
    messages: &[OverworldMessage],
    current_message: usize,
    selected_row: Option<usize>,
    selected_col: Option<usize>,
    state: &mut OverworldMessagePreviewState,
    stale: bool,
) -> Option<OverworldMessagePreviewAction> {
    if messages.is_empty() {
        return None;
    }
    let mut action = None;
    let msg_idx = current_message.min(messages.len() - 1);
    if state.loaded_message != Some(msg_idx) {
        state.loaded_message = Some(msg_idx);
        state.text_draft = decode_overworld_message_text(&messages[msg_idx]);
    }

    ui.separator();
    ui.horizontal_wrapped(|ui| {
        let level_slot = msg_idx / 2;
        let msg_num = (msg_idx % 2) + 1;
        let level_id = NativeOverworldLevelNameTable::level_for_slot(level_slot).unwrap_or(0);
        ui.small(format!(
            "Message ${msg_idx:03X} (Level ${level_id:03X} · Msg {msg_num}):"
        ));
        if ui
            .add_enabled(!stale, egui::Button::new("Clear message"))
            .on_hover_text("Clear all 8×18 cells of this message to spaces ($1F)")
            .clicked()
        {
            state.text_draft.clear();
            action = Some(OverworldMessagePreviewAction::ApplyMessage {
                message: msg_idx,
                encoded: OverworldMessage([BLANK_TILE; OverworldMessage::ENCODED_LEN]),
            });
        }
    });

    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.add_enabled_ui(!stale, |ui| {
                if ui
                    .add(
                        egui::TextEdit::multiline(&mut state.text_draft)
                            .font(egui::TextStyle::Monospace)
                            .desired_rows(8)
                            .desired_width(185.0),
                    )
                    .changed()
                {
                    action = Some(OverworldMessagePreviewAction::ApplyMessage {
                        message: msg_idx,
                        encoded: encode_overworld_message_text(&state.text_draft),
                    });
                }
            });
        });

        // Clickable 8x18 monospace preview grid
        egui::Frame::canvas(ui.style())
            .fill(egui::Color32::from_rgb(16, 16, 28))
            .show(ui, |ui| {
                let cell = egui::vec2(10.0, 14.0);
                let grid_size = egui::vec2(
                    OverworldMessage::COLUMNS as f32 * cell.x,
                    OverworldMessage::ROWS as f32 * cell.y,
                );
                let (rect, response) = ui.allocate_exact_size(grid_size, egui::Sense::click());
                let painter = ui.painter_at(rect);
                for row in 0..OverworldMessage::ROWS {
                    for col in 0..OverworldMessage::COLUMNS {
                        let ch = decode_display_tile(
                            messages[msg_idx].0[row * OverworldMessage::COLUMNS + col],
                        );
                        let cell_rect = egui::Rect::from_min_size(
                            egui::pos2(
                                rect.left() + col as f32 * cell.x,
                                rect.top() + row as f32 * cell.y,
                            ),
                            cell,
                        );
                        if selected_row == Some(row) && selected_col == Some(col) {
                            painter.rect_filled(
                                cell_rect,
                                0.0,
                                egui::Color32::from_rgb(80, 64, 24),
                            );
                        }
                        painter.text(
                            cell_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            ch.to_string(),
                            egui::FontId::monospace(11.0),
                            egui::Color32::WHITE,
                        );
                    }
                }
                if response.clicked()
                    && let Some(pos) = response.interact_pointer_pos()
                    && rect.contains(pos)
                {
                    let col = ((pos.x - rect.left()) / cell.x).floor() as usize;
                    let row = ((pos.y - rect.top()) / cell.y).floor() as usize;
                    if row < OverworldMessage::ROWS && col < OverworldMessage::COLUMNS {
                        action = Some(OverworldMessagePreviewAction::SelectCell {
                            message: msg_idx,
                            row,
                            column: col,
                        });
                    }
                }
            });
    });

    ui.horizontal(|ui| {
        ui.small("Filter messages:");
        ui.add(
            egui::TextEdit::singleline(&mut state.filter)
                .desired_width(140.0)
                .hint_text("hex or text…"),
        );
    });
    let filter_lower = state.filter.trim().to_ascii_lowercase();
    egui::ScrollArea::vertical()
        .id_salt("rom-overworld-message-browser")
        .max_height(130.0)
        .show(ui, |ui| {
            for (idx, msg) in messages.iter().enumerate() {
                let first_line = decode_overworld_message_text(msg)
                    .lines()
                    .next()
                    .unwrap_or("")
                    .to_owned();
                let label = format!("{idx:03X}  {first_line}");
                if !filter_lower.is_empty() && !label.to_ascii_lowercase().contains(&filter_lower) {
                    continue;
                }
                if ui.selectable_label(idx == msg_idx, label).clicked() {
                    action = Some(OverworldMessagePreviewAction::SelectCell {
                        message: idx,
                        row: 0,
                        column: 0,
                    });
                }
            }
        });

    action
}

/// Interactive coordinate minimap for `RomOverworldPlayerStartEditor`.
/// Clicking snaps to an 8px-aligned `(x, y)` in `[0..512]` (Main) or `[0..256]` (Submaps).
pub(crate) fn show_player_start_minimap(
    ui: &mut egui::Ui,
    starts: &NativeOverworldPlayerStarts,
    active_player: usize,
    active_submap: usize,
    stale: bool,
) -> Option<(u16, u16)> {
    let mut picked = None;
    let map_extent: f32 = if active_submap == 0 { 512.0 } else { 256.0 };
    ui.separator();
    ui.small("Click minimap to place active player start (8px grid; Red = Mario, Green = Luigi):");
    let preview_side = 160.0_f32;
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(preview_side, preview_side), egui::Sense::click());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, egui::Color32::from_rgb(20, 32, 48));
    let grid_stroke = egui::Stroke::new(
        1.0,
        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 28),
    );
    for step in 1..4 {
        let frac = step as f32 / 4.0;
        let x = rect.left() + preview_side * frac;
        let y = rect.top() + preview_side * frac;
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            grid_stroke,
        );
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            grid_stroke,
        );
    }

    for (idx, (color, tag)) in [
        (egui::Color32::from_rgb(235, 70, 70), "M"),
        (egui::Color32::from_rgb(70, 215, 95), "L"),
    ]
    .into_iter()
    .enumerate()
    {
        let start = starts.starts[idx];
        if usize::from(start.submap.encoded()) != active_submap {
            continue;
        }
        let px = rect.left() + (f32::from(start.x) / map_extent).clamp(0.0, 1.0) * preview_side;
        let py = rect.top() + (f32::from(start.y) / map_extent).clamp(0.0, 1.0) * preview_side;
        let center = egui::pos2(px, py);
        let radius = if idx == active_player { 7.0 } else { 5.0 };
        painter.circle_filled(center, radius, color);
        if idx == active_player {
            painter.circle_stroke(
                center,
                radius + 1.5,
                egui::Stroke::new(1.5, egui::Color32::YELLOW),
            );
        }
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            tag,
            egui::FontId::monospace(9.0),
            egui::Color32::BLACK,
        );
    }

    if !stale
        && response.clicked()
        && let Some(pos) = response.interact_pointer_pos()
        && rect.contains(pos)
    {
        let raw_x =
            ((pos.x - rect.left()) / preview_side * map_extent).clamp(0.0, map_extent - 8.0);
        let raw_y = ((pos.y - rect.top()) / preview_side * map_extent).clamp(0.0, map_extent - 8.0);
        let x = snap_player_start_coord(raw_x as u16);
        let y = snap_player_start_coord(raw_y as u16);
        picked = Some((x, y));
    }
    picked
}

pub(crate) const fn snap_player_start_coord(raw: u16) -> u16 {
    (raw & !0x000f) | 0x0008
}

#[derive(Default)]
pub(crate) struct EventNumberBrowserState {
    only_remapped: bool,
    filter: String,
}

pub(crate) enum EventNumberBrowserAction {
    Select(u8),
    ResetToIdentity(u8),
}

pub(crate) fn show_event_number_browser(
    ui: &mut egui::Ui,
    map: &EventNumberMap,
    current_event: Option<u8>,
    state: &mut EventNumberBrowserState,
    stale: bool,
) -> Option<EventNumberBrowserAction> {
    let mut action = None;
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut state.only_remapped, "Non-default only");
        ui.add(
            egui::TextEdit::singleline(&mut state.filter)
                .desired_width(80.0)
                .hint_text("hex…"),
        );
        if let Some(ev) = current_event
            && ui
                .add_enabled(
                    !stale && map.get(ev) != ev,
                    egui::Button::new("Reset to identity"),
                )
                .clicked()
        {
            action = Some(EventNumberBrowserAction::ResetToIdentity(ev));
        }
    });
    let filter_upper = state.filter.trim().to_ascii_uppercase();
    egui::ScrollArea::vertical()
        .id_salt("rom-event-number-browser")
        .max_height(140.0)
        .show(ui, |ui| {
            for ev in 0u8..=u8::MAX {
                let mapped = map.get(ev);
                if state.only_remapped && mapped == ev {
                    continue;
                }
                let tag = if mapped == ev {
                    format!("${ev:02X} → ${mapped:02X}")
                } else {
                    format!("${ev:02X} → ${mapped:02X}  (remapped)")
                };
                if !filter_upper.is_empty() && !tag.contains(&filter_upper) {
                    continue;
                }
                if ui
                    .selectable_label(current_event == Some(ev), tag)
                    .clicked()
                {
                    action = Some(EventNumberBrowserAction::Select(ev));
                }
            }
        });
    action
}

#[derive(Default)]
pub(crate) struct SecondaryExitBrowserState {
    only_configured: bool,
    filter: String,
}

fn secondary_exit_is_blank(entry: &lm_level::SecondaryExit) -> bool {
    entry.destination_level == 0
        && entry.position_and_method == 0
        && entry.screen == 0
        && entry.x == 0
        && entry.y == 0
        && entry.destination_flags == 0
        && entry.x_and_overworld_flags == 0
        && entry.additional_flags == 0
}

pub(crate) fn show_secondary_exit_browser(
    ui: &mut egui::Ui,
    table: &SecondaryExitTable,
    current: Option<usize>,
    state: &mut SecondaryExitBrowserState,
) -> Option<usize> {
    let mut picked = None;
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut state.only_configured, "Non-empty only");
        ui.add(
            egui::TextEdit::singleline(&mut state.filter)
                .desired_width(110.0)
                .hint_text("exit or level hex…"),
        );
        let used = table
            .entries
            .iter()
            .filter(|e| !secondary_exit_is_blank(e))
            .count();
        ui.small(format!("{used}/{} configured", table.entries.len()));
    });
    let filter_upper = state.filter.trim().to_ascii_uppercase();
    egui::ScrollArea::vertical()
        .id_salt("rom-secondary-exit-browser")
        .max_height(150.0)
        .show(ui, |ui| {
            for (idx, entry) in table.entries.iter().enumerate() {
                let blank = secondary_exit_is_blank(entry);
                if state.only_configured && blank {
                    continue;
                }
                let action = entry.destination_flags & 7;
                let label = if blank {
                    format!("#{idx:03X}  (empty)")
                } else {
                    format!(
                        "#{idx:03X} → Lvl ${:03X} · Scr {:02X} ({:02X},{:02X}) · Act {action}",
                        entry.destination_level, entry.screen, entry.x, entry.y
                    )
                };
                if !filter_upper.is_empty() && !label.to_ascii_uppercase().contains(&filter_upper) {
                    continue;
                }
                if ui.selectable_label(current == Some(idx), label).clicked() {
                    picked = Some(idx);
                }
            }
        });
    picked
}

pub(crate) fn show_special_event_browser(
    ui: &mut egui::Ui,
    table: &SpecialEventRevealTable,
    current: Option<usize>,
) -> Option<usize> {
    let mut picked = None;
    ui.separator();
    ui.small("Special events (click to load):");
    egui::ScrollArea::vertical()
        .id_salt("rom-special-event-browser")
        .max_height(140.0)
        .show(ui, |ui| {
            for idx in 0..table.reveals.len() {
                let r = table.reveals[idx];
                let d = table.directions[idx];
                let label = format!(
                    "#{idx:02X}  Src ${:04X} → Dst ${:04X} · Dir ${d:02X}",
                    r.source_tile, r.destination_tile
                );
                if ui.selectable_label(current == Some(idx), label).clicked() {
                    picked = Some(idx);
                }
            }
        });
    picked
}

#[derive(Default)]
pub(crate) struct EventRevealBrowserState {
    filter: String,
}

pub(crate) fn show_event_reveal_browser(
    ui: &mut egui::Ui,
    table: &EventRevealTable,
    current: Option<usize>,
    state: &mut EventRevealBrowserState,
) -> Option<usize> {
    let mut picked = None;
    ui.separator();
    ui.horizontal(|ui| {
        ui.small("Filter reveals:");
        ui.add(
            egui::TextEdit::singleline(&mut state.filter)
                .desired_width(110.0)
                .hint_text("hex…"),
        );
    });
    let filter_upper = state.filter.trim().to_ascii_uppercase();
    egui::ScrollArea::vertical()
        .id_salt("rom-event-reveal-browser")
        .max_height(150.0)
        .show(ui, |ui| {
            for (idx, entry) in table.entries.iter().enumerate() {
                let label = format!(
                    "#{idx:02X}  Src ${:04X} → Dst ${:04X}",
                    entry.source_tile, entry.destination_tile
                );
                if !filter_upper.is_empty() && !label.to_ascii_uppercase().contains(&filter_upper) {
                    continue;
                }
                if ui.selectable_label(current == Some(idx), label).clicked() {
                    picked = Some(idx);
                }
            }
        });
    picked
}

pub(crate) fn show_event_tilemap_summary_browser(
    ui: &mut egui::Ui,
    buffers: &EventTilemapBuffers,
    current_tile: Option<usize>,
) -> Option<usize> {
    let mut picked = None;
    ui.separator();
    if let Some(tile) = current_tile.filter(|&t| t < EventTilemapBuffers::WORD_COUNT) {
        let low = buffers.primary_bytes()[tile];
        let high = buffers.primary_bytes()[EventTilemapBuffers::WORD_COUNT + tile];
        let sec = buffers.secondary_high_bytes()[tile];
        let word = u16::from_le_bytes([low, high]);
        let tile_id = word & 0x03ff;
        let pal = (word >> 10) & 7;
        let pri = if word & 0x2000 != 0 { "P" } else { "-" };
        let fx = if word & 0x4000 != 0 { "X" } else { "-" };
        let fy = if word & 0x8000 != 0 { "Y" } else { "-" };
        ui.small(format!(
            "Cell ${tile:03X}: word ${word:04X} (tile ${tile_id:03X} pal {pal} {pri}{fx}{fy}) · sec high ${sec:02X}"
        ));
    }
    egui::ScrollArea::vertical()
        .id_salt("rom-event-tilemap-browser")
        .max_height(120.0)
        .show(ui, |ui| {
            // Show non-zero cells (up to first 256) for quick navigation.
            let mut shown = 0usize;
            for tile in 0..EventTilemapBuffers::WORD_COUNT {
                let low = buffers.primary_bytes()[tile];
                let high = buffers.primary_bytes()[EventTilemapBuffers::WORD_COUNT + tile];
                let sec = buffers.secondary_high_bytes()[tile];
                if low == 0 && high == 0 && sec == 0 {
                    continue;
                }
                let word = u16::from_le_bytes([low, high]);
                let label = format!("${tile:03X}  word ${word:04X} · sec ${sec:02X}");
                if ui
                    .selectable_label(current_tile == Some(tile), label)
                    .clicked()
                {
                    picked = Some(tile);
                }
                shown += 1;
                if shown >= 256 {
                    ui.small("(showing first 256 non-zero cells)");
                    break;
                }
            }
            if shown == 0 {
                ui.small("(all cells are 00)");
            }
        });
    picked
}

pub(crate) fn show_path_link_browser(
    ui: &mut egui::Ui,
    table: &OverworldPathLinkTable,
    current: Option<usize>,
) -> Option<usize> {
    let mut picked = None;
    ui.separator();
    ui.horizontal_top(|ui| {
        egui::ScrollArea::vertical()
            .id_salt("rom-path-link-browser")
            .max_height(140.0)
            .max_width(360.0)
            .show(ui, |ui| {
                for (idx, link) in table.links.iter().enumerate() {
                    let label = format!(
                        "#{idx:02X}  S{} ({:03X},{:03X}) → S{} ({:03X},{:03X}) · Tgt ({:02X},{:02X})",
                        link.source.submap,
                        link.source.x,
                        link.source.y,
                        link.destination.submap,
                        link.destination.x,
                        link.destination.y,
                        link.target.x_tile,
                        link.target.y_tile,
                    );
                    if ui.selectable_label(current == Some(idx), label).clicked() {
                        picked = Some(idx);
                    }
                }
            });
        // Compact minimap of selected link source (cyan) -> destination (orange)
        let side = 120.0_f32;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 2.0, egui::Color32::from_rgb(20, 32, 48));
        if let Some(link) = current.and_then(|i| table.links.get(i)) {
            let map_pt = |x: u16, y: u16, submap: u8| {
                let ext = if submap == 0 { 512.0 } else { 256.0 };
                egui::pos2(
                    rect.left() + (f32::from(x) / ext).clamp(0.0, 1.0) * side,
                    rect.top() + (f32::from(y) / ext).clamp(0.0, 1.0) * side,
                )
            };
            let src = map_pt(link.source.x, link.source.y, link.source.submap);
            let dst = map_pt(
                link.destination.x,
                link.destination.y,
                link.destination.submap,
            );
            painter.line_segment([src, dst], egui::Stroke::new(1.5, egui::Color32::YELLOW));
            painter.circle_filled(src, 4.0, egui::Color32::from_rgb(80, 220, 255));
            painter.circle_filled(dst, 4.0, egui::Color32::from_rgb(255, 165, 60));
        }
    });
    picked
}

pub(crate) fn show_warp_link_browser(
    ui: &mut egui::Ui,
    table: &OverworldWarpLinkTable,
    current: Option<usize>,
) -> Option<usize> {
    let mut picked = None;
    ui.separator();
    ui.small("Warp links (click to load):");
    egui::ScrollArea::vertical()
        .id_salt("rom-warp-link-browser")
        .max_height(130.0)
        .show(ui, |ui| {
            for (idx, link) in table.links.iter().enumerate() {
                let label = format!(
                    "#{idx:02X}  Src ({:04X},{:04X}) → Dst ({:04X},{:04X})",
                    link.source.packed_vertical,
                    link.source.horizontal_tile,
                    link.destination.packed_vertical,
                    link.destination.horizontal_tile,
                );
                if ui.selectable_label(current == Some(idx), label).clicked() {
                    picked = Some(idx);
                }
            }
        });
    picked
}

/// One 3-byte playback record decoded from Lunar Magic's title-screen movement runtime
/// (`crates/lm-profile/src/title_recording.rs` `RUNTIME_TEMPLATE`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct TitleRecordingStep {
    /// Frame hold count stored into `$1DF5` (`0` means 256 frames).
    pub(crate) duration: u8,
    /// Held controller byte stored into `$15` (`byetUDLR`).
    pub(crate) buttons_15: u8,
    /// Packed high/edge controller byte: bit 7=`A`, bit 5=`L`, bit 4=`R`, bit 6=`A-new`, bit 3=`B-new`, bit 2=`Y-new`.
    pub(crate) buttons_17_packed: u8,
}

impl TitleRecordingStep {
    pub(crate) const fn frame_count(self) -> usize {
        if self.duration == 0 {
            256
        } else {
            self.duration as usize
        }
    }
}

pub(crate) fn decode_title_recording_steps(bytes: &[u8]) -> Option<Vec<TitleRecordingStep>> {
    if bytes.len() < 4 || *bytes.last()? != 0xff {
        return None;
    }
    let body = &bytes[..bytes.len() - 1];
    if !body.len().is_multiple_of(3) {
        return None;
    }
    Some(
        body.chunks_exact(3)
            .map(|c| TitleRecordingStep {
                duration: c[0],
                buttons_15: c[1],
                buttons_17_packed: c[2],
            })
            .collect(),
    )
}

pub(crate) fn encode_title_recording_steps(steps: &[TitleRecordingStep]) -> Vec<u8> {
    let mut out = Vec::with_capacity(steps.len() * 3 + 1);
    for step in steps {
        out.push(step.duration);
        out.push(if step.buttons_15 == 0xff {
            0xfe
        } else {
            step.buttons_15
        });
        out.push(step.buttons_17_packed);
    }
    if out.is_empty() {
        out.extend_from_slice(&[0, 0, 0]);
    }
    out.push(0xff);
    out
}

fn format_step_buttons(step: TitleRecordingStep) -> String {
    let mut labels = Vec::new();
    for (mask, name) in [
        (0x01, "R"),
        (0x02, "L"),
        (0x04, "D"),
        (0x08, "U"),
        (0x10, "St"),
        (0x20, "Sl"),
        (0x40, "Y"),
        (0x80, "B"),
    ] {
        if step.buttons_15 & mask != 0 {
            labels.push(name);
        }
    }
    for (mask, name) in [(0x80, "A"), (0x20, "L1"), (0x10, "R1")] {
        if step.buttons_17_packed & mask != 0 {
            labels.push(name);
        }
    }
    if labels.is_empty() {
        "idle".into()
    } else {
        labels.join("+")
    }
}

#[derive(Default)]
pub(crate) struct TitleRecordingTimelineState {
    selected: usize,
}

/// Interactive timeline view for `RomTitleRecordingEditor`, synchronized with the raw hex bytes.
/// Returns `Some(new_bytes)` whenever the user modifies steps in the timeline.
pub(crate) fn show_title_recording_timeline(
    ui: &mut egui::Ui,
    bytes: &[u8],
    state: &mut TitleRecordingTimelineState,
    stale: bool,
) -> Option<Vec<u8>> {
    let Some(mut steps) = decode_title_recording_steps(bytes) else {
        ui.small("Timeline view requires 3-byte step records ending in $FF.");
        return None;
    };
    if steps.is_empty() {
        return None;
    }
    state.selected = state.selected.min(steps.len() - 1);
    let total_frames: usize = steps.iter().map(|s| s.frame_count()).sum();
    let total_secs = total_frames as f64 / 60.0;
    let mut changed = false;

    egui::CollapsingHeader::new(format!(
        "Input timeline ({} steps · {total_frames} frames ≈ {total_secs:.1}s @ 60fps)",
        steps.len()
    ))
    .id_salt("rom-title-recording-timeline")
    .default_open(true)
    .show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    !stale && steps.len() < 10_922,
                    egui::Button::new("+ Add step"),
                )
                .clicked()
            {
                let insert_at = state.selected + 1;
                steps.insert(
                    insert_at,
                    TitleRecordingStep {
                        duration: 30,
                        buttons_15: 0,
                        buttons_17_packed: 0,
                    },
                );
                state.selected = insert_at;
                changed = true;
            }
            if ui
                .add_enabled(
                    !stale && steps.len() < 10_922,
                    egui::Button::new("Duplicate"),
                )
                .clicked()
            {
                let copy = steps[state.selected];
                let insert_at = state.selected + 1;
                steps.insert(insert_at, copy);
                state.selected = insert_at;
                changed = true;
            }
            if ui
                .add_enabled(!stale && steps.len() > 1, egui::Button::new("Delete step"))
                .clicked()
            {
                steps.remove(state.selected);
                state.selected = state.selected.min(steps.len() - 1);
                changed = true;
            }
        });

        let cur = &mut steps[state.selected];
        ui.add_enabled_ui(!stale, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.small(format!("Step #{} · Hold frames (0=256):", state.selected));
                changed |= ui
                    .add(egui::DragValue::new(&mut cur.duration).range(0..=255))
                    .changed();
                for (mask, name) in [
                    (0x02, "Left"),
                    (0x01, "Right"),
                    (0x08, "Up"),
                    (0x04, "Down"),
                    (0x80, "B"),
                    (0x40, "Y"),
                    (0x10, "Start"),
                    (0x20, "Select"),
                ] {
                    let mut on = cur.buttons_15 & mask != 0;
                    if ui.checkbox(&mut on, name).changed() {
                        if on {
                            cur.buttons_15 |= mask;
                        } else {
                            cur.buttons_15 &= !mask;
                        }
                        changed = true;
                    }
                }
                for (mask, name) in [(0x80, "A"), (0x20, "L"), (0x10, "R")] {
                    let mut on = cur.buttons_17_packed & mask != 0;
                    if ui.checkbox(&mut on, name).changed() {
                        if on {
                            cur.buttons_17_packed |= mask;
                        } else {
                            cur.buttons_17_packed &= !mask;
                        }
                        changed = true;
                    }
                }
            });
        });

        egui::ScrollArea::vertical()
            .id_salt("rom-title-recording-steps")
            .max_height(130.0)
            .show(ui, |ui| {
                let mut frame_cursor = 0usize;
                for (idx, step) in steps.iter().enumerate() {
                    let dur = step.frame_count();
                    let label = format!(
                        "#{idx:03}  f{frame_cursor:04} (+{dur:3}f)  {}",
                        format_step_buttons(*step)
                    );
                    if ui.selectable_label(state.selected == idx, label).clicked() {
                        state.selected = idx;
                    }
                    frame_cursor += dur;
                }
            });
    });

    changed.then(|| encode_title_recording_steps(&steps))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_recording_timeline_codec_round_trips_three_byte_steps() {
        let steps = vec![
            TitleRecordingStep {
                duration: 60,
                buttons_15: 0x01 | 0x40, // Right + Y
                buttons_17_packed: 0x00,
            },
            TitleRecordingStep {
                duration: 0, // 256 frames
                buttons_15: 0x80,
                buttons_17_packed: 0x80, // A
            },
        ];
        let encoded = encode_title_recording_steps(&steps);
        assert_eq!(encoded, vec![60, 0x41, 0x00, 0, 0x80, 0x80, 0xff]);
        assert_eq!(decode_title_recording_steps(&encoded).unwrap(), steps);
        assert!(decode_title_recording_steps(&[0x01, 0x02, 0xff]).is_none());
    }

    #[test]
    fn level_name_codec_round_trips_ligatures_and_digits() {
        let forest = encode_level_name_text("FOREST OF ILLUSION");
        assert_eq!(&forest[9..15], &[0x32, 0x33, 0x34, 0x35, 0x36, 0x37]);
        assert_eq!(decode_level_name_text(&forest), "FOREST OF ILLUSION");

        let yellow = encode_level_name_text("YELLOW SWITCH 89");
        assert_eq!(&yellow[0..5], &[0x38, 0x39, 0x3a, 0x3b, 0x3c]);
        assert_eq!(decode_level_name_text(&yellow), "YELLOW SWITCH 89");
    }

    #[test]
    fn overworld_message_codec_never_emits_terminator_and_round_trips() {
        let msg = encode_overworld_message_text("Hello Mario!\nPress A or B.");
        assert!(msg.0.iter().all(|&b| b != 0xfe));
        assert_eq!(
            decode_overworld_message_text(&msg),
            "Hello Mario!\nPress A or B."
        );
    }

    #[test]
    fn player_start_minimap_snap_matches_native_eight_pixel_half_tile_alignment() {
        assert_eq!(snap_player_start_coord(0), 0x0008);
        assert_eq!(snap_player_start_coord(0x93), 0x0098);
        assert_eq!(snap_player_start_coord(0xb8), 0x00b8);
    }
}
