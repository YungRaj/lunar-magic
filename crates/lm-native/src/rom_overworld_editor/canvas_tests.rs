#[cfg(test)]
mod composed_overworld_canvas_tests {
    use super::super::{
        NATIVE_OVERWORLD_MAPS, composed_overworld_state, composed_storage_tile,
        main_overview_camera, pan_main_overworld_camera,
    };
    use eframe::egui;

    fn state(submap: u8, camera_x: u16, camera_y: u16) -> lm_app::EmulatorRuntimeState {
        lm_app::EmulatorRuntimeState {
            game_mode: 0x0e,
            sublevel: 0,
            translevel: 0,
            overworld_submap: submap,
            camera_x,
            camera_y,
        }
    }

    #[test]
    fn yoshi_island_frame_click_maps_to_shared_layer2_plane() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(512.0, 448.0));
        assert_eq!(
            composed_storage_tile(rect, egui::pos2(128.0, 240.0), [256, 224], state(1, 0, 0)),
            Some((72, 15))
        );
    }

    #[test]
    fn main_map_camera_and_wrap_are_applied_before_tile_conversion() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(256.0, 224.0));
        assert_eq!(
            composed_storage_tile(rect, egui::pos2(32.0, 64.0), [256, 224], state(0, 504, 504)),
            Some((3, 7))
        );
    }

    #[test]
    fn non_overworld_and_invalid_submap_frames_are_not_editable() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(256.0, 224.0));
        let mut inactive = state(1, 0, 0);
        inactive.game_mode = 0x14;
        assert_eq!(
            composed_storage_tile(rect, egui::pos2(8.0, 8.0), [256, 224], inactive),
            None
        );
        assert_eq!(
            composed_storage_tile(rect, egui::pos2(8.0, 8.0), [256, 224], state(7, 0, 0)),
            None
        );
    }

    #[test]
    fn every_native_map_uses_the_vanilla_camera_origin() {
        let expected = [
            (0, 0),
            (0x01ef, 0x01d8),
            (0x01ef, 0x0080),
            (0x01ef, 0x0128),
            (0x00f0, 0x01d8),
            (0x00f0, 0x0080),
            (0x00f0, 0x0128),
        ];
        assert_eq!(NATIVE_OVERWORLD_MAPS.len(), expected.len());
        for (map, &(camera_x, camera_y)) in expected.iter().enumerate() {
            let state = composed_overworld_state(map, (0, 0));
            assert_eq!(usize::from(state.overworld_submap), map);
            assert_eq!((state.camera_x, state.camera_y), (camera_x, camera_y));
        }
    }

    #[test]
    fn every_native_map_frame_maps_into_its_correct_storage_plane() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(256.0, 224.0));
        for map in 0..NATIVE_OVERWORLD_MAPS.len() {
            let (x, y) = composed_storage_tile(
                rect,
                egui::pos2(16.5, 40.5),
                [256, 224],
                composed_overworld_state(map, (0, 0)),
            )
            .unwrap();
            assert_eq!(x >= 64, map != 0);
            assert!(x < 128);
            assert!(y < 64);
        }
    }

    #[test]
    fn full_main_overworld_click_centers_and_clamps_the_game_viewport() {
        assert_eq!(main_overview_camera(0, 0), (0, 0));
        assert_eq!(main_overview_camera(256, 256), (144, 176));
        assert_eq!(main_overview_camera(511, 511), (288, 352));
    }

    #[test]
    fn middle_drag_pans_in_world_pixels_and_stays_inside_main_map() {
        assert_eq!(
            pan_main_overworld_camera((144, 176), egui::vec2(-20.0, 40.0), egui::vec2(2.0, 2.0)),
            (154, 156)
        );
        assert_eq!(
            pan_main_overworld_camera((0, 352), egui::vec2(20.0, -20.0), egui::vec2(1.0, 1.0),),
            (0, 352)
        );
    }
}

use super::{
    MainPathLinkForm, NativeCustomOverworldSpriteEdit, NativeSpriteSecondaryAction,
    OverworldAnimationRate, OverworldControllerEdit, OverworldEndpoint, OverworldLayerId,
    OverworldPathDirection, OverworldPathLink, OverworldPathLinkTable, OverworldPathTarget,
    RomOverworldEditor, append_path_link, composed_route_endpoint, flood_fill_cells, grid_line,
    inclusive_canvas_rect, matching_tile_cells, native_sprite_canvas_edit,
    native_sprite_canvas_position, native_sprite_group_duplicate_edits,
    native_sprite_group_move_edits, native_sprite_secondary_action,
    native_sprite_selection_remove_edits, overworld_animation_preview_tick,
    paint_tool_samples_tile, parse_vanilla_overworld_level_tile, rectangle_cells, remove_path_link,
    route_canvas_endpoint, route_directional_canvas_endpoint, route_endpoint_canvas_pixel,
    stroke_edits, toggle_native_sprite_selection, vanilla_overworld_level_for_tile,
};
use crate::document_loader::BoundedRead;
use crate::overworld_editor_render;
use eframe::egui;

fn route_link(value: u16) -> OverworldPathLink {
    OverworldPathLink {
        source: OverworldEndpoint {
            x: value,
            y: value + 1,
            submap: 0,
        },
        destination: OverworldEndpoint {
            x: value + 2,
            y: value + 3,
            submap: 1,
        },
        target: OverworldPathTarget {
            x_tile: value as u8,
            y_tile: value as u8,
        },
    }
}

#[test]
fn integrated_route_add_remove_rebases_selection_and_is_failure_atomic() {
    let mut table = OverworldPathLinkTable {
        links: vec![route_link(0), route_link(8)],
    };
    assert_eq!(append_path_link(&mut table, route_link(16)).unwrap(), 2);
    assert_eq!(table.links[2], route_link(16));
    assert_eq!(remove_path_link(&mut table, 2).unwrap(), Some(1));
    assert_eq!(remove_path_link(&mut table, 0).unwrap(), Some(0));
    assert_eq!(remove_path_link(&mut table, 0).unwrap(), None);

    let before = table.clone();
    assert!(remove_path_link(&mut table, 0).is_err());
    assert_eq!(table, before);

    table.links = (0..OverworldPathLinkTable::MAX_LINKS)
        .map(|value| route_link(value as u16))
        .collect();
    let before = table.clone();
    assert!(append_path_link(&mut table, route_link(0xff)).is_err());
    assert_eq!(table, before);
}

#[test]
fn rom_overworld_lifecycle_and_transfer_use_every_typed_key_without_literals() {
    let sources = [
        include_str!("../rom_overworld_editor.rs"),
        include_str!("main_canvas.rs"),
        include_str!("main_panels.rs"),
        include_str!("lifecycle.rs"),
        include_str!("transfer.rs"),
    ]
    .join("\n");
    for key in lm_app::ExtendedUiTextKey::ALL
        .into_iter()
        .filter(|key| format!("{key:?}").starts_with("RomOverworld"))
    {
        assert!(
            sources.contains(&format!("{key:?}")),
            "missing ROM overworld label {key:?}"
        );
    }
    for child in [include_str!("lifecycle.rs"), include_str!("transfer.rs")] {
        for literal_widget in [
            "Window::new(\"",
            "ui.heading(\"",
            "ui.label(\"",
            "ui.button(\"",
            "ui.small(\"",
            "Button::new(\"",
        ] {
            assert!(
                !child.contains(literal_widget),
                "ROM overworld child surface regressed to fixed widget text: {literal_widget}"
            );
        }
    }
    let main = include_str!("../rom_overworld_editor.rs");
    assert_eq!(
        main.matches(concat!(".open(&mut ", "window_open)")).count(),
        2,
        "both primary overworld editor windows must expose a title-bar close button"
    );
    for migrated_literal in [
        "ui.collapsing(\"Visual 8x8 tile picker\"",
        ".text(\"Palette row\")",
        "ui.label(\"The current overworld graphics cannot be previewed.\")",
        "ui.selectable_value(&mut self.layer, 0, \"Layer 1\")",
        "ui.selectable_value(&mut self.layer, 1, \"Layer 2\")",
        "ui.label(\"Map16 tile\")",
        "Button::new(\"Apply layer tile\")",
        "ui.collapsing(\"Rendered graphics destinations\"",
        "ui.collapsing(\"Visual Map16 tile picker\"",
        ".text(\"Map16 page\")",
        ".text(\"Completed event reveals\")",
        "MapPaintTool::Select, \"Select\"",
        "MapPaintTool::Brush, \"Brush\"",
        "MapPaintTool::Rectangle, \"Rectangle\"",
        "MapPaintTool::Fill, \"Fill\"",
        "MapPaintTool::Replace, \"Replace matching\"",
        "MapPaintTool::NativeSprite, \"Place/move native sprite\"",
        "MapPaintTool::RouteSource, \"Set route source\"",
        "MapPaintTool::RouteDestination, \"Set route destination\"",
        ".prefix(\"#\")",
        ".prefix(\"frame $\")",
        "=> \"7.5 fps\"",
        "=> \"15 fps\"",
        "=> \"30 fps\"",
        "=> \"60 fps\"",
    ] {
        assert!(
            !main.contains(migrated_literal),
            "ROM overworld main surface regressed to fixed widget text: {migrated_literal}"
        );
    }
}

#[test]
fn installed_animation_options_and_preview_use_every_typed_key() {
    let source = include_str!("../rom_overworld_editor.rs");
    for key in [
        lm_app::ExtendedUiTextKey::OverworldAnimationOptionsHeading,
        lm_app::ExtendedUiTextKey::OverworldAnimationMapSelector,
        lm_app::ExtendedUiTextKey::OverworldAnimationOriginalPalette,
        lm_app::ExtendedUiTextKey::OverworldAnimationOriginalTiles,
        lm_app::ExtendedUiTextKey::OverworldAnimationGlobalFeature,
        lm_app::ExtendedUiTextKey::OverworldAnimationMapFeature,
        lm_app::ExtendedUiTextKey::OverworldAnimationOriginalLightning,
        lm_app::ExtendedUiTextKey::OverworldAnimationOptionsUnsupported,
        lm_app::ExtendedUiTextKey::OverworldAnimationRuntimeRequired,
        lm_app::ExtendedUiTextKey::OverworldAnimationInstallRuntime,
        lm_app::ExtendedUiTextKey::OverworldAnimationInstallRuntimeNotice,
        lm_app::ExtendedUiTextKey::OverworldAnimationInstallBlocked,
        lm_app::ExtendedUiTextKey::OverworldAnimationPreviewHeading,
        lm_app::ExtendedUiTextKey::OverworldAnimationPlay,
        lm_app::ExtendedUiTextKey::OverworldAnimationPause,
        lm_app::ExtendedUiTextKey::OverworldAnimationReset,
        lm_app::ExtendedUiTextKey::OverworldAnimationStepTimer,
        lm_app::ExtendedUiTextKey::OverworldAnimationPhaseTick,
        lm_app::ExtendedUiTextKey::OverworldAnimationTimerNotice,
        lm_app::ExtendedUiTextKey::OverworldAnimationCustom,
        lm_app::ExtendedUiTextKey::OverworldAnimationOneShot,
        lm_app::ExtendedUiTextKey::OverworldAnimationManualFrame,
        lm_app::ExtendedUiTextKey::OverworldAnimationActive,
        lm_app::ExtendedUiTextKey::OverworldAnimationEventPrefix,
        lm_app::ExtendedUiTextKey::OverworldAnimationPassed,
        lm_app::ExtendedUiTextKey::OverworldAnimationEventManualNotice,
        lm_app::ExtendedUiTextKey::OverworldAnimationNoRecordsNotice,
    ] {
        assert!(
            source.contains(&format!("ExtendedUiTextKey::{key:?}")),
            "installed animation UI does not consume {key:?}"
        );
    }
    for bypass in [
        "ui.heading(\"Per-map animation options\")",
        "ui.button(\"Reset\")",
        "egui::Button::new(\"Step timer\")",
        "ui.small(\"No animation records are installed.\")",
    ] {
        assert!(
            !source.contains(bypass),
            "installed animation UI bypasses typed localization: {bypass}"
        );
    }
}

#[test]
fn native_sprite_form_preserves_variable_extensions_and_hex_coordinates() {
    let mut editor = RomOverworldEditor::default();
    editor.native_sprite.id = "2A".into();
    editor.native_sprite.x = "01F8".into();
    editor.native_sprite.y = "0100".into();
    editor.native_sprite.screen = "F8".into();
    editor.native_sprite.extra = "01, aB 7f".into();
    assert_eq!(
        editor.parse_native_sprite().unwrap(),
        lm_overworld::NativeCustomOverworldSprite {
            id: 0x2a,
            x: 0x1f8,
            y: 0x100,
            screen: 0xf8,
            extra: vec![1, 0xab, 0x7f],
        }
    );
}

#[test]
fn native_sprite_canvas_selection_maps_main_and_shared_planes_locally() {
    assert_eq!(native_sprite_canvas_position(0, 63, 63), Some((504, 504)));
    assert_eq!(native_sprite_canvas_position(1, 64, 2), Some((0, 16)));
    assert_eq!(native_sprite_canvas_position(6, 127, 63), Some((504, 504)));
    assert_eq!(native_sprite_canvas_position(0, 64, 0), None);
    assert_eq!(native_sprite_canvas_position(2, 63, 0), None);
    assert_eq!(native_sprite_canvas_position(7, 64, 0), None);
}

#[test]
fn native_sprite_canvas_tool_inserts_at_end_or_replaces_selected_record() {
    let sprite = lm_overworld::NativeCustomOverworldSprite {
        id: 3,
        x: 0,
        y: 0,
        screen: 8,
        extra: vec![0xaa],
    };
    assert!(matches!(
        native_sprite_canvas_edit(1, 4, 4, sprite.clone(), (70, 3)).unwrap(),
        NativeCustomOverworldSpriteEdit::Insert { map: 1, index: 4, sprite }
            if (sprite.x, sprite.y) == (48, 24)
    ));
    assert!(matches!(
        native_sprite_canvas_edit(0, 2, 4, sprite, (10, 5)).unwrap(),
        NativeCustomOverworldSpriteEdit::Replace { map: 0, index: 2, sprite }
            if (sprite.x, sprite.y) == (80, 40)
    ));
}

#[test]
fn native_sprite_selection_toggle_and_marquee_rectangle_are_deterministic() {
    let mut selected = std::collections::BTreeSet::from([1, 4]);
    toggle_native_sprite_selection(&mut selected, 1);
    toggle_native_sprite_selection(&mut selected, 3);
    assert_eq!(selected, std::collections::BTreeSet::from([3, 4]));
    assert_eq!(inclusive_canvas_rect((20, 30), (12, 9)), (12, 9, 21, 31));
    assert_eq!(inclusive_canvas_rect((7, 8), (7, 8)), (7, 8, 8, 9));
    assert_eq!(
        native_sprite_secondary_action(true, Some(5), true),
        Some(NativeSpriteSecondaryAction::EditProperties(5))
    );
    assert_eq!(native_sprite_secondary_action(true, None, true), None);
    assert_eq!(
        native_sprite_secondary_action(false, Some(5), true),
        Some(NativeSpriteSecondaryAction::DuplicateSelection)
    );
    assert_eq!(native_sprite_secondary_action(false, Some(5), false), None);
}

#[test]
fn native_sprite_group_drag_is_one_ordered_constrained_edit_batch() {
    let sprite = |id, x, y| lm_overworld::NativeCustomOverworldSprite {
        id,
        x,
        y,
        screen: id.wrapping_add(0x10),
        extra: vec![id, 0xaa],
    };
    let records = vec![sprite(1, 8, 16), sprite(2, 496, 24), sprite(3, 40, 32)];
    let edits =
        native_sprite_group_move_edits(2, &records, &[2, 0, 2], (520, 16), (544, 40)).unwrap();
    assert_eq!(edits.len(), 2);
    assert!(matches!(
        &edits[0],
        NativeCustomOverworldSpriteEdit::Replace { map: 2, index: 0, sprite }
            if (sprite.x, sprite.y, sprite.screen, sprite.extra.as_slice())
                == (32, 40, 0x11, &[1, 0xaa])
    ));
    assert!(matches!(
        &edits[1],
        NativeCustomOverworldSpriteEdit::Replace { map: 2, index: 2, sprite }
            if (sprite.x, sprite.y) == (64, 56)
    ));

    let constrained =
        native_sprite_group_move_edits(0, &records, &[0, 1], (8, 8), (80, 8)).unwrap();
    assert!(matches!(
        &constrained[0],
        NativeCustomOverworldSpriteEdit::Replace { sprite, .. } if sprite.x == 16
    ));
    assert!(matches!(
        &constrained[1],
        NativeCustomOverworldSpriteEdit::Replace { sprite, .. } if sprite.x == 504
    ));
    assert!(
        native_sprite_group_move_edits(0, &records, &[0], (8, 8), (9, 9))
            .unwrap()
            .is_empty()
    );
    assert!(native_sprite_group_move_edits(0, &records, &[9], (0, 0), (8, 0)).is_err());
}

#[test]
fn native_sprite_right_drag_duplicates_the_complete_group_and_delete_is_descending() {
    let sprite = |id, x, y| lm_overworld::NativeCustomOverworldSprite {
        id,
        x,
        y,
        screen: id,
        extra: vec![id],
    };
    let records = vec![sprite(1, 16, 24), sprite(2, 40, 8), sprite(3, 80, 80)];
    let edits = native_sprite_group_duplicate_edits(1, &records, &[1, 0], (512 + 64, 40)).unwrap();
    assert_eq!(edits.len(), 2);
    assert!(matches!(
        &edits[0],
        NativeCustomOverworldSpriteEdit::Insert { map: 1, index: 3, sprite }
            if (sprite.id, sprite.x, sprite.y, sprite.extra.as_slice())
                == (1, 64, 40, &[1])
    ));
    assert!(matches!(
        &edits[1],
        NativeCustomOverworldSpriteEdit::Insert { map: 1, index: 4, sprite }
            if (sprite.id, sprite.x, sprite.y) == (2, 88, 24)
    ));
    assert!(native_sprite_group_duplicate_edits(0, &records, &[0], (520, 40)).is_err());
    let full = vec![sprite(4, 0, 0); 24];
    assert!(native_sprite_group_duplicate_edits(0, &full, &[0], (0, 0)).is_err());

    let selected = std::collections::BTreeSet::from([1, 3, 7]);
    let deletes = native_sprite_selection_remove_edits(2, &selected);
    assert!(matches!(
        deletes.as_slice(),
        [
            NativeCustomOverworldSpriteEdit::Remove { map: 2, index: 7 },
            NativeCustomOverworldSpriteEdit::Remove { map: 2, index: 3 },
            NativeCustomOverworldSpriteEdit::Remove { map: 2, index: 1 }
        ]
    ));
}

#[test]
fn native_sprite_canvas_hit_test_selects_topmost_record_on_the_active_plane() {
    let sprite = |id, x, y| lm_overworld::NativeCustomOverworldSprite {
        id,
        x,
        y,
        screen: 0,
        extra: Vec::new(),
    };
    let table = lm_overworld::NativeCustomOverworldSpriteTable {
        maps: [
            vec![sprite(1, 80, 40), sprite(2, 80, 40)],
            vec![sprite(3, 48, 24)],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
        ],
    };

    assert_eq!(
        overworld_editor_render::native_custom_sprite_hit_test(None, &table, 0, (80, 40)),
        Some(1)
    );
    assert_eq!(
        overworld_editor_render::native_custom_sprite_hit_test(None, &table, 1, (560, 24)),
        Some(0)
    );
    assert_eq!(
        overworld_editor_render::native_custom_sprite_hit_test(None, &table, 0, (560, 24)),
        None
    );
    assert_eq!(
        overworld_editor_render::native_custom_sprite_hit_test(None, &table, 1, (80, 40)),
        None
    );
    assert_eq!(
        overworld_editor_render::native_custom_sprite_hit_test(None, &table, 7, (512, 0)),
        None
    );
}

#[test]
fn overworld_animation_clock_uses_the_authenticated_native_preview_cadence() {
    assert_eq!(
        overworld_animation_preview_tick(f64::NAN, OverworldAnimationRate::Fps15),
        0
    );
    assert_eq!(
        overworld_animation_preview_tick(-1.0, OverworldAnimationRate::Fps15),
        0
    );
    assert_eq!(
        overworld_animation_preview_tick(0.0, OverworldAnimationRate::Fps15),
        0
    );
    for rate in OverworldAnimationRate::ALL {
        let interval = rate.interval_seconds();
        assert_eq!(overworld_animation_preview_tick(interval * 0.99, rate), 0);
        assert_eq!(overworld_animation_preview_tick(interval, rate), 1);
        let callbacks = 64 / rate.substeps_per_tick();
        assert_eq!(overworld_animation_preview_tick(0.960, rate), callbacks);
        assert_eq!(
            rate.substeps_per_tick() * overworld_animation_preview_tick(0.960, rate),
            64
        );
    }
}

#[test]
fn active_complete_transfer_rejects_direct_mutation_entry_point() {
    let mut editor = RomOverworldEditor::default();
    editor
        .transfer_loader
        .start(vec![BoundedRead::new(
            std::env::temp_dir().join(format!(
                "lm-missing-overworld-transfer-{}",
                std::process::id()
            )),
            1,
            "missing transfer fixture",
        )])
        .unwrap();
    assert!(editor.transfer_busy());
    editor.apply_many(&[OverworldControllerEdit::SetLayerTile {
        layer: OverworldLayerId::Layer1,
        x: 0,
        y: 0,
        tile: 1,
    }]);
    assert_eq!(
        editor.error.as_deref(),
        Some("overworld editing is disabled during file transfer")
    );
}

#[test]
fn drag_strokes_cover_skipped_grid_cells_in_both_directions() {
    assert_eq!(
        grid_line((1, 2), (5, 2)),
        vec![(1, 2), (2, 2), (3, 2), (4, 2), (5, 2)]
    );
    assert_eq!(
        grid_line((4, 4), (1, 1)),
        vec![(4, 4), (3, 3), (2, 2), (1, 1)]
    );
    assert_eq!(grid_line((3, 7), (3, 7)), vec![(3, 7)]);
}

#[test]
fn stroke_batch_preserves_order_and_omits_unchanged_cells() {
    let edits = stroke_edits(
        OverworldLayerId::Layer2,
        &[(2, 4), (3, 4), (4, 4)],
        0x1234,
        |x, _| (x == 3).then_some(0x1234),
    );
    assert_eq!(
        edits,
        vec![
            OverworldControllerEdit::SetLayerTile {
                layer: OverworldLayerId::Layer2,
                x: 2,
                y: 4,
                tile: 0x1234,
            },
            OverworldControllerEdit::SetLayerTile {
                layer: OverworldLayerId::Layer2,
                x: 4,
                y: 4,
                tile: 0x1234,
            },
        ]
    );
}

#[test]
fn rectangle_cells_are_normalized_and_row_major() {
    assert_eq!(
        rectangle_cells((3, 2), (1, 1)),
        vec![(1, 1), (2, 1), (3, 1), (1, 2), (2, 2), (3, 2)]
    );
}

#[test]
fn flood_fill_is_four_connected_bounded_and_row_major() {
    let tiles = [1, 1, 9, 1, 9, 2, 2, 2, 2];
    assert_eq!(
        flood_fill_cells(3, 3, &tiles, (0, 0)),
        vec![(0, 0), (1, 0), (0, 1)]
    );
    assert_eq!(flood_fill_cells(3, 3, &tiles, (2, 0)), vec![(2, 0)]);
    assert!(flood_fill_cells(3, 3, &tiles[..8], (0, 0)).is_empty());
    assert!(flood_fill_cells(3, 3, &tiles, (3, 0)).is_empty());
}

#[test]
fn matching_tile_cells_replace_noncontiguous_occurrences_in_row_major_order() {
    let tiles = [1, 2, 1, 3, 1, 2, 1, 4, 4];
    assert_eq!(
        matching_tile_cells(3, 3, &tiles, (1, 0)),
        vec![(1, 0), (2, 1)]
    );
    assert_eq!(
        matching_tile_cells(3, 3, &tiles, (0, 0)),
        vec![(0, 0), (2, 0), (1, 1), (0, 2)]
    );
    assert!(matching_tile_cells(3, 3, &tiles[..8], (0, 0)).is_empty());
    assert!(matching_tile_cells(3, 3, &tiles, (3, 0)).is_empty());
}

#[test]
fn ctrl_click_samples_only_with_active_terrain_tools() {
    for tool in [
        super::MapPaintTool::Brush,
        super::MapPaintTool::Rectangle,
        super::MapPaintTool::Fill,
        super::MapPaintTool::Replace,
    ] {
        assert!(paint_tool_samples_tile(tool, true, true));
        assert!(!paint_tool_samples_tile(tool, false, true));
        assert!(!paint_tool_samples_tile(tool, true, false));
    }
    for tool in [
        super::MapPaintTool::Select,
        super::MapPaintTool::NativeSprite,
        super::MapPaintTool::RouteSource,
        super::MapPaintTool::RouteDestination,
    ] {
        assert!(!paint_tool_samples_tile(tool, true, true));
    }
}

#[test]
fn integrated_route_form_round_trips_every_native_field() {
    let link = OverworldPathLink {
        source: OverworldEndpoint {
            x: 0x1234,
            y: 0x5678,
            submap: 0x9a,
        },
        destination: OverworldEndpoint {
            x: 0xbcde,
            y: 0xf012,
            submap: 0x34,
        },
        target: OverworldPathTarget {
            x_tile: 0x56,
            y_tile: 0x78,
        },
    };
    let mut form = MainPathLinkForm {
        index: 3,
        ..Default::default()
    };
    form.set(link);
    assert_eq!(form.loaded, Some(3));
    assert_eq!(form.parse().unwrap(), link);
    form.target_x = "100".into();
    assert!(form.parse().is_err());

    form.set(OverworldPathLink {
        destination: OverworldEndpoint {
            x: 0xffff,
            y: 0xffff,
            submap: 0xff,
        },
        ..link
    });
    assert!(form.one_way);
    form.destination_x = "not parsed while one-way".into();
    assert_eq!(form.parse().unwrap().destination.x, 0xffff);
}

#[test]
fn directional_route_canvas_clicks_apply_lunar_magic_edge_offsets() {
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1024.0, 512.0));
    let position = egui::pos2(320.0, 40.0);
    let cases = [
        (OverworldPathDirection::Up, (328, 40)),
        (OverworldPathDirection::Down, (312, 40)),
        (OverworldPathDirection::Left, (320, 48)),
        (OverworldPathDirection::Right, (320, 32)),
    ];
    for (direction, (x, y)) in cases {
        assert_eq!(
            route_directional_canvas_endpoint(rect, position, 0, direction),
            Some(OverworldEndpoint { x, y, submap: 0 })
        );
    }
}

#[test]
fn retained_lm363_left_to_up_one_way_route_transition_is_exact() {
    let fixture = include_str!(
        "../../../../docs/oracle-work/lm363/pristine-us/overworld-path-direction/transition.tsv"
    );
    let fixture_field = |name: &str, column: usize| {
        fixture
            .lines()
            .find(|line| line.starts_with(name))
            .unwrap()
            .split('\t')
            .nth(column)
            .unwrap()
    };
    let record_hex = |column: usize| {
        fixture_field("interleaved_record_hex\t", column)
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(fixture_field("rejection_tile_type\t", 1), "00");
    assert_eq!(fixture_field("rejection_title\t", 1), "Wrong type of tile!");
    assert_eq!(
        fixture_field("rejection_body\t", 1),
        "An exit tile must be selected to use this."
    );
    assert_eq!(
        fixture_field("rejection_rom_sha256\t", 1),
        fixture_field("rejection_rom_sha256\t", 2)
    );
    let before = OverworldPathLink {
        source: OverworldEndpoint {
            x: 0x00d8,
            y: 0x00a0,
            submap: 0,
        },
        destination: OverworldEndpoint {
            x: 0x0058,
            y: 0x0150,
            submap: 2,
        },
        target: OverworldPathTarget {
            x_tile: 0x05,
            y_tile: 0x14,
        },
    };
    assert_eq!(
        &OverworldPathLinkTable {
            links: vec![before],
        }
        .encode_native_file()
        .unwrap()[12..],
        record_hex(1)
    );
    let mut form = MainPathLinkForm {
        index: 4,
        direction: OverworldPathDirection::Left,
        ..Default::default()
    };
    form.set(before);
    form.one_way = true;
    form.direction = OverworldPathDirection::Up;
    form.reorient_from(OverworldPathDirection::Left).unwrap();

    let after = form.parse().unwrap();
    assert_eq!(
        after,
        OverworldPathLink {
            source: OverworldEndpoint {
                x: 0x00e0,
                y: 0x0098,
                submap: 0,
            },
            destination: OverworldEndpoint {
                x: 0xffff,
                y: 0xffff,
                submap: 0xff,
            },
            target: before.target,
        }
    );
    assert_eq!(
        &OverworldPathLinkTable { links: vec![after] }
            .encode_native_file()
            .unwrap()[12..],
        record_hex(2)
    );
}

#[test]
fn route_points_map_main_and_shared_submap_runtime_planes() {
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1024.0, 512.0));
    assert_eq!(
        route_canvas_endpoint(rect, egui::pos2(320.0, 40.0), 6),
        Some(OverworldEndpoint {
            x: 320,
            y: 40,
            submap: 0,
        })
    );
    assert_eq!(
        route_canvas_endpoint(rect, egui::pos2(511.0, 511.0), 6),
        Some(OverworldEndpoint {
            x: 504,
            y: 504,
            submap: 0,
        })
    );
    assert_eq!(
        route_canvas_endpoint(rect, egui::pos2(512.0, 40.0), 4),
        Some(OverworldEndpoint {
            x: 0,
            y: 40,
            submap: 4,
        })
    );
    assert_eq!(
        route_canvas_endpoint(rect, egui::pos2(512.0, 40.0), 0),
        None
    );
    assert_eq!(
        route_endpoint_canvas_pixel(OverworldEndpoint {
            x: 0x140,
            y: 0x28,
            submap: 0,
        }),
        Some((0x140, 0x28))
    );
    assert_eq!(
        route_endpoint_canvas_pixel(OverworldEndpoint {
            x: 0x48,
            y: 0x10,
            submap: 1,
        }),
        Some((0x248, 0x10))
    );
    assert_eq!(
        route_endpoint_canvas_pixel(OverworldEndpoint {
            x: 0x200,
            y: 0x200,
            submap: 3,
        }),
        Some((0x200, 0))
    );
    assert_eq!(
        route_endpoint_canvas_pixel(OverworldEndpoint {
            x: 0,
            y: 0,
            submap: 7,
        }),
        None
    );
}

#[test]
fn composed_canvas_routes_and_vanilla_level_nodes_use_game_coordinates() {
    assert_eq!(
        composed_route_endpoint((9, 5), 0, OverworldPathDirection::Right),
        Some(OverworldEndpoint {
            x: 72,
            y: 32,
            submap: 0,
        })
    );
    assert_eq!(
        composed_route_endpoint((64, 5), 0, OverworldPathDirection::Right),
        None
    );
    assert_eq!(
        composed_route_endpoint((64 + 9, 5), 1, OverworldPathDirection::Right),
        Some(OverworldEndpoint {
            x: 72,
            y: 32,
            submap: 1,
        })
    );
    assert_eq!(
        composed_route_endpoint((63, 5), 1, OverworldPathDirection::Right),
        None
    );
    assert_eq!(parse_vanilla_overworld_level_tile("000").unwrap(), 0x56);
    assert_eq!(parse_vanilla_overworld_level_tile("024").unwrap(), 0x7a);
    assert_eq!(parse_vanilla_overworld_level_tile("101").unwrap(), 0x7b);
    assert_eq!(parse_vanilla_overworld_level_tile("10C").unwrap(), 0x86);
    assert_eq!(vanilla_overworld_level_for_tile(0x56), Some(0x000));
    assert_eq!(vanilla_overworld_level_for_tile(0x86), Some(0x10c));
    assert!(parse_vanilla_overworld_level_tile("1050").is_err());
    assert_eq!(vanilla_overworld_level_for_tile(0x87), None);
}

#[test]
fn warp_pixel_decoders_handle_sentinels_and_packed_coordinates() {
    use super::{OverworldWarpEndpoint, decode_warp_dest_pixel, decode_warp_source_pixel};
    let unused = OverworldWarpEndpoint {
        packed_vertical: 0xffff,
        horizontal_tile: 0xffff,
    };
    assert_eq!(decode_warp_source_pixel(unused), None);
    assert_eq!(decode_warp_dest_pixel(unused), None);
    let invalid_submap = OverworldWarpEndpoint {
        packed_vertical: 0x0700,
        horizontal_tile: 0x0002,
    };
    assert_eq!(decode_warp_source_pixel(invalid_submap), None);
    // Source: submap 3, y tile 5, x tile 9 -> (3, 152, 88).
    let src = OverworldWarpEndpoint {
        packed_vertical: (3 << 8) | 5,
        horizontal_tile: 9,
    };
    assert_eq!(decode_warp_source_pixel(src), Some((3, 152, 88)));
    // Destination: submap 2 (bit 9), y tile 4 (bits 4..8), x tile 7 (bits 4..8) -> (2, 120, 72).
    let dst = OverworldWarpEndpoint {
        packed_vertical: (2 << 9) | (4 << 4),
        horizontal_tile: 7 << 4,
    };
    assert_eq!(decode_warp_dest_pixel(dst), Some((2, 120, 72)));

    // Exact Lunar Magic 3.63 retained transition.tsv bit encodings:
    // record_00: src(0, 7, 0x11) -> (0x0011, 0x0007), dst(2, 0x14, 0x0a) -> (0x04a8, 0x0148)
    let enc_src = super::encode_warp_source_endpoint(0, 7, 0x11).unwrap();
    assert_eq!(enc_src.packed_vertical, 0x0011);
    assert_eq!(enc_src.horizontal_tile, 0x0007);
    assert_eq!(
        decode_warp_source_pixel(enc_src),
        Some((0, 7 * 16 + 8, 0x11 * 16 + 8))
    );

    let enc_dst = super::encode_warp_dest_endpoint(2, 0x14, 0x0a).unwrap();
    assert_eq!(enc_dst.packed_vertical, 0x04a8);
    assert_eq!(enc_dst.horizontal_tile, 0x0148);
    assert_eq!(
        decode_warp_dest_pixel(enc_dst),
        Some((2, 0x14 * 16 + 8, 0x0a * 16 + 8))
    );

    let enc_dst_sub6 = super::encode_warp_dest_endpoint(6, 0x1d, 0x12).unwrap();
    assert_eq!(enc_dst_sub6.packed_vertical, 0x0d28);
    assert_eq!(enc_dst_sub6.horizontal_tile, 0x01d8);
    assert_eq!(super::encode_warp_source_endpoint(7, 0, 0), None);
    assert_eq!(super::encode_warp_dest_endpoint(0, 32, 0), None);
}

#[test]
fn smw_level_name_ascii_codec_round_trips_and_pads_with_blank_glyph() {
    let encoded = super::encode_smw_level_name("Yoshi's Island 1!");
    assert_eq!(encoded.len(), lm_overworld::OverworldLevelName::TILE_COUNT);
    assert_eq!(encoded[0], 24); // 'Y'
    assert_eq!(encoded[5], 0x42); // '\''
    assert_eq!(encoded[15], 0x23); // '1'
    assert_eq!(encoded[16], 0x1a); // '!'
    assert_eq!(encoded[17], 0x1f); // space padding
    assert_eq!(encoded[18], 0x1f);
    assert_eq!(super::decode_smw_level_name(&encoded), "YOSHI'S ISLAND 1!");
}

#[test]
fn layer1_cell_index_and_smw_message_codec_round_trip_cleanly() {
    assert_eq!(super::layer1_cell_index(0, 0), Some(0));
    assert_eq!(super::layer1_cell_index(16, 0), Some(0x100));
    assert_eq!(super::layer1_cell_index(0, 16), Some(0x200));
    assert_eq!(super::layer1_cell_index(32, 0), Some(0x400));
    assert_eq!(super::layer1_cell_index(63, 31), Some(0x7ff));
    assert_eq!(super::layer1_cell_index(64, 0), None);
    assert_eq!(super::layer1_cell_index(0, 32), None);

    let encoded = super::encode_smw_message_text("WELCOME TO\nYOSHI'S ISLAND 1!");
    assert!(!encoded.contains(&0xfe));
    assert_eq!(
        super::decode_smw_message_text(&encoded),
        "WELCOME TO\nYOSHI'S ISLAND 1!"
    );
}
