//! Searchable keyboard shortcut quick-reference sheet with link to the shortcut customizer.

use eframe::egui;

struct ShortcutEntry {
    category: &'static str,
    keys: &'static str,
    description: &'static str,
}

const SHORTCUTS: &[ShortcutEntry] = &[
    ShortcutEntry {
        category: "File & Project",
        keys: "Ctrl/Cmd + O",
        description: "Open ROM file (or drag & drop .sfc/.smc/.mwl/.ssc/.mw2/.mwt)",
    },
    ShortcutEntry {
        category: "File & Project",
        keys: "Ctrl/Cmd + S",
        description: "Save ROM changes atomically",
    },
    ShortcutEntry {
        category: "File & Project",
        keys: "Ctrl/Cmd + Z / Y",
        description: "Undo / Redo transactional ROM edit",
    },
    ShortcutEntry {
        category: "Live Playtesting",
        keys: "F4 / F5",
        description: "Test current level in embedded libretro core or external emulator",
    },
    ShortcutEntry {
        category: "Level Editor",
        keys: "Insert",
        description: "Place active object or sprite template at pointer",
    },
    ShortcutEntry {
        category: "Level Editor",
        keys: "Right-Click",
        description: "Duplicate & relocate selected object(s) or sprite(s) to pointer",
    },
    ShortcutEntry {
        category: "Level Editor",
        keys: "Ctrl + A",
        description: "Select all positioned objects or sprites in active layer",
    },
    ShortcutEntry {
        category: "Level Editor",
        keys: "Delete / Ctrl+Delete",
        description: "Delete selected object(s) or sprite(s) atomically",
    },
    ShortcutEntry {
        category: "Level Editor",
        keys: "Ctrl + Wheel",
        description: "Zoom level canvas in / out",
    },
    ShortcutEntry {
        category: "Overworld Editor",
        keys: "1 – 7",
        description: "Switch tools (Select, Brush, Rectangle, Fill, Replace, Marquee, Sprites)",
    },
    ShortcutEntry {
        category: "Overworld Editor",
        keys: "L",
        description: "Toggle Layer 1 structures / Layer 2 terrain editing",
    },
    ShortcutEntry {
        category: "Overworld Editor",
        keys: "G",
        description: "Toggle 8x8 / 16x16 grid overlay",
    },
    ShortcutEntry {
        category: "Overworld Editor",
        keys: "H / V",
        description: "Flip active Layer 2 tile horizontally / vertically",
    },
    ShortcutEntry {
        category: "Overworld Editor",
        keys: "Space",
        description: "Toggle live Overworld ExAnimation playback",
    },
    ShortcutEntry {
        category: "Overworld Editor",
        keys: "Right-Click",
        description: "Eyedropper — pick tile under cursor",
    },
    ShortcutEntry {
        category: "Help",
        keys: "Shift + F1",
        description: "Toggle this Keyboard Shortcut Cheat-Sheet",
    },
];

#[derive(Default)]
pub(crate) struct ShortcutCheatSheet {
    open: bool,
    filter: String,
}

impl ShortcutCheatSheet {
    pub(crate) fn toggle(&mut self) {
        self.open = !self.open;
    }

    /// Shows the searchable cheat-sheet window. Returns `true` if the user clicked
    /// "Customize Shortcuts..." to open the full [`crate::shortcut_editor::ShortcutEditor`].
    pub(crate) fn show(&mut self, context: &egui::Context) -> bool {
        if !self.open {
            return false;
        }
        let mut open = self.open;
        let mut open_customizer = false;
        egui::Window::new("Keyboard Shortcuts Reference")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(560.0)
            .default_height(460.0)
            .show(context, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Filter:");
                    ui.text_edit_singleline(&mut self.filter);
                    if !self.filter.is_empty() && ui.small_button("Clear").clicked() {
                        self.filter.clear();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Customize Shortcuts...").clicked() {
                            open_customizer = true;
                        }
                    });
                });
                ui.separator();
                let needle = self.filter.trim().to_ascii_lowercase();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    egui::Grid::new("lm-shortcut-cheat-sheet-grid")
                        .num_columns(3)
                        .striped(true)
                        .spacing([14.0, 6.0])
                        .show(ui, |ui| {
                            ui.strong("Workspace");
                            ui.strong("Shortcut");
                            ui.strong("Action");
                            ui.end_row();
                            for entry in matching_entries(&needle) {
                                ui.label(entry.category);
                                ui.code(entry.keys);
                                ui.label(entry.description);
                                ui.end_row();
                            }
                        });
                });
            });
        self.open = open;
        open_customizer
    }
}

fn matching_entries(needle_lower: &str) -> Vec<&'static ShortcutEntry> {
    if needle_lower.is_empty() {
        return SHORTCUTS.iter().collect();
    }
    SHORTCUTS
        .iter()
        .filter(|entry| {
            entry.category.to_ascii_lowercase().contains(needle_lower)
                || entry.keys.to_ascii_lowercase().contains(needle_lower)
                || entry
                    .description
                    .to_ascii_lowercase()
                    .contains(needle_lower)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_matches_categories_keys_and_actions() {
        assert_eq!(matching_entries("").len(), SHORTCUTS.len());
        assert!(matching_entries("f5").iter().any(|e| e.keys.contains("F5")));
        assert!(
            matching_entries("overworld")
                .iter()
                .all(|e| e.category == "Overworld Editor")
        );
        assert!(matching_entries("nonexistent-xyz").is_empty());
    }
}
