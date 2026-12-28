use super::*;
use lm_app::{OriginalDialogTextKey, UiTextKey};

#[test]
fn level_canvas_utility_dialogs_use_every_typed_key_without_fixed_english_controls() {
    let source = [
        include_str!("../vanilla_level_editor.rs"),
        include_str!("canvas_interaction.rs"),
        include_str!("rendering.rs"),
        include_str!("sprites_and_bosses.rs"),
    ]
    .join("\n");
    let editor_shell = source
        .split("    pub(crate) fn show(")
        .nth(1)
        .unwrap()
        .split("    fn show_commit_controls(")
        .next()
        .unwrap();
    for literal in [
        "built-in SMW editor\"",
        "label(\"Pristine SMW-US layout detected automatically.\")",
        "\"Hide tools\"",
        "\"Show tools\"",
        "CollapsingHeader::new(\"Level and entrance settings\")",
        "CollapsingHeader::new(\"Screen exits\")",
        "CollapsingHeader::new(\"Layer 1 objects\")",
        "CollapsingHeader::new(\"Enemies and sprites\")",
    ] {
        assert!(
            !editor_shell.contains(literal),
            "fixed-English vanilla editor shell control: {literal}"
        );
    }
    let commit_and_history = source
        .split("    fn show_commit_controls(")
        .nth(1)
        .unwrap()
        .split("    fn show_header_editor(")
        .next()
        .unwrap();
    for literal in [
        "label(\"Layer 1/2 relocation needs one expanded free-space bank.\")",
        "button(\"Expand ROM to 1 MiB\")",
        "Button::new(\"Undo staged edit\")",
        "Button::new(\"Redo staged edit\")",
        "\"ROM has uncommitted level changes\"",
        "\"Level matches the opened ROM\"",
    ] {
        assert!(
            !commit_and_history.contains(literal),
            "fixed-English vanilla commit/history control: {literal}"
        );
    }
    let utility_dialogs = source
        .split("    fn show_zoom_popup(")
        .nth(1)
        .unwrap()
        .split("    fn show_modeless_entity_edit_windows(")
        .next()
        .unwrap();
    for key in ExtendedUiTextKey::ALL
        .into_iter()
        .filter(|key| format!("{key:?}").starts_with("VanillaLevel"))
    {
        assert!(
            source.contains(&format!("ExtendedUiTextKey::{key:?}")),
            "missing vanilla-level utility label {key:?}"
        );
    }
    for literal in [
        "Window::new(\"Zoom\")",
        "button(\"Zoom in\")",
        "button(\"Zoom out\")",
        "Window::new(\"Conditional Direct Map16 Access\")",
        "Window::new(\"Remap Direct Map16 Access\")",
        "Window::new(\"Change Background Map16 Bank\")",
        "Window::new(\"Remap Background Tiles\")",
    ] {
        assert!(
            !utility_dialogs.contains(literal),
            "fixed-English utility-dialog control: {literal}"
        );
    }
    let layer1_actions = source
        .split("    fn object_action_buttons(")
        .nth(1)
        .unwrap()
        .split("    fn stage_direct_map16_rectangle(")
        .next()
        .unwrap();
    for literal in [
        "button(\"Insert after selection\")",
        "Button::new(\"Apply screen jump\")",
        "Button::new(\"Apply screen exit\")",
        "Button::new(\"Apply object fields\")",
        "Button::new(\"Apply raw record\")",
        "Button::new(\"Remove object\")",
        "Button::new(\"Copy\")",
        "button(\"Paste after selection\")",
        "button(\"Paste Map16 rectangle for placement\")",
    ] {
        assert!(
            !layer1_actions.contains(literal),
            "fixed-English placement action: {literal}"
        );
    }
    let object_semantic_editor = source
        .split("    fn object_editor(")
        .nth(1)
        .unwrap()
        .split("    fn object_catalog(")
        .next()
        .unwrap();
    for literal in [
        "format!(\"Object {}\"",
        "label(\"No selected object.\")",
        "label(\"Native screen-exit object\")",
        "label(\"Source screen\")",
        "label(\"Destination / flags\")",
        "label(\"Screen-jump control",
        "label(\"First encoded component\")",
        "label(\"Second encoded component\")",
        "label(\"Advance screen\")",
        "button(\"Zoom out\")",
        "button(\"Zoom in\")",
        "button(\"Default 100%\")",
    ] {
        assert!(
            !object_semantic_editor.contains(literal),
            "fixed-English object-semantic control: {literal}"
        );
    }
    let placement_catalogs = source
        .split("    fn object_catalog(")
        .nth(1)
        .unwrap()
        .split("    fn object_action_buttons(")
        .next()
        .unwrap();
    for literal in [
        "CollapsingHeader::new(\"Add structures and platforms\")",
        "CollapsingHeader::new(\"Add custom OSC object visually\")",
        "CollapsingHeader::new(\"Add blocks, coins, doors, and small objects\")",
        "label(\"Hex filter\")",
        "label(\"Hex/name filter\")",
        "button(\"Clear\")",
        "\"Standard object\".to_owned()",
        "\"Extended object\".to_owned()",
        ".unwrap_or(\"custom object\")",
    ] {
        assert!(
            !placement_catalogs.contains(literal),
            "fixed-English placement-catalog control: {literal}"
        );
    }
    let sprite_catalogs = source
        .split("    fn sprite_list(")
        .nth(1)
        .unwrap()
        .split("    fn choose_standard_sprite(")
        .next()
        .unwrap();
    for literal in [
        "format!(\"Edit existing enemies and sprites ({count})\")",
        "label(\"Choose a picture, then click the canvas",
        "\"Choose an existing sprite…\".to_owned()",
        "label(\"Placement active: click a destination tile",
        "CollapsingHeader::new(\"Raw stream records and control commands\")",
        "label(\"Enemies and sprites stored in this level\")",
        "CollapsingHeader::new(\"Add new enemies and sprites\")",
        "CollapsingHeader::new(\"Add custom enemies and sprites\")",
        "\"Standard sprite\".to_owned()",
    ] {
        assert!(
            !sprite_catalogs.contains(literal),
            "fixed-English sprite-catalog control: {literal}"
        );
    }
    let sprite_actions = source
        .split("    fn sprite_editor_actions(")
        .nth(1)
        .unwrap()
        .split("    fn sprite_catalog(")
        .next()
        .unwrap();
    for literal in [
        "button(\"Stage sprite header\")",
        "button(\"Insert after selection\")",
        "Button::new(\"Replace record\")",
        "Button::new(\"Apply sprite fields\")",
        "Button::new(\"Remove sprite\")",
        "Button::new(\"Copy record\")",
        "button(\"Paste record after selection\")",
    ] {
        assert!(
            !sprite_actions.contains(literal),
            "fixed-English sprite mutation action: {literal}"
        );
    }
    let shared_entity_helpers = source
        .split("fn sprite_save_constraint(")
        .nth(1)
        .unwrap()
        .split("fn set_standard_object_major_tiles(")
        .next()
        .unwrap();
    for literal in [
        "Sprite stream: {original}",
        "Sprite stream cannot be serialized:",
        "small(\"Select an ordinary Layer 2 object",
        "\"Command\"",
        "\"Parameter\"",
        "\"Coordinate A\"",
        "\"Coordinate B\"",
        "label(\"Advance screen\")",
        "small(\"The selected sprite-stream control",
        "label(\"Bytes\")",
        "on_hover_text(\"Complete native record bytes",
        "small(\"The complete command-specific record",
        "CollapsingHeader::new(\"Raw native object record\")",
        "on_hover_text(\"Three to eight hexadecimal bytes",
        "label(\"Authenticated object size\")",
        "label(\"Major-axis tiles\")",
        "label(\"Minor-axis tiles\")",
        "label(\"Horizontal tiles\")",
        "label(\"Vertical tiles\")",
        "label(\"Size\")",
        "label(\"fixed by active tileset handler\")",
    ] {
        assert!(
            !shared_entity_helpers.contains(literal),
            "fixed-English shared entity helper control: {literal}"
        );
    }
    let sprite_semantic_form = source
        .split("    fn sprite_form_controls(")
        .nth(1)
        .unwrap()
        .split("    fn apply_sprite_semantic_fields(")
        .next()
        .unwrap();
    for literal in [
        "\"Sprite memory\"",
        "label(\"Sprite buoyancy 1\")",
        "\"Water/lava interaction\"",
        "label(\"Sprite buoyancy 2\")",
        "\"Water/lava; disable Layer 2/3 interaction\"",
        "label(\"Record bytes\")",
        "\"Sprite number\"",
        "\"Screen\"",
        "\"X\"",
        "\"Y (low 5 bits)\"",
        "\"Extra bits\"",
    ] {
        assert!(
            !sprite_semantic_form.contains(literal),
            "fixed-English sprite-semantic control: {literal}"
        );
    }
    let layer2_editor = source
        .split("    fn show_layer2_object_editor(")
        .nth(1)
        .unwrap()
        .split("    fn apply_layer2_object_result(")
        .next()
        .unwrap();
    for literal in [
        "button(\"Place on canvas\")",
        "button(\"Insert after selection\")",
        "Button::new(\"Apply fields\")",
        "Button::new(\"Apply raw record\")",
        "Button::new(\"Remove object\")",
        "Button::new(\"Copy\")",
        "button(\"Paste after selection\")",
    ] {
        assert!(
            !layer2_editor.contains(literal),
            "fixed-English Layer 2 object action: {literal}"
        );
    }
    let header_editor = source
        .split("    fn show_header_editor(")
        .nth(1)
        .unwrap()
        .split("    fn show_entrance_editor(")
        .next()
        .unwrap();
    for literal in [
        "format!(\"{objects} objects, {sprites} sprite records\")",
        "label(\"Custom music bypass\")",
        "label(\"Custom music track (hex)\")",
        "label(\"Custom time bypass\")",
        "label(\"Custom time (hex)\")",
        "label(\"Force time reset\")",
        "button(\"Stage header changes\")",
        "button(\"Reset staged values\")",
        "Window::new(\"Reset Layer 2 for level mode change?\")",
        "button(\"Reset Layer 2 and stage changes\")",
    ] {
        assert!(
            !header_editor.contains(literal),
            "fixed-English header control: {literal}"
        );
    }
    let entrance_editor = source
        .split("    fn show_entrance_editor(")
        .nth(1)
        .unwrap()
        .split("    fn show_staged_history(")
        .next()
        .unwrap();
    for literal in [
        "collapsing(\"Main entrance\"",
        "label(\"Exact four-plane vanilla SMW entrance record.\")",
        "label(\"Layer 2 original scroll preset\")",
        "label(\"Installed separate midway entrance\")",
        "label(\"Separate-midway runtime is not installed",
        "button(\"Install separate midway runtime\")",
        "button(\"Stage entrance fields\")",
        "button(\"Reset entrance\")",
        "Button::new(\"Commit entrances to ROM\")",
    ] {
        assert!(
            !entrance_editor.contains(literal),
            "fixed-English entrance control: {literal}"
        );
    }
    let exit_table = source
        .split("    fn show_screen_exit_table_editor(")
        .nth(1)
        .unwrap()
        .split("    fn refresh_forms_after_history(")
        .next()
        .unwrap();
    let exit_scan = source
        .split("    fn show_invalid_exit_save_warning(")
        .nth(1)
        .unwrap()
        .split("    fn take_screen_exit_follow_after_save(")
        .next()
        .unwrap();
    for literal in [
        "label(\"The current level is unavailable.\")",
        "label(\"Screen\")",
        "label(\"Present\")",
        "label(\"Destination / flags\")",
        "Button::new(\"Apply all screen exits\")",
        "Button::new(\"Reset screen exits\")",
    ] {
        assert!(
            !exit_table.contains(literal),
            "fixed-English exit-table control: {literal}"
        );
    }
    for literal in [
        "Window::new(\"Scan for Undefined Exits\")",
        "label(\"No undefined exit destinations were found.\")",
        "label(\"Save the level anyway?\")",
        "button(\"Save Anyway\")",
    ] {
        assert!(
            !exit_scan.contains(literal),
            "fixed-English exit-scan control: {literal}"
        );
    }
    let layer2_panel = source
        .split("    fn show_layer2_editor(")
        .nth(1)
        .unwrap()
        .split("    fn show_layer2_object_editor(")
        .next()
        .unwrap();
    for literal in [
        "CollapsingHeader::new(\"Layer 2\")",
        "label(\"Map16 word\")",
        "button(\"Stage selected tile\")",
        "label(\"32×32 background canvas\")",
    ] {
        assert!(
            !layer2_panel.contains(literal),
            "fixed-English Layer 2 control: {literal}"
        );
    }
    let canvas_controls = source
        .split("    fn object_canvas(")
        .nth(1)
        .unwrap()
        .split("    fn canvas_zoom_percent(")
        .next()
        .unwrap();
    for literal in [
        "label(\"Click a canvas tile to place",
        "button(\"Duplicate selected\")",
        "button(\"Delete selected\")",
        "label(\"Canvas tool:\")",
        "label(\"Zoom:\")",
        "label(\"Camera:\")",
        "small_button(\"Reset\")",
        "small_button(\"Entrance\")",
    ] {
        assert!(
            !canvas_controls.contains(literal),
            "fixed-English canvas control: {literal}"
        );
    }
    let save_safety = source
        .split("    fn show_object_placement_save_warning(")
        .nth(1)
        .unwrap()
        .split("    fn resolve_editor_transition_choice(")
        .next()
        .unwrap();
    let exit_follow = source
        .split("    fn show_screen_exit_follow_confirmation(")
        .nth(1)
        .unwrap()
        .split("    fn request_editor_transition(")
        .next()
        .unwrap();
    for literal in [
        "label(\"Exceeding the maximum limit",
        "label(\"Sprite 33 (vertical fireball)",
        "label(\"Save the level anyway?\")",
        "button(\"Save Anyway\")",
        "Window::new(\"Save level to ROM?\")",
        "button(\"Save\")",
        "button(\"Discard\")",
    ] {
        assert!(
            !save_safety.contains(literal),
            "fixed-English save control: {literal}"
        );
    }
    for literal in [
        "Window::new(\"Save level to ROM?\")",
        "button(\"Save\")",
        "button(\"Discard\")",
    ] {
        assert!(
            !exit_follow.contains(literal),
            "fixed-English exit-follow control: {literal}"
        );
    }
    let modeless_editors = source
        .split("    fn show_modeless_entity_edit_windows(")
        .nth(1)
        .unwrap()
        .split("    pub(crate) fn toolbar_zoom_toggle(")
        .next()
        .unwrap();
    for literal in [
        "Window::new(\"Object/Sprite Properties\")",
        "Window::new(\"Edit Manual\")",
        "button(\"Apply properties\")",
        "Button::new(\"Apply properties\")",
        "button(\"Apply complete record\")",
        "label(\"Select one object or sprite",
    ] {
        assert!(
            !modeless_editors.contains(literal),
            "fixed-English modeless-editor control: {literal}"
        );
    }

    let catalog = LocalizationCatalog::new(
        "fr-FR",
        UiTextKey::ALL.map(|key| (key, key.english().to_owned())),
    )
    .unwrap()
    .with_extended_ui_texts([
        (
            ExtendedUiTextKey::VanillaLevelZoomTitle,
            "Agrandissement".into(),
        ),
        (ExtendedUiTextKey::VanillaLevelApply, "Appliquer".into()),
        (ExtendedUiTextKey::VanillaLevelCancel, "Annuler".into()),
    ])
    .unwrap();
    assert_eq!(
        vanilla_text(Some(&catalog), ExtendedUiTextKey::VanillaLevelZoomTitle),
        "Agrandissement"
    );
    assert_eq!(
        vanilla_text(Some(&catalog), ExtendedUiTextKey::VanillaLevelApply),
        "Appliquer"
    );
    assert_eq!(
        vanilla_text(None, ExtendedUiTextKey::VanillaLevelCancel),
        "Cancel"
    );
    assert_eq!(
        vanilla_text(None, ExtendedUiTextKey::VanillaLevelSpriteTokenFormat)
            .replace("{index}", "7"),
        "Sprite token 7"
    );
    assert_eq!(
        vanilla_text(None, ExtendedUiTextKey::VanillaLevelHeaderCountsFormat)
            .replace("{objects}", "3")
            .replace("{sprites}", "5"),
        "3 objects, 5 sprite records"
    );
    assert_eq!(
        vanilla_text(None, ExtendedUiTextKey::VanillaLevelResetLayer2Format)
            .replace("{source}", "00")
            .replace("{target}", "01"),
        "Changing level mode $00 to $01 switches Layer 2 storage formats."
    );
}

#[test]
fn level_save_warning_titles_use_authenticated_general_option_controls() {
    let controls = [
        (ORIGINAL_SCAN_EXITS_CONTROL_ID, "Analyser les sorties"),
        (ORIGINAL_COUNT_SPRITES_CONTROL_ID, "Compter les sprites"),
        (
            ORIGINAL_OBJECT_PLACEMENT_CONTROL_ID,
            "Vérifier le placement des objets",
        ),
        (
            ORIGINAL_VERTICAL_FIREBALL_CONTROL_ID,
            "Vérifier la flottabilité des boules de feu",
        ),
    ];
    let catalog = LocalizationCatalog::new(
        "fr-FR",
        UiTextKey::ALL.map(|key| (key, key.english().to_owned())),
    )
    .unwrap()
    .with_original_dialog_texts(controls.map(|(control_id, text)| {
        (
            OriginalDialogTextKey {
                dialog_id: ORIGINAL_GENERAL_OPTIONS_DIALOG_ID,
                item_index: 0,
                control_id,
            },
            text.to_owned(),
        )
    }))
    .unwrap();

    for (control_id, expected) in controls {
        assert_eq!(
            original_general_option_text(Some(&catalog), control_id, "fallback"),
            expected
        );
    }
    assert_eq!(
        original_general_option_text(None, ORIGINAL_SCAN_EXITS_CONTROL_ID, "fallback"),
        "fallback"
    );
}

#[test]
fn authenticated_unreferenced_vanilla_address_opens_as_layer1_only() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor
        .open_layer1_from_pc_address(&app, 0x30263, None)
        .unwrap();

    assert_eq!(editor.raw_layer1_pc_address, Some(0x30263));
    assert_eq!(editor.key.unwrap().level, 0x105);
    assert_eq!(
        editor.key.unwrap().revision,
        app.controller_snapshot().unwrap().revision
    );
    let controller = editor.controller.as_ref().unwrap();
    assert_eq!(controller.level().number, 0x105);
    assert!(controller.layer1_is_modified());
    assert!(!controller.level().layer1.objects.records.is_empty());
    assert!(!controller.sprites_are_modified());
    assert!(controller.layer2().is_none());
    assert!(editor.entrance_controller.is_none());
    assert!(editor.secondary_exits.is_none());
    assert!(!editor.shared_vanilla_background);
}

#[test]
fn object_and_sprite_catalog_presentation_state_is_independent() {
    let mut editor = VanillaLevelEditor::default();
    assert!(editor.object_catalog_preview_icons.unwrap_or(true));
    assert!(!editor.object_catalog_compatible_only.unwrap_or(false));
    assert!(!editor.object_catalog_vertical_layout.unwrap_or(false));
    assert!(editor.object_catalog_preview_area.unwrap_or(true));
    assert_eq!(editor.object_catalog_preview_zoom.unwrap_or(100), 100);
    assert!(editor.sprite_catalog_preview_icons.unwrap_or(true));
    assert!(!editor.sprite_catalog_compatible_only.unwrap_or(false));
    assert!(!editor.sprite_catalog_vertical_layout.unwrap_or(false));
    assert!(editor.sprite_catalog_preview_area.unwrap_or(true));
    assert_eq!(editor.sprite_catalog_preview_zoom.unwrap_or(100), 100);

    editor.object_catalog_preview_icons = Some(false);
    editor.object_catalog_compatible_only = Some(true);
    editor.object_catalog_vertical_layout = Some(true);
    editor.object_catalog_preview_area = Some(false);
    editor.object_catalog_preview_zoom = Some(600);
    assert!(!editor.object_catalog_preview_icons.unwrap_or(true));
    assert!(editor.object_catalog_compatible_only.unwrap_or(false));
    assert!(editor.object_catalog_vertical_layout.unwrap_or(false));
    assert!(!editor.object_catalog_preview_area.unwrap_or(true));
    assert_eq!(editor.object_catalog_preview_zoom.unwrap_or(100), 600);
    assert!(editor.sprite_catalog_preview_icons.unwrap_or(true));
    assert!(!editor.sprite_catalog_compatible_only.unwrap_or(false));
    assert!(!editor.sprite_catalog_vertical_layout.unwrap_or(false));
    assert!(editor.sprite_catalog_preview_area.unwrap_or(true));
    assert_eq!(editor.sprite_catalog_preview_zoom.unwrap_or(100), 100);
}

#[test]
fn conditional_direct_map16_command_filters_mixed_selection_and_undoes_once() {
    let bytes = crate::test_support::pristine_smw_us_rom_bytes();
    let mut app = AppState::default();
    app.load_rom(bytes).unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x105,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    let direct = ObjectRecord::direct_map16_rectangle(0x120, 2, 1).unwrap();
    editor
        .controller
        .as_mut()
        .unwrap()
        .apply_edits(&[NativeLevelEdit::Objects(vec![ObjectEdit::Replace {
            index: 0,
            record: direct.clone(),
        }])])
        .unwrap();
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Layer1Object);
    editor.selected_object = 0;
    editor.selected_object_group = vec![0, 1];
    editor.toolbar_edit_conditional_direct_map16();
    let mut form = editor.conditional_direct_map16_form.take().unwrap();
    form.flag = "25".into();
    form.always_show = true;
    assert_eq!(
        editor.apply_conditional_direct_map16_form(&form).unwrap(),
        1
    );
    let record = &editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .records[0];
    assert_eq!(
        record.direct_map16_condition(),
        Some(lm_level::DirectMap16Condition {
            flag: 0x25,
            always_show: true
        })
    );
    assert!(editor.controller.as_mut().unwrap().undo());
    assert_eq!(
        editor
            .controller
            .as_ref()
            .unwrap()
            .level()
            .layer1
            .objects
            .records[0],
        direct
    );

    editor.canvas_entity_selection = Some(CanvasEntitySelection::Sprite);
    editor.toolbar_edit_conditional_direct_map16();
    assert!(
        editor
            .error
            .as_deref()
            .unwrap()
            .contains("cannot be applied to sprites")
    );
    assert!(editor.conditional_direct_map16_form.is_none());
}

#[test]
fn properties_toggles_while_repeated_manual_requests_keep_the_dialog_open() {
    let mut editor = VanillaLevelEditor::default();
    assert!(!editor.properties_window_open);
    assert!(!editor.manual_edit_dialog_open);
    editor.toolbar_toggle_properties_window();
    assert!(editor.properties_window_open);
    assert!(!editor.manual_edit_dialog_open);
    editor.toolbar_open_manual_edit_dialog();
    assert!(editor.properties_window_open);
    assert!(editor.manual_edit_dialog_open);
    editor.toolbar_toggle_properties_window();
    assert!(!editor.properties_window_open);
    assert!(editor.manual_edit_dialog_open);
    editor.toolbar_open_manual_edit_dialog();
    assert!(editor.manual_edit_dialog_open);
}

#[test]
fn modeless_properties_and_manual_dialog_render_without_an_entity_selection() {
    let context = egui::Context::default();
    let mut editor = VanillaLevelEditor {
        properties_window_open: true,
        manual_edit_dialog_open: true,
        ..VanillaLevelEditor::default()
    };
    let _ = context.run(egui::RawInput::default(), |context| {
        egui::CentralPanel::default().show(context, |_ui| {
            editor.show_modeless_entity_edit_windows(context, None);
        });
    });
    assert!(editor.properties_window_open);
    assert!(editor.manual_edit_dialog_open);
}

#[test]
fn catalog_preview_zoom_matches_recovered_presets_bounds_and_canvas_size() {
    assert_eq!(CATALOG_PREVIEW_ZOOM_MENU, [100, 200, 300, 400, 600, 800]);
    assert_eq!(change_catalog_preview_zoom(100, -100), 100);
    assert_eq!(change_catalog_preview_zoom(100, 100), 200);
    assert_eq!(change_catalog_preview_zoom(4_950, 100), 5_000);
    assert_eq!(change_catalog_preview_zoom(5_000, 100), 5_000);
    assert_eq!(catalog_preview_side(100), 256.0);
    assert_eq!(catalog_preview_side(200), 512.0);
    assert_eq!(catalog_preview_side(5_000), 12_800.0);
}

#[test]
fn object_graphics_filters_are_gated_and_require_loaded_assets() {
    let commands = vec![0x01, 0x39];
    assert_eq!(
        filter_standard_object_catalog_for_graphics(
            commands.clone(),
            false,
            0,
            1,
            Some([0, 1, 2, 0x15]),
        ),
        commands
    );
    assert_eq!(
        filter_standard_object_catalog_for_graphics(commands.clone(), true, 0, 1, None,),
        commands
    );
    assert_eq!(
        filter_standard_object_catalog_for_graphics(commands, true, 0, 1, Some([0, 1, 2, 0x15]),),
        vec![0x01]
    );

    let selectors = vec![0x04, 0x7f];
    assert_eq!(
        filter_extended_object_catalog_for_graphics(
            selectors.clone(),
            false,
            4,
            Some([0, 1, 2, 0x1a]),
        ),
        selectors
    );
    assert_eq!(
        filter_extended_object_catalog_for_graphics(selectors, true, 4, Some([0, 1, 2, 0x1a]),),
        vec![0x04]
    );
}

#[test]
fn standard_sprite_graphics_filter_is_gated_and_requires_loaded_assets() {
    let ids = vec![0x00, 0x0d, 0x1b];
    assert_eq!(
        filter_standard_sprite_catalog_for_graphics(ids.clone(), false, 0, Some([0, 1, 2, 3])),
        ids
    );
    assert_eq!(
        filter_standard_sprite_catalog_for_graphics(ids.clone(), true, 0, None),
        ids
    );
    assert_eq!(
        filter_standard_sprite_catalog_for_graphics(ids, true, 0, Some([0, 1, 7, 2])),
        vec![0x00, 0x0d]
    );
}

#[test]
fn staged_level_edit_rebases_across_expansion_then_commits_and_reopens() {
    let source = crate::test_support::pristine_smw_us_rom_bytes();
    let mut app = AppState::default();
    app.load_rom(source).unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut controller = LevelController::decode(
        &snapshot,
        lm_profile::smw_us_v1_vanilla_level_layout(),
        &SpriteLengthTable::standard(),
    )
    .unwrap();
    let baseline = controller.level().layer1.objects.records.len();
    let record = controller.level().layer1.objects.records[1].clone();
    let sprite_baseline = controller.level().sprites.tokens.len();
    let sprite = controller.level().sprites.tokens[1].clone();
    controller
        .apply_edits(&[
            NativeLevelEdit::Objects(vec![ObjectEdit::Insert {
                index: baseline,
                record,
            }]),
            NativeLevelEdit::InsertSprite {
                index: sprite_baseline,
                token: sprite,
            },
        ])
        .unwrap();
    let expected = controller.level().clone();

    app.dispatch(Command::ExpandRom(RomExpansionCommand {
        expected_revision: snapshot.revision,
        mapper: Mapper::LoRom,
        target_logical_len: 0x10_0000,
        fill: 0xff,
        checksum_field: 0x7fdc,
    }))
    .unwrap();
    let expanded = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor {
        pending_expansion_commit: Some(controller),
        ..VanillaLevelEditor::default()
    };
    let commit = editor
        .take_pending_expansion_commit(&expanded)
        .unwrap()
        .expect("expanded ROM should produce the pending level commit");
    assert!(editor.pending_expansion_commit.is_none());
    app.dispatch(commit).unwrap();

    if let Ok(path) = std::env::var("LM_NATIVE_EXPANSION_ARTIFACT") {
        std::fs::write(path, app.project().unwrap().save_snapshot()).unwrap();
    }

    let reopened = app.controller_snapshot().unwrap();
    let reopened = LevelController::decode(
        &reopened,
        lm_profile::smw_us_v1_vanilla_level_layout(),
        &SpriteLengthTable::standard(),
    )
    .unwrap();
    assert_eq!(reopened.level(), &expected);
    assert_eq!(reopened.level().layer1.objects.records.len(), baseline + 1);
    assert_eq!(reopened.level().sprites.tokens.len(), sprite_baseline + 1);
    assert_eq!(app.project().unwrap().rom.logical_len(), 0x10_0000);

    // Exercise the same boundary as a user closing the editor and reopening the file. A
    // controller decoded from the live project is not sufficient evidence that the bytes
    // written by Save/Save As contain the staged edits.
    let saved_rom = app.project().unwrap().save_snapshot();
    let mut disk_reopen = AppState::default();
    disk_reopen.load_rom(saved_rom).unwrap();
    disk_reopen.dispatch(Command::SelectLevel(0x105)).unwrap();
    let disk_snapshot = disk_reopen.controller_snapshot().unwrap();
    let disk_level = LevelController::decode(
        &disk_snapshot,
        lm_profile::smw_us_v1_vanilla_level_layout(),
        &SpriteLengthTable::standard(),
    )
    .unwrap();
    assert_eq!(disk_level.level(), &expected);
    assert!(
        disk_reopen
            .project()
            .unwrap()
            .identity
            .as_ref()
            .unwrap()
            .checksum_matches()
    );
}

#[test]
fn staged_level_transition_prompt_saves_discards_or_cancels_without_losing_intent() {
    fn staged_editor() -> (AppState, VanillaLevelEditor) {
        let mut app = AppState::default();
        app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
            .unwrap();
        app.dispatch(Command::SelectLevel(0x105)).unwrap();
        let snapshot = app.controller_snapshot().unwrap();
        let mut controller = LevelController::decode(
            &snapshot,
            lm_profile::smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .unwrap();
        let header = controller.level().sprites.header ^ 1;
        controller
            .apply_edits(&[NativeLevelEdit::SetSpriteHeader(header)])
            .unwrap();
        (
            app,
            VanillaLevelEditor {
                controller: Some(controller),
                auto_set_screens: Some(false),
                scan_exits_on_save: Some(false),
                count_sprites_on_save: Some(false),
                check_object_placement_on_save: Some(false),
                ..VanillaLevelEditor::default()
            },
        )
    }

    let transition = Command::SelectLevel(0x106);

    let (app, mut cancel) = staged_editor();
    let snapshot = app.controller_snapshot().unwrap();
    assert!(cancel.request_save_prompt_transition(transition.clone()));
    assert_eq!(
        cancel.resolve_editor_transition_choice(Some(2), &snapshot, None),
        None
    );
    assert!(cancel.controller.as_ref().unwrap().is_modified());
    assert!(cancel.editor_transition_prompt.is_none());

    let (app, mut discard) = staged_editor();
    let snapshot = app.controller_snapshot().unwrap();
    assert!(discard.request_save_prompt_transition(transition.clone()));
    assert_eq!(
        discard.resolve_editor_transition_choice(Some(1), &snapshot, None),
        Some(transition.clone())
    );
    assert!(!discard.request_save_prompt_transition(transition.clone()));

    let (mut app, mut save) = staged_editor();
    let snapshot = app.controller_snapshot().unwrap();
    assert!(save.request_save_prompt_transition(transition.clone()));
    let commit = save
        .resolve_editor_transition_choice(Some(0), &snapshot, None)
        .expect("Save must emit the staged level commit");
    app.dispatch(commit).unwrap();
    let saved = app.controller_snapshot().unwrap();
    assert_eq!(
        save.take_editor_transition_after_save(&saved),
        Some(transition.clone())
    );
    assert!(!save.request_save_prompt_transition(transition));
}

#[test]
fn save_as_auto_confirms_staged_level_through_the_checked_commit_path() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut controller = LevelController::decode(
        &snapshot,
        lm_profile::smw_us_v1_vanilla_level_layout(),
        &SpriteLengthTable::standard(),
    )
    .unwrap();
    controller
        .apply_edits(&[NativeLevelEdit::SetSpriteHeader(
            controller.level().sprites.header ^ 1,
        )])
        .unwrap();
    let transition = Command::SaveAs;
    let mut editor = VanillaLevelEditor {
        controller: Some(controller),
        auto_set_screens: Some(false),
        scan_exits_on_save: Some(false),
        count_sprites_on_save: Some(false),
        check_object_placement_on_save: Some(false),
        ..VanillaLevelEditor::default()
    };
    assert!(editor.request_save_prompt_transition(transition.clone()));
    editor.auto_confirm_pending_transition_save();
    let commit = editor
        .show_editor_transition_confirmation(&egui::Context::default(), None, &snapshot, None)
        .expect("gesture auto-save must emit the ordinary checked level commit");
    assert!(!editor.auto_confirm_editor_transition_save);
    app.dispatch(commit).unwrap();
    assert_eq!(
        editor.take_editor_transition_after_save(&app.controller_snapshot().unwrap()),
        Some(transition)
    );
}

#[test]
fn auto_screen_save_recomputes_visible_extent_while_disabled_mode_preserves_header() {
    for (auto_set_screens, expected_manual) in [(true, false), (false, true)] {
        let mut app = AppState::default();
        app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
            .unwrap();
        app.dispatch(Command::SelectLevel(0x105)).unwrap();
        let pristine = app.controller_snapshot().unwrap();
        app.dispatch(Command::ExpandRom(RomExpansionCommand {
            expected_revision: pristine.revision,
            mapper: Mapper::LoRom,
            target_logical_len: 0x10_0000,
            fill: 0xff,
            checksum_field: 0x7fdc,
        }))
        .unwrap();
        let expanded = app.controller_snapshot().unwrap();
        let mut controller = LevelController::decode(
            &expanded,
            lm_profile::smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .unwrap();
        let automatic_last_screen = native_level_screen_count(
            &controller.level().layer1.objects,
            &controller.level().sprites,
            LevelScreenExtentMode::Auto,
        ) - 1;
        let manual_last_screen = if automatic_last_screen == 31 { 30 } else { 31 };
        controller
            .apply_edits(
                &[NativeLevelEdit::LegacyHeader(LegacyHeaderEdit::LastScreen(
                    manual_last_screen,
                ))],
            )
            .unwrap();

        let command =
            prepare_commit_with_auto_screen(&controller, &expanded, auto_set_screens).unwrap();
        app.dispatch(command).unwrap();
        let reopened = LevelController::decode(
            &app.controller_snapshot().unwrap(),
            lm_profile::smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .unwrap();
        assert_eq!(
            reopened.level().layer1.header.last_screen(),
            if expected_manual {
                manual_last_screen
            } else {
                automatic_last_screen
            }
        );
    }
}

#[test]
fn deferred_vram_option_installs_map16_prerequisite_and_normal_vram_atomically() {
    let mut app = AppState::default();
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rom_bytes = std::fs::read(root.join("Super Mario World (USA).sfc"))
        .unwrap_or_else(|_| crate::test_support::pristine_smw_us_rom_bytes());
    app.load_rom(rom_bytes).unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let controller = LevelController::decode(
        &snapshot,
        lm_profile::smw_us_v1_vanilla_level_layout(),
        &SpriteLengthTable::standard(),
    )
    .unwrap();
    assert!(!controller.is_modified());

    let level_save = prepare_commit(&controller, &snapshot).unwrap();
    let combined = crate::vram_patch_options_dialog::prepare_level_save_command(
        &snapshot,
        crate::vram_patch_options_dialog::VramPatchSelection::Normal,
        level_save,
    )
    .unwrap();
    app.dispatch(combined).unwrap();
    let reopened =
        lm_rom::RomImage::from_bytes(app.controller_snapshot().unwrap().rom_bytes).unwrap();
    assert!(matches!(
        lm_profile::detect_smw_us_v1_vram_patch(&reopened).unwrap(),
        lm_profile::SmwUsV1VramPatchState::Installed {
            version: 1,
            generation: 0x0115,
            requires_replacement: false,
            ..
        }
    ));
    assert_ne!(reopened.read(0x03_7540, 4).unwrap(), &[0xff; 4]);
    assert_ne!(reopened.read(0x07_7d00, 4).unwrap(), &[0xff; 4]);
    app.dispatch(Command::Undo).unwrap();
    assert_eq!(
        app.controller_snapshot().unwrap().rom_bytes,
        snapshot.rom_bytes
    );
}

#[test]
fn horizontal_sprite_preview_rect_wraps_to_the_following_screen() {
    let canvas = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(2048.0, 432.0));
    let part = egui::Rect::from_min_size(egui::pos2(1773.0, 453.0), egui::vec2(16.0, 16.0));
    assert_eq!(
        wrap_horizontal_sprite_preview_rect(part, canvas, 16.0, false).min,
        egui::pos2(2029.0, 21.0)
    );
    assert_eq!(
        wrap_horizontal_sprite_preview_rect(part, canvas, 16.0, true),
        part
    );
}

#[test]
fn level_mode_confirmation_is_required_only_across_loaded_layer2_storage_classes() {
    assert!(mode_change_resets_layer2(2, 0, true));
    assert!(mode_change_resets_layer2(0, 1, true));
    assert!(!mode_change_resets_layer2(0, 10, true));
    assert!(!mode_change_resets_layer2(2, 3, true));
    assert!(!mode_change_resets_layer2(2, 0, false));
}

fn prepare_lunar_magic_restore_files(root: &std::path::Path, directory: &std::path::Path) {
    let restore = directory.join("sysLMRestore");
    std::fs::create_dir(&restore).unwrap();
    std::fs::copy(
        root.join("sysLMRestore/smwOrig.smc"),
        restore.join("smwOrig.smc"),
    )
    .unwrap();
    std::fs::copy(
        root.join("sysLMRestore/Super Mario World (USA).lrp"),
        restore.join("Super Mario World (USA).lrp"),
    )
    .unwrap();
}

fn export_level_with_lunar_magic(
    root: &std::path::Path,
    rom_path: &std::path::Path,
    mwl_path: &std::path::Path,
    level: u16,
) {
    let wine_path = |path: &std::path::Path| {
        let rendered = path.display().to_string().replace('/', r"\");
        format!(r"Z:\{}", rendered.trim_start_matches('\\'))
    };
    let executable = root.join("lm363/Lunar Magic.exe");
    assert!(executable.is_file(), "missing {}", executable.display());
    let output = std::process::Command::new("wine")
        .env("WINEDEBUG", "-all")
        .arg(executable)
        .arg("-ExportLevel")
        .arg(wine_path(rom_path))
        .arg(wine_path(mwl_path))
        .arg(format!("{level:03X}"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "Lunar Magic export stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn resize_test_placement() -> lm_level::NativeObjectPlacement {
    lm_level::NativeObjectPlacement {
        record_index: 0,
        screen: 0,
        major: 10,
        minor: 3,
        major_span: 2,
        minor_span: 2,
    }
}

#[test]
fn hidden_canvas_domains_reject_their_placement_tools() {
    let visibility = crate::application::LevelViewVisibility {
        layer1: false,
        layer2: true,
        layer3: false,
        sprites: false,
        tile_grid: false,
        surface_outline: false,
        line_guide_outline: false,
        screen_overlay: crate::application::LevelScreenOverlay::None,
    };
    assert!(!placement_mode_visible(
        CanvasPlacementMode::Object,
        visibility
    ));
    assert!(!placement_mode_visible(
        CanvasPlacementMode::Sprite,
        visibility
    ));
    assert!(placement_mode_visible(
        CanvasPlacementMode::Layer2Object,
        visibility
    ));
    assert!(placement_mode_visible(
        CanvasPlacementMode::Layer2Tile,
        visibility
    ));
    assert!(placement_press_accepted(
        true,
        Some(CanvasPlacementMode::Layer2Object),
        visibility
    ));
    assert!(!placement_press_accepted(
        false,
        Some(CanvasPlacementMode::Layer2Object),
        visibility
    ));
    assert!(!placement_press_accepted(
        true,
        Some(CanvasPlacementMode::Object),
        visibility
    ));
}

#[test]
fn authenticated_add_object_and_sprite_toolbar_routes_select_the_integrated_placer() {
    let mut editor = VanillaLevelEditor {
        tools_panel_visible: Some(false),
        error: Some("old error".into()),
        ..VanillaLevelEditor::default()
    };
    editor.toolbar_place_object();
    assert_eq!(editor.tools_panel_visible, Some(true));
    assert_eq!(editor.placement_mode, Some(CanvasPlacementMode::Object));
    assert_eq!(editor.error, None);

    editor.tools_panel_visible = Some(false);
    editor.error = Some("old error".into());
    editor.toolbar_place_sprite();
    assert_eq!(editor.tools_panel_visible, Some(true));
    assert_eq!(editor.placement_mode, Some(CanvasPlacementMode::Sprite));
    assert_eq!(editor.error, None);

    editor.canvas_entity_selection = Some(CanvasEntitySelection::Sprite);
    editor.selected_sprite_group = vec![1, 2];
    editor.dragging_sprite = Some(1);
    editor.toolbar_escape();
    assert_eq!(editor.placement_mode, None);
    assert_eq!(editor.canvas_entity_selection, None);
    assert!(editor.selected_sprite_group.is_empty());
    assert_eq!(editor.dragging_sprite, None);
}

#[test]
fn activating_pan_clears_every_canvas_selection_without_editing_entities() {
    let mut editor = VanillaLevelEditor {
        placement_mode: Some(CanvasPlacementMode::Object),
        canvas_entity_selection: Some(CanvasEntitySelection::Sprite),
        selected_object_group: vec![1, 2],
        selected_layer2_object_group: vec![3],
        selected_sprite_group: vec![4, 5],
        dragging_object: Some(1),
        dragging_layer2_object: Some(3),
        dragging_sprite: Some(4),
        resizing_object: Some(2),
        resizing_layer2_object: Some(3),
        ..VanillaLevelEditor::default()
    };

    editor.activate_canvas_pan_tool();

    assert!(editor.canvas_pan_mode);
    assert_eq!(editor.placement_mode, None);
    assert_eq!(editor.canvas_entity_selection, None);
    assert!(editor.selected_object_group.is_empty());
    assert!(editor.selected_layer2_object_group.is_empty());
    assert!(editor.selected_sprite_group.is_empty());
    assert_eq!(editor.dragging_object, None);
    assert_eq!(editor.dragging_layer2_object, None);
    assert_eq!(editor.dragging_sprite, None);
    assert_eq!(editor.resizing_object, None);
    assert_eq!(editor.resizing_layer2_object, None);
}

#[test]
fn authenticated_insert_route_reuses_last_native_canvas_cell_for_objects_and_sprites() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x105,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    editor.canvas_geometry = Some(LevelCanvasGeometry {
        rect: egui::Rect::from_min_size(egui::pos2(40.0, 60.0), egui::vec2(8192.0, 432.0)),
        cell: 16.0,
        major_tiles: 512,
        minor_tiles: 27,
        vertical: false,
    });

    let object = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .records[1]
        .clone();
    editor.object_form = ObjectForm::from_record(&object);
    editor.object_placement_template = Some(object);
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Layer1Object);
    editor.last_canvas_native_position = Some((20, 5));
    let objects_before = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .native_placements()
        .len();
    editor.toolbar_insert_at_pointer(&egui::Context::default());
    let object_placements = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .native_placements();
    assert_eq!(object_placements.len(), objects_before + 1);
    assert!(object_placements.iter().any(|placement| {
        placement.record_index == editor.selected_object
            && placement.major == 20
            && placement.minor == 5
    }));
    assert!(editor.controller.as_mut().unwrap().undo());

    let sprite_index = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .sprites
        .tokens
        .iter()
        .position(|token| matches!(token, SpriteToken::Record(_)))
        .unwrap();
    let sprite = editor.controller.as_ref().unwrap().level().sprites.tokens[sprite_index].clone();
    let header = editor.controller.as_ref().unwrap().level().sprites.header;
    editor.sprite_form = SpriteForm::from_token(header, Some(&sprite));
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Sprite);
    editor.last_canvas_native_position = Some((22, 6));
    let sprites_before = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .sprites
        .tokens
        .len();
    editor.toolbar_insert_at_pointer(&egui::Context::default());
    let sprite_placements = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .sprites
        .native_placements();
    assert_eq!(
        editor
            .controller
            .as_ref()
            .unwrap()
            .level()
            .sprites
            .tokens
            .len(),
        sprites_before + 1
    );
    assert!(sprite_placements.iter().any(|placement| {
        placement.token_index == editor.selected_sprite
            && placement.major == 22
            && placement.minor == 6
    }));

    app.dispatch(prepare_commit(editor.controller.as_ref().unwrap(), &snapshot).unwrap())
        .unwrap();
    let reopened = app
        .project()
        .unwrap()
        .load_level_slot(
            0x105,
            lm_profile::smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .unwrap();
    assert!(
        reopened
            .sprites
            .native_placements()
            .iter()
            .any(|placement| { placement.major == 22 && placement.minor == 6 })
    );
    app.dispatch(Command::Undo).unwrap();
    let restored = app
        .project()
        .unwrap()
        .load_level_slot(
            0x105,
            lm_profile::smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .unwrap();
    assert_eq!(restored.sprites.tokens.len(), sprites_before);

    editor.last_canvas_native_position = None;
    editor.error = None;
    editor.toolbar_insert_at_pointer(&egui::Context::default());
    assert_eq!(
        editor.error.as_deref(),
        Some("Insert requires a pointer position on the level canvas")
    );
}

#[test]
fn authenticated_level_editor_commands_reopen_the_matching_integrated_tool_panel() {
    let mut editor = VanillaLevelEditor {
        tools_panel_visible: Some(false),
        ..VanillaLevelEditor::default()
    };
    for (generation, panel) in [
        (1, LevelToolPanel::Layer2),
        (1, LevelToolPanel::Sprites),
        (1, LevelToolPanel::Settings),
        (1, LevelToolPanel::ScreenExits),
        (2, LevelToolPanel::Layer2),
    ] {
        editor.toolbar_open_tool_panel(panel);
        assert_eq!(editor.tools_panel_visible, Some(true));
        assert_eq!(editor.requested_tool_panel, Some(panel));
        assert_eq!(editor.tool_panel_generations[panel.index()], generation);
        editor.tools_panel_visible = Some(false);
    }
}

#[test]
fn map16_screen_variants_follow_the_level_major_axis() {
    assert_eq!(map16_screen_variant(0, 63, false), 0);
    assert_eq!(map16_screen_variant(15, 63, false), 0);
    assert_eq!(map16_screen_variant(16, 63, false), 1);
    assert_eq!(map16_screen_variant(63, 0, false), 3);
    assert_eq!(map16_screen_variant(64, 0, false), 0);

    assert_eq!(map16_screen_variant(63, 0, true), 0);
    assert_eq!(map16_screen_variant(63, 15, true), 0);
    assert_eq!(map16_screen_variant(63, 16, true), 1);
    assert_eq!(map16_screen_variant(0, 63, true), 3);
    assert_eq!(map16_screen_variant(0, 64, true), 0);
}

#[test]
fn translucent_map16_tint_is_underground_family_specific() {
    let translucent = egui::Color32::from_rgba_premultiplied(127, 127, 127, 128);
    assert_eq!(vanilla_map16_atlas_tint(4, 0x027), translucent);
    assert_eq!(vanilla_map16_atlas_tint(4, 0x02a), translucent);

    assert_eq!(vanilla_map16_atlas_tint(0, 0x028), egui::Color32::WHITE);
    assert_eq!(vanilla_map16_atlas_tint(4, 0x026), egui::Color32::WHITE);
    assert_eq!(vanilla_map16_atlas_tint(4, 0x02b), egui::Color32::WHITE);
}

#[test]
fn canvas_resize_encodes_both_axes_in_horizontal_and_vertical_levels() {
    let record = ObjectRecord::new(vec![0x00, 0x10, 0x00]).unwrap();
    let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(256.0, 256.0));
    let horizontal = resized_standard_object_parameter_at_canvas_position(
        &record,
        resize_test_placement(),
        lm_render::StandardObjectResizeModel::ParameterNibbles,
        egui::pos2(14.5 * 16.0, 7.5 * 16.0),
        canvas,
        16.0,
        false,
    )
    .unwrap();
    let vertical = resized_standard_object_parameter_at_canvas_position(
        &record,
        resize_test_placement(),
        lm_render::StandardObjectResizeModel::ParameterNibbles,
        egui::pos2(7.5 * 16.0, 14.5 * 16.0),
        canvas,
        16.0,
        true,
    )
    .unwrap();
    assert_eq!(horizontal, 0x44);
    assert_eq!(vertical, 0x44);
}

#[test]
fn canvas_resize_preserves_fixed_axis_bits_and_rejects_invalid_drags() {
    let record = ObjectRecord::new(vec![0x00, 0x10, 0xa3]).unwrap();
    let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(256.0, 256.0));
    let major = resized_standard_object_parameter_at_canvas_position(
        &record,
        resize_test_placement(),
        lm_render::StandardObjectResizeModel::MajorNibble,
        egui::pos2(14.5 * 16.0, 2.5 * 16.0),
        canvas,
        16.0,
        false,
    )
    .unwrap();
    let minor = resized_standard_object_parameter_at_canvas_position(
        &record,
        resize_test_placement(),
        lm_render::StandardObjectResizeModel::MinorNibble {
            fixed_major_tiles: 1,
        },
        egui::pos2(10.5 * 16.0, 7.5 * 16.0),
        canvas,
        16.0,
        false,
    )
    .unwrap();
    let minor_with_ignored_major_position = resized_standard_object_parameter_at_canvas_position(
        &record,
        resize_test_placement(),
        lm_render::StandardObjectResizeModel::MinorNibble {
            fixed_major_tiles: 1,
        },
        egui::pos2(9.5 * 16.0, 7.5 * 16.0),
        canvas,
        16.0,
        false,
    )
    .unwrap();
    assert_eq!(major, 0x43);
    assert_eq!(minor, 0xa4);
    assert_eq!(minor_with_ignored_major_position, 0xa4);
    assert!(
        resized_standard_object_parameter_at_canvas_position(
            &record,
            resize_test_placement(),
            lm_render::StandardObjectResizeModel::MajorNibble,
            egui::pos2(9.5 * 16.0, 3.5 * 16.0),
            canvas,
            16.0,
            false,
        )
        .is_err()
    );
    assert!(
        resized_standard_object_parameter_at_canvas_position(
            &record,
            resize_test_placement(),
            lm_render::StandardObjectResizeModel::Fixed,
            egui::pos2(10.5 * 16.0, 3.5 * 16.0),
            canvas,
            16.0,
            false,
        )
        .is_err()
    );
}

#[test]
fn extended_command27_canvas_resize_uses_physical_axes_in_both_level_orientations() {
    let record = ObjectRecord::new(vec![0x40, 0x70, 0x84, 0xc3, 0xaa, 0xbb, 0x06, 0xdd]).unwrap();
    let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(512.0, 512.0));
    let horizontal = resized_standard_object_record_at_canvas_position(
        &record,
        resize_test_placement(),
        lm_render::StandardObjectResizeModel::ExtendedCommand27Axes,
        egui::pos2(14.5 * 16.0, 8.5 * 16.0),
        canvas,
        16.0,
        false,
    )
    .unwrap();
    let vertical = resized_standard_object_record_at_canvas_position(
        &record,
        resize_test_placement(),
        lm_render::StandardObjectResizeModel::ExtendedCommand27Axes,
        egui::pos2(7.5 * 16.0, 15.5 * 16.0),
        canvas,
        16.0,
        true,
    )
    .unwrap();
    assert_eq!(horizontal.extended_command27_tile_size(), Some((5, 6)));
    assert_eq!(vertical.extended_command27_tile_size(), Some((5, 6)));
    for index in [3, 4, 5, 7] {
        assert_eq!(horizontal.encoded()[index], record.encoded()[index]);
        assert_eq!(vertical.encoded()[index], record.encoded()[index]);
    }
}

#[test]
fn extended_command27_canvas_extent_and_handle_follow_physical_bounds() {
    let record = ObjectRecord::new(vec![0x40, 0x70, 29, 0xc0, 0, 0, 19]).unwrap();
    let placement = resize_test_placement();
    let records = [record.clone()];
    let placements = [placement];
    let models = HashMap::from([(
        0,
        lm_render::StandardObjectResizeModel::ExtendedCommand27Axes,
    )]);
    assert_eq!(
        extended_command27_canvas_extent(&records, &placements, &models, false),
        (40, 23)
    );
    assert_eq!(
        extended_command27_canvas_extent(&records, &placements, &models, true),
        (30, 32)
    );
    let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(512.0, 512.0));
    let horizontal = standard_object_resize_handle(
        canvas,
        placement,
        &record,
        lm_render::StandardObjectResizeModel::ExtendedCommand27Axes,
        false,
        ROM_LEVEL_CANVAS_CELL,
    )
    .unwrap();
    let vertical = standard_object_resize_handle(
        canvas,
        placement,
        &record,
        lm_render::StandardObjectResizeModel::ExtendedCommand27Axes,
        true,
        ROM_LEVEL_CANVAS_CELL,
    )
    .unwrap();
    assert_eq!(
        horizontal.center(),
        egui::pos2(40.0 * ROM_LEVEL_CANVAS_CELL, 23.0 * ROM_LEVEL_CANVAS_CELL)
    );
    assert_eq!(
        vertical.center(),
        egui::pos2(33.0 * ROM_LEVEL_CANVAS_CELL, 30.0 * ROM_LEVEL_CANVAS_CELL)
    );
}

#[test]
fn resize_handles_follow_the_encoded_axis_for_level_orientation() {
    let record = ObjectRecord::new(vec![0x00, 0x10, 0xa3]).unwrap();
    let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(256.0, 256.0));
    let horizontal = standard_object_resize_handle(
        canvas,
        resize_test_placement(),
        &record,
        lm_render::StandardObjectResizeModel::MajorNibble,
        false,
        ROM_LEVEL_CANVAS_CELL,
    )
    .unwrap();
    let vertical = standard_object_resize_handle(
        canvas,
        resize_test_placement(),
        &record,
        lm_render::StandardObjectResizeModel::MajorNibble,
        true,
        ROM_LEVEL_CANVAS_CELL,
    )
    .unwrap();
    assert_eq!(
        horizontal.center(),
        egui::pos2(12.0 * ROM_LEVEL_CANVAS_CELL, 3.5 * ROM_LEVEL_CANVAS_CELL)
    );
    assert_eq!(
        vertical.center(),
        egui::pos2(3.5 * ROM_LEVEL_CANVAS_CELL, 12.0 * ROM_LEVEL_CANVAS_CELL)
    );
    assert!(
        standard_object_resize_handle(
            canvas,
            resize_test_placement(),
            &record,
            lm_render::StandardObjectResizeModel::Fixed,
            false,
            ROM_LEVEL_CANVAS_CELL,
        )
        .is_none()
    );
}

#[test]
fn shared_pristine_backgrounds_require_copy_on_write_before_editing() {
    assert!(layer2_tilemap_editable(false));
    assert!(!layer2_tilemap_editable(true));
}

#[test]
fn canvas_grid_is_translucent_and_emphasizes_screen_boundaries() {
    let ordinary = grid_line_stroke(1);
    let boundary = grid_line_stroke(16);

    assert!(ordinary.color.a() < boundary.color.a());
    assert!(ordinary.color.a() < 64);
    assert!(boundary.color.a() < 128);
    assert!(ordinary.width < boundary.width);
}

#[test]
fn sprite_preview_definitions_use_native_column_major_quadrants() {
    assert_eq!(sprite_definition_quadrant_position(0), (0, 0));
    assert_eq!(sprite_definition_quadrant_position(1), (0, 1));
    assert_eq!(sprite_definition_quadrant_position(2), (1, 0));
    assert_eq!(sprite_definition_quadrant_position(3), (1, 1));
}

#[test]
fn full_byte_minor_resize_handle_uses_all_256_lengths() {
    let record = ObjectRecord::new(vec![0x00, 0x10, 0x1f]).unwrap();
    let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(512.0, 512.0));
    let model = lm_render::StandardObjectResizeModel::MinorByte {
        fixed_major_tiles: 3,
    };
    let horizontal = authenticated_standard_object_rect(
        canvas,
        resize_test_placement(),
        &record,
        model,
        false,
        ROM_LEVEL_CANVAS_CELL,
    )
    .unwrap();
    let vertical = authenticated_standard_object_rect(
        canvas,
        resize_test_placement(),
        &record,
        model,
        true,
        ROM_LEVEL_CANVAS_CELL,
    )
    .unwrap();
    assert_eq!(
        horizontal.size(),
        egui::vec2(3.0 * ROM_LEVEL_CANVAS_CELL, 32.0 * ROM_LEVEL_CANVAS_CELL)
    );
    assert_eq!(
        vertical.size(),
        egui::vec2(32.0 * ROM_LEVEL_CANVAS_CELL, 3.0 * ROM_LEVEL_CANVAS_CELL)
    );
}

#[test]
fn layer2_canvas_hit_testing_matches_native_two_plane_storage() {
    let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(512.0, 512.0));
    assert_eq!(
        layer2_tile_at_canvas_position(egui::pos2(8.0, 8.0), canvas, 16.0),
        Some(0)
    );
    assert_eq!(
        layer2_tile_at_canvas_position(egui::pos2(24.0, 8.0), canvas, 16.0),
        Some(1)
    );
    assert_eq!(
        layer2_tile_at_canvas_position(egui::pos2(504.0, 504.0), canvas, 16.0),
        Some(1023)
    );
    assert_eq!(
        layer2_tile_at_canvas_position(egui::pos2(513.0, 8.0), canvas, 16.0),
        None
    );
    for index in [0, 15, 16, 511, 512, 527, 528, 1023] {
        let (x, y) = layer2_canvas_coordinates(index).unwrap();
        assert_eq!(lm_level::native_layer2_tilemap_index(x, y), Some(index));
    }
    assert_eq!(layer2_canvas_coordinates(1024), None);
}

#[test]
fn game_pixel_mode_keeps_object_canvas_hit_testing_active_without_editor_overlays() {
    let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(512.0, 432.0));
    let placement = resize_test_placement();
    let record = ObjectRecord::new(vec![0x00, 0x10, 0x00]).unwrap();
    let object_rect = encoded_object_rect(canvas, placement, false, ROM_LEVEL_CANVAS_CELL);
    let context = egui::Context::default();
    let hits = draw_object_placement_markers(
        &context.debug_painter(),
        Some(object_rect.center()),
        canvas,
        false,
        std::slice::from_ref(&record),
        std::slice::from_ref(&placement),
        &[],
        0,
        None,
        &HashMap::new(),
        &HashMap::new(),
        ROM_LEVEL_CANVAS_CELL,
        false,
        false,
    );
    assert_eq!(hits.body, Some(0));
    assert_eq!(hits.resize, None);
}

#[test]
fn layer3_editor_plane_repeats_across_complete_scrolled_world() {
    assert_eq!(
        repeating_layer3_plane_origins(0, 1_280, 512),
        vec![0, 512, 1_024]
    );
    assert_eq!(
        repeating_layer3_plane_origins(-64, 1_024, 512),
        vec![-448, 64, 576]
    );
    assert_eq!(
        repeating_layer3_plane_origins(112, 1_024, 512),
        vec![-112, 400, 912]
    );
    assert_eq!(layer3_plane_y_origins(-48, 432, false, 512), vec![48]);
    assert_eq!(
        layer3_plane_y_origins(-48, 1_024, true, 512),
        vec![-464, 48, 560]
    );
    assert_eq!(
        repeating_layer3_plane_origins(-64, 2_048, 1_024),
        vec![-960, 64, 1_088]
    );
}

#[test]
fn pristine_level_105_opens_its_shared_vanilla_background() {
    let _root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let bytes = crate::test_support::pristine_smw_us_rom_bytes();
    let mut app = AppState::default();
    app.load_rom(bytes).unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x105,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    assert!(editor.controller.is_some(), "{:?}", editor.error);
    let layer2 = editor.controller.as_ref().unwrap().layer2();
    assert!(matches!(
        layer2,
        Some(lm_level::NativeLayer2Data::Tilemap(bytes))
            if bytes.len() == lm_level::NATIVE_LAYER2_TILEMAP_LEN
    ));
    let model = editor.canvas_model();
    assert!(
        model
            .layer1_placements
            .iter()
            .any(|placement| placement.minor >= 16)
    );
    assert!(
        model
            .layer1_placements
            .iter()
            .all(|placement| u16::from(placement.minor) < NATIVE_LEVEL_MINOR_TILES)
    );
    assert_eq!(NATIVE_LEVEL_MINOR_TILES, 27);
    assert!(editor.error.is_none());
}

#[test]
fn builtin_editor_rejects_a_modified_graphics_pointer_layout() {
    let bytes = crate::test_support::pristine_smw_us_rom_bytes();
    let mut app = AppState::default();
    app.load_rom(bytes).unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    validate_builtin_graphics_layout(&snapshot).unwrap();

    let mut modified = snapshot.clone();
    let image = RomImage::from_bytes(modified.rom_bytes.clone()).unwrap();
    let prefix_len = modified.rom_bytes.len() - image.logical_len();
    modified.rom_bytes[prefix_len + 0x3992] ^= 0xff;
    let error = validate_builtin_graphics_layout(&modified).unwrap_err();
    assert!(error.contains("pristine SMW-US graphics pointer layout"));
    assert!(error.contains("audited revision profile"));
}

#[test]
fn builtin_editor_resolves_lunar_magic_per_level_sprite_banks() {
    let mut bytes = crate::test_support::pristine_smw_us_rom_bytes();
    let pristine_layout = lm_profile::smw_us_v1_vanilla_level_layout();
    let low_offset = pristine_layout.sprites.low_or_contiguous_table().offset;
    let low_word = u16::from_le_bytes([bytes[low_offset], bytes[low_offset + 1]]);
    let installed_bank = 0x10_u8;
    let installed_pointer =
        SnesPointer24::new((u32::from(installed_bank) << 16) | u32::from(low_word)).unwrap();
    let installed_offset = installed_pointer.to_pc(Mapper::LoRom).unwrap();
    bytes.resize(0x10_0000, 0xff);
    assert!(installed_offset + 5 <= bytes.len());
    bytes[lm_profile::SMW_US_V1_LEVEL_SPRITE_POINTER_HOOK_OFFSET] = 0x22;
    bytes[lm_profile::SMW_US_V1_LEVEL_SPRITE_POINTER_BANK_TABLE_OFFSET] = installed_bank;
    bytes[installed_offset..installed_offset + 5].copy_from_slice(&[0x00, 0x60, 0x00, 0x47, 0xff]);

    let mut app = AppState::default();
    app.load_rom(bytes).unwrap();
    app.dispatch(Command::SelectLevel(0)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let resolved = editor_level_layout(&snapshot, 0).unwrap();
    assert!(matches!(
        resolved.sprites,
        lm_project::SpritePointerTable::SplitBankTable { .. }
    ));

    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    let placements = editor.canvas_model().sprite_placements;
    assert_eq!(placements.len(), 1);
    assert_eq!(placements[0].sprite_number, 0x47);
    assert_eq!((placements[0].major, placements[0].minor), (0, 6));
}

#[test]
fn builtin_editor_detects_sprite_framing_from_each_stream_header() {
    let mut bytes = crate::test_support::pristine_smw_us_rom_bytes();
    let layout = lm_profile::smw_us_v1_vanilla_level_layout();
    let image = RomImage::from_bytes(bytes.clone()).unwrap();
    let legacy_offset = layout
        .sprites
        .read_snes_pointer(&image, 0)
        .unwrap()
        .to_pc(Mapper::LoRom)
        .unwrap();
    let expanded_offset = layout
        .sprites
        .read_snes_pointer(&image, 1)
        .unwrap()
        .to_pc(Mapper::LoRom)
        .unwrap();
    assert_ne!(legacy_offset, expanded_offset);

    bytes[legacy_offset..legacy_offset + 5].copy_from_slice(&[0x00, 0x60, 0x00, 0x47, 0xff]);
    bytes[expanded_offset..expanded_offset + 8]
        .copy_from_slice(&[0x20, 0xff, 0x02, 0x60, 0x00, 0x47, 0xff, 0xfe]);

    let mut app = AppState::default();
    app.load_rom(bytes).unwrap();

    app.dispatch(Command::SelectLevel(0)).unwrap();
    let legacy_snapshot = app.controller_snapshot().unwrap();
    let legacy_layout = editor_level_layout(&legacy_snapshot, 0).unwrap();
    assert!(!legacy_layout.expanded_sprites);
    let legacy = LevelController::decode(
        &legacy_snapshot,
        legacy_layout,
        &SpriteLengthTable::standard(),
    )
    .unwrap();
    assert!(!legacy.level().sprites.expanded);

    app.dispatch(Command::SelectLevel(1)).unwrap();
    let expanded_snapshot = app.controller_snapshot().unwrap();
    let expanded_layout = editor_level_layout(&expanded_snapshot, 1).unwrap();
    assert!(expanded_layout.expanded_sprites);
    let baseline = expanded_snapshot.rom_bytes.clone();
    let mut expanded = LevelController::decode(
        &expanded_snapshot,
        expanded_layout,
        &SpriteLengthTable::standard(),
    )
    .unwrap();
    assert!(expanded.level().sprites.expanded);
    assert!(matches!(
        expanded.level().sprites.tokens[0],
        SpriteToken::Screen(2)
    ));
    expanded
        .apply_edits(&[NativeLevelEdit::RelocateExpandedSprite {
            selected: 1,
            screen: 0,
            x: 6,
            y: 3 * 32 + 5,
        }])
        .unwrap();
    app.dispatch(prepare_commit(&expanded, &expanded_snapshot).unwrap())
        .unwrap();

    let reopened_snapshot = app.controller_snapshot().unwrap();
    let reopened_layout = editor_level_layout(&reopened_snapshot, 1).unwrap();
    assert!(reopened_layout.expanded_sprites);
    let reopened = LevelController::decode(
        &reopened_snapshot,
        reopened_layout,
        &SpriteLengthTable::standard(),
    )
    .unwrap();
    let placement = reopened.level().sprites.native_placements()[0];
    assert_eq!((placement.major, placement.minor), (6, 101));
    app.dispatch(Command::Undo).unwrap();
    assert_eq!(app.controller_snapshot().unwrap().rom_bytes, baseline);
}

#[test]
fn expanded_zero_fill_is_available_for_layer1_growth() {
    let mut bytes = crate::test_support::pristine_smw_us_rom_bytes();
    bytes.resize(0x10_0000, 0x00);
    let checksum = lm_rom::compute_snes_checksum(&bytes, 0x7fdc).unwrap();
    bytes[0x7fdc..0x7fe0].copy_from_slice(&checksum.encoded());
    let mut app = AppState::default();
    app.load_rom(bytes).unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let layout = lm_profile::smw_us_v1_vanilla_level_layout();
    let mut controller =
        LevelController::decode(&snapshot, layout, &SpriteLengthTable::standard()).unwrap();
    let index = controller.level().layer1.objects.records.len();
    controller
        .apply_edits(&[NativeLevelEdit::Objects(vec![ObjectEdit::Insert {
            index,
            record: ObjectRecord::new(vec![1, 0x10, 0]).unwrap(),
        }])])
        .unwrap();
    app.dispatch(prepare_commit(&controller, &snapshot).unwrap())
        .unwrap();
    let pointer = layout
        .layer1
        .read_snes_pointer(&app.project().unwrap().rom, 0x105)
        .unwrap();
    let offset = pointer.to_pc(Mapper::LoRom).unwrap();
    assert!(offset >= 0x80_008);
    assert_eq!(
        lm_rats::parse_at(app.project().unwrap().rom.logical_bytes(), offset - 8)
            .unwrap()
            .payload
            .start,
        offset
    );
}

#[test]
fn music_bypass_form_commits_reopens_and_undoes_as_command_26() {
    let mut bytes = crate::test_support::pristine_smw_us_rom_bytes();
    bytes.resize(0x10_0000, 0xff);
    let checksum = lm_rom::compute_snes_checksum(&bytes, 0x7fdc).unwrap();
    bytes[0x7fdc..0x7fe0].copy_from_slice(&checksum.encoded());
    let baseline = bytes.clone();
    let mut app = AppState::default();
    app.load_rom(bytes).unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut controller = LevelController::decode(
        &snapshot,
        lm_profile::smw_us_v1_vanilla_level_layout(),
        &SpriteLengthTable::standard(),
    )
    .unwrap();
    let original_objects = controller.level().layer1.objects.clone();
    let mut form = HeaderForm::from_controller(&controller);
    assert!(!form.custom_music_enabled);
    form.custom_music_enabled = true;
    form.custom_music_track = 0x23;
    controller.apply_edits(&form.edits().unwrap()).unwrap();
    app.dispatch(prepare_commit(&controller, &snapshot).unwrap())
        .unwrap();

    let reopened_snapshot = app.controller_snapshot().unwrap();
    let reopened = LevelController::decode(
        &reopened_snapshot,
        lm_profile::smw_us_v1_vanilla_level_layout(),
        &SpriteLengthTable::standard(),
    )
    .unwrap();
    assert_eq!(
        reopened
            .level()
            .layer1
            .objects
            .custom_music()
            .unwrap()
            .value(),
        0x23
    );
    let records = &reopened.level().layer1.objects.records;
    let control = records
        .iter()
        .find(|record| record.command_id() == 0x26)
        .unwrap();
    assert_eq!(control.encoded(), &[0x40, 0x60, 0x24]);
    let image = RomImage::from_bytes(snapshot.rom_bytes).unwrap();
    let family = match lm_profile::smw_us_v1_object_family(
        reopened.level().layer1.header.object_tileset(),
    ) {
        lm_profile::VanillaObjectFamily::Normal => 0,
        lm_profile::VanillaObjectFamily::Castle => 1,
        lm_profile::VanillaObjectFamily::Rope => 2,
        lm_profile::VanillaObjectFamily::Underground => 3,
        lm_profile::VanillaObjectFamily::GhostHouse => 4,
    };
    let handler_map = lm_profile::load_smw_us_v1_standard_object_definition_map(&image)
        .unwrap()
        .family(family)
        .unwrap()
        .to_owned();
    let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
    lm_render::install_lunar_magic_shared_extended_objects(&mut definitions).unwrap();
    lm_render::install_lunar_magic_shared_standard_objects(&mut definitions).unwrap();
    let layout = lm_render::NativeLevelMap16Layout {
        width: 512,
        height: 27,
        page_stride: 0x1b0,
        base_cell: 0,
        vertical: false,
    };
    let original_render = lm_render::render_mapped_standard_object_stream(
        &original_objects,
        &definitions,
        &handler_map,
        layout,
        VANILLA_EMPTY_MAP16_TILE,
    )
    .unwrap();
    let bypass_render = lm_render::render_mapped_standard_object_stream(
        &visual_level_object_stream(&reopened.level().layer1.objects.records),
        &definitions,
        &handler_map,
        layout,
        VANILLA_EMPTY_MAP16_TILE,
    )
    .unwrap();
    assert_eq!(bypass_render.cache.cells(), original_render.cache.cells());
    assert_eq!(bypass_render.cache.writes(), original_render.cache.writes());
    assert_eq!(app.project().unwrap().history.undo_len(), 1);
    app.dispatch(Command::Undo).unwrap();
    assert_eq!(app.project().unwrap().save_snapshot(), baseline);
}

#[test]
fn staged_level_edits_are_composed_into_crash_recovery_without_live_commit() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let source = app.controller_snapshot().unwrap();
    let mut controller = LevelController::decode(
        &source,
        lm_profile::smw_us_v1_vanilla_level_layout(),
        &SpriteLengthTable::standard(),
    )
    .unwrap();
    let expected_header = controller.level().sprites.header ^ 1;
    let object_count = controller.level().layer1.objects.records.len();
    let object = controller.level().layer1.objects.records[1].clone();
    controller
        .apply_edits(&[
            NativeLevelEdit::SetSpriteHeader(expected_header),
            NativeLevelEdit::Objects(vec![ObjectEdit::Insert {
                index: object_count,
                record: object,
            }]),
        ])
        .unwrap();
    let editor = VanillaLevelEditor {
        controller: Some(controller),
        ..VanillaLevelEditor::default()
    };

    assert_eq!(app.capabilities().project, lm_app::ProjectStatus::OpenClean);
    assert!(editor.recovery_generation(&app).is_some());
    let recovery = editor.staged_recovery_snapshot(&app).unwrap().unwrap();
    assert_eq!(recovery.level, Some(0x105));
    assert_eq!(
        RomImage::from_bytes(recovery.current_rom.clone())
            .unwrap()
            .logical_len(),
        0x10_0000
    );
    assert_eq!(app.capabilities().project, lm_app::ProjectStatus::OpenClean);
    assert_eq!(app.project().unwrap().history.undo_len(), 0);

    let mut recovered = AppState::default();
    recovered.load_recovery(recovery).unwrap();
    let reopened = LevelController::decode(
        &recovered.controller_snapshot().unwrap(),
        lm_profile::smw_us_v1_vanilla_level_layout(),
        &SpriteLengthTable::standard(),
    )
    .unwrap();
    assert_eq!(reopened.level().sprites.header, expected_header);
    assert_eq!(
        reopened.level().layer1.objects.records.len(),
        object_count + 1
    );
    assert_eq!(recovered.mode, lm_app::EditorMode::Level(0x105));
}

#[test]
fn pristine_512_level_surface_has_no_false_trailing_settings_controls() {
    let project = Project::new(
        RomImage::from_bytes(crate::test_support::pristine_smw_us_rom_bytes()).unwrap(),
    );
    let layout = lm_profile::smw_us_v1_vanilla_level_layout();
    for slot in 0..0x200 {
        let level = project
            .load_level_slot(slot, layout, &SpriteLengthTable::standard())
            .unwrap();
        assert!(
            trailing_level_setting_control_indices(&level.layer1.objects.records).is_empty(),
            "pristine level ${slot:03X} ends in an ambiguous `$26`/`$28` object"
        );
    }
}

#[test]
#[ignore = "requires a locally supplied Lunar Magic-modified SMW-US ROM"]
fn external_lunar_magic_rom_sprite_edit_saves_reopens_and_undoes() {
    let path = std::env::var_os("LM_MODIFIED_LEVEL_ROM")
        .expect("LM_MODIFIED_LEVEL_ROM must name the modified ROM");
    let source = std::fs::read(path).unwrap();
    let mut app = AppState::default();
    app.load_rom(source.clone()).unwrap();
    app.dispatch(Command::SelectLevel(0x102)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let baseline = RomImage::from_bytes(snapshot.rom_bytes.clone())
        .unwrap()
        .logical_bytes()
        .to_vec();
    let baseline_image = RomImage::from_bytes(snapshot.rom_bytes.clone()).unwrap();
    let mut baseline_layout = lm_profile::smw_us_v1_vanilla_level_layout();
    baseline_layout.sprites = lm_profile::smw_us_v1_sprite_pointer_table(&baseline_image).unwrap();
    let baseline_pointer = baseline_layout
        .sprites
        .read_snes_pointer(&baseline_image, 0x102)
        .unwrap();
    let baseline_layer1_pointer = baseline_layout
        .layer1
        .read_snes_pointer(&baseline_image, 0x102)
        .unwrap();
    let neighboring_pointer = baseline_layout
        .sprites
        .read_snes_pointer(&baseline_image, 0x101)
        .unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x102,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    assert!(editor.error.is_none(), "{:?}", editor.error);
    let controller = editor.controller.as_ref().unwrap();
    let baseline_sprites = controller.level().sprites.clone();
    let index = controller
        .level()
        .sprites
        .tokens
        .iter()
        .enumerate()
        .find_map(|(index, token)| match token {
            lm_level::SpriteToken::Record(_) => Some(index),
            _ => None,
        })
        .expect("level 102 must contain an ordinary sprite");
    editor.selected_sprite = index;
    editor.sprite_form = SpriteForm::from_token(
        controller.level().sprites.header,
        controller.level().sprites.tokens.get(index),
    );
    editor.sprite_form.screen = editor.sprite_form.screen.saturating_add(1).min(0x1f);
    editor.apply_sprite_semantic_fields();
    assert_eq!(editor.error, None);
    let sorted_index = editor.selected_sprite;
    assert_ne!(sorted_index, index);
    let original_token_count = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .sprites
        .tokens
        .len();
    editor.sprite_form.sprite_number ^= 0x01;
    editor.placement_mode = Some(CanvasPlacementMode::Sprite);
    editor.place_sprite_at_canvas(
        egui::pos2(36.5, 8.5),
        egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(512.0, f32::from(NATIVE_LEVEL_MINOR_TILES)),
        ),
        1.0,
        false,
    );
    assert_eq!(editor.error, None);
    assert_eq!(
        editor
            .controller
            .as_ref()
            .unwrap()
            .level()
            .sprites
            .tokens
            .len(),
        original_token_count + 1
    );
    let expected_sprites = editor.controller.as_ref().unwrap().level().sprites.clone();
    app.dispatch(prepare_commit(editor.controller.as_ref().unwrap(), &snapshot).unwrap())
        .unwrap();
    let image = app.project().unwrap().rom.clone();
    let mut layout = lm_profile::smw_us_v1_vanilla_level_layout();
    layout.sprites = lm_profile::smw_us_v1_sprite_pointer_table(&image).unwrap();
    assert_ne!(
        layout.sprites.read_snes_pointer(&image, 0x102).unwrap(),
        baseline_pointer
    );
    assert_eq!(
        layout.layer1.read_snes_pointer(&image, 0x102).unwrap(),
        baseline_layer1_pointer
    );
    assert_eq!(
        layout.sprites.read_snes_pointer(&image, 0x101).unwrap(),
        neighboring_pointer
    );
    let reopened = app
        .project()
        .unwrap()
        .load_level_slot(0x102, layout, &SpriteLengthTable::standard())
        .unwrap();
    assert_eq!(reopened.sprites, expected_sprites);
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let temporary = tempfile::Builder::new()
        .prefix("lm-modified-level-save-wine-")
        .tempdir()
        .unwrap();
    let directory = temporary.path();
    let baseline_rom_path = directory.join("baseline modified ROM.smc");
    let baseline_mwl_path = directory.join("baseline level 102.mwl");
    let rom_path = directory.join("rust saved modified ROM.smc");
    let mwl_path = directory.join("rust saved level 102.mwl");
    std::fs::write(&baseline_rom_path, &source).unwrap();
    std::fs::write(&rom_path, app.project().unwrap().rom.as_file_bytes()).unwrap();
    prepare_lunar_magic_restore_files(&root, directory);
    export_level_with_lunar_magic(&root, &baseline_rom_path, &baseline_mwl_path, 0x102);
    export_level_with_lunar_magic(&root, &rom_path, &mwl_path, 0x102);
    let baseline_exported = lm_project::MwlNativeLevel::decode(
        &lm_level::MwlFile::decode(&std::fs::read(&baseline_mwl_path).unwrap()).unwrap(),
        &SpriteLengthTable::standard(),
        32,
        &[false; 256],
    )
    .unwrap();
    let exported = lm_project::MwlNativeLevel::decode(
        &lm_level::MwlFile::decode(&std::fs::read(&mwl_path).unwrap()).unwrap(),
        &SpriteLengthTable::standard(),
        32,
        &[false; 256],
    )
    .unwrap();
    assert_eq!(exported.layer1, baseline_exported.layer1);
    assert_eq!(baseline_exported.sprites, baseline_sprites);
    assert_eq!(exported.sprites, expected_sprites);
    assert!(
        lm_rom::detect_identity(&RomImage::from_bytes(std::fs::read(&rom_path).unwrap()).unwrap())
            .unwrap()
            .checksum_matches()
    );
    app.dispatch(Command::Undo).unwrap();
    assert_eq!(app.project().unwrap().rom.logical_bytes(), baseline);
}

#[test]
#[ignore = "requires a locally supplied Lunar Magic-modified SMW-US ROM"]
fn external_lunar_magic_rom_object_insertion_grows_only_layer1_and_undoes() {
    let path = std::env::var_os("LM_MODIFIED_LEVEL_ROM")
        .expect("LM_MODIFIED_LEVEL_ROM must name the modified ROM");
    let source = std::fs::read(path).unwrap();
    let mut app = AppState::default();
    app.load_rom(source.clone()).unwrap();
    app.dispatch(Command::SelectLevel(0x102)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let baseline = RomImage::from_bytes(snapshot.rom_bytes.clone())
        .unwrap()
        .logical_bytes()
        .to_vec();
    let baseline_image = RomImage::from_bytes(snapshot.rom_bytes.clone()).unwrap();
    let mut baseline_layout = lm_profile::smw_us_v1_vanilla_level_layout();
    baseline_layout.sprites = lm_profile::smw_us_v1_sprite_pointer_table(&baseline_image).unwrap();
    let baseline_layer1_pointer = baseline_layout
        .layer1
        .read_snes_pointer(&baseline_image, 0x102)
        .unwrap();
    let neighboring_layer1_pointer = baseline_layout
        .layer1
        .read_snes_pointer(&baseline_image, 0x101)
        .unwrap();
    let baseline_sprite_pointer = baseline_layout
        .sprites
        .read_snes_pointer(&baseline_image, 0x102)
        .unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x102,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    assert_eq!(editor.error, None);
    let placement = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .native_placements()
        .into_iter()
        .next()
        .expect("level 102 must contain an ordinary object");
    let record = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .records[placement.record_index]
        .clone();
    editor.selected_object = placement.record_index;
    editor.object_form = ObjectForm::from_record(&record);
    editor.object_placement_template = Some(record);
    let inserted_template = editor.object_record_for_placement().unwrap();
    let original_record_count = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .records
        .len();
    let canvas = egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(512.0, f32::from(NATIVE_LEVEL_MINOR_TILES)),
    );
    editor.placement_mode = Some(CanvasPlacementMode::Object);
    editor.place_object_at_canvas(egui::pos2(36.5, 8.5), canvas, 1.0, false);
    assert_eq!(editor.error, None);
    assert_eq!(
        editor
            .controller
            .as_ref()
            .unwrap()
            .level()
            .layer1
            .objects
            .records
            .len(),
        original_record_count + 1
    );
    let extended_template = ObjectRecord::new(vec![0, 0, 0x10]).unwrap();
    editor.object_form = ObjectForm::from_record(&extended_template);
    editor.object_placement_template = Some(extended_template.clone());
    let extended_position = egui::pos2(52.5, 10.5);
    let (extended_screen, extended_coordinates, extended_perpendicular_high) =
        object_placement_at_canvas_position(extended_position, canvas, 1.0, false).unwrap();
    editor.placement_mode = Some(CanvasPlacementMode::Object);
    editor.place_object_at_canvas(extended_position, canvas, 1.0, false);
    assert_eq!(editor.error, None);
    assert_eq!(editor.object_form.command_id, 0);
    assert_eq!(editor.object_form.parameter, 0x10);
    editor.object_form.parameter = 0x11;
    let extended_edits = editor.selected_object_field_edits().unwrap();
    editor
        .controller
        .as_mut()
        .unwrap()
        .apply_edits(&[NativeLevelEdit::Objects(extended_edits)])
        .unwrap();
    editor.reload_object_form();
    assert_eq!(editor.object_form.parameter, 0x11);
    assert_eq!(
        editor
            .controller
            .as_ref()
            .unwrap()
            .level()
            .layer1
            .objects
            .records
            .len(),
        original_record_count + 2
    );
    let expected_rust_layer1 = editor.controller.as_ref().unwrap().level().layer1.clone();
    app.dispatch(prepare_commit(editor.controller.as_ref().unwrap(), &snapshot).unwrap())
        .unwrap();

    let image = app.project().unwrap().rom.clone();
    let mut layout = lm_profile::smw_us_v1_vanilla_level_layout();
    layout.sprites = lm_profile::smw_us_v1_sprite_pointer_table(&image).unwrap();
    assert_ne!(
        layout.layer1.read_snes_pointer(&image, 0x102).unwrap(),
        baseline_layer1_pointer
    );
    assert_eq!(
        layout.layer1.read_snes_pointer(&image, 0x101).unwrap(),
        neighboring_layer1_pointer
    );
    assert_eq!(
        layout.sprites.read_snes_pointer(&image, 0x102).unwrap(),
        baseline_sprite_pointer
    );
    let reopened = app
        .project()
        .unwrap()
        .load_level_slot(0x102, layout, &SpriteLengthTable::standard())
        .unwrap();
    assert_eq!(reopened.layer1, expected_rust_layer1);

    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let temporary = tempfile::Builder::new()
        .prefix("lm-modified-level-object-growth-wine-")
        .tempdir()
        .unwrap();
    let directory = temporary.path();
    let baseline_rom_path = directory.join("baseline modified ROM.smc");
    let baseline_mwl_path = directory.join("baseline level 102.mwl");
    let rom_path = directory.join("rust object-grown modified ROM.smc");
    let mwl_path = directory.join("rust object-grown level 102.mwl");
    std::fs::write(&baseline_rom_path, &source).unwrap();
    std::fs::write(&rom_path, app.project().unwrap().rom.as_file_bytes()).unwrap();
    prepare_lunar_magic_restore_files(&root, directory);
    export_level_with_lunar_magic(&root, &baseline_rom_path, &baseline_mwl_path, 0x102);
    export_level_with_lunar_magic(&root, &rom_path, &mwl_path, 0x102);
    let baseline_exported = lm_project::MwlNativeLevel::decode(
        &lm_level::MwlFile::decode(&std::fs::read(&baseline_mwl_path).unwrap()).unwrap(),
        &SpriteLengthTable::standard(),
        32,
        &[false; 256],
    )
    .unwrap();
    let exported = lm_project::MwlNativeLevel::decode(
        &lm_level::MwlFile::decode(&std::fs::read(&mwl_path).unwrap()).unwrap(),
        &SpriteLengthTable::standard(),
        32,
        &[false; 256],
    )
    .unwrap();
    let mut expected_exported_layer1 = baseline_exported.layer1.clone();
    expected_exported_layer1
        .objects
        .insert_ordinary_object_at_position(
            inserted_template,
            2,
            ObjectCoordinateNibbles {
                first: 8,
                second: 4,
            },
            false,
        )
        .unwrap();
    let mut expected_extended = extended_template;
    expected_extended.set_parameter(0x11).unwrap();
    expected_exported_layer1
        .objects
        .insert_ordinary_object_at_position(
            expected_extended,
            extended_screen,
            extended_coordinates,
            extended_perpendicular_high,
        )
        .unwrap();
    assert_eq!(exported.layer1, expected_exported_layer1);
    assert_eq!(exported.sprites, baseline_exported.sprites);
    assert!(
        lm_rom::detect_identity(&RomImage::from_bytes(std::fs::read(&rom_path).unwrap()).unwrap())
            .unwrap()
            .checksum_matches()
    );
    app.dispatch(Command::Undo).unwrap();
    assert_eq!(app.project().unwrap().rom.logical_bytes(), baseline);
}

#[test]
#[ignore = "requires a locally supplied Lunar Magic-modified SMW-US ROM"]
#[allow(
    clippy::too_many_lines,
    reason = "one external gate retains the complete object move/delete and Lunar Magic oracle boundary"
)]
fn external_lunar_magic_rom_object_move_and_delete_round_trip_exactly() {
    let path = std::env::var_os("LM_MODIFIED_LEVEL_ROM")
        .expect("LM_MODIFIED_LEVEL_ROM must name the modified ROM");
    let source = std::fs::read(path).unwrap();
    let mut app = AppState::default();
    app.load_rom(source.clone()).unwrap();
    app.dispatch(Command::SelectLevel(0x102)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let baseline = RomImage::from_bytes(snapshot.rom_bytes.clone())
        .unwrap()
        .logical_bytes()
        .to_vec();
    let baseline_image = RomImage::from_bytes(snapshot.rom_bytes.clone()).unwrap();
    let mut baseline_layout = lm_profile::smw_us_v1_vanilla_level_layout();
    baseline_layout.sprites = lm_profile::smw_us_v1_sprite_pointer_table(&baseline_image).unwrap();
    let baseline_layer1_pointer = baseline_layout
        .layer1
        .read_snes_pointer(&baseline_image, 0x102)
        .unwrap();
    let neighboring_layer1_pointer = baseline_layout
        .layer1
        .read_snes_pointer(&baseline_image, 0x101)
        .unwrap();
    let baseline_sprite_pointer = baseline_layout
        .sprites
        .read_snes_pointer(&baseline_image, 0x102)
        .unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x102,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    assert_eq!(editor.error, None);
    let ordinary_indexes = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .native_placements()
        .into_iter()
        .filter(|placement| {
            editor
                .controller
                .as_ref()
                .unwrap()
                .level()
                .layer1
                .objects
                .records[placement.record_index]
                .command_id()
                != 0
        })
        .map(|placement| placement.record_index)
        .collect::<Vec<_>>();
    assert!(
        ordinary_indexes.len() >= 2,
        "level 102 must contain two movable ordinary objects"
    );
    let moved_original_index = ordinary_indexes[0];
    let vertical = editor.controller.as_ref().is_some_and(|controller| {
        lm_profile::smw_us_v1_level_mode(controller.level().layer1.header.level_mode()).vertical
    });
    let canvas = egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(512.0, f32::from(NATIVE_LEVEL_MINOR_TILES)),
    );
    let target_position = egui::pos2(52.5, 9.5);
    let (target_screen, target_coordinates, target_perpendicular_high) =
        object_placement_at_canvas_position(target_position, canvas, 1.0, vertical).unwrap();
    editor.move_object_to_canvas(moved_original_index, target_position, canvas, 1.0, vertical);
    assert_eq!(editor.error, None);
    let moved_index = editor.selected_object;
    let deleted_index = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .native_placements()
        .into_iter()
        .map(|placement| placement.record_index)
        .find(|&index| {
            index != moved_index
                && editor
                    .controller
                    .as_ref()
                    .unwrap()
                    .level()
                    .layer1
                    .objects
                    .records[index]
                    .command_id()
                    != 0
        })
        .expect("a second ordinary object must survive relocation");
    editor.selected_object = deleted_index;
    editor.reload_object_form();
    editor.apply_object_result(Ok(NativeLevelEdit::Objects(vec![ObjectEdit::Remove {
        index: deleted_index,
    }])));
    assert_eq!(editor.error, None);
    let expected_rust_layer1 = editor.controller.as_ref().unwrap().level().layer1.clone();
    app.dispatch(prepare_commit(editor.controller.as_ref().unwrap(), &snapshot).unwrap())
        .unwrap();

    let image = app.project().unwrap().rom.clone();
    let mut layout = lm_profile::smw_us_v1_vanilla_level_layout();
    layout.sprites = lm_profile::smw_us_v1_sprite_pointer_table(&image).unwrap();
    let relocated_layer1_pointer = layout.layer1.read_snes_pointer(&image, 0x102).unwrap();
    assert_ne!(relocated_layer1_pointer, baseline_layer1_pointer);
    let relocated_layer1_offset = relocated_layer1_pointer.to_pc(layout.mapper).unwrap();
    assert!(
        lm_rats::parse_at(
            image.logical_bytes(),
            relocated_layer1_offset - lm_rats::HEADER_LEN
        )
        .is_ok()
    );
    assert_eq!(
        layout.layer1.read_snes_pointer(&image, 0x101).unwrap(),
        neighboring_layer1_pointer
    );
    assert_eq!(
        layout.sprites.read_snes_pointer(&image, 0x102).unwrap(),
        baseline_sprite_pointer
    );
    let reopened = app
        .project()
        .unwrap()
        .load_level_slot(0x102, layout, &SpriteLengthTable::standard())
        .unwrap();
    assert_eq!(reopened.layer1, expected_rust_layer1);

    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let temporary = tempfile::Builder::new()
        .prefix("lm-modified-level-object-lifecycle-wine-")
        .tempdir()
        .unwrap();
    let directory = temporary.path();
    let baseline_rom_path = directory.join("baseline modified ROM.smc");
    let baseline_mwl_path = directory.join("baseline object lifecycle.mwl");
    let rom_path = directory.join("rust object lifecycle ROM.smc");
    let mwl_path = directory.join("rust object lifecycle.mwl");
    std::fs::write(&baseline_rom_path, &source).unwrap();
    std::fs::write(&rom_path, app.project().unwrap().rom.as_file_bytes()).unwrap();
    prepare_lunar_magic_restore_files(&root, directory);
    export_level_with_lunar_magic(&root, &baseline_rom_path, &baseline_mwl_path, 0x102);
    export_level_with_lunar_magic(&root, &rom_path, &mwl_path, 0x102);
    let decode_export = |path: &std::path::Path| {
        lm_project::MwlNativeLevel::decode(
            &lm_level::MwlFile::decode(&std::fs::read(path).unwrap()).unwrap(),
            &SpriteLengthTable::standard(),
            32,
            &[false; 256],
        )
        .unwrap()
    };
    let baseline_exported = decode_export(&baseline_mwl_path);
    let exported = decode_export(&mwl_path);
    let mut expected_exported_layer1 = baseline_exported.layer1.clone();
    let expected_moved_index = expected_exported_layer1
        .objects
        .relocate_ordinary_object_position(
            moved_original_index,
            target_screen,
            target_coordinates,
            target_perpendicular_high,
        )
        .unwrap();
    assert_eq!(expected_moved_index, moved_index);
    expected_exported_layer1
        .objects
        .apply_edits(&[ObjectEdit::Remove {
            index: deleted_index,
        }])
        .unwrap();
    assert_eq!(exported.layer1, expected_exported_layer1);
    assert_eq!(exported.layer2, baseline_exported.layer2);
    assert_eq!(exported.sprites, baseline_exported.sprites);
    assert!(
        lm_rom::detect_identity(&RomImage::from_bytes(std::fs::read(&rom_path).unwrap()).unwrap())
            .unwrap()
            .checksum_matches()
    );
    app.dispatch(Command::Undo).unwrap();
    assert_eq!(app.project().unwrap().rom.logical_bytes(), baseline);
}

#[test]
#[ignore = "requires a locally supplied Lunar Magic-modified SMW-US ROM"]
#[allow(
    clippy::too_many_lines,
    reason = "one external gate retains the complete Layer 2 save and Lunar Magic oracle boundary"
)]
fn external_lunar_magic_rom_layer2_object_insertion_is_isolated_and_undoes() {
    let path = std::env::var_os("LM_MODIFIED_LEVEL_ROM")
        .expect("LM_MODIFIED_LEVEL_ROM must name the modified ROM");
    let source = std::fs::read(path).unwrap();
    let source_image = RomImage::from_bytes(source.clone()).unwrap();
    let source_project = lm_project::Project::new(source_image.clone());
    let level_layout = lm_profile::smw_us_v1_vanilla_level_layout();
    let source_layer2_layout = lm_profile::smw_us_v1_layer2_layout(&source_image).unwrap();
    let lengths = SpriteLengthTable::standard();
    let (level, template) = (0..0x200)
        .find_map(|level| {
            let slot = source_project
                .load_level_slot(level, level_layout, &lengths)
                .ok()?;
            let layer2 = source_project
                .load_level_layer2(level, slot.layer1.header.level_mode(), source_layer2_layout)
                .ok()?;
            let lm_level::NativeLayer2Data::Objects(objects) = layer2 else {
                return None;
            };
            let template = objects
                .objects
                .records
                .iter()
                .find(|record| record.command_id() != 0)?
                .clone();
            Some((u16::try_from(level).ok()?, template))
        })
        .expect("modified ROM must retain an object-backed Layer 2 level");
    let level_index = usize::from(level);
    let baseline_layer2_pointer = source_layer2_layout
        .pointers
        .read_snes_pointer(&source_image, level_index)
        .unwrap();
    let neighboring_level = if level_index == 0 { 1 } else { level_index - 1 };
    let neighboring_layer2_pointer = source_layer2_layout
        .pointers
        .read_snes_pointer(&source_image, neighboring_level)
        .unwrap();
    let baseline_layer1_pointer = level_layout
        .layer1
        .read_snes_pointer(&source_image, level_index)
        .unwrap();
    let baseline_sprite_pointer = level_layout
        .sprites
        .read_snes_pointer(&source_image, level_index)
        .unwrap();

    let mut app = AppState::default();
    app.load_rom(source.clone()).unwrap();
    app.dispatch(Command::SelectLevel(level)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let baseline = RomImage::from_bytes(snapshot.rom_bytes.clone())
        .unwrap()
        .logical_bytes()
        .to_vec();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    assert_eq!(editor.error, None);
    editor.layer2_object_form = ObjectForm::from_record(&template);
    editor.layer2_object_placement_template = Some(template.clone());
    let vertical = editor.controller.as_ref().is_some_and(|controller| {
        lm_profile::smw_us_v1_level_mode(controller.level().layer1.header.level_mode()).vertical
    });
    let canvas = egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(512.0, f32::from(NATIVE_LEVEL_MINOR_TILES)),
    );
    let (inserted_screen, inserted_coordinates, inserted_perpendicular_high) =
        object_placement_at_canvas_position(egui::pos2(36.5, 8.5), canvas, 1.0, vertical).unwrap();
    editor.placement_mode = Some(CanvasPlacementMode::Layer2Object);
    editor.place_layer2_object_at_canvas(egui::pos2(36.5, 8.5), canvas, 1.0, vertical);
    assert_eq!(editor.error, None);
    let expected_layer2 = editor
        .controller
        .as_ref()
        .unwrap()
        .layer2()
        .unwrap()
        .clone();
    app.dispatch(prepare_commit(editor.controller.as_ref().unwrap(), &snapshot).unwrap())
        .unwrap();

    let image = app.project().unwrap().rom.clone();
    let layer2_layout = lm_profile::smw_us_v1_layer2_layout(&image).unwrap();
    let relocated_layer2_pointer = layer2_layout
        .pointers
        .read_snes_pointer(&image, level_index)
        .unwrap();
    assert_ne!(relocated_layer2_pointer, baseline_layer2_pointer);
    let relocated_layer2_offset = relocated_layer2_pointer
        .to_pc(layer2_layout.mapper)
        .unwrap();
    assert_eq!(
        lm_rats::parse_at(
            image.logical_bytes(),
            relocated_layer2_offset - lm_rats::HEADER_LEN
        )
        .unwrap()
        .payload
        .start,
        relocated_layer2_offset
    );
    assert_eq!(
        layer2_layout
            .pointers
            .read_snes_pointer(&image, neighboring_level)
            .unwrap(),
        neighboring_layer2_pointer
    );
    assert_eq!(
        level_layout
            .layer1
            .read_snes_pointer(&image, level_index)
            .unwrap(),
        baseline_layer1_pointer
    );
    assert_eq!(
        level_layout
            .sprites
            .read_snes_pointer(&image, level_index)
            .unwrap(),
        baseline_sprite_pointer
    );
    let reopened_slot = app
        .project()
        .unwrap()
        .load_level_slot(level_index, level_layout, &lengths)
        .unwrap();
    let reopened_layer2 = app
        .project()
        .unwrap()
        .load_level_layer2(
            level_index,
            reopened_slot.layer1.header.level_mode(),
            layer2_layout,
        )
        .unwrap();
    assert_eq!(reopened_layer2, expected_layer2);

    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let temporary = tempfile::Builder::new()
        .prefix("lm-modified-level-layer2-growth-wine-")
        .tempdir()
        .unwrap();
    let directory = temporary.path();
    let baseline_rom_path = directory.join("baseline modified ROM.smc");
    let baseline_mwl_path = directory.join("baseline object Layer 2.mwl");
    let rom_path = directory.join("rust object Layer 2 ROM.smc");
    let mwl_path = directory.join("rust object Layer 2.mwl");
    std::fs::write(&baseline_rom_path, &source).unwrap();
    std::fs::write(&rom_path, app.project().unwrap().rom.as_file_bytes()).unwrap();
    prepare_lunar_magic_restore_files(&root, directory);
    export_level_with_lunar_magic(&root, &baseline_rom_path, &baseline_mwl_path, level);
    export_level_with_lunar_magic(&root, &rom_path, &mwl_path, level);
    let decode_export = |path: &std::path::Path| {
        lm_project::MwlNativeLevel::decode(
            &lm_level::MwlFile::decode(&std::fs::read(path).unwrap()).unwrap(),
            &lengths,
            32,
            &[false; 256],
        )
        .unwrap()
    };
    let baseline_exported = decode_export(&baseline_mwl_path);
    let exported = decode_export(&mwl_path);
    let mut expected_exported_layer2 = baseline_exported.layer2.clone();
    let lm_level::NativeLayer2Data::Objects(expected_objects) = &mut expected_exported_layer2
    else {
        panic!("selected oracle level must export object-backed Layer 2");
    };
    expected_objects
        .objects
        .insert_ordinary_object_at_position(
            template,
            inserted_screen,
            inserted_coordinates,
            inserted_perpendicular_high,
        )
        .unwrap();
    assert_eq!(exported.layer1, baseline_exported.layer1);
    assert_eq!(exported.sprites, baseline_exported.sprites);
    assert_eq!(exported.layer2, expected_exported_layer2);
    assert!(
        lm_rom::detect_identity(&RomImage::from_bytes(std::fs::read(&rom_path).unwrap()).unwrap())
            .unwrap()
            .checksum_matches()
    );
    app.dispatch(Command::Undo).unwrap();
    assert_eq!(app.project().unwrap().rom.logical_bytes(), baseline);
}

#[test]
fn every_pristine_level_materializes_its_builtin_render_assets() {
    let bytes = std::sync::Arc::new(crate::test_support::pristine_smw_us_rom_bytes());
    std::thread::scope(|scope| {
        for worker in 0_u16..8 {
            let bytes = bytes.clone();
            scope.spawn(move || {
                let mut app = AppState::default();
                app.load_rom(bytes.as_ref().clone()).unwrap();
                let definition_map = lm_profile::load_smw_us_v1_standard_object_definition_map(
                    &app.project().unwrap().rom,
                )
                .unwrap();
                for level in (worker..0x200).step_by(8) {
                    app.dispatch(Command::SelectLevel(level)).unwrap();
                    let snapshot = app.controller_snapshot().unwrap();
                    let layer2_layout = editor_layer2_layout(&snapshot, level).unwrap();
                    let controller = LevelController::decode_with_layer2(
                        &snapshot,
                        lm_profile::smw_us_v1_vanilla_level_layout(),
                        layer2_layout,
                        &lm_level::SpriteLengthTable::standard(),
                    )
                    .unwrap_or_else(|error| panic!("level ${level:03X} model failed: {error}"));
                    assert!(
                        fatal_object_correction_edits(&controller, &definition_map)
                            .unwrap()
                            .is_empty(),
                        "pristine level ${level:03X} must not need fatal correction"
                    );
                    crate::vanilla_map16_preview::render(
                        snapshot.rom_bytes,
                        level,
                        controller.level().layer1.header,
                        false,
                        false,
                    )
                    .unwrap_or_else(|error| panic!("level ${level:03X} assets failed: {error}"));
                }
            });
        }
    });
}

#[test]
fn fatal_object_correction_is_one_staged_undo_boundary() {
    let mut bytes = crate::test_support::pristine_smw_us_rom_bytes();
    let mut source_app = AppState::default();
    source_app.load_rom(bytes.clone()).unwrap();
    source_app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let source_snapshot = source_app.controller_snapshot().unwrap();
    let source = LevelController::decode(
        &source_snapshot,
        lm_profile::smw_us_v1_vanilla_level_layout(),
        &SpriteLengthTable::standard(),
    )
    .unwrap();
    let (record_index, command) = source
        .level()
        .layer1
        .objects
        .records
        .iter()
        .enumerate()
        .find_map(|(index, record)| {
            (record.encoded().len() == 3 && record.command_id() != 0 && record.command_id() != 0x10)
                .then_some((index, record.command_id()))
        })
        .expect("pristine level 105 has an ordinary three-byte object");
    let family =
        match lm_profile::smw_us_v1_object_family(source.level().layer1.header.object_tileset()) {
            lm_profile::VanillaObjectFamily::Normal => 0,
            lm_profile::VanillaObjectFamily::Castle => 1,
            lm_profile::VanillaObjectFamily::Rope => 2,
            lm_profile::VanillaObjectFamily::Underground => 3,
            lm_profile::VanillaObjectFamily::GhostHouse => 4,
        };
    let table_offsets = [0x6a455, 0x6c19a, 0x6cd9a, 0x6d99a, 0x6e89a];
    let pointer = table_offsets[family] + (usize::from(command) - 1) * 3;
    bytes[pointer..pointer + 3].copy_from_slice(&[1, 2, 3]);

    let mut app = AppState::default();
    app.load_rom(bytes).unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut controller = LevelController::decode(
        &snapshot,
        lm_profile::smw_us_v1_vanilla_level_layout(),
        &SpriteLengthTable::standard(),
    )
    .unwrap();
    let map =
        lm_profile::load_smw_us_v1_standard_object_definition_map(&app.project().unwrap().rom)
            .unwrap();
    let edits = fatal_object_correction_edits(&controller, &map).unwrap();
    assert!(!edits.is_empty());
    assert!(edits.iter().any(|edit| {
        matches!(
            edit,
            ObjectEdit::SetCommandId {
                index,
                command_id: 0x10
            } if *index == record_index
        )
    }));

    controller
        .apply_edits(&[NativeLevelEdit::Objects(edits)])
        .unwrap();
    assert_eq!(
        controller.level().layer1.objects.records[record_index].command_id(),
        0x10
    );
    assert!(controller.is_modified());
    controller.undo();
    assert_eq!(
        controller.level().layer1.objects.records[record_index].command_id(),
        command
    );
    assert!(!controller.is_modified());
}

#[test]
fn diagnostic_write_pristine_512_renderer_manifest_when_requested() {
    use std::fmt::Write as _;

    let Ok(output) = std::env::var("LM_PRISTINE_512_RENDER_MANIFEST") else {
        return;
    };
    fn fnv1a(bytes: &[u8]) -> u64 {
        bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
        })
    }

    let bytes = crate::test_support::pristine_smw_us_rom_bytes();
    let image = RomImage::from_bytes(bytes.clone()).unwrap();
    let definition_map = lm_profile::load_smw_us_v1_standard_object_definition_map(&image).unwrap();
    let project = lm_project::Project::new(image);
    let layout = lm_profile::smw_us_v1_vanilla_level_layout();
    let lengths = SpriteLengthTable::standard();
    let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
    lm_render::install_lunar_magic_shared_extended_objects(&mut definitions).unwrap();
    lm_render::install_lunar_magic_shared_standard_objects(&mut definitions).unwrap();
    let mut manifest = String::from(
        "slot\tnative_renderable\tmode\tvertical\tobject_tileset\tsprite_tileset\tobjects\tobject_cells\tobject_hash\tsprites\tresolved_sprites\tnative_empty_sprites\tunresolved_sprites\tsprite_ids\n",
    );
    let mut native_renderable = 0_usize;

    for slot in 0_u16..0x200 {
        let level = project
            .load_level_slot(usize::from(slot), layout, &lengths)
            .unwrap_or_else(|error| panic!("level ${slot:03X} failed: {error}"));
        let header = level.layer1.header;
        let mode = lm_profile::smw_us_v1_level_mode(header.level_mode());
        let vertical = mode.vertical;
        let family = match lm_profile::smw_us_v1_object_family(header.object_tileset()) {
            lm_profile::VanillaObjectFamily::Normal => 0,
            lm_profile::VanillaObjectFamily::Castle => 1,
            lm_profile::VanillaObjectFamily::Rope => 2,
            lm_profile::VanillaObjectFamily::Underground => 3,
            lm_profile::VanillaObjectFamily::GhostHouse => 4,
        };
        let object_layout = lm_render::NativeLevelMap16Layout {
            width: if vertical { 27 } else { 512 },
            height: if vertical { 512 } else { 27 },
            page_stride: 0x1b0,
            base_cell: 0,
            vertical,
        };
        let report = lm_render::render_mapped_standard_object_stream(
            &level.layer1.objects,
            &definitions,
            definition_map.family(family).unwrap(),
            object_layout,
            VANILLA_EMPTY_MAP16_TILE,
        )
        .unwrap_or_else(|error| panic!("level ${slot:03X} objects failed: {error}"));
        assert!(report.missing_commands.is_empty(), "level ${slot:03X}");
        assert!(
            report.missing_extended_objects.is_empty(),
            "level ${slot:03X}"
        );

        let placements = level.sprites.native_placements();
        let mut resolved = 0_usize;
        let mut native_empty = 0_usize;
        let mut unresolved = 0_usize;
        let mut ids = std::collections::BTreeSet::new();
        let mut sequence_8a = 0_u8;
        for placement in &placements {
            ids.insert(placement.sprite_number);
            let preview = lm_render::render_lunar_magic_standard_sprite_with_mode(
                placement.sprite_number,
                standard_sprite_preview_mode(
                    placement,
                    vertical,
                    header.level_mode(),
                    header.sprite_tileset(),
                    level.sprites.header & 0x3f,
                    0,
                    sequence_8a,
                ),
            );
            if placement.sprite_number == 0x8a {
                sequence_8a = sequence_8a.saturating_add(1);
            }
            if preview.is_some() {
                resolved += 1;
            } else if lm_render::lunar_magic_standard_sprite_preview_source(placement.sprite_number)
                == lm_render::StandardSpritePreviewSource::NativeEmpty
            {
                native_empty += 1;
            } else {
                unresolved += 1;
            }
        }
        let id_text = ids
            .iter()
            .map(|id| format!("{id:02X}"))
            .collect::<Vec<_>>()
            .join(",");
        let renders_in_lunar_magic = !level.layer1.objects.records.is_empty();
        native_renderable += usize::from(renders_in_lunar_magic);
        writeln!(
            manifest,
            "{slot:03X}\t{}\t{:02X}\t{}\t{:02X}\t{:02X}\t{}\t{}\t{:016X}\t{}\t{}\t{}\t{}\t{}",
            u8::from(renders_in_lunar_magic),
            header.level_mode(),
            u8::from(vertical),
            header.object_tileset(),
            header.sprite_tileset(),
            level.layer1.objects.records.len(),
            report.painted_cells.len(),
            fnv1a(&report.cache.encode()),
            placements.len(),
            resolved,
            native_empty,
            unresolved,
            id_text,
        )
        .unwrap();
    }
    assert_eq!(native_renderable, 488);
    std::fs::write(output, manifest).unwrap();
}

#[test]
fn window_workspace_reserves_the_majority_for_the_canvas() {
    for width in [720.0_f32, 1_100.0, 1_600.0, 3_200.0] {
        let tools = workspace_tool_width(width, ROM_LEVEL_TOOL_PANEL_WIDTH);
        assert!(tools >= ROM_LEVEL_TOOL_PANEL_MIN_WIDTH);
        assert!(tools <= ROM_LEVEL_TOOL_PANEL_WIDTH);
        assert!(width - tools - ROM_LEVEL_WORKSPACE_DIVIDER_WIDTH >= ROM_LEVEL_CANVAS_MIN_WIDTH);
    }
}

#[test]
fn workspace_divider_honors_user_width_and_clamps_both_panes() {
    assert_eq!(workspace_tool_width(1_200.0, 360.0), 360.0);
    assert_eq!(
        workspace_tool_width(1_200.0, 100.0),
        ROM_LEVEL_TOOL_PANEL_MIN_WIDTH
    );
    assert_eq!(
        workspace_tool_width(700.0, 900.0),
        700.0 - ROM_LEVEL_CANVAS_MIN_WIDTH - ROM_LEVEL_WORKSPACE_DIVIDER_WIDTH
    );
}

#[test]
fn level_tools_default_to_the_exact_game_viewport_and_can_yield_the_complete_workspace() {
    let mut editor = VanillaLevelEditor::default();
    assert!(editor.tools_panel_visible());
    assert!(editor.game_preview());
    assert!(editor.snes_viewport());
    editor.tools_panel_visible = Some(false);
    assert!(!editor.tools_panel_visible());
    editor.tools_panel_visible = Some(true);
    assert!(editor.tools_panel_visible());
    editor.snes_viewport = Some(false);
    assert!(!editor.snes_viewport());
}

#[test]
fn entrance_scroll_is_clamped_to_the_measured_canvas_viewport() {
    for (requested, content, viewport, expected) in [
        (256.0, 432.0, 224.0, 208.0),
        (128.0, 432.0, 224.0, 128.0),
        (256.0, 432.0, 720.0, 0.0),
    ] {
        assert!(
            (clamped_scroll_offset(requested, content, viewport) - expected).abs() < f32::EPSILON
        );
    }
}

#[test]
fn canvas_screen_navigator_tracks_manual_scroll_across_zoom_and_bounds() {
    assert_eq!(canvas_navigation_screen(0.0, 16.0, 32), 0);
    assert_eq!(canvas_navigation_screen(255.0, 16.0, 32), 0);
    assert_eq!(canvas_navigation_screen(256.0, 16.0, 32), 1);
    assert_eq!(canvas_navigation_screen(512.0, 32.0, 32), 1);
    assert_eq!(canvas_navigation_screen(f32::MAX, 16.0, 4), 3);
    assert_eq!(canvas_navigation_screen(f32::NAN, 16.0, 32), 0);
    assert_eq!(canvas_navigation_screen(256.0, 0.0, 32), 0);
    assert_eq!(canvas_navigation_screen(256.0, 16.0, 0), 0);
}

#[test]
fn rendered_extended_object_is_not_repainted_as_a_stretched_marker() {
    let record = ObjectRecord::new(vec![0x10, 0x01, 0x41]).unwrap();
    assert!(marker_fallback_tile(&record, false).is_some());
    assert_eq!(marker_fallback_tile(&record, true), None);
}

#[test]
fn canvas_accepts_positioned_extended_objects_but_rejects_command_zero_controls() {
    assert!(ObjectRecord::is_positioned_object(
        &ObjectRecord::new(vec![0, 0, 4]).unwrap()
    ));
    assert!(ObjectRecord::is_positioned_object(
        &ObjectRecord::new(vec![0, 0x10, 0]).unwrap()
    ));
    for parameter in 0..=3 {
        assert!(!ObjectRecord::is_positioned_object(
            &ObjectRecord::new(vec![0, 0, parameter]).unwrap()
        ));
    }
}

#[test]
fn extended_catalog_filters_previews_and_places_the_selected_object() {
    let definitions = standard_object_definitions_for_tileset(0).unwrap();
    assert_eq!(
        extended_object_catalog_selectors(&definitions, "17"),
        [0x17]
    );
    assert!(
        extended_object_catalog_selectors(&definitions, "")
            .iter()
            .all(|selector| *selector >= 4)
    );
    let record = ObjectRecord::new(vec![0, 0, 0x17]).unwrap();
    let tiles = object_catalog_record_tiles(&record, &[0; 64], &definitions).unwrap();
    assert_eq!(tiles, [(0, 0, 0x12d)]);
    let alternate_definitions = standard_object_definitions_for_tileset(1).unwrap();
    assert_ne!(
        object_catalog_record_tiles(&record, &[0; 64], &alternate_definitions).unwrap(),
        tiles,
        "selector $17 preview must follow the active object-tileset substitution"
    );

    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x105,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    let before = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .native_placements()
        .len();
    editor.select_extended_object_from_catalog(0x17, false);
    assert_eq!(editor.object_form.command_id, 0);
    assert_eq!(editor.object_form.parameter, 0x17);
    assert_eq!(editor.placement_mode, Some(CanvasPlacementMode::Object));
    editor.place_object_at_canvas(
        egui::pos2(36.5, 8.5),
        egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(512.0, f32::from(NATIVE_LEVEL_MINOR_TILES)),
        ),
        1.0,
        false,
    );
    assert_eq!(editor.error, None);
    let records = &editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .records;
    assert_eq!(
        editor
            .controller
            .as_ref()
            .unwrap()
            .level()
            .layer1
            .objects
            .native_placements()
            .len(),
        before + 1
    );
    assert_eq!(records[editor.selected_object].command_id(), 0);
    assert_eq!(records[editor.selected_object].parameter(), 0x17);
    assert_eq!(editor.placement_mode, Some(CanvasPlacementMode::Object));
    editor.place_object_at_canvas(
        egui::pos2(52.5, 8.5),
        egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(512.0, f32::from(NATIVE_LEVEL_MINOR_TILES)),
        ),
        1.0,
        false,
    );
    assert_eq!(editor.error, None);
    assert_eq!(
        editor
            .controller
            .as_ref()
            .unwrap()
            .level()
            .layer1
            .objects
            .native_placements()
            .len(),
        before + 2
    );
    assert_eq!(editor.placement_mode, Some(CanvasPlacementMode::Object));
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one real-ROM workflow proves placement, drag, typed paste, ordering, and rejection"
)]
fn primary_canvas_places_and_drags_object_backed_layer2() {
    let _root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let bytes = crate::test_support::pristine_smw_us_rom_bytes();
    let image = RomImage::from_bytes(bytes.clone()).unwrap();
    let project = lm_project::Project::new(image);
    let level_layout = lm_profile::smw_us_v1_vanilla_level_layout();
    let layer2_layout = lm_profile::smw_us_v1_layer2_layout(&project.rom).unwrap();
    let lengths = SpriteLengthTable::standard();
    let (level, template) = (0..0x200)
        .find_map(|level| {
            let slot = project
                .load_level_slot(level, level_layout, &lengths)
                .ok()?;
            let layer2 = project
                .load_level_layer2(level, slot.layer1.header.level_mode(), layer2_layout)
                .ok()?;
            let lm_level::NativeLayer2Data::Objects(objects) = layer2 else {
                return None;
            };
            let template = objects
                .objects
                .records
                .iter()
                .find(|record| record.command_id() != 0)?
                .clone();
            Some((u16::try_from(level).ok()?, template))
        })
        .expect("pristine SMW must contain an object-backed Layer 2 level");

    let mut app = AppState::default();
    app.load_rom(bytes).unwrap();
    app.dispatch(Command::ExpandRom(lm_app::RomExpansionCommand {
        expected_revision: 0,
        mapper: Mapper::LoRom,
        target_logical_len: 0x10_0000,
        fill: 0xff,
        checksum_field: 0x7fdc,
    }))
    .unwrap();
    let expanded_baseline = app.project().unwrap().rom.logical_bytes().to_vec();
    app.dispatch(Command::SelectLevel(level)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    editor.layer2_object_form = ObjectForm::from_record(&template);
    editor.layer2_object_placement_template = Some(template.clone());
    let shortcut_baseline = match editor.controller.as_ref().unwrap().layer2().unwrap() {
        lm_level::NativeLayer2Data::Objects(objects) => objects.objects.clone(),
        lm_level::NativeLayer2Data::Tilemap(_) => unreachable!(),
    };
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Layer2Object);
    editor.apply_canvas_entity_shortcut(CanvasEntityShortcut::Duplicate);
    assert_eq!(
        match editor.controller.as_ref().unwrap().layer2().unwrap() {
            lm_level::NativeLayer2Data::Objects(objects) => objects.objects.records.len(),
            lm_level::NativeLayer2Data::Tilemap(_) => unreachable!(),
        },
        shortcut_baseline.records.len() + 1
    );
    editor.apply_canvas_entity_shortcut(CanvasEntityShortcut::Remove);
    assert_eq!(
        match editor.controller.as_ref().unwrap().layer2().unwrap() {
            lm_level::NativeLayer2Data::Objects(objects) => &objects.objects,
            lm_level::NativeLayer2Data::Tilemap(_) => unreachable!(),
        },
        &shortcut_baseline
    );
    assert_eq!(editor.canvas_entity_selection, None);
    editor.layer2_object_form = ObjectForm::from_record(&template);
    editor.layer2_object_placement_template = Some(template.clone());
    let toolbar_insert_baseline = match editor.controller.as_ref().unwrap().layer2().unwrap() {
        lm_level::NativeLayer2Data::Objects(objects) => objects.objects.native_placements().len(),
        lm_level::NativeLayer2Data::Tilemap(_) => unreachable!(),
    };
    let vertical = editor.controller.as_ref().is_some_and(|controller| {
        lm_profile::smw_us_v1_level_mode(controller.level().layer1.header.level_mode()).vertical
    });
    editor.canvas_geometry = Some(LevelCanvasGeometry {
        rect: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(6144.0, 384.0)),
        cell: ROM_LEVEL_CANVAS_CELL,
        major_tiles: 384,
        minor_tiles: 27,
        vertical,
    });
    editor.last_canvas_native_position = Some((17, 4));
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Layer2Object);
    editor.toolbar_insert_at_pointer(&egui::Context::default());
    let toolbar_inserted = match editor.controller.as_ref().unwrap().layer2().unwrap() {
        lm_level::NativeLayer2Data::Objects(objects) => objects.objects.native_placements(),
        lm_level::NativeLayer2Data::Tilemap(_) => unreachable!(),
    };
    assert_eq!(toolbar_inserted.len(), toolbar_insert_baseline + 1);
    assert!(toolbar_inserted.iter().any(|placement| {
        placement.record_index == editor.selected_layer2_object
            && placement.major == 17
            && placement.minor == 4
    }));
    assert!(editor.controller.as_mut().unwrap().undo());
    editor.layer2_object_form = ObjectForm::from_record(&template);
    editor.layer2_object_placement_template = Some(template.clone());
    let before_button_insert = match editor.controller.as_ref().unwrap().layer2().unwrap() {
        lm_level::NativeLayer2Data::Objects(objects) => objects.objects.records.len(),
        lm_level::NativeLayer2Data::Tilemap(_) => unreachable!(),
    };
    let expected_button_selection =
        object_insertion_index(editor.selected_layer2_object, before_button_insert);
    editor.insert_layer2_object_after_selection(before_button_insert);
    assert_eq!(editor.selected_layer2_object, expected_button_selection);
    assert_eq!(
        editor.layer2_object_form.encoded,
        crate::level_editor_forms::format_bytes(template.encoded())
    );
    let before = match editor.controller.as_ref().unwrap().layer2().unwrap() {
        lm_level::NativeLayer2Data::Objects(objects) => {
            assert_eq!(objects.objects.records.len(), before_button_insert + 1);
            objects.objects.records.len()
        }
        lm_level::NativeLayer2Data::Tilemap(_) => unreachable!(),
    };
    let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(6144.0, 384.0));
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Layer2Object);
    let duplicate_position = egui::pos2(ROM_LEVEL_CANVAS_CELL * 2.5, ROM_LEVEL_CANVAS_CELL * 3.5);
    editor.begin_secondary_duplicate_drag(
        duplicate_position,
        canvas,
        ROM_LEVEL_CANVAS_CELL,
        vertical,
    );
    assert!(editor.secondary_duplicate_drag);
    assert_eq!(
        editor.dragging_layer2_object,
        Some(editor.selected_layer2_object)
    );
    editor.finish_secondary_duplicate_drag(
        Some(duplicate_position),
        canvas,
        ROM_LEVEL_CANVAS_CELL,
        vertical,
    );
    assert!(!editor.secondary_duplicate_drag);
    let selected = editor.selected_layer2_object;
    let after_insert = match editor.controller.as_ref().unwrap().layer2().unwrap() {
        lm_level::NativeLayer2Data::Objects(objects) => objects.objects.records.len(),
        lm_level::NativeLayer2Data::Tilemap(_) => unreachable!(),
    };
    assert_eq!(after_insert, before + 1);
    let drag_target = if vertical {
        egui::pos2(ROM_LEVEL_CANVAS_CELL * 4.5, ROM_LEVEL_CANVAS_CELL * 18.5)
    } else {
        egui::pos2(ROM_LEVEL_CANVAS_CELL * 18.5, ROM_LEVEL_CANVAS_CELL * 4.5)
    };
    editor.move_layer2_object_to_canvas(
        selected,
        drag_target,
        canvas,
        ROM_LEVEL_CANVAS_CELL,
        vertical,
    );
    assert!(editor.controller.as_ref().unwrap().layer2_is_modified());
    assert!(editor.error.is_none());

    let clipboard = crate::native_clipboard::encode_level_object(&template).unwrap();
    let before_paste = match editor.controller.as_ref().unwrap().layer2().unwrap() {
        lm_level::NativeLayer2Data::Objects(objects) => objects.objects.records.len(),
        lm_level::NativeLayer2Data::Tilemap(_) => unreachable!(),
    };
    editor.paste_layer2_object(&clipboard, before_paste);
    let pasted_index = editor.selected_layer2_object;
    let pasted = match editor.controller.as_ref().unwrap().layer2().unwrap() {
        lm_level::NativeLayer2Data::Objects(objects) => {
            assert_eq!(objects.objects.records.len(), before_paste + 1);
            objects.objects.records[pasted_index].clone()
        }
        lm_level::NativeLayer2Data::Tilemap(_) => unreachable!(),
    };
    assert_eq!(pasted, template);
    editor.move_layer2_object(before_paste + 1, false);
    assert_eq!(editor.selected_layer2_object, pasted_index - 1);
    let reordered = match editor.controller.as_ref().unwrap().layer2().unwrap() {
        lm_level::NativeLayer2Data::Objects(objects) => {
            objects.objects.records[editor.selected_layer2_object].clone()
        }
        lm_level::NativeLayer2Data::Tilemap(_) => unreachable!(),
    };
    assert_eq!(reordered, template);
    let mut replacement = reordered.clone();
    replacement
        .set_parameter(replacement.parameter().wrapping_add(1))
        .unwrap();
    editor.apply_layer2_object_result(Ok(vec![ObjectEdit::Replace {
        index: editor.selected_layer2_object,
        record: replacement.clone(),
    }]));
    assert_eq!(
        editor.layer2_object_form.encoded,
        crate::level_editor_forms::format_bytes(replacement.encoded())
    );
    assert_eq!(
        editor.layer2_object_placement_template.as_ref(),
        Some(&replacement)
    );

    let removed = editor.selected_layer2_object;
    editor.apply_layer2_object_result(Ok(vec![ObjectEdit::Remove { index: removed }]));
    let records_after_remove = match editor.controller.as_ref().unwrap().layer2().unwrap() {
        lm_level::NativeLayer2Data::Objects(objects) => &objects.objects.records,
        lm_level::NativeLayer2Data::Tilemap(_) => unreachable!(),
    };
    assert_eq!(records_after_remove.len(), before_paste);
    assert_eq!(
        editor.layer2_object_form.encoded,
        crate::level_editor_forms::format_bytes(
            records_after_remove[editor.selected_layer2_object].encoded()
        )
    );
    let count_before_invalid = records_after_remove.len();
    editor.paste_layer2_object("not a typed object", count_before_invalid);
    let count_after_invalid = match editor.controller.as_ref().unwrap().layer2().unwrap() {
        lm_level::NativeLayer2Data::Objects(objects) => objects.objects.records.len(),
        lm_level::NativeLayer2Data::Tilemap(_) => unreachable!(),
    };
    assert_eq!(count_after_invalid, count_before_invalid);
    assert!(editor.error.is_some());

    editor.select_extended_object_from_catalog(0x10, true);
    assert_eq!(editor.layer2_object_form.command_id, 0);
    assert_eq!(editor.layer2_object_form.parameter, 0x10);
    assert_eq!(
        editor.placement_mode,
        Some(CanvasPlacementMode::Layer2Object)
    );
    editor.place_layer2_object_at_canvas(
        egui::pos2(ROM_LEVEL_CANVAS_CELL * 34.5, ROM_LEVEL_CANVAS_CELL * 5.5),
        canvas,
        ROM_LEVEL_CANVAS_CELL,
        vertical,
    );
    assert_eq!(editor.error, None);
    let records_after_extended = match editor.controller.as_ref().unwrap().layer2().unwrap() {
        lm_level::NativeLayer2Data::Objects(objects) => &objects.objects.records,
        lm_level::NativeLayer2Data::Tilemap(_) => unreachable!(),
    };
    assert_eq!(records_after_extended.len(), count_before_invalid + 1);
    assert_eq!(
        records_after_extended[editor.selected_layer2_object].command_id(),
        0
    );
    assert_eq!(
        records_after_extended[editor.selected_layer2_object].parameter(),
        0x10
    );
    assert_eq!(
        editor.placement_mode,
        Some(CanvasPlacementMode::Layer2Object)
    );

    let count_after_extended = records_after_extended
        .iter()
        .filter(|record| record.is_positioned_object())
        .count();
    editor.select_standard_object_from_catalog(1, true);
    assert_eq!(editor.layer2_object_form.command_id, 1);
    assert_eq!(editor.layer2_object_form.parameter, 0);
    assert!(editor.layer2_object_placement_template.is_none());
    assert_eq!(
        editor.placement_mode,
        Some(CanvasPlacementMode::Layer2Object)
    );
    editor.place_layer2_object_at_canvas(
        egui::pos2(ROM_LEVEL_CANVAS_CELL * 50.5, ROM_LEVEL_CANVAS_CELL * 6.5),
        canvas,
        ROM_LEVEL_CANVAS_CELL,
        vertical,
    );
    assert_eq!(editor.error, None);
    assert_eq!(
        editor.placement_mode,
        Some(CanvasPlacementMode::Layer2Object)
    );
    let records_after_standard = match editor.controller.as_ref().unwrap().layer2().unwrap() {
        lm_level::NativeLayer2Data::Objects(objects) => &objects.objects.records,
        lm_level::NativeLayer2Data::Tilemap(_) => unreachable!(),
    };
    assert_eq!(
        records_after_standard
            .iter()
            .filter(|record| record.is_positioned_object())
            .count(),
        count_after_extended + 1,
        "catalog placement adds one positioned standard object even if transition controls canonicalize"
    );
    assert_eq!(
        records_after_standard[editor.selected_layer2_object].command_id(),
        1
    );

    let count_after_standard = records_after_standard
        .iter()
        .filter(|record| record.is_positioned_object())
        .count();
    let custom_sidecar = lm_level::OscSidecar::decode(b"22\t2\t13\t0,0,10\n").unwrap();
    let custom_selector =
        lm_level::OscResolvedTable::from_sidecar(&custom_sidecar).objects()[0].selector;
    editor.select_custom_object_from_catalog(custom_selector, true);
    assert_eq!(
        editor.object_catalog_preview_selector,
        Some(custom_selector)
    );
    let custom_template = editor.layer2_object_placement_template.as_ref().unwrap();
    assert_eq!(custom_template.command_id(), 0x22);
    assert_eq!(custom_template.parameter(), 2);
    assert_eq!(custom_template.encoded(), &[0x40, 0x20, 2, 0]);
    assert_eq!(
        editor.placement_mode,
        Some(CanvasPlacementMode::Layer2Object)
    );
    editor.place_layer2_object_at_canvas(
        egui::pos2(ROM_LEVEL_CANVAS_CELL * 66.5, ROM_LEVEL_CANVAS_CELL * 7.5),
        canvas,
        ROM_LEVEL_CANVAS_CELL,
        vertical,
    );
    assert_eq!(editor.error, None);
    let records_after_custom = match editor.controller.as_ref().unwrap().layer2().unwrap() {
        lm_level::NativeLayer2Data::Objects(objects) => &objects.objects.records,
        lm_level::NativeLayer2Data::Tilemap(_) => unreachable!(),
    };
    assert_eq!(
        records_after_custom
            .iter()
            .filter(|record| record.is_positioned_object())
            .count(),
        count_after_standard + 1
    );
    let placed_custom = &records_after_custom[editor.selected_layer2_object];
    assert_eq!(placed_custom.command_id(), 0x22);
    assert_eq!(placed_custom.parameter(), 2);
    assert_eq!(placed_custom.encoded()[3], 0);

    let staged_layer2 = editor
        .controller
        .as_ref()
        .unwrap()
        .layer2()
        .unwrap()
        .clone();
    let command = prepare_commit(editor.controller.as_ref().unwrap(), &snapshot).unwrap();
    app.dispatch(command).unwrap();
    let reopened_slot = app
        .project()
        .unwrap()
        .load_level_slot(
            usize::from(level),
            level_layout,
            &SpriteLengthTable::standard(),
        )
        .unwrap();
    let reopened_layer2 = app
        .project()
        .unwrap()
        .load_level_layer2(
            usize::from(level),
            reopened_slot.layer1.header.level_mode(),
            layer2_layout,
        )
        .unwrap();
    assert_eq!(reopened_layer2, staged_layer2);
    app.dispatch(Command::Undo).unwrap();
    assert_eq!(
        app.project().unwrap().rom.logical_bytes(),
        expanded_baseline
    );
}

#[test]
fn pristine_switch_palace_level_opens_its_shared_vanilla_background() {
    let bytes = crate::test_support::pristine_smw_us_rom_bytes();
    let mut app = AppState::default();
    app.load_rom(bytes).unwrap();
    app.dispatch(Command::SelectLevel(0x1bc)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x1bc,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    assert!(editor.controller.is_some(), "{:?}", editor.error);
    assert!(editor.shared_vanilla_background);
}

#[test]
fn diagnostic_print_pristine_level_sprite_placements_when_requested() {
    let Ok(level) = std::env::var("LM_DIAGNOSTIC_LEVEL_SPRITES") else {
        return;
    };
    let level = u16::from_str_radix(level.trim_start_matches("0x"), 16).unwrap();
    let bytes = std::env::var("LM_DIAGNOSTIC_ROM")
        .map(|path| std::fs::read(path).unwrap())
        .unwrap_or_else(|_| crate::test_support::pristine_smw_us_rom_bytes());
    let mut app = AppState::default();
    app.load_rom(bytes).unwrap();
    app.dispatch(Command::SelectLevel(level)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    for placement in editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .sprites
        .native_placements()
    {
        let token =
            &editor.controller.as_ref().unwrap().level().sprites.tokens[placement.token_index];
        eprintln!("{placement:?} token={token:?}");
    }
}

#[test]
fn diagnostic_print_pristine_level_object_placements_when_requested() {
    let Ok(level) = std::env::var("LM_DIAGNOSTIC_LEVEL_OBJECTS") else {
        return;
    };
    let level = u16::from_str_radix(level.trim_start_matches("0x"), 16).unwrap();
    let bytes = std::env::var("LM_DIAGNOSTIC_ROM")
        .map(|path| std::fs::read(path).unwrap())
        .unwrap_or_else(|_| crate::test_support::pristine_smw_us_rom_bytes());
    let mut app = AppState::default();
    app.load_rom(bytes).unwrap();
    app.dispatch(Command::SelectLevel(level)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    let loaded = editor.controller.as_ref().unwrap().level();
    let vertical = lm_profile::smw_us_v1_level_mode(loaded.layer1.header.level_mode()).vertical;
    eprintln!(
        "header={:02X?} sprite-tileset={:02X} object-tileset={:02X}",
        loaded.layer1.header.encoded(),
        loaded.layer1.header.sprite_tileset(),
        loaded.layer1.header.object_tileset(),
    );
    for placement in loaded
        .layer1
        .objects
        .native_placements_for_orientation(vertical)
    {
        let record = &loaded.layer1.objects.records[placement.record_index];
        let (x, y) = placement.tile_coordinates(vertical);
        eprintln!(
            "object {} @({x},{y}) command={:02X} parameter={:02X} bytes={:02X?}",
            placement.record_index,
            record.command_id(),
            record.parameter(),
            record.encoded(),
        );
    }
}

#[test]
fn boss_battle_modes_classify_native_boss_sprite_streams() {
    let placement = |sprite_number, first_byte| lm_level::NativeSpritePlacement {
        token_index: 0,
        first_byte,
        extra_bits: 0,
        screen: 0,
        major: 0,
        minor: 0,
        sprite_number,
    };
    assert_eq!(
        boss_battle_kind(0x09, &[placement(0xa9, 0)], None),
        Some(BossBattleKind::Reznor)
    );
    assert_eq!(
        boss_battle_kind(0x10, &[placement(0xa0, 0)], None),
        Some(BossBattleKind::Bowser)
    );
    assert_eq!(
        boss_battle_kind(0x0b, &[placement(0x29, 0x3c)], None),
        Some(BossBattleKind::KoopaKid {
            identity: 3,
            rotating_platform: true,
        })
    );
    assert_eq!(
        boss_battle_kind(0, &[placement(0x29, 0x5c)], None),
        Some(BossBattleKind::KoopaKid {
            identity: 5,
            rotating_platform: false,
        })
    );
    assert_eq!(boss_battle_kind(0, &[placement(0x20, 0)], None), None);
    assert_eq!(
        boss_battle_kind(0x0b, &[placement(0x29, 0x70)], None),
        None,
        "undefined/custom controller identities must not alias Wendy"
    );
    let mut extended_replacement = placement(0x29, 0x30);
    extended_replacement.extra_bits = 2;
    assert_eq!(
        boss_battle_kind(0x0b, &[extended_replacement], None),
        None,
        "extended custom records must stay on the general sprite path"
    );
}

#[test]
fn boss_runtime_controller_expansion_covers_generated_fighters_and_helpers() {
    assert_eq!(WENDY_LEMMY_RUNTIME_FIGURES.len(), 3);
    assert_eq!(REZNOR_RUNTIME_FIGURES.len(), 4);
    assert_eq!(
        BOWSER_RUNTIME_HELPER_IDS,
        [0xa1, 0xa2, 0xa2, 0x33, 0x33, 0x33, 0x33, 0x7c]
    );
}

#[test]
fn every_vanilla_boss_family_selects_its_runtime_sprite_graphics() {
    for identity in 0..=6 {
        let files = boss_sprite_graphics_files(Some(BossBattleKind::KoopaKid {
            identity,
            rotating_platform: matches!(identity, 3 | 4),
        }));
        let expected = match identity {
            0..=2 => [0x00, 0x01, 0x24, 0x22],
            3 | 4 => [0x00, 0x01, 0x25, 0x22],
            5 | 6 => [0x00, 0x01, 0x0a, 0x22],
            _ => unreachable!(),
        };
        assert_eq!(
            files,
            Some(expected),
            "Koopaling identity {identity} selected the wrong runtime GFX"
        );
    }
    assert_eq!(
        boss_sprite_graphics_files(Some(BossBattleKind::Reznor)),
        Some([0x00, 0x01, 0x25, 0x22])
    );
    assert_eq!(
        boss_sprite_graphics_files(Some(BossBattleKind::Bowser)),
        Some([0x00, 0x0d, 0x24, 0x22])
    );
}

#[test]
fn pristine_boss_canvas_covers_every_vanilla_boss_family() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    let cases = [
        (0x093, Some(5)),
        (0x094, Some(6)),
        (0x095, None),
        (0x096, Some(4)),
        (0x097, Some(3)),
        (0x098, Some(2)),
        (0x099, Some(1)),
        (0x09a, Some(0)),
        (0x09b, None),
        // The same native controllers are legal outside the familiar
        // original boss-room range and must be parsed from their streams.
        (0x0e5, Some(0)),
        (0x1f6, Some(3)),
    ];
    for (level, identity) in cases {
        app.dispatch(Command::SelectLevel(level)).unwrap();
        let snapshot = app.controller_snapshot().unwrap();
        let mut editor = VanillaLevelEditor::default();
        editor.load(
            &snapshot,
            EditorKey {
                revision: snapshot.revision,
                level,
                sprite_lengths_signature: ssc_sprite_lengths_signature(None),
            },
            None,
        );
        let loaded = editor.controller.as_ref().unwrap().level();
        let kind = boss_battle_kind(
            loaded.layer1.header.level_mode(),
            &loaded.sprites.native_placements(),
            None,
        );
        match identity {
            Some(identity) => assert!(matches!(
                kind,
                Some(BossBattleKind::KoopaKid {
                    identity: actual,
                    ..
                }) if actual == identity
            )),
            None if level == 0x095 => assert_eq!(kind, Some(BossBattleKind::Reznor)),
            None => assert_eq!(kind, Some(BossBattleKind::Bowser)),
        }
    }
}

#[test]
fn animated_sprite_cache_is_scoped_to_tile_page_two() {
    assert!(!sprite_preview_uses_animated_page(0x0440));
    assert!(sprite_preview_uses_animated_page(0x0648));
    assert!(sprite_preview_uses_animated_page(0x8248));
}

#[test]
fn unresolved_sprite_markers_preserve_lunar_magics_native_empty_handlers() {
    // Dispatch $29 is a real built-in handler at $004C4D10. Only the three entries routed
    // to Lunar Magic's default empty handler suppress an unresolved marker.
    for sprite_number in [0xee, 0xf0, 0xf1] {
        assert!(!should_draw_unresolved_sprite_marker(true, sprite_number));
    }
    assert!(should_draw_unresolved_sprite_marker(true, 0x00));
    assert!(should_draw_unresolved_sprite_marker(true, 0x30));
    assert!(should_draw_unresolved_sprite_marker(true, 0xf6));
    assert!(should_draw_unresolved_sprite_marker(false, 0xee));
}

#[test]
fn translucent_standard_sprite_definitions_are_scoped_to_native_handlers() {
    assert_eq!(
        standard_sprite_preview_tint(0xe1, 0x1b8),
        egui::Color32::from_rgba_premultiplied(127, 127, 127, 128)
    );
    assert_eq!(
        standard_sprite_preview_tint(0xe1, 0x114),
        egui::Color32::WHITE
    );
    assert_eq!(
        standard_sprite_preview_tint(0xe0, 0x1b8),
        egui::Color32::WHITE
    );
    assert_eq!(
        standard_sprite_preview_tint(0x90, 0x1c0),
        egui::Color32::from_rgba_premultiplied(127, 127, 127, 128)
    );
    assert_eq!(
        standard_sprite_preview_tint(0x90, 0x1f3),
        egui::Color32::from_rgba_premultiplied(127, 127, 127, 128)
    );
    assert_eq!(
        standard_sprite_preview_tint(0x90, 0x1bf),
        egui::Color32::WHITE
    );
    assert_eq!(
        sprite_preview_source_tint(Some(0xe1), 0x1b8),
        egui::Color32::from_rgba_premultiplied(127, 127, 127, 128)
    );
    assert_eq!(
        sprite_preview_source_tint(None, 0x1b8),
        egui::Color32::WHITE
    );
}

#[test]
fn object_form_constructs_native_three_byte_record() {
    let form = ObjectForm {
        encoded: String::new(),
        command_id: 0x31,
        parameter: 0x42,
        first_coordinate: 5,
        second_coordinate: 6,
        advances_screen: true,
        screen_jump: None,
        screen_exit: None,
        extended_command27_size: None,
    };
    let record = form.ordinary_record().unwrap();
    assert_eq!(record.encoded(), &[0xe5, 0x16, 0x42]);
    assert_eq!(ObjectForm::from_record(&record).command_id, 0x31);
}

#[test]
fn raw_object_form_round_trips_every_native_extension_shape() {
    for bytes in [
        vec![0x01, 0x10, 0x20],
        vec![0x40, 0x20, 0x80, 0x99],
        vec![0x40, 0x70, 0x01, 0x00, 0xaa],
        vec![0x40, 0x70, 0x01, 0x80, 0xaa, 0xbb],
        vec![0x40, 0x70, 0x01, 0xc0, 0xaa, 0xbb, 0x02],
        vec![0x40, 0x70, 0x81, 0xc0, 0xaa, 0xbb, 0x02, 0xcc],
    ] {
        let record = ObjectRecord::new(bytes.clone()).unwrap();
        let form = ObjectForm::from_record(&record);
        assert_eq!(form.raw_record().unwrap().encoded(), bytes);
    }
}

#[test]
fn raw_object_form_rejects_declared_length_mismatch_atomically() {
    let record = ObjectRecord::new(vec![0x40, 0x70, 0x81, 0xc0, 0xaa, 0xbb, 0x02, 0xcc]).unwrap();
    let mut form = ObjectForm::from_record(&record);
    form.encoded = "40 70 81 C0 AA BB 02".into();
    assert!(form.raw_record().is_err());
    assert_eq!(
        record.encoded(),
        &[0x40, 0x70, 0x81, 0xc0, 0xaa, 0xbb, 0x02, 0xcc]
    );
    form.encoded = "40 70 01 C0 AA BB 02 CC".into();
    assert!(form.raw_record().is_err());
    form.encoded = "GG 70 01".into();
    assert!(form.raw_record().is_err());
}

#[test]
fn object_form_rejects_out_of_range_values() {
    assert!(
        ObjectForm {
            command_id: 0x40,
            ..ObjectForm::default()
        }
        .ordinary_record()
        .is_err()
    );
}

#[test]
fn object_form_recognizes_both_native_screen_jump_encodings() {
    let low_first = ObjectRecord::new(vec![0x0d, 0x0c, 1]).unwrap();
    assert_eq!(
        ObjectForm::from_record(&low_first).screen_jump,
        Some((lm_level::ScreenJumpEncoding::FirstLow, 0x0c0d))
    );
    let high_first = ObjectRecord::new(vec![0x1c, 0x0d, 3]).unwrap();
    assert_eq!(
        ObjectForm::from_record(&high_first).screen_jump,
        Some((lm_level::ScreenJumpEncoding::FirstHigh, 0x1c0d))
    );
    assert_eq!(
        ObjectForm::from_record(&ObjectRecord::new(vec![0, 0, 0]).unwrap()).screen_jump,
        None
    );
}

#[test]
fn screen_jump_components_bound_every_valid_value_and_preserve_encoding_order() {
    use lm_level::ScreenJumpEncoding::{FirstHigh, FirstLow};

    for (encoding, packed, components) in [
        (FirstLow, 0x0f1f, (0x1f, 0x0f)),
        (FirstHigh, 0x1f0f, (0x1f, 0x0f)),
        (FirstLow, 0x0c0d, (0x0d, 0x0c)),
        (FirstHigh, 0x1c0d, (0x1c, 0x0d)),
    ] {
        assert_eq!(screen_jump_components(encoding, packed), components);
        assert_eq!(
            pack_screen_jump_components(encoding, components.0, components.1),
            packed
        );
    }

    assert_eq!(pack_screen_jump_components(FirstLow, 0xff, 0xff), 0x0f1f);
    assert_eq!(pack_screen_jump_components(FirstHigh, 0xff, 0xff), 0x1f0f);
}

#[test]
fn screen_jump_resolution_label_distinguishes_native_and_out_of_range_targets() {
    use lm_level::ScreenJumpEncoding::FirstLow;

    assert!(screen_jump_resolution_label(FirstLow, 0x0305).contains("Resolved screen: 08"));
    let out_of_range = screen_jump_resolution_label(FirstLow, 0x0f1f);
    assert!(out_of_range.contains("Resolved screen: 30"));
    assert!(out_of_range.contains("outside 00-1F"));
}

#[test]
fn applied_screen_jump_form_reloads_the_original_encoding_and_exact_target() {
    for (source, requested) in [(vec![0x0d, 0x0c, 1], 0x0f1f), (vec![0x1c, 0x0d, 3], 0x1f0f)] {
        let source = ObjectRecord::new(source).unwrap();
        let encoding = source.screen_jump().unwrap().encoding;
        let mut form = ObjectForm::from_record(&source);
        form.screen_jump = Some((encoding, requested));
        let edits = object_field_edits(&form, 0, Some(&source)).unwrap();
        let [
            ObjectEdit::SetScreenJumpTarget {
                index: 0,
                packed_target,
            },
        ] = edits.as_slice()
        else {
            panic!("screen-jump form must stage one semantic edit");
        };
        assert_eq!(*packed_target, requested);
        let mut staged = source.clone();
        staged.set_screen_jump_target(*packed_target).unwrap();
        let refreshed = selected_object_form(std::slice::from_ref(&staged), 0).unwrap();
        assert_eq!(refreshed.screen_jump, Some((encoding, requested)));
    }
}

#[test]
fn object_form_recognizes_native_screen_exit_fields() {
    let compact = ObjectRecord::new(vec![0x85, 0x0a, 0, 0x34]).unwrap();
    assert_eq!(
        ObjectForm::from_record(&compact).screen_exit,
        Some((5, 0x0a34))
    );
    let extended = ObjectRecord::new(vec![0x1f, 0, 2, 0xde, 0xbc]).unwrap();
    assert_eq!(
        ObjectForm::from_record(&extended).screen_exit,
        Some((0x1f, 0xbcde))
    );
}

#[test]
fn applied_screen_exit_form_reloads_canonical_flag_and_encoding_shape() {
    let source = ObjectRecord::new(vec![0x85, 0x0a, 0, 0x34]).unwrap();
    for (requested, expected, encoded_len) in [(0, 0x0400, 4), (0x1000, 0x1400, 5)] {
        let mut form = ObjectForm::from_record(&source);
        form.screen_exit = Some((0x1f, requested));
        let edits = object_field_edits(&form, 0, Some(&source)).unwrap();
        let [ObjectEdit::Replace { index: 0, record }] = edits.as_slice() else {
            panic!("screen-exit form must stage one replacement");
        };
        assert_eq!(record.encoded().len(), encoded_len);
        assert_eq!(record.encoded()[0] & 0x80, 0x80);
        let refreshed = selected_object_form(std::slice::from_ref(record), 0).unwrap();
        assert_eq!(refreshed.screen_exit, Some((0x1f, expected)));
        assert_eq!(
            refreshed.encoded,
            crate::level_editor_forms::format_bytes(record.encoded())
        );
    }

    let mut invalid = ObjectForm::from_record(&source);
    invalid.screen_exit = Some((0x20, 0));
    assert!(object_field_edits(&invalid, 0, Some(&source)).is_err());
    assert_eq!(source.encoded(), &[0x85, 0x0a, 0, 0x34]);
}

#[test]
fn authenticated_object_resize_fields_preserve_unowned_parameter_bits() {
    use lm_render::StandardObjectResizeModel::{
        Fixed, MajorNibble, MinorByte, MinorNibble, ParameterNibbles,
    };

    assert_eq!(
        set_standard_object_major_tiles(ParameterNibbles, 0xab, 4).unwrap(),
        0x3b
    );
    assert_eq!(
        set_standard_object_minor_tiles(ParameterNibbles, 0xab, 5).unwrap(),
        0xa4
    );
    assert_eq!(
        set_standard_object_major_tiles(MajorNibble, 0x2d, 16).unwrap(),
        0xfd
    );
    assert_eq!(
        set_standard_object_minor_tiles(
            MinorNibble {
                fixed_major_tiles: 2,
            },
            0xc8,
            1,
        )
        .unwrap(),
        0xc0
    );
    assert_eq!(
        set_standard_object_minor_tiles(
            MinorByte {
                fixed_major_tiles: 3,
            },
            0,
            256,
        )
        .unwrap(),
        0xff
    );
    assert!(set_standard_object_major_tiles(Fixed, 0x55, 2).is_err());
    assert!(set_standard_object_minor_tiles(MajorNibble, 0x55, 2).is_err());
    assert!(set_standard_object_major_tiles(ParameterNibbles, 0, 0).is_err());
    assert!(set_standard_object_minor_tiles(ParameterNibbles, 0, 17).is_err());
    assert!(
        set_standard_object_minor_tiles(
            MinorByte {
                fixed_major_tiles: 3,
            },
            0,
            257,
        )
        .is_err()
    );
}

#[test]
fn extended_command27_form_replaces_only_recovered_size_and_semantic_fields() {
    let record = ObjectRecord::new(vec![0x41, 0x72, 0x84, 0xc3, 0xaa, 0xbb, 0x06, 0xdd]).unwrap();
    let mut form = ObjectForm::from_record(&record);
    assert_eq!(form.extended_command27_size, Some((5, 7)));
    form.first_coordinate = 3;
    form.second_coordinate = 4;
    form.extended_command27_size = Some((128, 64));
    let edits = object_field_edits(&form, 2, Some(&record)).unwrap();
    let [
        ObjectEdit::Replace {
            index,
            record: replacement,
        },
    ] = edits.as_slice()
    else {
        panic!("extended command $27 must remain one lossless replacement");
    };
    assert_eq!(*index, 2);
    assert_eq!(
        replacement.encoded(),
        &[0x43, 0x74, 0xff, 0xc3, 0xaa, 0xbb, 0x3f, 0xdd]
    );
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "keeps the raw form, semantic resize, canvas resize, ROM reopen, and undo assertions in one end-to-end fixture"
)]
fn extended_command27_form_and_canvas_commit_reopen_and_undo_in_pristine_rom() {
    let _root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let source = crate::test_support::pristine_smw_us_rom_bytes();
    let mut app = AppState::default();
    app.load_rom(source).unwrap();
    app.dispatch(Command::ExpandRom(lm_app::RomExpansionCommand {
        expected_revision: 0,
        mapper: Mapper::LoRom,
        target_logical_len: 0x10_0000,
        fill: 0xff,
        checksum_field: 0x7fdc,
    }))
    .unwrap();
    let expanded_baseline = app.project().unwrap().rom.logical_bytes().to_vec();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut controller = LevelController::decode(
        &snapshot,
        lm_profile::smw_us_v1_vanilla_level_layout(),
        &SpriteLengthTable::standard(),
    )
    .unwrap();
    let index = controller.level().layer1.objects.records.len();
    let record = ObjectRecord::new(vec![0x41, 0x72, 0x84, 0xc3, 0xaa, 0xbb, 0x06, 0xdd]).unwrap();
    controller
        .apply_edits(&[NativeLevelEdit::Objects(vec![ObjectEdit::Insert {
            index,
            record: record.clone(),
        }])])
        .unwrap();
    let mut raw_form = ObjectForm::from_record(&record);
    raw_form.encoded = "41 72 84 C3 11 22 06 EE".into();
    let raw_record = raw_form.raw_record().unwrap();
    controller
        .apply_edits(&[NativeLevelEdit::Objects(vec![ObjectEdit::Replace {
            index,
            record: raw_record.clone(),
        }])])
        .unwrap();
    let mut form = ObjectForm::from_record(&raw_record);
    form.extended_command27_size = Some((128, 64));
    controller
        .apply_edits(&[NativeLevelEdit::Objects(
            object_field_edits(&form, index, Some(&raw_record)).unwrap(),
        )])
        .unwrap();
    let current = controller.level().layer1.objects.records[index].clone();
    let placement = controller
        .level()
        .layer1
        .objects
        .native_placements()
        .into_iter()
        .find(|placement| placement.record_index == index)
        .unwrap();
    let vertical =
        lm_profile::smw_us_v1_level_mode(controller.level().layer1.header.level_mode()).vertical;
    let (origin_x, origin_y) = placement.tile_coordinates(vertical);
    let canvas = egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        rom_canvas_size(512, 32, vertical, ROM_LEVEL_CANVAS_CELL),
    );
    let resized = resized_standard_object_record_at_canvas_position(
        &current,
        placement,
        lm_render::StandardObjectResizeModel::ExtendedCommand27Axes,
        egui::pos2(
            (f32::from(origin_x) + 4.5) * ROM_LEVEL_CANVAS_CELL,
            (f32::from(origin_y) + 5.5) * ROM_LEVEL_CANVAS_CELL,
        ),
        canvas,
        ROM_LEVEL_CANVAS_CELL,
        vertical,
    )
    .unwrap();
    controller
        .apply_edits(&[NativeLevelEdit::Objects(vec![ObjectEdit::Replace {
            index,
            record: resized,
        }])])
        .unwrap();
    let expected = controller.level().layer1.objects.records[index].clone();
    assert_eq!(expected.extended_command27_tile_size(), Some((5, 6)));
    assert_eq!(
        expected.encoded(),
        &[0x41, 0x72, 0x84, 0xc3, 0x11, 0x22, 0x05, 0xee]
    );
    app.dispatch(prepare_commit(&controller, &snapshot).unwrap())
        .unwrap();
    let reopened = app
        .project()
        .unwrap()
        .load_level_slot(
            0x105,
            lm_profile::smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .unwrap();
    assert_eq!(reopened.layer1.objects.records[index], expected);
    app.dispatch(Command::Undo).unwrap();
    assert_eq!(
        app.project().unwrap().rom.logical_bytes(),
        expanded_baseline
    );
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "keeps clipboard conversion, revision rejection, canvas placement, ROM reopen, and undo in one application-backed fixture"
)]
fn direct_map16_clipboard_rectangle_places_reopens_and_undoes_in_pristine_rom() {
    let source = crate::test_support::pristine_smw_us_rom_bytes();
    let mut app = AppState::default();
    app.load_rom(source).unwrap();
    app.dispatch(Command::ExpandRom(RomExpansionCommand {
        expected_revision: 0,
        mapper: Mapper::LoRom,
        target_logical_len: 0x10_0000,
        fill: 0xff,
        checksum_field: 0x7fdc,
    }))
    .unwrap();
    let expanded_baseline = app.project().unwrap().rom.logical_bytes().to_vec();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let key = EditorKey {
        revision: snapshot.revision,
        level: 0x105,
        sprite_lengths_signature: ssc_sprite_lengths_signature(None),
    };
    let mut editor = VanillaLevelEditor::default();
    editor.load(&snapshot, key, None);
    let rectangle = lm_app::NativeMap16Clipboard::from_rectangle(
        0x4000,
        3,
        2,
        vec![lm_level::Map16Tile::default(); 6],
    )
    .unwrap();
    let text = crate::native_clipboard::encode_native_map16_rectangle(&rectangle).unwrap();
    let revision = editor.controller.as_ref().unwrap().revision();
    let original_template = editor.object_placement_template.clone();

    editor.stage_direct_map16_rectangle(&text, key, revision + 1);
    assert_eq!(editor.object_placement_template, original_template);
    assert!(editor.error.as_deref().unwrap().contains("level changed"));

    editor.stage_direct_map16_rectangle(&text, key, revision);
    let staged = editor.object_placement_template.as_ref().unwrap().clone();
    assert_eq!(staged.encoded(), &[0x40, 0x90, 2, 0xc0, 0, 0x12, 1]);
    assert_eq!(
        staged.direct_map16_fields(),
        Some(lm_level::DirectMap16Rectangle {
            source_tile: 0x4000,
            pattern_width: 3,
            pattern_height: 2,
            output_width: 3,
            output_height: 2,
        })
    );
    assert_eq!(editor.placement_mode, Some(CanvasPlacementMode::Object));

    let vertical = lm_profile::smw_us_v1_level_mode(
        editor
            .controller
            .as_ref()
            .unwrap()
            .level()
            .layer1
            .header
            .level_mode(),
    )
    .vertical;
    let canvas = egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        rom_canvas_size(512, 32, vertical, ROM_LEVEL_CANVAS_CELL),
    );
    editor.place_object_at_canvas(
        egui::pos2(2.5 * ROM_LEVEL_CANVAS_CELL, 3.5 * ROM_LEVEL_CANVAS_CELL),
        canvas,
        ROM_LEVEL_CANVAS_CELL,
        vertical,
    );
    assert!(editor.error.is_none(), "{:?}", editor.error);
    let placed = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .records[editor.selected_object]
        .clone();
    assert_eq!(placed.direct_map16_fields(), staged.direct_map16_fields());
    assert_ne!(placed.coordinate_nibbles(), staged.coordinate_nibbles());

    let placement = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .native_placements_for_orientation(vertical)
        .into_iter()
        .find(|placement| placement.record_index == editor.selected_object)
        .unwrap();
    let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
    lm_render::install_lunar_magic_shared_extended_objects(&mut definitions).unwrap();
    lm_render::install_lunar_magic_shared_standard_objects(&mut definitions).unwrap();
    let render_layout = lm_render::NativeLevelMap16Layout {
        width: if vertical { 32 } else { 512 },
        height: if vertical { 512 } else { 32 },
        page_stride: 0x1b0,
        base_cell: 0,
        vertical,
    };
    let preview = lm_render::render_mapped_standard_object_placement(
        &placed,
        placement,
        &definitions,
        editor.active_standard_object_handler_map().unwrap(),
        render_layout,
        VANILLA_EMPTY_MAP16_TILE,
    )
    .unwrap()
    .unwrap();
    let (placed_x, placed_y) = placement.tile_coordinates(vertical);
    assert_eq!(
        preview
            .get(render_layout, usize::from(placed_x), usize::from(placed_y))
            .unwrap(),
        0x4000
    );
    assert_eq!(
        preview
            .get(
                render_layout,
                usize::from(placed_x) + 2,
                usize::from(placed_y) + 1,
            )
            .unwrap(),
        0x4012
    );

    app.dispatch(prepare_commit(editor.controller.as_ref().unwrap(), &snapshot).unwrap())
        .unwrap();
    let reopened = app
        .project()
        .unwrap()
        .load_level_slot(
            0x105,
            lm_profile::smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .unwrap();
    assert!(reopened.layer1.objects.records.contains(&placed));
    app.dispatch(Command::Undo).unwrap();
    assert_eq!(
        app.project().unwrap().rom.logical_bytes(),
        expanded_baseline
    );
}

#[test]
fn direct_map16_clipboard_conversion_rejects_source_outside_object_namespace() {
    let rectangle = lm_app::NativeMap16Clipboard::from_rectangle(
        0x8000,
        1,
        1,
        vec![lm_level::Map16Tile::default()],
    )
    .unwrap();
    let text = crate::native_clipboard::encode_native_map16_rectangle(&rectangle).unwrap();
    assert!(
        direct_map16_rectangle_from_clipboard(&text)
            .unwrap_err()
            .contains("InvalidDirectMap16Source")
    );
}

#[test]
fn custom_sprite_definitions_use_only_the_m16_domain() {
    let mut bytes = vec![0; lm_level::M16Sidecar::ENCODED_LEN];
    bytes[8..16].copy_from_slice(&[0x11, 0x11, 0x22, 0x22, 0x33, 0x33, 0x44, 0x44]);
    let m16 =
        lm_app::NativeMap16SidecarDocument::M16(lm_level::M16Sidecar::decode(&bytes).unwrap());
    let s16 =
        lm_app::NativeMap16SidecarDocument::S16(lm_level::S16Sidecar::decode(&bytes).unwrap());

    assert_eq!(
        external_sprite_definition(Some(&m16), 1),
        Some([0x1111, 0x2222, 0x3333, 0x4444])
    );
    assert_eq!(external_sprite_definition(Some(&s16), 1), None);
    assert_eq!(external_sprite_definition(Some(&m16), 0x400), None);
}

#[test]
fn map16_paints_distinguish_base_external_and_unresolved_tiles() {
    let bytes = vec![0; lm_level::M16Sidecar::ENCODED_LEN];
    let m16 =
        lm_app::NativeMap16SidecarDocument::M16(lm_level::M16Sidecar::decode(&bytes).unwrap());
    let s16 =
        lm_app::NativeMap16SidecarDocument::S16(lm_level::S16Sidecar::decode(&bytes).unwrap());
    assert_eq!(
        map16_paint_source(0x1ff, None),
        Map16PaintSource::Base(0x1ff)
    );
    assert_eq!(
        map16_paint_source(0x200, Some(&m16)),
        Map16PaintSource::Custom(lm_level::Map16Tile::default())
    );
    assert_eq!(
        map16_paint_source(0x200, None),
        Map16PaintSource::Unresolved
    );
    assert_eq!(
        map16_paint_source(0x200, Some(&s16)),
        Map16PaintSource::Unresolved
    );
    assert_eq!(
        map16_paint_source(0x400, Some(&m16)),
        Map16PaintSource::Unresolved
    );
    assert_eq!(
        map16_paint_source(0x4001, Some(&m16)),
        Map16PaintSource::Unresolved
    );
    assert_eq!(unresolved_map16_label(0x4001), "4001");
}

#[test]
fn custom_object_selection_bounds_include_negative_and_extended_display_parts() {
    let origin = egui::pos2(100.0, 100.0);
    let encoded = egui::Rect::from_min_size(
        origin,
        egui::vec2(ROM_LEVEL_CANVAS_CELL, ROM_LEVEL_CANVAS_CELL),
    );
    let parts = [
        lm_render::CustomObjectPreviewTile {
            tile: 0x123,
            x: -8,
            y: 4,
        },
        lm_render::CustomObjectPreviewTile {
            tile: 0x124,
            x: 32,
            y: -16,
        },
    ];

    assert_eq!(
        custom_object_display_rect(encoded, origin, &parts, ROM_LEVEL_CANVAS_CELL),
        egui::Rect::from_min_max(egui::pos2(94.0, 88.0), egui::pos2(136.0, 115.0))
    );
    assert_eq!(
        custom_object_display_rect(encoded, origin, &[], ROM_LEVEL_CANVAS_CELL),
        encoded
    );
}

#[test]
fn pristine_standard_object_artwork_expands_interactive_footprints() {
    let _root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let image = RomImage::from_bytes(crate::test_support::pristine_smw_us_rom_bytes()).unwrap();
    let definition_map = lm_profile::load_smw_us_v1_standard_object_definition_map(&image).unwrap();
    let project = lm_project::Project::new(image);
    let level_layout = lm_profile::smw_us_v1_vanilla_level_layout();
    let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
    lm_render::install_lunar_magic_shared_extended_objects(&mut definitions).unwrap();
    lm_render::install_lunar_magic_shared_standard_objects(&mut definitions).unwrap();
    let canvas = egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(512.0 * ROM_LEVEL_CANVAS_CELL, 16.0 * ROM_LEVEL_CANVAS_CELL),
    );
    let mut expanded = None;

    'levels: for level_number in 0..0x200 {
        let Ok(level) =
            project.load_level_slot(level_number, level_layout, &SpriteLengthTable::standard())
        else {
            continue;
        };
        let header = level.layer1.header;
        let vertical = lm_profile::smw_us_v1_level_mode(header.level_mode()).vertical;
        let variant = match lm_profile::smw_us_v1_object_family(header.object_tileset()) {
            lm_profile::VanillaObjectFamily::Normal => 0,
            lm_profile::VanillaObjectFamily::Castle => 1,
            lm_profile::VanillaObjectFamily::Rope => 2,
            lm_profile::VanillaObjectFamily::Underground => 3,
            lm_profile::VanillaObjectFamily::GhostHouse => 4,
        };
        let handler_map = definition_map.family(variant).unwrap();
        let layout = lm_render::NativeLevelMap16Layout {
            width: if vertical { 16 } else { 512 },
            height: if vertical { 512 } else { 16 },
            page_stride: 0x1b0,
            base_cell: 0,
            vertical,
        };
        for placement in level.layer1.objects.native_placements() {
            let record = &level.layer1.objects.records[placement.record_index];
            let encoded = encoded_object_rect(canvas, placement, vertical, ROM_LEVEL_CANVAS_CELL);
            let Ok(Some(cache)) = lm_render::render_mapped_standard_object_placement(
                record,
                placement,
                &definitions,
                handler_map,
                layout,
                u16::MAX,
            ) else {
                continue;
            };
            let rendered = standard_object_cache_display_rect(
                encoded,
                canvas,
                layout,
                &cache,
                ROM_LEVEL_CANVAS_CELL,
            );
            if rendered != encoded {
                expanded = Some((level_number, record.command_id(), encoded, rendered));
                break 'levels;
            }
        }
    }

    let (level, command, encoded, rendered) =
        expanded.expect("pristine SMW must contain artwork beyond a generic parameter span");
    assert!(
        rendered.contains(encoded.min) && rendered.contains(encoded.max),
        "level {level:03X} command {command:02X} lost its encoded footprint"
    );
}

#[test]
fn every_pristine_level_object_has_authenticated_builtin_artwork() {
    let _root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let image = RomImage::from_bytes(crate::test_support::pristine_smw_us_rom_bytes()).unwrap();
    let definition_map = lm_profile::load_smw_us_v1_standard_object_definition_map(&image).unwrap();
    let project = lm_project::Project::new(image);
    let level_layout = lm_profile::smw_us_v1_vanilla_level_layout();
    let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
    lm_render::install_lunar_magic_shared_extended_objects(&mut definitions).unwrap();
    lm_render::install_lunar_magic_shared_standard_objects(&mut definitions).unwrap();
    let mut loaded_levels = 0;
    let mut missing = Vec::new();

    for level_number in 0..0x200 {
        let level = project
            .load_level_slot(level_number, level_layout, &SpriteLengthTable::standard())
            .unwrap_or_else(|error| panic!("level {level_number:03X} failed to load: {error}"));
        loaded_levels += 1;
        let header = level.layer1.header;
        let vertical = lm_profile::smw_us_v1_level_mode(header.level_mode()).vertical;
        let family = match lm_profile::smw_us_v1_object_family(header.object_tileset()) {
            lm_profile::VanillaObjectFamily::Normal => 0,
            lm_profile::VanillaObjectFamily::Castle => 1,
            lm_profile::VanillaObjectFamily::Rope => 2,
            lm_profile::VanillaObjectFamily::Underground => 3,
            lm_profile::VanillaObjectFamily::GhostHouse => 4,
        };
        let handler_map = definition_map.family(family).unwrap();
        let layout = lm_render::NativeLevelMap16Layout {
            width: if vertical { 27 } else { 512 },
            height: if vertical { 512 } else { 27 },
            page_stride: 0x1b0,
            base_cell: 0,
            vertical,
        };
        for placement in level
            .layer1
            .objects
            .native_placements_for_orientation(vertical)
        {
            let record = &level.layer1.objects.records[placement.record_index];
            if record.command_id() == 0 && record.parameter() < 4 {
                continue;
            }
            match lm_render::render_mapped_standard_object_placement(
                record,
                placement,
                &definitions,
                handler_map,
                layout,
                VANILLA_EMPTY_MAP16_TILE,
            ) {
                Ok(Some(_))
                | Err(lm_render::StandardObjectRenderError::Cache(
                    lm_render::NativeLevelMap16CacheError::CellOutOfRange(_),
                )) => {}
                Ok(None) => {
                    missing.push((level_number, record.command_id(), record.parameter()));
                }
                Err(error) => panic!(
                    "level {level_number:03X} record {} failed to render: {error}",
                    placement.record_index
                ),
            }
        }
    }

    assert_eq!(loaded_levels, 0x200);
    missing.sort_unstable();
    missing.dedup();
    assert!(
        missing.is_empty(),
        "pristine levels with missing built-in artwork: {missing:02X?}"
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn pristine_level_105_has_authenticated_artwork_for_every_renderable_object() {
    let _root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let image = RomImage::from_bytes(crate::test_support::pristine_smw_us_rom_bytes()).unwrap();
    let definition_map = lm_profile::load_smw_us_v1_standard_object_definition_map(&image).unwrap();
    let project = lm_project::Project::new(image);
    let level = project
        .load_level_slot(
            0x105,
            lm_profile::smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .unwrap();
    let family = match lm_profile::smw_us_v1_object_family(level.layer1.header.object_tileset()) {
        lm_profile::VanillaObjectFamily::Normal => 0,
        lm_profile::VanillaObjectFamily::Castle => 1,
        lm_profile::VanillaObjectFamily::Rope => 2,
        lm_profile::VanillaObjectFamily::Underground => 3,
        lm_profile::VanillaObjectFamily::GhostHouse => 4,
    };
    let handler_map = definition_map.family(family).unwrap();
    let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
    lm_render::install_lunar_magic_shared_extended_objects(&mut definitions).unwrap();
    lm_render::install_lunar_magic_shared_standard_objects(&mut definitions).unwrap();
    let layout = lm_render::NativeLevelMap16Layout {
        width: 512,
        height: 32,
        page_stride: 0x1b0,
        base_cell: 0,
        vertical: false,
    };
    let placements = level.layer1.objects.native_placements();
    assert_eq!(placements[0].tile_coordinates(false), (0, 24));
    assert_eq!(placements[1].tile_coordinates(false), (4, 23));
    assert_eq!(handler_map[0x3f], 17);
    let ground = lm_render::render_mapped_standard_object_placement(
        &level.layer1.objects.records[placements[0].record_index],
        placements[0],
        &definitions,
        handler_map,
        layout,
        u16::MAX,
    )
    .unwrap()
    .unwrap();
    assert_eq!(ground.get(layout, 0, 24).unwrap(), 0x100);
    assert_eq!(ground.get(layout, 10, 24).unwrap(), 0x100);
    assert_eq!(ground.get(layout, 0, 25).unwrap(), 0x03f);
    let first_bush = lm_render::render_mapped_standard_object_placement(
        &level.layer1.objects.records[placements[1].record_index],
        placements[1],
        &definitions,
        handler_map,
        layout,
        u16::MAX,
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        [
            first_bush.get(layout, 4, 23).unwrap(),
            first_bush.get(layout, 5, 23).unwrap(),
            first_bush.get(layout, 6, 23).unwrap(),
        ],
        [0x073, 0x074, 0x079]
    );
    assert_eq!(first_bush.get(layout, 4, 24).unwrap(), u16::MAX);
    let missing = placements
        .into_iter()
        .filter_map(|placement| {
            let record = &level.layer1.objects.records[placement.record_index];
            if record.command_id() == 0 && record.parameter() < 4 {
                return None;
            }
            match lm_render::render_mapped_standard_object_placement(
                record,
                placement,
                &definitions,
                handler_map,
                layout,
                u16::MAX,
            ) {
                Ok(Some(_))
                | Err(lm_render::StandardObjectRenderError::Cache(
                    lm_render::NativeLevelMap16CacheError::CellOutOfRange(_),
                )) => None,
                Ok(None) => Some((
                    placement.record_index,
                    record.command_id(),
                    handler_map[usize::from(record.command_id())],
                    format!("missing at {placement:?}, bytes={:02X?}", record.encoded()),
                )),
                Err(error) => Some((
                    placement.record_index,
                    record.command_id(),
                    handler_map[usize::from(record.command_id())],
                    format!("{error} at {placement:?}, bytes={:02X?}", record.encoded()),
                )),
            }
        })
        .collect::<Vec<_>>();
    assert!(missing.is_empty(), "missing mapped artwork: {missing:02X?}");
}

#[test]
fn pristine_level_107_uses_lunar_magic_object_axes_without_cache_overflow() {
    let image = RomImage::from_bytes(crate::test_support::pristine_smw_us_rom_bytes()).unwrap();
    let definition_map = lm_profile::load_smw_us_v1_standard_object_definition_map(&image).unwrap();
    let project = lm_project::Project::new(image);
    let level = project
        .load_level_slot(
            0x107,
            lm_profile::smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .unwrap();
    let handler_map = definition_map.family(4).unwrap();
    let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
    lm_render::install_lunar_magic_shared_extended_objects(&mut definitions).unwrap();
    lm_render::install_lunar_magic_shared_standard_objects(&mut definitions).unwrap();
    let layout = lm_render::NativeLevelMap16Layout {
        width: 512,
        height: 27,
        page_stride: 0x1b0,
        base_cell: 0,
        vertical: false,
    };
    let placements = level.layer1.objects.native_placements();
    for placement in placements.iter().copied() {
        let record = &level.layer1.objects.records[placement.record_index];
        lm_render::render_mapped_standard_object_placement(
            record,
            placement,
            &definitions,
            handler_map,
            layout,
            VANILLA_EMPTY_MAP16_TILE,
        )
        .unwrap_or_else(|error| {
            panic!(
                "record {} command {:02X} handler {} failed: {error}",
                placement.record_index,
                record.command_id(),
                handler_map[usize::from(record.command_id())]
            )
        });
    }

    let render = |index: usize| {
        let placement = placements[index];
        lm_render::render_mapped_standard_object_placement(
            &level.layer1.objects.records[placement.record_index],
            placement,
            &definitions,
            handler_map,
            layout,
            VANILLA_EMPTY_MAP16_TILE,
        )
        .unwrap()
        .unwrap()
    };
    let ground = render(0);
    assert_eq!(ground.get(layout, 0, 24).unwrap(), 0x10a);
    assert_eq!(ground.get(layout, 42, 24).unwrap(), 0x10c);
    assert_eq!(ground.get(layout, 1, 25).unwrap(), 0x078);
    assert_eq!(ground.get(layout, 1, 26).unwrap(), 0x079);

    let wide_rectangle = render(2);
    assert_eq!(wide_rectangle.get(layout, 26, 20).unwrap(), 0x15e);
    assert_eq!(wide_rectangle.get(layout, 38, 20).unwrap(), 0x15e);
    assert_eq!(
        wide_rectangle.get(layout, 26, 21).unwrap(),
        VANILLA_EMPTY_MAP16_TILE
    );

    let capped_run = render(6);
    assert_eq!(capped_run.get(layout, 42, 21).unwrap(), 0x10a);
    assert_eq!(capped_run.get(layout, 47, 21).unwrap(), 0x10b);
    assert_eq!(capped_run.get(layout, 48, 21).unwrap(), 0x10c);
}

#[test]
fn diagnostic_pristine_level_matches_lunar_magic_map16_cache_when_requested() {
    let (Ok(slot), Ok(cache_path)) = (
        std::env::var("LM_LEVEL_SLOT"),
        std::env::var("LM_LEVEL_MAP16_CACHE"),
    ) else {
        return;
    };
    let slot = usize::from_str_radix(&slot, 16).unwrap();
    let live =
        lm_render::NativeLevelMap16Cache::decode(&std::fs::read(cache_path).unwrap()).unwrap();
    let image = RomImage::from_bytes(crate::test_support::pristine_smw_us_rom_bytes()).unwrap();
    let definition_map = lm_profile::load_smw_us_v1_standard_object_definition_map(&image).unwrap();
    let project = lm_project::Project::new(image);
    let level = project
        .load_level_slot(
            slot,
            lm_profile::smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .unwrap();
    let vertical = lm_profile::smw_us_v1_level_mode(level.layer1.header.level_mode()).vertical;
    let secondary_base_cell =
        lm_profile::smw_us_v1_secondary_layer_cache_base_cell(level.layer1.header.level_mode());
    if std::env::var_os("LM_DUMP_OBJECTS").is_some() {
        eprintln!(
            "header={:02X?} mode={:02X} background-palette={} foreground-palette={} sprite-palette={} background-color={} object-tileset={}",
            level.layer1.header.encoded(),
            level.layer1.header.level_mode(),
            level.layer1.header.background_palette(),
            level.layer1.header.foreground_palette(),
            level.layer1.header.sprite_palette(),
            level.layer1.header.background_color(),
            level.layer1.header.object_tileset(),
        );
        eprintln!(
            "raw object records: {}",
            level
                .layer1
                .objects
                .records
                .iter()
                .enumerate()
                .map(|(index, record)| format!("{index}:{:02X?}", record.encoded()))
                .collect::<Vec<_>>()
                .join(" ")
        );
        for placement in level
            .layer1
            .objects
            .native_placements_for_orientation(vertical)
        {
            let record = &level.layer1.objects.records[placement.record_index];
            let (x, y) = placement.tile_coordinates(vertical);
            eprintln!(
                "object {} @({x},{y}) command={:02X} parameter={:02X} bytes={:02X?}",
                placement.record_index,
                record.command_id(),
                record.parameter(),
                record.encoded()
            );
        }
        eprintln!(
            "raw sprite tokens: {}",
            level
                .sprites
                .tokens
                .iter()
                .enumerate()
                .map(|(index, token)| format!("{index}:{token:?}"))
                .collect::<Vec<_>>()
                .join(" ")
        );
        for placement in level.sprites.native_placements() {
            eprintln!(
                "sprite {} @{:?} number={:02X} first={:02X} extra-bits={}",
                placement.token_index,
                placement.tile_coordinates(vertical),
                placement.sprite_number,
                placement.first_byte,
                placement.extra_bits,
            );
        }
    }
    let major_tiles = usize::from(
        object_stream_major_tiles(&level.layer1.objects.records).max(
            u16::from(
                lm_profile::smw_us_v1_level_mode(level.layer1.header.level_mode())
                    .editor_major_screens,
            )
            .saturating_mul(16),
        ),
    );
    let layout = lm_render::NativeLevelMap16Layout {
        width: if vertical { 32 } else { major_tiles },
        height: if vertical { major_tiles } else { 27 },
        page_stride: 0x1b0,
        base_cell: 0,
        vertical,
    };
    let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
    lm_render::install_lunar_magic_shared_extended_objects(&mut definitions).unwrap();
    lm_render::install_lunar_magic_tileset_extended_objects(
        &mut definitions,
        level.layer1.header.object_tileset(),
    )
    .unwrap();
    lm_render::install_lunar_magic_shared_standard_objects(&mut definitions).unwrap();
    let family = match lm_profile::smw_us_v1_object_family(level.layer1.header.object_tileset()) {
        lm_profile::VanillaObjectFamily::Normal => 0,
        lm_profile::VanillaObjectFamily::Castle => 1,
        lm_profile::VanillaObjectFamily::Rope => 2,
        lm_profile::VanillaObjectFamily::Underground => 3,
        lm_profile::VanillaObjectFamily::GhostHouse => 4,
    };
    let handler_map = definition_map.family(family).unwrap();
    if std::env::var_os("LM_DUMP_OBJECTS").is_some() {
        eprintln!(
            "handler map: {}",
            handler_map
                .iter()
                .enumerate()
                .map(|(command, handler)| format!("{command:02X}:{handler}"))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
    let rendered = lm_render::render_mapped_standard_object_stream(
        &level.layer1.objects,
        &definitions,
        handler_map,
        layout,
        VANILLA_EMPTY_MAP16_TILE,
    )
    .unwrap()
    .cache;
    let layer2_rendered = project
        .load_level_layer2(
            slot,
            level.layer1.header.level_mode(),
            lm_profile::smw_us_v1_layer2_layout(&project.rom).unwrap(),
        )
        .ok()
        .and_then(|layer2| {
            let lm_level::NativeLayer2Data::Objects(layer2) = layer2 else {
                return None;
            };
            if std::env::var_os("LM_DUMP_OBJECTS").is_some() {
                eprintln!(
                    "raw Layer 2 object records: {}",
                    layer2
                        .objects
                        .records
                        .iter()
                        .enumerate()
                        .map(|(index, record)| { format!("{index}:{:02X?}", record.encoded()) })
                        .collect::<Vec<_>>()
                        .join(" ")
                );
                for placement in layer2.objects.native_placements() {
                    eprintln!(
                        "Layer 2 object {} horizontal={:?} swapped={:?}",
                        placement.record_index,
                        placement.tile_coordinates(false),
                        placement.tile_coordinates(true),
                    );
                }
            }
            let layer2_layout = lm_render::NativeLevelMap16Layout {
                base_cell: secondary_base_cell,
                ..layout
            };
            Some((
                lm_render::render_mapped_standard_object_stream(
                    &layer2.objects,
                    &definitions,
                    handler_map,
                    layer2_layout,
                    VANILLA_EMPTY_MAP16_TILE,
                )
                .unwrap()
                .cache,
                layer2.objects,
            ))
        });
    if let Some((layer2, _)) = layer2_rendered.as_ref() {
        let layer2_layout = lm_render::NativeLevelMap16Layout {
            base_cell: secondary_base_cell,
            ..layout
        };
        let layer2_mismatches = (0..layout.width)
            .flat_map(|x| (0..layout.height).map(move |y| (x, y)))
            .filter_map(|(x, y)| {
                let actual = layer2.get(layer2_layout, x, y).unwrap();
                let expected = live.get(layer2_layout, x, y).unwrap();
                (actual != expected).then_some((x, y, actual, expected))
            })
            .collect::<Vec<_>>();
        eprintln!(
            "level {slot:03X} Layer 2 cache mismatches {} / {}",
            layer2_mismatches.len(),
            layout.width * layout.height,
        );
        for (x, y, actual, expected) in layer2_mismatches.iter().take(100) {
            eprintln!("L2 x={x:03} y={y:03} rust={actual:03X} wine={expected:03X}");
        }
        assert!(layer2_mismatches.is_empty());
    }
    let mut mismatches = Vec::new();
    for x in 0..layout.width {
        for y in 0..layout.height {
            let index = lm_render::NativeLevelMap16Cache::cell_index(layout, x, y);
            let actual = if rendered.was_written(index) {
                rendered.get(layout, x, y).unwrap()
            } else {
                layer2_rendered
                    .as_ref()
                    .map_or(VANILLA_EMPTY_MAP16_TILE, |(layer2, _)| {
                        layer2
                            .get(
                                lm_render::NativeLevelMap16Layout {
                                    base_cell: secondary_base_cell,
                                    ..layout
                                },
                                x,
                                y,
                            )
                            .unwrap()
                    })
            };
            let expected = live.get(layout, x, y).unwrap();
            if actual != expected {
                mismatches.push((x, y, actual, expected));
            }
        }
    }
    eprintln!(
        "level {slot:03X}, vertical={vertical}, tileset={}, mismatches {} / {}",
        level.layer1.header.object_tileset(),
        mismatches.len(),
        layout.width * layout.height,
    );
    if !mismatches.is_empty() {
        let mut owners = vec![None; layout.width * layout.height];
        let mut previous = lm_render::NativeLevelMap16Cache::filled(VANILLA_EMPTY_MAP16_TILE);
        for end in 1..=level.layer1.objects.records.len() {
            let prefix = lm_level::ObjectStream {
                records: level.layer1.objects.records[..end].to_vec(),
            };
            let next = lm_render::render_mapped_standard_object_stream(
                &prefix,
                &definitions,
                handler_map,
                layout,
                VANILLA_EMPTY_MAP16_TILE,
            )
            .unwrap()
            .cache;
            for x in 0..layout.width {
                for y in 0..layout.height {
                    if next.get(layout, x, y).unwrap() != previous.get(layout, x, y).unwrap() {
                        owners[y * layout.width + x] = Some(end - 1);
                    }
                }
            }
            previous = next;
        }
        let mut layer2_owners = vec![None; layout.width * layout.height];
        if let Some((_, layer2_objects)) = layer2_rendered.as_ref() {
            let layer2_layout = lm_render::NativeLevelMap16Layout {
                base_cell: secondary_base_cell,
                ..layout
            };
            let mut previous = lm_render::NativeLevelMap16Cache::filled(VANILLA_EMPTY_MAP16_TILE);
            for end in 1..=layer2_objects.records.len() {
                let prefix = lm_level::ObjectStream {
                    records: layer2_objects.records[..end].to_vec(),
                };
                let next = lm_render::render_mapped_standard_object_stream(
                    &prefix,
                    &definitions,
                    handler_map,
                    layer2_layout,
                    VANILLA_EMPTY_MAP16_TILE,
                )
                .unwrap()
                .cache;
                for x in 0..layout.width {
                    for y in 0..layout.height {
                        if next.get(layout, x, y).unwrap() != previous.get(layout, x, y).unwrap() {
                            layer2_owners[y * layout.width + x] = Some(end - 1);
                        }
                    }
                }
                previous = next;
            }
        }
        for &(x, y, actual, expected) in mismatches.iter().take(100) {
            let owner = owners[y * layout.width + x].map_or_else(
                || {
                    layer2_owners[y * layout.width + x].map_or_else(
                        || "unwritten".to_owned(),
                        |owner| {
                            let (_, layer2_objects) = layer2_rendered.as_ref().unwrap();
                            let record = &layer2_objects.records[owner];
                            let placement = layer2_objects
                                .native_placements()
                                .into_iter()
                                .find(|placement| placement.record_index == owner)
                                .unwrap();
                            let (placement_x, placement_y) =
                                placement.tile_coordinates(vertical);
                            format!(
                                "L2:{owner}@({placement_x},{placement_y}): command={:02X} handler={} parameter={:02X}",
                                record.command_id(),
                                handler_map[usize::from(record.command_id())],
                                record.parameter(),
                            )
                        },
                    )
                },
                |owner| {
                    let record = &level.layer1.objects.records[owner];
                    let placement = level
                        .layer1
                        .objects
                        .native_placements()
                        .into_iter()
                        .find(|placement| placement.record_index == owner)
                        .unwrap();
                    let (placement_x, placement_y) = placement.tile_coordinates(vertical);
                    format!(
                        "{owner}@({placement_x},{placement_y}): command={:02X} handler={} parameter={:02X}",
                        record.command_id(),
                        handler_map[usize::from(record.command_id())],
                        record.parameter(),
                    )
                },
            );
            eprintln!("x={x:03} y={y:03} rust={actual:03X} wine={expected:03X} owner={owner}");
        }
    }
    assert!(mismatches.is_empty());
}

#[test]
fn diagnostic_pristine_level_matches_lunar_magic_layer2_cache_when_requested() {
    let (Ok(slot), Ok(cache_path)) = (
        std::env::var("LM_LEVEL_SLOT"),
        std::env::var("LM_LEVEL_LAYER2_CACHE"),
    ) else {
        return;
    };
    let slot = u16::from_str_radix(&slot, 16).unwrap();
    let live = std::fs::read(cache_path).unwrap();
    assert_eq!(live.len(), lm_level::NATIVE_LAYER2_TILEMAP_LEN);

    let bytes = crate::test_support::pristine_smw_us_rom_bytes();
    let mut app = AppState::default();
    app.load_rom(bytes).unwrap();
    app.dispatch(Command::SelectLevel(slot)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut layout = editor_layer2_layout(&snapshot, slot).unwrap();
    if let (Some(layout), Ok(offset)) = (
        layout.as_mut(),
        std::env::var("LM_LEVEL_LAYER2_POINTER_OFFSET"),
    ) {
        layout.pointers.offset =
            usize::from_str_radix(offset.trim_start_matches("0x"), 16).unwrap();
    }
    let controller = LevelController::decode_with_layer2(
        &snapshot,
        lm_profile::smw_us_v1_vanilla_level_layout(),
        layout,
        &SpriteLengthTable::standard(),
    )
    .unwrap();
    let lm_level::NativeLayer2Data::Tilemap(rust) =
        controller.layer2().expect("level must have Layer 2 data")
    else {
        panic!("level uses object-backed Layer 2");
    };
    eprintln!(
        "header={:02X?} mode={:02X}",
        controller.level().layer1.header.encoded(),
        controller.level().layer1.header.level_mode()
    );
    if let Ok(path) = std::env::var("LM_DUMP_RUST_LAYER2") {
        std::fs::write(path, rust).unwrap();
    }
    let mismatches = rust
        .chunks_exact(2)
        .zip(live.chunks_exact(2))
        .enumerate()
        .filter(|(_, (rust, live))| rust != live)
        .map(|(index, (rust, live))| {
            (
                index,
                u16::from_le_bytes([rust[0], rust[1]]),
                u16::from_le_bytes([live[0], live[1]]),
            )
        })
        .collect::<Vec<_>>();
    let rust_words = rust
        .chunks_exact(2)
        .map(|word| u16::from_le_bytes([word[0], word[1]]))
        .collect::<Vec<_>>();
    let live_words = live
        .chunks_exact(2)
        .map(|word| u16::from_le_bytes([word[0], word[1]]))
        .collect::<Vec<_>>();
    let best_rotation = (0..live_words.len())
        .map(|rotation| {
            let differences = rust_words
                .iter()
                .enumerate()
                .filter(|(index, word)| **word != live_words[(index + rotation) % live_words.len()])
                .count();
            (differences, rotation)
        })
        .min()
        .unwrap();
    eprintln!(
        "level {slot:03X}: {} Layer 2 mismatches / {} cells; best rotation={best_rotation:?}; first={:?}",
        mismatches.len(),
        live.len() / 2,
        mismatches.iter().take(16).collect::<Vec<_>>()
    );
    assert!(mismatches.is_empty());
}

#[test]
fn pristine_level_102_matches_live_snes_map16_rows_around_high_tide() {
    let _root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let image = RomImage::from_bytes(crate::test_support::pristine_smw_us_rom_bytes()).unwrap();
    let definition_map = lm_profile::load_smw_us_v1_standard_object_definition_map(&image).unwrap();
    let project = lm_project::Project::new(image);
    let level = project
        .load_level_slot(
            0x102,
            lm_profile::smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .unwrap();
    let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
    lm_render::install_lunar_magic_shared_extended_objects(&mut definitions).unwrap();
    lm_render::install_lunar_magic_shared_standard_objects(&mut definitions).unwrap();
    let layout = lm_render::NativeLevelMap16Layout {
        width: 512,
        height: 27,
        page_stride: 0x1b0,
        base_cell: 0,
        vertical: false,
    };
    let report = lm_render::render_mapped_standard_object_stream(
        &level.layer1.objects,
        &definitions,
        definition_map.family(2).unwrap(),
        layout,
        VANILLA_EMPTY_MAP16_TILE,
    )
    .unwrap();
    let expected = [
        [
            0x025, 0x025, 0x073, 0x074, 0x074, 0x074, 0x074, 0x074, 0x074, 0x074, 0x074, 0x075,
            0x025, 0x025, 0x025, 0x025,
        ],
        [
            0x107, 0x108, 0x108, 0x108, 0x108, 0x108, 0x108, 0x108, 0x108, 0x108, 0x108, 0x108,
            0x108, 0x108, 0x108, 0x109,
        ],
        [
            0x025, 0x073, 0x074, 0x074, 0x074, 0x074, 0x074, 0x074, 0x074, 0x074, 0x074, 0x074,
            0x074, 0x074, 0x075, 0x025,
        ],
    ];
    for (row_offset, expected_row) in expected.into_iter().enumerate() {
        let y = 18 + row_offset;
        for (x, tile) in expected_row.into_iter().enumerate() {
            assert_eq!(
                report.cache.get(layout, x, y).unwrap(),
                tile,
                "live Snes9x Map16 mismatch at ({x}, {y})"
            );
        }
    }
    for y in 21..27 {
        for (x, tile) in expected[2].into_iter().enumerate() {
            assert_eq!(
                report.cache.get(layout, x, y).unwrap(),
                tile,
                "live Snes9x Map16 mismatch at ({x}, {y})"
            );
        }
    }
}

#[test]
fn pristine_level_108_matches_live_snes_vertical_slope_rows() {
    let _root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let image = RomImage::from_bytes(crate::test_support::pristine_smw_us_rom_bytes()).unwrap();
    let definition_map = lm_profile::load_smw_us_v1_standard_object_definition_map(&image).unwrap();
    let project = lm_project::Project::new(image);
    let level = project
        .load_level_slot(
            0x108,
            lm_profile::smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .unwrap();
    let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
    lm_render::install_lunar_magic_shared_extended_objects(&mut definitions).unwrap();
    lm_render::install_lunar_magic_shared_standard_objects(&mut definitions).unwrap();
    let layout = lm_render::NativeLevelMap16Layout {
        width: 32,
        height: 512,
        page_stride: 0x1b0,
        base_cell: 0,
        vertical: true,
    };
    let report = lm_render::render_mapped_standard_object_stream(
        &level.layer1.objects,
        &definitions,
        definition_map.family(3).unwrap(),
        layout,
        VANILLA_EMPTY_MAP16_TILE,
    )
    .unwrap();
    assert_eq!(report.rendered_objects, 11);
    assert!(report.missing_commands.is_empty());
    assert!(report.missing_extended_objects.is_empty());
    assert_eq!(
        rendered_standard_object_canvas_extent(
            &level.layer1.objects.records,
            definition_map.family(3).unwrap(),
            true,
        ),
        Some((43, 16))
    );
    let live_nonblank = [
        (10, 14, 0x1ca),
        (11, 14, 0x1cc),
        (2, 15, 0x1aa),
        (3, 15, 0x1af),
        (4, 15, 0x196),
        (5, 15, 0x19b),
        (6, 15, 0x1a0),
        (7, 15, 0x1a5),
        (8, 15, 0x1ca),
        (9, 15, 0x1cc),
        (10, 15, 0x1cb),
        (11, 15, 0x1cd),
        (2, 16, 0x1e2),
        (3, 16, 0x1e4),
        (4, 16, 0x1de),
        (5, 16, 0x1e6),
        (6, 16, 0x1e6),
        (7, 16, 0x1e0),
        (8, 16, 0x1cb),
        (9, 16, 0x1cd),
        (10, 16, 0x1f1),
        (11, 16, 0x1f2),
        (8, 17, 0x1f1),
        (9, 17, 0x1f2),
    ];
    for y in 14..=17 {
        for x in 0..27 {
            let expected = live_nonblank
                .iter()
                .find_map(|&(live_x, live_y, tile)| (live_x == x && live_y == y).then_some(tile))
                .unwrap_or(VANILLA_EMPTY_MAP16_TILE);
            assert_eq!(
                report.cache.get(layout, x, y).unwrap(),
                expected,
                "live Snes9x vertical Map16 mismatch at ({x}, {y})"
            );
        }
    }
}

#[test]
fn pristine_level_109_clips_vertical_plane_edge_artwork() {
    let image = RomImage::from_bytes(crate::test_support::pristine_smw_us_rom_bytes()).unwrap();
    let definition_map = lm_profile::load_smw_us_v1_standard_object_definition_map(&image).unwrap();
    let project = lm_project::Project::new(image);
    let level = project
        .load_level_slot(
            0x109,
            lm_profile::smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .unwrap();
    let vertical = true;
    let handler_map = definition_map.family(3).unwrap();
    assert_eq!(
        rendered_standard_object_canvas_extent(&level.layer1.objects.records, handler_map, true,),
        Some((112, 32))
    );
    let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
    lm_render::install_lunar_magic_shared_extended_objects(&mut definitions).unwrap();
    lm_render::install_lunar_magic_shared_standard_objects(&mut definitions).unwrap();
    let layout = lm_render::NativeLevelMap16Layout {
        width: 32,
        height: 512,
        page_stride: 0x1b0,
        base_cell: 0,
        vertical,
    };
    let report = lm_render::render_mapped_standard_object_stream(
        &level.layer1.objects,
        &definitions,
        handler_map,
        layout,
        VANILLA_EMPTY_MAP16_TILE,
    )
    .unwrap();
    assert_eq!(report.rendered_objects, 159);
    assert!(report.missing_commands.is_empty());
    assert!(report.missing_extended_objects.is_empty());
}

#[test]
#[allow(clippy::too_many_lines)]
fn pristine_standard_object_resize_commits_reopens_and_undoes() {
    let _root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let source = crate::test_support::pristine_smw_us_rom_bytes();
    let image = RomImage::from_bytes(source.clone()).unwrap();
    let definition_map = lm_profile::load_smw_us_v1_standard_object_definition_map(&image).unwrap();
    let project = lm_project::Project::new(image);
    let level_layout = lm_profile::smw_us_v1_vanilla_level_layout();
    let mut definitions = lm_render::StandardObjectDefinitionSet::empty();
    lm_render::install_lunar_magic_shared_extended_objects(&mut definitions).unwrap();
    lm_render::install_lunar_magic_shared_standard_objects(&mut definitions).unwrap();
    let mut candidate = None;

    'levels: for level_number in 0..0x200 {
        let Ok(level) =
            project.load_level_slot(level_number, level_layout, &SpriteLengthTable::standard())
        else {
            continue;
        };
        let family = match lm_profile::smw_us_v1_object_family(level.layer1.header.object_tileset())
        {
            lm_profile::VanillaObjectFamily::Normal => 0,
            lm_profile::VanillaObjectFamily::Castle => 1,
            lm_profile::VanillaObjectFamily::Rope => 2,
            lm_profile::VanillaObjectFamily::Underground => 3,
            lm_profile::VanillaObjectFamily::GhostHouse => 4,
        };
        let handler_map = definition_map.family(family).unwrap();
        for (index, record) in level.layer1.objects.records.iter().enumerate() {
            let Some(model) = definitions.mapped_resize_model(record, handler_map) else {
                continue;
            };
            let parameter = record.parameter();
            let resized = match model {
                lm_render::StandardObjectResizeModel::ParameterNibbles
                | lm_render::StandardObjectResizeModel::MajorNibble => {
                    let current = (parameter >> 4) + 1;
                    let next = if current == 16 { 15 } else { current + 1 };
                    set_standard_object_major_tiles(model, parameter, next).unwrap()
                }
                lm_render::StandardObjectResizeModel::SwappedParameterNibbles => {
                    let current = (parameter & 0x0f) + 1;
                    let next = if current == 16 { 15 } else { current + 1 };
                    set_standard_object_major_tiles(model, parameter, next).unwrap()
                }
                lm_render::StandardObjectResizeModel::MinorNibble { .. } => {
                    let current = (parameter & 0x0f) + 1;
                    let next = if current == 16 { 15 } else { current + 1 };
                    set_standard_object_minor_tiles(model, parameter, u16::from(next)).unwrap()
                }
                lm_render::StandardObjectResizeModel::MinorByte { .. } => {
                    let current = u16::from(parameter) + 1;
                    let next = if current == 256 { 255 } else { current + 1 };
                    set_standard_object_minor_tiles(model, parameter, next).unwrap()
                }
                lm_render::StandardObjectResizeModel::MajorByte { .. } => {
                    let current = u16::from(parameter) + 1;
                    let next = if current == 256 { 255 } else { current + 1 };
                    set_standard_object_major_byte_tiles(model, next).unwrap()
                }
                lm_render::StandardObjectResizeModel::ExtendedCommand27Axes
                | lm_render::StandardObjectResizeModel::Fixed => continue,
            };
            if resized != parameter {
                candidate = Some((u16::try_from(level_number).unwrap(), index, resized));
                break 'levels;
            }
        }
    }

    let (level_number, index, resized) =
        candidate.expect("pristine SMW must contain a resizable standard object");
    let mut app = AppState::default();
    app.load_rom(source.clone()).unwrap();
    app.dispatch(Command::ExpandRom(lm_app::RomExpansionCommand {
        expected_revision: 0,
        mapper: Mapper::LoRom,
        target_logical_len: 0x10_0000,
        fill: 0xff,
        checksum_field: 0x7fdc,
    }))
    .unwrap();
    let expanded_baseline = app.project().unwrap().rom.logical_bytes().to_vec();
    app.dispatch(Command::SelectLevel(level_number)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut controller =
        LevelController::decode(&snapshot, level_layout, &SpriteLengthTable::standard()).unwrap();
    controller
        .apply_edits(&[NativeLevelEdit::Objects(vec![ObjectEdit::SetParameter {
            index,
            parameter: resized,
        }])])
        .unwrap();
    app.dispatch(prepare_commit(&controller, &snapshot).unwrap())
        .unwrap();
    let reopened = app
        .project()
        .unwrap()
        .load_level_slot(
            usize::from(level_number),
            level_layout,
            &SpriteLengthTable::standard(),
        )
        .unwrap();
    assert_eq!(reopened.layer1.objects.records[index].parameter(), resized);
    app.dispatch(Command::Undo).unwrap();
    assert_eq!(
        app.project().unwrap().rom.logical_bytes(),
        expanded_baseline
    );
}

#[test]
fn sprite_preview_geometry_scales_offsets_and_unions_complete_artwork() {
    let marker = egui::Rect::from_min_size(
        egui::pos2(100.0, 100.0),
        egui::vec2(ROM_LEVEL_CANVAS_CELL, ROM_LEVEL_CANVAS_CELL),
    );
    assert_eq!(
        sprite_preview_part_rect(marker, 16, -8, ROM_LEVEL_CANVAS_CELL),
        marker.translate(egui::vec2(12.0, -6.0))
    );
    assert_eq!(
        sprite_preview_bounds(marker, [(-8, 4), (32, -16)], ROM_LEVEL_CANVAS_CELL),
        egui::Rect::from_min_max(egui::pos2(94.0, 88.0), egui::pos2(136.0, 115.0))
    );
    assert_eq!(
        sprite_preview_bounds(marker, [], ROM_LEVEL_CANVAS_CELL),
        marker
    );
    let unresolved = [
        lm_render::RemappedCustomSpritePreviewTile {
            definition_index: 0x20,
            subtiles: [0; 4],
            graphics_base: 0x2000,
            palette_source: Some(1),
            x: -8,
            y: 4,
        },
        lm_render::RemappedCustomSpritePreviewTile {
            definition_index: 0x21,
            subtiles: [0; 4],
            graphics_base: 0x2000,
            palette_source: Some(1),
            x: 32,
            y: -16,
        },
    ];
    assert_eq!(
        resolved_sprite_preview_bounds(marker, None, Some(&unresolved), ROM_LEVEL_CANVAS_CELL),
        egui::Rect::from_min_max(egui::pos2(94.0, 88.0), egui::pos2(136.0, 115.0))
    );
}

#[test]
fn sprite_insertion_follows_selection_or_appends_to_an_empty_stream() {
    assert_eq!(sprite_insertion_index(0, 0), 0);
    assert_eq!(sprite_insertion_index(0, 3), 1);
    assert_eq!(sprite_insertion_index(2, 3), 3);
    assert_eq!(sprite_insertion_index(99, 3), 3);
}

#[test]
fn rom_canvas_zoom_scales_and_swaps_orientation_axes() {
    assert_eq!(
        rom_canvas_size(32, 16, false, 12.0),
        egui::vec2(384.0, 192.0)
    );
    assert_eq!(
        rom_canvas_size(32, 16, true, 24.0),
        egui::vec2(384.0, 768.0)
    );
    assert_eq!(
        rom_canvas_size(512, 32, false, 6.0),
        egui::vec2(3072.0, 192.0)
    );
    assert_eq!(clamp_canvas_zoom(0), ROM_LEVEL_CANVAS_MIN_ZOOM);
    assert_eq!(clamp_canvas_zoom(275), 275);
    assert_eq!(clamp_canvas_zoom(u16::MAX), ROM_LEVEL_CANVAS_MAX_ZOOM);
}

#[test]
fn tile_grid_requires_both_the_original_display_flag_and_editor_overlays() {
    let mut visibility = crate::application::LevelViewVisibility::default();
    assert!(!tile_grid_visible(true, visibility));
    visibility.tile_grid = true;
    assert!(tile_grid_visible(true, visibility));
    assert!(!tile_grid_visible(false, visibility));
}

#[test]
fn screen_grid_regions_match_horizontal_top_bottom_and_vertical_left_right() {
    let horizontal = level_screen_grid_regions(32, 27, false);
    assert_eq!(horizontal.len(), 4);
    assert_eq!(
        horizontal[0],
        LevelScreenGridRegion {
            x: 0,
            y: 0,
            width: 16,
            height: 16,
            label: "00 : Top".into(),
        }
    );
    assert_eq!(horizontal[1].y, 16);
    assert_eq!(horizontal[1].height, 11);
    assert_eq!(horizontal[1].label, "00 : Bottom");
    assert_eq!(horizontal[2].x, 16);
    assert_eq!(horizontal[2].label, "01 : Top");

    let vertical = level_screen_grid_regions(32, 32, true);
    assert_eq!(vertical.len(), 4);
    assert_eq!(vertical[0].label, "00 : Left");
    assert_eq!(vertical[1].x, 16);
    assert_eq!(vertical[1].label, "00 : Right");
    assert_eq!(vertical[2].y, 16);
    assert_eq!(vertical[2].label, "01 : Left");
}

#[test]
fn screen_exit_annotations_resolve_direct_midway_secondary_and_overworld_targets() {
    let direct = ObjectRecord::new(vec![0x00, 0x05, 0x00, 0x23]).unwrap();
    let secondary = ObjectRecord::new(vec![0x01, 0x07, 0x00, 0x01]).unwrap();
    let midway = ObjectRecord::new(vec![0x02, 0x0d, 0x00, 0x23]).unwrap();
    let overworld = ObjectRecord::new(vec![0x03, 0x07, 0x00, 0x02]).unwrap();
    let mut table = SecondaryExitTable {
        entries: vec![lm_level::SecondaryExit::default(); SecondaryExitTable::ENTRY_COUNT],
    };
    table.entries[0x101].destination_level = 0x1ab;
    table.entries[0x102].x_and_overworld_flags = 0x80;
    let annotations = level_screen_exit_annotations(
        64,
        27,
        false,
        &[direct, secondary, midway, overworld],
        Some(&table),
    );
    assert_eq!(annotations[0].label, "00 : Exit to Level 123");
    assert_eq!(annotations[1].label, "01 : Secondary Exit 101 to 1AB");
    assert_eq!(annotations[2].label, "02 : Midway Exit to Level 123");
    assert_eq!(annotations[3].label, "03 : Secondary Exit 102 to OV");
    assert_eq!((annotations[3].x, annotations[3].height), (48, 27));
}

#[test]
fn complete_screen_exit_form_uses_last_duplicate_for_each_of_all_32_screens() {
    let records = vec![
        ObjectRecord::new(vec![0x00, 0x05, 0, 0x11]).unwrap(),
        ObjectRecord::new(vec![0x1f, 0x06, 0, 0x22]).unwrap(),
        ObjectRecord::new(vec![0x80, 0x07, 0, 0x33]).unwrap(),
    ];
    let exits = screen_exit_table(&records);
    assert_eq!(exits[0], Some(0x0733));
    assert_eq!(exits[0x1f], Some(0x0622));
    assert_eq!(exits.iter().filter(|entry| entry.is_some()).count(), 2);
}

#[test]
fn mouse_screen_exit_command_maps_canvas_cells_in_both_level_orientations() {
    let rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(640.0, 320.0));
    let horizontal = LevelCanvasGeometry {
        rect,
        cell: 10.0,
        major_tiles: 64,
        minor_tiles: 27,
        vertical: false,
    };
    assert_eq!(
        screen_at_canvas_position(egui::pos2(10.0 + 35.0 * 10.0, 25.0), horizontal),
        Some(2)
    );
    assert_eq!(
        screen_at_canvas_position(egui::pos2(15.0, 20.0 + 27.5 * 10.0), horizontal),
        None
    );

    let vertical_rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(320.0, 640.0));
    let vertical = LevelCanvasGeometry {
        rect: vertical_rect,
        cell: 10.0,
        major_tiles: 64,
        minor_tiles: 32,
        vertical: true,
    };
    assert_eq!(
        screen_at_canvas_position(egui::pos2(15.0, 20.0 + 51.0 * 10.0), vertical),
        Some(3)
    );
    assert_eq!(
        screen_at_canvas_position(
            egui::pos2(vertical_rect.right() + 1.0, vertical_rect.top()),
            vertical
        ),
        None
    );
}

#[test]
fn level_mouse_gesture_classifier_matches_the_authenticated_dispatch_branches() {
    let start = egui::pos2(20.0, 20.0);
    let modifiers = |shift, alt, ctrl| egui::Modifiers {
        shift,
        alt,
        ctrl,
        ..egui::Modifiers::default()
    };
    assert_eq!(
        classify_level_mouse_gesture(
            start,
            egui::pos2(21.0, 20.0),
            modifiers(false, false, false)
        ),
        Some(LevelMouseGestureAction::HistoryForward)
    );
    assert_eq!(
        classify_level_mouse_gesture(
            start,
            egui::pos2(19.0, 20.0),
            modifiers(false, false, false)
        ),
        Some(LevelMouseGestureAction::HistoryBack)
    );
    assert_eq!(
        classify_level_mouse_gesture(start, egui::pos2(40.0, 20.0), modifiers(true, true, false)),
        Some(LevelMouseGestureAction::NextLevel)
    );
    assert_eq!(
        classify_level_mouse_gesture(start, egui::pos2(0.0, 20.0), modifiers(true, true, false)),
        Some(LevelMouseGestureAction::PreviousLevel)
    );
    assert_eq!(
        classify_level_mouse_gesture(start, egui::pos2(40.0, 20.0), modifiers(false, true, false)),
        Some(LevelMouseGestureAction::FollowExit)
    );
    assert_eq!(
        classify_level_mouse_gesture(start, egui::pos2(0.0, 20.0), modifiers(false, true, false)),
        Some(LevelMouseGestureAction::HistoryBack)
    );
    assert_eq!(
        classify_level_mouse_gesture(start, egui::pos2(40.0, 20.0), modifiers(false, false, true)),
        None
    );
    assert_eq!(
        classify_level_mouse_gesture(
            start,
            egui::pos2(40.0, 40.0),
            modifiers(false, false, false)
        ),
        None
    );
    assert_eq!(
        classify_level_mouse_gesture(
            start,
            egui::pos2(20.0, 40.0),
            modifiers(false, false, false)
        ),
        None
    );
}

#[test]
fn gesture_command_marker_is_single_use_and_disabling_cancels_an_active_gesture() {
    let command = Command::NavigateLevel(lm_app::LevelNavigationDirection::Back);
    let mut editor = VanillaLevelEditor {
        mouse_gesture_start: Some(LevelMouseGestureStart {
            position: egui::pos2(1.0, 1.0),
        }),
        pending_mouse_gesture_command: Some(command.clone()),
        ..VanillaLevelEditor::default()
    };
    assert!(editor.take_mouse_gesture_command(&command));
    assert!(!editor.take_mouse_gesture_command(&command));
    editor.set_mouse_gestures(false);
    assert_eq!(editor.mouse_gesture_start, None);
    assert_eq!(editor.mouse_gestures, Some(false));
}

#[test]
fn authenticated_mouse_edit_screen_exit_preselects_and_opens_the_complete_table() {
    let context = egui::Context::default();
    context.begin_pass(egui::RawInput {
        events: vec![egui::Event::PointerMoved(egui::pos2(335.0, 25.0))],
        ..egui::RawInput::default()
    });
    let mut editor = VanillaLevelEditor {
        tools_panel_visible: Some(false),
        canvas_geometry: Some(LevelCanvasGeometry {
            rect: egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(640.0, 270.0)),
            cell: 10.0,
            major_tiles: 64,
            minor_tiles: 27,
            vertical: false,
        }),
        ..VanillaLevelEditor::default()
    };
    assert!(editor.toolbar_open_screen_exit_at_pointer(&context));
    assert_eq!(editor.screen_exit_table_selected, Some(2));
    assert_eq!(
        editor.requested_tool_panel,
        Some(LevelToolPanel::ScreenExits)
    );
    assert_eq!(editor.tools_panel_visible, Some(true));
    let _ = context.end_pass();
}

#[test]
fn mouse_follow_screen_exit_resolves_direct_midway_secondary_absent_and_overworld() {
    let records = vec![
        ObjectRecord::new(vec![0x00, 0, 2, 0x2a, 0x05]).unwrap(),
        ObjectRecord::new(vec![0x01, 0, 2, 0x44, 0x0c]).unwrap(),
        ObjectRecord::new(vec![0x02, 0, 2, 0x23, 0x07]).unwrap(),
    ];
    let mut secondary = SecondaryExitTable {
        entries: vec![lm_level::SecondaryExit::default(); SecondaryExitTable::ENTRY_COUNT],
    };
    secondary.entries[0x123].destination_level = 0x1ab;
    assert_eq!(
        screen_exit_follow_destination(&records, Some(&secondary), 0).unwrap(),
        0x12a
    );
    assert_eq!(
        screen_exit_follow_destination(&records, Some(&secondary), 1).unwrap(),
        0x044
    );
    assert_eq!(
        screen_exit_follow_destination(&records, Some(&secondary), 2).unwrap(),
        0x1ab
    );
    assert_eq!(
        screen_exit_follow_destination(&records, Some(&secondary), 3).unwrap_err(),
        "No exit on this screen."
    );
    secondary.entries[0x123].x_and_overworld_flags = 0x80;
    assert_eq!(
        screen_exit_follow_destination(&records, Some(&secondary), 2).unwrap_err(),
        "Destination is for overworld, not level."
    );
}

#[test]
fn undefined_exit_scan_marks_direct_secondary_acts_like_and_dsc_screens() {
    let layout = lm_render::NativeLevelMap16Layout {
        width: 64,
        height: 27,
        page_stride: 0x1b0,
        base_cell: 0,
        vertical: false,
    };
    let mut bytes = vec![0; lm_render::LEVEL_MAP16_CACHE_CELLS * 2];
    for (x, tile) in [(1, 0x300_u16), (17, 0x020), (33, 0x400)] {
        let index = lm_render::NativeLevelMap16Cache::cell_index(layout, x, 1);
        bytes[index * 2..index * 2 + 2].copy_from_slice(&tile.to_le_bytes());
    }
    let cache = lm_render::NativeLevelMap16Cache::decode(&bytes).unwrap();
    let mut acts_like = vec![0_u16; 0x8000];
    acts_like[0x300] = 0x137;
    acts_like[0x020] = 0x020;
    acts_like[0x400] = 0x025;
    let dsc = lm_level::DscSidecar::decode(b"0400\t20\tcustom exit\n").unwrap();
    let dsc = lm_level::DscResolvedTable::from_sidecar(
        &dsc,
        lm_level::DscDescriptionStyle {
            background: 0,
            detail: 0,
            foreground: 0,
            mode: 0,
        },
    );
    let mut exits = [None; 32];
    exits[0] = Some(0);
    exits[1] = Some(0x0200 | 0x0123);
    exits[2] = Some(0x0100);
    let mut secondary = SecondaryExitTable {
        entries: vec![lm_level::SecondaryExit::default(); SecondaryExitTable::ENTRY_COUNT],
    };
    secondary.entries[0x123].destination_level = 0;
    let mut screens = BTreeSet::new();
    mark_invalid_exit_screens(
        &cache,
        layout,
        &acts_like,
        Some(&dsc),
        0,
        &exits,
        Some(&secondary),
        &mut screens,
    );
    assert_eq!(screens.into_iter().collect::<Vec<_>>(), vec![0, 1, 2]);
}

#[test]
fn undefined_exit_scan_skips_missing_valid_and_overworld_destinations() {
    let layout = lm_render::NativeLevelMap16Layout {
        width: 48,
        height: 27,
        page_stride: 0x1b0,
        base_cell: 0,
        vertical: false,
    };
    let mut bytes = vec![0; lm_render::LEVEL_MAP16_CACHE_CELLS * 2];
    for x in [1, 17, 33] {
        let index = lm_render::NativeLevelMap16Cache::cell_index(layout, x, 1);
        bytes[index * 2..index * 2 + 2].copy_from_slice(&0x0020_u16.to_le_bytes());
    }
    let cache = lm_render::NativeLevelMap16Cache::decode(&bytes).unwrap();
    let mut acts_like = vec![0_u16; 0x8000];
    acts_like[0x20] = 0x20;
    let mut exits = [None; 32];
    exits[1] = Some(0x00105);
    exits[2] = Some(0x0200 | 0x0123);
    let mut secondary = SecondaryExitTable {
        entries: vec![lm_level::SecondaryExit::default(); SecondaryExitTable::ENTRY_COUNT],
    };
    secondary.entries[0x123].x_and_overworld_flags = 0x80;
    let mut screens = BTreeSet::new();
    mark_invalid_exit_screens(
        &cache,
        layout,
        &acts_like,
        None,
        0,
        &exits,
        Some(&secondary),
        &mut screens,
    );
    assert!(screens.is_empty());
}

#[test]
fn save_exit_scan_gates_nonempty_results_and_resolves_save_or_abort_atomically() {
    let command = Command::CommitRomWrites {
        expected_revision: 7,
        description: "test save".into(),
        writes: Vec::new(),
    };
    let mut editor = VanillaLevelEditor::default();
    assert_eq!(
        editor.gate_invalid_exit_save_result(Vec::new(), command.clone()),
        Some(command.clone())
    );
    assert_eq!(editor.invalid_exit_save_warning, None);

    assert_eq!(
        editor.gate_invalid_exit_save_result(vec![2, 9], command.clone()),
        None
    );
    assert_eq!(
        editor.invalid_exit_save_warning.as_ref().unwrap().screens,
        vec![2, 9]
    );
    assert_eq!(
        editor.resolve_invalid_exit_save_warning(true),
        Some(command.clone())
    );
    assert_eq!(editor.invalid_exit_save_warning, None);

    editor.screen_exit_follow_after_save = Some(PendingScreenExitFollowSave {
        destination: 0x106,
        final_revision: 1,
        intermediate_revision: None,
    });
    editor.gate_invalid_exit_save_result(vec![3], command);
    assert_eq!(editor.resolve_invalid_exit_save_warning(false), None);
    assert!(editor.screen_exit_follow_after_save.is_none());
}

#[test]
fn sprite_count_save_gate_matches_lunar_magic_threshold_and_abort_semantics() {
    let command = Command::CommitRomWrites {
        expected_revision: 7,
        description: "test save".into(),
        writes: Vec::new(),
    };
    let mut editor = VanillaLevelEditor::default();
    assert_eq!(
        editor.gate_sprite_count_save_result(128, 128, command.clone()),
        Some(command.clone())
    );
    assert_eq!(editor.sprite_count_save_warning, None);

    assert_eq!(
        editor.gate_sprite_count_save_result(129, 128, command.clone()),
        None
    );
    assert_eq!(
        editor
            .sprite_count_save_warning
            .as_ref()
            .map(|warning| (warning.count, warning.limit)),
        Some((129, 128))
    );
    assert_eq!(
        editor.resolve_sprite_count_save_warning(true),
        Some(command.clone())
    );

    editor.screen_exit_follow_after_save = Some(PendingScreenExitFollowSave {
        destination: 0x106,
        final_revision: 1,
        intermediate_revision: None,
    });
    editor.gate_sprite_count_save_result(256, 255, command);
    assert_eq!(editor.resolve_sprite_count_save_warning(false), None);
    assert!(editor.screen_exit_follow_after_save.is_none());
}

#[test]
fn sprite_count_excludes_control_tokens_and_selects_authenticated_limits() {
    let ordinary = lm_level::NativeSpriteStream {
        header: 0,
        expanded: false,
        tokens: vec![
            SpriteToken::Screen(3),
            SpriteToken::Control(0x80),
            SpriteToken::Record(lm_level::SpriteRecord {
                encoded: vec![0, 0, 0x0f],
            }),
            SpriteToken::Record(lm_level::SpriteRecord {
                encoded: vec![0, 0],
            }),
        ],
    };
    assert_eq!(ordinary_sprite_count(&ordinary), 1);
    assert_eq!(sprite_count_save_limit(lm_rom::Mapper::LoRom, false), 128);
    assert_eq!(sprite_count_save_limit(lm_rom::Mapper::LoRom, true), 255);
    assert_eq!(sprite_count_save_limit(lm_rom::Mapper::Sa1, false), 255);

    let pristine = crate::test_support::pristine_smw_us_rom_bytes();
    assert!(!legacy_sprite_program_uses_255_limit(&pristine).unwrap());
    let mut third_party = RomImage::from_bytes(pristine).unwrap();
    third_party
        .write(SMW_US_V1_LEGACY_FEATURE_DISABLE_FLAGS_OFFSET, &[0xfe])
        .unwrap();
    assert!(legacy_sprite_program_uses_255_limit(third_party.as_file_bytes()).unwrap());
}

#[test]
fn vertical_fireball_warning_requires_sprite_33_and_neither_buoyancy_bit() {
    let stream = |header, sprite_number| lm_level::NativeSpriteStream {
        header,
        expanded: false,
        tokens: vec![SpriteToken::Record(lm_level::SpriteRecord {
            encoded: vec![0, 0, sprite_number],
        })],
    };
    assert!(vertical_fireball_needs_buoyancy_warning(&stream(0, 0x33)));
    assert!(!vertical_fireball_needs_buoyancy_warning(&stream(0, 0x32)));
    assert!(!vertical_fireball_needs_buoyancy_warning(&stream(
        0x80, 0x33
    )));
    assert!(!vertical_fireball_needs_buoyancy_warning(&stream(
        0x40, 0x33
    )));
    assert!(!vertical_fireball_needs_buoyancy_warning(&stream(
        0xc0, 0x33
    )));
}

#[test]
fn object_placement_warning_uses_actual_renderer_clipping_and_preserves_intent() {
    let command = Command::SelectLevel(0x106);
    let mut warning_only = VanillaLevelEditor {
        object_placement_save_warning: Some(ObjectPlacementSaveWarning {
            bounds_flags: 2,
            command: command.clone(),
        }),
        ..VanillaLevelEditor::default()
    };
    assert_eq!(
        warning_only.resolve_object_placement_save_warning(true),
        Some(command.clone())
    );
    warning_only.screen_exit_follow_after_save = Some(PendingScreenExitFollowSave {
        destination: 0x106,
        final_revision: 1,
        intermediate_revision: None,
    });
    warning_only.object_placement_save_warning = Some(ObjectPlacementSaveWarning {
        bounds_flags: 1,
        command: command.clone(),
    });
    assert_eq!(
        warning_only.resolve_object_placement_save_warning(false),
        None
    );
    assert!(warning_only.screen_exit_follow_after_save.is_none());

    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let key = EditorKey {
        revision: snapshot.revision,
        level: 0x105,
        sprite_lengths_signature: ssc_sprite_lengths_signature(None),
    };
    let mut editor = VanillaLevelEditor::default();
    editor.load(&snapshot, key, None);
    assert_eq!(editor.scan_object_placement_bounds().unwrap(), 0);
    let last_screen = u16::from(
        editor
            .controller
            .as_ref()
            .unwrap()
            .level()
            .layer1
            .header
            .last_screen(),
    );
    editor
        .controller
        .as_mut()
        .unwrap()
        .apply_edits(&[NativeLevelEdit::Objects(vec![
            ObjectEdit::InsertOrdinaryAtPosition {
                record: ObjectRecord::direct_map16_rectangle(0x100, 16, 1).unwrap(),
                screen: last_screen,
                coordinates: lm_level::ObjectCoordinateNibbles {
                    first: 0x0f,
                    second: 0x04,
                },
                perpendicular_high: false,
            },
        ])])
        .unwrap();
    assert_eq!(editor.scan_object_placement_bounds().unwrap() & 2, 2);
    assert_eq!(
        editor
            .request_object_placement_before_save(command.clone())
            .unwrap(),
        None
    );
    assert_eq!(
        editor.object_placement_save_warning,
        Some(ObjectPlacementSaveWarning {
            bounds_flags: 2,
            command: command.clone(),
        })
    );
    editor.set_check_object_placement_on_save(false);
    editor.set_warn_vertical_fireball_buoyancy(false);
    assert_eq!(
        editor
            .request_object_placement_before_save(command.clone())
            .unwrap(),
        Some(command)
    );
}

#[test]
fn vertical_fireball_save_warning_preserves_save_or_abort_intent() {
    let command = Command::CommitRomWrites {
        expected_revision: 7,
        description: "test save".into(),
        writes: Vec::new(),
    };
    let mut editor = VanillaLevelEditor {
        vertical_fireball_save_warning: Some(VerticalFireballSaveWarning {
            command: command.clone(),
        }),
        ..VanillaLevelEditor::default()
    };
    assert_eq!(
        editor.resolve_vertical_fireball_save_warning(true),
        Some(command.clone())
    );

    editor.screen_exit_follow_after_save = Some(PendingScreenExitFollowSave {
        destination: 0x106,
        final_revision: 1,
        intermediate_revision: None,
    });
    editor.vertical_fireball_save_warning = Some(VerticalFireballSaveWarning { command });
    assert_eq!(editor.resolve_vertical_fireball_save_warning(false), None);
    assert!(editor.screen_exit_follow_after_save.is_none());
}

#[test]
fn vertical_fireball_gate_reads_the_staged_sprite_stream_and_option() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut controller = LevelController::decode(
        &snapshot,
        lm_profile::smw_us_v1_vanilla_level_layout(),
        &SpriteLengthTable::standard(),
    )
    .unwrap();
    let insertion = controller.level().sprites.tokens.len();
    controller
        .apply_edits(&[
            NativeLevelEdit::SetSpriteHeader(0),
            NativeLevelEdit::InsertSprite {
                index: insertion,
                token: SpriteToken::Record(lm_level::SpriteRecord {
                    encoded: vec![0, 0, 0x33],
                }),
            },
        ])
        .unwrap();
    let command = Command::SelectLevel(0x106);
    let mut editor = VanillaLevelEditor {
        controller: Some(controller),
        ..VanillaLevelEditor::default()
    };
    assert_eq!(
        editor.request_vertical_fireball_before_save(command.clone()),
        None
    );
    assert_eq!(
        editor.vertical_fireball_save_warning,
        Some(VerticalFireballSaveWarning {
            command: command.clone()
        })
    );

    editor.vertical_fireball_save_warning = None;
    editor.set_warn_vertical_fireball_buoyancy(false);
    assert_eq!(
        editor.request_vertical_fireball_before_save(command.clone()),
        Some(command.clone())
    );

    editor.set_warn_vertical_fireball_buoyancy(true);
    editor
        .controller
        .as_mut()
        .unwrap()
        .apply_edits(&[NativeLevelEdit::SetSpriteHeader(0x80)])
        .unwrap();
    assert_eq!(
        editor.request_vertical_fireball_before_save(command.clone()),
        Some(command)
    );
}

#[test]
fn disabled_save_exit_scan_bypasses_scanner_before_it_requires_an_editor() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let command = Command::CommitRomWrites {
        expected_revision: snapshot.revision,
        description: "test save".into(),
        writes: Vec::new(),
    };
    let mut editor = VanillaLevelEditor::default();
    editor.set_scan_exits_on_save(false);
    editor.set_count_sprites_on_save(false);
    editor.set_check_object_placement_on_save(false);
    editor.set_warn_vertical_fireball_buoyancy(false);
    assert_eq!(
        editor
            .request_exit_scan_before_save(&snapshot, None, command.clone())
            .unwrap(),
        Some(command.clone())
    );
    editor.set_scan_exits_on_save(true);
    assert_eq!(
        editor
            .request_exit_scan_before_save(&snapshot, None, command)
            .unwrap_err(),
        "the current level is unavailable"
    );
}

#[test]
fn successful_follow_save_revision_navigates_and_failed_revision_clears_request() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor {
        screen_exit_follow_after_save: Some(PendingScreenExitFollowSave {
            destination: 0x106,
            final_revision: snapshot.revision,
            intermediate_revision: None,
        }),
        ..VanillaLevelEditor::default()
    };
    assert_eq!(
        editor.take_screen_exit_follow_after_save(&snapshot),
        Some(Command::SelectLevel(0x106))
    );
    assert_eq!(editor.screen_exit_follow_after_save, None);

    editor.screen_exit_follow_after_save = Some(PendingScreenExitFollowSave {
        destination: 0x107,
        final_revision: snapshot.revision + 1,
        intermediate_revision: None,
    });
    assert_eq!(editor.take_screen_exit_follow_after_save(&snapshot), None);
    assert_eq!(editor.screen_exit_follow_after_save, None);
}

#[test]
fn modified_mouse_follow_waits_for_confirmation_and_undo_removes_staged_destination() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let key = EditorKey {
        revision: snapshot.revision,
        level: 0x105,
        sprite_lengths_signature: ssc_sprite_lengths_signature(None),
    };
    let mut editor = VanillaLevelEditor::default();
    editor.load(&snapshot, key, None);
    let mut exits = screen_exit_table(
        &editor
            .controller
            .as_ref()
            .unwrap()
            .level()
            .layer1
            .objects
            .records,
    );
    exits[2] = Some(0x052a);
    editor
        .controller
        .as_mut()
        .unwrap()
        .apply_edits(&[NativeLevelEdit::Objects(vec![
            ObjectEdit::ReplaceScreenExitTable { exits },
        ])])
        .unwrap();
    editor.canvas_geometry = Some(LevelCanvasGeometry {
        rect: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 270.0)),
        cell: 10.0,
        major_tiles: 64,
        minor_tiles: 27,
        vertical: false,
    });
    let context = egui::Context::default();
    context.begin_pass(egui::RawInput {
        events: vec![egui::Event::PointerMoved(egui::pos2(325.0, 5.0))],
        ..egui::RawInput::default()
    });
    assert_eq!(
        editor
            .toolbar_follow_screen_exit_at_pointer(&context)
            .unwrap(),
        None
    );
    assert_eq!(editor.screen_exit_follow_prompt, Some(0x12a));
    assert!(editor.controller.as_mut().unwrap().undo());
    editor.screen_exit_follow_prompt = None;
    assert_eq!(
        editor
            .toolbar_follow_screen_exit_at_pointer(&context)
            .unwrap_err(),
        "No exit on this screen."
    );
    let _ = context.end_pass();
}

#[test]
fn last_screen_exit_record_wins_and_vertical_regions_follow_screen_rows() {
    let first = ObjectRecord::new(vec![0x01, 0x04, 0x00, 0x01]).unwrap();
    let last = ObjectRecord::new(vec![0x01, 0x04, 0x00, 0x02]).unwrap();
    let annotations = level_screen_exit_annotations(32, 32, true, &[first, last], None);
    assert_eq!(annotations[1].label, "01 : Exit to Level 2");
    assert_eq!(
        (
            annotations[1].x,
            annotations[1].y,
            annotations[1].width,
            annotations[1].height,
        ),
        (0, 16, 32, 16)
    );
}

#[test]
fn boundary_guide_uses_recovered_mode_dimensions_and_camera_anchor() {
    assert_eq!(
        level_boundary_guide_geometry(0, (3, 4)),
        LevelBoundaryGuideGeometry {
            x_tiles: 3.0,
            y_tiles: 4.0,
            width_tiles: 16.0,
            height_tiles: 14.5,
        }
    );
    assert_eq!(
        level_boundary_guide_geometry(5, (7, 8)),
        LevelBoundaryGuideGeometry {
            x_tiles: 7.0,
            y_tiles: 8.0,
            width_tiles: 22.0,
            height_tiles: 14.5,
        }
    );
    assert_eq!(
        level_boundary_guide_geometry(7, (9, 10)),
        LevelBoundaryGuideGeometry {
            x_tiles: 9.0,
            y_tiles: 10.0,
            width_tiles: 28.0,
            height_tiles: 14.0,
        }
    );
}

#[test]
fn mario_regions_follow_recovered_six_bands_at_every_boundary_width() {
    for (mode, width, expected_x, vertical) in [
        (0, 16.0, [2.5, 6.5, 8.5, 12.5], (0.0, 14.0)),
        (5, 22.0, [5.5, 9.5, 11.5, 15.5], (0.0, 14.0)),
        (7, 28.0, [8.5, 12.5, 14.5, 18.5], (0.25, 13.5)),
    ] {
        let regions = mario_region_rectangles(mode, (3, 4));
        assert_eq!(regions[0].min, egui::pos2(3.0, 11.5));
        assert_eq!(regions[0].size(), egui::vec2(width, 1.0));
        assert_eq!(regions[1].min, egui::pos2(3.0, 13.0));
        for (region, x) in regions[2..].iter().zip(expected_x) {
            assert_eq!(region.min, egui::pos2(3.0 + x, 4.0 + vertical.0));
            assert_eq!(region.size(), egui::vec2(1.0, vertical.1));
        }
    }
}

#[test]
fn toolbar_zoom_preserves_lunar_magic_presets_and_supports_level_overview() {
    let mut editor = VanillaLevelEditor::default();
    assert_eq!(
        ROM_LEVEL_CANVAS_ZOOM_MENU,
        [25, 50, 75, 100, 125, 150, 200, 250, 300]
    );
    assert_eq!(editor.canvas_zoom_percent(), 100);
    assert!(editor.zoom_filter());
    editor.toolbar_zoom_popup();
    assert!(editor.zoom_popup_open);
    editor.toolbar_zoom_filter_toggle();
    assert!(!editor.zoom_filter());
    editor.toolbar_zoom_set(125);
    assert_eq!(editor.canvas_zoom_percent(), 125);
    editor.toolbar_zoom_set(200);
    editor.toolbar_zoom_default();
    editor.toolbar_zoom_toggle();
    assert_eq!(editor.canvas_zoom_percent(), 200);
    editor.toolbar_zoom_adjust(100);
    assert_eq!(editor.canvas_zoom_percent(), 300);
    editor.toolbar_zoom_default();
    assert_eq!(editor.canvas_zoom_percent(), 100);
    editor.toolbar_zoom_toggle();
    assert_eq!(editor.canvas_zoom_percent(), 300);
    editor.toolbar_zoom_adjust(-10_000);
    assert_eq!(editor.canvas_zoom_percent(), 1);
    editor.toolbar_zoom_adjust(10_000);
    assert_eq!(editor.canvas_zoom_percent(), 300);
}

#[test]
fn toolbar_animation_commands_pause_step_reload_and_resume_one_shared_clock() {
    let mut editor = VanillaLevelEditor::default();
    assert!(editor.animation_playing());
    assert!((editor.animation_seconds(1.0) - 1.0).abs() < f64::EPSILON);

    editor.toolbar_animation_toggle();
    assert!(!editor.animation_playing());
    assert!((editor.animation_seconds(10.0) - 1.0).abs() < f64::EPSILON);
    editor.toolbar_animation_step();
    assert!(
        (editor.animation_seconds(20.0) - (1.0 + LUNAR_MAGIC_ANIMATION_TICK_SECONDS)).abs()
            < f64::EPSILON
    );

    editor.toolbar_animation_reset();
    assert!(
        (editor.animation_seconds(30.0) - (1.0 + LUNAR_MAGIC_ANIMATION_TICK_SECONDS)).abs()
            < f64::EPSILON
    );
    editor.toolbar_animation_toggle();
    assert!(editor.animation_playing());
    assert!(
        (editor.animation_seconds(30.5) - (1.5 + LUNAR_MAGIC_ANIMATION_TICK_SECONDS)).abs()
            < 1.0e-9
    );
}

#[test]
fn inactive_application_pause_freezes_and_resumes_without_a_phase_jump() {
    let mut editor = VanillaLevelEditor::default();
    editor.set_application_animation_state(true, true);
    assert!((editor.animation_seconds(1.0) - 1.0).abs() < f64::EPSILON);
    editor.set_application_animation_state(false, true);
    assert!((editor.animation_seconds(10.0) - 10.0).abs() < f64::EPSILON);
    assert!((editor.animation_seconds(20.0) - 10.0).abs() < f64::EPSILON);
    editor.set_application_animation_state(true, true);
    assert!((editor.animation_seconds(30.0) - 10.0).abs() < f64::EPSILON);
    assert!((editor.animation_seconds(31.0) - 11.0).abs() < f64::EPSILON);

    let mut disabled = VanillaLevelEditor::default();
    disabled.set_application_animation_state(false, false);
    assert!((disabled.animation_seconds(10.0) - 10.0).abs() < f64::EPSILON);
    assert!((disabled.animation_seconds(20.0) - 20.0).abs() < f64::EPSILON);
}

#[test]
fn toolbar_switch_commands_toggle_four_independent_default_on_states() {
    let mut editor = VanillaLevelEditor::default();
    assert_eq!(
        editor.switch_view_state,
        lm_render::LunarMagicSwitchViewState::default()
    );
    for switch in 0..4 {
        editor.toolbar_switch_view_toggle(switch);
    }
    assert_eq!(
        editor.switch_view_state,
        lm_render::LunarMagicSwitchViewState {
            green: false,
            yellow: false,
            blue: false,
            red: false,
        }
    );
    editor.toolbar_switch_view_toggle(2);
    assert!(editor.switch_view_state.blue);
    assert!(!editor.switch_view_state.green);
    assert!(!editor.switch_view_state.yellow);
    assert!(!editor.switch_view_state.red);
}

#[test]
fn toolbar_silver_pow_toggles_default_off_standard_sprite_substitution() {
    let mut editor = VanillaLevelEditor::default();
    assert!(!editor.silver_pow_active);
    editor.toolbar_silver_pow_toggle();
    assert!(editor.silver_pow_active);
    let mode = lm_render::StandardSpritePreviewMode {
        alternate_display: editor.silver_pow_active,
        ..Default::default()
    };
    let preview = lm_render::render_lunar_magic_standard_sprite_with_mode(0x0c, mode).unwrap();
    assert_eq!(preview.len(), 1);
    assert_eq!(preview[0].definition_index, 0x115);
    assert_eq!((preview[0].x, preview[0].y), (0, 1));
}

#[test]
fn toolbar_blue_pow_toggles_default_off_animation_view_state() {
    let mut editor = VanillaLevelEditor::default();
    assert!(!editor.blue_pow_active);
    editor.toolbar_blue_pow_toggle();
    assert!(editor.blue_pow_active);
}

#[test]
fn conditional_object_toolbar_states_default_on_and_toggle_independently() {
    let mut editor = VanillaLevelEditor::default();
    assert_eq!(
        editor.conditional_view_state,
        lm_render::LunarMagicConditionalViewState::default()
    );
    editor.toolbar_invisible_pow_objects_toggle();
    editor.toolbar_other_invisible_objects_toggle();
    editor.toolbar_on_off_switch_toggle();
    editor.toolbar_conditional_direct_map16_toggle();
    editor.toolbar_block_contents_toggle();
    editor.toolbar_block_exits_toggle();
    editor.toolbar_have_star_toggle();
    editor.toolbar_time_100_toggle();
    editor.toolbar_five_yoshi_coins_toggle();
    assert_eq!(
        editor.conditional_view_state,
        lm_render::LunarMagicConditionalViewState {
            invisible_pow_objects: false,
            other_invisible_objects: false,
            on_off_switch_on: false,
            conditional_direct_map16: false,
            block_contents: true,
            block_exits: true,
            have_star: true,
            time_100: true,
            five_yoshi_coins: true,
        }
    );
    assert_eq!(block_contents_overlay_alpha(0x4104), 192);
    assert_eq!(block_contents_overlay_alpha(0x80b8), 128);
    assert_eq!(
        block_exit_outline_stripes(),
        [
            (0, egui::Color32::BLACK),
            (3, egui::Color32::BLACK),
            (12, egui::Color32::BLACK),
            (15, egui::Color32::BLACK),
            (1, egui::Color32::RED),
            (2, egui::Color32::RED),
            (13, egui::Color32::RED),
            (14, egui::Color32::RED),
        ]
    );
}

#[test]
fn exanimation_trigger_toolbar_states_match_native_ranges_and_wrapping() {
    let mut editor = VanillaLevelEditor::default();
    assert_eq!(
        editor.exanimation_trigger_view_state,
        ExAnimationTriggerViewState::default()
    );

    editor.toolbar_custom_trigger_toggle(0x0a);
    editor.toolbar_one_shot_trigger_toggle(0x1f);
    editor.toolbar_manual_trigger_adjust(0x0f, -1);
    assert!(editor.exanimation_trigger_view_state.custom[0x0a]);
    assert!(editor.exanimation_trigger_view_state.one_shot[0x1f]);
    assert_eq!(
        editor.exanimation_trigger_view_state.manual_frames[0x0f],
        0xff
    );

    editor.toolbar_trigger_selection_adjust(0, -1);
    editor.toolbar_trigger_selection_adjust(1, -1);
    editor.toolbar_trigger_selection_adjust(2, -1);
    assert_eq!(editor.exanimation_trigger_view_state.selected_custom, 0x0f);
    assert_eq!(
        editor.exanimation_trigger_view_state.selected_one_shot,
        0x1f
    );
    assert_eq!(editor.exanimation_trigger_view_state.selected_manual, 0x0f);

    editor.toolbar_current_trigger_action(0, 0);
    editor.toolbar_current_trigger_action(1, 0);
    editor.toolbar_current_trigger_action(2, 1);
    assert!(editor.exanimation_trigger_view_state.custom[0x0f]);
    assert!(!editor.exanimation_trigger_view_state.one_shot[0x1f]);
    assert_eq!(editor.exanimation_trigger_view_state.manual_frames[0x0f], 0);
}

#[test]
fn block_exit_warnings_use_the_final_written_cell_instead_of_write_history() {
    let layout = lm_render::NativeLevelMap16Layout {
        width: 2,
        height: 1,
        page_stride: 0x1b0,
        base_cell: 0,
        vertical: false,
    };
    let mut cache = lm_render::NativeLevelMap16Cache::filled(VANILLA_EMPTY_MAP16_TILE);
    cache.set(layout, 0, 0, 0x1f).unwrap();
    cache.set(layout, 0, 0, 0x21).unwrap();
    cache.set(layout, 1, 0, 0x27).unwrap();
    assert_eq!(block_exit_warning_cells(&cache, layout, 0), [(1, 0)]);
}

#[test]
fn toolbar_512_height_background_switches_vertical_wrap_from_27_to_32_tiles() {
    let mut editor = VanillaLevelEditor::default();
    assert!(!editor.background_512_height);
    assert_eq!(background_plane_height_pixels(false), 27 * 16);
    editor.toolbar_background_512_height_toggle();
    assert!(editor.background_512_height);
    assert_eq!(background_plane_height_pixels(true), 32 * 16);

    let entrance = VanillaMainEntrance {
        position: 0x0b,
        screen_and_method: 0x03,
        ..VanillaMainEntrance::default()
    };
    assert_ne!(
        vanilla_game_background_coordinates(0, 31, entrance, (0, 0), false).1,
        vanilla_game_background_coordinates(0, 31, entrance, (0, 0), true).1,
    );
}

#[test]
fn wrapped_background_covers_canvas_beyond_the_single_game_viewport() {
    let visible = egui::Rect::from_min_max(egui::pos2(100.0, 40.0), egui::pos2(900.0, 640.0));
    let (horizontal, vertical) =
        background_output_pixel_bounds(visible, egui::pos2(250.0, 40.0), 2.0);
    assert_eq!(horizontal, -75..325);
    assert_eq!(vertical, 0..300);
    assert!(horizontal.start < 0);
    assert!(horizontal.end > 256);
    assert!(vertical.end > 224);
}

#[test]
fn toolbar_translucent_switch_applies_half_opacity_only_to_editor_overlays() {
    let mut editor = VanillaLevelEditor::default();
    assert!(!editor.translucent_overlays);
    assert_eq!(overlay_opacity(editor.translucent_overlays), 1.0);
    editor.toolbar_translucent_overlays_toggle();
    assert!(editor.translucent_overlays);
    assert_eq!(overlay_opacity(editor.translucent_overlays), 0.5);
}

#[test]
fn paused_live_frame_option_applies_the_original_half_alpha_tint() {
    assert_eq!(live_frame_tint(false), egui::Color32::WHITE);
    assert_eq!(live_frame_tint(true), egui::Color32::from_white_alpha(128));
}

#[test]
fn one_snes_screen_fits_inside_the_available_canvas_pane_and_preserves_zoom() {
    for (available, zoom, expected) in [
        (egui::vec2(800.0, 600.0), 100, 42.857_143),
        (egui::vec2(800.0, 600.0), 200, 85.714_29),
        (egui::vec2(256.0, 252.0), 100, 16.0),
        (egui::vec2(1_200.0, 1_000.0), 125, 89.285_72),
        (egui::vec2(128.0, 140.0), 100, 8.0),
    ] {
        assert!((fitted_snes_viewport_cell(available, zoom) - expected).abs() < 0.001);
    }
}

#[test]
fn fitted_snes_viewport_sizes_exactly_one_256_by_224_screen() {
    let cell = fitted_snes_viewport_cell(egui::vec2(800.0, 600.0), 100);
    let canvas = egui::vec2(16.0 * cell, 14.0 * cell);
    assert!((canvas.x - 685.714_3).abs() < 0.001);
    assert!((canvas.y - 600.0).abs() < 0.001);
    assert!(canvas.x <= 800.0);
    assert!(canvas.y <= 600.0);
    assert_eq!(
        centered_snes_viewport_surplus(egui::vec2(800.0, 600.0), canvas),
        egui::vec2((800.0 - canvas.x) * 0.5, 0.0)
    );
}

#[test]
fn live_frame_uses_the_same_centered_contain_geometry_as_game_pixels() {
    let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
    let cell = fitted_snes_viewport_cell(canvas.size(), 100);
    let frame = live_frame_rect(canvas, [256, 224], cell);
    assert!((frame.width() - 685.714_3).abs() < 0.001);
    assert_eq!(frame.height(), 600.0);
    assert_eq!(frame.center(), canvas.center());
    assert!((frame.min.x - 57.142_85).abs() < 0.001);
    assert!((frame.max.x - 742.857_2).abs() < 0.001);
}

#[test]
fn game_pixel_world_keeps_every_camera_screen_aligned_with_the_centered_viewport() {
    let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(674.0, 395.0));
    let cell = fitted_snes_viewport_cell(canvas.size(), 100);
    let viewport = egui::vec2(16.0 * cell, 14.0 * cell);
    let surplus = centered_snes_viewport_surplus(canvas.size(), viewport);
    let viewport_min = canvas.min + surplus;
    for camera in [(0_u16, 0_u16), (16, 0), (304, 0), (0, 16), (0, 496)] {
        let world_origin = canvas.min + surplus
            - egui::vec2(f32::from(camera.0) * cell, f32::from(camera.1) * cell);
        let aligned =
            world_origin + egui::vec2(f32::from(camera.0) * cell, f32::from(camera.1) * cell);
        assert!((aligned.x - viewport_min.x).abs() < 0.001);
        assert!((aligned.y - viewport_min.y).abs() < 0.001);
    }
}

#[test]
fn game_world_covers_resized_canvas_at_level_edges() {
    let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
    let world_size = egui::vec2(4_800.0, 1_000.0);
    assert_eq!(
        covering_world_origin(canvas, world_size, egui::pos2(57.0, 0.0)),
        egui::pos2(0.0, 0.0)
    );
    assert_eq!(
        covering_world_origin(canvas, world_size, egui::pos2(-4_500.0, -600.0)),
        egui::pos2(-4_000.0, -400.0)
    );
    assert_eq!(
        covering_world_origin(canvas, egui::vec2(400.0, 300.0), egui::pos2(-50.0, 0.0)),
        egui::pos2(200.0, 150.0)
    );
}

#[test]
fn live_frame_selection_overlay_defaults_on_and_retains_an_explicit_choice() {
    let mut editor = VanillaLevelEditor::default();
    assert!(editor.draw_selection_over_live());
    editor.initialize_draw_selection_over_live(false);
    assert!(!editor.draw_selection_over_live());
    editor.initialize_draw_selection_over_live(true);
    assert!(!editor.draw_selection_over_live());
    editor.set_draw_selection_over_live(true);
    assert!(editor.draw_selection_over_live());
}

#[test]
fn live_frame_selection_filter_keeps_only_the_active_object_group() {
    let placement = |record_index| lm_level::NativeObjectPlacement {
        record_index,
        screen: 0,
        major: 0,
        minor: 0,
        major_span: 1,
        minor_span: 1,
    };
    let placements = [placement(2), placement(5), placement(8)];
    let grouped = selected_object_placements(&placements, &[2, 8], 5);
    assert_eq!(
        grouped
            .iter()
            .map(|placement| placement.record_index)
            .collect::<Vec<_>>(),
        vec![2, 8]
    );
    let singular = selected_object_placements(&placements, &[], 5);
    assert_eq!(singular.len(), 1);
    assert_eq!(singular[0].record_index, 5);
}

#[test]
fn snes_screen_fit_recomputes_for_window_resize_and_full_screen() {
    let windowed = fitted_snes_viewport_cell(egui::vec2(640.0, 480.0), 100);
    let resized = fitted_snes_viewport_cell(egui::vec2(960.0, 720.0), 100);
    let full_screen = fitted_snes_viewport_cell(egui::vec2(1_920.0, 1_080.0), 100);
    assert!(resized > windowed);
    assert!(full_screen > resized);
    for cell in [windowed, resized, full_screen] {
        assert!((16.0 * cell / (14.0 * cell) - 256.0 / 224.0).abs() < 0.000_001);
    }
}

#[test]
fn snes_screen_fit_responds_to_horizontal_only_resize() {
    let narrow = fitted_snes_viewport_cell(egui::vec2(640.0, 480.0), 100);
    let wide = fitted_snes_viewport_cell(egui::vec2(800.0, 480.0), 100);
    assert!((narrow - 34.285_713).abs() < 0.001);
    assert_eq!(wide, narrow);
    // A width-only resize reveals more adjacent level content without rescaling or cropping
    // the complete 256×224 camera frame.
    assert!(800.0 / wide > 640.0 / narrow);
    assert!(
        centered_snes_viewport_surplus(
            egui::vec2(800.0, 480.0),
            egui::vec2(16.0 * wide, 14.0 * wide),
        )
        .x > centered_snes_viewport_surplus(
            egui::vec2(640.0, 480.0),
            egui::vec2(16.0 * narrow, 14.0 * narrow),
        )
        .x
    );
}

#[test]
fn native_sprite_subscreen_coordinates_preserve_the_encoded_fifth_bit() {
    let sprites = [lm_level::NativeSpritePlacement {
        token_index: 0,
        first_byte: 1,
        screen: 0,
        major: 3,
        minor: 31,
        sprite_number: 1,
        extra_bits: 0,
    }];
    assert_eq!(NATIVE_LEVEL_MINOR_TILES, 27);
    assert_eq!(
        presented_sprite_tile_coordinates(sprites[0], false),
        (3, 31)
    );
    assert_eq!(presented_sprite_tile_coordinates(sprites[0], true), (31, 3));
}

#[test]
fn vanilla_horizontal_entrance_scroll_matches_lunar_magic_tables() {
    let mut entrance = VanillaMainEntrance {
        position: 0x0b,
        ..VanillaMainEntrance::default()
    };
    assert_eq!(vanilla_horizontal_entrance_scroll_row(entrance), 16);

    entrance.position = 0x07;
    assert_eq!(vanilla_horizontal_entrance_scroll_row(entrance), 3);

    entrance.position = 0x0d;
    assert_eq!(vanilla_horizontal_entrance_scroll_row(entrance), 16);
}

#[test]
fn level_105_editor_background_uses_native_canvas_coordinates() {
    let entrance = VanillaMainEntrance {
        position: 0x5b,
        screen_and_method: 0x9a,
        ..VanillaMainEntrance::default()
    };
    assert_eq!(
        vanilla_shared_background_coordinates(0, 16, entrance),
        (0, 16)
    );
    assert_eq!(
        vanilla_shared_background_coordinates(20, 16, entrance),
        (20, 16)
    );
}

#[test]
fn background_draw_offsets_preserve_columns_beyond_u8_range() {
    assert_eq!(native_canvas_tile_offset(0, 16.0), 0.0);
    assert_eq!(native_canvas_tile_offset(255, 16.0), 4_080.0);
    assert_eq!(native_canvas_tile_offset(256, 16.0), 4_096.0);
    assert_eq!(native_canvas_tile_offset(511, 16.0), 8_176.0);
}

#[test]
fn level_106_primary_entrance_label_matches_lunar_magic_pixel_anchor() {
    let entrance = VanillaMainEntrance {
        position: 0x5b,
        vertical_settings: 0,
        screen_and_method: 0x9a,
        level_mode_and_screen: 0,
    };
    assert_eq!(
        horizontal_primary_entrance_label_pixels(entrance),
        (0x22, 0x160)
    );
}

#[test]
fn level_108_vertical_primary_entrance_matches_lunar_magic_world_anchor() {
    let image = RomImage::from_bytes(crate::test_support::pristine_smw_us_rom_bytes()).unwrap();
    let project = lm_project::Project::new(image);
    let entrance = project
        .load_vanilla_main_entrance(0x108, lm_profile::smw_us_v1_vanilla_entrance_layout())
        .unwrap();
    assert_eq!(
        entrance,
        VanillaMainEntrance {
            position: 0x0b,
            vertical_settings: 0,
            screen_and_method: 0x0a,
            level_mode_and_screen: 0,
        }
    );
    assert_eq!(
        vertical_primary_entrance_marker_pixels(entrance, false),
        (0x10, 0x160)
    );
    assert_eq!(
        vertical_primary_entrance_label_pixels(entrance, false),
        (0x22, 0x160)
    );
    assert_eq!(entrance.screen_and_method & 1, 0);
}

#[test]
fn levels_107_108_and_107s_real_door_destination_match_live_lunar_magic() {
    let image = RomImage::from_bytes(crate::test_support::pristine_smw_us_rom_bytes()).unwrap();
    let project = lm_project::Project::new(image);
    let layout = lm_profile::smw_us_v1_vanilla_level_layout();
    let lengths = SpriteLengthTable::standard();

    let level_107 = project.load_level_slot(0x107, layout, &lengths).unwrap();
    let exit = level_107
        .layer1
        .objects
        .records
        .iter()
        .filter_map(ObjectRecord::screen_exit)
        .find(|exit| exit.screen == 0x0a)
        .expect("pristine level 107 has its door exit on screen A");
    assert_eq!(exit.destination_and_flags, 0x00ea);
    assert_eq!(
        0x1_0000_u32 | u32::from(exit.destination_and_flags),
        0x1_00ea
    );
    assert_eq!(
        screen_exit_follow_destination(&level_107.layer1.objects.records, None, 0x0a),
        Ok(0x00ea)
    );

    let destination = project.load_level_slot(0x0ea, layout, &lengths).unwrap();
    assert!(lm_profile::smw_us_v1_level_mode(destination.layer1.header.level_mode()).vertical);

    let level_108 = project.load_level_slot(0x108, layout, &lengths).unwrap();
    let mode = lm_profile::smw_us_v1_level_mode(level_108.layer1.header.level_mode());
    assert!(mode.vertical);
    assert_eq!(
        (
            VERTICAL_LEVEL_MINOR_TILES,
            u16::from(mode.editor_major_screens) * 16
        ),
        (32, 448),
        "level 108 must retain Lunar Magic's complete live editor canvas"
    );
}

#[test]
fn level_1d9_midway_entrance_uses_the_vanilla_midway_screen_nibble() {
    let entrance = VanillaMainEntrance {
        position: 0x09,
        vertical_settings: 0x03,
        screen_and_method: 0x0a,
        level_mode_and_screen: 0x03,
    };
    assert_eq!(
        horizontal_primary_entrance_marker_pixels(entrance),
        (0x3e0, 0x130)
    );
    assert_eq!(
        midway_entrance_marker_pixels(entrance, false, false),
        (0xe0, 0x130)
    );
    assert_eq!(
        midway_entrance_label_pixels(entrance, false, false),
        (0xf2, 0x130)
    );
}

#[test]
fn dragged_main_entrance_snaps_to_representable_horizontal_and_vertical_selectors() {
    let source = VanillaMainEntrance {
        position: 0xa0,
        vertical_settings: 0xf8,
        screen_and_method: 0x45,
        level_mode_and_screen: 0xc0,
    };
    let horizontal = main_entrance_at_marker(source, 0x381, 0x131, false, false);
    assert_eq!(horizontal.position, 0xa9);
    assert_eq!(horizontal.vertical_settings, 0xf9);
    assert_eq!(horizontal.level_mode_and_screen, 0xc3);
    assert_eq!(horizontal.screen_and_method, source.screen_and_method);

    let vertical = main_entrance_at_marker(source, 0x171, 0x561, true, false);
    assert_eq!(vertical.position, 0xa2);
    assert_eq!(vertical.vertical_settings, 0xfd);
    assert_eq!(vertical.level_mode_and_screen, 0xe5);
    assert_eq!(vertical.screen_and_method, source.screen_and_method);
}

#[test]
fn entrance_toolbar_flags_match_lunar_magics_independent_and_aggregate_states() {
    let mut editor = VanillaLevelEditor::default();
    assert_eq!(
        editor.entrance_overlay_visibility,
        EntranceOverlayVisibility {
            all: true,
            primary: true,
            secondary: true,
            midway: true,
        }
    );

    editor.toolbar_toggle_entrance_overlay(EntranceOverlayToggle::Secondary);
    assert!(editor.entrance_overlay_visibility.all);
    assert!(editor.entrance_overlay_visibility.primary);
    assert!(!editor.entrance_overlay_visibility.secondary);
    assert!(editor.entrance_overlay_visibility.midway);

    editor.toolbar_toggle_entrance_overlay(EntranceOverlayToggle::All);
    assert_eq!(
        editor.entrance_overlay_visibility,
        EntranceOverlayVisibility {
            all: false,
            primary: false,
            secondary: false,
            midway: false,
        }
    );
    editor.toolbar_toggle_entrance_overlay(EntranceOverlayToggle::Primary);
    assert!(!editor.entrance_overlay_visibility.all);
    assert!(editor.entrance_overlay_visibility.primary);
    assert!(!editor.entrance_overlay_visibility.secondary);
    assert!(!editor.entrance_overlay_visibility.midway);
    editor.toolbar_toggle_entrance_overlay(EntranceOverlayToggle::All);
    assert_eq!(
        editor.entrance_overlay_visibility,
        EntranceOverlayVisibility {
            all: true,
            primary: true,
            secondary: true,
            midway: true,
        }
    );
}

#[test]
fn live_secondary_entrance_filter_uses_screen_exit_references_and_slot_high_bit() {
    let image = RomImage::from_bytes(crate::test_support::pristine_smw_us_rom_bytes()).unwrap();
    let project = Project::new(image);
    let referenced = referenced_secondary_exit_slots(&project).unwrap();
    assert_eq!(referenced.len(), SecondaryExitTable::ENTRY_COUNT);
    assert!(referenced[0x0bf]);
    assert!(referenced[0x1be]);
    let exits = project
        .load_secondary_exit_table_detected(lm_profile::smw_us_v1_secondary_exit_locator())
        .unwrap()
        .table;
    assert_eq!(
        secondary_entrance_destination(0x1be, exits.entries[0x1be]),
        0x102
    );
    let visible = visible_secondary_entrances(0x102, &exits, &referenced);
    assert!(visible.iter().any(|(index, _)| *index == 0x1be));
    assert!(visible.iter().all(|(index, exit)| {
        referenced[*index]
            && exit.x_and_overworld_flags & 0x80 == 0
            && secondary_entrance_destination(*index, *exit) == 0x102
    }));
}

#[test]
fn level_01d_secondary_entrance_uses_five_screen_bits_and_native_label_clearance() {
    let exit = lm_level::SecondaryExit {
        destination_level: 0x01d,
        position_and_method: 2,
        screen: 0x0a,
        x: 0,
        y: 3,
        destination_flags: 3,
        x_and_overworld_flags: 0,
        additional_flags: 0,
    };
    assert_eq!(
        secondary_entrance_marker_and_label_pixels(exit, false, false),
        ((0x0ae0, 0x60), (0x0af8, 0x60))
    );
}

#[test]
fn level_1ce_vertical_primary_and_midway_use_their_configured_screens() {
    let entrance = VanillaMainEntrance {
        position: 0x73,
        vertical_settings: 0xf8,
        screen_and_method: 0x03,
        level_mode_and_screen: 0x64,
    };
    assert_eq!(
        vertical_primary_entrance_marker_pixels(entrance, false),
        (0x10, 0x480)
    );
    assert_eq!(
        vertical_primary_entrance_label_pixels(entrance, false),
        (0x28, 0x480)
    );
    assert_eq!(
        midway_entrance_marker_pixels(entrance, true, false),
        (0x10, 0x80)
    );
    assert_eq!(
        midway_entrance_label_pixels(entrance, true, false),
        (0x28, 0x80)
    );
}

#[test]
fn level_105_game_preview_uses_initial_smw_camera_positions() {
    let entrance = VanillaMainEntrance {
        position: 0x5b,
        screen_and_method: 0x9a,
        ..VanillaMainEntrance::default()
    };
    assert_eq!(game_preview_origin(entrance, 512, 27, false), (0, 12));
    assert_eq!(
        vanilla_game_background_coordinates(0, 12, entrance, (0, 12), false),
        (0, 12)
    );
    assert_eq!(
        vanilla_game_background_coordinates(15, 25, entrance, (0, 12), false),
        (15, 25)
    );
}

#[test]
fn cookie_mountain_background_uses_half_speed_horizontal_parallax() {
    let _root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let project = lm_project::Project::new(
        RomImage::from_bytes(crate::test_support::pristine_smw_us_rom_bytes()).unwrap(),
    );
    let entrance = project
        .load_vanilla_main_entrance(1, lm_profile::smw_us_v1_vanilla_entrance_layout())
        .unwrap();
    assert_eq!(
        entrance,
        VanillaMainEntrance {
            position: 0x5b,
            screen_and_method: 0x9a,
            ..VanillaMainEntrance::default()
        }
    );
    assert_eq!(
        vanilla_layer2_camera_pixels(entrance, (15 * 16, 12 * 16)),
        (120, 192)
    );
    assert_eq!(
        vanilla_layer2_camera_pixels(entrance, (30 * 16, 12 * 16)),
        (240, 192)
    );
}

#[test]
fn preview_camera_offsets_follow_orientation_and_clamp_to_level_bounds() {
    assert_eq!(
        offset_game_preview_origin((0, 12), 15, -20, 512, 27, false),
        (15, 0)
    );
    assert_eq!(
        offset_game_preview_origin((496, 13), 99, 99, 512, 27, false),
        (496, 13)
    );
    assert_eq!(
        offset_game_preview_origin((0, 12), 16, 4, 512, 27, true),
        (4, 28)
    );
    assert_eq!(
        offset_game_preview_origin((0, 498), 16, -4, 512, 27, true),
        (0, 498)
    );
    assert_eq!(camera_screen_offset((0, 12), 1, 512, false), 16);
    assert_eq!(camera_screen_offset((0, 12), 1, 512, true), 4);
    assert_eq!(camera_screen_offset((32, 12), 0, 512, false), -32);
    assert_eq!(camera_screen_offset((0, 44), 0, 512, true), -44);
    assert_eq!(
        offset_game_preview_origin(
            (0, 12),
            camera_screen_offset((0, 12), 1, 512, true),
            0,
            512,
            27,
            true,
        ),
        (0, 16)
    );
}

#[test]
fn canvas_camera_pan_tracks_both_axes_and_fractional_pointer_motion() {
    let mut horizontal = VanillaLevelEditor::default();
    horizontal.pan_game_preview_camera(egui::vec2(-8.0, 0.0), 16.0, 512, 27, false);
    assert_eq!(
        horizontal.game_preview_camera_origin(512, 27, false),
        (0, 0)
    );
    horizontal.pan_game_preview_camera(egui::vec2(-8.0, -16.0), 16.0, 512, 27, false);
    assert_eq!(
        horizontal.game_preview_camera_origin(512, 27, false),
        (1, 1)
    );

    let mut vertical = VanillaLevelEditor::default();
    vertical.pan_game_preview_camera(egui::vec2(-64.0, -256.0), 16.0, 512, 27, true);
    assert_eq!(vertical.game_preview_camera_origin(512, 27, true), (4, 16));
    vertical.pan_game_preview_camera(egui::vec2(9_999.0, 9_999.0), 16.0, 512, 27, true);
    assert_eq!(vertical.game_preview_camera_origin(512, 27, true), (0, 0));
}

#[test]
fn vertical_game_preview_uses_the_recovered_initial_camera_row() {
    let entrance = VanillaMainEntrance {
        screen_and_method: 0x0a,
        ..VanillaMainEntrance::default()
    };
    assert_eq!(game_preview_origin(entrance, 512, 27, true), (0, 12));
    assert_eq!(vanilla_layer2_camera_pixels(entrance, (0, 0xc0)), (0, 0xae));
}

#[test]
fn rom_canvas_major_extent_is_bounded_to_native_screen_space() {
    let sprites = [lm_level::NativeSpritePlacement {
        token_index: 0,
        first_byte: 0,
        screen: 31,
        major: 511,
        minor: 0,
        sprite_number: 1,
        extra_bits: 0,
    }];
    assert_eq!(canvas_major_tiles(&[], &sprites), 512);
    let out_of_model = [lm_level::NativeSpritePlacement {
        major: u16::MAX,
        ..sprites[0]
    }];
    assert_eq!(canvas_major_tiles(&[], &out_of_model), 512);
}

#[test]
fn object_stream_extent_ends_at_its_furthest_encoded_screen() {
    let first_screen = [ObjectRecord::new(vec![0x01, 0x12, 0]).unwrap()];
    assert_eq!(object_stream_major_tiles(&first_screen), 16);

    let jumped = [
        first_screen[0].clone(),
        ObjectRecord::new(vec![0x03, 0x00, 1]).unwrap(),
        ObjectRecord::new(vec![0x04, 0x15, 0]).unwrap(),
    ];
    assert_eq!(object_stream_major_tiles(&jumped), 64);
}

#[test]
fn standard_sprite_catalog_is_complete_and_hex_filterable() {
    let all = sprite_catalog_ids("");
    assert_eq!(all.len(), usize::from(STANDARD_SPRITE_MAX) + 1);
    assert_eq!(all.first(), Some(&0));
    assert_eq!(all.last(), Some(&STANDARD_SPRITE_MAX));
    let with_a = sprite_catalog_ids("a");
    assert_eq!(with_a.len(), 30);
    assert!(with_a.contains(&0x0a));
    assert!(with_a.contains(&0xa0));
    assert!(with_a.contains(&0xaf));
    assert!(with_a.contains(&0xea));
    assert_eq!(sprite_catalog_ids("ED"), vec![0xed]);
    assert!(sprite_catalog_ids("not hex").is_empty());
}

#[test]
fn standard_object_catalog_covers_every_noncontrol_command_and_filters_hex() {
    let all = object_catalog_commands("");
    assert_eq!(all.len(), 0x3f);
    assert_eq!(all.first(), Some(&1));
    assert_eq!(all.last(), Some(&0x3f));
    assert_eq!(object_catalog_commands("3F"), vec![0x3f]);
    assert!(object_catalog_commands("not hex").is_empty());
}

#[test]
fn standard_object_catalog_uses_the_pristine_tileset_handler_map() {
    let _root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rom = RomImage::from_bytes(crate::test_support::pristine_smw_us_rom_bytes()).unwrap();
    let map = lm_profile::load_smw_us_v1_standard_object_definition_map(&rom).unwrap();
    let definitions = standard_object_definitions().unwrap();
    let family = map.family(0).unwrap();
    let rendered = (1..=0x3f)
        .filter(|&command| object_catalog_tiles(command, family, &definitions).is_some())
        .count();
    assert_eq!(
        rendered, 63,
        "normal-family authenticated artwork coverage changed"
    );
}

#[test]
fn custom_object_catalog_selects_active_variant_and_filters_descriptions() {
    let sidecar = lm_level::OscSidecar::decode(
        b"10\t2\t11\tCustom Pipe\n10\t2\t13\t0,0,10\n10\t2\t23\t0,0,11\n11\t3\t2\t0,0,12\n",
    )
    .unwrap();
    let resolved = lm_level::OscResolvedTable::from_sidecar(&sidecar);
    let variant_one = custom_object_catalog_entries(&resolved, 1, "");
    assert_eq!(variant_one.len(), 2);
    assert_eq!(variant_one[0].selector.object_type, 0x10);
    assert_eq!(variant_one[1].selector.object_type, 0x11);
    assert_eq!(
        custom_object_catalog_entries(&resolved, 1, "pipe")[0]
            .selector
            .parameter,
        2
    );
    assert_eq!(
        custom_object_catalog_entries(&resolved, 2, "")[0]
            .display
            .as_ref()
            .unwrap()[0]
            .tile,
        0x11
    );
}

#[test]
fn custom_object_catalog_materializes_native_command_specific_shapes() {
    let sidecar =
        lm_level::OscSidecar::decode(b"22\t2\t13\t0,0,10\n2D\t3\t13\t0,0,11\n27\t4\t13\t0,0,12\n")
            .unwrap();
    let resolved = lm_level::OscResolvedTable::from_sidecar(&sidecar);
    let records = resolved
        .objects()
        .iter()
        .map(|object| custom_object_native_record(object.selector).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(records[0].encoded(), &[0x40, 0x20, 2, 0]);
    assert_eq!(records[1].encoded(), &[0x40, 0xd0, 3, 0, 0]);
    assert_eq!(records[2].encoded(), &[0x40, 0x70, 4, 0, 0]);
}

#[test]
fn osc_display_presence_overrides_builtin_artwork_even_when_empty() {
    let displayed =
        lm_level::OscSidecar::decode(b"10\t2\t13\t\n10\t3\t11\tDescription only\n").unwrap();
    let resolved = lm_level::OscResolvedTable::from_sidecar(&displayed);
    let display_record = custom_object_native_record(
        resolved
            .objects()
            .iter()
            .find(|object| object.selector.parameter == 2)
            .unwrap()
            .selector,
    )
    .unwrap();
    let description_record = custom_object_native_record(
        resolved
            .objects()
            .iter()
            .find(|object| object.selector.parameter == 3)
            .unwrap()
            .selector,
    )
    .unwrap();
    assert_eq!(
        resolved_custom_object_parts(&display_record, &resolved, 1),
        Some(Vec::new())
    );
    assert_eq!(
        resolved_custom_object_parts(&description_record, &resolved, 1),
        None
    );
}

#[test]
fn osc_custom_object_inserts_commits_reopens_and_retains_display() {
    let _root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let bytes = crate::test_support::pristine_smw_us_rom_bytes();
    let sidecar = lm_level::OscSidecar::decode(b"10\t2\t2\t0,0,10;16,0,11\n").unwrap();
    let resolved = lm_level::OscResolvedTable::from_sidecar(&sidecar);
    let object = resolved.objects().first().unwrap();
    let record = custom_object_native_record(object.selector).unwrap();
    assert_eq!(
        resolved_custom_object_parts(&record, &resolved, object.selector.variant)
            .unwrap()
            .len(),
        2
    );

    let mut app = AppState::default();
    app.load_rom(bytes).unwrap();
    app.dispatch(Command::ExpandRom(lm_app::RomExpansionCommand {
        expected_revision: 0,
        mapper: Mapper::LoRom,
        target_logical_len: 0x10_0000,
        fill: 0xff,
        checksum_field: 0x7fdc,
    }))
    .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let layout = lm_profile::smw_us_v1_vanilla_level_layout();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x105,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    let record_count = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .records
        .len();
    editor.selected_object = record_count.saturating_sub(1);
    editor.object_form = ObjectForm::from_record(&record);
    editor.object_placement_template = Some(record.clone());
    editor.insert_object_after_selection(record_count);
    let insertion = record_count;
    assert_eq!(editor.selected_object, insertion);
    assert_eq!(
        editor.object_form.encoded,
        crate::level_editor_forms::format_bytes(record.encoded())
    );
    assert_eq!(editor.object_placement_template.as_ref(), Some(&record));
    assert_eq!(
        editor
            .controller
            .as_ref()
            .unwrap()
            .level()
            .layer1
            .objects
            .records[insertion],
        record
    );

    let clipboard = crate::native_clipboard::encode_level_object(&record).unwrap();
    editor.paste_object(&clipboard, record_count + 1);
    let pasted = editor.selected_object;
    assert_eq!(pasted, insertion + 1);
    assert_eq!(editor.object_placement_template.as_ref(), Some(&record));
    assert_eq!(editor.object_record_for_placement().unwrap(), record);
    editor.apply_object_result(Ok(NativeLevelEdit::Objects(vec![ObjectEdit::Remove {
        index: pasted,
    }])));
    assert_eq!(editor.selected_object, insertion);
    assert_eq!(editor.object_placement_template.as_ref(), Some(&record));
    editor.move_object(record_count + 1, false);
    assert_eq!(editor.selected_object, insertion - 1);
    assert_eq!(editor.object_placement_template.as_ref(), Some(&record));
    editor.move_object(record_count + 1, true);
    assert_eq!(editor.selected_object, insertion);
    assert_eq!(editor.object_placement_template.as_ref(), Some(&record));

    let mut replacement = record.clone();
    replacement
        .set_coordinate_nibbles(ObjectCoordinateNibbles {
            first: 7,
            second: 8,
        })
        .unwrap();
    editor.apply_object_result(Ok(NativeLevelEdit::Objects(vec![ObjectEdit::Replace {
        index: insertion,
        record: replacement.clone(),
    }])));
    assert_eq!(
        editor.object_form.encoded,
        crate::level_editor_forms::format_bytes(replacement.encoded())
    );
    assert_eq!(
        editor.object_placement_template.as_ref(),
        Some(&replacement)
    );
    assert!(editor.controller.as_mut().unwrap().undo());
    editor.reload_object_form();

    editor.apply_object_result(Ok(NativeLevelEdit::Objects(vec![ObjectEdit::Remove {
        index: insertion,
    }])));
    assert_eq!(editor.selected_object, record_count.saturating_sub(1));
    let selected_after_remove = &editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .records[editor.selected_object];
    assert_eq!(
        editor.object_form.encoded,
        crate::level_editor_forms::format_bytes(selected_after_remove.encoded())
    );
    assert!(editor.controller.as_mut().unwrap().undo());
    editor.selected_object = insertion;
    editor.reload_object_form();
    assert_eq!(editor.object_placement_template.as_ref(), Some(&record));

    app.dispatch(prepare_commit(editor.controller.as_ref().unwrap(), &snapshot).unwrap())
        .unwrap();
    let reopened = app
        .project()
        .unwrap()
        .load_level_slot(0x105, layout, &SpriteLengthTable::standard())
        .unwrap();
    assert_eq!(reopened.layer1.objects.records[insertion], record);
    let reopened_parts = resolved_custom_object_parts(
        &reopened.layer1.objects.records[insertion],
        &resolved,
        object.selector.variant,
    )
    .unwrap();
    assert_eq!(reopened_parts.len(), 2);
    let origin = egui::pos2(64.0, 32.0);
    let encoded = egui::Rect::from_min_size(
        origin,
        egui::vec2(ROM_LEVEL_CANVAS_CELL, ROM_LEVEL_CANVAS_CELL),
    );
    assert_eq!(
        custom_object_display_rect(encoded, origin, &reopened_parts, ROM_LEVEL_CANVAS_CELL,),
        egui::Rect::from_min_size(
            origin,
            egui::vec2(ROM_LEVEL_CANVAS_CELL * 2.0, ROM_LEVEL_CANVAS_CELL)
        )
    );
}

#[test]
fn custom_object_placement_retains_required_extension_bytes() {
    let record = ObjectRecord::new(vec![0x40, 0x20, 2, 0xaa]).unwrap();
    let mut editor = VanillaLevelEditor {
        object_form: ObjectForm::from_record(&record),
        object_placement_template: Some(record),
        ..VanillaLevelEditor::default()
    };
    editor.object_form.first_coordinate = 5;
    editor.object_form.second_coordinate = 6;
    let placed = editor.object_record_for_placement().unwrap();
    assert_eq!(placed.encoded(), &[0x45, 0x26, 2, 0xaa]);
}

#[test]
fn layer2_custom_object_placement_retains_required_extension_bytes() {
    let record = ObjectRecord::new(vec![0x40, 0xd0, 3, 0xaa, 0xbb]).unwrap();
    let mut editor = VanillaLevelEditor {
        layer2_object_form: ObjectForm::from_record(&record),
        layer2_object_placement_template: Some(record),
        ..VanillaLevelEditor::default()
    };
    editor.layer2_object_form.first_coordinate = 7;
    editor.layer2_object_form.second_coordinate = 8;
    let placed = editor.layer2_object_record_for_placement().unwrap();
    assert_eq!(placed.encoded(), &[0x47, 0xd8, 3, 0xaa, 0xbb]);
}

#[test]
fn catalog_selection_constructs_a_valid_native_sprite_record() {
    let fields = NativeSpriteRecordFields {
        y_low: 0x1d,
        extra_bits: 2,
        screen: 0x1e,
        x: 3,
        sprite_number: 0xa6,
    };
    let token = standard_sprite_token(fields, &SpriteLengthTable::standard()).unwrap();
    let SpriteToken::Record(record) = token else {
        panic!("catalog always constructs an ordinary record");
    };
    assert_eq!(record.encoded, vec![0xdb, 0x3e, 0xa6]);
    assert_eq!(record.native_fields().unwrap(), fields);
}

#[test]
fn canvas_entity_shortcuts_duplicate_and_remove_objects_and_sprites_exactly() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x105,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );

    let original_objects = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .clone();
    editor.selected_object = 1;
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Layer1Object);
    editor.apply_canvas_entity_shortcut(CanvasEntityShortcut::Duplicate);
    assert_eq!(
        editor
            .controller
            .as_ref()
            .unwrap()
            .level()
            .layer1
            .objects
            .records
            .len(),
        original_objects.records.len() + 1
    );
    assert_eq!(editor.selected_object, 2);
    editor.apply_canvas_entity_shortcut(CanvasEntityShortcut::Remove);
    assert_eq!(
        editor.controller.as_ref().unwrap().level().layer1.objects,
        original_objects
    );
    assert_eq!(editor.canvas_entity_selection, None);

    let original_sprites = editor.controller.as_ref().unwrap().level().sprites.clone();
    editor.selected_sprite = original_sprites
        .tokens
        .iter()
        .position(|token| matches!(token, SpriteToken::Record(_)))
        .unwrap();
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Sprite);
    editor.apply_canvas_entity_shortcut(CanvasEntityShortcut::Duplicate);
    assert_eq!(
        editor
            .controller
            .as_ref()
            .unwrap()
            .level()
            .sprites
            .tokens
            .len(),
        original_sprites.tokens.len() + 1
    );
    editor.apply_canvas_entity_shortcut(CanvasEntityShortcut::Remove);
    assert_eq!(
        editor.controller.as_ref().unwrap().level().sprites,
        original_sprites
    );
    assert_eq!(editor.canvas_entity_selection, None);
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one workflow proves both original right-click object and sprite routes"
)]
fn right_click_duplication_repositions_objects_and_sprites_without_removing_sources() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x105,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    let canvas = egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(512.0, f32::from(NATIVE_LEVEL_MINOR_TILES)),
    );

    let object_placement = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .native_placements()
        .into_iter()
        .next()
        .unwrap();
    let source_object = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .records[object_placement.record_index]
        .clone();
    let object_count = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .native_placements()
        .len();
    editor.selected_object = object_placement.record_index;
    editor.object_form = ObjectForm::from_record(&source_object);
    editor.object_placement_template = Some(source_object.clone());
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Layer1Object);
    let object_target = egui::pos2(36.5, 8.5);
    let (screen, coordinates, perpendicular_high) =
        object_placement_at_canvas_position(object_target, canvas, 1.0, false).unwrap();
    editor.begin_secondary_duplicate_drag(object_target, canvas, 1.0, false);
    assert!(editor.secondary_duplicate_drag);
    assert_eq!(editor.dragging_object, Some(editor.selected_object));
    editor.finish_secondary_duplicate_drag(Some(object_target), canvas, 1.0, false);
    assert!(!editor.secondary_duplicate_drag);
    let objects = &editor.controller.as_ref().unwrap().level().layer1.objects;
    assert_eq!(objects.native_placements().len(), object_count + 1);
    assert!(objects.records.contains(&source_object));
    assert!(objects.native_placements().into_iter().any(|placement| {
        placement.record_index == editor.selected_object
            && placement.screen == screen
            && placement.major
                == screen
                    .saturating_mul(16)
                    .saturating_add(u16::from(coordinates.second))
            && placement.minor == coordinates.first | if perpendicular_high { 0x10 } else { 0 }
    }));

    let source_sprite_index = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .sprites
        .tokens
        .iter()
        .position(|token| matches!(token, SpriteToken::Record(_)))
        .unwrap();
    let source_sprite =
        editor.controller.as_ref().unwrap().level().sprites.tokens[source_sprite_index].clone();
    let sprite_count = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .sprites
        .tokens
        .len();
    editor.selected_sprite = source_sprite_index;
    editor.sprite_form = SpriteForm::from_token(
        editor.controller.as_ref().unwrap().level().sprites.header,
        Some(&source_sprite),
    );
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Sprite);
    let sprite_target = egui::pos2(69.5, 7.5);
    let expected_fields = sprite_fields_at_canvas_position(
        sprite_target,
        canvas,
        1.0,
        false,
        NativeSpriteRecordFields {
            y_low: editor.sprite_form.y_low,
            extra_bits: editor.sprite_form.extra_bits,
            screen: editor.sprite_form.screen,
            x: editor.sprite_form.x,
            sprite_number: editor.sprite_form.sprite_number,
        },
    )
    .unwrap();
    editor.begin_secondary_duplicate_drag(sprite_target, canvas, 1.0, false);
    assert!(editor.secondary_duplicate_drag);
    assert_eq!(editor.dragging_sprite, Some(editor.selected_sprite));
    editor.finish_secondary_duplicate_drag(Some(sprite_target), canvas, 1.0, false);
    assert!(!editor.secondary_duplicate_drag);
    let sprites = &editor.controller.as_ref().unwrap().level().sprites;
    assert_eq!(sprites.tokens.len(), sprite_count + 1);
    assert!(sprites.tokens.contains(&source_sprite));
    let SpriteToken::Record(inserted) = &sprites.tokens[editor.selected_sprite] else {
        panic!("right-click duplication must select the inserted sprite record");
    };
    assert_eq!(inserted.native_fields().unwrap(), expected_fields);
}

#[test]
fn ctrl_object_selection_toggles_members_and_keeps_layer_domains_exclusive() {
    let mut editor = VanillaLevelEditor::default();
    assert!(editor.update_canvas_object_group(CanvasEntitySelection::Layer1Object, 3, false,));
    assert!(editor.update_canvas_object_group(CanvasEntitySelection::Layer1Object, 7, true,));
    assert_eq!(editor.selected_object_group, vec![3, 7]);

    // An unmodified press on a selected member preserves the group so that the following
    // physical drag moves the complete selection rather than silently collapsing it.
    assert!(editor.update_canvas_object_group(CanvasEntitySelection::Layer1Object, 3, false,));
    assert_eq!(editor.selected_object_group, vec![3, 7]);

    assert!(!editor.update_canvas_object_group(CanvasEntitySelection::Layer1Object, 3, true,));
    assert_eq!(editor.selected_object_group, vec![7]);
    assert!(editor.update_canvas_object_group(CanvasEntitySelection::Layer2Object, 11, true,));
    assert!(editor.selected_object_group.is_empty());
    assert_eq!(editor.selected_layer2_object_group, vec![11]);
    assert_eq!(
        editor.canvas_entity_selection,
        Some(CanvasEntitySelection::Layer2Object)
    );
    assert!(editor.update_canvas_sprite_group(5, true));
    assert!(editor.selected_object_group.is_empty());
    assert!(editor.selected_layer2_object_group.is_empty());
    assert_eq!(editor.selected_sprite_group, vec![5]);
    assert!(editor.update_canvas_sprite_group(9, true));
    assert_eq!(editor.selected_sprite_group, vec![5, 9]);
    assert!(!editor.update_canvas_sprite_group(5, true));
    assert_eq!(editor.selected_sprite_group, vec![9]);
}

#[test]
fn nearest_valid_group_delta_matches_lunar_magic_search_and_restart_order() {
    assert_eq!(
        nearest_valid_group_delta(&[(510, 0), (0, 25)], 5, 5, 512, 27),
        Some((1, 1))
    );
    assert_eq!(
        nearest_valid_group_delta(&[(10, 10)], 2, 3, 512, 27),
        Some((2, 3))
    );
    assert_eq!(
        nearest_valid_group_delta(&[(0, 0)], 0, 0, 512, 27),
        Some((0, 0))
    );
    assert_eq!(nearest_valid_group_delta(&[(0, 0)], -5, 0, 512, 27), None);
    assert_eq!(nearest_valid_group_delta(&[], 1, 1, 512, 27), Some((1, 1)));
}

#[test]
fn right_drag_duplicates_and_moves_a_complete_object_group_atomically() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x105,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    let canvas = egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(512.0, f32::from(NATIVE_LEVEL_MINOR_TILES)),
    );
    let original = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .clone();
    let placements = original.native_placements();
    assert!(placements.len() >= 2);
    let selected = vec![placements[0].record_index, placements[1].record_index];
    let source_positions: Vec<_> = selected
        .iter()
        .map(|index| {
            let placement = placements
                .iter()
                .find(|placement| placement.record_index == *index)
                .unwrap();
            (i32::from(placement.major), i32::from(placement.minor))
        })
        .collect();
    let (anchor_major, anchor_minor) = object_group_anchor(&original, &selected).unwrap();
    let initial_major_delta = if source_positions.iter().all(|(major, _)| *major < 500) {
        2
    } else {
        -2
    };
    let initial_minor_delta = if source_positions.iter().all(|(_, minor)| *minor < 24) {
        1
    } else {
        -1
    };
    let duplicate_position = egui::pos2(
        (anchor_major + initial_major_delta) as f32 + 0.5,
        (anchor_minor + initial_minor_delta) as f32 + 0.5,
    );
    editor.selected_object_group = selected.clone();
    editor.selected_object = selected[0];
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Layer1Object);
    editor.begin_secondary_duplicate_drag(duplicate_position, canvas, 1.0, false);
    assert!(editor.secondary_duplicate_drag);
    assert_eq!(editor.selected_object_group.len(), selected.len());
    assert!(editor.dragging_object.is_none());
    assert!(editor.object_group_drag.is_some_and(|drag| drag.secondary));

    let release_position = duplicate_position + egui::vec2(1.0, 1.0);
    editor.finish_secondary_duplicate_drag(Some(release_position), canvas, 1.0, false);
    assert!(!editor.secondary_duplicate_drag);
    assert!(editor.object_group_drag.is_none());
    assert!(editor.error.is_none(), "{:?}", editor.error);

    let updated = &editor.controller.as_ref().unwrap().level().layer1.objects;
    assert_eq!(
        updated.native_placements().len(),
        original.native_placements().len() + selected.len()
    );
    for (ordinal, selected_clone) in editor.selected_object_group.iter().enumerate() {
        let clone = updated
            .native_placements()
            .into_iter()
            .find(|placement| placement.record_index == *selected_clone)
            .unwrap();
        assert_eq!(
            (i32::from(clone.major), i32::from(clone.minor)),
            (
                source_positions[ordinal].0 + initial_major_delta + 1,
                source_positions[ordinal].1 + initial_minor_delta + 1,
            )
        );
    }
    let updated_placements = updated.native_placements();
    for (ordinal, source_index) in selected.iter().enumerate() {
        let source_record = &original.records[*source_index];
        assert!(updated_placements.iter().any(|placement| {
            (i32::from(placement.major), i32::from(placement.minor)) == source_positions[ordinal]
                && updated.records[placement.record_index].command_id()
                    == source_record.command_id()
                && updated.records[placement.record_index].parameter() == source_record.parameter()
        }));
    }
}

#[test]
fn right_drag_duplicates_and_moves_a_complete_sprite_group_atomically() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x105,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    let canvas = egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(512.0, f32::from(NATIVE_LEVEL_MINOR_TILES)),
    );
    let original = editor.controller.as_ref().unwrap().level().sprites.clone();
    let placements = original.native_placements();
    assert!(placements.len() >= 2);
    let selected = vec![placements[0].token_index, placements[1].token_index];
    let source_positions: Vec<_> = selected
        .iter()
        .map(|index| {
            let placement = placements
                .iter()
                .find(|placement| placement.token_index == *index)
                .unwrap();
            (
                i32::from(placement.major),
                i32::from(placement.minor),
                placement.sprite_number,
            )
        })
        .collect();
    let (anchor_major, anchor_minor) = sprite_group_anchor(&original, &selected).unwrap();
    let drag_major_delta = if source_positions.iter().all(|(major, _, _)| *major < 511) {
        1
    } else {
        -1
    };
    let drag_minor_delta = if source_positions.iter().all(|(_, minor, _)| *minor < 26) {
        1
    } else {
        -1
    };
    let duplicate_position = egui::pos2(anchor_major as f32 + 0.5, anchor_minor as f32 + 0.5);
    editor.selected_sprite_group = selected.clone();
    editor.selected_sprite = selected[0];
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Sprite);
    editor.begin_secondary_duplicate_drag(duplicate_position, canvas, 1.0, false);
    assert!(editor.secondary_duplicate_drag);
    assert_eq!(editor.selected_sprite_group.len(), selected.len());
    assert!(editor.dragging_sprite.is_none());
    assert!(
        editor
            .object_group_drag
            .is_some_and(|drag| drag.domain == CanvasEntitySelection::Sprite && drag.secondary)
    );

    editor.finish_secondary_duplicate_drag(
        Some(duplicate_position + egui::vec2(drag_major_delta as f32, drag_minor_delta as f32)),
        canvas,
        1.0,
        false,
    );
    assert!(!editor.secondary_duplicate_drag);
    assert!(editor.object_group_drag.is_none());
    assert!(editor.error.is_none(), "{:?}", editor.error);

    let updated = &editor.controller.as_ref().unwrap().level().sprites;
    assert_eq!(
        updated.native_placements().len(),
        placements.len() + selected.len()
    );
    for (ordinal, clone_index) in editor.selected_sprite_group.iter().enumerate() {
        let clone = updated
            .native_placements()
            .into_iter()
            .find(|placement| placement.token_index == *clone_index)
            .unwrap();
        assert_eq!(
            (
                i32::from(clone.major),
                i32::from(clone.minor),
                clone.sprite_number,
            ),
            (
                source_positions[ordinal].0 + drag_major_delta,
                source_positions[ordinal].1 + drag_minor_delta,
                source_positions[ordinal].2,
            )
        );
    }
    for source in source_positions {
        assert!(updated.native_placements().iter().any(|placement| {
            (
                i32::from(placement.major),
                i32::from(placement.minor),
                placement.sprite_number,
            ) == source
        }));
    }
}

#[test]
fn sprite_group_drag_falls_back_to_the_nearest_shared_in_bounds_delta() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x105,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    let placements = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .sprites
        .native_placements();
    let selected = vec![placements[0].token_index, placements[1].token_index];
    let source_positions: Vec<_> = placements
        .iter()
        .take(2)
        .map(|placement| (i32::from(placement.major), i32::from(placement.minor)))
        .collect();
    let (anchor_major, anchor_minor) = sprite_group_anchor(
        &editor.controller.as_ref().unwrap().level().sprites,
        &selected,
    )
    .unwrap();
    let expected_delta = 511
        - source_positions
            .iter()
            .map(|position| position.0)
            .max()
            .unwrap();
    assert!(expected_delta < 511 - anchor_major);
    editor.selected_sprite_group = selected;
    editor.selected_sprite = editor.selected_sprite_group[0];
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Sprite);
    editor.object_group_drag = Some(CanvasObjectGroupDrag {
        domain: CanvasEntitySelection::Sprite,
        origin_major: anchor_major,
        origin_minor: anchor_minor,
        secondary: false,
    });
    let canvas = egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(512.0, f32::from(NATIVE_LEVEL_MINOR_TILES)),
    );
    editor.finish_object_group_drag(
        Some(egui::pos2(511.5, anchor_minor as f32 + 0.5)),
        canvas,
        1.0,
        false,
    );
    assert!(editor.error.is_none(), "{:?}", editor.error);
    let moved = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .sprites
        .native_placements();
    for (ordinal, selected) in editor.selected_sprite_group.iter().enumerate() {
        let placement = moved
            .iter()
            .find(|placement| placement.token_index == *selected)
            .unwrap();
        assert_eq!(
            i32::from(placement.major),
            source_positions[ordinal].0 + expected_delta
        );
        assert_eq!(i32::from(placement.minor), source_positions[ordinal].1);
    }
    assert_eq!(
        editor
            .selected_sprite_group
            .iter()
            .filter_map(|selected| moved
                .iter()
                .find(|placement| placement.token_index == *selected))
            .map(|placement| placement.major)
            .max(),
        Some(511)
    );
}

#[test]
fn object_select_all_shortcut_excludes_controls_and_group_delete_is_atomic() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x105,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    let original = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .clone();
    let expected = original
        .native_placements()
        .into_iter()
        .map(|placement| placement.record_index)
        .collect::<Vec<_>>();
    assert!(expected.len() > 1);
    editor.toolbar_edit_layer1();
    assert_eq!(
        editor.canvas_entity_selection,
        Some(CanvasEntitySelection::Layer1Object)
    );
    editor.toolbar_select_all();
    assert_eq!(editor.selected_object_group, expected);
    assert!(
        editor
            .selected_object_group
            .iter()
            .all(|index| original.records[*index].is_positioned_object())
    );

    editor.toolbar_delete_selection();
    assert!(editor.error.is_none(), "{:?}", editor.error);
    let remaining = &editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .records;
    assert!(
        remaining
            .iter()
            .all(|record| !record.is_positioned_object())
    );
    assert!(editor.selected_object_group.is_empty());
    assert_eq!(editor.canvas_entity_selection, None);

    editor.toolbar_edit_sprites();
    assert_eq!(
        editor.canvas_entity_selection,
        Some(CanvasEntitySelection::Sprite)
    );
    assert_eq!(editor.selected_sprite_group, vec![editor.selected_sprite]);
    editor.toolbar_edit_layer2();
    assert_eq!(editor.canvas_entity_selection, None);
}

#[test]
fn select_screen_collects_only_the_active_domains_visible_native_placements() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x105,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );

    let object_placements = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .native_placements();
    let object_screen = object_placements[0].major / 16;
    let expected_objects = object_placements
        .iter()
        .filter(|placement| placement.major / 16 == object_screen)
        .map(|placement| placement.record_index)
        .collect::<Vec<_>>();
    editor.canvas_navigation_screen = object_screen;
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Layer1Object);
    editor.apply_canvas_entity_shortcut(CanvasEntityShortcut::SelectScreen);
    assert_eq!(editor.selected_object_group, expected_objects);
    assert!(editor.error.is_none(), "{:?}", editor.error);

    let sprite_placements = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .sprites
        .native_placements();
    let sprite_screen = sprite_placements[0].major / 16;
    let expected_sprites = sprite_placements
        .iter()
        .filter(|placement| placement.major / 16 == sprite_screen)
        .map(|placement| placement.token_index)
        .collect::<Vec<_>>();
    editor.canvas_navigation_screen = sprite_screen;
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Sprite);
    editor.apply_canvas_entity_shortcut(CanvasEntityShortcut::SelectScreen);
    assert_eq!(editor.selected_sprite_group, expected_sprites);
    assert!(editor.error.is_none(), "{:?}", editor.error);
}

#[test]
fn duplicate_to_next_screen_moves_complete_groups_in_one_undo_step() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x105,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );

    let original_objects = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .clone();
    let placements = original_objects.native_placements();
    let screen = placements
        .iter()
        .find(|placement| placement.major <= 495)
        .unwrap()
        .major
        / 16;
    let selected = placements
        .iter()
        .filter(|placement| placement.major / 16 == screen)
        .map(|placement| placement.record_index)
        .collect::<Vec<_>>();
    let source_positions = placements
        .iter()
        .filter(|placement| selected.contains(&placement.record_index))
        .map(|placement| (placement.major, placement.minor))
        .collect::<Vec<_>>();
    editor.canvas_navigation_screen = screen;
    editor.selected_object = selected[0];
    editor.selected_object_group = selected;
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Layer1Object);
    editor.apply_canvas_entity_shortcut(CanvasEntityShortcut::DuplicateNextScreen);
    assert!(editor.error.is_none(), "{:?}", editor.error);
    assert_eq!(editor.canvas_navigation_screen, screen + 1);
    let updated = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .native_placements();
    let clone_positions = editor
        .selected_object_group
        .iter()
        .filter_map(|index| {
            updated
                .iter()
                .find(|placement| placement.record_index == *index)
        })
        .map(|placement| (placement.major, placement.minor))
        .collect::<Vec<_>>();
    assert_eq!(clone_positions.len(), source_positions.len());
    assert_eq!(
        clone_positions,
        source_positions
            .iter()
            .map(|(major, minor)| (major + 16, *minor))
            .collect::<Vec<_>>()
    );
    assert!(editor.controller.as_mut().unwrap().undo());
    assert_eq!(
        editor.controller.as_ref().unwrap().level().layer1.objects,
        original_objects
    );

    let original_sprites = editor.controller.as_ref().unwrap().level().sprites.clone();
    let placements = original_sprites.native_placements();
    let screen = placements
        .iter()
        .find(|placement| placement.major <= 495)
        .unwrap()
        .major
        / 16;
    let selected = placements
        .iter()
        .filter(|placement| placement.major / 16 == screen)
        .map(|placement| placement.token_index)
        .collect::<Vec<_>>();
    let source_positions = placements
        .iter()
        .filter(|placement| selected.contains(&placement.token_index))
        .map(|placement| (placement.major, placement.minor, placement.sprite_number))
        .collect::<Vec<_>>();
    editor.canvas_navigation_screen = screen;
    editor.selected_sprite = selected[0];
    editor.selected_sprite_group = selected;
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Sprite);
    editor.apply_canvas_entity_shortcut(CanvasEntityShortcut::DuplicateNextScreen);
    assert!(editor.error.is_none(), "{:?}", editor.error);
    let updated = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .sprites
        .native_placements();
    let clone_positions = editor
        .selected_sprite_group
        .iter()
        .filter_map(|index| {
            updated
                .iter()
                .find(|placement| placement.token_index == *index)
        })
        .map(|placement| (placement.major, placement.minor, placement.sprite_number))
        .collect::<Vec<_>>();
    assert_eq!(
        clone_positions,
        source_positions
            .iter()
            .map(|(major, minor, number)| (major + 16, *minor, *number))
            .collect::<Vec<_>>()
    );
    assert!(editor.controller.as_mut().unwrap().undo());
    assert_eq!(
        editor.controller.as_ref().unwrap().level().sprites,
        original_sprites
    );
}

#[test]
fn object_group_shortcuts_duplicate_and_delete_the_complete_selection() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x105,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    let original = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .clone();
    let placements = original.native_placements();
    editor.selected_object_group = vec![placements[0].record_index, placements[1].record_index];
    editor.selected_object = editor.selected_object_group[0];
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Layer1Object);

    editor.apply_canvas_entity_shortcut(CanvasEntityShortcut::Duplicate);
    assert!(editor.error.is_none(), "{:?}", editor.error);
    assert_eq!(editor.selected_object_group.len(), 2);
    assert_eq!(
        editor
            .controller
            .as_ref()
            .unwrap()
            .level()
            .layer1
            .objects
            .native_placements()
            .len(),
        placements.len() + 2
    );
    editor.apply_canvas_entity_shortcut(CanvasEntityShortcut::Remove);
    assert!(editor.error.is_none(), "{:?}", editor.error);
    let restored = &editor.controller.as_ref().unwrap().level().layer1.objects;
    let semantic = |stream: &lm_level::ObjectStream| {
        let mut placements = stream
            .native_placements()
            .into_iter()
            .map(|placement| {
                let record = &stream.records[placement.record_index];
                (
                    placement.major,
                    placement.minor,
                    record.command_id(),
                    record.parameter(),
                )
            })
            .collect::<Vec<_>>();
        placements.sort_unstable();
        placements
    };
    assert_eq!(semantic(restored), semantic(&original));
    assert!(editor.selected_object_group.is_empty());
    assert_eq!(editor.canvas_entity_selection, None);
}

#[test]
fn insert_shortcut_places_one_active_object_template_at_the_pointer() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x105,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    let original = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .clone();
    let placements = original.native_placements();
    editor.selected_object_group = vec![placements[0].record_index, placements[1].record_index];
    editor.selected_object = editor.selected_object_group[0];
    editor.object_form = ObjectForm::from_record(&original.records[editor.selected_object]);
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Layer1Object);
    let canvas = egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(512.0, f32::from(NATIVE_LEVEL_MINOR_TILES)),
    );
    editor.apply_canvas_insert_shortcut(egui::pos2(10.5, 10.5), canvas, 1.0, false);

    assert!(editor.error.is_none(), "{:?}", editor.error);
    let updated = &editor.controller.as_ref().unwrap().level().layer1.objects;
    assert_eq!(
        updated.native_placements().len(),
        original.native_placements().len() + 1
    );
    let inserted = updated
        .native_placements()
        .into_iter()
        .find(|placement| placement.record_index == editor.selected_object)
        .unwrap();
    assert_eq!((inserted.major, inserted.minor), (10, 10));
    assert_eq!(editor.selected_object_group, vec![editor.selected_object]);
}

#[test]
fn sprite_group_shortcuts_duplicate_and_delete_the_complete_selection() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x105,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    let original = editor.controller.as_ref().unwrap().level().sprites.clone();
    let placements = original.native_placements();
    editor.selected_sprite_group = vec![placements[0].token_index, placements[1].token_index];
    editor.selected_sprite = editor.selected_sprite_group[0];
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Sprite);

    editor.apply_canvas_entity_shortcut(CanvasEntityShortcut::Duplicate);
    assert!(editor.error.is_none(), "{:?}", editor.error);
    assert_eq!(editor.selected_sprite_group.len(), 2);
    assert_eq!(
        editor
            .controller
            .as_ref()
            .unwrap()
            .level()
            .sprites
            .native_placements()
            .len(),
        placements.len() + 2
    );
    editor.apply_canvas_entity_shortcut(CanvasEntityShortcut::Remove);
    assert!(editor.error.is_none(), "{:?}", editor.error);
    assert_eq!(
        editor.controller.as_ref().unwrap().level().sprites,
        original
    );
    assert!(editor.selected_sprite_group.is_empty());
    assert_eq!(editor.canvas_entity_selection, None);
}

#[test]
fn toolbar_coordinate_commands_nudge_objects_and_sprites_through_staged_history() {
    assert_eq!(screen_nudge_delta(false, 1, -2), (1, -2));
    assert_eq!(screen_nudge_delta(true, 1, -2), (-2, 1));
    assert_eq!(
        canvas_nudge_delta(egui::Key::ArrowLeft, false),
        Some((-1, 0))
    );
    assert_eq!(
        canvas_nudge_delta(egui::Key::ArrowDown, false),
        Some((0, 1))
    );
    assert_eq!(
        canvas_nudge_delta(egui::Key::ArrowRight, true),
        Some((16, 0))
    );
    assert_eq!(canvas_nudge_delta(egui::Key::ArrowUp, true), Some((0, -16)));
    assert_eq!(canvas_nudge_delta(egui::Key::Enter, false), None);

    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::ExpandRom(lm_app::RomExpansionCommand {
        expected_revision: 0,
        mapper: Mapper::LoRom,
        target_logical_len: 0x10_0000,
        fill: 0xff,
        checksum_field: 0x7fdc,
    }))
    .unwrap();
    let expanded_baseline = app.project().unwrap().rom.logical_bytes().to_vec();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x105,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );

    let original_level = editor.controller.as_ref().unwrap().level().clone();
    let object = original_level
        .layer1
        .objects
        .native_placements()
        .into_iter()
        .find(|placement| placement.major < 511)
        .unwrap();
    editor.selected_object = object.record_index;
    editor.selected_object_group = vec![object.record_index];
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Layer1Object);
    editor.toolbar_nudge_selection(1, 0);
    assert!(editor.error.is_none(), "{:?}", editor.error);
    let moved_object = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .native_placements()
        .into_iter()
        .find(|placement| {
            editor
                .selected_object_group
                .contains(&placement.record_index)
        })
        .unwrap();
    assert_eq!(moved_object.major, object.major + 1);
    assert_eq!(moved_object.minor, object.minor);
    assert!(editor.controller.as_mut().unwrap().undo());
    assert_eq!(editor.controller.as_ref().unwrap().level(), &original_level);

    let sprite = original_level
        .sprites
        .native_placements()
        .into_iter()
        .find(|placement| placement.minor > 0)
        .unwrap();
    editor.selected_sprite = sprite.token_index;
    editor.selected_sprite_group = vec![sprite.token_index];
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Sprite);
    editor.toolbar_nudge_selection(0, -1);
    assert!(editor.error.is_none(), "{:?}", editor.error);
    let moved_sprite = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .sprites
        .native_placements()
        .into_iter()
        .find(|placement| {
            editor
                .selected_sprite_group
                .contains(&placement.token_index)
        })
        .unwrap();
    assert_eq!(moved_sprite.major, sprite.major);
    assert_eq!(moved_sprite.minor + 1, sprite.minor);

    app.dispatch(prepare_commit(editor.controller.as_ref().unwrap(), &snapshot).unwrap())
        .unwrap();
    let reopened = app
        .project()
        .unwrap()
        .load_level_slot(
            0x105,
            lm_profile::smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .unwrap();
    let reopened_sprite = reopened
        .sprites
        .native_placements()
        .into_iter()
        .find(|placement| {
            placement.major == moved_sprite.major
                && placement.minor == moved_sprite.minor
                && placement.sprite_number == moved_sprite.sprite_number
        });
    assert!(reopened_sprite.is_some());
    app.dispatch(Command::Undo).unwrap();
    assert_eq!(
        app.project().unwrap().rom.logical_bytes(),
        expanded_baseline
    );
}

#[test]
fn toolbar_z_order_commands_preserve_positions_commit_reopen_and_undo() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::ExpandRom(lm_app::RomExpansionCommand {
        expected_revision: 0,
        mapper: Mapper::LoRom,
        target_logical_len: 0x10_0000,
        fill: 0xff,
        checksum_field: 0x7fdc,
    }))
    .unwrap();
    let expanded_baseline = app.project().unwrap().rom.logical_bytes().to_vec();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x105,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );

    let original_level = editor.controller.as_ref().unwrap().level().clone();
    let object_placements = original_level.layer1.objects.native_placements();
    let object_pair = object_placements
        .windows(2)
        .find(|pair| {
            original_level.layer1.objects.records[pair[0].record_index]
                != original_level.layer1.objects.records[pair[1].record_index]
        })
        .unwrap();
    let first_object = original_level.layer1.objects.records[object_pair[0].record_index].clone();
    let second_object = original_level.layer1.objects.records[object_pair[1].record_index].clone();
    let mut original_object_positions = object_placements
        .iter()
        .map(|placement| (placement.major, placement.minor))
        .collect::<Vec<_>>();
    original_object_positions.sort_unstable();
    editor.selected_object = object_pair[0].record_index;
    editor.selected_object_group = vec![object_pair[0].record_index];
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Layer1Object);
    editor.toolbar_z_order_step(true);
    assert!(editor.error.is_none(), "{:?}", editor.error);
    let reordered_objects = &editor.controller.as_ref().unwrap().level().layer1.objects;
    assert!(
        reordered_objects
            .records
            .iter()
            .position(|record| record == &first_object)
            .unwrap()
            > reordered_objects
                .records
                .iter()
                .position(|record| record == &second_object)
                .unwrap()
    );
    let mut reordered_object_positions = reordered_objects
        .native_placements()
        .iter()
        .map(|placement| (placement.major, placement.minor))
        .collect::<Vec<_>>();
    reordered_object_positions.sort_unstable();
    assert_eq!(reordered_object_positions, original_object_positions);
    assert!(editor.controller.as_mut().unwrap().undo());
    assert_eq!(editor.controller.as_ref().unwrap().level(), &original_level);

    let source_ordinal = object_placements
        .iter()
        .position(|placement| placement.record_index == object_pair[0].record_index)
        .unwrap();
    let overlap_target = object_placements[source_ordinal + 2];
    let overlap_target_object =
        original_level.layer1.objects.records[overlap_target.record_index].clone();
    editor.layer1_z_order_bounds = object_placements
        .iter()
        .enumerate()
        .map(|(ordinal, placement)| {
            let x = ordinal as f32 * 32.0;
            (
                placement.record_index,
                egui::Rect::from_min_max(egui::pos2(x, 0.0), egui::pos2(x + 10.0, 10.0)),
            )
        })
        .collect();
    let shared_bounds = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(10.0, 10.0));
    editor
        .layer1_z_order_bounds
        .insert(object_pair[0].record_index, shared_bounds);
    editor
        .layer1_z_order_bounds
        .insert(overlap_target.record_index, shared_bounds);
    editor.selected_object = object_pair[0].record_index;
    editor.selected_object_group = vec![object_pair[0].record_index];
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Layer1Object);
    editor.toolbar_overlap_z_order(ZOrderTraversal::Forward);
    assert!(editor.error.is_none(), "{:?}", editor.error);
    let overlap_reordered = &editor.controller.as_ref().unwrap().level().layer1.objects;
    assert!(
        overlap_reordered
            .records
            .iter()
            .position(|record| record == &first_object)
            .unwrap()
            > overlap_reordered
                .records
                .iter()
                .position(|record| record == &overlap_target_object)
                .unwrap()
    );

    let sprite_placements = original_level.sprites.native_placements();
    let sprite_pair = sprite_placements
        .windows(2)
        .find(|pair| {
            pair[0].screen == pair[1].screen
                && original_level.sprites.tokens[pair[0].token_index]
                    != original_level.sprites.tokens[pair[1].token_index]
        })
        .unwrap();
    let first_sprite = original_level.sprites.tokens[sprite_pair[0].token_index].clone();
    let second_sprite = original_level.sprites.tokens[sprite_pair[1].token_index].clone();
    editor.selected_sprite = sprite_pair[0].token_index;
    editor.selected_sprite_group = vec![sprite_pair[0].token_index];
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Sprite);
    editor.toolbar_z_order_step(true);
    assert!(editor.error.is_none(), "{:?}", editor.error);
    let reordered_sprites = &editor.controller.as_ref().unwrap().level().sprites;
    assert!(
        reordered_sprites
            .tokens
            .iter()
            .position(|token| token == &first_sprite)
            .unwrap()
            > reordered_sprites
                .tokens
                .iter()
                .position(|token| token == &second_sprite)
                .unwrap()
    );

    app.dispatch(prepare_commit(editor.controller.as_ref().unwrap(), &snapshot).unwrap())
        .unwrap();
    let reopened = app
        .project()
        .unwrap()
        .load_level_slot(
            0x105,
            lm_profile::smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .unwrap();
    assert!(
        reopened
            .layer1
            .objects
            .records
            .iter()
            .position(|record| record == &first_object)
            .unwrap()
            > reopened
                .layer1
                .objects
                .records
                .iter()
                .position(|record| record == &overlap_target_object)
                .unwrap()
    );
    assert!(
        reopened
            .sprites
            .tokens
            .iter()
            .position(|token| token == &first_sprite)
            .unwrap()
            > reopened
                .sprites
                .tokens
                .iter()
                .position(|token| token == &second_sprite)
                .unwrap()
    );
    app.dispatch(Command::Undo).unwrap();
    assert_eq!(
        app.project().unwrap().rom.logical_bytes(),
        expanded_baseline
    );
}

#[test]
fn ssc_record_lengths_drive_native_sprite_framing() {
    let sidecar = lm_level::SscSidecar::decode(b"10\t50002\t0,0,10\n11\t60012\t0,0,11\n").unwrap();
    let resolved = lm_level::SscResolvedTable::from_sidecar(&sidecar);
    let lengths = sprite_lengths_from_ssc(Some(&resolved)).unwrap();
    assert_eq!(lengths.record_len(&[0, 0, 0x10]), Some(5));
    assert_eq!(lengths.record_len(&[4, 0, 0x11]), Some(6));
    assert_eq!(lengths.record_len(&[8, 0, 0x12]), Some(3));
    assert_ne!(
        ssc_sprite_lengths_signature(Some(&resolved)),
        ssc_sprite_lengths_signature(None)
    );
}

#[test]
fn conflicting_ssc_record_lengths_fail_before_level_decode() {
    let sidecar = lm_level::SscSidecar::decode(b"10\t40002\t0,0,10\n10\t50003\t0,0,10\n").unwrap();
    let resolved = lm_level::SscResolvedTable::from_sidecar(&sidecar);
    let error = sprite_lengths_from_ssc(Some(&resolved)).unwrap_err();
    assert!(error.contains("conflicting record lengths 4 and 5"));
}

#[test]
fn semantic_custom_sprite_edit_preserves_declared_extension_width() {
    let sidecar = lm_level::SscSidecar::decode(b"10\t50002\t0,0,10\n").unwrap();
    let resolved = lm_level::SscResolvedTable::from_sidecar(&sidecar);
    let lengths = sprite_lengths_from_ssc(Some(&resolved)).unwrap();
    let token = SpriteToken::Record(lm_level::SpriteRecord {
        encoded: vec![0, 0, 0x10, 0xaa, 0xbb],
    });
    let mut form = SpriteForm::from_token(0, Some(&token));
    form.x = 7;
    let NativeLevelEdit::SetSpriteFields { index, fields } =
        form.semantic_edit(0, Some(&token), &lengths).unwrap()
    else {
        panic!("semantic edit must emit typed fields");
    };
    let mut stream = lm_level::NativeSpriteStream {
        header: 0,
        expanded: false,
        tokens: vec![token],
    };
    let selected = stream
        .set_record_fields(index, fields, false, &lengths)
        .unwrap();
    let SpriteToken::Record(record) = &stream.tokens[selected] else {
        unreachable!();
    };
    assert_eq!(&record.encoded[3..], &[0xaa, 0xbb]);
    assert_eq!(record.native_fields().unwrap().x, 7);
}

#[test]
fn mixed_width_ssc_catalog_sprites_commit_reopen_and_undo_exactly() {
    let bytes = crate::test_support::pristine_smw_us_rom_bytes();
    let sidecar = lm_level::SscSidecar::decode(
        b"F0\t40002\t0,0,10\nF0\t50012\t0,0,11\nF0\t60022\t0,0,12\nF0\t70032\t0,0,13\n",
    )
    .unwrap();
    let resolved = lm_level::SscResolvedTable::from_sidecar(&sidecar);
    let lengths = sprite_lengths_from_ssc(Some(&resolved)).unwrap();

    let mut app = AppState::default();
    app.load_rom(bytes).unwrap();
    app.dispatch(Command::ExpandRom(lm_app::RomExpansionCommand {
        expected_revision: 0,
        mapper: Mapper::LoRom,
        target_logical_len: 0x10_0000,
        fill: 0xff,
        checksum_field: 0x7fdc,
    }))
    .unwrap();
    let expanded_baseline = app.project().unwrap().rom.logical_bytes().to_vec();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x105,
            sprite_lengths_signature: ssc_sprite_lengths_signature(Some(&resolved)),
        },
        Some(&resolved),
    );
    assert!(editor.error.is_none(), "{:?}", editor.error);
    let initial_token_count = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .sprites
        .tokens
        .len();
    editor.selected_sprite = initial_token_count.saturating_sub(1);
    let mut expected = Vec::new();
    for (case, sprite) in resolved.sprites().iter().enumerate() {
        let declared_length = case + 4;
        editor.choose_custom_sprite(sprite.selector);
        assert_eq!(
            editor.sprite_catalog_preview_selector,
            Some(sprite.selector)
        );
        let SpriteToken::Record(chosen) =
            crate::native_level_document_form::parse_sprite_token(&editor.sprite_form.encoded)
                .unwrap()
        else {
            panic!("SSC catalog selection must construct an ordinary sprite record");
        };
        assert_eq!(chosen.encoded.len(), declared_length);
        assert_eq!(chosen.native_fields().unwrap().sprite_number, 0xf0);
        assert_eq!(
            chosen.native_fields().unwrap().extra_bits,
            u8::try_from(case).unwrap()
        );
        assert!(chosen.encoded[3..].iter().all(|byte| *byte == 0));

        let token_count = initial_token_count + case;
        editor.insert_sprite(token_count);
        editor.sprite_form.x = 5 + u8::try_from(case).unwrap();
        editor.sprite_form.y_low = 0x18 + u8::try_from(case).unwrap();
        editor.apply_sprite_semantic_fields();
        let inserted = editor.selected_sprite;
        let SpriteToken::Record(staged) =
            &editor.controller.as_ref().unwrap().level().sprites.tokens[inserted]
        else {
            panic!("SSC insertion must remain an ordinary sprite record");
        };
        assert_eq!(staged.encoded.len(), declared_length);
        assert!(staged.encoded[3..].iter().all(|byte| *byte == 0));
        assert_eq!(
            editor.sprite_form.encoded,
            crate::level_editor_forms::format_bytes(&staged.encoded)
        );
        expected.push(staged.encoded.clone());
    }

    app.dispatch(prepare_commit(editor.controller.as_ref().unwrap(), &snapshot).unwrap())
        .unwrap();
    let reopened = app
        .project()
        .unwrap()
        .load_level_slot(
            0x105,
            lm_profile::smw_us_v1_vanilla_level_layout(),
            &lengths,
        )
        .unwrap();
    for encoded in expected {
        assert!(reopened.sprites.tokens.iter().any(|token| {
            matches!(token, SpriteToken::Record(record) if record.encoded == encoded)
        }));
    }
    app.dispatch(Command::Undo).unwrap();
    assert_eq!(
        app.project().unwrap().rom.logical_bytes(),
        expanded_baseline
    );
}

#[test]
fn raw_sprite_replacement_reloads_committed_semantic_fields() {
    let bytes = crate::test_support::pristine_smw_us_rom_bytes();
    let mut app = AppState::default();
    app.load_rom(bytes).unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let controller = LevelController::decode(
        &snapshot,
        lm_profile::smw_us_v1_vanilla_level_layout(),
        &SpriteLengthTable::standard(),
    )
    .unwrap();
    let selected = controller
        .level()
        .sprites
        .tokens
        .iter()
        .position(|token| matches!(token, SpriteToken::Record(_)))
        .unwrap();
    let replacement = SpriteToken::Record(lm_level::SpriteRecord {
        encoded: vec![0xdb, 0x3e, 0x55],
    });
    let mut editor = VanillaLevelEditor {
        controller: Some(controller),
        selected_sprite: selected,
        sprite_form: SpriteForm {
            encoded: "stale raw text".into(),
            semantic_record: false,
            ..SpriteForm::default()
        },
        ..VanillaLevelEditor::default()
    };

    editor.apply_sprite_result(Ok(NativeLevelEdit::ReplaceSprite {
        index: selected,
        token: replacement,
    }));

    assert_eq!(editor.error, None);
    assert_eq!(editor.sprite_form.encoded, "DB 3E 55");
    assert_eq!(
        (
            editor.sprite_form.y_low,
            editor.sprite_form.extra_bits,
            editor.sprite_form.screen,
            editor.sprite_form.x,
            editor.sprite_form.sprite_number,
            editor.sprite_form.semantic_record,
        ),
        (0x1d, 2, 0x1e, 3, 0x55, true)
    );
}

#[test]
fn semantic_legacy_sprite_position_edit_sorts_and_tracks_the_selected_record() {
    let bytes = crate::test_support::pristine_smw_us_rom_bytes();
    let mut app = AppState::default();
    app.load_rom(bytes).unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let controller = LevelController::decode(
        &snapshot,
        lm_profile::smw_us_v1_vanilla_level_layout(),
        &SpriteLengthTable::standard(),
    )
    .unwrap();
    let selected = controller
        .level()
        .sprites
        .tokens
        .iter()
        .position(|token| matches!(token, SpriteToken::Record(_)))
        .unwrap();
    let mut editor = VanillaLevelEditor {
        sprite_form: SpriteForm::from_token(
            controller.level().sprites.header,
            controller.level().sprites.tokens.get(selected),
        ),
        controller: Some(controller),
        selected_sprite: selected,
        ..VanillaLevelEditor::default()
    };
    editor.sprite_form.screen = 0x1f;
    let edit = editor
        .sprite_form
        .semantic_edit(
            selected,
            editor
                .controller
                .as_ref()
                .unwrap()
                .level()
                .sprites
                .tokens
                .get(selected),
            &SpriteLengthTable::standard(),
        )
        .unwrap();
    let NativeLevelEdit::SetSpriteFields { index, fields } = edit else {
        unreachable!();
    };
    let mut expected = editor.controller.as_ref().unwrap().level().sprites.clone();
    let expected_selected = expected
        .set_record_fields(index, fields, false, &SpriteLengthTable::standard())
        .unwrap();

    editor.apply_sprite_semantic_fields();

    assert_eq!(editor.error, None);
    assert_eq!(editor.selected_sprite, expected_selected);
    assert_eq!(
        editor.controller.as_ref().unwrap().level().sprites,
        expected
    );
    assert_eq!(editor.sprite_form.screen, 0x1f);
    assert_eq!(
        crate::native_level_document_form::parse_sprite_token(&editor.sprite_form.encoded).unwrap(),
        expected.tokens[expected_selected]
    );
}

#[test]
fn expanded_sprite_canvas_edits_rebuild_controls_commit_reopen_and_undo() {
    let mut bytes = crate::test_support::pristine_smw_us_rom_bytes();
    let mut layout = lm_profile::smw_us_v1_vanilla_level_layout();
    let image = RomImage::from_bytes(bytes.clone()).unwrap();
    let original = lm_project::Project::new(image)
        .load_level_slot(0x105, layout, &SpriteLengthTable::standard())
        .unwrap();
    let record = original
        .sprites
        .tokens
        .iter()
        .find_map(|token| match token {
            SpriteToken::Record(record) => Some(record.clone()),
            SpriteToken::Screen(_) | SpriteToken::Control(_) => None,
        })
        .unwrap();
    let expanded = lm_level::NativeSpriteStream {
        header: original.sprites.header,
        expanded: true,
        tokens: vec![SpriteToken::Screen(2), SpriteToken::Record(record)],
    };
    let encoded = expanded
        .encode_for_table(&SpriteLengthTable::standard())
        .unwrap();
    let image = RomImage::from_bytes(bytes.clone()).unwrap();
    let sprite_offset = layout
        .sprites
        .read_snes_pointer(&image, 0x105)
        .unwrap()
        .to_pc(Mapper::LoRom)
        .unwrap();
    bytes[sprite_offset..sprite_offset + encoded.len()].copy_from_slice(&encoded);
    let checksum = lm_rom::compute_snes_checksum(&bytes, 0x7fdc).unwrap();
    bytes[0x7fdc..0x7fe0].copy_from_slice(&checksum.encoded());
    layout.expanded_sprites = true;

    let mut app = AppState::default();
    app.load_rom(bytes).unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let baseline = RomImage::from_bytes(snapshot.rom_bytes.clone())
        .unwrap()
        .logical_bytes()
        .to_vec();
    let controller =
        LevelController::decode(&snapshot, layout, &SpriteLengthTable::standard()).unwrap();
    assert_eq!(controller.level().sprites.tokens, expanded.tokens);
    let mut editor = VanillaLevelEditor {
        controller: Some(controller),
        selected_sprite: 1,
        sprite_form: SpriteForm::from_token(expanded.header, expanded.tokens.get(1)),
        ..VanillaLevelEditor::default()
    };
    let cell = 8.0;
    let canvas = egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(512.0 * cell, f32::from(NATIVE_LEVEL_MINOR_TILES) * cell),
    );
    editor
        .controller
        .as_mut()
        .unwrap()
        .apply_edits(&[NativeLevelEdit::InsertSprite {
            index: 1,
            token: SpriteToken::Control(0x90),
        }])
        .unwrap();
    assert!(
        editor
            .controller
            .as_ref()
            .unwrap()
            .level()
            .sprites
            .tokens
            .iter()
            .all(|token| !matches!(token, SpriteToken::Control(_)))
    );
    editor.move_sprite_to_canvas(1, egui::pos2(52.5 * cell, 6.5 * cell), canvas, cell, false);

    assert_eq!(editor.error, None);
    assert_eq!(editor.selected_sprite, 0);
    assert!(matches!(
        editor
            .controller
            .as_ref()
            .unwrap()
            .level()
            .sprites
            .tokens
            .as_slice(),
        [SpriteToken::Record(_)]
    ));
    let placement = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .sprites
        .native_placements()[0];
    assert_eq!(
        (placement.screen, placement.major, placement.minor),
        (3, 52, 6)
    );
    assert_eq!(editor.sprite_form.screen, 3);
    assert_eq!(editor.sprite_form.x, 4);
    assert_eq!(editor.sprite_form.y_low, 6);
    assert!(!editor.controller.as_ref().unwrap().level().sprites.expanded);
    assert!(!lm_level::NativeSpriteStream::header_uses_expanded_framing(
        editor.controller.as_ref().unwrap().level().sprites.header
    ));
    editor.placement_mode = Some(CanvasPlacementMode::Sprite);
    editor.place_sprite_at_canvas(egui::pos2(69.5 * cell, 7.5 * cell), canvas, cell, false);
    assert_eq!(editor.error, None);
    assert_eq!(editor.selected_sprite, 1);
    assert_eq!(editor.placement_mode, Some(CanvasPlacementMode::Sprite));
    let placements = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .sprites
        .native_placements();
    assert_eq!(placements.len(), 2);
    assert!(!editor.controller.as_ref().unwrap().level().sprites.expanded);
    assert_eq!(
        (
            placements[1].screen,
            placements[1].major,
            placements[1].minor
        ),
        (4, 69, 7)
    );
    assert!(editor.has_sprite_only_changes());
    let expected_lmsw = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .sprites
        .encode_for_table(&SpriteLengthTable::standard())
        .unwrap();
    assert_eq!(editor.lmsw_sprite_payload().unwrap(), expected_lmsw[1..]);

    let options = LevelSaveOptions {
        layer1_allocation: AllocationPolicy {
            search: 0x40_000..0x80_000,
            bank_size: Some(0x8000),
            fill_bytes: vec![0xff],
            protected: vec![],
        },
        sprite_allocation: AllocationPolicy {
            search: pristine_sprite_bank_range(
                &RomImage::from_bytes(snapshot.rom_bytes.clone()).unwrap(),
                layout,
            )
            .unwrap(),
            bank_size: Some(0x8000),
            fill_bytes: vec![0xff],
            protected: vec![],
        },
        previous_layer1: None,
        previous_sprites: None,
        reuse_identical: true,
        erase_fill: 0xff,
    };
    let command = editor
        .controller
        .as_ref()
        .unwrap()
        .prepare_commit_with_shared_bank_sprite_relocation("Move expanded sprite", &options)
        .unwrap()
        .into_command();
    app.dispatch(command).unwrap();
    layout.expanded_sprites = editor.controller.as_ref().unwrap().level().sprites.expanded;
    let reopened = app
        .project()
        .unwrap()
        .load_level_slot(0x105, layout, &SpriteLengthTable::standard())
        .unwrap();
    assert_eq!(
        reopened.sprites,
        editor.controller.as_ref().unwrap().level().sprites
    );
    app.dispatch(Command::Undo).unwrap();
    assert_eq!(app.project().unwrap().rom.logical_bytes(), baseline);
}

#[test]
fn custom_sprite_catalog_deduplicates_defaults_and_filters_descriptions() {
    let sidecar = lm_level::SscSidecar::decode(
        b"10\t50000\tCustom Koopa\n10\t50002\t0,0,10\n10\t50003\t0,0,11\n11\t60012\t0,0,12\n",
    )
    .unwrap();
    let resolved = lm_level::SscResolvedTable::from_sidecar(&sidecar);
    let all = custom_sprite_catalog_entries(&resolved, "");
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].selector.sprite_number, 0x10);
    assert_eq!(all[1].selector.extra_bits, 1);
    assert_eq!(
        custom_sprite_catalog_entries(&resolved, "koopa")[0]
            .selector
            .sprite_number,
        0x10
    );
    assert_eq!(
        custom_sprite_catalog_entries(&resolved, "11/1")[0]
            .selector
            .sprite_number,
        0x11
    );
}

#[test]
fn custom_catalog_selection_materializes_declared_zero_filled_extension() {
    let sidecar = lm_level::SscSidecar::decode(b"10\t50002\t0,0,10\n").unwrap();
    let resolved = lm_level::SscResolvedTable::from_sidecar(&sidecar);
    let lengths = sprite_lengths_from_ssc(Some(&resolved)).unwrap();
    let fields = NativeSpriteRecordFields {
        y_low: 4,
        extra_bits: 0,
        screen: 3,
        x: 2,
        sprite_number: 0x10,
    };
    let SpriteToken::Record(record) = custom_sprite_token(fields, &lengths).unwrap() else {
        panic!("custom catalog always materializes an ordinary record");
    };
    assert_eq!(record.encoded, vec![0x40, 0x23, 0x10, 0, 0]);
    assert_eq!(record.native_fields().unwrap(), fields);
}

#[test]
fn catalog_preview_uses_current_packed_position_and_orientation() {
    let form = SpriteForm {
        y_low: 0x11,
        extra_bits: 2,
        screen: 0x1e,
        x: 0x0f,
        ..SpriteForm::default()
    };
    let mode = sprite_catalog_preview_mode(&form, true, 7, 5);
    assert_eq!(mode.placement_first, 0x1f);
    assert_ne!(
        mode.placement_first,
        packed_sprite_first(NativeSpriteRecordFields {
            y_low: form.y_low,
            extra_bits: form.extra_bits,
            screen: form.screen,
            x: form.x,
            sprite_number: form.sprite_number,
        })
    );
    assert_eq!(mode.placement_major, 0x1ef);
    assert_eq!(mode.placement_minor, 0x11);
    assert_eq!(mode.level_mode, 7);
    assert_eq!(mode.sprite_graphics_mode, 5);
    assert_eq!(
        mode.level_orientation,
        lm_render::StandardLevelOrientation::Vertical
    );
}

#[test]
fn pristine_sprite_header_form_preserves_expanded_framing() {
    let mut form = SpriteForm::from_token(0x20, None);
    form.sprite_memory = 0x12;
    form.sprite_buoyancy_1 = true;
    assert_eq!(form.semantic_header().unwrap(), 0xb2);

    form.sprite_memory = 0x13;
    assert_eq!(
        form.semantic_header().unwrap_err(),
        "sprite memory setting must be in 00..=12, got 13"
    );
}

#[test]
fn sprite_form_edits_packed_native_fields_without_raw_bytes() {
    let token = SpriteToken::Record(lm_level::SpriteRecord {
        encoded: vec![0x9a, 0xc7, 0x42],
    });
    let mut form = SpriteForm::from_token(7, Some(&token));
    assert_eq!(
        (
            form.y_low,
            form.extra_bits,
            form.screen,
            form.x,
            form.sprite_number,
        ),
        (9, 2, 23, 12, 0x42)
    );
    form.y_low = 0x1d;
    form.screen = 0x1e;
    form.x = 3;
    form.sprite_number = 0x55;
    assert_eq!(
        form.semantic_edit(4, Some(&token), &SpriteLengthTable::standard())
            .unwrap(),
        NativeLevelEdit::SetSpriteFields {
            index: 4,
            fields: NativeSpriteRecordFields {
                y_low: 0x1d,
                extra_bits: 2,
                screen: 0x1e,
                x: 3,
                sprite_number: 0x55,
            },
        }
    );
}

#[test]
fn sprite_form_rejects_semantic_edits_for_control_tokens() {
    let token = SpriteToken::Screen(7);
    let form = SpriteForm::from_token(0, Some(&token));
    assert!(!form.semantic_record);
    assert!(
        form.semantic_edit(0, Some(&token), &SpriteLengthTable::standard())
            .is_err()
    );
}

#[test]
fn standard_sprite_preview_receives_level_orientation_and_mode() {
    let placement = lm_level::NativeSpritePlacement {
        token_index: 3,
        first_byte: 0x91,
        screen: 2,
        major: 0x24,
        minor: 9,
        sprite_number: 0xe5,
        extra_bits: 1,
    };
    let horizontal = standard_sprite_preview_mode(&placement, false, 3, 5, 1, 2, 4);
    assert_eq!(horizontal.placement_first, 0x94);
    assert_eq!(horizontal.placement_major, 0x24);
    assert_eq!(horizontal.placement_minor, 9);
    assert_eq!(horizontal.level_mode, 3);
    assert_eq!(horizontal.sprite_graphics_mode, 5);
    assert_eq!(horizontal.animation_phase, 2);
    assert_eq!(horizontal.sprite_8a_sequence_index, 4);
    assert_eq!(
        horizontal.wide_context,
        lm_render::StandardSpriteWideContext::ValidLong64
    );
    assert_eq!(
        horizontal.level_orientation,
        lm_render::StandardLevelOrientation::Horizontal
    );
    let vertical = standard_sprite_preview_mode(&placement, true, 7, 6, 0, 1, 2);
    assert_eq!(vertical.level_mode, 7);
    assert_eq!(vertical.sprite_graphics_mode, 6);
    assert_eq!(vertical.animation_phase, 1);
    assert_eq!(vertical.sprite_8a_sequence_index, 2);
    assert_eq!(
        vertical.wide_context,
        lm_render::StandardSpriteWideContext::ValidShort
    );
    assert_eq!(
        vertical.level_orientation,
        lm_render::StandardLevelOrientation::Vertical
    );
}

#[test]
fn game_pixel_mode_keeps_sprite_canvas_hit_testing_active_without_editor_overlays() {
    let placement = lm_level::NativeSpritePlacement {
        token_index: 7,
        first_byte: 0,
        screen: 0,
        major: 4,
        minor: 6,
        sprite_number: 0x0f,
        extra_bits: 0,
    };
    let target = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(512.0, 432.0));
    let (tile_x, tile_y) = presented_sprite_tile_coordinates(placement, false);
    let cursor = target.min
        + egui::vec2(
            (f32::from(tile_x) + 0.5) * ROM_LEVEL_CANVAS_CELL,
            (f32::from(tile_y) + 0.5) * ROM_LEVEL_CANVAS_CELL,
        );
    let context = egui::Context::default();
    let mut hit = None;
    let mut selected_only_hit = None;
    let _ = context.run(egui::RawInput::default(), |context| {
        egui::CentralPanel::default().show(context, |ui| {
            hit = draw_sprite_placements(SpritePlacementDraw {
                painter: ui.painter(),
                overlay_painter: ui.painter(),
                target,
                cell_size: ROM_LEVEL_CANVAS_CELL,
                texture: None,
                boss_texture: None,
                mode7_boss_texture: None,
                animated_texture: None,
                placements: std::slice::from_ref(&placement),
                cursor: Some(cursor),
                selected_group: &[],
                selected: 0,
                vertical: false,
                level_mode: 0,
                sprite_tileset: 0,
                sprite_memory_index: 0,
                animation_phase: 0,
                silver_pow_active: false,
                custom_sprites: None,
                custom_map16: None,
                external_textures: &HashMap::new(),
                editor_overlays: false,
                selection_visible: false,
                selected_only: false,
            })
            .hit;
            selected_only_hit = draw_sprite_placements(SpritePlacementDraw {
                painter: ui.painter(),
                overlay_painter: ui.painter(),
                target,
                cell_size: ROM_LEVEL_CANVAS_CELL,
                texture: None,
                boss_texture: None,
                mode7_boss_texture: None,
                animated_texture: None,
                placements: std::slice::from_ref(&placement),
                cursor: Some(cursor),
                selected_group: &[],
                selected: 99,
                vertical: false,
                level_mode: 0,
                sprite_tileset: 0,
                sprite_memory_index: 0,
                animation_phase: 0,
                silver_pow_active: false,
                custom_sprites: None,
                custom_map16: None,
                external_textures: &HashMap::new(),
                editor_overlays: false,
                selection_visible: true,
                selected_only: true,
            })
            .hit;
        });
    });
    assert_eq!(hit, Some(7));
    assert_eq!(selected_only_hit, None);
}

#[test]
fn sprite_animation_clock_is_bounded_and_deterministic() {
    assert_eq!(sprite_animation_phase(f64::NAN), 0);
    assert_eq!(sprite_animation_phase(-1.0), 0);
    assert_eq!(sprite_animation_phase(0.0), 0);
    assert_eq!(sprite_animation_phase(0.124), 0);
    assert_eq!(sprite_animation_phase(0.125), 1);
    assert_eq!(sprite_animation_phase(0.375), 3);
    assert_eq!(sprite_animation_phase(0.5), 0);
}

#[test]
fn map16_animation_clock_tracks_lunar_magics_sixty_millisecond_timer() {
    assert_eq!(map16_animation_phase(f64::NAN), 0);
    assert_eq!(map16_animation_phase(-1.0), 0);
    assert_eq!(map16_animation_phase(0.0), 0);
    assert_eq!(map16_animation_phase(0.059), 0);
    assert_eq!(map16_animation_phase(0.061), 1);
    assert_eq!(map16_animation_phase(0.421), 7);
    assert_eq!(map16_animation_phase(0.481), 0);
}

#[test]
fn canvas_sprite_drag_maps_both_orientations_to_native_fields() {
    let canvas = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(512.0, 256.0));
    let original = NativeSpriteRecordFields {
        y_low: 1,
        extra_bits: 2,
        screen: 3,
        x: 4,
        sprite_number: 0x55,
    };
    let horizontal = sprite_fields_at_canvas_position(
        egui::pos2(10.0 + 35.5 * 8.0, 20.0 + 12.5 * 8.0),
        canvas,
        8.0,
        false,
        original,
    )
    .unwrap();
    assert_eq!(
        horizontal,
        NativeSpriteRecordFields {
            y_low: 12,
            extra_bits: 2,
            screen: 2,
            x: 3,
            sprite_number: 0x55,
        }
    );

    let vertical = sprite_fields_at_canvas_position(
        egui::pos2(10.0 + 7.5 * 8.0, 20.0 + 31.5 * 8.0),
        egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(256.0, 512.0)),
        8.0,
        true,
        original,
    )
    .unwrap();
    assert_eq!(vertical.y_low, 7);
    assert_eq!(vertical.screen, 1);
    assert_eq!(vertical.x, 15);
    assert_eq!(vertical.extra_bits, 2);
    assert_eq!(vertical.sprite_number, 0x55);

    let lower_subscreen = sprite_fields_at_canvas_position(
        egui::pos2(10.0 + 35.5 * 8.0, 20.0 + 6.5 * 8.0),
        canvas,
        8.0,
        false,
        NativeSpriteRecordFields {
            y_low: 0x11,
            ..original
        },
    )
    .unwrap();
    assert_eq!(lower_subscreen.y_low, 6);
}

#[test]
fn canvas_sprite_drag_rejects_outside_and_unrepresentable_positions() {
    let canvas = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(600.0, 600.0));
    let fields = NativeSpriteRecordFields {
        y_low: 0,
        extra_bits: 0,
        screen: 0,
        x: 0,
        sprite_number: 1,
    };
    assert!(
        sprite_fields_at_canvas_position(egui::pos2(-1.0, 1.0), canvas, 1.0, false, fields,)
            .is_none()
    );
    assert!(
        sprite_fields_at_canvas_position(egui::pos2(1.0, 27.0), canvas, 1.0, false, fields,)
            .is_none()
    );
    assert!(
        sprite_fields_at_canvas_position(egui::pos2(512.0, 1.0), canvas, 1.0, false, fields,)
            .is_none()
    );
}

#[test]
fn canvas_object_drag_maps_screen_and_coordinates_in_both_orientations() {
    let horizontal_canvas =
        egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(512.0, 256.0));
    assert_eq!(
        object_placement_at_canvas_position(
            egui::pos2(10.0 + 35.5 * 8.0, 20.0 + 12.5 * 8.0),
            horizontal_canvas,
            8.0,
            false,
        ),
        Some((
            2,
            ObjectCoordinateNibbles {
                first: 12,
                second: 3,
            },
            false,
        ))
    );
    let vertical_canvas =
        egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(256.0, 512.0));
    assert_eq!(
        object_placement_at_canvas_position(
            egui::pos2(10.0 + 7.5 * 8.0, 20.0 + 31.5 * 8.0),
            vertical_canvas,
            8.0,
            true,
        ),
        Some((
            1,
            ObjectCoordinateNibbles {
                first: 15,
                second: 7,
            },
            false,
        ))
    );
}

#[test]
fn canvas_object_drag_accepts_cross_screen_but_rejects_invalid_positions() {
    let canvas = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(512.0, 256.0));
    assert_eq!(
        object_placement_at_canvas_position(egui::pos2(31.0, 4.0), canvas, 1.0, false,),
        Some((
            1,
            ObjectCoordinateNibbles {
                first: 4,
                second: 15,
            },
            false,
        ))
    );
    assert_eq!(
        object_placement_at_canvas_position(egui::pos2(35.0, 16.0), canvas, 1.0, false,),
        Some((
            2,
            ObjectCoordinateNibbles {
                first: 0,
                second: 3,
            },
            true,
        ))
    );
    assert!(
        object_placement_at_canvas_position(egui::pos2(-1.0, 4.0), canvas, 1.0, false,).is_none()
    );
}

#[test]
fn object_insertion_supports_empty_and_selected_streams() {
    assert_eq!(object_insertion_index(0, 0), 0);
    assert_eq!(object_insertion_index(0, 3), 1);
    assert_eq!(object_insertion_index(2, 3), 3);
    assert_eq!(object_insertion_index(99, 3), 3);
}

#[test]
fn overlap_z_order_traversal_skips_nonintersections_and_distinguishes_near_from_far() {
    let bounds = [
        (
            0,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(9.0, 9.0)),
        ),
        (
            1,
            egui::Rect::from_min_max(egui::pos2(2.0, 2.0), egui::pos2(8.0, 8.0)),
        ),
        (
            2,
            egui::Rect::from_min_max(egui::pos2(20.0, 20.0), egui::pos2(30.0, 30.0)),
        ),
        (
            3,
            egui::Rect::from_min_max(egui::pos2(4.0, 4.0), egui::pos2(12.0, 12.0)),
        ),
        (
            4,
            egui::Rect::from_min_max(egui::pos2(7.0, 7.0), egui::pos2(15.0, 15.0)),
        ),
    ]
    .into_iter()
    .collect::<HashMap<_, _>>();
    let order = [0, 1, 2, 3, 4];
    assert_eq!(
        overlap_z_order_permutation(&order, &[1], &bounds, ZOrderTraversal::Forward, |_, _| {
            true
        },)
        .unwrap(),
        [0, 2, 3, 1, 4]
    );
    assert_eq!(
        overlap_z_order_permutation(&order, &[1], &bounds, ZOrderTraversal::Front, |_, _| true,)
            .unwrap(),
        [0, 2, 3, 4, 1]
    );
    assert_eq!(
        overlap_z_order_permutation(&order, &[3], &bounds, ZOrderTraversal::Backward, |_, _| {
            true
        },)
        .unwrap(),
        [0, 3, 1, 2, 4]
    );
    assert_eq!(
        overlap_z_order_permutation(&order, &[3], &bounds, ZOrderTraversal::Back, |_, _| true,)
            .unwrap(),
        [3, 0, 1, 2, 4]
    );
    assert_eq!(
        overlap_z_order_permutation(
            &order,
            &[1],
            &bounds,
            ZOrderTraversal::Front,
            |_, right| *right != 4,
        )
        .unwrap(),
        [0, 2, 3, 1, 4],
        "an incompatible sprite sort group is not crossed"
    );
    assert!(!strict_rect_overlap(
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        egui::Rect::from_min_max(egui::pos2(1.0, 0.0), egui::pos2(2.0, 1.0)),
    ));
}

#[test]
fn overlap_z_order_traversal_keeps_multi_selection_order_stable() {
    let order = [0, 1, 2, 3, 4, 5];
    let bounds = order
        .into_iter()
        .map(|identity| {
            (
                identity,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(16.0, 16.0)),
            )
        })
        .collect::<HashMap<_, _>>();
    let selected = [1, 3];

    assert_eq!(
        overlap_z_order_permutation(
            &order,
            &selected,
            &bounds,
            ZOrderTraversal::Forward,
            |_, _| true,
        )
        .unwrap(),
        [0, 2, 1, 4, 3, 5]
    );
    assert_eq!(
        overlap_z_order_permutation(
            &order,
            &selected,
            &bounds,
            ZOrderTraversal::Front,
            |_, _| true,
        )
        .unwrap(),
        [0, 2, 4, 5, 1, 3]
    );
    assert_eq!(
        overlap_z_order_permutation(
            &order,
            &selected,
            &bounds,
            ZOrderTraversal::Backward,
            |_, _| true,
        )
        .unwrap(),
        [1, 0, 3, 2, 4, 5]
    );
    assert_eq!(
        overlap_z_order_permutation(&order, &selected, &bounds, ZOrderTraversal::Back, |_, _| {
            true
        },)
        .unwrap(),
        [1, 3, 0, 2, 4, 5]
    );
}

#[test]
fn move_buttons_translate_to_pre_move_before_indexes() {
    assert_eq!(move_before_indexes(1, 4, false), Some((0, 0)));
    assert_eq!(move_before_indexes(1, 4, true), Some((3, 2)));
    assert_eq!(move_before_indexes(2, 3, true), None);
    assert_eq!(move_before_indexes(0, 3, false), None);
    assert_eq!(move_before_indexes(9, 3, false), None);
}

#[test]
fn typed_entity_paste_builds_exact_insertions_and_rejects_cross_domain_data() {
    let object = ObjectRecord::new(vec![1, 2, 3]).unwrap();
    let object_text = crate::native_clipboard::encode_level_object(&object).unwrap();
    assert_eq!(
        pasted_object_edit(&object_text, 4).unwrap(),
        NativeLevelEdit::Objects(vec![ObjectEdit::Insert {
            index: 4,
            record: object
        }])
    );

    let sprite = lm_level::SpriteRecord {
        encoded: vec![4, 5, 6],
    };
    let sprite_text = crate::native_clipboard::encode_level_sprite(&sprite).unwrap();
    assert_eq!(
        pasted_sprite_edit(&sprite_text, 2).unwrap(),
        NativeLevelEdit::InsertSprite {
            index: 2,
            token: SpriteToken::Record(sprite)
        }
    );
    assert!(pasted_object_edit(&sprite_text, 0).is_err());
    assert!(pasted_sprite_edit(&object_text, 0).is_err());
}

#[test]
fn toolbar_group_copy_paste_and_cut_share_one_typed_atomic_object_path() {
    let mut app = AppState::default();
    app.load_rom(crate::test_support::pristine_smw_us_rom_bytes())
        .unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let mut editor = VanillaLevelEditor::default();
    editor.load(
        &snapshot,
        EditorKey {
            revision: snapshot.revision,
            level: 0x105,
            sprite_lengths_signature: ssc_sprite_lengths_signature(None),
        },
        None,
    );
    let placements = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .native_placements();
    let selected = vec![placements[0].record_index, placements[1].record_index];
    editor.canvas_entity_selection = Some(CanvasEntitySelection::Layer1Object);
    editor.selected_object = selected[1];
    editor.selected_object_group = selected.clone();
    let CustomCollectionSelection::Objects(custom_objects) =
        editor.custom_collection_selection().unwrap()
    else {
        panic!("Layer 1 selection must produce a custom-object group");
    };
    let custom_stream = lm_level::ObjectStream {
        records: custom_objects,
    };
    let custom_placements = custom_stream.native_placements();
    assert_eq!(
        custom_placements.iter().map(|item| item.major).min(),
        Some(0)
    );
    assert_eq!(
        custom_placements.iter().map(|item| item.minor).min(),
        Some(0)
    );
    let text = editor.toolbar_copy_selection().unwrap();
    let copied = crate::native_clipboard::decode_level_objects(&text).unwrap();
    assert_eq!(copied.len(), 2);

    let before = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .layer1
        .objects
        .records
        .len();
    editor.paste_object(&text, before);
    assert_eq!(editor.selected_object_group.len(), 2);
    assert_eq!(
        editor
            .controller
            .as_ref()
            .unwrap()
            .level()
            .layer1
            .objects
            .records
            .len(),
        before + 2
    );
    let cut = editor.toolbar_cut_selection().unwrap();
    assert_eq!(
        crate::native_clipboard::decode_level_objects(&cut).unwrap(),
        copied
    );
    assert_eq!(
        editor
            .controller
            .as_ref()
            .unwrap()
            .level()
            .layer1
            .objects
            .records
            .len(),
        before
    );
    assert!(editor.toolbar_copy_selection().is_err());

    editor.toolbar_edit_sprites();
    let sprite_indexes = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .sprites
        .native_placements()
        .into_iter()
        .take(2)
        .map(|placement| placement.token_index)
        .collect::<Vec<_>>();
    assert_eq!(sprite_indexes.len(), 2);
    editor.selected_sprite = sprite_indexes[0];
    editor.selected_sprite_group = sprite_indexes;
    let CustomCollectionSelection::Sprites(custom_sprites, _) =
        editor.custom_collection_selection().unwrap()
    else {
        panic!("sprite selection must produce a custom-sprite placement");
    };
    let custom_stream = lm_level::NativeSpriteStream {
        header: 0,
        expanded: false,
        tokens: custom_sprites
            .into_iter()
            .map(SpriteToken::Record)
            .collect(),
    };
    let custom_placements = custom_stream.native_placements();
    assert_eq!(
        custom_placements.iter().map(|item| item.major).min(),
        Some(0)
    );
    assert_eq!(
        custom_placements.iter().map(|item| item.minor).min(),
        Some(0)
    );
    let sprites = editor.toolbar_copy_selection().unwrap();
    assert_eq!(
        crate::native_clipboard::decode_level_sprites(&sprites)
            .unwrap()
            .len(),
        2
    );
    let token_count = editor
        .controller
        .as_ref()
        .unwrap()
        .level()
        .sprites
        .tokens
        .len();
    editor.paste_sprite(&sprites, token_count);
    assert_eq!(
        editor
            .controller
            .as_ref()
            .unwrap()
            .level()
            .sprites
            .tokens
            .len(),
        token_count + 2
    );
}

#[test]
fn external_sprite_texture_cache_materializes_complete_remapped_definition() {
    let source =
        lm_level::SscSidecar::decode(b"10\t2\t0,0,0\n10000\t0\t0-0,0\n20000\t0\t0-0,0\n").unwrap();
    let table = lm_level::SscResolvedTable::from_sidecar(&source);
    let sprite = table.default_display(0x10, 0).unwrap();
    let parts =
        lm_render::render_remapped_lunar_magic_custom_sprite_with(&table, sprite, |index| {
            (index == 0).then_some([0; 4])
        })
        .unwrap();
    assert_eq!(parts[0].graphics_base, 0x2000);
    let mut assets = lm_graphics::ExternalSpriteAssets::default();
    let opaque = lm_graphics::IndexedTile::new([1; lm_graphics::IndexedTile::PIXEL_COUNT]);
    assets
        .set_graphics_slot(0, &lm_graphics::encode_4bpp_tile(&opaque).unwrap())
        .unwrap();
    assets.set_rgb_palette(&[0, 0, 0, 255, 0, 0]).unwrap();
    let mut textures = HashMap::new();
    ensure_remapped_part_textures(
        &egui::Context::default(),
        &mut textures,
        &parts,
        SpriteRasterAssets {
            external: &assets,
            foreground_tiles: &[],
            layer3_tiles: &[],
            vanilla_tiles: &[],
            vanilla_palette: None,
        },
    );
    assert_eq!(textures.len(), parts.len());

    ensure_remapped_part_textures(
        &egui::Context::default(),
        &mut textures,
        &parts,
        SpriteRasterAssets {
            external: &lm_graphics::ExternalSpriteAssets::default(),
            foreground_tiles: &[],
            layer3_tiles: &[],
            vanilla_tiles: &[],
            vanilla_palette: None,
        },
    );
    assert_eq!(
        textures.len(),
        parts.len(),
        "existing textures remain stable until the owning asset revision invalidates them"
    );

    let vanilla_graphics_part = lm_render::RemappedCustomSpritePreviewTile {
        graphics_base: 0,
        ..parts[0]
    };
    ensure_remapped_part_textures(
        &egui::Context::default(),
        &mut textures,
        &[vanilla_graphics_part],
        SpriteRasterAssets {
            external: &assets,
            foreground_tiles: std::slice::from_ref(&opaque),
            layer3_tiles: &[],
            vanilla_tiles: &[],
            vanilla_palette: None,
        },
    );
    assert!(textures.contains_key(&vanilla_graphics_part));

    let vanilla_palette_part = lm_render::RemappedCustomSpritePreviewTile {
        palette_source: None,
        ..parts[0]
    };
    let mut colors = vec![lm_graphics::Bgr555::default(); 16 * 16];
    colors[8 * 16 + 1] = lm_graphics::Bgr555::from_rgb8(lm_graphics::Rgb8 {
        red: 0,
        green: 0,
        blue: 255,
    });
    ensure_remapped_part_textures(
        &egui::Context::default(),
        &mut textures,
        &[vanilla_palette_part],
        SpriteRasterAssets {
            external: &assets,
            foreground_tiles: &[],
            layer3_tiles: &[],
            vanilla_tiles: &[],
            vanilla_palette: Some(&lm_graphics::Palette { colors }),
        },
    );
    assert!(textures.contains_key(&vanilla_palette_part));
}

#[test]
fn ssc_global_graphics_regions_route_foreground_and_sprite_tiles_separately() {
    let foreground = lm_graphics::IndexedTile::new([1; lm_graphics::IndexedTile::PIXEL_COUNT]);
    let sprite = lm_graphics::IndexedTile::new([2; lm_graphics::IndexedTile::PIXEL_COUNT]);
    let layer3 = lm_graphics::IndexedTile::new([3; lm_graphics::IndexedTile::PIXEL_COUNT]);
    let external = lm_graphics::ExternalSpriteAssets::default();
    let assets = SpriteRasterAssets {
        external: &external,
        foreground_tiles: std::slice::from_ref(&foreground),
        layer3_tiles: std::slice::from_ref(&layer3),
        vanilla_tiles: std::slice::from_ref(&sprite),
        vanilla_palette: None,
    };
    assert_eq!(resolve_ssc_graphics_tile(assets, 0), Some(&foreground));
    assert_eq!(resolve_ssc_graphics_tile(assets, 0x400), Some(&sprite));
    assert_eq!(resolve_ssc_graphics_tile(assets, 0x900), Some(&layer3));
    assert_eq!(resolve_ssc_graphics_tile(assets, 0xd00), None);
    assert_eq!(resolve_ssc_graphics_tile(assets, 0x2000), None);
}

#[test]
fn native_canvas_draws_layer2_before_layer1() {
    let layer2_records = vec![ObjectRecord::new(vec![0, 0x10, 0]).unwrap()];
    let layer1_records = vec![ObjectRecord::new(vec![0, 0x20, 0]).unwrap()];
    let layer2_placements = lm_level::ObjectStream {
        records: layer2_records.clone(),
    }
    .native_placements();
    let layer1_placements = lm_level::ObjectStream {
        records: layer1_records.clone(),
    }
    .native_placements();
    let layers = object_draw_layers(
        &layer2_records,
        &layer2_placements,
        &layer1_records,
        &layer1_placements,
    );
    assert_eq!(layers[0].0[0].command_id(), 1);
    assert_eq!(layers[1].0[0].command_id(), 2);
}

#[test]
fn compressed_layer2_index_matches_lunar_magic_row_major_halves() {
    assert_eq!(lm_level::native_layer2_tilemap_index(0, 0), Some(0));
    assert_eq!(lm_level::native_layer2_tilemap_index(1, 0), Some(1));
    assert_eq!(lm_level::native_layer2_tilemap_index(31, 15), Some(767));
    assert_eq!(lm_level::native_layer2_tilemap_index(0, 16), Some(256));
    assert_eq!(lm_level::native_layer2_tilemap_index(31, 31), Some(1023));
    assert_eq!(lm_level::native_layer2_tilemap_index(32, 0), None);
    assert_eq!(lm_level::native_layer2_tilemap_index(0, 32), None);
    let mut indexes = (0..32)
        .flat_map(|y| (0..32).map(move |x| lm_level::native_layer2_tilemap_index(x, y).unwrap()))
        .collect::<Vec<_>>();
    indexes.sort_unstable();
    assert_eq!(indexes, (0..1024).collect::<Vec<_>>());
}

#[test]
fn open_level_at_main_entrance_seeds_both_canvas_axes() {
    let horizontal = VanillaMainEntrance {
        position: 0x0b,
        vertical_settings: 0x04,
        level_mode_and_screen: 0x07,
        ..VanillaMainEntrance::default()
    };
    let marker = horizontal_primary_entrance_marker_pixels(horizontal);
    assert_eq!(
        initial_level_scroll_tiles(horizontal, false, false, true),
        (Some(marker.0 / 16), Some(marker.1 / 16))
    );

    let vertical = VanillaMainEntrance {
        position: 0x06,
        vertical_settings: 0x02,
        level_mode_and_screen: 0x25,
        ..VanillaMainEntrance::default()
    };
    let marker = vertical_primary_entrance_marker_pixels(vertical, true);
    assert_eq!(
        initial_level_scroll_tiles(vertical, true, true, true),
        (Some(marker.0 / 16), Some(marker.1 / 16))
    );
}

#[test]
fn disabling_open_at_main_entrance_retains_legacy_scroll_origin() {
    let entrance = VanillaMainEntrance {
        position: 0x0f,
        vertical_settings: 0x04,
        level_mode_and_screen: 0x07,
        ..VanillaMainEntrance::default()
    };
    assert_eq!(
        initial_level_scroll_tiles(entrance, false, false, false),
        (None, Some(vanilla_horizontal_entrance_scroll_row(entrance)))
    );
    assert_eq!(
        initial_level_scroll_tiles(entrance, true, false, false),
        (None, None)
    );
}

#[test]
fn compressed_layer2_outer_flips_drive_atlas_uvs_and_custom_quadrants() {
    let normal = map16_atlas_uv(0x21, false, false);
    let flipped = map16_atlas_uv(0x21, true, true);
    assert_eq!(normal.left(), 1.0 / 32.0);
    assert_eq!(normal.right(), 2.0 / 32.0);
    assert_eq!(normal.top(), 1.0 / 16.0);
    assert_eq!(normal.bottom(), 2.0 / 16.0);
    assert_eq!(flipped.left(), normal.right());
    assert_eq!(flipped.right(), normal.left());
    assert_eq!(flipped.top(), normal.bottom());
    assert_eq!(flipped.bottom(), normal.top());

    let definition = lm_level::Map16Tile {
        top_left: lm_level::Subtile(0x0001),
        top_right: lm_level::Subtile(0x4002),
        bottom_left: lm_level::Subtile(0x8003),
        bottom_right: lm_level::Subtile(0xc004),
        acts_like: 0,
    };
    assert_eq!(
        map16_visual_subtiles(definition, false, false).map(|subtile| subtile.0),
        [0x0001, 0x4002, 0x8003, 0xc004]
    );
    assert_eq!(
        map16_visual_subtiles(definition, true, false).map(|subtile| subtile.0),
        [0x0002, 0x4001, 0x8004, 0xc003]
    );
    assert_eq!(
        map16_visual_subtiles(definition, false, true).map(|subtile| subtile.0),
        [0x0003, 0x4004, 0x8001, 0xc002]
    );
    assert_eq!(
        map16_visual_subtiles(definition, true, true).map(|subtile| subtile.0),
        [0x0004, 0x4003, 0x8002, 0xc001]
    );
}

#[test]
fn native_layer2_canvas_wraps_the_snes_tilemap_plane() {
    for (x, y) in [(32, 0), (63, 31), (0, 32), (95, 79)] {
        assert_eq!(
            presented_layer2_tilemap_index(x, y, false),
            lm_level::native_layer2_tilemap_index(x % 32, y % 32)
        );
    }
    assert_eq!(
        presented_layer2_tilemap_index(27, 0, true),
        lm_level::native_layer2_tilemap_index(27, 0)
    );
    assert_eq!(
        presented_layer2_tilemap_index(53, 15, true),
        lm_level::native_layer2_tilemap_index(21, 15)
    );
}

#[test]
fn background_canvas_height_does_not_expand_the_native_object_cache() {
    assert_eq!(native_object_cache_minor_tiles(16, false), 16);
    assert_eq!(native_object_cache_minor_tiles(27, false), 27);
    assert_eq!(native_object_cache_minor_tiles(32, false), 27);
    assert_eq!(native_object_cache_minor_tiles(27, true), 27);
    assert_eq!(native_object_cache_minor_tiles(32, true), 32);
}

#[test]
fn retained_lunar_magic_level_105_supplies_complete_compressed_layer2_plane() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("oracle-work/lm363/pristine-us/level-save-105/after.smc");
    let Ok(bytes) = std::fs::read(path) else {
        return;
    };
    let project =
        lm_project::Project::new(lm_rom::RomImage::from_bytes(bytes).expect("fixture ROM"));
    let layer2 = project
        .load_level_layer2(0x105, 0, lm_profile::smw_us_v1_vanilla_layer2_layout())
        .expect("Lunar Magic Layer 2 fixture");
    let lm_level::NativeLayer2Data::Tilemap(bytes) = layer2 else {
        panic!("level 105 fixture must contain a compressed Layer 2 tilemap");
    };
    assert_eq!(bytes.len(), 0x800);
    assert_eq!(bytes.chunks_exact(2).count(), 0x400);
}

#[test]
fn ordinary_ssc_palette_base_matches_zero_versus_nonzero_graphics_base() {
    let foreground = lm_graphics::Bgr555::from_rgb8(lm_graphics::Rgb8 {
        red: 255,
        green: 0,
        blue: 0,
    });
    let sprite = lm_graphics::Bgr555::from_rgb8(lm_graphics::Rgb8 {
        red: 0,
        green: 0,
        blue: 255,
    });
    let mut colors = vec![lm_graphics::Bgr555::default(); 16 * 16];
    colors[1] = foreground;
    colors[8 * 16 + 1] = sprite;
    let palette = lm_graphics::Palette { colors };
    assert_eq!(
        ordinary_ssc_palette_color(&palette, 0, 0, 1),
        Some(foreground.to_rgb8())
    );
    assert_eq!(
        ordinary_ssc_palette_color(&palette, 0x400, 0, 1),
        Some(sprite.to_rgb8())
    );
    assert_eq!(
        ordinary_ssc_palette_color(&palette, 0x30, 0, 1),
        Some(sprite.to_rgb8()),
        "the native renderer selects rows 8–15 for every nonzero graphics base"
    );
}

#[test]
fn pristine_sprite_growth_relocates_in_the_shared_bank_and_reopens() {
    let _root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let bytes = crate::test_support::pristine_smw_us_rom_bytes();
    let mut app = AppState::default();
    app.load_rom(bytes).unwrap();
    app.dispatch(Command::SelectLevel(0x105)).unwrap();
    let snapshot = app.controller_snapshot().unwrap();
    let layout = lm_profile::smw_us_v1_vanilla_level_layout();
    let mut controller =
        LevelController::decode(&snapshot, layout, &SpriteLengthTable::standard()).unwrap();
    let original_pointer = layout
        .sprites
        .read_snes_pointer(
            &RomImage::from_bytes(snapshot.rom_bytes.clone()).unwrap(),
            0x105,
        )
        .unwrap();
    let token = controller.level().sprites.tokens[0].clone();
    controller
        .apply_edits(&[NativeLevelEdit::InsertSprite { index: 1, token }])
        .unwrap();

    let command = prepare_commit(&controller, &snapshot).unwrap();
    app.dispatch(command).unwrap();

    let project = app.project().unwrap();
    assert_eq!(project.rom.logical_len(), 0x80_000);
    let relocated_pointer = layout
        .sprites
        .read_snes_pointer(&project.rom, 0x105)
        .unwrap();
    assert_ne!(relocated_pointer, original_pointer);
    assert_eq!(relocated_pointer.encode()[2], original_pointer.encode()[2]);
    let reopened = project
        .load_level_slot(0x105, layout, &SpriteLengthTable::standard())
        .unwrap();
    assert_eq!(reopened.sprites, controller.level().sprites);
    let vertical = lm_profile::smw_us_v1_level_mode(reopened.layer1.header.level_mode()).vertical;
    let (placement, parts) = reopened
        .sprites
        .native_placements()
        .into_iter()
        .find_map(|placement| {
            let parts = lm_render::render_lunar_magic_standard_sprite_with_mode(
                placement.sprite_number,
                standard_sprite_preview_mode(
                    &placement,
                    vertical,
                    reopened.layer1.header.level_mode(),
                    reopened.layer1.header.sprite_tileset(),
                    reopened.sprites.header & 0x3f,
                    0,
                    0,
                ),
            )?;
            parts
                .iter()
                .any(|part| part.x != 0 || part.y != 0)
                .then_some((placement, parts))
        })
        .expect("pristine level 105 must retain a composite standard-sprite preview");
    let marker = egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(ROM_LEVEL_CANVAS_CELL, ROM_LEVEL_CANVAS_CELL),
    );
    let bounds = sprite_preview_bounds(
        marker,
        parts.iter().map(|part| (part.x, part.y)),
        ROM_LEVEL_CANVAS_CELL,
    );
    assert_ne!(bounds, marker);
    assert!(reopened.sprites.tokens.get(placement.token_index).is_some());
    assert!(
        lm_rats::parse_at(
            project.rom.logical_bytes(),
            relocated_pointer.to_pc(Mapper::LoRom).unwrap() - lm_rats::HEADER_LEN
        )
        .is_ok()
    );
}

#[test]
fn auto_deselect_clears_every_canvas_domain_only_for_editor_selector_choices() {
    let mut editor = VanillaLevelEditor {
        selected_object_group: vec![1, 3],
        selected_layer2_object_group: vec![2],
        selected_sprite_group: vec![4, 5],
        canvas_entity_selection: Some(CanvasEntitySelection::Sprite),
        ..Default::default()
    };

    editor.prepare_editor_selector_choice();
    assert_eq!(editor.selected_object_group, vec![1, 3]);
    assert_eq!(editor.selected_layer2_object_group, vec![2]);
    assert_eq!(editor.selected_sprite_group, vec![4, 5]);
    assert_eq!(
        editor.canvas_entity_selection,
        Some(CanvasEntitySelection::Sprite)
    );

    editor.set_auto_deselect_on_editor_select(true);
    editor.select_extended_object_from_catalog(0x25, false);
    assert!(editor.selected_object_group.is_empty());
    assert!(editor.selected_layer2_object_group.is_empty());
    assert!(editor.selected_sprite_group.is_empty());
    assert_eq!(editor.canvas_entity_selection, None);
    assert_eq!(editor.placement_mode, Some(CanvasPlacementMode::Object));
    assert_eq!(editor.object_form.parameter, 0x25);
}

#[test]
fn add_editor_object_size_uses_the_rendered_tile_bounds() {
    assert_eq!(object_catalog_dimensions(&[]), None);
    assert_eq!(
        object_catalog_dimensions(&[(4, 7, 0x100), (6, 8, 0x101), (5, 9, 0x102)]),
        Some((3, 3))
    );
}

#[test]
fn background_hover_highlight_requires_the_option_and_an_editable_canvas() {
    let canvas = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(320.0, 320.0));
    let pointer = Some(egui::pos2(35.0, 65.0));
    assert_eq!(
        layer2_hovered_canvas_cell(pointer, canvas, 10.0, true, true),
        Some((2, 4))
    );
    assert_eq!(
        layer2_hovered_canvas_cell(pointer, canvas, 10.0, false, true),
        None
    );
    assert_eq!(
        layer2_hovered_canvas_cell(pointer, canvas, 10.0, true, false),
        None
    );
    assert_eq!(
        layer2_hovered_canvas_cell(Some(egui::pos2(400.0, 400.0)), canvas, 10.0, true, true),
        None
    );
}

#[test]
fn gfx_display_override_invalidates_only_when_session_values_change() {
    let mut editor = VanillaLevelEditor {
        map16_key: Some((
            1,
            0x105,
            0,
            0,
            0,
            false,
            false,
            false,
            false,
            Default::default(),
            (0, 0, Default::default()),
        )),
        ..Default::default()
    };
    editor.set_gfx_display_override(Default::default());
    assert!(editor.map16_key.is_some());
    let mut changed = crate::vanilla_map16_preview::GfxDisplayOverride::default();
    changed.layer_1_2[7] = 0x123;
    editor.set_gfx_display_override(changed);
    assert!(editor.map16_key.is_none());
    assert_eq!(editor.gfx_display_override, changed);
}
