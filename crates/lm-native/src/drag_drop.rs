//! Drag-and-drop file classification and Lunar Magic sibling custom-sprite sidecar discovery.

use eframe::egui;
use std::path::{Path, PathBuf};

/// Supported file drops accepted by the main native editor window.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum DroppedFileAction {
    Rom(PathBuf),
    Mwl(PathBuf),
    Ssc(PathBuf),
    CustomSpritePair {
        data: PathBuf,
        descriptions: PathBuf,
    },
}

/// Discovered sibling custom-sprite sidecars placed next to a ROM (e.g. by PIXI / Lunar Magic).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct DiscoveredSpriteSidecars {
    pub(crate) ssc: Option<PathBuf>,
    pub(crate) custom_sprite_pair: Option<(PathBuf, PathBuf)>,
}

/// Classifies a dropped file path into a concrete editor open action.
pub(crate) fn classify_dropped_path(path: &Path) -> Option<DroppedFileAction> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "sfc" | "smc" => Some(DroppedFileAction::Rom(path.to_path_buf())),
        "mwl" => Some(DroppedFileAction::Mwl(path.to_path_buf())),
        "ssc" => Some(DroppedFileAction::Ssc(path.to_path_buf())),
        "mw2" => {
            let descriptions = sibling_with_extension(path, "mwt")?;
            Some(DroppedFileAction::CustomSpritePair {
                data: path.to_path_buf(),
                descriptions,
            })
        }
        "mwt" => {
            let data = sibling_with_extension(path, "mw2")?;
            Some(DroppedFileAction::CustomSpritePair {
                data,
                descriptions: path.to_path_buf(),
            })
        }
        _ => None,
    }
}

/// Discovers Lunar Magic / PIXI sibling `<rom_stem>.ssc` and `<rom_stem>.mw2` + `<rom_stem>.mwt`
/// files next to `rom_path`.
pub(crate) fn discover_rom_sprite_sidecars(rom_path: &Path) -> DiscoveredSpriteSidecars {
    let ssc = sibling_with_extension(rom_path, "ssc");
    let custom_sprite_pair = match (
        sibling_with_extension(rom_path, "mw2"),
        sibling_with_extension(rom_path, "mwt"),
    ) {
        (Some(data), Some(descriptions)) => Some((data, descriptions)),
        _ => None,
    };
    DiscoveredSpriteSidecars {
        ssc,
        custom_sprite_pair,
    }
}

fn sibling_with_extension(path: &Path, extension: &str) -> Option<PathBuf> {
    let candidate = path.with_extension(extension);
    if candidate.is_file() {
        return Some(candidate);
    }
    let upper = path.with_extension(extension.to_ascii_uppercase());
    upper.is_file().then_some(upper)
}

/// Draws a non-intrusive translucent overlay when files are dragged over the editor window.
pub(crate) fn paint_drag_hover_overlay(context: &egui::Context) {
    let hovering = context.input(|input| !input.raw.hovered_files.is_empty());
    if !hovering {
        return;
    }
    let rect = context.screen_rect();
    let painter = context.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("lm-drag-hover-overlay"),
    ));
    painter.rect_filled(
        rect,
        0.0,
        egui::Color32::from_rgba_unmultiplied(18, 24, 38, 175),
    );
    painter.rect_stroke(
        rect.shrink(16.0),
        10.0,
        egui::Stroke::new(2.5, egui::Color32::from_rgb(99, 179, 237)),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "Drop ROM (.sfc / .smc), Level (.mwl), or Sprite Sidecar (.ssc / .mw2 / .mwt)",
        egui::FontId::proportional(20.0),
        egui::Color32::WHITE,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn classifies_rom_mwl_ssc_and_paired_custom_sprite_drops() {
        let dir = std::env::temp_dir().join(format!("lm-drag-drop-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let rom = dir.join("MyHack.sfc");
        let mwl = dir.join("105.mwl");
        let ssc = dir.join("MyHack.ssc");
        let mw2 = dir.join("MyHack.mw2");
        let mwt = dir.join("MyHack.mwt");
        let txt = dir.join("notes.txt");
        for path in [&rom, &mwl, &ssc, &mw2, &mwt, &txt] {
            fs::write(path, b"test").unwrap();
        }

        assert_eq!(
            classify_dropped_path(&rom),
            Some(DroppedFileAction::Rom(rom.clone()))
        );
        assert_eq!(
            classify_dropped_path(&mwl),
            Some(DroppedFileAction::Mwl(mwl.clone()))
        );
        assert_eq!(
            classify_dropped_path(&ssc),
            Some(DroppedFileAction::Ssc(ssc.clone()))
        );
        assert_eq!(
            classify_dropped_path(&mw2),
            Some(DroppedFileAction::CustomSpritePair {
                data: mw2.clone(),
                descriptions: mwt.clone(),
            })
        );
        assert_eq!(
            classify_dropped_path(&mwt),
            Some(DroppedFileAction::CustomSpritePair {
                data: mw2.clone(),
                descriptions: mwt.clone(),
            })
        );
        assert_eq!(classify_dropped_path(&txt), None);

        let discovered = discover_rom_sprite_sidecars(&rom);
        assert_eq!(discovered.ssc, Some(ssc));
        assert_eq!(discovered.custom_sprite_pair, Some((mw2, mwt)));

        let _ = fs::remove_dir_all(&dir);
    }
}
