//! Authenticated SMW US revision-0 per-submap Custom Overworld Palettes (`$1C00` bytes).
//!
//! Recovered directly from Lunar Magic 3.63:
//! - Loader: `$004BF180` (`LoadOverworldEventTilemapExpansionState`)
//! - Saver: `$004BF210` (`CommitOverworldEventTilemapExpansionState`)
//! - Helper installer: `$004B9460` (`InstallOverworldEventTilemapPointerPatch`, `$30`-byte template at `$005C3A30`)
//! - Helper uninstaller: `$004B93C0` (`ReplaceOverworldEventMappingHook`, 5-byte original hook at `$005C3A28`)
//! - Descriptor `+0x7BC` (`$002F32` headered -> `$002D32` logical PC).

use lm_project::{Project, RomWrite, TransactionError};
use lm_rats::{AllocationError, AllocationPolicy, FreeSpaceAllocator, HEADER_LEN, parse_at};
use lm_rom::{Mapper, RomError, RomImage, compute_snes_checksum, pc_to_snes, snes_to_pc};
use std::fmt;

/// 7 normal submaps + 7 Special World passed submaps.
pub const CUSTOM_OVERWORLD_PALETTE_COUNT: usize = 14;
/// 256 15-bit SNES colors per submap palette (`512` bytes each).
pub const CUSTOM_OVERWORLD_PALETTE_COLORS: usize = 256;
/// Total payload size (`14 * 256 * 2 = 0x1C00` bytes).
pub const CUSTOM_OVERWORLD_PALETTE_BYTES: usize =
    CUSTOM_OVERWORLD_PALETTE_COUNT * CUSTOM_OVERWORLD_PALETTE_COLORS * 2;
/// Descriptor `+0x7BC` (`$002F32` headered -> `$002D32` logical PC).
pub const SMW_US_V1_CUSTOM_OVERWORLD_PALETTE_HOOK_OFFSET: usize = 0x00_2d32;
/// Vanilla Special World ground palette table offset (`$0033D8 + $035A = $003732`, from `$004C0540`).
pub const SMW_US_V1_VANILLA_OVERWORLD_SPECIAL_PALETTE_OFFSET: usize = 0x00_3732;

const HELPER_LEN: usize = 0x30;
const ORIGINAL_HOOK_BYTES: [u8; 5] = [0x84, 0x00, 0xad, 0x31, 0x19];
/// Exact `$30`-byte runtime helper template from `Lunar Magic.exe` `$005C3A30`.
const HELPER_TEMPLATE: [u8; HELPER_LEN] = [
    0xaa, 0xad, 0x31, 0x19, 0x29, 0x0f, 0x00, 0x3a, 0x18, 0x9b, 0x10, 0x03, 0x69, 0x07, 0x00, 0xeb,
    0x0a, 0x69, 0x00, 0x80, 0xaa, 0xa0, 0x03, 0x07, 0xa9, 0xff, 0x01, 0x8b, 0x54, 0x00, 0x80, 0xab,
    0xe2, 0x30, 0x6b, 0x4c, 0x4d, 0x00, 0x01, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CustomOverworldPaletteTable {
    /// Indices `0..7` are normal submaps `0..6`; indices `7..14` are Special World passed submaps `0..6`.
    pub palettes: [[u16; CUSTOM_OVERWORLD_PALETTE_COLORS]; CUSTOM_OVERWORLD_PALETTE_COUNT],
}

impl Default for CustomOverworldPaletteTable {
    fn default() -> Self {
        Self {
            palettes: [[0u16; CUSTOM_OVERWORLD_PALETTE_COLORS]; CUSTOM_OVERWORLD_PALETTE_COUNT],
        }
    }
}

impl CustomOverworldPaletteTable {
    #[must_use]
    pub const fn slot_index(submap: usize, special_world: bool) -> usize {
        let clamped = if submap < 7 { submap } else { 6 };
        if special_world { clamped + 7 } else { clamped }
    }

    #[must_use]
    pub fn palette_for(&self, submap: usize, special_world: bool) -> &[u16; 256] {
        &self.palettes[Self::slot_index(submap, special_world)]
    }

    pub fn palette_for_mut(&mut self, submap: usize, special_world: bool) -> &mut [u16; 256] {
        &mut self.palettes[Self::slot_index(submap, special_world)]
    }

    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(CUSTOM_OVERWORLD_PALETTE_BYTES);
        for palette in &self.palettes {
            for &word in palette {
                out.extend_from_slice(&word.to_le_bytes());
            }
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, CustomOverworldPaletteError> {
        if bytes.len() != CUSTOM_OVERWORLD_PALETTE_BYTES {
            return Err(CustomOverworldPaletteError::InvalidPayloadLength(
                bytes.len(),
            ));
        }
        let mut palettes =
            [[0u16; CUSTOM_OVERWORLD_PALETTE_COLORS]; CUSTOM_OVERWORLD_PALETTE_COUNT];
        for (slot, palette) in palettes.iter_mut().enumerate() {
            let base = slot * CUSTOM_OVERWORLD_PALETTE_COLORS * 2;
            for (index, word) in palette.iter_mut().enumerate() {
                let at = base + index * 2;
                *word = u16::from_le_bytes([bytes[at], bytes[at + 1]]) & 0x7fff;
            }
        }
        Ok(Self { palettes })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SmwUsV1CustomOverworldPaletteStorage {
    Disabled,
    Installed {
        helper_offset: usize,
        payload_offset: usize,
    },
}

#[derive(Debug)]
pub enum CustomOverworldPaletteError {
    Rom(RomError),
    Transaction(TransactionError),
    Allocation(AllocationError),
    InvalidPayloadLength(usize),
}

impl fmt::Display for CustomOverworldPaletteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rom(error) => write!(formatter, "ROM error: {error}"),
            Self::Transaction(error) => write!(formatter, "transaction error: {error}"),
            Self::Allocation(error) => write!(formatter, "RATS allocation error: {error}"),
            Self::InvalidPayloadLength(len) => write!(
                formatter,
                "custom overworld palette payload must be {CUSTOM_OVERWORLD_PALETTE_BYTES:#x} bytes (got {len:#x})"
            ),
        }
    }
}

impl std::error::Error for CustomOverworldPaletteError {}

impl From<RomError> for CustomOverworldPaletteError {
    fn from(value: RomError) -> Self {
        Self::Rom(value)
    }
}

impl From<TransactionError> for CustomOverworldPaletteError {
    fn from(value: TransactionError) -> Self {
        Self::Transaction(value)
    }
}

impl From<AllocationError> for CustomOverworldPaletteError {
    fn from(value: AllocationError) -> Self {
        Self::Allocation(value)
    }
}

const fn mapper_rom_offset(mapper: Mapper, lorom_offset: usize) -> usize {
    if matches!(mapper, Mapper::ExLoRom) {
        0x40_0000 + lorom_offset
    } else {
        lorom_offset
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

fn read_snes24(bytes: &[u8]) -> u32 {
    u32::from(bytes[0]) | (u32::from(bytes[1]) << 8) | (u32::from(bytes[2]) << 16)
}

/// Detects and loads custom overworld palettes (`$1C00` bytes) if installed on a SMW US v1 ROM.
pub fn load_smw_us_v1_custom_overworld_palettes_for_mapper(
    image: &RomImage,
    mapper: Mapper,
) -> Result<
    (
        Option<CustomOverworldPaletteTable>,
        SmwUsV1CustomOverworldPaletteStorage,
    ),
    CustomOverworldPaletteError,
> {
    let hook_off = mapper_rom_offset(mapper, SMW_US_V1_CUSTOM_OVERWORLD_PALETTE_HOOK_OFFSET);
    let hook = image.read(hook_off, 5)?;
    if hook[0] != 0x22 {
        return Ok((None, SmwUsV1CustomOverworldPaletteStorage::Disabled));
    }
    let helper_snes = read_snes24(&hook[1..4]);
    let helper_offset = snes_to_pc(mapper, helper_snes)?;
    let helper_bytes = image.read(helper_offset, HELPER_LEN)?;
    let payload_low = u16::from_le_bytes([helper_bytes[0x12], helper_bytes[0x13]]);
    let payload_bank = helper_bytes[0x1e];
    let payload_snes = (u32::from(payload_bank) << 16) | u32::from(payload_low);
    let payload_offset = snes_to_pc(mapper, payload_snes)?;
    let payload_bytes = image.read(payload_offset, CUSTOM_OVERWORLD_PALETTE_BYTES)?;
    let table = CustomOverworldPaletteTable::decode(payload_bytes)?;
    Ok((
        Some(table),
        SmwUsV1CustomOverworldPaletteStorage::Installed {
            helper_offset,
            payload_offset,
        },
    ))
}

/// Installs, updates, or cleanly uninstalls SMW US v1 Custom Overworld Palettes atomically.
pub fn save_smw_us_v1_custom_overworld_palettes_for_mapper(
    project: &mut Project,
    mapper: Mapper,
    table: Option<&CustomOverworldPaletteTable>,
    checksum_field: usize,
) -> Result<bool, CustomOverworldPaletteError> {
    let hook_off = mapper_rom_offset(mapper, SMW_US_V1_CUSTOM_OVERWORLD_PALETTE_HOOK_OFFSET);
    let (_, existing_storage) =
        load_smw_us_v1_custom_overworld_palettes_for_mapper(&project.rom, mapper)?;
    let mut raw = project.rom.logical_bytes().to_vec();
    let mut writes: Vec<RomWrite> = Vec::new();

    match (existing_storage, table) {
        (SmwUsV1CustomOverworldPaletteStorage::Disabled, None) => return Ok(false),
        (
            SmwUsV1CustomOverworldPaletteStorage::Installed {
                helper_offset,
                payload_offset,
            },
            None,
        ) => {
            // Reclaim payload RATS block if valid.
            if payload_offset >= HEADER_LEN
                && let Ok(block) = parse_at(&raw, payload_offset - HEADER_LEN)
                && block.payload.len() == CUSTOM_OVERWORLD_PALETTE_BYTES
            {
                let full = block.full_range();
                raw[full.clone()].fill(0x00);
                writes.push(RomWrite {
                    offset: full.start,
                    bytes: vec![0x00; full.len()],
                });
            }
            // Reclaim helper RATS block if valid.
            if helper_offset >= HEADER_LEN
                && let Ok(block) = parse_at(&raw, helper_offset - HEADER_LEN)
                && block.payload.len() == HELPER_LEN
            {
                let full = block.full_range();
                raw[full.clone()].fill(0x00);
                writes.push(RomWrite {
                    offset: full.start,
                    bytes: vec![0x00; full.len()],
                });
            }
            // Restore original 5-byte hook with SA-1 IRAM remapping at +3.
            let mut orig_hook = ORIGINAL_HOOK_BYTES;
            let iram_1931 = remap_sa1_iram(mapper, 0x1931);
            orig_hook[3] = iram_1931[0];
            orig_hook[4] = iram_1931[1];
            raw[hook_off..hook_off + 5].copy_from_slice(&orig_hook);
            writes.push(RomWrite {
                offset: hook_off,
                bytes: orig_hook.to_vec(),
            });
        }
        (SmwUsV1CustomOverworldPaletteStorage::Disabled, Some(table)) => {
            let policy = free_space_policy_for_mapper(mapper, raw.len());
            let payload_bytes = table.encode();
            let mut helper = HELPER_TEMPLATE;
            let iram_1931 = remap_sa1_iram(mapper, 0x1931);
            let iram_0703 = remap_sa1_iram(mapper, 0x0703);
            helper[0x02] = iram_1931[0];
            helper[0x03] = iram_1931[1];
            helper[0x16] = iram_0703[0];
            helper[0x17] = iram_0703[1];

            let (helper_block, payload_block) = {
                let mut allocator = FreeSpaceAllocator::new(&mut raw, policy);
                let helper_block = allocator.allocate(&helper)?;
                let payload_block = allocator.allocate(&payload_bytes)?;
                (helper_block, payload_block)
            };
            let payload_snes = pc_to_snes(mapper, payload_block.payload.start)?;
            let payload_low = (payload_snes as u16).to_le_bytes();
            let payload_bank = ((payload_snes >> 16) & 0xff) as u8;
            raw[helper_block.payload.start + 0x12] = payload_low[0];
            raw[helper_block.payload.start + 0x13] = payload_low[1];
            raw[helper_block.payload.start + 0x1e] = payload_bank;

            let helper_snes = pc_to_snes(mapper, helper_block.payload.start)?;
            let hook_bytes = [
                0x22,
                (helper_snes & 0xff) as u8,
                ((helper_snes >> 8) & 0xff) as u8,
                ((helper_snes >> 16) & 0xff) as u8,
                0x60,
            ];
            raw[hook_off..hook_off + 5].copy_from_slice(&hook_bytes);

            writes.push(RomWrite {
                offset: helper_block.header_offset,
                bytes: raw[helper_block.full_range()].to_vec(),
            });
            writes.push(RomWrite {
                offset: payload_block.header_offset,
                bytes: raw[payload_block.full_range()].to_vec(),
            });
            writes.push(RomWrite {
                offset: hook_off,
                bytes: hook_bytes.to_vec(),
            });
        }
        (
            SmwUsV1CustomOverworldPaletteStorage::Installed {
                helper_offset,
                payload_offset,
            },
            Some(table),
        ) => {
            let payload_bytes = table.encode();
            let policy = free_space_policy_for_mapper(mapper, raw.len());
            let new_payload_start = if payload_offset >= HEADER_LEN
                && let Ok(old_block) = parse_at(&raw, payload_offset - HEADER_LEN)
                && old_block.payload.len() == CUSTOM_OVERWORLD_PALETTE_BYTES
            {
                let replaced = {
                    let mut allocator = FreeSpaceAllocator::new(&mut raw, policy);
                    allocator.replace(&old_block, &payload_bytes, 0x00)?
                };
                writes.push(RomWrite {
                    offset: replaced.header_offset,
                    bytes: raw[replaced.full_range()].to_vec(),
                });
                replaced.payload.start
            } else {
                let allocated = {
                    let mut allocator = FreeSpaceAllocator::new(&mut raw, policy);
                    allocator.allocate(&payload_bytes)?
                };
                writes.push(RomWrite {
                    offset: allocated.header_offset,
                    bytes: raw[allocated.full_range()].to_vec(),
                });
                allocated.payload.start
            };
            let payload_snes = pc_to_snes(mapper, new_payload_start)?;
            let payload_low = (payload_snes as u16).to_le_bytes();
            let payload_bank = ((payload_snes >> 16) & 0xff) as u8;
            raw[helper_offset + 0x12] = payload_low[0];
            raw[helper_offset + 0x13] = payload_low[1];
            raw[helper_offset + 0x1e] = payload_bank;
            writes.push(RomWrite {
                offset: helper_offset + 0x12,
                bytes: payload_low.to_vec(),
            });
            writes.push(RomWrite {
                offset: helper_offset + 0x1e,
                bytes: vec![payload_bank],
            });
        }
    }

    let checksum = compute_snes_checksum(&raw, checksum_field)?;
    writes.push(RomWrite {
        offset: checksum_field,
        bytes: checksum.encoded().to_vec(),
    });
    Ok(project.apply_writes("save custom overworld palettes", &writes)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SMW_US_V1_CHECKSUM_FIELD;

    fn synthetic_rom(mapper: Mapper) -> RomImage {
        let len = if mapper == Mapper::ExLoRom {
            0x50_0000
        } else {
            0x10_0000
        };
        let mut bytes = vec![0x00; len];
        let hook_off = mapper_rom_offset(mapper, SMW_US_V1_CUSTOM_OVERWORLD_PALETTE_HOOK_OFFSET);
        let mut orig = ORIGINAL_HOOK_BYTES;
        let iram = remap_sa1_iram(mapper, 0x1931);
        orig[3] = iram[0];
        orig[4] = iram[1];
        bytes[hook_off..hook_off + 5].copy_from_slice(&orig);
        RomImage::from_bytes(bytes).unwrap()
    }

    #[test]
    fn custom_overworld_palettes_enable_update_reopen_disable_and_undo_across_mappers() {
        for mapper in [Mapper::LoRom, Mapper::ExLoRom, Mapper::Sa1] {
            let rom = synthetic_rom(mapper);
            let original_bytes = rom.logical_bytes().to_vec();
            let checksum_field = if mapper == Mapper::ExLoRom {
                0x40_7fdc
            } else {
                SMW_US_V1_CHECKSUM_FIELD
            };
            let mut project = Project::new(rom);
            let (loaded, storage) =
                load_smw_us_v1_custom_overworld_palettes_for_mapper(&project.rom, mapper).unwrap();
            assert!(loaded.is_none());
            assert_eq!(storage, SmwUsV1CustomOverworldPaletteStorage::Disabled);

            let mut table = CustomOverworldPaletteTable::default();
            table.palette_for_mut(0, false)[1] = 0x7fff;
            table.palette_for_mut(0, true)[1] = 0x03e0;
            table.palette_for_mut(6, true)[255] = 0x001f;

            save_smw_us_v1_custom_overworld_palettes_for_mapper(
                &mut project,
                mapper,
                Some(&table),
                checksum_field,
            )
            .unwrap();
            let (reopened, storage) =
                load_smw_us_v1_custom_overworld_palettes_for_mapper(&project.rom, mapper).unwrap();
            assert_eq!(reopened.as_ref(), Some(&table));
            assert!(matches!(
                storage,
                SmwUsV1CustomOverworldPaletteStorage::Installed { .. }
            ));

            // Edit in place and save again.
            let mut updated = table.clone();
            updated.palette_for_mut(3, false)[42] = 0x56b5;
            save_smw_us_v1_custom_overworld_palettes_for_mapper(
                &mut project,
                mapper,
                Some(&updated),
                checksum_field,
            )
            .unwrap();
            let (reopened_updated, _) =
                load_smw_us_v1_custom_overworld_palettes_for_mapper(&project.rom, mapper).unwrap();
            assert_eq!(reopened_updated.as_ref(), Some(&updated));

            // Disable and verify clean uninstall.
            save_smw_us_v1_custom_overworld_palettes_for_mapper(
                &mut project,
                mapper,
                None,
                checksum_field,
            )
            .unwrap();
            let (disabled, storage) =
                load_smw_us_v1_custom_overworld_palettes_for_mapper(&project.rom, mapper).unwrap();
            assert!(disabled.is_none());
            assert_eq!(storage, SmwUsV1CustomOverworldPaletteStorage::Disabled);

            // Undo all 3 commits -> byte-exact original ROM.
            assert!(project.undo().unwrap());
            assert!(project.undo().unwrap());
            assert!(project.undo().unwrap());
            assert_eq!(project.rom.logical_bytes(), original_bytes.as_slice());
        }
    }
}
