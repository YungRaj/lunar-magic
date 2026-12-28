use lm_app::{
    AppState, Command, GraphicsController, GraphicsControllerEdit, LevelController,
    NativeLevelEdit, OverworldControllerEdit, OverworldLayerId, RomExpansionCommand,
    SmwMainOverworldLayer2Controller,
};
use lm_graphics::{Bgr555, GraphicsTileChange, IndexedTile, SmwPaletteFile};
use lm_level::{
    NativeSpriteRecordFields, ObjectCoordinateNibbles, ObjectEdit, ObjectRecord, SpriteLengthTable,
    SpriteRecord, SpriteToken,
};
use lm_overworld::{OverworldLevelName, OverworldMessage};
use lm_profile::{
    CustomOverworldPaletteTable, SMW_US_V1_CHECKSUM_FIELD, SmwUsV1Map16RuntimeGeneration,
    SmwUsV1VramPatchState, compose_smw_us_v1_level_palette, detect_smw_us_v1_vram_patch,
    load_smw_us_v1_custom_overworld_palettes_for_mapper, load_smw_us_v1_overworld_messages,
    probe_smw_us_v1_map16_runtime_generation, save_smw_us_v1_custom_overworld_palettes_for_mapper,
    smw_us_v1_boss_sequence_locator, smw_us_v1_builtin_map16_runtime_installation_plan,
    smw_us_v1_normal_vram_patch_installation_plan, smw_us_v1_overworld_level_name_locator,
    smw_us_v1_overworld_level_name_runtime, smw_us_v1_shared_palette_layout,
    smw_us_v1_title_recording_locator, smw_us_v1_title_tilemap_locator,
    smw_us_v1_vanilla_graphics_layout, smw_us_v1_vanilla_level_layout,
};
use lm_project::{GraphicsSaveOptions, LevelSaveOptions};
use lm_rats::{AllocationPolicy, ProtectedRange};
use lm_rom::{Mapper, RomImage, compute_snes_checksum};
use lm_title::TitleScreenRecording;
use std::path::PathBuf;

fn locate_smw_rom() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("SMW_ROM_PATH") {
        let candidate = PathBuf::from(path);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let candidate = root.join("Super Mario World (USA).sfc");
    candidate.is_file().then_some(candidate)
}

#[test]
fn real_smw_end_to_end_edit_save_and_cold_reopen() {
    let Some(rom_path) = locate_smw_rom() else {
        eprintln!(
            "skipping real_smw_end_to_end_edit_save_and_cold_reopen: set SMW_ROM_PATH or place Super Mario World (USA).sfc at workspace root"
        );
        return;
    };

    let pristine_bytes = std::fs::read(&rom_path).expect("read pristine SMW ROM");
    let mut app = AppState::default();
    app.load_rom(pristine_bytes).expect("open SMW ROM");

    // 1. Expand 512 KiB -> 1 MiB cleanly.
    let snap0 = app.controller_snapshot().unwrap();
    app.dispatch(Command::ExpandRom(RomExpansionCommand {
        expected_revision: snap0.revision,
        mapper: snap0.identity.mapper,
        target_logical_len: 0x10_0000,
        fill: 0xff,
        checksum_field: snap0.identity.internal_header_offset + 0x1c,
    }))
    .expect("expand ROM to 1 MiB");

    // 2. Level $105: insert Cement platform (width 7), ? Block row (width 5), Green Koopa ($04) + Undo/Redo + Commit.
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let lvl_snap = app.controller_snapshot().unwrap();
    let mut level_ctrl = LevelController::decode(
        &lvl_snap,
        smw_us_v1_vanilla_level_layout(),
        &SpriteLengthTable::standard(),
    )
    .expect("decode Level $105");
    let before_objects = level_ctrl.level().layer1.objects.records.len();
    let before_sprites = level_ctrl.level().sprites.tokens.len();

    let platform = ObjectRecord::new(vec![0x04, 0xd8, 0x06]).unwrap(); // cmd 0x0D Cement, width 7
    let qblocks = ObjectRecord::new(vec![0x0f, 0xa9, 0x04]).unwrap(); // cmd 0x0A ? blocks, width 5
    level_ctrl
        .apply_edits(&[NativeLevelEdit::Objects(vec![
            ObjectEdit::InsertOrdinaryAtPosition {
                record: platform,
                screen: 0,
                coordinates: ObjectCoordinateNibbles {
                    first: 0x02,
                    second: 0x08,
                },
                perpendicular_high: true,
            },
            ObjectEdit::InsertOrdinaryAtPosition {
                record: qblocks,
                screen: 0,
                coordinates: ObjectCoordinateNibbles {
                    first: 0x0f,
                    second: 0x09,
                },
                perpendicular_high: false,
            },
        ])])
        .expect("insert objects");
    let after_insert_objects = level_ctrl.level().layer1.objects.records.len();
    assert_ne!(
        level_ctrl.level().layer1.objects.records,
        LevelController::decode(
            &lvl_snap,
            smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .unwrap()
        .level()
        .layer1
        .objects
        .records
    );
    assert!(level_ctrl.undo());
    assert_eq!(
        level_ctrl.level().layer1.objects.records.len(),
        before_objects
    );
    assert!(level_ctrl.redo());
    assert_eq!(
        level_ctrl.level().layer1.objects.records.len(),
        after_insert_objects
    );

    let lengths = SpriteLengthTable::standard();
    let mut koopa = SpriteRecord {
        encoded: vec![0, 0, 0x04],
    };
    koopa
        .set_native_fields(
            NativeSpriteRecordFields {
                sprite_number: 0x04,
                screen: 0,
                x: 0x0a,
                y_low: 0x11,
                extra_bits: 0,
            },
            &lengths,
        )
        .unwrap();
    let expected_koopa = koopa.clone();
    level_ctrl
        .apply_edits(&[NativeLevelEdit::ReplaceSprite {
            index: 0,
            token: SpriteToken::Record(koopa),
        }])
        .expect("replace sprite 0 with Green Koopa");

    let layer1_alloc = AllocationPolicy::lorom(0x08_0000..0x10_0000);
    let sprite_alloc = AllocationPolicy::lorom(0x03_8000..0x04_0000);
    let level_commit = level_ctrl
        .prepare_commit(
            "E2E edit Level $105",
            &LevelSaveOptions {
                layer1_allocation: layer1_alloc,
                sprite_allocation: sprite_alloc,
                previous_layer1: None,
                previous_sprites: None,
                reuse_identical: true,
                erase_fill: 0xff,
            },
        )
        .expect("prepare Level $105 commit");
    app.dispatch(level_commit.into_command())
        .expect("commit Level $105");

    // 3. GFX14 tile $20 pixel painting + Commit.
    app.dispatch(Command::ShowGraphics(0x14)).unwrap();
    let gfx_snap = app.controller_snapshot().unwrap();
    let mut gfx_ctrl =
        GraphicsController::decode_editable(&gfx_snap, smw_us_v1_vanilla_graphics_layout())
            .expect("decode GFX14");
    let mut custom_pixels = [4_u8; IndexedTile::PIXEL_COUNT];
    for i in 0..8 {
        custom_pixels[i] = 6;
        custom_pixels[7 * 8 + i] = 6;
        custom_pixels[i * 8] = 6;
        custom_pixels[i * 8 + 7] = 6;
    }
    custom_pixels[3 * 8 + 3] = 1;
    custom_pixels[3 * 8 + 4] = 1;
    let custom_tile = IndexedTile::new(custom_pixels);
    gfx_ctrl
        .apply_edits(&[GraphicsControllerEdit::ApplyChanges(vec![
            GraphicsTileChange {
                index: 0x20,
                tile: custom_tile.clone(),
            },
        ])])
        .expect("paint GFX14 tile $20");
    let gfx_commit = gfx_ctrl
        .prepare_commit(
            "E2E edit GFX14",
            &GraphicsSaveOptions {
                allocation: AllocationPolicy {
                    search: 0x08_0000..0x10_0000,
                    bank_size: Some(0x8000),
                    fill_bytes: vec![0xff, 0x00],
                    protected: vec![ProtectedRange(0x7fc0..0x8000)],
                },
                previous_block: None,
                reuse_identical: true,
                erase_fill: 0xff,
            },
        )
        .expect("prepare GFX14 commit");
    app.dispatch(gfx_commit.into_command())
        .expect("commit GFX14");

    // 4. Shared Palette recoloring (Sunset Sky on Level $105's exact backdrop color) + Commit.
    let sky_color_index = usize::from(level_ctrl.level().layer1.header.background_color());
    let sunset_sky = Bgr555(0x2e9f);
    {
        let shared = app
            .project()
            .unwrap()
            .load_shared_palette(smw_us_v1_shared_palette_layout())
            .expect("load shared palette");
        let mut pal_bytes = shared.palette_bytes().to_vec();
        pal_bytes[sky_color_index * 2..sky_color_index * 2 + 2]
            .copy_from_slice(&sunset_sky.0.to_le_bytes());
        let updated = SmwPaletteFile::legacy(pal_bytes).expect("encode updated shared palette");
        let rev = app.project_revision();
        app.dispatch(Command::ReplaceNativeSharedPalette {
            rev,
            palette: Box::new(updated),
        })
        .expect("commit shared palette");
    }

    // 5. Playable Overworld Layer 2 tile edit + Commit.
    app.dispatch(Command::ShowOverworld).unwrap();
    let ow_snap = app.controller_snapshot().unwrap();
    let mut ow_ctrl =
        SmwMainOverworldLayer2Controller::decode(&ow_snap).expect("decode main overworld Layer 2");
    let grass_tile = ow_ctrl.layer().tile(10, 30).unwrap();
    ow_ctrl
        .apply_edits(&[
            OverworldControllerEdit::SetLayerTile {
                layer: OverworldLayerId::Layer2,
                x: 26,
                y: 36,
                tile: grass_tile,
            },
            OverworldControllerEdit::SetLayerTile {
                layer: OverworldLayerId::Layer2,
                x: 27,
                y: 36,
                tile: grass_tile,
            },
        ])
        .expect("paint overworld bay island");
    let mut ow_alloc = AllocationPolicy::lorom(0x08_0000..0x10_0000);
    ow_alloc.protected = vec![
        ProtectedRange(
            lm_profile::SMW_US_V1_MAIN_OVERWORLD_LAYER2_LOW_WORD
                ..lm_profile::SMW_US_V1_MAIN_OVERWORLD_LAYER2_LOW_WORD + 2,
        ),
        ProtectedRange(
            lm_profile::SMW_US_V1_MAIN_OVERWORLD_LAYER2_BANK
                ..lm_profile::SMW_US_V1_MAIN_OVERWORLD_LAYER2_BANK + 1,
        ),
        ProtectedRange(
            lm_profile::SMW_US_V1_MAIN_OVERWORLD_LAYER2_HIGH_WORD
                ..lm_profile::SMW_US_V1_MAIN_OVERWORLD_LAYER2_HIGH_WORD + 2,
        ),
        ProtectedRange(SMW_US_V1_CHECKSUM_FIELD..SMW_US_V1_CHECKSUM_FIELD + 4),
    ];
    let ow_commit = ow_ctrl
        .prepare_commit("E2E overworld Layer 2 edit", ow_alloc)
        .expect("prepare overworld Layer 2 commit");
    app.dispatch(ow_commit.into_command())
        .expect("commit overworld Layer 2");

    // 6. Overworld Level Name ($105 -> slot $29) & Overworld Message #0 + Commit.
    let mut level_names = app
        .project()
        .unwrap()
        .load_overworld_level_names_detected(
            smw_us_v1_overworld_level_name_locator(),
            smw_us_v1_overworld_level_name_runtime(),
        )
        .expect("load level names")
        .table;
    let slot_105 = 0x105 - 0xdc;
    let expected_name_tiles: [u8; OverworldLevelName::TILE_COUNT] = [
        0x18, 0x0e, 0x12, 0x07, 0x08, 0x1f, 0x12, 0x14, 0x0d, 0x12, 0x04, 0x13, 0x1f, 0x64, 0x1f,
        0x1f, 0x1f, 0x1f, 0x1f,
    ];
    level_names.names[slot_105].tiles = expected_name_tiles;
    let rev = app.project_revision();
    app.dispatch(Command::ReplaceNativeOverworldLevelNames {
        rev,
        table: Box::new(level_names),
    })
    .expect("commit level names");

    let mut messages = load_smw_us_v1_overworld_messages(app.project().unwrap())
        .expect("load overworld messages")
        .messages;
    let mut custom_msg = [0x1f_u8; OverworldMessage::ENCODED_LEN];
    custom_msg[0..5].copy_from_slice(&[0x07, 0x04, 0x0b, 0x0b, 0x0e]); // "HELLO"
    messages[0] = OverworldMessage(custom_msg);
    let rev = app.project_revision();
    app.dispatch(Command::ReplaceNativeOverworldMessages { rev, messages })
        .expect("commit overworld messages");

    // 7. Title Screen Layer 3 tile edit, Boss Sequence Message, and 60fps Title Recording + Commit.
    let mut title_tilemap = app
        .project()
        .unwrap()
        .load_title_tilemap_detected(smw_us_v1_title_tilemap_locator())
        .expect("load title tilemap")
        .tilemap;
    let title_word_idx = (14 * 32 + 10) * 2;
    title_tilemap.primary_bytes_mut()[title_word_idx..title_word_idx + 2]
        .copy_from_slice(&0x382a_u16.to_le_bytes());
    let rev = app.project_revision();
    app.dispatch(Command::ReplaceNativeTitleTilemap {
        rev,
        tilemap: Box::new(title_tilemap),
    })
    .expect("commit title tilemap");

    let mut boss_table = app
        .project()
        .unwrap()
        .load_boss_sequence_messages_detected(smw_us_v1_boss_sequence_locator())
        .expect("load boss sequence")
        .table;
    boss_table.messages[0].0[0] = 0x0c; // 'M'
    let rev = app.project_revision();
    app.dispatch(Command::ReplaceNativeOverworldBossSequence {
        rev,
        table: Box::new(boss_table),
    })
    .expect("commit boss sequence");

    let recording =
        TitleScreenRecording::from_bytes(vec![0x1e, 0x00, 0x00, 0x3c, 0x41, 0x00, 0xff]).unwrap();
    let rev = app.project_revision();
    app.dispatch(Command::ReplaceNativeTitleRecording {
        rev,
        recording: recording.clone(),
    })
    .expect("commit title recording");

    // 8. Install $1C00 Custom Overworld Palettes + Map16 Runtime Prerequisite + Normal VRAM Patch.
    let mut final_project = app.project().unwrap().clone();
    let mut custom_ow_pal = CustomOverworldPaletteTable::default();
    custom_ow_pal.palette_for_mut(0, false)[1] = 0x2e9f;
    save_smw_us_v1_custom_overworld_palettes_for_mapper(
        &mut final_project,
        Mapper::LoRom,
        Some(&custom_ow_pal),
        SMW_US_V1_CHECKSUM_FIELD,
    )
    .expect("install $1C00 custom overworld palettes");

    let map16_plan =
        smw_us_v1_builtin_map16_runtime_installation_plan(final_project.rom.logical_bytes())
            .expect("build Map16 prerequisite plan");
    final_project
        .install_relocatable_patch(&map16_plan)
        .expect("install Map16 prerequisite runtime");

    let vram_plan = smw_us_v1_normal_vram_patch_installation_plan(final_project.rom.logical_len())
        .expect("build Normal VRAM patch plan");
    final_project
        .install_relocatable_patch(&vram_plan)
        .expect("install Normal VRAM patch");

    // 9. Serialize to raw bytes & COLD-REOPEN in a brand-new Project + AppState!
    let saved_bytes = final_project.save_snapshot();
    if let Ok(dump_path) = std::env::var("LM_E2E_DUMP_ROM") {
        std::fs::write(&dump_path, &saved_bytes).expect("write dumped E2E ROM");
    }
    let reopened_rom = RomImage::from_bytes(saved_bytes.clone()).expect("parse saved ROM");
    let expected_checksum =
        compute_snes_checksum(reopened_rom.logical_bytes(), SMW_US_V1_CHECKSUM_FIELD).unwrap();
    assert_eq!(
        reopened_rom.read(SMW_US_V1_CHECKSUM_FIELD, 4).unwrap(),
        expected_checksum.encoded(),
        "saved ROM SNES checksum must be valid"
    );

    let mut fresh_app = AppState::default();
    fresh_app
        .load_rom(saved_bytes)
        .expect("cold-reopen saved hacked ROM");

    // Verify Level $105 objects & sprites survived cold reopen.
    fresh_app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let fresh_lvl_snap = fresh_app.controller_snapshot().unwrap();
    let fresh_lvl = LevelController::decode(
        &fresh_lvl_snap,
        smw_us_v1_vanilla_level_layout(),
        &SpriteLengthTable::standard(),
    )
    .expect("reopen Level $105");
    assert_eq!(
        fresh_lvl.level().layer1.objects.records.len(),
        after_insert_objects
    );
    assert_eq!(fresh_lvl.level().sprites.tokens.len(), before_sprites);
    assert_eq!(
        fresh_lvl.level().sprites.tokens[0],
        SpriteToken::Record(expected_koopa)
    );

    // Verify Sunset Sky palette composed into Level $105.
    let composed = compose_smw_us_v1_level_palette(
        fresh_app.project().unwrap(),
        0x105,
        fresh_lvl.level().layer1.header,
        0,
    )
    .expect("compose Level $105 palette");
    assert_eq!(composed.backdrop, sunset_sky);

    // Verify GFX14 tile $20 pixels survived cold reopen.
    fresh_app.dispatch(Command::ShowGraphics(0x14)).unwrap();
    let fresh_gfx_snap = fresh_app.controller_snapshot().unwrap();
    let fresh_gfx =
        GraphicsController::decode_editable(&fresh_gfx_snap, smw_us_v1_vanilla_graphics_layout())
            .expect("reopen GFX14");
    assert_eq!(fresh_gfx.graphics().tiles[0x20], custom_tile);

    // Verify Overworld Layer 2 island + $1C00 custom palettes survived cold reopen.
    fresh_app.dispatch(Command::ShowOverworld).unwrap();
    let fresh_ow_snap = fresh_app.controller_snapshot().unwrap();
    let fresh_ow =
        SmwMainOverworldLayer2Controller::decode(&fresh_ow_snap).expect("reopen overworld Layer 2");
    assert_eq!(fresh_ow.layer().tile(26, 36).unwrap(), grass_tile);
    assert_eq!(fresh_ow.layer().tile(27, 36).unwrap(), grass_tile);
    let fresh_project = fresh_app.project().unwrap();
    let (loaded_custom_pal, _) =
        load_smw_us_v1_custom_overworld_palettes_for_mapper(&fresh_project.rom, Mapper::LoRom)
            .expect("reopen $1C00 custom palettes");
    assert_eq!(
        loaded_custom_pal
            .expect("$1C00 custom palette installed")
            .palette_for(0, false)[1],
        0x2e9f
    );

    // Verify Level Names, Overworld Messages, Title Layer 3, Boss Messages, Title Recording.
    let reopened_names = fresh_project
        .load_overworld_level_names_detected(
            smw_us_v1_overworld_level_name_locator(),
            smw_us_v1_overworld_level_name_runtime(),
        )
        .unwrap()
        .table;
    assert_eq!(reopened_names.names[slot_105].tiles, expected_name_tiles);

    let reopened_msgs = load_smw_us_v1_overworld_messages(fresh_project)
        .unwrap()
        .messages;
    assert_eq!(reopened_msgs[0].0[0..5], [0x07, 0x04, 0x0b, 0x0b, 0x0e]);

    let reopened_title = fresh_project
        .load_title_tilemap_detected(smw_us_v1_title_tilemap_locator())
        .unwrap()
        .tilemap;
    let word = u16::from_le_bytes([
        reopened_title.primary_bytes()[title_word_idx],
        reopened_title.primary_bytes()[title_word_idx + 1],
    ]);
    assert_eq!(word, 0x382a);

    let reopened_boss = fresh_project
        .load_boss_sequence_messages_detected(smw_us_v1_boss_sequence_locator())
        .unwrap()
        .table;
    assert_eq!(reopened_boss.messages[0].0[0], 0x0c);

    let reopened_rec = fresh_project
        .load_title_recording_detected(&smw_us_v1_title_recording_locator())
        .unwrap()
        .recording;
    assert_eq!(reopened_rec, Some(recording));

    // Verify Map16 runtime ($06:F540 & $0E:FD00) + Normal VRAM patch survived cold reopen.
    assert_eq!(
        probe_smw_us_v1_map16_runtime_generation(fresh_project.rom.logical_bytes()).unwrap(),
        SmwUsV1Map16RuntimeGeneration::StageFourCurrent
    );
    assert_ne!(fresh_project.rom.read(0x03_7540, 4).unwrap(), &[0xff; 4]);
    assert_ne!(fresh_project.rom.read(0x07_7d00, 4).unwrap(), &[0xff; 4]);
    assert!(matches!(
        detect_smw_us_v1_vram_patch(&fresh_project.rom).unwrap(),
        SmwUsV1VramPatchState::Installed {
            version: 1,
            generation: 0x0115,
            requires_replacement: false,
            ..
        }
    ));
}
