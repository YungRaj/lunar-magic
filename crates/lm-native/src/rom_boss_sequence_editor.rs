mod form;
mod preview;
mod workspace;

use eframe::egui;
use form::BossTileForm;
use lm_app::{AppState, Command, ExtendedUiTextKey, LocalizationCatalog};
use workspace::BossSequenceWorkspace;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PendingClose {
    Editor,
    Application,
}

#[derive(Default)]
pub(crate) struct RomBossSequenceEditor {
    workspace: Option<BossSequenceWorkspace>,
    form: BossTileForm,
    preview: preview::BossPreviewState,
    error: Option<String>,
    pending_close: Option<PendingClose>,
}

impl RomBossSequenceEditor {
    pub(crate) fn staged_recovery_table<'a>(
        &'a self,
        app: &AppState,
    ) -> Result<Option<&'a lm_overworld::BossSequenceMessageTable>, String> {
        self.workspace
            .as_ref()
            .ok_or_else(|| "boss-sequence workspace is closed".to_owned())?
            .staged_recovery_table(app)
    }

    pub(crate) fn staged_recovery_generation(&self, app: &AppState) -> Option<u64> {
        self.workspace.as_ref()?.staged_recovery_generation(app)
    }

    pub(crate) fn staged_recovery_snapshot(
        &self,
        app: &AppState,
    ) -> Result<Option<lm_app::RecoverySnapshot>, String> {
        self.workspace
            .as_ref()
            .ok_or_else(|| "boss-sequence workspace is closed".to_owned())?
            .staged_recovery_snapshot(app)
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_set_boss_text(&mut self, message: usize, text: &str) {
        if let Some(workspace) = self.workspace.as_mut()
            && preview::encode_boss_message_text(workspace, message, text).is_ok()
        {
            self.preview.sync(workspace, message);
            let _ = self.form.load(workspace);
        }
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_prepare_commit(
        &self,
        project_revision: u64,
    ) -> Result<Option<Command>, String> {
        self.prepare_commit(project_revision)
    }

    #[cfg(feature = "visual-smoke")]
    pub(crate) fn demo_close(&mut self) {
        self.clear();
    }

    pub(crate) fn is_open(&self) -> bool {
        self.workspace.is_some()
    }

    pub(crate) fn open(&mut self, app: &AppState) {
        if self.is_open() {
            return;
        }
        match BossSequenceWorkspace::load(app) {
            Ok(workspace) => {
                self.form = BossTileForm::default();
                self.form.load(&workspace).ok();
                self.preview.sync(&workspace, 0);
                self.workspace = Some(workspace);
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }

    pub(crate) fn request_close(&mut self, application: bool) -> bool {
        let Some(workspace) = &self.workspace else {
            return true;
        };
        if !workspace.is_dirty() {
            self.clear();
            return true;
        }
        self.pending_close = Some(if application {
            PendingClose::Application
        } else {
            PendingClose::Editor
        });
        false
    }

    pub(crate) fn show(
        &mut self,
        context: &egui::Context,
        project_revision: u64,
        catalog: Option<&LocalizationCatalog>,
    ) -> (bool, Option<Command>) {
        let mut command = None;
        if self.workspace.is_some() {
            egui::Window::new(text(catalog, ExtendedUiTextKey::BossMessageTitle))
                .default_size([540.0, 520.0])
                .vscroll(true)
                .show(context, |ui| {
                    command = self.contents(ui, project_revision, catalog)
                });
        }
        let approved = self.close_confirmation(context, catalog);
        self.show_error(context, catalog);
        (approved, command)
    }

    fn contents(
        &mut self,
        ui: &mut egui::Ui,
        project_revision: u64,
        catalog: Option<&LocalizationCatalog>,
    ) -> Option<Command> {
        let workspace = self.workspace.as_ref()?;
        let stale = workspace.is_stale(project_revision);
        let dirty = workspace.is_dirty();
        ui.label(text(catalog, ExtendedUiTextKey::BossMessageDescription));
        if stale {
            ui.colored_label(
                egui::Color32::YELLOW,
                text(catalog, ExtendedUiTextKey::BossMessageStaleNotice),
            );
        }
        egui::Grid::new("rom-boss-sequence-form")
            .striped(true)
            .show(ui, |ui| {
                ui.label(text(catalog, ExtendedUiTextKey::BossMessageIndex));
                if ui.text_edit_singleline(&mut self.form.message).changed() {
                    self.form.selection_changed();
                }
                ui.end_row();
                ui.label(text(catalog, ExtendedUiTextKey::MessageEditorRow));
                if ui.text_edit_singleline(&mut self.form.row).changed() {
                    self.form.selection_changed();
                }
                ui.end_row();
                ui.label(text(catalog, ExtendedUiTextKey::BossMessageColumn));
                if ui.text_edit_singleline(&mut self.form.column).changed() {
                    self.form.selection_changed();
                }
                ui.end_row();
                ui.label(text(catalog, ExtendedUiTextKey::BossMessageTileValue));
                ui.text_edit_singleline(&mut self.form.value);
                ui.end_row();
            });
        let mut command = None;
        ui.horizontal(|ui| {
            if ui
                .button(text(catalog, ExtendedUiTextKey::MessageEditorLoadTile))
                .clicked()
                && let Err(error) = self.load_selected()
            {
                self.error = Some(error);
            }
            if ui
                .add_enabled(
                    !stale,
                    egui::Button::new(text(catalog, ExtendedUiTextKey::MessageEditorApplyTile)),
                )
                .clicked()
                && let Err(error) = self.apply_selected()
            {
                self.error = Some(error);
            }
            if ui
                .add_enabled(
                    dirty && !stale,
                    egui::Button::new(text(catalog, ExtendedUiTextKey::MessageEditorCommit)),
                )
                .clicked()
            {
                match self.prepare_commit(project_revision) {
                    Ok(prepared) => command = prepared,
                    Err(error) => self.error = Some(error),
                }
            }
            ui.label(text(
                catalog,
                if dirty {
                    ExtendedUiTextKey::MessageEditorStaged
                } else {
                    ExtendedUiTextKey::MessageEditorUnchanged
                },
            ));
        });
        if let Some(workspace_mut) = self.workspace.as_mut()
            && let Err(error) = preview::show_boss_message_preview(
                ui,
                workspace_mut,
                &mut self.form,
                &mut self.preview,
                stale,
            )
        {
            self.error = Some(error);
        }
        command
    }

    fn load_selected(&mut self) -> Result<(), String> {
        self.form.load(
            self.workspace
                .as_ref()
                .ok_or_else(|| "boss-sequence workspace is closed".to_owned())?,
        )
    }

    fn apply_selected(&mut self) -> Result<(), String> {
        let workspace = self
            .workspace
            .as_mut()
            .ok_or_else(|| "boss-sequence workspace is closed".to_owned())?;
        self.form.apply(workspace)?;
        let message = usize::from_str_radix(self.form.message.trim(), 16)
            .unwrap_or(0)
            .min(6);
        self.preview.sync(workspace, message);
        Ok(())
    }

    fn prepare_commit(&self, project_revision: u64) -> Result<Option<Command>, String> {
        self.workspace
            .as_ref()
            .ok_or_else(|| "boss-sequence workspace is closed".to_owned())?
            .prepare_commit(project_revision)
    }

    fn close_confirmation(
        &mut self,
        context: &egui::Context,
        catalog: Option<&LocalizationCatalog>,
    ) -> bool {
        let Some(pending) = self.pending_close else {
            return false;
        };
        let mut approved = false;
        egui::Window::new(text(catalog, ExtendedUiTextKey::BossMessageDiscardTitle))
            .collapsible(false)
            .resizable(false)
            .show(context, |ui| {
                ui.label(text(catalog, ExtendedUiTextKey::BossMessageUnsavedNotice));
                ui.horizontal(|ui| {
                    if ui
                        .button(text(catalog, ExtendedUiTextKey::MessageEditorCancel))
                        .clicked()
                    {
                        self.pending_close = None;
                    }
                    if ui
                        .button(text(catalog, ExtendedUiTextKey::MessageEditorDiscard))
                        .clicked()
                    {
                        self.clear();
                        approved = pending == PendingClose::Application;
                    }
                });
            });
        approved
    }

    fn show_error(&mut self, context: &egui::Context, catalog: Option<&LocalizationCatalog>) {
        if let Some(error) = self.error.clone() {
            egui::Window::new(text(catalog, ExtendedUiTextKey::BossMessageErrorTitle)).show(
                context,
                |ui| {
                    ui.label(error);
                    if ui
                        .button(text(catalog, ExtendedUiTextKey::MessageEditorOk))
                        .clicked()
                    {
                        self.error = None;
                    }
                },
            );
        }
    }

    fn clear(&mut self) {
        self.workspace = None;
        self.form.clear_selection();
        self.preview.clear();
        self.pending_close = None;
    }

    pub(crate) fn commit_succeeded(&mut self) {
        self.clear();
    }
}

fn text(catalog: Option<&LocalizationCatalog>, key: ExtendedUiTextKey) -> String {
    crate::frontend_ui::extended_localized_text(catalog, key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lm_profile::smw_us_v1_boss_sequence_locator;
    use std::path::PathBuf;

    fn pristine_app() -> AppState {
        let mut app = AppState::default();
        app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
            .unwrap();
        app
    }

    #[test]
    fn complete_boss_message_form_uses_every_typed_key() {
        let source = include_str!("rom_boss_sequence_editor.rs");
        for key in ExtendedUiTextKey::ALL.into_iter().filter(|key| {
            let name = format!("{key:?}");
            name.starts_with("BossMessage") || name.starts_with("MessageEditor")
        }) {
            assert!(source.contains(&format!("ExtendedUiTextKey::{key:?}")));
        }
        for bypass in [
            "Window::new(\"ROM Boss-Sequence Messages\")",
            "ui.button(\"Load tile\")",
            "Button::new(\"Commit messages to ROM\")",
            "Window::new(\"Discard boss-message changes?\")",
        ] {
            assert!(!source.contains(bypass));
        }
    }

    #[test]
    fn staged_pristine_boss_sequence_is_recovered_as_complete_table() {
        let app = pristine_app();
        let mut editor = RomBossSequenceEditor::default();
        editor.open(&app);
        editor
            .workspace
            .as_mut()
            .unwrap()
            .set_tile((6, 7, 23), 0xa5)
            .unwrap();

        assert!(editor.staged_recovery_generation(&app).is_some());
        let recovery = editor.staged_recovery_snapshot(&app).unwrap().unwrap();
        assert_eq!(app.capabilities().project, lm_app::ProjectStatus::OpenClean);
        assert_eq!(app.project().unwrap().history.undo_len(), 0);

        let mut reopened = AppState::default();
        reopened.load_recovery(recovery).unwrap();
        let table = reopened
            .project()
            .unwrap()
            .load_boss_sequence_messages_detected(smw_us_v1_boss_sequence_locator())
            .unwrap()
            .table;
        assert_eq!(table.messages[6].0[191], 0xa5);
    }

    #[test]
    fn staged_installed_boss_sequence_update_is_recovered_exactly() {
        let mut installer = pristine_app();
        let mut table = installer
            .project()
            .unwrap()
            .load_boss_sequence_messages_detected(smw_us_v1_boss_sequence_locator())
            .unwrap()
            .table;
        table.messages[0].0[0] = 0x11;
        installer
            .dispatch(Command::ReplaceNativeOverworldBossSequence {
                rev: 0,
                table: Box::new(table),
            })
            .unwrap();
        let installed = installer.project().unwrap().save_snapshot();
        let mut app = AppState::default();
        app.load_rom(installed).unwrap();
        let mut editor = RomBossSequenceEditor::default();
        editor.open(&app);
        editor
            .workspace
            .as_mut()
            .unwrap()
            .set_tile((1, 0, 0), 0x22)
            .unwrap();

        let recovery = editor.staged_recovery_snapshot(&app).unwrap().unwrap();
        assert_eq!(app.capabilities().project, lm_app::ProjectStatus::OpenClean);
        let mut reopened = AppState::default();
        reopened.load_recovery(recovery).unwrap();
        let table = reopened
            .project()
            .unwrap()
            .load_boss_sequence_messages_detected(smw_us_v1_boss_sequence_locator())
            .unwrap()
            .table;
        assert_eq!(table.messages[0].0[0], 0x11);
        assert_eq!(table.messages[1].0[0], 0x22);
    }

    #[test]
    fn pristine_rom_commit_reopens_exact_staged_tile_and_closes_editor() {
        let _root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let original = crate::test_support::pristine_smw_us_rom_bytes();
        let mut app = AppState::default();
        app.load_rom(original).unwrap();
        let mut editor = RomBossSequenceEditor::default();
        editor.open(&app);
        editor.form.value = "A5".into();
        editor.apply_selected().unwrap();
        let command = editor
            .prepare_commit(app.project_revision())
            .unwrap()
            .unwrap();
        app.dispatch(command).unwrap();
        editor.commit_succeeded();
        assert!(!editor.is_open());
        let reopened = app
            .project()
            .unwrap()
            .load_boss_sequence_messages_detected(smw_us_v1_boss_sequence_locator())
            .unwrap();
        assert_eq!(reopened.table.messages[0].0[0], 0xa5);
    }
}
