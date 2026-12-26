//! Authenticated SMW US revision-0 overworld submap music and runtime gameplay options.
//!
//! All offsets and write/guard semantics are recovered directly from Lunar Magic 3.63's
//! `LoadOverworldRuntimeFeatureOptions` (`$004BA8D0`), `CommitOverworldRuntimeFeatureOptions`
//! (`$004BB2C0`), `OverworldOptionsDialogProc` (`$0041D260`), `LookupOverworldSongLabel`
//! (`$00415E50`), and the SMW US revision-0 descriptor table (`$005E9DE8`).

use lm_project::{Project, RomWrite, TransactionError};
use lm_rats::{AllocationError, AllocationPolicy, FreeSpaceAllocator, parse_at};
use lm_rom::{Mapper, RomError, RomImage, compute_snes_checksum, pc_to_snes, snes_to_pc};
use std::fmt;

pub const OVERWORLD_SUBMAP_COUNT: usize = 7;

/// Descriptor `+0x3F4` (`$020F8A` headered -> `$020D8A` logical PC): 7 normal submap music tracks.
pub const SMW_US_V1_OVERWORLD_MUSIC_NORMAL_OFFSET: usize = 0x02_0d8a;
/// Descriptor `+0x3F8` (`$025DC8` headered -> `$025BC8` logical PC): 7 Special World music tracks.
pub const SMW_US_V1_OVERWORLD_MUSIC_SPECIAL_OFFSET: usize = 0x02_5bc8;

/// Descriptor `+0x490`: Start-Select exit from passed levels (`0x10` = enabled, `0x80` = disabled).
pub const SMW_US_V1_OW_OPT_START_SELECT_EXIT: usize = 0x00_2267;
/// Descriptor `+0x494`: L+R re-entering destroyed levels (`F0 4F` = enabled, `EA EA` = disabled).
pub const SMW_US_V1_OW_OPT_LR_DESTROYED_REENTRY: usize = 0x02_114e;
/// Descriptor `+0x8FC`: Life exchange (`0xF0` = enabled, `0x80` = disabled).
pub const SMW_US_V1_OW_OPT_LIFE_EXCHANGE: usize = 0x02_028d;
/// Descriptor `+0x900`: L/R life exchange (`0xF0` = enabled, `0x80` = disabled).
pub const SMW_US_V1_OW_OPT_LR_LIFE_EXCHANGE: usize = 0x02_036e;
/// Descriptor `+0xB8C`: 5 hardcoded Layer 1 default Mario paths (`A6 08` = enabled, `80 71` = disabled).
pub const SMW_US_V1_OW_OPT_DEFAULT_LAYER1_PATHS: usize = 0x02_1307;
/// Descriptor `+0x664`: Level 24 coin/time pipe/door exit adjustment (`0xD0` = enabled, `0x80` = disabled).
pub const SMW_US_V1_OW_OPT_LEVEL24_EXIT: usize = 0x02_dae6;
/// Descriptor `+0x4C8 + 0x16`: Auto Save Prompt flag byte (`0x01` = enabled, `0x00` = disabled).
pub const SMW_US_V1_OW_OPT_AUTO_SAVE_FLAG: usize = 0x01_ba26;
/// Descriptor `+0x838 + 0x08`: Auto Save Prompt branch opcode (`0xD0` = enabled, `0x80` = disabled).
pub const SMW_US_V1_OW_OPT_AUTO_SAVE_BRANCH: usize = 0x02_6622;
/// Descriptor `+0x594`: Main map Start-button scrolling (`0x10` = enabled, `0x00` = disabled).
pub const SMW_US_V1_OW_OPT_MAIN_MAP_SCROLL: usize = 0x02_0380;
/// Descriptor `+0xBA4`: CGADSUB sprite palette C-F translucency bit 4 (guarded by `-1 == 0xA9`).
pub const SMW_US_V1_OW_OPT_SPRITE_TRANSLUCENCY: usize = 0x00_20eb;
/// Descriptor `+0xBAC`: Save Luigi's map position separately (`80 3B` = enabled, `C2 30` = disabled).
pub const SMW_US_V1_OW_OPT_SAVE_LUIGI_POSITION: usize = 0x02_0f9f;
/// Descriptor `+0x960`: Forest of Illusion ghost event table offset byte (guarded by `-1 == 0xAD`, `+2 == 0x29`).
pub const SMW_US_V1_OW_OPT_FOREST_GHOST_OFFSET: usize = 0x02_7d86;
/// Descriptor `+0x964`: Forest of Illusion ghost enable branch (`0xD0` = enabled, `0x80` = disabled).
pub const SMW_US_V1_OW_OPT_FOREST_GHOST_BRANCH: usize = 0x02_7d8a;

/// Descriptor `+0x7E8..+0x804`: Disable Layer 2 event path fade effect + reveal speed patch sites.
pub const SMW_US_V1_OW_OPT_L2_FADE_PTR_SITE: usize = 0x02_66fa;
pub const SMW_US_V1_OW_OPT_L2_FADE_SUB_TARGET: usize = 0x02_6496;
pub const SMW_US_V1_OW_OPT_L2_FADE_MASK_BYTE: usize = 0x02_673e;
pub const SMW_US_V1_OW_OPT_L2_FADE_HOOK_SITE: usize = 0x02_675e;
pub const SMW_US_V1_OW_OPT_L2_FADE_SPEED_ROUTINE: usize = 0x02_6acc;
pub const SMW_US_V1_OW_OPT_L2_FADE_SPEED_BYTE: usize = 0x02_6ad1;
pub const SMW_US_V1_OW_OPT_L2_FADE_BRANCH_SITE: usize = 0x02_6aae;
pub const SMW_US_V1_OW_OPT_L2_FADE_ORIG_PTR_TARGET: usize = 0x02_6a62;
pub const SMW_US_V1_OW_OPT_L2_FADE_ORIG_BRANCH_TARGET: usize = 0x02_6e30;

/// Descriptor `+0x918` (`$027967` headered -> `$027767` logical PC): Lightning shared ROM palette hook.
pub const SMW_US_V1_OW_OPT_LIGHTNING_SHARED_PALETTE_HOOK: usize = 0x02_7767;
/// Descriptor `+0xA4` (`$0032A0` headered -> `$0030A0` logical PC) `+ 0x486`: shared lightning palette table.
pub const SMW_US_V1_OW_OPT_LIGHTNING_SHARED_PALETTE_SOURCE: usize = 0x00_3526;

/// Descriptor `+0x854 + 0x10`: Merge FG1-2 and SP3-4 VRAM branch (`0xD0` = enabled, `0xF0` = disabled).
pub const SMW_US_V1_OW_OPT_MERGE_VRAM_BRANCH: usize = 0x07_f9f0;
/// Descriptor `+0x91C`: Overworld animation runtime marker (`0x22` -> target at `runtime + 0x1A`).
pub const SMW_US_V1_OW_OPT_MERGE_VRAM_ANIM_HOOK: usize = 0x00_24e3;
/// Descriptor `+0x860`: Fallback Merge VRAM word offset when animation runtime is absent (`0x7750` / `0x0750`).
pub const SMW_US_V1_OW_OPT_MERGE_VRAM_WORD_FALLBACK: usize = 0x00_24eb;
/// Descriptor `+0x584`: Sprite 19 intro-save helper base (`+0x1C` = `"LM"`, `+0x0F` = `0xDA` enabled / `0x6B` disabled).
pub const SMW_US_V1_OW_OPT_SPRITE19_HELPER_BASE: usize = 0x01_bca0;

/// Valid Layer 2 event path reveal speeds from `OverworldOptionsDialogProc` (`$0041D260`).
pub const OVERWORLD_PATH_REVEAL_SPEEDS: [u8; 15] =
    [1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 13, 16, 32, 64, 255];

const LIGHTNING_SHARED_PALETTE_ORIG_HOOK: [u8; 4] = [0x8a, 0x18, 0x69, 0x04];
/// Exact `$20`-byte runtime template from `Lunar Magic.exe` `$005C3A88` (`InstallOverworldEventTilemapRuntimeHook`).
const LIGHTNING_SHARED_PALETTE_TEMPLATE: [u8; 32] = [
    0x8a, 0xbb, 0xa8, 0xc2, 0x21, 0xbf, 0x26, 0xb5, 0x00, 0x99, 0x84, 0x06, 0xe2, 0x20, 0x98, 0x69,
    0x04, 0x6b, 0x4c, 0x4d, 0x00, 0x01, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
];

/// Built-in SMW overworld song names recovered from `LookupOverworldSongLabel` (`$00415E50`).
pub const OVERWORLD_SONG_LABELS: [&str; 10] = [
    "No Music/Current",
    "Title Screen",
    "Overworld",
    "Yoshi's Island",
    "Vanilla Dome",
    "Star Road",
    "Forest of Illusion",
    "Bowser's Valley",
    "Bowser's Valley Revealed",
    "Special World",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OverworldSubmapMusicTable {
    pub normal: [u8; OVERWORLD_SUBMAP_COUNT],
    pub special_world: [u8; OVERWORLD_SUBMAP_COUNT],
}

impl Default for OverworldSubmapMusicTable {
    fn default() -> Self {
        Self {
            normal: [2, 3, 4, 6, 7, 9, 5],
            special_world: [2, 3, 4, 6, 7, 9, 5],
        }
    }
}

/// Semantic view of Lunar Magic 3.63's Overworld Options dialog (`$0041D260`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OverworldGameplayOptions {
    pub allow_start_select_exit: bool,
    pub allow_main_map_start_scroll: bool,
    pub allow_default_layer1_paths: bool,
    pub allow_life_exchange: bool,
    pub allow_lr_life_exchange: bool,
    pub allow_lr_destroyed_level_reentry: bool,
    pub allow_level_24_coin_time_exit: bool,
    pub auto_save_prompt_on_special_levels: bool,
    pub save_luigi_position_separately: bool,
    pub enable_sprite_palette_cf_translucency: bool,
    pub forest_ghost_events_enabled: bool,
    /// Up to 8 event IDs in one 8-aligned group (e.g., `0x00..=0x07`, `0x08..=0x0F`, ...).
    pub forest_ghost_events: Vec<u8>,
    /// Disable Layer 2 event path fade effect (`$004B9510` / `$004B9660`).
    pub disable_layer2_path_fade: bool,
    /// Path reveal speed byte used when `disable_layer2_path_fade` is enabled (default `6`).
    pub layer2_path_reveal_speed: u8,
    /// Lightning reads colors from shared ROM palette (`$004B97B0` / `$004B9890`).
    pub lightning_uses_shared_palette: bool,
    /// Merge FG1-2 and SP3-4 VRAM (`PatchMapperSpecificLevelHeaderHooks`, `$00461B60`).
    pub merge_fg12_sp34_vram: bool,
    /// Save after intro message from sprite 19 even when start moved (`$00470A20` / `$00470AD0`).
    pub save_after_sprite19_intro: bool,
}

impl Default for OverworldGameplayOptions {
    fn default() -> Self {
        Self {
            allow_start_select_exit: true,
            allow_main_map_start_scroll: true,
            allow_default_layer1_paths: true,
            allow_life_exchange: true,
            allow_lr_life_exchange: true,
            allow_lr_destroyed_level_reentry: true,
            allow_level_24_coin_time_exit: true,
            auto_save_prompt_on_special_levels: true,
            save_luigi_position_separately: false,
            enable_sprite_palette_cf_translucency: true,
            forest_ghost_events_enabled: false,
            forest_ghost_events: Vec::new(),
            disable_layer2_path_fade: false,
            layer2_path_reveal_speed: 6,
            lightning_uses_shared_palette: false,
            merge_fg12_sp34_vram: false,
            save_after_sprite19_intro: false,
        }
    }
}

#[derive(Debug)]
pub enum OverworldRuntimeOptionsError {
    Rom(RomError),
    Transaction(TransactionError),
    Allocation(AllocationError),
    TooManyGhostEvents(usize),
    UnalignedGhostEventGroup { min: u8, offending: u8 },
}

impl fmt::Display for OverworldRuntimeOptionsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rom(error) => write!(formatter, "ROM error: {error}"),
            Self::Transaction(error) => write!(formatter, "transaction error: {error}"),
            Self::Allocation(error) => write!(formatter, "RATS allocation error: {error}"),
            Self::TooManyGhostEvents(count) => {
                write!(
                    formatter,
                    "at most 8 Forest ghost events allowed (got {count})"
                )
            }
            Self::UnalignedGhostEventGroup { min, offending } => write!(
                formatter,
                "Forest ghost event {offending:02X} must be in the same aligned group of 8 as {min:02X} ({:02X}-{:02X})",
                min & !7,
                (min & !7) + 7
            ),
        }
    }
}

impl std::error::Error for OverworldRuntimeOptionsError {}

impl From<RomError> for OverworldRuntimeOptionsError {
    fn from(value: RomError) -> Self {
        Self::Rom(value)
    }
}

impl From<TransactionError> for OverworldRuntimeOptionsError {
    fn from(value: TransactionError) -> Self {
        Self::Transaction(value)
    }
}

impl From<AllocationError> for OverworldRuntimeOptionsError {
    fn from(value: AllocationError) -> Self {
        Self::Allocation(value)
    }
}

const fn remap_sa1_iram(mapper: Mapper, addr: u16) -> [u8; 2] {
    let remapped = if matches!(mapper, Mapper::Sa1) && addr <= 0x1fff {
        addr.wrapping_add(0x6000)
    } else {
        addr
    };
    remapped.to_le_bytes()
}

fn free_space_policy_for_mapper(mapper: Mapper, rom_len: usize) -> AllocationPolicy {
    let start = if matches!(mapper, Mapper::ExLoRom) {
        0x48_0000
    } else {
        0x08_0000
    };
    let end = rom_len.max(start);
    AllocationPolicy::lorom(start..end)
}

const fn mapper_rom_offset(mapper: Mapper, lorom_offset: usize) -> usize {
    if matches!(mapper, Mapper::ExLoRom) {
        0x40_0000 + lorom_offset
    } else {
        lorom_offset
    }
}

/// Validates and packs up to 8 Forest of Illusion ghost events into `(group_offset_byte, bitmask)`.
pub fn encode_forest_ghost_events(events: &[u8]) -> Result<(u8, u8), OverworldRuntimeOptionsError> {
    if events.len() > 8 {
        return Err(OverworldRuntimeOptionsError::TooManyGhostEvents(
            events.len(),
        ));
    }
    let Some(&min_event) = events.iter().min() else {
        // Group 0 (`$1EA2` -> offset byte `0xA2`, `0xA2 + 0x5E == 0x100`), empty bitmask `0x00`.
        return Ok((0xa2, 0x00));
    };
    let group_base = min_event & !7;
    let mut mask = 0u8;
    for &event in events {
        if event < group_base || event >= group_base.saturating_add(8) {
            return Err(OverworldRuntimeOptionsError::UnalignedGhostEventGroup {
                min: min_event,
                offending: event,
            });
        }
        mask |= 1u8 << (7 - (event & 7));
    }
    let offset_byte = (group_base / 8).wrapping_sub(0x5e);
    Ok((offset_byte, mask))
}

/// Decodes `(group_offset_byte, bitmask)` back into sorted event IDs.
#[must_use]
pub fn decode_forest_ghost_events(offset_byte: u8, mask: u8) -> Vec<u8> {
    let base = offset_byte.wrapping_add(0x5e).wrapping_mul(8);
    let mut events = Vec::new();
    for bit in 0..8u8 {
        if (mask >> (7 - bit)) & 1 != 0 {
            events.push(base.wrapping_add(bit));
        }
    }
    events
}

/// Loads both 7-submap overworld music tables (normal and Special World passed).
pub fn load_smw_us_v1_overworld_music_for_mapper(
    image: &RomImage,
    mapper: Mapper,
) -> Result<OverworldSubmapMusicTable, OverworldRuntimeOptionsError> {
    let normal_slice = image.read(
        mapper_rom_offset(mapper, SMW_US_V1_OVERWORLD_MUSIC_NORMAL_OFFSET),
        OVERWORLD_SUBMAP_COUNT,
    )?;
    let special_slice = image.read(
        mapper_rom_offset(mapper, SMW_US_V1_OVERWORLD_MUSIC_SPECIAL_OFFSET),
        OVERWORLD_SUBMAP_COUNT,
    )?;
    let mut normal = [0u8; OVERWORLD_SUBMAP_COUNT];
    let mut special_world = [0u8; OVERWORLD_SUBMAP_COUNT];
    normal.copy_from_slice(normal_slice);
    special_world.copy_from_slice(special_slice);
    Ok(OverworldSubmapMusicTable {
        normal,
        special_world,
    })
}

/// Saves both 7-submap overworld music tables and updates the SNES checksum atomically.
pub fn save_smw_us_v1_overworld_music_for_mapper(
    project: &mut Project,
    mapper: Mapper,
    music: &OverworldSubmapMusicTable,
    checksum_field: usize,
) -> Result<bool, OverworldRuntimeOptionsError> {
    let normal_off = mapper_rom_offset(mapper, SMW_US_V1_OVERWORLD_MUSIC_NORMAL_OFFSET);
    let special_off = mapper_rom_offset(mapper, SMW_US_V1_OVERWORLD_MUSIC_SPECIAL_OFFSET);
    let mut writes = vec![
        RomWrite {
            offset: normal_off,
            bytes: music.normal.to_vec(),
        },
        RomWrite {
            offset: special_off,
            bytes: music.special_world.to_vec(),
        },
    ];
    let mut staged = project.rom.clone();
    for write in &writes {
        staged.write(write.offset, &write.bytes)?;
    }
    let checksum = compute_snes_checksum(staged.logical_bytes(), checksum_field)?;
    writes.push(RomWrite {
        offset: checksum_field,
        bytes: checksum.encoded().to_vec(),
    });
    Ok(project.apply_writes("save overworld submap music", &writes)?)
}

/// Loads all Ghidra-authenticated overworld gameplay options from a SMW US revision-0 ROM.
pub fn load_smw_us_v1_overworld_gameplay_options_for_mapper(
    image: &RomImage,
    mapper: Mapper,
) -> Result<OverworldGameplayOptions, OverworldRuntimeOptionsError> {
    let read_u8 = |off: usize| -> Result<u8, OverworldRuntimeOptionsError> {
        Ok(image.read(mapper_rom_offset(mapper, off), 1)?[0])
    };
    let ghost_off_byte = read_u8(SMW_US_V1_OW_OPT_FOREST_GHOST_OFFSET)?;
    let ghost_mask = read_u8(SMW_US_V1_OW_OPT_FOREST_GHOST_OFFSET + 3)?;
    let disable_layer2_path_fade = read_u8(SMW_US_V1_OW_OPT_L2_FADE_HOOK_SITE)? == 0x9c;
    let layer2_path_reveal_speed = if disable_layer2_path_fade {
        read_u8(SMW_US_V1_OW_OPT_L2_FADE_SPEED_BYTE)?
    } else {
        6
    };
    let lightning_uses_shared_palette =
        read_u8(SMW_US_V1_OW_OPT_LIGHTNING_SHARED_PALETTE_HOOK)? == 0x22;
    let merge_fg12_sp34_vram = read_u8(SMW_US_V1_OW_OPT_MERGE_VRAM_BRANCH)? == 0xd0;
    let sp19_sig = image.read(
        mapper_rom_offset(mapper, SMW_US_V1_OW_OPT_SPRITE19_HELPER_BASE + 0x1c),
        4,
    )?;
    let save_after_sprite19_intro = if sp19_sig[0] == b'L' && sp19_sig[1] == b'M' {
        let ver = u16::from_le_bytes([sp19_sig[2], sp19_sig[3]]);
        let op = read_u8(SMW_US_V1_OW_OPT_SPRITE19_HELPER_BASE + 0x0f)?;
        if ver >= 0x0111 {
            op == 0xda
        } else {
            op == 0x22
        }
    } else {
        false
    };
    Ok(OverworldGameplayOptions {
        allow_start_select_exit: read_u8(SMW_US_V1_OW_OPT_START_SELECT_EXIT)? == 0x10,
        allow_main_map_start_scroll: read_u8(SMW_US_V1_OW_OPT_MAIN_MAP_SCROLL)? != 0,
        allow_default_layer1_paths: read_u8(SMW_US_V1_OW_OPT_DEFAULT_LAYER1_PATHS)? == 0xa6,
        allow_life_exchange: read_u8(SMW_US_V1_OW_OPT_LIFE_EXCHANGE)? == 0xf0,
        allow_lr_life_exchange: read_u8(SMW_US_V1_OW_OPT_LR_LIFE_EXCHANGE)? == 0xf0,
        allow_lr_destroyed_level_reentry: read_u8(SMW_US_V1_OW_OPT_LR_DESTROYED_REENTRY)? == 0xf0,
        allow_level_24_coin_time_exit: read_u8(SMW_US_V1_OW_OPT_LEVEL24_EXIT)? == 0xd0,
        auto_save_prompt_on_special_levels: read_u8(SMW_US_V1_OW_OPT_AUTO_SAVE_FLAG)? != 0,
        save_luigi_position_separately: read_u8(SMW_US_V1_OW_OPT_SAVE_LUIGI_POSITION)? == 0x80,
        enable_sprite_palette_cf_translucency: (read_u8(SMW_US_V1_OW_OPT_SPRITE_TRANSLUCENCY)?
            >> 4)
            & 1
            != 0,
        forest_ghost_events_enabled: read_u8(SMW_US_V1_OW_OPT_FOREST_GHOST_BRANCH)? == 0xd0,
        forest_ghost_events: decode_forest_ghost_events(ghost_off_byte, ghost_mask),
        disable_layer2_path_fade,
        layer2_path_reveal_speed,
        lightning_uses_shared_palette,
        merge_fg12_sp34_vram,
        save_after_sprite19_intro,
    })
}

/// Saves overworld gameplay options using Lunar Magic 3.63's exact guarded writes and checksum repair.
pub fn save_smw_us_v1_overworld_gameplay_options_for_mapper(
    project: &mut Project,
    mapper: Mapper,
    options: &OverworldGameplayOptions,
    checksum_field: usize,
) -> Result<bool, OverworldRuntimeOptionsError> {
    let (ghost_off_byte, ghost_mask) = encode_forest_ghost_events(&options.forest_ghost_events)?;
    let off = |lorom: usize| mapper_rom_offset(mapper, lorom);
    let read_u8 = |lorom: usize| -> Result<u8, OverworldRuntimeOptionsError> {
        Ok(project.rom.read(off(lorom), 1)?[0])
    };
    let mut writes = Vec::new();
    // 1. Start-Select exit
    writes.push(RomWrite {
        offset: off(SMW_US_V1_OW_OPT_START_SELECT_EXIT),
        bytes: vec![if options.allow_start_select_exit {
            0x10
        } else {
            0x80
        }],
    });
    // 2. L+R re-entering destroyed levels
    writes.push(RomWrite {
        offset: off(SMW_US_V1_OW_OPT_LR_DESTROYED_REENTRY),
        bytes: if options.allow_lr_destroyed_level_reentry {
            vec![0xf0, 0x4f]
        } else {
            vec![0xea, 0xea]
        },
    });
    // 3. Life exchange (guarded on 0xF0 / 0x80)
    let life_cur = read_u8(SMW_US_V1_OW_OPT_LIFE_EXCHANGE)?;
    if matches!(life_cur, 0xf0 | 0x80) {
        writes.push(RomWrite {
            offset: off(SMW_US_V1_OW_OPT_LIFE_EXCHANGE),
            bytes: vec![if options.allow_life_exchange {
                0xf0
            } else {
                0x80
            }],
        });
    }
    // 4. L/R life exchange (guarded on 0xF0 / 0x80)
    let lr_life_cur = read_u8(SMW_US_V1_OW_OPT_LR_LIFE_EXCHANGE)?;
    if matches!(lr_life_cur, 0xf0 | 0x80) {
        writes.push(RomWrite {
            offset: off(SMW_US_V1_OW_OPT_LR_LIFE_EXCHANGE),
            bytes: vec![if options.allow_lr_life_exchange {
                0xf0
            } else {
                0x80
            }],
        });
    }
    // 5. 5 hardcoded Layer 1 default Mario paths (guarded on 0xA6 / 0x80)
    let paths_cur = read_u8(SMW_US_V1_OW_OPT_DEFAULT_LAYER1_PATHS)?;
    if matches!(paths_cur, 0xa6 | 0x80) {
        writes.push(RomWrite {
            offset: off(SMW_US_V1_OW_OPT_DEFAULT_LAYER1_PATHS),
            bytes: if options.allow_default_layer1_paths {
                vec![0xa6, 0x08]
            } else {
                vec![0x80, 0x71]
            },
        });
    }
    // 6. Level 24 coin/time pipe/door exit adjustment (guarded on 0xD0 / 0x80)
    let l24_cur = read_u8(SMW_US_V1_OW_OPT_LEVEL24_EXIT)?;
    if matches!(l24_cur, 0xd0 | 0x80) {
        writes.push(RomWrite {
            offset: off(SMW_US_V1_OW_OPT_LEVEL24_EXIT),
            bytes: vec![if options.allow_level_24_coin_time_exit {
                0xd0
            } else {
                0x80
            }],
        });
    }
    // 7. Auto Save Prompt flag + guarded branch
    writes.push(RomWrite {
        offset: off(SMW_US_V1_OW_OPT_AUTO_SAVE_FLAG),
        bytes: vec![u8::from(options.auto_save_prompt_on_special_levels)],
    });
    let save_branch_cur = read_u8(SMW_US_V1_OW_OPT_AUTO_SAVE_BRANCH)?;
    if matches!(save_branch_cur, 0xd0 | 0x80) {
        writes.push(RomWrite {
            offset: off(SMW_US_V1_OW_OPT_AUTO_SAVE_BRANCH),
            bytes: vec![if options.auto_save_prompt_on_special_levels {
                0xd0
            } else {
                0x80
            }],
        });
    }
    // 8. Main map Start-button scrolling
    writes.push(RomWrite {
        offset: off(SMW_US_V1_OW_OPT_MAIN_MAP_SCROLL),
        bytes: vec![if options.allow_main_map_start_scroll {
            0x10
        } else {
            0x00
        }],
    });
    // 9. Sprite palette C-F translucency (guarded by opcode 0xA9 at -1)
    if read_u8(SMW_US_V1_OW_OPT_SPRITE_TRANSLUCENCY - 1)? == 0xa9 {
        let mut val = read_u8(SMW_US_V1_OW_OPT_SPRITE_TRANSLUCENCY)?;
        if options.enable_sprite_palette_cf_translucency {
            val |= 0x10;
        } else {
            val &= !0x10;
        }
        writes.push(RomWrite {
            offset: off(SMW_US_V1_OW_OPT_SPRITE_TRANSLUCENCY),
            bytes: vec![val],
        });
    }
    // 10. Save Luigi's map position separately (guarded on 0xC2 <-> 0x80)
    let luigi_cur = read_u8(SMW_US_V1_OW_OPT_SAVE_LUIGI_POSITION)?;
    if (options.save_luigi_position_separately && luigi_cur == 0xc2)
        || (!options.save_luigi_position_separately && luigi_cur == 0x80)
    {
        writes.push(RomWrite {
            offset: off(SMW_US_V1_OW_OPT_SAVE_LUIGI_POSITION),
            bytes: if options.save_luigi_position_separately {
                vec![0x80, 0x3b]
            } else {
                vec![0xc2, 0x30]
            },
        });
    }
    // 11. Forest of Illusion ghost events (guarded by LDA $1EA2+off / AND #mask)
    if read_u8(SMW_US_V1_OW_OPT_FOREST_GHOST_OFFSET - 1)? == 0xad
        && read_u8(SMW_US_V1_OW_OPT_FOREST_GHOST_OFFSET + 2)? == 0x29
    {
        writes.push(RomWrite {
            offset: off(SMW_US_V1_OW_OPT_FOREST_GHOST_OFFSET),
            bytes: vec![ghost_off_byte],
        });
        writes.push(RomWrite {
            offset: off(SMW_US_V1_OW_OPT_FOREST_GHOST_OFFSET + 3),
            bytes: vec![ghost_mask],
        });
    }
    let ghost_branch_cur = read_u8(SMW_US_V1_OW_OPT_FOREST_GHOST_BRANCH)?;
    if matches!(ghost_branch_cur, 0xd0 | 0x80) {
        writes.push(RomWrite {
            offset: off(SMW_US_V1_OW_OPT_FOREST_GHOST_BRANCH),
            bytes: vec![if options.forest_ghost_events_enabled {
                0xd0
            } else {
                0x80
            }],
        });
    }

    // 12. Disable Layer 2 event path fade effect + path reveal speed ($004B9510 / $004B9660)
    let fade_hook_cur = read_u8(SMW_US_V1_OW_OPT_L2_FADE_HOOK_SITE)?;
    if options.disable_layer2_path_fade {
        if fade_hook_cur != 0x9c {
            let sub_low = (pc_to_snes(mapper, off(SMW_US_V1_OW_OPT_L2_FADE_SUB_TARGET))? as u16)
                .to_le_bytes();
            let iram_1494 = remap_sa1_iram(mapper, 0x1494);
            let iram_1495 = remap_sa1_iram(mapper, 0x1495);
            writes.push(RomWrite {
                offset: off(SMW_US_V1_OW_OPT_L2_FADE_PTR_SITE),
                bytes: sub_low.to_vec(),
            });
            writes.push(RomWrite {
                offset: off(SMW_US_V1_OW_OPT_L2_FADE_MASK_BYTE),
                bytes: vec![0xff],
            });
            writes.push(RomWrite {
                offset: off(SMW_US_V1_OW_OPT_L2_FADE_HOOK_SITE),
                bytes: vec![0x9c, iram_1494[0], iram_1494[1]],
            });
            writes.push(RomWrite {
                offset: off(SMW_US_V1_OW_OPT_L2_FADE_SPEED_ROUTINE),
                bytes: vec![
                    0xad,
                    iram_1495[0],
                    iram_1495[1],
                    0x18,
                    0x69,
                    options.layer2_path_reveal_speed,
                    0x8d,
                    iram_1495[0],
                    iram_1495[1],
                    0x60,
                ],
            });
            writes.push(RomWrite {
                offset: off(SMW_US_V1_OW_OPT_L2_FADE_BRANCH_SITE),
                bytes: vec![0x80, 0x04],
            });
        } else {
            writes.push(RomWrite {
                offset: off(SMW_US_V1_OW_OPT_L2_FADE_SPEED_BYTE),
                bytes: vec![options.layer2_path_reveal_speed],
            });
        }
    } else if fade_hook_cur == 0x9c {
        let orig_ptr_low = (pc_to_snes(mapper, off(SMW_US_V1_OW_OPT_L2_FADE_ORIG_PTR_TARGET))?
            as u16)
            .to_le_bytes();
        let sub_low =
            (pc_to_snes(mapper, off(SMW_US_V1_OW_OPT_L2_FADE_SUB_TARGET))? as u16).to_le_bytes();
        let orig_branch_low =
            (pc_to_snes(mapper, off(SMW_US_V1_OW_OPT_L2_FADE_ORIG_BRANCH_TARGET))? as u16)
                .to_le_bytes();
        let iram_1b84 = remap_sa1_iram(mapper, 0x1b84);
        writes.push(RomWrite {
            offset: off(SMW_US_V1_OW_OPT_L2_FADE_PTR_SITE),
            bytes: orig_ptr_low.to_vec(),
        });
        writes.push(RomWrite {
            offset: off(SMW_US_V1_OW_OPT_L2_FADE_MASK_BYTE),
            bytes: vec![0xef],
        });
        writes.push(RomWrite {
            offset: off(SMW_US_V1_OW_OPT_L2_FADE_HOOK_SITE),
            bytes: vec![0x20, sub_low[0], sub_low[1]],
        });
        writes.push(RomWrite {
            offset: off(SMW_US_V1_OW_OPT_L2_FADE_SPEED_ROUTINE),
            bytes: vec![
                0xc2,
                0x30,
                0xa0,
                0x8c,
                0x00,
                0xa2,
                0x06,
                0x00,
                0xad,
                iram_1b84[0],
                iram_1b84[1],
            ],
        });
        writes.push(RomWrite {
            offset: off(SMW_US_V1_OW_OPT_L2_FADE_BRANCH_SITE),
            bytes: vec![0x20, orig_branch_low[0], orig_branch_low[1]],
        });
    }

    // 14. Merge FG1-2 and SP3-4 VRAM ($00461B60 + $004B3290)
    let merge_branch_cur = read_u8(SMW_US_V1_OW_OPT_MERGE_VRAM_BRANCH)?;
    if (options.merge_fg12_sp34_vram && merge_branch_cur == 0xf0)
        || (!options.merge_fg12_sp34_vram && merge_branch_cur == 0xd0)
    {
        writes.push(RomWrite {
            offset: off(SMW_US_V1_OW_OPT_MERGE_VRAM_BRANCH),
            bytes: vec![if options.merge_fg12_sp34_vram {
                0xd0
            } else {
                0xf0
            }],
        });
    }
    let merge_word_off = if read_u8(SMW_US_V1_OW_OPT_MERGE_VRAM_ANIM_HOOK)? == 0x22 {
        let ptr = project
            .rom
            .read(off(SMW_US_V1_OW_OPT_MERGE_VRAM_ANIM_HOOK) + 1, 3)?;
        let snes = u32::from(ptr[0]) | (u32::from(ptr[1]) << 8) | (u32::from(ptr[2]) << 16);
        snes_to_pc(mapper, snes)
            .ok()
            .map(|pc| pc + 0x1a)
            .unwrap_or_else(|| off(SMW_US_V1_OW_OPT_MERGE_VRAM_WORD_FALLBACK))
    } else {
        off(SMW_US_V1_OW_OPT_MERGE_VRAM_WORD_FALLBACK)
    };
    if let Ok(word_bytes) = project.rom.read(merge_word_off, 2) {
        let word = u16::from_le_bytes([word_bytes[0], word_bytes[1]]);
        if (options.merge_fg12_sp34_vram && word == 0x0750)
            || (!options.merge_fg12_sp34_vram && word == 0x7750)
        {
            let next: u16 = if options.merge_fg12_sp34_vram {
                0x7750
            } else {
                0x0750
            };
            writes.push(RomWrite {
                offset: merge_word_off,
                bytes: next.to_le_bytes().to_vec(),
            });
        }
    }

    // 15. Save after intro message from sprite 19 ($00470AD0)
    let sp19_op_off = off(SMW_US_V1_OW_OPT_SPRITE19_HELPER_BASE + 0x0f);
    let sp19_cur = read_u8(SMW_US_V1_OW_OPT_SPRITE19_HELPER_BASE + 0x0f)?;
    if matches!(sp19_cur, 0xda | 0x6b) {
        let desired = if options.save_after_sprite19_intro {
            0xda
        } else {
            0x6b
        };
        if sp19_cur != desired {
            writes.push(RomWrite {
                offset: sp19_op_off,
                bytes: vec![desired],
            });
        }
    }

    let mut staged = project.rom.clone();
    for write in &writes {
        staged.write(write.offset, &write.bytes)?;
    }
    // 13. Lightning reads colors from shared ROM palette ($004B97B0 / $004B9890)
    let lightning_hook_off = off(SMW_US_V1_OW_OPT_LIGHTNING_SHARED_PALETTE_HOOK);
    let lightning_installed = staged.read(lightning_hook_off, 1)?[0] == 0x22;
    if options.lightning_uses_shared_palette && !lightning_installed {
        let mut payload = LIGHTNING_SHARED_PALETTE_TEMPLATE;
        let palette_snes = pc_to_snes(
            mapper,
            off(SMW_US_V1_OW_OPT_LIGHTNING_SHARED_PALETTE_SOURCE),
        )?;
        payload[6] = (palette_snes & 0xff) as u8;
        payload[7] = ((palette_snes >> 8) & 0xff) as u8;
        payload[8] = ((palette_snes >> 16) & 0xff) as u8;
        let iram_0684 = remap_sa1_iram(mapper, 0x0684);
        payload[10] = iram_0684[0];
        payload[11] = iram_0684[1];
        let policy = free_space_policy_for_mapper(mapper, staged.logical_len());
        let mut raw = staged.logical_bytes().to_vec();
        let block = {
            let mut allocator = FreeSpaceAllocator::new(&mut raw, policy);
            allocator.allocate(&payload)?
        };
        let helper_snes = pc_to_snes(mapper, block.payload.start)?;
        let hook_bytes = [
            0x22,
            (helper_snes & 0xff) as u8,
            ((helper_snes >> 8) & 0xff) as u8,
            ((helper_snes >> 16) & 0xff) as u8,
        ];
        raw[lightning_hook_off..lightning_hook_off + 4].copy_from_slice(&hook_bytes);
        staged.write(block.header_offset, &raw[block.full_range()])?;
        staged.write(lightning_hook_off, &hook_bytes)?;
        writes.push(RomWrite {
            offset: block.header_offset,
            bytes: raw[block.full_range()].to_vec(),
        });
        writes.push(RomWrite {
            offset: lightning_hook_off,
            bytes: hook_bytes.to_vec(),
        });
    } else if !options.lightning_uses_shared_palette && lightning_installed {
        let hook = staged.read(lightning_hook_off, 4)?.to_vec();
        let helper_snes =
            u32::from(hook[1]) | (u32::from(hook[2]) << 8) | (u32::from(hook[3]) << 16);
        if let Ok(helper_pc) = snes_to_pc(mapper, helper_snes)
            && helper_pc >= lm_rats::HEADER_LEN
            && let Ok(block) = parse_at(staged.logical_bytes(), helper_pc - lm_rats::HEADER_LEN)
            && block.payload.len() == LIGHTNING_SHARED_PALETTE_TEMPLATE.len()
        {
            let fill = vec![0x00u8; block.full_range().len()];
            staged.write(block.header_offset, &fill)?;
            writes.push(RomWrite {
                offset: block.header_offset,
                bytes: fill,
            });
        }
        staged.write(lightning_hook_off, &LIGHTNING_SHARED_PALETTE_ORIG_HOOK)?;
        writes.push(RomWrite {
            offset: lightning_hook_off,
            bytes: LIGHTNING_SHARED_PALETTE_ORIG_HOOK.to_vec(),
        });
    }

    let checksum = compute_snes_checksum(staged.logical_bytes(), checksum_field)?;
    writes.push(RomWrite {
        offset: checksum_field,
        bytes: checksum.encoded().to_vec(),
    });
    Ok(project.apply_writes("save overworld gameplay options", &writes)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SMW_US_V1_CHECKSUM_FIELD;

    fn synthetic_smw_rom(mapper: Mapper) -> RomImage {
        let len = if mapper == Mapper::ExLoRom {
            0x50_0000
        } else {
            0x10_0000
        };
        let mut bytes = vec![0x00; len];
        let set = |b: &mut [u8], off: usize, slice: &[u8]| {
            let at = mapper_rom_offset(mapper, off);
            b[at..at + slice.len()].copy_from_slice(slice);
        };
        set(
            &mut bytes,
            SMW_US_V1_OVERWORLD_MUSIC_NORMAL_OFFSET,
            &[2, 3, 4, 6, 7, 9, 5],
        );
        set(
            &mut bytes,
            SMW_US_V1_OVERWORLD_MUSIC_SPECIAL_OFFSET,
            &[2, 3, 4, 6, 7, 9, 5],
        );
        set(&mut bytes, SMW_US_V1_OW_OPT_START_SELECT_EXIT, &[0x10]);
        set(
            &mut bytes,
            SMW_US_V1_OW_OPT_LR_DESTROYED_REENTRY,
            &[0xf0, 0x4f],
        );
        set(&mut bytes, SMW_US_V1_OW_OPT_LIFE_EXCHANGE, &[0xf0]);
        set(&mut bytes, SMW_US_V1_OW_OPT_LR_LIFE_EXCHANGE, &[0xf0]);
        set(
            &mut bytes,
            SMW_US_V1_OW_OPT_DEFAULT_LAYER1_PATHS,
            &[0xa6, 0x08],
        );
        set(&mut bytes, SMW_US_V1_OW_OPT_LEVEL24_EXIT, &[0xd0]);
        set(&mut bytes, SMW_US_V1_OW_OPT_AUTO_SAVE_FLAG, &[0x01]);
        set(&mut bytes, SMW_US_V1_OW_OPT_AUTO_SAVE_BRANCH, &[0xd0]);
        set(&mut bytes, SMW_US_V1_OW_OPT_MAIN_MAP_SCROLL, &[0x10]);
        set(
            &mut bytes,
            SMW_US_V1_OW_OPT_SPRITE_TRANSLUCENCY - 1,
            &[0xa9, 0x10],
        );
        set(
            &mut bytes,
            SMW_US_V1_OW_OPT_SAVE_LUIGI_POSITION,
            &[0xc2, 0x30],
        );
        set(
            &mut bytes,
            SMW_US_V1_OW_OPT_FOREST_GHOST_OFFSET - 1,
            &[0xad, 0xa2, 0x1e, 0x29, 0x00, 0x80],
        );
        set(
            &mut bytes,
            SMW_US_V1_OW_OPT_L2_FADE_HOOK_SITE,
            &[0x20, 0x96, 0xe4],
        );
        set(
            &mut bytes,
            SMW_US_V1_OW_OPT_LIGHTNING_SHARED_PALETTE_HOOK,
            &LIGHTNING_SHARED_PALETTE_ORIG_HOOK,
        );
        set(&mut bytes, SMW_US_V1_OW_OPT_MERGE_VRAM_BRANCH, &[0xf0]);
        set(
            &mut bytes,
            SMW_US_V1_OW_OPT_MERGE_VRAM_WORD_FALLBACK,
            &0x0750u16.to_le_bytes(),
        );
        set(
            &mut bytes,
            SMW_US_V1_OW_OPT_SPRITE19_HELPER_BASE + 0x0f,
            &[0x6b],
        );
        set(
            &mut bytes,
            SMW_US_V1_OW_OPT_SPRITE19_HELPER_BASE + 0x1c,
            &[b'L', b'M', 0x11, 0x01],
        );
        RomImage::from_bytes(bytes).unwrap()
    }

    #[test]
    fn overworld_music_and_gameplay_options_round_trip_on_lorom_and_exlorom() {
        for mapper in [Mapper::LoRom, Mapper::ExLoRom, Mapper::Sa1] {
            let rom = synthetic_smw_rom(mapper);
            let mut project = Project::new(rom);
            let checksum_field = if mapper == Mapper::ExLoRom {
                0x40_7fdc
            } else {
                SMW_US_V1_CHECKSUM_FIELD
            };
            let music = load_smw_us_v1_overworld_music_for_mapper(&project.rom, mapper).unwrap();
            assert_eq!(music, OverworldSubmapMusicTable::default());

            let edited_music = OverworldSubmapMusicTable {
                normal: [8, 9, 7, 5, 4, 3, 2],
                special_world: [1, 2, 3, 4, 5, 6, 7],
            };
            save_smw_us_v1_overworld_music_for_mapper(
                &mut project,
                mapper,
                &edited_music,
                checksum_field,
            )
            .unwrap();
            assert_eq!(
                load_smw_us_v1_overworld_music_for_mapper(&project.rom, mapper).unwrap(),
                edited_music
            );

            let loaded_opts =
                load_smw_us_v1_overworld_gameplay_options_for_mapper(&project.rom, mapper).unwrap();
            assert_eq!(loaded_opts, OverworldGameplayOptions::default());

            let edited_opts = OverworldGameplayOptions {
                allow_start_select_exit: false,
                allow_main_map_start_scroll: false,
                allow_default_layer1_paths: false,
                allow_life_exchange: false,
                allow_lr_life_exchange: false,
                allow_lr_destroyed_level_reentry: false,
                allow_level_24_coin_time_exit: false,
                auto_save_prompt_on_special_levels: false,
                save_luigi_position_separately: true,
                enable_sprite_palette_cf_translucency: false,
                forest_ghost_events_enabled: true,
                forest_ghost_events: vec![0x10, 0x13, 0x17],
                disable_layer2_path_fade: true,
                layer2_path_reveal_speed: 16,
                lightning_uses_shared_palette: true,
                merge_fg12_sp34_vram: true,
                save_after_sprite19_intro: true,
            };
            save_smw_us_v1_overworld_gameplay_options_for_mapper(
                &mut project,
                mapper,
                &edited_opts,
                checksum_field,
            )
            .unwrap();
            let reopened_opts =
                load_smw_us_v1_overworld_gameplay_options_for_mapper(&project.rom, mapper).unwrap();
            assert_eq!(reopened_opts, edited_opts);

            // Update reveal speed in-place, then disable both fade patch and lightning patch.
            let mut updated_speed = edited_opts.clone();
            updated_speed.layer2_path_reveal_speed = 64;
            save_smw_us_v1_overworld_gameplay_options_for_mapper(
                &mut project,
                mapper,
                &updated_speed,
                checksum_field,
            )
            .unwrap();
            assert_eq!(
                load_smw_us_v1_overworld_gameplay_options_for_mapper(&project.rom, mapper)
                    .unwrap()
                    .layer2_path_reveal_speed,
                64
            );

            let mut restored = updated_speed.clone();
            restored.disable_layer2_path_fade = false;
            restored.layer2_path_reveal_speed = 6;
            restored.lightning_uses_shared_palette = false;
            save_smw_us_v1_overworld_gameplay_options_for_mapper(
                &mut project,
                mapper,
                &restored,
                checksum_field,
            )
            .unwrap();
            assert_eq!(
                load_smw_us_v1_overworld_gameplay_options_for_mapper(&project.rom, mapper).unwrap(),
                restored
            );
        }
    }

    #[test]
    fn forest_ghost_events_enforce_aligned_group_of_eight() {
        assert_eq!(
            encode_forest_ghost_events(&[0x08, 0x0f]).unwrap(),
            (0xa3, 0x81)
        );
        assert_eq!(decode_forest_ghost_events(0xa3, 0x81), vec![0x08, 0x0f]);
        assert!(matches!(
            encode_forest_ghost_events(&[0x07, 0x08]),
            Err(OverworldRuntimeOptionsError::UnalignedGhostEventGroup { .. })
        ));
    }
}
