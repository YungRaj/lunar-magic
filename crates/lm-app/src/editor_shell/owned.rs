//! Ownership-backed editor script execution and atomic reclamation commits.

use super::read_bounded_utf8;
use crate::{
    exanimation_edit_script, graphics_edit_script, level_edit_script, map16_edit_script,
    overworld_edit_script, palette_edit_script, shell_command,
};
use lm_app::{
    AppState, EditorMode, Map16ControllerEdit, NativeLevelEdit, RevisionProfileControllers,
    VanillaEntranceController, VanillaEntranceEdit,
};
use lm_project::{
    CompleteOverworldSaveOptions, ExAnimationSaveOptions, GraphicsSaveOptions, LevelSaveOptions,
    Map16SetSaveOptions, PaletteSaveOptions, Project, RatsOwnershipManifest,
    RatsOwnershipManifestFile, RomMutation,
};
use lm_rom::RomImage;
use std::ops::Range;
use std::path::Path;

pub(crate) fn execute_owned_editor_script(
    app: &mut AppState,
    editor: shell_command::ScriptEditor,
    path: &Path,
    ownership_manifest: &Path,
    search: Range<usize>,
) -> Result<(), Box<dyn std::error::Error>> {
    let ownership = RatsOwnershipManifestFile::decode(&crate::read_bounded_bytes(
        ownership_manifest,
        RatsOwnershipManifestFile::MAX_FILE_LEN,
        "RATS ownership manifest",
    )?)?
    .0;
    match editor {
        shell_command::ScriptEditor::NativeAssets => {
            let loaded = crate::native_assets_edit_loader::load(path)?;
            commit_native_assets(
                app,
                &loaded.edits,
                &loaded.map16_edits,
                &loaded.entrance_edits,
                loaded.palette_ownership,
                search,
                &ownership,
            )?;
        }
        shell_command::ScriptEditor::ExAnimation => {
            let text = read_bounded_utf8(
                path,
                exanimation_edit_script::MAX_SCRIPT_LEN,
                "ExAnimation edit",
            )?;
            commit_exanimation(
                app,
                &exanimation_edit_script::parse(&text)?,
                search,
                &ownership,
            )?;
        }
        shell_command::ScriptEditor::Graphics => {
            let text =
                read_bounded_utf8(path, graphics_edit_script::MAX_SCRIPT_LEN, "graphics edit")?;
            commit_graphics(
                app,
                &graphics_edit_script::parse(&text)?,
                search,
                &ownership,
            )?;
        }
        shell_command::ScriptEditor::Level => {
            let text = read_bounded_utf8(path, level_edit_script::MAX_SCRIPT_LEN, "level-edit")?;
            commit_level(app, &level_edit_script::parse(&text)?, search, &ownership)?;
        }
        shell_command::ScriptEditor::Map16 => {
            let text = read_bounded_utf8(path, map16_edit_script::MAX_SCRIPT_LEN, "Map16 edit")?;
            commit_map16(app, &map16_edit_script::parse(&text)?, search, &ownership)?;
        }
        shell_command::ScriptEditor::Overworld => {
            let text = read_bounded_utf8(
                path,
                overworld_edit_script::MAX_SCRIPT_LEN,
                "overworld edit",
            )?;
            commit_overworld(
                app,
                &overworld_edit_script::parse(&text)?,
                search,
                &ownership,
            )?;
        }
        shell_command::ScriptEditor::Palette => {
            let text =
                read_bounded_utf8(path, palette_edit_script::MAX_SCRIPT_LEN, "palette edit")?;
            commit_palette(app, &palette_edit_script::parse(&text)?, search, &ownership)?;
        }
    }
    println!("{}", app.status);
    Ok(())
}

fn commit_native_assets(
    app: &mut AppState,
    edits: &[lm_app::NativeLevelAssetsControllerEdit],
    map16_edits: &[Map16ControllerEdit],
    entrance_edits: &[VanillaEntranceEdit],
    palette_ownership: Option<lm_graphics::PaletteOwnership>,
    search: Range<usize>,
    manifest: &RatsOwnershipManifest,
) -> Result<(), Box<dyn std::error::Error>> {
    if edits.is_empty() && map16_edits.is_empty() && entrance_edits.is_empty() {
        return Err("native-assets edit specification contains no domains".into());
    }
    let profiled = app.profiled_controller_snapshot()?;
    let original = RomImage::from_bytes(profiled.snapshot.rom_bytes.clone())?;
    let original_logical = original.logical_bytes().to_vec();
    let mapper = profiled.snapshot.identity.mapper;
    let mut staged = Project::new(original);

    if !edits.is_empty() {
        let (_, options) = profiled.profile.native_level_assets_save_plan_for_rom(
            search.clone(),
            &staged.rom,
            profiled.snapshot.identity.internal_header_offset,
        )?;
        let ownership = palette_ownership.unwrap_or_else(|| {
            lm_graphics::PaletteOwnership::editable(profiled.profile.palette.colors_per_palette)
        });
        let mut controller = profiled
            .profile
            .decode_native_level_assets(&profiled.snapshot, ownership)?;
        controller.apply_edits(edits)?;
        let prepared = controller.prepare_commit_with_reclamation(
            "Apply owned native aggregate level-assets edit",
            &options,
            manifest,
        )?;
        if map16_edits.is_empty() && entrance_edits.is_empty() {
            app.dispatch(prepared.into_command())?;
            return Ok(());
        }
        staged.apply_mutation("Stage owned aggregate level assets", &prepared.mutation)?;
    }

    if !map16_edits.is_empty() {
        let mut map16_snapshot = profiled.snapshot.clone();
        map16_snapshot.mode = EditorMode::Map16;
        map16_snapshot.rom_bytes = staged.save_snapshot();
        let staged_image = RomImage::from_bytes(map16_snapshot.rom_bytes.clone())?;
        let policy = profiled.profile.allocation_policy_for_rom(
            search,
            &staged_image,
            map16_snapshot.identity.internal_header_offset,
        )?;
        let mut map16 = profiled.profile.decode_map16(&map16_snapshot)?;
        map16.apply_edits(map16_edits)?;
        let map16_options = Map16SetSaveOptions {
            graphics_allocation: policy.clone(),
            acts_like_allocation: policy,
            previous_graphics: Vec::new(),
            previous_acts_like: Vec::new(),
            reuse_identical: true,
            erase_fill: 0xff,
        };
        let map16_prepared = map16.prepare_commit_with_reclamation(
            "Stage owned aggregate Map16 definitions",
            &map16_options,
            manifest,
        )?;
        staged.apply_mutation(
            "Stage owned aggregate Map16 definitions",
            &map16_prepared.mutation,
        )?;
    }

    if !entrance_edits.is_empty() {
        let mut entrance_snapshot = profiled.snapshot.clone();
        entrance_snapshot.rom_bytes = staged.save_snapshot();
        let mut layout = lm_profile::smw_us_v1_vanilla_entrance_layout();
        layout.mapper = mapper;
        let mut entrances = if entrance_edits
            .iter()
            .any(|edit| matches!(edit, VanillaEntranceEdit::SetMidway(_)))
        {
            VanillaEntranceController::decode_with_midway(
                &entrance_snapshot,
                layout,
                lm_profile::smw_us_v1_separate_midway_locator(),
            )?
        } else {
            VanillaEntranceController::decode(&entrance_snapshot, layout)?
        };
        entrances.apply_edits(entrance_edits)?;
        let entrance_prepared = entrances.prepare_commit("Stage owned aggregate entrances")?;
        staged.apply_mutation(
            "Stage owned aggregate entrances",
            &entrance_prepared.mutation,
        )?;
    }

    let combined = RomMutation::between(mapper, &original_logical, staged.rom.logical_bytes())?;
    app.dispatch(
        lm_app::PreparedRomCommit {
            expected_revision: profiled.snapshot.revision,
            description: "Apply owned native aggregate level-assets, Map16, and entrance edit"
                .into(),
            mutation: combined,
        }
        .into_command(),
    )?;
    Ok(())
}

fn commit_level(
    app: &mut AppState,
    edits: &[NativeLevelEdit],
    search: Range<usize>,
    manifest: &RatsOwnershipManifest,
) -> Result<(), Box<dyn std::error::Error>> {
    let profiled = app.profiled_controller_snapshot()?;
    let image = RomImage::from_bytes(profiled.snapshot.rom_bytes.clone())?;
    let policy = profiled.profile.allocation_policy_for_rom(
        search,
        &image,
        profiled.snapshot.identity.internal_header_offset,
    )?;
    let mut controller = profiled.profile.decode_level(&profiled.snapshot)?;
    controller.apply_edits(edits)?;
    let options = LevelSaveOptions {
        layer1_allocation: policy.clone(),
        sprite_allocation: policy,
        previous_layer1: None,
        previous_sprites: None,
        reuse_identical: true,
        erase_fill: 0xff,
    };
    let prepared = controller.prepare_commit_with_reclamation(
        "Apply owned native level-edit script",
        &options,
        manifest,
    )?;
    app.dispatch(prepared.into_command())?;
    Ok(())
}

fn commit_map16(
    app: &mut AppState,
    edits: &[Map16ControllerEdit],
    search: Range<usize>,
    manifest: &RatsOwnershipManifest,
) -> Result<(), Box<dyn std::error::Error>> {
    let profiled = app.profiled_controller_snapshot()?;
    let image = RomImage::from_bytes(profiled.snapshot.rom_bytes.clone())?;
    let policy = profiled.profile.allocation_policy_for_rom(
        search,
        &image,
        profiled.snapshot.identity.internal_header_offset,
    )?;
    let mut controller = profiled.profile.decode_map16(&profiled.snapshot)?;
    controller.apply_edits(edits)?;
    let options = Map16SetSaveOptions {
        graphics_allocation: policy.clone(),
        acts_like_allocation: policy,
        previous_graphics: Vec::new(),
        previous_acts_like: Vec::new(),
        reuse_identical: true,
        erase_fill: 0xff,
    };
    let prepared = controller.prepare_commit_with_reclamation(
        "Apply owned native Map16 edit script",
        &options,
        manifest,
    )?;
    app.dispatch(prepared.into_command())?;
    Ok(())
}

fn commit_palette(
    app: &mut AppState,
    script: &palette_edit_script::PaletteEditScript,
    search: Range<usize>,
    manifest: &RatsOwnershipManifest,
) -> Result<(), Box<dyn std::error::Error>> {
    let profiled = app.profiled_controller_snapshot()?;
    let image = RomImage::from_bytes(profiled.snapshot.rom_bytes.clone())?;
    let policy = profiled.profile.allocation_policy_for_rom(
        search,
        &image,
        profiled.snapshot.identity.internal_header_offset,
    )?;
    let mut controller = profiled
        .profile
        .decode_palette(&profiled.snapshot, script.ownership.clone())?;
    controller.apply_edits(&script.edits)?;
    let prepared = controller.prepare_commit_with_reclamation(
        "Apply owned native palette edit script",
        &PaletteSaveOptions {
            allocation: policy,
            previous_block: None,
            reuse_identical: true,
            erase_fill: 0xff,
        },
        manifest,
    )?;
    app.dispatch(prepared.into_command())?;
    Ok(())
}

fn commit_graphics(
    app: &mut AppState,
    script: &graphics_edit_script::GraphicsEditScript,
    search: Range<usize>,
    manifest: &RatsOwnershipManifest,
) -> Result<(), Box<dyn std::error::Error>> {
    let profiled = app.profiled_controller_snapshot()?;
    let image = RomImage::from_bytes(profiled.snapshot.rom_bytes.clone())?;
    let policy = profiled.profile.allocation_policy_for_rom(
        search,
        &image,
        profiled.snapshot.identity.internal_header_offset,
    )?;
    let mut controller = profiled
        .profile
        .decode_graphics(&profiled.snapshot, script.ownership.clone())?;
    controller.apply_edits(&script.edits)?;
    let prepared = controller.prepare_commit_with_reclamation(
        "Apply owned native graphics edit script",
        &GraphicsSaveOptions {
            allocation: policy,
            previous_block: None,
            reuse_identical: true,
            erase_fill: 0xff,
        },
        manifest,
    )?;
    app.dispatch(prepared.into_command())?;
    Ok(())
}

fn commit_exanimation(
    app: &mut AppState,
    edits: &[lm_app::ExAnimationControllerEdit],
    search: Range<usize>,
    manifest: &RatsOwnershipManifest,
) -> Result<(), Box<dyn std::error::Error>> {
    let profiled = app.profiled_controller_snapshot()?;
    let image = RomImage::from_bytes(profiled.snapshot.rom_bytes.clone())?;
    let policy = profiled.profile.allocation_policy_for_rom(
        search,
        &image,
        profiled.snapshot.identity.internal_header_offset,
    )?;
    let mut controller = profiled.profile.decode_exanimation(&profiled.snapshot)?;
    controller.apply_edits(edits)?;
    let prepared = controller.prepare_commit_with_reclamation(
        "Apply owned native ExAnimation edit script",
        &ExAnimationSaveOptions {
            allocation: policy,
            previous_block: None,
            reuse_identical: true,
            erase_fill: 0xff,
        },
        manifest,
    )?;
    app.dispatch(prepared.into_command())?;
    Ok(())
}

fn commit_overworld(
    app: &mut AppState,
    script: &overworld_edit_script::OverworldEditScript,
    search: Range<usize>,
    manifest: &RatsOwnershipManifest,
) -> Result<(), Box<dyn std::error::Error>> {
    let profiled = app.profiled_controller_snapshot()?;
    let image = RomImage::from_bytes(profiled.snapshot.rom_bytes.clone())?;
    let policy = profiled.profile.allocation_policy_for_rom(
        search,
        &image,
        profiled.snapshot.identity.internal_header_offset,
    )?;
    let mut controller = profiled.profile.decode_overworld(
        &profiled.snapshot,
        script.slot,
        script.palette_ownership.clone(),
    )?;
    controller.apply_edits(&script.edits)?;
    let options = CompleteOverworldSaveOptions::uniform_allocation(policy);
    let prepared = controller.prepare_commit_with_reclamation(
        "Apply owned complete overworld edit script",
        &options,
        manifest,
    )?;
    app.dispatch(prepared.into_command())?;
    Ok(())
}
