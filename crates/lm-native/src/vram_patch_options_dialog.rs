use eframe::egui;
use lm_app::{AppState, Command, ControllerSnapshot, ExtendedUiTextKey, LocalizationCatalog};
use lm_profile::{
    SmwUsV1Map16RuntimeGeneration, SmwUsV1VramPatchKind, SmwUsV1VramPatchState,
    detect_smw_us_v1_vram_patch_for_mapper, probe_smw_us_v1_map16_runtime_generation,
    smw_us_v1_builtin_map16_runtime_installation_plan, smw_us_v1_vram_patch_installation_plan,
};
use lm_project::{Project, RatsOwnershipManifest, RomMutation};
use lm_rom::RomImage;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum VramPatchSelection {
    None,
    Normal,
    Hd16x9,
    Hd21x9,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct VramPatchDialogModel {
    selected: VramPatchSelection,
    none_enabled: bool,
    normal_enabled: bool,
    hd_enabled: bool,
    recognized: bool,
}

#[derive(Default)]
pub(crate) struct VramPatchOptionsDialog {
    open: bool,
    model: Option<VramPatchDialogModel>,
    pending: Option<VramPatchSelection>,
    error: Option<String>,
}

impl VramPatchOptionsDialog {
    pub(crate) fn open(&mut self, app: &AppState, pending: Option<VramPatchSelection>) {
        match detect(app) {
            Ok(state) => {
                let mut model = dialog_model(&state);
                if let Some(selection) = pending
                    && selection_enabled(&model, selection)
                {
                    model.selected = selection;
                }
                self.model = Some(model);
                self.error = None;
                self.open = true;
            }
            Err(error) => self.error = Some(error),
        }
    }

    pub(crate) fn show(&mut self, context: &egui::Context, catalog: Option<&LocalizationCatalog>) {
        if self.open {
            egui::Window::new(text(catalog, ExtendedUiTextKey::VramPatchTitle))
                .collapsible(false)
                .resizable(false)
                .show(context, |ui| {
                    ui.label(text(catalog, ExtendedUiTextKey::VramPatchDescription));
                    ui.label(text(catalog, ExtendedUiTextKey::VramPatchDeferredNotice));
                    ui.separator();
                    if let Some(model) = &mut self.model {
                        ui.group(|ui| {
                            ui.label(text(catalog, ExtendedUiTextKey::VramPatchType));
                            ui.add_enabled_ui(model.none_enabled, |ui| {
                                ui.radio_value(
                                    &mut model.selected,
                                    VramPatchSelection::None,
                                    text(catalog, ExtendedUiTextKey::VramPatchNone),
                                )
                                .on_hover_text(text(catalog, ExtendedUiTextKey::VramPatchNoneHelp));
                            });
                            ui.add_enabled_ui(model.normal_enabled, |ui| {
                                ui.radio_value(
                                    &mut model.selected,
                                    VramPatchSelection::Normal,
                                    text(catalog, ExtendedUiTextKey::VramPatchNormal),
                                )
                                .on_hover_text(text(
                                    catalog,
                                    ExtendedUiTextKey::VramPatchNormalHelp,
                                ));
                            });
                            ui.add_enabled_ui(model.hd_enabled, |ui| {
                                ui.radio_value(
                                    &mut model.selected,
                                    VramPatchSelection::Hd16x9,
                                    text(catalog, ExtendedUiTextKey::VramPatchHd16x9),
                                );
                                ui.radio_value(
                                    &mut model.selected,
                                    VramPatchSelection::Hd21x9,
                                    text(catalog, ExtendedUiTextKey::VramPatchHd21x9),
                                );
                            });
                        });
                        if !model.recognized {
                            ui.colored_label(
                                egui::Color32::YELLOW,
                                text(catalog, ExtendedUiTextKey::VramPatchUnknownNotice),
                            );
                        }
                    }
                    ui.horizontal(|ui| {
                        if ui
                            .button(text(catalog, ExtendedUiTextKey::VramPatchCancel))
                            .clicked()
                        {
                            self.open = false;
                        }
                        let can_confirm = self.model.is_some_and(|model| model.recognized);
                        if ui
                            .add_enabled(
                                can_confirm,
                                egui::Button::new(text(catalog, ExtendedUiTextKey::VramPatchOk)),
                            )
                            .clicked()
                        {
                            self.pending = self.model.map(|model| model.selected);
                            self.open = false;
                        }
                    });
                });
        }
        if let Some(error) = self.error.clone() {
            egui::Window::new(text(catalog, ExtendedUiTextKey::VramPatchErrorTitle))
                .collapsible(false)
                .resizable(false)
                .show(context, |ui| {
                    ui.label(error);
                    if ui
                        .button(text(catalog, ExtendedUiTextKey::VramPatchOk))
                        .clicked()
                    {
                        self.error = None;
                    }
                });
        }
    }

    pub(crate) fn take_pending(&mut self) -> Option<VramPatchSelection> {
        self.pending.take()
    }
}

fn text(catalog: Option<&LocalizationCatalog>, key: ExtendedUiTextKey) -> String {
    crate::frontend_ui::extended_localized_text(catalog, key)
}

pub(crate) fn effective_selection(app: &AppState) -> Option<VramPatchSelection> {
    match detect(app).ok()? {
        // Absence is not a user choice. Installing this optional runtime as a side effect of an
        // ordinary object/sprite save made otherwise valid edited ROMs fail during the title
        // transition. The dialog may still default its explicit radio choice to Normal, but a
        // level commit remains patch-free until the user confirms that choice.
        SmwUsV1VramPatchState::Absent => None,
        SmwUsV1VramPatchState::Installed { .. } => None,
        SmwUsV1VramPatchState::Unknown { .. } => None,
    }
}

const fn selection_enabled(model: &VramPatchDialogModel, selection: VramPatchSelection) -> bool {
    match selection {
        VramPatchSelection::None => model.none_enabled,
        VramPatchSelection::Normal => model.normal_enabled,
        VramPatchSelection::Hd16x9 | VramPatchSelection::Hd21x9 => model.hd_enabled,
    }
}

fn detect(app: &AppState) -> Result<SmwUsV1VramPatchState, String> {
    let snapshot = app
        .controller_snapshot()
        .map_err(|error| error.to_string())?;
    let rom = RomImage::from_bytes(snapshot.rom_bytes).map_err(|error| error.to_string())?;
    detect_smw_us_v1_vram_patch_for_mapper(&rom, snapshot.identity.mapper)
        .map_err(|error| error.to_string())
}

fn dialog_model(state: &SmwUsV1VramPatchState) -> VramPatchDialogModel {
    match state {
        SmwUsV1VramPatchState::Absent => VramPatchDialogModel {
            selected: VramPatchSelection::Normal,
            none_enabled: true,
            normal_enabled: true,
            hd_enabled: true,
            recognized: true,
        },
        SmwUsV1VramPatchState::Installed { version, .. } => VramPatchDialogModel {
            selected: match version {
                2 => VramPatchSelection::Hd16x9,
                3 => VramPatchSelection::Hd21x9,
                _ => VramPatchSelection::Normal,
            },
            none_enabled: false,
            normal_enabled: true,
            hd_enabled: true,
            recognized: true,
        },
        SmwUsV1VramPatchState::Unknown { .. } => VramPatchDialogModel {
            selected: VramPatchSelection::Normal,
            none_enabled: false,
            normal_enabled: false,
            hd_enabled: false,
            recognized: false,
        },
    }
}

/// Composes the deferred choice with one prepared level save as a single revision-bound ROM
/// mutation. A failed runtime install leaves both the level edit and the active project unchanged.
pub(crate) fn prepare_level_save_command(
    snapshot: &ControllerSnapshot,
    selection: VramPatchSelection,
    command: Command,
) -> Result<Command, String> {
    let kind = match selection {
        VramPatchSelection::None => return Ok(command),
        VramPatchSelection::Normal => SmwUsV1VramPatchKind::Normal,
        VramPatchSelection::Hd16x9 => SmwUsV1VramPatchKind::Hd16x9,
        VramPatchSelection::Hd21x9 => SmwUsV1VramPatchKind::Hd21x9,
    };
    let mapper = snapshot.identity.mapper;
    let image =
        RomImage::from_bytes(snapshot.rom_bytes.clone()).map_err(|error| error.to_string())?;
    let (expected_revision, description, mutation) = match command {
        Command::CommitRomMutation {
            expected_revision,
            description,
            mutation,
        } => (expected_revision, description, mutation),
        Command::CommitRomWrites {
            expected_revision,
            description,
            writes,
        } => (
            expected_revision,
            description,
            RomMutation {
                mapper: snapshot.identity.mapper,
                expected_len: image.logical_len(),
                appended: Vec::new(),
                writes,
            },
        ),
        _ => return Err("VRAM patch selection can only be applied by a level ROM commit".into()),
    };
    if expected_revision != snapshot.revision {
        return Err(format!(
            "stale level save revision: expected {expected_revision}, snapshot is {}",
            snapshot.revision
        ));
    }

    let original = image.logical_bytes().to_vec();
    let mut staged = Project::new(image);
    staged
        .apply_mutation("stage level save with deferred VRAM option", &mutation)
        .map_err(|error| error.to_string())?;
    // Lunar Magic's Normal VRAM patch calls JSL $06F540 (PC $037540) and JSL $0EFD00 (PC $077D00),
    // both of which live inside Lunar Magic's Map16 fixed runtime. Ensure the Map16 prerequisite
    // is present before installing or replacing the Normal VRAM runtime so post-title level loads
    // never jump into uninitialized 0xFF bank tails.
    let ensure_map16_prerequisite = |staged: &mut Project| -> Result<(), String> {
        if mapper != lm_rom::Mapper::LoRom {
            return Ok(());
        }
        match probe_smw_us_v1_map16_runtime_generation(staged.rom.logical_bytes())
            .map_err(|error| error.to_string())?
        {
            SmwUsV1Map16RuntimeGeneration::Absent => {
                let map16_plan =
                    smw_us_v1_builtin_map16_runtime_installation_plan(staged.rom.logical_bytes())
                        .map_err(|error| error.to_string())?;
                staged
                    .install_relocatable_patch(&map16_plan)
                    .map_err(|error| error.to_string())?;
                Ok(())
            }
            SmwUsV1Map16RuntimeGeneration::StageOneLegacy
            | SmwUsV1Map16RuntimeGeneration::StageTwoLegacy
            | SmwUsV1Map16RuntimeGeneration::StageThreeLegacy
            | SmwUsV1Map16RuntimeGeneration::StageFourCurrent => Ok(()),
        }
    };

    match detect_smw_us_v1_vram_patch_for_mapper(&staged.rom, mapper)
        .map_err(|error| error.to_string())?
    {
        SmwUsV1VramPatchState::Absent => {
            ensure_map16_prerequisite(&mut staged)?;
            let plan =
                smw_us_v1_vram_patch_installation_plan(kind, mapper, staged.rom.logical_len())
                    .map_err(|error| error.to_string())?;
            staged
                .install_relocatable_patch(&plan)
                .map_err(|error| error.to_string())?;
        }
        SmwUsV1VramPatchState::Installed {
            version,
            requires_replacement: false,
            ..
        } if version == kind.version_byte() => {}
        SmwUsV1VramPatchState::Installed { owner, .. } => {
            ensure_map16_prerequisite(&mut staged)?;
            let mut plan =
                smw_us_v1_vram_patch_installation_plan(kind, mapper, staged.rom.logical_len())
                    .map_err(|error| error.to_string())?;
            for write in &mut plan.writes {
                write.expected = staged
                    .rom
                    .read(write.offset, write.replacement.len())
                    .map_err(|error| error.to_string())?
                    .to_vec();
            }
            staged
                .replace_relocatable_patch(
                    &plan,
                    &RatsOwnershipManifest {
                        owned: vec![owner],
                        retained: Vec::new(),
                    },
                    0xff,
                )
                .map_err(|error| error.to_string())?;
        }
        SmwUsV1VramPatchState::Unknown { .. } => {
            return Err(
                "the installed VRAM patch is not recognized; no level or patch bytes were changed"
                    .into(),
            );
        }
    }

    let combined = RomMutation::between(
        snapshot.identity.mapper,
        &original,
        staged.rom.logical_bytes(),
    )
    .map_err(|error| error.to_string())?;
    Ok(Command::CommitRomMutation {
        expected_revision,
        description: format!("{description} and apply {}", kind.label()),
        mutation: combined,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use lm_profile::detect_smw_us_v1_vram_patch;
    use lm_project::RomMutation;
    use lm_rats::{RatsBlock, make_header};
    use lm_rom::{Mapper, pc_to_snes};
    use std::{fs, path::PathBuf};

    #[test]
    fn complete_vram_patch_form_uses_every_typed_key() {
        let sources = [
            include_str!("vram_patch_options_dialog.rs"),
            include_str!("application/rom_windows.rs"),
        ]
        .concat();
        for key in ExtendedUiTextKey::ALL
            .into_iter()
            .filter(|key| format!("{key:?}").starts_with("VramPatch"))
        {
            assert!(sources.contains(&format!("ExtendedUiTextKey::{key:?}")));
        }
        for literal in [
            "Window::new(\"Change VRAM Patch Options\")",
            "ui.button(\"Cancel\")",
            "Window::new(\"VRAM patch options error\")",
        ] {
            assert!(!sources.contains(literal));
        }
    }

    fn vanilla_bytes() -> Vec<u8> {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let oracle = root.join("oracle-work/lm363/pristine-us/level-save-000/before.smc");
        if let Ok(bytes) = fs::read(&oracle) {
            return bytes;
        }
        let rom = root.join("Super Mario World (USA).sfc");
        if let Ok(bytes) = fs::read(&rom) {
            return bytes;
        }
        crate::test_support::pristine_smw_us_rom_bytes()
    }

    fn old_or_unknown_runtime_bytes(recognized: bool) -> Vec<u8> {
        let image = RomImage::from_bytes(vanilla_bytes()).unwrap();
        let mut bytes = image.logical_bytes().to_vec();
        bytes.resize(0x10_0000, 0xff);
        let payload = 0x08_1000;
        let mut body = vec![0xea; 0x40];
        if recognized {
            let trailer = body.len() - 4;
            body[trailer..].copy_from_slice(&[b'L', b'M', 0x14, 0x01]);
            bytes[payload - lm_rats::HEADER_LEN..payload]
                .copy_from_slice(&make_header(body.len()).unwrap());
            bytes[payload..payload + body.len()].copy_from_slice(&body);
        }
        let pointer = pc_to_snes(Mapper::LoRom, payload).unwrap().to_le_bytes();
        bytes[lm_profile::SMW_US_V1_VRAM_PATCH_PRIMARY_HOOK
            ..lm_profile::SMW_US_V1_VRAM_PATCH_PRIMARY_HOOK + 4]
            .copy_from_slice(&[0x5c, pointer[0], pointer[1], pointer[2]]);
        bytes[lm_profile::SMW_US_V1_VRAM_PATCH_SECONDARY_HOOK] = 0x5c;
        bytes[lm_profile::SMW_US_V1_LM_VRAM_VERSION_OFFSET] = 1;
        bytes
    }

    #[test]
    fn pristine_dialog_defaults_to_normal_and_enables_hd_variants() {
        assert_eq!(
            dialog_model(&SmwUsV1VramPatchState::Absent),
            VramPatchDialogModel {
                selected: VramPatchSelection::Normal,
                none_enabled: true,
                normal_enabled: true,
                hd_enabled: true,
                recognized: true,
            }
        );
    }

    #[test]
    fn pristine_rom_does_not_install_a_runtime_until_the_dialog_confirms_one() {
        let mut app = AppState::default();
        app.load_rom(vanilla_bytes()).unwrap();
        assert_eq!(effective_selection(&app), None);

        let mut dialog = VramPatchOptionsDialog::default();
        dialog.open(&app, Some(VramPatchSelection::None));
        assert_eq!(dialog.model.unwrap().selected, VramPatchSelection::None);
    }

    #[test]
    fn unknown_runtime_has_no_automatic_save_selection() {
        let mut app = AppState::default();
        app.load_rom(old_or_unknown_runtime_bytes(false)).unwrap();
        assert_eq!(effective_selection(&app), None);
    }

    #[test]
    fn installed_normal_disables_none_and_unknown_disables_every_choice() {
        let installed = dialog_model(&SmwUsV1VramPatchState::Installed {
            version: 1,
            generation: 0x0115,
            owner: RatsBlock {
                header_offset: 0x80000,
                payload: 0x80008..0x83398,
            },
            requires_replacement: false,
        });
        assert_eq!(installed.selected, VramPatchSelection::Normal);
        assert!(!installed.none_enabled);
        assert!(installed.normal_enabled);

        let unknown = dialog_model(&SmwUsV1VramPatchState::Unknown {
            version: 0x44,
            primary_hook: true,
            secondary_hook: true,
        });
        assert!(!unknown.recognized);
        assert!(!unknown.none_enabled);
        assert!(!unknown.normal_enabled);
        assert!(!unknown.hd_enabled);
    }

    #[test]
    fn deferred_normal_installs_map16_prerequisite_and_normal_vram_atomically() {
        let mut app = AppState::default();
        let baseline = vanilla_bytes();
        app.load_rom(baseline.clone()).unwrap();
        let snapshot = app.controller_snapshot().unwrap();
        let level_save = Command::CommitRomMutation {
            expected_revision: snapshot.revision,
            description: "Save unchanged level 105".into(),
            mutation: RomMutation::unchanged(
                snapshot.identity.mapper,
                RomImage::from_bytes(snapshot.rom_bytes.clone())
                    .unwrap()
                    .logical_len(),
            ),
        };
        let combined =
            prepare_level_save_command(&snapshot, VramPatchSelection::Normal, level_save).unwrap();
        app.dispatch(combined).unwrap();

        let reopened = RomImage::from_bytes(app.controller_snapshot().unwrap().rom_bytes).unwrap();
        assert!(matches!(
            detect_smw_us_v1_vram_patch(&reopened).unwrap(),
            SmwUsV1VramPatchState::Installed {
                version: 1,
                generation: 0x0115,
                requires_replacement: false,
                ..
            }
        ));
        // Verify both external JSL targets ($06:F540 and $0E:FD00) are populated with real code.
        assert_ne!(reopened.read(0x03_7540, 4).unwrap(), &[0xff; 4]);
        assert_ne!(reopened.read(0x07_7d00, 4).unwrap(), &[0xff; 4]);
        assert_eq!(
            probe_smw_us_v1_map16_runtime_generation(reopened.logical_bytes()).unwrap(),
            SmwUsV1Map16RuntimeGeneration::StageFourCurrent
        );

        app.dispatch(Command::Undo).unwrap();
        assert_eq!(app.controller_snapshot().unwrap().rom_bytes, baseline);
    }

    #[test]
    fn deferred_none_does_not_mutate_the_prepared_level_save() {
        let mut app = AppState::default();
        app.load_rom(vanilla_bytes()).unwrap();
        let snapshot = app.controller_snapshot().unwrap();
        let command = Command::CommitRomMutation {
            expected_revision: snapshot.revision,
            description: "Save level 105".into(),
            mutation: RomMutation::unchanged(snapshot.identity.mapper, 0x80_000),
        };
        assert_eq!(
            prepare_level_save_command(&snapshot, VramPatchSelection::None, command.clone())
                .unwrap(),
            command
        );
    }

    #[test]
    fn recognized_old_generation_is_replaced_atomically_and_undo_restores_it() {
        let old_bytes = old_or_unknown_runtime_bytes(true);
        let mut app = AppState::default();
        app.load_rom(old_bytes.clone()).unwrap();
        let snapshot = app.controller_snapshot().unwrap();
        let image = RomImage::from_bytes(snapshot.rom_bytes.clone()).unwrap();
        assert!(matches!(
            detect_smw_us_v1_vram_patch(&image).unwrap(),
            SmwUsV1VramPatchState::Installed {
                generation: 0x0114,
                requires_replacement: true,
                ..
            }
        ));
        let command = Command::CommitRomMutation {
            expected_revision: snapshot.revision,
            description: "Save level 105".into(),
            mutation: RomMutation::unchanged(snapshot.identity.mapper, image.logical_len()),
        };
        let combined =
            prepare_level_save_command(&snapshot, VramPatchSelection::Normal, command).unwrap();
        app.dispatch(combined).unwrap();
        let reopened = RomImage::from_bytes(app.controller_snapshot().unwrap().rom_bytes).unwrap();
        assert!(matches!(
            detect_smw_us_v1_vram_patch(&reopened).unwrap(),
            SmwUsV1VramPatchState::Installed {
                generation: 0x0115,
                requires_replacement: false,
                ..
            }
        ));
        app.dispatch(Command::Undo).unwrap();
        assert_eq!(app.controller_snapshot().unwrap().rom_bytes, old_bytes);
    }

    #[test]
    fn unknown_runtime_rejects_the_combined_save_without_mutating_the_project() {
        let unknown_bytes = old_or_unknown_runtime_bytes(false);
        let mut app = AppState::default();
        app.load_rom(unknown_bytes.clone()).unwrap();
        let snapshot = app.controller_snapshot().unwrap();
        let image = RomImage::from_bytes(snapshot.rom_bytes.clone()).unwrap();
        assert!(matches!(
            detect_smw_us_v1_vram_patch(&image).unwrap(),
            SmwUsV1VramPatchState::Unknown { .. }
        ));
        let command = Command::CommitRomMutation {
            expected_revision: snapshot.revision,
            description: "Save level 105".into(),
            mutation: RomMutation::unchanged(snapshot.identity.mapper, image.logical_len()),
        };
        assert!(
            prepare_level_save_command(&snapshot, VramPatchSelection::Normal, command).is_err()
        );
        assert_eq!(app.controller_snapshot().unwrap().rom_bytes, unknown_bytes);
    }

    #[test]
    fn deferred_hd16x9_installs_and_upgrades_cleanly_to_hd21x9_with_undo() {
        let mut app = AppState::default();
        let baseline = vanilla_bytes();
        app.load_rom(baseline.clone()).unwrap();

        let snap1 = app.controller_snapshot().unwrap();
        let save1 = Command::CommitRomMutation {
            expected_revision: snap1.revision,
            description: "Save level 105".into(),
            mutation: RomMutation::unchanged(
                snap1.identity.mapper,
                RomImage::from_bytes(snap1.rom_bytes.clone())
                    .unwrap()
                    .logical_len(),
            ),
        };
        let combined1 =
            prepare_level_save_command(&snap1, VramPatchSelection::Hd16x9, save1).unwrap();
        app.dispatch(combined1).unwrap();

        let after_16x9 =
            RomImage::from_bytes(app.controller_snapshot().unwrap().rom_bytes).unwrap();
        assert!(matches!(
            detect_smw_us_v1_vram_patch(&after_16x9).unwrap(),
            SmwUsV1VramPatchState::Installed {
                version: 2,
                generation: 0x0115,
                requires_replacement: false,
                ..
            }
        ));

        // Now switch from HD 16:9 to HD 21:9 atomically, reclaiming the old RATS owner.
        let snap2 = app.controller_snapshot().unwrap();
        let save2 = Command::CommitRomMutation {
            expected_revision: snap2.revision,
            description: "Switch to HD 21:9".into(),
            mutation: RomMutation::unchanged(snap2.identity.mapper, after_16x9.logical_len()),
        };
        let combined2 =
            prepare_level_save_command(&snap2, VramPatchSelection::Hd21x9, save2).unwrap();
        app.dispatch(combined2).unwrap();

        let after_21x9 =
            RomImage::from_bytes(app.controller_snapshot().unwrap().rom_bytes).unwrap();
        assert!(matches!(
            detect_smw_us_v1_vram_patch(&after_21x9).unwrap(),
            SmwUsV1VramPatchState::Installed {
                version: 3,
                generation: 0x0115,
                requires_replacement: false,
                ..
            }
        ));

        app.dispatch(Command::Undo).unwrap();
        app.dispatch(Command::Undo).unwrap();
        assert_eq!(app.controller_snapshot().unwrap().rom_bytes, baseline);
    }
}
