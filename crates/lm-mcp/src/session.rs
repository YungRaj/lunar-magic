//! Transactional SMW editing session backing `lm-mcp` tools.
//!
//! Every mutation executes through `lm-app` and `lm-project` revision-checked commands rather than
//! mutating ROM bytes directly.

use crate::json::JsonValue;
use lm_app::{AppState, Command, LevelController, NativeLevelEdit, RomExpansionCommand};
use lm_level::{
    NativeSpriteRecordFields, ObjectCoordinateNibbles, ObjectEdit, ObjectRecord, SpriteLengthTable,
    SpriteRecord, SpriteToken,
};
use lm_overworld::OverworldLevelName;
use lm_profile::{
    SmwUsV1Map16RuntimeGeneration, SmwUsV1VramPatchKind, SmwUsV1VramPatchState,
    detect_smw_us_v1_vram_patch_for_mapper, probe_smw_us_v1_map16_runtime_generation,
    smw_us_v1_builtin_map16_runtime_installation_plan, smw_us_v1_overworld_level_name_locator,
    smw_us_v1_overworld_level_name_runtime, smw_us_v1_vanilla_level_layout,
    smw_us_v1_vram_patch_installation_plan,
};
use lm_project::{LevelSaveOptions, Project, RatsOwnershipManifest, RomMutation};
use lm_rats::AllocationPolicy;
use lm_rom::{Mapper, RomImage, detect_identity};
use std::path::{Path, PathBuf};

const MAX_ROM_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Default)]
pub struct McpSession {
    app: AppState,
    opened_path: Option<PathBuf>,
}

impl McpSession {
    pub fn open_rom(&mut self, path: &Path) -> Result<JsonValue, String> {
        let meta = std::fs::metadata(path)
            .map_err(|e| format!("cannot stat '{}': {e}", path.display()))?;
        if meta.len() > MAX_ROM_BYTES {
            return Err(format!(
                "ROM file exceeds maximum bound ({MAX_ROM_BYTES} bytes)"
            ));
        }
        let bytes =
            std::fs::read(path).map_err(|e| format!("cannot read '{}': {e}", path.display()))?;
        self.app
            .load_rom(bytes)
            .map_err(|e| format!("failed to open ROM '{}': {e}", path.display()))?;
        self.opened_path = Some(path.to_path_buf());
        self.rom_info()
    }

    pub fn rom_info(&self) -> Result<JsonValue, String> {
        let snapshot = self
            .app
            .controller_snapshot()
            .map_err(|e| format!("no ROM open: {e}"))?;
        let rom = RomImage::from_bytes(snapshot.rom_bytes).map_err(|e| e.to_string())?;
        let rats = lm_rats::scan(rom.logical_bytes());
        let map16_gen = probe_smw_us_v1_map16_runtime_generation(rom.logical_bytes())
            .map(|g| format!("{g:?}"))
            .unwrap_or_else(|_| "Unrecognized".into());
        let vram_state = detect_smw_us_v1_vram_patch_for_mapper(&rom, snapshot.identity.mapper)
            .map(|state| match state {
                SmwUsV1VramPatchState::Absent => "Absent".into(),
                SmwUsV1VramPatchState::Installed {
                    version,
                    generation,
                    requires_replacement,
                    ..
                } => {
                    let kind = SmwUsV1VramPatchKind::from_version_byte(version)
                        .map_or("Unknown", SmwUsV1VramPatchKind::label);
                    format!(
                        "Installed ({kind}, version={version}, gen=0x{generation:04X}, needs_upgrade={requires_replacement})"
                    )
                }
                SmwUsV1VramPatchState::Unknown { version, .. } => {
                    format!("Unknown (version={version})")
                }
            })
            .unwrap_or_else(|e| format!("Error ({e})"));
        let caps = self.app.capabilities();

        Ok(JsonValue::obj([
            (
                "path",
                self.opened_path
                    .as_ref()
                    .map_or(JsonValue::Null, |p| JsonValue::str(p.display().to_string())),
            ),
            (
                "game",
                JsonValue::str(format!("{:?}", snapshot.identity.game)),
            ),
            (
                "region",
                JsonValue::str(format!("{:?}", snapshot.identity.region)),
            ),
            (
                "mapper",
                JsonValue::str(format!("{:?}", snapshot.identity.mapper)),
            ),
            ("revision", JsonValue::Int(snapshot.revision as i64)),
            ("logical_bytes", JsonValue::Int(rom.logical_len() as i64)),
            (
                "has_copier_header",
                JsonValue::Bool(rom.copier_header() == lm_rom::CopierHeader::Present),
            ),
            (
                "checksum_valid",
                JsonValue::Bool(snapshot.identity.checksum_matches()),
            ),
            ("rats_blocks", JsonValue::Int(rats.len() as i64)),
            ("map16_runtime", JsonValue::str(map16_gen)),
            ("vram_patch", JsonValue::str(vram_state)),
            ("can_undo", JsonValue::Bool(caps.history.undo)),
            ("can_redo", JsonValue::Bool(caps.history.redo)),
        ]))
    }

    pub fn inspect_level(&mut self, level: u16) -> Result<JsonValue, String> {
        validate_level_number(level)?;
        self.app
            .dispatch(Command::SelectLevel(level))
            .map_err(|e| e.to_string())?;
        let snap = self.app.controller_snapshot().map_err(|e| e.to_string())?;
        let ctrl = LevelController::decode(
            &snap,
            smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .map_err(|e| format!("failed to decode level ${level:03X}: {e}"))?;
        let lvl = ctrl.level();
        let objects: Vec<JsonValue> = lvl
            .layer1
            .objects
            .records
            .iter()
            .enumerate()
            .map(|(idx, rec)| {
                let hex_bytes = rec
                    .encoded()
                    .iter()
                    .map(|b| format!("{b:02X}"))
                    .collect::<Vec<_>>()
                    .join(" ");
                JsonValue::obj([
                    ("index", JsonValue::Int(idx as i64)),
                    ("bytes", JsonValue::str(hex_bytes)),
                    ("len", JsonValue::Int(rec.encoded().len() as i64)),
                ])
            })
            .collect();
        let sprites: Vec<JsonValue> = lvl
            .sprites
            .tokens
            .iter()
            .enumerate()
            .map(|(idx, tok)| match tok {
                SpriteToken::Record(rec) => match rec.native_fields() {
                    Ok(fields) => JsonValue::obj([
                        ("index", JsonValue::Int(idx as i64)),
                        ("kind", JsonValue::str("sprite")),
                        (
                            "sprite_id",
                            JsonValue::str(format!("{:02X}", fields.sprite_number)),
                        ),
                        ("screen", JsonValue::Int(i64::from(fields.screen))),
                        ("x", JsonValue::Int(i64::from(fields.x))),
                        ("y", JsonValue::Int(i64::from(fields.y_low))),
                        ("extra_bits", JsonValue::Int(i64::from(fields.extra_bits))),
                    ]),
                    Err(_) => JsonValue::obj([
                        ("index", JsonValue::Int(idx as i64)),
                        ("kind", JsonValue::str("raw_sprite")),
                        ("bytes", JsonValue::str(format!("{:02X?}", rec.encoded))),
                    ]),
                },
                SpriteToken::Screen(y_high) => JsonValue::obj([
                    ("index", JsonValue::Int(idx as i64)),
                    ("kind", JsonValue::str("y_high")),
                    ("value", JsonValue::Int(i64::from(*y_high))),
                ]),
                SpriteToken::Control(byte) => JsonValue::obj([
                    ("index", JsonValue::Int(idx as i64)),
                    ("kind", JsonValue::str("control")),
                    ("byte", JsonValue::Int(i64::from(*byte))),
                ]),
            })
            .collect();

        Ok(JsonValue::obj([
            ("level", JsonValue::str(format!("{level:03X}"))),
            ("revision", JsonValue::Int(snap.revision as i64)),
            (
                "primary_header_hex",
                JsonValue::str(
                    lvl.layer1
                        .header
                        .encoded()
                        .iter()
                        .map(|b| format!("{b:02X}"))
                        .collect::<Vec<_>>()
                        .join(" "),
                ),
            ),
            ("object_count", JsonValue::Int(objects.len() as i64)),
            ("sprite_count", JsonValue::Int(sprites.len() as i64)),
            ("objects", JsonValue::arr(objects)),
            ("sprites", JsonValue::arr(sprites)),
        ]))
    }

    pub fn add_level_object(
        &mut self,
        level: u16,
        screen: u8,
        x: u8,
        y: u8,
        object_id: u8,
        size: u8,
    ) -> Result<JsonValue, String> {
        validate_level_number(level)?;
        if x > 0x0f || y > 0x1f || object_id == 0 || object_id > 0x3f {
            return Err(
                "invalid object parameters: x in 0..=15, y in 0..=31, standard object_id in 1..=63"
                    .into(),
            );
        }
        self.ensure_expanded_for_writes()?;
        self.app
            .dispatch(Command::SelectLevel(level))
            .map_err(|e| e.to_string())?;
        let snap = self.app.controller_snapshot().map_err(|e| e.to_string())?;
        let mut ctrl = LevelController::decode(
            &snap,
            smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .map_err(|e| e.to_string())?;
        let byte0 = ((object_id >> 4) & 0x03) << 5 | (y & 0x0f);
        let byte1 = ((object_id & 0x0f) << 4) | (x & 0x0f);
        let record = ObjectRecord::new(vec![byte0, byte1, size]).map_err(|e| e.to_string())?;
        ctrl.apply_edits(&[NativeLevelEdit::Objects(vec![
            ObjectEdit::InsertOrdinaryAtPosition {
                record,
                screen: u16::from(screen),
                coordinates: ObjectCoordinateNibbles {
                    first: y & 0x0f,
                    second: x & 0x0f,
                },
                perpendicular_high: y >= 0x10,
            },
        ])])
        .map_err(|e| e.to_string())?;

        let commit =
            self.commit_level(&mut ctrl, &format!("MCP add object to level ${level:03X}"))?;
        self.app.dispatch(commit).map_err(|e| e.to_string())?;
        Ok(JsonValue::obj([
            ("level", JsonValue::str(format!("{level:03X}"))),
            (
                "revision",
                JsonValue::Int(self.app.project_revision() as i64),
            ),
            (
                "object_count",
                JsonValue::Int(ctrl.level().layer1.objects.records.len() as i64),
            ),
        ]))
    }

    pub fn add_level_sprite(
        &mut self,
        level: u16,
        screen: u8,
        x: u8,
        y: u8,
        sprite_id: u8,
        extra_bits: u8,
    ) -> Result<JsonValue, String> {
        validate_level_number(level)?;
        if x > 0x0f || y > 0x1f || extra_bits > 0x03 {
            return Err(
                "invalid sprite parameters: x in 0..=15, y in 0..=31, extra_bits in 0..=3".into(),
            );
        }
        self.ensure_expanded_for_writes()?;
        self.app
            .dispatch(Command::SelectLevel(level))
            .map_err(|e| e.to_string())?;
        let snap = self.app.controller_snapshot().map_err(|e| e.to_string())?;
        let mut ctrl = LevelController::decode(
            &snap,
            smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .map_err(|e| e.to_string())?;
        let lengths = SpriteLengthTable::standard();
        let mut record = SpriteRecord {
            encoded: vec![0, 0, sprite_id],
        };
        record
            .set_native_fields(
                NativeSpriteRecordFields {
                    sprite_number: sprite_id,
                    screen,
                    x,
                    y_low: y,
                    extra_bits,
                },
                &lengths,
            )
            .map_err(|e| e.to_string())?;
        let insert_idx = ctrl.level().sprites.tokens.len();
        ctrl.apply_edits(&[NativeLevelEdit::InsertSprite {
            index: insert_idx,
            token: SpriteToken::Record(record),
        }])
        .map_err(|e| e.to_string())?;

        let commit =
            self.commit_level(&mut ctrl, &format!("MCP add sprite to level ${level:03X}"))?;
        self.app.dispatch(commit).map_err(|e| e.to_string())?;
        Ok(JsonValue::obj([
            ("level", JsonValue::str(format!("{level:03X}"))),
            (
                "revision",
                JsonValue::Int(self.app.project_revision() as i64),
            ),
            (
                "sprite_count",
                JsonValue::Int(ctrl.level().sprites.tokens.len() as i64),
            ),
        ]))
    }

    pub fn delete_level_object(&mut self, level: u16, index: usize) -> Result<JsonValue, String> {
        validate_level_number(level)?;
        self.ensure_expanded_for_writes()?;
        self.app
            .dispatch(Command::SelectLevel(level))
            .map_err(|e| e.to_string())?;
        let snap = self.app.controller_snapshot().map_err(|e| e.to_string())?;
        let mut ctrl = LevelController::decode(
            &snap,
            smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .map_err(|e| e.to_string())?;
        ctrl.apply_edits(&[NativeLevelEdit::Objects(vec![ObjectEdit::Remove { index }])])
            .map_err(|e| e.to_string())?;
        let commit = self.commit_level(
            &mut ctrl,
            &format!("MCP delete object #{index} in level ${level:03X}"),
        )?;
        self.app.dispatch(commit).map_err(|e| e.to_string())?;
        Ok(JsonValue::obj([
            ("level", JsonValue::str(format!("{level:03X}"))),
            (
                "revision",
                JsonValue::Int(self.app.project_revision() as i64),
            ),
            (
                "object_count",
                JsonValue::Int(ctrl.level().layer1.objects.records.len() as i64),
            ),
        ]))
    }

    pub fn delete_level_sprite(&mut self, level: u16, index: usize) -> Result<JsonValue, String> {
        validate_level_number(level)?;
        self.ensure_expanded_for_writes()?;
        self.app
            .dispatch(Command::SelectLevel(level))
            .map_err(|e| e.to_string())?;
        let snap = self.app.controller_snapshot().map_err(|e| e.to_string())?;
        let mut ctrl = LevelController::decode(
            &snap,
            smw_us_v1_vanilla_level_layout(),
            &SpriteLengthTable::standard(),
        )
        .map_err(|e| e.to_string())?;
        ctrl.apply_edits(&[NativeLevelEdit::RemoveSprite { index }])
            .map_err(|e| e.to_string())?;
        let commit = self.commit_level(
            &mut ctrl,
            &format!("MCP delete sprite #{index} in level ${level:03X}"),
        )?;
        self.app.dispatch(commit).map_err(|e| e.to_string())?;
        Ok(JsonValue::obj([
            ("level", JsonValue::str(format!("{level:03X}"))),
            (
                "revision",
                JsonValue::Int(self.app.project_revision() as i64),
            ),
            (
                "sprite_count",
                JsonValue::Int(ctrl.level().sprites.tokens.len() as i64),
            ),
        ]))
    }

    pub fn inspect_overworld_level_names(&self) -> Result<JsonValue, String> {
        let project = self
            .app
            .project()
            .ok_or_else(|| "no ROM open".to_string())?;
        let loaded = project
            .load_overworld_level_names_detected(
                smw_us_v1_overworld_level_name_locator(),
                smw_us_v1_overworld_level_name_runtime(),
            )
            .map_err(|e| format!("failed to load overworld level names: {e}"))?;
        let entries: Vec<JsonValue> = loaded
            .table
            .names
            .iter()
            .enumerate()
            .map(|(slot, name)| {
                let level_num = if slot < 0x25 { slot } else { slot + 0xdc };
                JsonValue::obj([
                    ("slot", JsonValue::Int(slot as i64)),
                    ("level", JsonValue::str(format!("{level_num:03X}"))),
                    ("text", JsonValue::str(decode_smw_level_name(&name.tiles))),
                ])
            })
            .collect();
        Ok(JsonValue::obj([
            ("count", JsonValue::Int(entries.len() as i64)),
            ("names", JsonValue::arr(entries)),
        ]))
    }

    pub fn set_overworld_level_name(
        &mut self,
        level: u16,
        name: &str,
    ) -> Result<JsonValue, String> {
        let slot = level_to_overworld_name_slot(level)
            .ok_or_else(|| format!("level ${level:03X} has no overworld level-name slot"))?;
        let project = self
            .app
            .project()
            .ok_or_else(|| "no ROM open".to_string())?;
        let mut table = project
            .load_overworld_level_names_detected(
                smw_us_v1_overworld_level_name_locator(),
                smw_us_v1_overworld_level_name_runtime(),
            )
            .map_err(|e| e.to_string())?
            .table;
        if slot >= table.names.len() {
            return Err(format!("slot {slot} out of bounds"));
        }
        table.names[slot].tiles = encode_smw_level_name(name);
        let rev = self.app.project_revision();
        self.app
            .dispatch(Command::ReplaceNativeOverworldLevelNames {
                rev,
                table: Box::new(table),
            })
            .map_err(|e| e.to_string())?;
        Ok(JsonValue::obj([
            ("level", JsonValue::str(format!("{level:03X}"))),
            ("slot", JsonValue::Int(slot as i64)),
            ("name", JsonValue::str(name)),
            (
                "revision",
                JsonValue::Int(self.app.project_revision() as i64),
            ),
        ]))
    }

    pub fn install_vram_patch(&mut self, kind_str: &str) -> Result<JsonValue, String> {
        let kind = match kind_str.to_ascii_lowercase().as_str() {
            "normal" => SmwUsV1VramPatchKind::Normal,
            "hd16x9" | "16:9" | "16x9" => SmwUsV1VramPatchKind::Hd16x9,
            "hd21x9" | "21:9" | "21x9" => SmwUsV1VramPatchKind::Hd21x9,
            _ => {
                return Err(format!(
                    "unsupported VRAM patch kind '{kind_str}' (expected 'normal', 'hd16x9', or 'hd21x9')"
                ));
            }
        };
        let snapshot = self
            .app
            .controller_snapshot()
            .map_err(|e| format!("no ROM open: {e}"))?;
        let mapper = snapshot.identity.mapper;
        let image = RomImage::from_bytes(snapshot.rom_bytes).map_err(|e| e.to_string())?;
        let original = image.logical_bytes().to_vec();
        let mut staged = Project::new(image);

        if mapper == Mapper::LoRom
            && probe_smw_us_v1_map16_runtime_generation(staged.rom.logical_bytes())
                .map_err(|e| e.to_string())?
                == SmwUsV1Map16RuntimeGeneration::Absent
        {
            let map16_plan =
                smw_us_v1_builtin_map16_runtime_installation_plan(staged.rom.logical_bytes())
                    .map_err(|e| e.to_string())?;
            staged
                .install_relocatable_patch(&map16_plan)
                .map_err(|e| e.to_string())?;
        }

        match detect_smw_us_v1_vram_patch_for_mapper(&staged.rom, mapper)
            .map_err(|e| e.to_string())?
        {
            SmwUsV1VramPatchState::Absent => {
                let plan =
                    smw_us_v1_vram_patch_installation_plan(kind, mapper, staged.rom.logical_len())
                        .map_err(|e| e.to_string())?;
                staged
                    .install_relocatable_patch(&plan)
                    .map_err(|e| e.to_string())?;
            }
            SmwUsV1VramPatchState::Installed {
                version,
                requires_replacement: false,
                ..
            } if version == kind.version_byte() => {}
            SmwUsV1VramPatchState::Installed { owner, .. } => {
                let mut plan =
                    smw_us_v1_vram_patch_installation_plan(kind, mapper, staged.rom.logical_len())
                        .map_err(|e| e.to_string())?;
                for write in &mut plan.writes {
                    write.expected = staged
                        .rom
                        .read(write.offset, write.replacement.len())
                        .map_err(|e| e.to_string())?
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
                    .map_err(|e| e.to_string())?;
            }
            SmwUsV1VramPatchState::Unknown { .. } => {
                return Err("installed VRAM patch is unrecognized; refusing to overwrite".into());
            }
        }

        let mutation = RomMutation::between(mapper, &original, staged.rom.logical_bytes())
            .map_err(|e| e.to_string())?;
        self.app
            .dispatch(Command::CommitRomMutation {
                expected_revision: snapshot.revision,
                description: format!("MCP install {}", kind.label()),
                mutation,
            })
            .map_err(|e| e.to_string())?;
        Ok(JsonValue::obj([
            ("vram_patch", JsonValue::str(kind.label())),
            ("version", JsonValue::Int(i64::from(kind.version_byte()))),
            (
                "revision",
                JsonValue::Int(self.app.project_revision() as i64),
            ),
        ]))
    }

    pub fn undo(&mut self) -> Result<JsonValue, String> {
        self.app
            .dispatch(Command::Undo)
            .map_err(|e| e.to_string())?;
        Ok(JsonValue::obj([(
            "revision",
            JsonValue::Int(self.app.project_revision() as i64),
        )]))
    }

    pub fn redo(&mut self) -> Result<JsonValue, String> {
        self.app
            .dispatch(Command::Redo)
            .map_err(|e| e.to_string())?;
        Ok(JsonValue::obj([(
            "revision",
            JsonValue::Int(self.app.project_revision() as i64),
        )]))
    }

    pub fn save_rom(&self, output_path: &Path, allow_overwrite: bool) -> Result<JsonValue, String> {
        let snapshot = self
            .app
            .controller_snapshot()
            .map_err(|e| format!("no ROM open: {e}"))?;
        if !allow_overwrite
            && self
                .opened_path
                .as_ref()
                .is_some_and(|opened| opened == output_path)
        {
            return Err(
                "refusing to overwrite opened source ROM without allow_overwrite=true; specify a new output_path"
                    .into(),
            );
        }
        if let Some(parent) = output_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create parent directory: {e}"))?;
        }
        std::fs::write(output_path, &snapshot.rom_bytes)
            .map_err(|e| format!("cannot write '{}': {e}", output_path.display()))?;
        Ok(JsonValue::obj([
            (
                "output_path",
                JsonValue::str(output_path.display().to_string()),
            ),
            (
                "bytes_written",
                JsonValue::Int(snapshot.rom_bytes.len() as i64),
            ),
            ("revision", JsonValue::Int(snapshot.revision as i64)),
        ]))
    }

    pub fn verify_rom(&self) -> Result<JsonValue, String> {
        let snapshot = self
            .app
            .controller_snapshot()
            .map_err(|e| format!("no ROM open: {e}"))?;
        let rom = RomImage::from_bytes(snapshot.rom_bytes)
            .map_err(|e| format!("cold-reopen ROM decode failed: {e}"))?;
        let identity =
            detect_identity(&rom).map_err(|e| format!("cold-reopen identity check failed: {e}"))?;
        let rats = lm_rats::scan(rom.logical_bytes());
        let vram = detect_smw_us_v1_vram_patch_for_mapper(&rom, identity.mapper)
            .map(|s| format!("{s:?}"))
            .unwrap_or_else(|e| format!("Error({e})"));
        let map16 = probe_smw_us_v1_map16_runtime_generation(rom.logical_bytes())
            .map(|g| format!("{g:?}"))
            .unwrap_or_else(|e| format!("Error({e})"));
        Ok(JsonValue::obj([
            ("cold_reopen_ok", JsonValue::Bool(true)),
            (
                "checksum_valid",
                JsonValue::Bool(identity.checksum_matches()),
            ),
            ("logical_bytes", JsonValue::Int(rom.logical_len() as i64)),
            ("rats_blocks", JsonValue::Int(rats.len() as i64)),
            ("map16_runtime", JsonValue::str(map16)),
            ("vram_patch", JsonValue::str(vram)),
        ]))
    }

    fn ensure_expanded_for_writes(&mut self) -> Result<(), String> {
        let snap = self.app.controller_snapshot().map_err(|e| e.to_string())?;
        let rom = RomImage::from_bytes(snap.rom_bytes).map_err(|e| e.to_string())?;
        if rom.logical_len() < 0x10_0000 {
            self.app
                .dispatch(Command::ExpandRom(RomExpansionCommand {
                    expected_revision: snap.revision,
                    mapper: snap.identity.mapper,
                    target_logical_len: 0x10_0000,
                    fill: 0xff,
                    checksum_field: snap.identity.internal_header_offset + 0x1c,
                }))
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn commit_level(
        &self,
        ctrl: &mut LevelController,
        description: &str,
    ) -> Result<Command, String> {
        let snap = self.app.controller_snapshot().map_err(|e| e.to_string())?;
        let logical_len = RomImage::from_bytes(snap.rom_bytes)
            .map_err(|e| e.to_string())?
            .logical_len();
        let search_end = if snap.identity.mapper == Mapper::ExLoRom {
            logical_len.min(0x007f_0000)
        } else {
            logical_len
        };
        let layer1_alloc = AllocationPolicy::lorom(0x08_0000..search_end);
        let sprite_alloc = AllocationPolicy::lorom(0x03_8000..0x04_0000);
        let prepared = ctrl
            .prepare_commit_with_shared_bank_sprite_relocation(
                description,
                &LevelSaveOptions {
                    layer1_allocation: layer1_alloc,
                    sprite_allocation: sprite_alloc,
                    previous_layer1: None,
                    previous_sprites: None,
                    reuse_identical: true,
                    erase_fill: 0xff,
                },
            )
            .map_err(|e| e.to_string())?;
        Ok(prepared.into_command())
    }
}

pub fn parse_hex_level(value: &str) -> Result<u16, String> {
    let trimmed = value
        .trim()
        .trim_start_matches('$')
        .trim_start_matches("0x")
        .trim_start_matches("0X");
    let level = u16::from_str_radix(trimmed, 16)
        .map_err(|_| format!("invalid hexadecimal level number '{value}'"))?;
    validate_level_number(level)?;
    Ok(level)
}

fn validate_level_number(level: u16) -> Result<(), String> {
    if level > 0x1ff {
        return Err(format!("level ${level:03X} out of range ($000..=$1FF)"));
    }
    Ok(())
}

const fn level_to_overworld_name_slot(level: u16) -> Option<usize> {
    if level <= 0x24 {
        Some(level as usize)
    } else if level >= 0x101 && level <= 0x13b {
        Some((level - 0xdc) as usize)
    } else {
        None
    }
}

fn encode_smw_level_name(text: &str) -> [u8; OverworldLevelName::TILE_COUNT] {
    let mut tiles = [0x1f_u8; OverworldLevelName::TILE_COUNT];
    for (slot, ch) in text
        .to_ascii_uppercase()
        .chars()
        .take(OverworldLevelName::TILE_COUNT)
        .enumerate()
    {
        tiles[slot] = match ch {
            'A'..='Z' => (ch as u8) - b'A',
            '0'..='9' => 0x63 + ((ch as u8) - b'0'),
            '!' => 0x1a,
            '.' => 0x1b,
            '-' => 0x1c,
            ',' => 0x1d,
            '?' => 0x1e,
            _ => 0x1f,
        };
    }
    tiles
}

fn decode_smw_level_name(tiles: &[u8; OverworldLevelName::TILE_COUNT]) -> String {
    let mut out = String::with_capacity(tiles.len());
    for &t in tiles {
        let ch = match t {
            0x00..=0x19 => (b'A' + t) as char,
            0x1a => '!',
            0x1b => '.',
            0x1c => '-',
            0x1d => ',',
            0x1e => '?',
            0x1f => ' ',
            0x63..=0x6c => (b'0' + (t - 0x63)) as char,
            _ => ' ',
        };
        out.push(ch);
    }
    out.trim_end().to_owned()
}
