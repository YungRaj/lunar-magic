use crate::{document_loader::DocumentLoader, native_clipboard};
use eframe::egui;
use lm_app::{
    AppState, Command, ExtendedUiTextKey as Key, LocalizationCatalog, PaletteController,
    PaletteControllerEdit, ProfiledControllerSnapshot, RevisionProfile,
};
use lm_graphics::{Bgr555, PaletteChange, PaletteEntryOwner, Rgb8};

mod commit;
mod lifecycle;
mod ownership;
pub(crate) mod tools;
pub(crate) mod transfer;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PendingClose {
    Editor,
    Application,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PalettePasteTarget {
    Color,
    Row,
}

struct Workspace {
    controller: PaletteController,
    profile: RevisionProfile,
    slot: u16,
    image: lm_rom::RomImage,
    internal_header: usize,
}

struct PendingLoad {
    profiled: ProfiledControllerSnapshot,
}

#[derive(Default)]
pub(crate) struct RomPaletteEditor {
    workspace: Option<Workspace>,
    selected: usize,
    search_start: String,
    search_end: String,
    error: Option<String>,
    pending_close: Option<PendingClose>,
    loader: DocumentLoader,
    pending_load: Option<PendingLoad>,
    manifest_loader: crate::rom_ownership::RomOwnershipLoader,
    transfer_loader: DocumentLoader,
    transfer_persistence: crate::persistence_worker::PersistenceWorker,
    pending_transfer: Option<transfer::PendingTransfer>,
    pending_row_start: Option<usize>,
    rgb_expansion: Option<lm_graphics::RgbChannelExpansion>,
    palette_mask: Vec<u8>,
    palette_mask_edit: bool,
    palette_paste_target: Option<PalettePasteTarget>,
    interp_anchor: Option<usize>,
    undo_stack: Vec<Vec<Bgr555>>,
    redo_stack: Vec<Vec<Bgr555>>,
}

impl RomPaletteEditor {
    pub(crate) fn stage_recovery_on_project(
        &self,
        app: &AppState,
        staged: &mut lm_project::Project,
    ) -> Result<(), String> {
        let workspace = self
            .workspace
            .as_ref()
            .ok_or("palette workspace is closed")?;
        if !workspace.controller.is_modified() {
            return Err("palette workspace has no staged recovery edit".into());
        }
        if workspace.controller.revision() != app.project_revision() {
            return Err("palette recovery controller was prepared from a stale revision".into());
        }
        let search =
            crate::rom_allocation::parse_search_range(&self.search_start, &self.search_end)?;
        let allocation = workspace
            .profile
            .allocation_policy_for_rom(search, &staged.rom, workspace.internal_header)
            .map_err(|error| error.to_string())?;
        workspace
            .controller
            .save_to_project(
                staged,
                &lm_project::PaletteSaveOptions {
                    allocation,
                    previous_block: None,
                    reuse_identical: true,
                    erase_fill: 0xff,
                },
            )
            .map_err(|error| error.to_string())
    }

    pub(crate) fn staged_recovery_mutation(
        &self,
        app: &AppState,
    ) -> Result<Option<lm_project::RomMutation>, String> {
        let workspace = self
            .workspace
            .as_ref()
            .ok_or("palette workspace is closed")?;
        if !workspace.controller.is_modified() {
            return Ok(None);
        }
        let command = self.prepare_commit()?;
        let Command::CommitRomMutation {
            expected_revision,
            mutation,
            ..
        } = command
        else {
            return Err("palette recovery expected one prepared ROM mutation".into());
        };
        if expected_revision != app.project_revision() {
            return Err("palette recovery mutation was prepared from a stale revision".into());
        }
        Ok(Some(mutation))
    }

    pub(crate) fn staged_recovery_generation(&self, app: &AppState) -> Option<u64> {
        let workspace = self.workspace.as_ref()?;
        workspace.controller.is_modified().then(|| {
            app.project_revision().wrapping_mul(0xd6e8_feb8_6659_fd93)
                ^ workspace.controller.revision().rotate_left(17)
                ^ 0x5041_4c45_5454_4500
        })
    }

    pub(crate) fn staged_recovery_snapshot(
        &self,
        app: &AppState,
    ) -> Result<Option<lm_app::RecoverySnapshot>, String> {
        let workspace = self
            .workspace
            .as_ref()
            .ok_or("palette workspace is closed")?;
        if !workspace.controller.is_modified() {
            return Ok(app.recovery_snapshot());
        }
        let mutation = self
            .staged_recovery_mutation(app)?
            .ok_or("staged palette mutation disappeared")?;
        app.recovery_snapshot_with_mutation(&mutation, None)
            .map_err(|error| error.to_string())
    }

    pub(crate) fn show(
        &mut self,
        context: &egui::Context,
        revision: u64,
        catalog: Option<&LocalizationCatalog>,
    ) -> (bool, Option<Command>) {
        if let Some(result) = self.loader.show(context) {
            self.finish_ownership_load(result, revision);
        }
        self.poll_transfer_file_io(context, revision);
        let mut command = match self.manifest_loader.show(context, revision) {
            Some(Ok(manifest)) => match self.prepare_commit_owned(&manifest) {
                Ok(command) => Some(command),
                Err(error) => {
                    self.error = Some(error);
                    None
                }
            },
            Some(Err(error)) => {
                self.error = Some(error);
                None
            }
            None => None,
        };
        if self.workspace.is_some() {
            egui::Window::new(text(catalog, Key::RomPaletteTitle))
                .default_size([600.0, 560.0])
                .show(context, |ui| {
                    if let Some(ui_command) = self.contents(ui, revision, catalog) {
                        command = Some(ui_command);
                    }
                });
        }
        let approved = self.close_confirmation(context, catalog);
        self.show_error(context, catalog);
        (approved, command)
    }
    fn contents(
        &mut self,
        ui: &mut egui::Ui,
        revision: u64,
        catalog: Option<&LocalizationCatalog>,
    ) -> Option<Command> {
        let pasted = ui.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Paste(text) => Some(text.clone()),
                _ => None,
            })
        });
        let workspace = self.workspace.as_ref()?;
        let stale = workspace.controller.revision() != revision;
        let transfer_busy =
            self.transfer_loader.is_running() || self.transfer_persistence.is_running();
        if stale {
            ui.colored_label(
                egui::Color32::YELLOW,
                text(catalog, Key::RomPaletteStaleNotice),
            );
        }
        self.raw_palette_file_controls(ui, stale, revision, catalog);
        self.palette_mask_controls(ui, catalog);
        let palette_locked = stale || self.transfer_loader.is_running();
        let (shortcut_undo, shortcut_redo) = if !palette_locked && !ui.ctx().wants_keyboard_input()
        {
            ui.input_mut(|input| {
                (
                    input.consume_key(egui::Modifiers::COMMAND, egui::Key::Z),
                    input.consume_key(egui::Modifiers::COMMAND, egui::Key::Y),
                )
            })
        } else {
            (false, false)
        };
        if shortcut_undo {
            self.undo_palette();
        } else if shortcut_redo {
            self.redo_palette();
        }
        if let Some(action) = tools::show_palette_history_and_interp_bar(
            ui,
            palette_locked,
            !self.undo_stack.is_empty(),
            !self.redo_stack.is_empty(),
            self.interp_anchor,
        ) {
            match action {
                tools::PaletteToolAction::Undo => self.undo_palette(),
                tools::PaletteToolAction::Redo => self.redo_palette(),
                tools::PaletteToolAction::ClearInterpolationAnchor => self.interp_anchor = None,
            }
        }
        ui.add_enabled_ui(!palette_locked, |ui| {
            self.palette_surface(ui, palette_locked, pasted, catalog);
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(text(catalog, Key::RomPaletteAllocation));
            ui.text_edit_singleline(&mut self.search_start);
            ui.label(text(catalog, Key::RomPaletteRangeSeparator));
            ui.text_edit_singleline(&mut self.search_end);
        });
        let modified = self
            .workspace
            .as_ref()
            .is_some_and(|w| w.controller.is_modified());
        if ui
            .add_enabled(
                modified && !stale && !self.manifest_loader.is_running() && !transfer_busy,
                egui::Button::new(text(catalog, Key::RomPaletteCommit)),
            )
            .clicked()
        {
            match self.prepare_commit() {
                Ok(command) => {
                    return Some(command);
                }
                Err(error) => self.error = Some(error),
            }
        }
        if ui
            .add_enabled(
                modified && !stale && !self.manifest_loader.is_running() && !transfer_busy,
                egui::Button::new(text(catalog, Key::RomPaletteCommitReclaim)),
            )
            .clicked()
        {
            if let Err(error) = self.manifest_loader.choose_and_start(revision) {
                self.error = Some(error);
            }
        }
        ui.label(text(
            catalog,
            if modified {
                Key::RomPaletteStaged
            } else {
                Key::RomPaletteUnmodified
            },
        ));
        None
    }
    fn palette_surface(
        &mut self,
        ui: &mut egui::Ui,
        stale: bool,
        pasted: Option<String>,
        catalog: Option<&LocalizationCatalog>,
    ) {
        let Some(workspace) = self.workspace.as_ref() else {
            self.error = Some("palette workspace is closed".into());
            return;
        };
        let colors = workspace.controller.palette().colors.clone();
        if self.palette_mask.len() != colors.len() {
            self.palette_mask = vec![1; colors.len()];
        }
        self.selected = self.selected.min(colors.len().saturating_sub(1));
        if let Some(result) = self.palette_grid(ui, &colors, stale) {
            match result {
                Ok(changes) => self.apply(PaletteControllerEdit::ApplyChanges(changes)),
                Err(error) => self.error = Some(error),
            }
        }
        if let Some(text) = pasted {
            if stale {
                if self.palette_paste_target.take().is_some() {
                    self.error = Some("palette paste arrived while editing was unavailable".into());
                }
            } else if let Some(target) = self.palette_paste_target.take() {
                match palette_paste_changes(&text, self.selected, colors.len(), target) {
                    Ok(changes) => self.apply(PaletteControllerEdit::ApplyChanges(changes)),
                    Err(error) => self.error = Some(error),
                }
            }
        }
        if let Some(color) = colors.get(self.selected).copied() {
            self.selected_color_controls(ui, stale, color, catalog);
        }
    }

    fn palette_grid(
        &mut self,
        ui: &mut egui::Ui,
        colors: &[Bgr555],
        stale: bool,
    ) -> Option<Result<Vec<PaletteChange>, String>> {
        let mut native_paste = None;
        egui::ScrollArea::vertical()
            .max_height(360.0)
            .show(ui, |ui| {
                egui::Grid::new("rom-palette-grid")
                    .spacing([3.0, 3.0])
                    .show(ui, |ui| {
                        for (index, color) in colors.iter().copied().enumerate() {
                            let rgb = color.to_rgb8();
                            let label = if self.palette_mask[index] == 0 {
                                "X"
                            } else if self.interp_anchor == Some(index) {
                                "◆"
                            } else if index == self.selected {
                                "•"
                            } else {
                                ""
                            };
                            let response = ui.add_sized(
                                [25.0, 25.0],
                                egui::Button::new(label)
                                    .fill(egui::Color32::from_rgb(rgb.red, rgb.green, rgb.blue)),
                            );
                            if response.clicked() {
                                if self.palette_mask_edit {
                                    toggle_palette_mask(
                                        &mut self.palette_mask,
                                        index,
                                        ui.input(|input| input.modifiers.alt),
                                    );
                                } else {
                                    self.selected = index;
                                    let modifiers = ui.input(|input| input.modifiers);
                                    if modifiers.ctrl {
                                        let encoded = if modifiers.alt {
                                            palette_row(colors, index).and_then(|row| {
                                                native_clipboard::copy_palette_row_to_system(
                                                    ui.ctx(),
                                                    row,
                                                )
                                            })
                                        } else {
                                            native_clipboard::copy_palette_color_to_system(
                                                ui.ctx(),
                                                color,
                                            )
                                        };
                                        match encoded {
                                            Ok(()) => {}
                                            Err(error) => self.error = Some(error),
                                        }
                                    }
                                }
                            }
                            if !stale && !self.palette_mask_edit && response.secondary_clicked() {
                                let modifiers = ui.input(|input| input.modifiers);
                                if modifiers.ctrl {
                                    self.selected = index;
                                    let target = if modifiers.alt {
                                        PalettePasteTarget::Row
                                    } else {
                                        PalettePasteTarget::Color
                                    };
                                    let request = match target {
                                        PalettePasteTarget::Color => {
                                            native_clipboard::request_palette_color_paste(ui.ctx())
                                                .map(|value| {
                                                    value.map(|color| {
                                                        vec![PaletteChange { index, color }]
                                                    })
                                                })
                                        }
                                        PalettePasteTarget::Row => {
                                            native_clipboard::request_palette_row_paste(ui.ctx())
                                                .map(|value| {
                                                    value.map(|row| {
                                                        let start = index / 16 * 16;
                                                        row.into_iter()
                                                            .enumerate()
                                                            .map(|(offset, color)| PaletteChange {
                                                                index: start + offset,
                                                                color,
                                                            })
                                                            .collect()
                                                    })
                                                })
                                        }
                                    };
                                    match request {
                                        Ok(Some(changes)) => native_paste = Some(Ok(changes)),
                                        Ok(None) => self.palette_paste_target = Some(target),
                                        Err(error) => native_paste = Some(Err(error)),
                                    }
                                } else if modifiers.alt {
                                    if let Some(start) = self.interp_anchor.take() {
                                        let linear_rgb =
                                            ui.input(|input| input.key_down(egui::Key::Z));
                                        if let Some(ownership) = self
                                            .workspace
                                            .as_ref()
                                            .map(|w| w.controller.ownership())
                                            && let Some(changes) = tools::interpolate_palette_range(
                                                colors,
                                                ownership,
                                                start,
                                                index,
                                                modifiers.shift,
                                                linear_rgb,
                                            )
                                        {
                                            native_paste = Some(Ok(changes));
                                        }
                                    } else {
                                        self.interp_anchor = Some(index);
                                    }
                                }
                            }
                            if index % 16 == 15 {
                                ui.end_row();
                            }
                        }
                    });
            });
        native_paste
    }

    fn selected_color_controls(
        &mut self,
        ui: &mut egui::Ui,
        stale: bool,
        color: Bgr555,
        catalog: Option<&LocalizationCatalog>,
    ) {
        let rgb = color.to_rgb8();
        let mut value = [rgb.red, rgb.green, rgb.blue];
        ui.label(
            text(catalog, Key::RomPaletteColorFormat)
                .replace("{index}", &format!("{:03X}", self.selected))
                .replace("{value}", &format!("{:04X}", color.0)),
        );
        let owner = self
            .workspace
            .as_ref()
            .and_then(|workspace| workspace.controller.ownership().owner(self.selected));
        let editable = ownership::show(ui, owner, catalog);
        let row_colors: Option<[Bgr555; 16]> = palette_row(
            &self
                .workspace
                .as_ref()
                .expect("palette controls require an open workspace")
                .controller
                .palette()
                .colors,
            self.selected,
        )
        .ok()
        .and_then(|row| row.try_into().ok());
        let row_editable = self.workspace.as_ref().is_some_and(|workspace| {
            let start = self.selected / 16 * 16;
            row_colors.is_some()
                && (start..start + 16).all(|index| {
                    workspace.controller.ownership().owner(index)
                        == Some(PaletteEntryOwner::Editable)
                })
        });
        ui.horizontal(|ui| {
            if ui
                .button(text(catalog, Key::NativeAssetsPaletteCopyColor))
                .clicked()
            {
                if let Err(error) = native_clipboard::copy_palette_color_to_system(ui.ctx(), color)
                {
                    self.error = Some(error);
                }
            }
            if ui
                .add_enabled(
                    !stale && editable,
                    egui::Button::new(text(catalog, Key::NativeAssetsPalettePasteColor)),
                )
                .clicked()
            {
                match native_clipboard::request_palette_color_paste(ui.ctx()) {
                    Ok(Some(color)) => {
                        self.apply(PaletteControllerEdit::ApplyChanges(vec![PaletteChange {
                            index: self.selected,
                            color,
                        }]))
                    }
                    Ok(None) => self.palette_paste_target = Some(PalettePasteTarget::Color),
                    Err(error) => self.error = Some(error),
                }
            }
            if ui
                .add_enabled(
                    row_colors.is_some(),
                    egui::Button::new(text(catalog, Key::NativeAssetsPaletteCopyRow)),
                )
                .clicked()
            {
                if let Err(error) = native_clipboard::copy_palette_row_to_system(
                    ui.ctx(),
                    row_colors.as_ref().expect("enabled row is complete"),
                ) {
                    self.error = Some(error);
                }
            }
            if ui
                .add_enabled(
                    !stale && row_editable,
                    egui::Button::new(text(catalog, Key::NativeAssetsPalettePasteRow)),
                )
                .clicked()
            {
                match native_clipboard::request_palette_row_paste(ui.ctx()) {
                    Ok(Some(colors)) => {
                        let start = self.selected / 16 * 16;
                        self.apply(PaletteControllerEdit::ApplyChanges(
                            colors
                                .into_iter()
                                .enumerate()
                                .map(|(offset, color)| PaletteChange {
                                    index: start + offset,
                                    color,
                                })
                                .collect(),
                        ));
                    }
                    Ok(None) => self.palette_paste_target = Some(PalettePasteTarget::Row),
                    Err(error) => self.error = Some(error),
                }
            }
        });
        ui.small(text(catalog, Key::RomPaletteShortcutNotice));
        if ui
            .add_enabled_ui(!stale && editable, |ui| {
                ui.color_edit_button_srgb(&mut value)
            })
            .inner
            .changed()
        {
            self.apply(PaletteControllerEdit::ApplyChanges(vec![PaletteChange {
                index: self.selected,
                color: Bgr555::from_rgb8(Rgb8 {
                    red: value[0],
                    green: value[1],
                    blue: value[2],
                }),
            }]));
        }
        if let Some(next_color) =
            tools::show_snes_5bit_color_controls(ui, !stale && editable, color)
        {
            self.apply(PaletteControllerEdit::ApplyChanges(vec![PaletteChange {
                index: self.selected,
                color: next_color,
            }]));
        }
    }

    fn palette_mask_controls(&mut self, ui: &mut egui::Ui, catalog: Option<&LocalizationCatalog>) {
        ui.horizontal(|ui| {
            ui.toggle_value(
                &mut self.palette_mask_edit,
                text(catalog, Key::RomPaletteMaskMode),
            );
            if ui
                .add_enabled(
                    self.palette_mask_edit,
                    egui::Button::new(text(catalog, Key::RomPaletteEnableAll)),
                )
                .clicked()
            {
                self.palette_mask.fill(1);
            }
            if ui
                .add_enabled(
                    self.palette_mask_edit,
                    egui::Button::new(text(catalog, Key::RomPaletteDisableAll)),
                )
                .clicked()
            {
                self.palette_mask.fill(0);
            }
        });
        if self.palette_mask_edit {
            ui.small(text(catalog, Key::RomPaletteMaskNotice));
        }
    }
    fn apply(&mut self, edit: PaletteControllerEdit) {
        let Some(workspace) = self.workspace.as_mut() else {
            self.error = Some("palette workspace is closed".into());
            return;
        };
        let before = workspace.controller.palette().colors.clone();
        if let Err(error) = workspace.controller.apply_edits(&[edit]) {
            self.error = Some(error.to_string());
        } else if workspace.controller.palette().colors != before {
            self.undo_stack.push(before);
            if self.undo_stack.len() > 64 {
                self.undo_stack.remove(0);
            }
            self.redo_stack.clear();
        }
    }

    fn undo_palette(&mut self) {
        let Some(previous) = self.undo_stack.pop() else {
            return;
        };
        let Some(workspace) = self.workspace.as_mut() else {
            return;
        };
        let current = workspace.controller.palette().colors.clone();
        let changes: Vec<PaletteChange> = previous
            .iter()
            .enumerate()
            .filter(|&(index, &color)| current.get(index).copied() != Some(color))
            .map(|(index, &color)| PaletteChange { index, color })
            .collect();
        if !changes.is_empty()
            && let Err(error) = workspace
                .controller
                .apply_edits(&[PaletteControllerEdit::ApplyChanges(changes)])
        {
            self.error = Some(error.to_string());
            self.undo_stack.push(previous);
        } else {
            self.redo_stack.push(current);
        }
    }

    fn redo_palette(&mut self) {
        let Some(next) = self.redo_stack.pop() else {
            return;
        };
        let Some(workspace) = self.workspace.as_mut() else {
            return;
        };
        let current = workspace.controller.palette().colors.clone();
        let changes: Vec<PaletteChange> = next
            .iter()
            .enumerate()
            .filter(|&(index, &color)| current.get(index).copied() != Some(color))
            .map(|(index, &color)| PaletteChange { index, color })
            .collect();
        if !changes.is_empty()
            && let Err(error) = workspace
                .controller
                .apply_edits(&[PaletteControllerEdit::ApplyChanges(changes)])
        {
            self.error = Some(error.to_string());
            self.redo_stack.push(next);
        } else {
            self.undo_stack.push(current);
        }
    }
}

fn text(catalog: Option<&LocalizationCatalog>, key: Key) -> String {
    crate::frontend_ui::extended_localized_text(catalog, key)
}

fn toggle_palette_mask(mask: &mut [u8], index: usize, whole_row: bool) {
    let Some(entry) = mask.get(index) else {
        return;
    };
    let value = u8::from(*entry == 0);
    if whole_row {
        let start = index / 16 * 16;
        let end = (start + 16).min(mask.len());
        mask[start..end].fill(value);
    } else {
        mask[index] = value;
    }
}

fn palette_row(colors: &[Bgr555], index: usize) -> Result<&[Bgr555], String> {
    let start = index / 16 * 16;
    let end = start
        .checked_add(16)
        .ok_or_else(|| "palette-row range overflow".to_string())?;
    colors
        .get(start..end)
        .ok_or_else(|| "selected color does not belong to a complete 16-color row".to_string())
}

fn palette_paste_changes(
    text: &str,
    selected: usize,
    color_count: usize,
    target: PalettePasteTarget,
) -> Result<Vec<PaletteChange>, String> {
    match target {
        PalettePasteTarget::Color => {
            if selected >= color_count {
                return Err("selected palette color is out of range".into());
            }
            Ok(vec![PaletteChange {
                index: selected,
                color: native_clipboard::decode_palette_color(text)?,
            }])
        }
        PalettePasteTarget::Row => {
            let start = selected / 16 * 16;
            let end = start
                .checked_add(16)
                .ok_or_else(|| "palette-row range overflow".to_string())?;
            if end > color_count {
                return Err("selected color does not belong to a complete 16-color row".into());
            }
            Ok(native_clipboard::decode_palette_row(text)?
                .into_iter()
                .enumerate()
                .map(|(offset, color)| PaletteChange {
                    index: start + offset,
                    color,
                })
                .collect())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_rom_palette_surface_uses_every_typed_key() {
        let sources = [
            include_str!("rom_palette_editor.rs"),
            include_str!("rom_palette_editor/lifecycle.rs"),
            include_str!("rom_palette_editor/ownership.rs"),
            include_str!("rom_palette_editor/transfer.rs"),
        ]
        .join("\n");
        for key in Key::ALL
            .into_iter()
            .filter(|key| format!("{key:?}").starts_with("RomPalette"))
        {
            assert!(
                sources.contains(&format!("Key::{key:?}")),
                "missing ROM palette label {key:?}"
            );
        }
    }

    #[test]
    fn complete_rom_palette_surface_has_no_literal_widget_text() {
        let sources = [
            include_str!("rom_palette_editor.rs"),
            include_str!("rom_palette_editor/lifecycle.rs"),
            include_str!("rom_palette_editor/ownership.rs"),
            include_str!("rom_palette_editor/transfer.rs"),
        ]
        .join("\n");
        for literal_widget in [
            "Window::new(\"",
            "ui.heading(\"",
            "ui.label(\"",
            "ui.button(\"",
            "ui.small(\"",
            "Button::new(\"",
        ] {
            assert!(
                !sources.contains(literal_widget),
                "ROM palette editor regressed to fixed widget text: {literal_widget}"
            );
        }
    }
    use crate::native_clipboard;
    use lm_graphics::{Bgr555, PaletteOwnership};

    #[test]
    fn palette_mask_click_and_alt_row_preserve_unrelated_and_partial_rows() {
        let mut mask = vec![0x80; 257];
        toggle_palette_mask(&mut mask, 17, false);
        assert_eq!(mask[17], 0);
        assert_eq!(mask[16], 0x80);

        toggle_palette_mask(&mut mask, 17, true);
        assert!(mask[16..32].iter().all(|entry| *entry == 1));
        assert_eq!(mask[15], 0x80);
        assert_eq!(mask[32], 0x80);

        toggle_palette_mask(&mut mask, 256, true);
        assert_eq!(mask[256], 0);
        assert_eq!(mask[255], 0x80);
    }

    #[test]
    fn palette_row_paste_targets_the_complete_selected_row_and_rejects_partial_tail() {
        let colors: [Bgr555; 16] = std::array::from_fn(|index| {
            Bgr555(u16::try_from(index + 1).expect("sixteen palette entries fit u16"))
        });
        let text = native_clipboard::encode_palette_row(&colors).unwrap();
        let changes = palette_paste_changes(&text, 19, 257, PalettePasteTarget::Row).unwrap();
        assert_eq!(changes.len(), 16);
        assert_eq!((changes[0].index, changes[15].index), (16, 31));
        assert_eq!(
            (changes[0].color, changes[15].color),
            (colors[0], colors[15])
        );
        assert!(palette_paste_changes(&text, 256, 257, PalettePasteTarget::Row).is_err());
    }

    #[test]
    fn staged_rom_palette_edit_is_recovered_without_committing_live_project() {
        let mut source = AppState::default();
        source
            .load_rom(crate::test_support::pristine_smw_us_rom_bytes())
            .unwrap();
        source
            .dispatch(Command::ConvertRomTo64MbitExLoRom {
                expected_revision: source.project_revision(),
            })
            .unwrap();
        let profile = lm_profile::test_support::profile();
        let mut project = lm_project::Project::new(
            lm_rom::RomImage::from_bytes(source.project().unwrap().save_snapshot()).unwrap(),
        );
        let initial = lm_graphics::Palette {
            colors: vec![Bgr555(0x0123); profile.palette.colors_per_palette],
        };
        project
            .save_palette_with_checksum(
                0,
                &initial,
                profile.palette,
                0x7fdc,
                &lm_project::PaletteSaveOptions {
                    allocation: lm_rats::AllocationPolicy {
                        search: 0x600000..0x680000,
                        bank_size: Some(0x8000),
                        fill_bytes: vec![0, 0xff],
                        protected: Vec::new(),
                    },
                    previous_block: None,
                    reuse_identical: true,
                    erase_fill: 0xff,
                },
            )
            .unwrap();
        let mut app = AppState::default();
        app.load_rom(project.save_snapshot()).unwrap();
        app.dispatch(Command::ShowPalette(0)).unwrap();
        let snapshot = app.controller_snapshot().unwrap();
        let ownership = PaletteOwnership::editable(profile.palette.colors_per_palette);
        let mut controller =
            PaletteController::decode(&snapshot, profile.palette, ownership).unwrap();
        let replacement = Bgr555(controller.palette().colors[1].0 ^ 0x001f);
        controller
            .apply_edits(&[PaletteControllerEdit::ApplyChanges(vec![PaletteChange {
                index: 1,
                color: replacement,
            }])])
            .unwrap();
        let image = lm_rom::RomImage::from_bytes(snapshot.rom_bytes.clone()).unwrap();
        let editor = RomPaletteEditor {
            workspace: Some(Workspace {
                controller,
                profile: profile.clone(),
                slot: 0,
                image,
                internal_header: snapshot.identity.internal_header_offset,
            }),
            search_start: "600000".into(),
            search_end: "680000".into(),
            ..RomPaletteEditor::default()
        };

        assert!(editor.staged_recovery_generation(&app).is_some());
        let recovery = editor.staged_recovery_snapshot(&app).unwrap().unwrap();
        assert_eq!(app.capabilities().project, lm_app::ProjectStatus::OpenClean);
        assert_eq!(app.project().unwrap().history.undo_len(), 0);

        let mut reopened = AppState::default();
        reopened.load_recovery(recovery).unwrap();
        let palette = reopened
            .project()
            .unwrap()
            .load_palette(0, profile.palette)
            .unwrap();
        assert_eq!(palette.colors[1], replacement);
    }
}
