use eframe::egui;
use lm_overworld::{
    EventNumberMap, NativeOverworldLevelNameTable, NativeOverworldPlayerStarts, OverworldLevelName,
    OverworldMessage,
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

#[cfg(test)]
mod tests {
    use super::*;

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
