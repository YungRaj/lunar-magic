use super::form::BossTileForm;
use super::workspace::BossSequenceWorkspace;
use eframe::egui;
use lm_overworld::BossSequenceMessage;

/// Exact 71-entry Boss Sequence display definition table recovered from Lunar Magic
/// `BossSequenceMessageEditorDialogProc` ($0053EB30) / `s_00_A_01_B_...` ($005E4E98).
const BOSS_DISPLAY_MAP: &[(u8, char)] = &[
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

const BLANK_TILE: u8 = 0x1f;

pub(super) fn decode_boss_tile(tile: u8) -> char {
    BOSS_DISPLAY_MAP
        .iter()
        .find_map(|&(byte, ch)| (byte == tile).then_some(ch))
        .unwrap_or('·')
}

pub(super) fn encode_boss_char(ch: char) -> u8 {
    BOSS_DISPLAY_MAP
        .iter()
        .find_map(|&(byte, c)| (c == ch).then_some(byte))
        .unwrap_or(BLANK_TILE)
}

pub(super) fn decode_boss_message_text(
    workspace: &BossSequenceWorkspace,
    message: usize,
) -> String {
    let mut lines = Vec::with_capacity(BossSequenceMessage::ROWS);
    for row in 0..BossSequenceMessage::ROWS {
        let line: String = (0..BossSequenceMessage::COLUMNS)
            .map(|col| decode_boss_tile(workspace.tile((message, row, col))))
            .collect();
        lines.push(line.trim_end().to_owned());
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines.join("\n")
}

pub(super) fn encode_boss_message_text(
    workspace: &mut BossSequenceWorkspace,
    message: usize,
    text: &str,
) -> Result<(), String> {
    let mut raw_lines = text.lines();
    for row in 0..BossSequenceMessage::ROWS {
        let mut chars = raw_lines.next().unwrap_or("").chars();
        for col in 0..BossSequenceMessage::COLUMNS {
            let tile = chars.next().map_or(BLANK_TILE, encode_boss_char);
            workspace.set_tile((message, row, col), tile)?;
        }
    }
    Ok(())
}

#[derive(Default)]
pub(super) struct BossPreviewState {
    loaded_message: Option<usize>,
    text_draft: String,
}

impl BossPreviewState {
    pub(super) fn clear(&mut self) {
        self.loaded_message = None;
        self.text_draft.clear();
    }

    pub(super) fn sync(&mut self, workspace: &BossSequenceWorkspace, message: usize) {
        self.loaded_message = Some(message);
        self.text_draft = decode_boss_message_text(workspace, message);
    }
}

pub(super) fn show_boss_message_preview(
    ui: &mut egui::Ui,
    workspace: &mut BossSequenceWorkspace,
    form: &mut BossTileForm,
    preview: &mut BossPreviewState,
    stale: bool,
) -> Result<(), String> {
    let mut message = usize::from_str_radix(form.message.trim(), 16)
        .unwrap_or(0)
        .min(6);
    if preview.loaded_message != Some(message) {
        preview.sync(workspace, message);
    }

    ui.separator();
    let mut error = None;
    ui.horizontal_wrapped(|ui| {
        ui.small("Castle message:");
        for idx in 0..7 {
            if ui
                .selectable_value(&mut message, idx, format!("#{idx}"))
                .clicked()
            {
                form.message = format!("{idx:02X}");
                form.selection_changed();
                let _ = form.load(workspace);
                preview.sync(workspace, idx);
            }
        }
        if ui
            .add_enabled(!stale, egui::Button::new("Clear message"))
            .on_hover_text("Fill all 8×24 cells of this message with spaces ($1F)")
            .clicked()
        {
            if let Err(err) = encode_boss_message_text(workspace, message, "") {
                error = Some(err);
            } else {
                preview.sync(workspace, message);
                let _ = form.load(workspace);
            }
        }
    });

    ui.add_enabled_ui(!stale, |ui| {
        if ui
            .add(
                egui::TextEdit::multiline(&mut preview.text_draft)
                    .font(egui::TextStyle::Monospace)
                    .desired_rows(8)
                    .desired_width(240.0),
            )
            .changed()
        {
            if let Err(err) = encode_boss_message_text(workspace, message, &preview.text_draft) {
                error = Some(err);
            } else {
                let _ = form.load(workspace);
            }
        }
    });
    if let Some(err) = error {
        return Err(err);
    }

    // Clickable 8×24 preview grid (clicking a cell loads it into the raw tile form).
    let sel_row = usize::from_str_radix(form.row.trim(), 16).ok();
    let sel_col = usize::from_str_radix(form.column.trim(), 16).ok();
    egui::Frame::canvas(ui.style())
        .fill(egui::Color32::from_rgb(16, 16, 28))
        .show(ui, |ui| {
            let cell = egui::vec2(10.0, 14.0);
            let grid_size = egui::vec2(
                BossSequenceMessage::COLUMNS as f32 * cell.x,
                BossSequenceMessage::ROWS as f32 * cell.y,
            );
            let (rect, response) = ui.allocate_exact_size(grid_size, egui::Sense::click());
            let painter = ui.painter_at(rect);
            for row in 0..BossSequenceMessage::ROWS {
                for col in 0..BossSequenceMessage::COLUMNS {
                    let ch = decode_boss_tile(workspace.tile((message, row, col)));
                    let cell_rect = egui::Rect::from_min_size(
                        egui::pos2(
                            rect.left() + col as f32 * cell.x,
                            rect.top() + row as f32 * cell.y,
                        ),
                        cell,
                    );
                    if sel_row == Some(row) && sel_col == Some(col) {
                        painter.rect_filled(cell_rect, 0.0, egui::Color32::from_rgb(80, 64, 24));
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
                if row < BossSequenceMessage::ROWS && col < BossSequenceMessage::COLUMNS {
                    form.message = format!("{message:02X}");
                    form.row = format!("{row:02X}");
                    form.column = format!("{col:02X}");
                    let _ = form.load(workspace);
                }
            }
        });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boss_display_definition_table_round_trips_authenticated_glyphs() {
        for &(byte, ch) in BOSS_DISPLAY_MAP {
            assert_eq!(decode_boss_tile(byte), ch);
            assert_eq!(encode_boss_char(ch), byte);
        }
        assert_eq!(encode_boss_char('8'), 0xae);
        assert_eq!(encode_boss_char('9'), 0xaf);
        assert_eq!(encode_boss_char('0'), 0x6b);
        assert_eq!(encode_boss_char('1'), 0x64);
    }
}
