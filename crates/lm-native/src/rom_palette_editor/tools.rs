use eframe::egui;
use lm_graphics::{Bgr555, PaletteChange, PaletteEntryOwner, PaletteOwnership, Rgb8};

/// Implements Lunar Magic's `InterpolatePaletteEditorRange` ($00571270):
/// - Normalizes `(start, end)` so `start <= end`, nudging off column-0 transparent indices.
/// - `vertical`: step `+16` down a single column (`(start ^ end) & 0xF == 0`); otherwise step `+1`.
/// - Skips column-0 entries (`idx & 0xF == 0`) and non-editable entries.
/// - Interpolates in OKLab space by default, or linear RGB when `linear_rgb` (`Z` held) is true.
pub(crate) fn interpolate_palette_range(
    colors: &[Bgr555],
    ownership: &PaletteOwnership,
    raw_start: usize,
    raw_end: usize,
    vertical: bool,
    linear_rgb: bool,
) -> Option<Vec<PaletteChange>> {
    interpolate_palette_range_with_predicate(
        colors,
        |index| ownership.owner(index) == Some(PaletteEntryOwner::Editable),
        raw_start,
        raw_end,
        vertical,
        linear_rgb,
    )
}

pub(crate) fn interpolate_palette_range_with_predicate(
    colors: &[Bgr555],
    is_editable: impl Fn(usize) -> bool,
    raw_start: usize,
    raw_end: usize,
    vertical: bool,
    linear_rgb: bool,
) -> Option<Vec<PaletteChange>> {
    let (mut start, mut end) = if raw_start <= raw_end {
        (raw_start, raw_end)
    } else {
        (raw_end, raw_start)
    };
    if start & 0x0f == 0 {
        start = start.saturating_add(1);
    }
    if end & 0x0f == 0 {
        end = end.saturating_sub(1);
    }
    let limit = colors.len().min(0x100);
    if start >= limit || end >= limit || start >= end {
        return None;
    }
    if vertical && ((start ^ end) & 0x0f) != 0 {
        return None;
    }
    let step = if vertical { 16 } else { 1 };
    let mut targets = Vec::new();
    let mut cursor = start + step;
    while cursor < end {
        if (cursor & 0x0f) != 0 && is_editable(cursor) {
            targets.push(cursor);
        }
        cursor += step;
    }
    if targets.is_empty() {
        return None;
    }

    let c0 = colors[start].to_rgb8();
    let c1 = colors[end].to_rgb8();
    let total_steps = (targets.len() + 1) as f64;
    let lab0 = rgb8_to_oklab(c0);
    let lab1 = rgb8_to_oklab(c1);

    let mut changes = Vec::with_capacity(targets.len());
    for (step_idx, index) in targets.into_iter().enumerate() {
        let t = (step_idx + 1) as f64 / total_steps;
        let rgb = if linear_rgb {
            Rgb8 {
                red: (f64::from(c0.red) + (f64::from(c1.red) - f64::from(c0.red)) * t)
                    .round()
                    .clamp(0.0, 255.0) as u8,
                green: (f64::from(c0.green) + (f64::from(c1.green) - f64::from(c0.green)) * t)
                    .round()
                    .clamp(0.0, 255.0) as u8,
                blue: (f64::from(c0.blue) + (f64::from(c1.blue) - f64::from(c0.blue)) * t)
                    .round()
                    .clamp(0.0, 255.0) as u8,
            }
        } else {
            oklab_to_rgb8([
                lab0[0] + (lab1[0] - lab0[0]) * t,
                lab0[1] + (lab1[1] - lab0[1]) * t,
                lab0[2] + (lab1[2] - lab0[2]) * t,
            ])
        };
        changes.push(PaletteChange {
            index,
            color: Bgr555::from_rgb8(rgb),
        });
    }
    Some(changes)
}

fn srgb_to_linear(channel: u8) -> f64 {
    let x = f64::from(channel) / 255.0;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(x: f64) -> u8 {
    let clamped = x.clamp(0.0, 1.0);
    let s = if clamped <= 0.003_130_8 {
        12.92 * clamped
    } else {
        1.055 * clamped.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

fn rgb8_to_oklab(rgb: Rgb8) -> [f64; 3] {
    let r = srgb_to_linear(rgb.red);
    let g = srgb_to_linear(rgb.green);
    let b = srgb_to_linear(rgb.blue);
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    [
        0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
    ]
}

fn oklab_to_rgb8(lab: [f64; 3]) -> Rgb8 {
    let l_ = lab[0] + 0.396_337_777_4 * lab[1] + 0.215_803_757_3 * lab[2];
    let m_ = lab[0] - 0.105_561_345_8 * lab[1] - 0.063_854_172_8 * lab[2];
    let s_ = lab[0] - 0.089_484_177_5 * lab[1] - 1.291_485_548_0 * lab[2];
    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;
    let r = 4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s;
    let g = -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s;
    let b = -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s;
    Rgb8 {
        red: linear_to_srgb(r),
        green: linear_to_srgb(g),
        blue: linear_to_srgb(b),
    }
}

/// Renders synchronized 5-bit SNES R/G/B (`0..=31`) + 15-bit BGR555 controls matching
/// `SnesColorEditorDialogProc` ($00568DB0).
pub(crate) fn show_snes_5bit_color_controls(
    ui: &mut egui::Ui,
    enabled: bool,
    color: Bgr555,
) -> Option<Bgr555> {
    let mut r = (color.0 & 0x1f) as u8;
    let mut g = ((color.0 >> 5) & 0x1f) as u8;
    let mut b = ((color.0 >> 10) & 0x1f) as u8;
    let mut raw = color.0 & 0x7fff;
    let mut rgb_changed = false;
    let mut raw_changed = false;

    ui.add_enabled_ui(enabled, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.small("SNES 5-bit R:");
            rgb_changed |= ui.add(egui::DragValue::new(&mut r).range(0..=31)).changed();
            ui.small("G:");
            rgb_changed |= ui.add(egui::DragValue::new(&mut g).range(0..=31)).changed();
            ui.small("B:");
            rgb_changed |= ui.add(egui::DragValue::new(&mut b).range(0..=31)).changed();
            ui.small("BGR555 $");
            raw_changed |= ui
                .add(
                    egui::DragValue::new(&mut raw)
                        .range(0..=0x7fff)
                        .hexadecimal(4, false, true),
                )
                .changed();
        });
    });

    if rgb_changed {
        let next = u16::from(r & 0x1f) | (u16::from(g & 0x1f) << 5) | (u16::from(b & 0x1f) << 10);
        return Some(Bgr555(next | (color.0 & 0x8000)));
    }
    if raw_changed {
        return Some(Bgr555((raw & 0x7fff) | (color.0 & 0x8000)));
    }
    None
}

pub(crate) enum PaletteToolAction {
    Undo,
    Redo,
    ClearInterpolationAnchor,
}

/// Renders Undo/Redo and Alt+Right-Click gradient interpolation status bar.
pub(crate) fn show_palette_history_and_interp_bar(
    ui: &mut egui::Ui,
    stale: bool,
    can_undo: bool,
    can_redo: bool,
    interp_anchor: Option<usize>,
) -> Option<PaletteToolAction> {
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(!stale && can_undo, egui::Button::new("Undo"))
            .on_hover_text("Undo last palette edit (Ctrl+Z)")
            .clicked()
        {
            action = Some(PaletteToolAction::Undo);
        }
        if ui
            .add_enabled(!stale && can_redo, egui::Button::new("Redo"))
            .on_hover_text("Redo palette edit (Ctrl+Y)")
            .clicked()
        {
            action = Some(PaletteToolAction::Redo);
        }
        if let Some(anchor) = interp_anchor {
            ui.colored_label(
                egui::Color32::LIGHT_BLUE,
                format!(
                    "Gradient start: ${anchor:02X} — Alt+Right-Click end color (hold Shift for column, Z for RGB)"
                ),
            );
            if ui.small_button("Cancel").clicked() {
                action = Some(PaletteToolAction::ClearInterpolationAnchor);
            }
        } else {
            ui.small("Alt+Right-Click two colors to interpolate gradient (OKLab; hold Z for RGB, Shift for column)");
        }
    });
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_interpolation_skips_col_zero_and_interpolates_oklab_and_rgb() {
        let mut colors = vec![Bgr555(0); 256];
        colors[0x11] = Bgr555(0x0000); // black
        colors[0x15] = Bgr555(0x001f); // pure red (31, 0, 0)
        let ownership = PaletteOwnership::editable(256);

        let rgb_changes =
            interpolate_palette_range(&colors, &ownership, 0x11, 0x15, false, true).unwrap();
        assert_eq!(rgb_changes.len(), 3);
        assert_eq!(
            rgb_changes.iter().map(|c| c.index).collect::<Vec<_>>(),
            vec![0x12, 0x13, 0x14]
        );
        // Monotonically increasing red channel in linear RGB
        let reds: Vec<u16> = rgb_changes.iter().map(|c| c.color.0 & 0x1f).collect();
        assert!(reds[0] > 0 && reds[0] < reds[1] && reds[1] < reds[2] && reds[2] < 31);

        let oklab_changes =
            interpolate_palette_range(&colors, &ownership, 0x15, 0x11, false, false).unwrap();
        assert_eq!(oklab_changes.len(), 3);
        let ok_reds: Vec<u16> = oklab_changes.iter().map(|c| c.color.0 & 0x1f).collect();
        assert!(ok_reds[0] > 0 && ok_reds[0] < ok_reds[1] && ok_reds[1] < ok_reds[2]);

        // Vertical interpolation across rows in same column (0x12 -> 0x42)
        colors[0x12] = Bgr555(0x0000);
        colors[0x42] = Bgr555(0x7c00); // pure blue
        let vert = interpolate_palette_range(&colors, &ownership, 0x12, 0x42, true, true).unwrap();
        assert_eq!(
            vert.iter().map(|c| c.index).collect::<Vec<_>>(),
            vec![0x22, 0x32]
        );
        // Mismatched column in vertical mode is rejected
        assert!(interpolate_palette_range(&colors, &ownership, 0x12, 0x43, true, true).is_none());
    }
}
