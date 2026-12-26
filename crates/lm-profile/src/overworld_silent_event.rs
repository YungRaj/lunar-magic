//! Authenticated SMW US revision-0 Overworld Silent Events (Layer 1 & Layer 2 remap records).
//!
//! Recovered directly from Lunar Magic 3.63:
//! - Dispatcher: `$004B7C20` (`DispatchLoadMap16RemapFormat`), `$004B7C70` (`DispatchCommitMap16RemapFormat`)
//! - Legacy format: `$004B6E90` (`LoadLegacyMap16RemapRecords`), `$004B7080` (`CommitLegacyMap16RemapRecords`)
//! - Grouped format: `$004B74E0` (`LoadGroupedMap16RemapRecords`), `$004B7770` (`CommitGroupedMap16RemapRecords`)
//! - Grouped runtime installer: `$004B4380` (`InstallPerLevelLinkedRecordRomPatch`, `$A0`-byte template at `$005C35A8`)

use lm_project::{Project, RomWrite, TransactionError};
use lm_rats::{AllocationError, AllocationPolicy, FreeSpaceAllocator, HEADER_LEN, parse_at};
use lm_rom::{Mapper, RomError, RomImage, compute_snes_checksum, pc_to_snes, snes_to_pc};
use std::fmt;

/// Descriptor `+0x214`: Legacy silent event count-minus-1 byte (`PC 0x0269F2`).
pub const SMW_US_V1_SILENT_EVENT_LEGACY_COUNT: usize = 0x02_69f2;
/// Descriptor `+0x218`: Legacy event-index array 24-bit pointer (`PC 0x0269F4`).
pub const SMW_US_V1_SILENT_EVENT_LEGACY_EVENT_PTR: usize = 0x02_69f4;
/// Descriptor `+0x21C`: Legacy flags array 24-bit pointer (`PC 0x026A27`).
pub const SMW_US_V1_SILENT_EVENT_LEGACY_FLAGS_PTR: usize = 0x02_6a27;
/// Descriptor `+0x220`: Legacy source-tile array 24-bit pointer (`PC 0x026A32`).
pub const SMW_US_V1_SILENT_EVENT_LEGACY_SOURCE_PTR: usize = 0x02_6a32;
/// Descriptor `+0x224`: Legacy destination-tile array 24-bit pointer (`PC 0x026A38`).
pub const SMW_US_V1_SILENT_EVENT_LEGACY_DEST_PTR: usize = 0x02_6a38;

/// Descriptor `+0x5D4`: Grouped silent event hook 1 (`PC 0x0269F7`, `0x22` = Grouped installed).
pub const SMW_US_V1_SILENT_EVENT_GROUPED_HOOK_1: usize = 0x02_69f7;
/// Descriptor `+0x8A0`: Grouped silent event hook 2 (`PC 0x025CA5`).
pub const SMW_US_V1_SILENT_EVENT_GROUPED_HOOK_2: usize = 0x02_5ca5;
/// Descriptor `+0x5D8`: Low16 relocation target inside grouped helper (`PC 0x020413`).
const GROUPED_RELOC_LOW16_TARGET: usize = 0x02_0413;
/// Descriptor `+0x5DC`: 24-bit relocation target inside grouped helper (`PC 0x0264A9`).
const GROUPED_RELOC_SNES24_TARGET: usize = 0x02_64a9;

const GROUPED_HELPER_LEN: usize = 0xa0;
const MAX_LEGACY_RECORDS: usize = 256;
const MAX_GROUPED_RECORDS: usize = 0x4000;
const DEFAULT_GROUP_COUNT: usize = 255;

/// Exact `$A0`-byte grouped silent event runtime template from `Lunar Magic.exe` `$005C35A8`.
const GROUPED_HELPER_TEMPLATE: [u8; GROUPED_HELPER_LEN] = [
    0x08, 0xc2, 0x30, 0x5a, 0x29, 0xff, 0x00, 0x0a, 0xaa, 0xa0, 0x04, 0x00, 0xbf, 0x00, 0x80, 0x00,
    0x99, 0x02, 0x00, 0xe8, 0xe8, 0x88, 0x88, 0xd0, 0xf3, 0x38, 0xe5, 0x06, 0xf0, 0x4d, 0xa8, 0xa6,
    0x06, 0xbf, 0x00, 0xa0, 0x00, 0x85, 0x00, 0xbf, 0x00, 0xb0, 0x00, 0x85, 0x04, 0xda, 0x8a, 0x4a,
    0xaa, 0xe2, 0x20, 0xbf, 0x00, 0x90, 0x00, 0x29, 0x01, 0xf0, 0x19, 0xa3, 0x09, 0xc9, 0xab, 0xf0,
    0x21, 0x5a, 0x08, 0xa4, 0x00, 0x4b, 0x62, 0x06, 0x00, 0xf4, 0x13, 0x84, 0x5c, 0xa9, 0xe4, 0x04,
    0x28, 0x7a, 0x80, 0x0e, 0xa6, 0x04, 0xa5, 0x00, 0x9f, 0x00, 0xc8, 0x7e, 0xa5, 0x01, 0x9f, 0x00,
    0xc8, 0x7f, 0xc2, 0x20, 0xfa, 0xe8, 0xe8, 0x88, 0x88, 0xd0, 0xb6, 0x7a, 0x28, 0x6b, 0xff, 0xff,
    0xa5, 0x0f, 0x29, 0x07, 0xaa, 0xa5, 0x0f, 0x4a, 0x4a, 0x4a, 0xa8, 0xb9, 0x02, 0x1f, 0x3f, 0x8f,
    0x80, 0x00, 0xf0, 0x06, 0xa5, 0x0f, 0x22, 0x00, 0x80, 0x00, 0xe6, 0x0f, 0xa5, 0x0f, 0x6b, 0x80,
    0x40, 0x20, 0x10, 0x08, 0x04, 0x02, 0x01, 0x4c, 0x4d, 0x01, 0x01, 0xff, 0xff, 0xff, 0xff, 0xff,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OverworldSilentEventRecord {
    /// Overworld event index (`0..=254`; `0xFF` is the legacy empty sentinel).
    pub event_index: u8,
    /// Raw flags byte (bit 0: `0` = Layer 1 tile replacement, `1` = Layer 2 event tile placement).
    pub flags: u8,
    /// Layer 1 Map16 tile value (when Layer 1) or Layer 2 event-tile source offset `< 0x4000`.
    pub source_tile: u16,
    /// Layer 1 cell index `< 0x800` (when Layer 1) or Layer 2 doubled destination offset `< 0x4000`.
    pub destination_tile: u16,
}

impl OverworldSilentEventRecord {
    #[must_use]
    pub const fn is_layer2(&self) -> bool {
        (self.flags & 1) != 0
    }

    pub fn validate(&self) -> Result<(), OverworldSilentEventError> {
        if self.event_index == 0xff {
            return Err(OverworldSilentEventError::InvalidEventIndex(
                self.event_index,
            ));
        }
        if self.is_layer2() {
            if self.source_tile >= 0x4000 || self.destination_tile >= 0x4000 {
                return Err(OverworldSilentEventError::OutOfRangeRecord {
                    is_layer2: true,
                    source_tile: self.source_tile,
                    destination_tile: self.destination_tile,
                });
            }
        } else if self.destination_tile >= 0x800 {
            return Err(OverworldSilentEventError::OutOfRangeRecord {
                is_layer2: false,
                source_tile: self.source_tile,
                destination_tile: self.destination_tile,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct OverworldSilentEventTable {
    pub records: Vec<OverworldSilentEventRecord>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SmwUsV1OverworldSilentEventStorage {
    Legacy {
        count: usize,
        event_ptr: usize,
        flags_ptr: usize,
        source_ptr: usize,
        dest_ptr: usize,
    },
    Grouped {
        helper_offset: usize,
        offsets_ptr: usize,
        flags_ptr: usize,
        source_ptr: usize,
        dest_ptr: usize,
        group_count: usize,
    },
}

#[derive(Debug)]
pub enum OverworldSilentEventError {
    Rom(RomError),
    Transaction(TransactionError),
    Allocation(AllocationError),
    InvalidEventIndex(u8),
    TooManyRecords(usize),
    OutOfRangeRecord {
        is_layer2: bool,
        source_tile: u16,
        destination_tile: u16,
    },
}

impl fmt::Display for OverworldSilentEventError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rom(error) => write!(formatter, "ROM error: {error}"),
            Self::Transaction(error) => write!(formatter, "transaction error: {error}"),
            Self::Allocation(error) => write!(formatter, "RATS allocation error: {error}"),
            Self::InvalidEventIndex(ev) => {
                write!(formatter, "silent event index {ev:02X} must be in 00..=FE")
            }
            Self::TooManyRecords(count) => {
                write!(formatter, "too many silent event records ({count})")
            }
            Self::OutOfRangeRecord {
                is_layer2,
                source_tile,
                destination_tile,
            } => write!(
                formatter,
                "silent event {} record out of range (src={source_tile:04X}, dst={destination_tile:04X})",
                if *is_layer2 { "Layer 2" } else { "Layer 1" }
            ),
        }
    }
}

impl std::error::Error for OverworldSilentEventError {}

impl From<RomError> for OverworldSilentEventError {
    fn from(value: RomError) -> Self {
        Self::Rom(value)
    }
}

impl From<TransactionError> for OverworldSilentEventError {
    fn from(value: TransactionError) -> Self {
        Self::Transaction(value)
    }
}

impl From<AllocationError> for OverworldSilentEventError {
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

fn write_snes24(slice: &mut [u8], addr: u32) {
    slice[0] = (addr & 0xff) as u8;
    slice[1] = ((addr >> 8) & 0xff) as u8;
    slice[2] = ((addr >> 16) & 0xff) as u8;
}

/// Loads overworld silent event records from either Legacy or Grouped Lunar Magic storage.
pub fn load_smw_us_v1_overworld_silent_events_for_mapper(
    image: &RomImage,
    mapper: Mapper,
) -> Result<
    (
        OverworldSilentEventTable,
        SmwUsV1OverworldSilentEventStorage,
    ),
    OverworldSilentEventError,
> {
    let off = |lorom: usize| mapper_rom_offset(mapper, lorom);
    let hook1 = image.read(off(SMW_US_V1_SILENT_EVENT_GROUPED_HOOK_1), 4)?;
    if hook1[0] == 0x22 {
        let helper_snes = read_snes24(&hook1[1..4]);
        let helper_offset = snes_to_pc(mapper, helper_snes)?;
        let helper = image.read(helper_offset, GROUPED_HELPER_LEN)?;
        let offsets_ptr = snes_to_pc(mapper, read_snes24(&helper[0x0d..0x10]))?;
        let flags_ptr = snes_to_pc(mapper, read_snes24(&helper[0x34..0x37]))?;
        let source_ptr = snes_to_pc(mapper, read_snes24(&helper[0x22..0x25]))?;
        let dest_ptr = snes_to_pc(mapper, read_snes24(&helper[0x28..0x2b]))?;

        let table_bytes = if offsets_ptr >= HEADER_LEN
            && let Ok(block) = parse_at(image.logical_bytes(), offsets_ptr - HEADER_LEN)
            && (2..=0x200).contains(&block.payload.len())
        {
            block.payload.len()
        } else {
            0x200
        };
        let offsets_raw = image.read(offsets_ptr, table_bytes)?;
        let word_count = table_bytes / 2;
        let group_count = word_count.saturating_sub(1);
        let mut offsets = Vec::with_capacity(word_count);
        for chunk in offsets_raw.chunks_exact(2) {
            offsets.push(u16::from_le_bytes([chunk[0], chunk[1]]));
        }
        let total_records = if group_count > 0 {
            let first = usize::from(offsets[0]);
            let last = usize::from(offsets[group_count]);
            last.saturating_sub(first) / 2
        } else {
            0
        }
        .min(MAX_GROUPED_RECORDS);

        let flags_raw = image.read(flags_ptr, total_records)?;
        let source_raw = image.read(source_ptr, total_records * 2)?;
        let dest_raw = image.read(dest_ptr, total_records * 2)?;

        let mut records = Vec::with_capacity(total_records);
        for group in 0..group_count {
            let start = usize::from(offsets[group] >> 1);
            let end = usize::from(offsets[group + 1] >> 1);
            for idx in start..end {
                if idx >= total_records {
                    break;
                }
                let record = OverworldSilentEventRecord {
                    event_index: group as u8,
                    flags: flags_raw[idx],
                    source_tile: u16::from_le_bytes([source_raw[idx * 2], source_raw[idx * 2 + 1]]),
                    destination_tile: u16::from_le_bytes([
                        dest_raw[idx * 2],
                        dest_raw[idx * 2 + 1],
                    ]),
                };
                if record.validate().is_ok() {
                    records.push(record);
                }
            }
        }
        return Ok((
            OverworldSilentEventTable { records },
            SmwUsV1OverworldSilentEventStorage::Grouped {
                helper_offset,
                offsets_ptr,
                flags_ptr,
                source_ptr,
                dest_ptr,
                group_count,
            },
        ));
    }

    // Legacy flat parallel-array format ($004B6E90).
    let count = usize::from(image.read(off(SMW_US_V1_SILENT_EVENT_LEGACY_COUNT), 1)?[0]) + 1;
    let event_ptr = snes_to_pc(
        mapper,
        read_snes24(image.read(off(SMW_US_V1_SILENT_EVENT_LEGACY_EVENT_PTR), 3)?),
    )?;
    let flags_ptr = snes_to_pc(
        mapper,
        read_snes24(image.read(off(SMW_US_V1_SILENT_EVENT_LEGACY_FLAGS_PTR), 3)?),
    )?;
    let source_ptr = snes_to_pc(
        mapper,
        read_snes24(image.read(off(SMW_US_V1_SILENT_EVENT_LEGACY_SOURCE_PTR), 3)?),
    )?;
    let dest_ptr = snes_to_pc(
        mapper,
        read_snes24(image.read(off(SMW_US_V1_SILENT_EVENT_LEGACY_DEST_PTR), 3)?),
    )?;

    let event_raw = image.read(event_ptr, count)?;
    let flags_raw = image.read(flags_ptr, count)?;
    let source_raw = image.read(source_ptr, count * 2)?;
    let dest_raw = image.read(dest_ptr, count * 2)?;

    let mut records = Vec::new();
    // Legacy loader iterates from `count - 1` down to `0` (`004B6F85..004B7026`).
    for idx in (0..count).rev() {
        let ev = event_raw[idx];
        if ev == 0xff {
            continue;
        }
        let record = OverworldSilentEventRecord {
            event_index: ev,
            flags: flags_raw[idx],
            source_tile: u16::from_le_bytes([source_raw[idx * 2], source_raw[idx * 2 + 1]]),
            destination_tile: u16::from_le_bytes([dest_raw[idx * 2], dest_raw[idx * 2 + 1]]),
        };
        if record.validate().is_ok() {
            records.push(record);
        }
    }
    Ok((
        OverworldSilentEventTable { records },
        SmwUsV1OverworldSilentEventStorage::Legacy {
            count,
            event_ptr,
            flags_ptr,
            source_ptr,
            dest_ptr,
        },
    ))
}

fn reclaim_if_rats(raw: &mut [u8], payload_ptr: usize) {
    if payload_ptr >= HEADER_LEN
        && let Ok(block) = parse_at(raw, payload_ptr - HEADER_LEN)
    {
        raw[block.full_range()].fill(0x00);
    }
}

fn diff_rom_writes(before: &[u8], after: &[u8]) -> Vec<RomWrite> {
    let mut writes = Vec::new();
    let len = before.len().min(after.len());
    let mut i = 0;
    while i < len {
        if before[i] == after[i] {
            i += 1;
            continue;
        }
        let start = i;
        while i < len && before[i] != after[i] {
            i += 1;
        }
        writes.push(RomWrite {
            offset: start,
            bytes: after[start..i].to_vec(),
        });
    }
    writes
}

/// Saves overworld silent events atomically, preserving Legacy or upgrading/updating Grouped storage.
pub fn save_smw_us_v1_overworld_silent_events_for_mapper(
    project: &mut Project,
    mapper: Mapper,
    table: &OverworldSilentEventTable,
    upgrade_to_grouped: bool,
    checksum_field: usize,
) -> Result<bool, OverworldSilentEventError> {
    for record in &table.records {
        record.validate()?;
    }
    if table.records.len() > MAX_GROUPED_RECORDS {
        return Err(OverworldSilentEventError::TooManyRecords(
            table.records.len(),
        ));
    }

    let off = |lorom: usize| mapper_rom_offset(mapper, lorom);
    let is_grouped_installed = project
        .rom
        .read(off(SMW_US_V1_SILENT_EVENT_GROUPED_HOOK_1), 1)?[0]
        == 0x22;
    let existing = if is_grouped_installed {
        Some(load_smw_us_v1_overworld_silent_events_for_mapper(&project.rom, mapper)?.1)
    } else {
        load_smw_us_v1_overworld_silent_events_for_mapper(&project.rom, mapper)
            .ok()
            .map(|(_, storage)| storage)
    };
    let use_grouped =
        upgrade_to_grouped || is_grouped_installed || table.records.len() > MAX_LEGACY_RECORDS;

    let mut raw = project.rom.logical_bytes().to_vec();
    let policy = free_space_policy_for_mapper(mapper, raw.len());

    if !use_grouped {
        if let Some(SmwUsV1OverworldSilentEventStorage::Legacy {
            event_ptr,
            flags_ptr,
            source_ptr,
            dest_ptr,
            ..
        }) = existing
        {
            reclaim_if_rats(&mut raw, event_ptr);
            reclaim_if_rats(&mut raw, flags_ptr);
            reclaim_if_rats(&mut raw, source_ptr);
            reclaim_if_rats(&mut raw, dest_ptr);
        }

        let (events, flags, sources, dests): (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) =
            if table.records.is_empty() {
                (vec![0xff], vec![0x00], vec![0x00, 0x00], vec![0x00, 0x00])
            } else {
                // Reverse order matches CommitLegacyMap16RemapRecords ($004B7080).
                let n = table.records.len();
                let mut ev = Vec::with_capacity(n);
                let mut fl = Vec::with_capacity(n);
                let mut src = Vec::with_capacity(n * 2);
                let mut dst = Vec::with_capacity(n * 2);
                for record in table.records.iter().rev() {
                    ev.push(record.event_index);
                    fl.push(record.flags);
                    src.extend_from_slice(&record.source_tile.to_le_bytes());
                    dst.extend_from_slice(&record.destination_tile.to_le_bytes());
                }
                (ev, fl, src, dst)
            };
        let count_minus_1 = (events.len() - 1) as u8;
        let (b_ev, b_fl, b_src, b_dst) = {
            let mut allocator = FreeSpaceAllocator::new(&mut raw, policy);
            let b_ev = allocator.allocate(&events)?;
            let b_fl = allocator.allocate(&flags)?;
            let b_src = allocator.allocate(&sources)?;
            let b_dst = allocator.allocate(&dests)?;
            (b_ev, b_fl, b_src, b_dst)
        };
        let ptr_writes = [
            (
                off(SMW_US_V1_SILENT_EVENT_LEGACY_EVENT_PTR),
                pc_to_snes(mapper, b_ev.payload.start)?,
            ),
            (
                off(SMW_US_V1_SILENT_EVENT_LEGACY_FLAGS_PTR),
                pc_to_snes(mapper, b_fl.payload.start)?,
            ),
            (
                off(SMW_US_V1_SILENT_EVENT_LEGACY_SOURCE_PTR),
                pc_to_snes(mapper, b_src.payload.start)?,
            ),
            (
                off(SMW_US_V1_SILENT_EVENT_LEGACY_DEST_PTR),
                pc_to_snes(mapper, b_dst.payload.start)?,
            ),
        ];
        for (ptr_off, snes_addr) in ptr_writes {
            write_snes24(&mut raw[ptr_off..ptr_off + 3], snes_addr);
        }
        raw[off(SMW_US_V1_SILENT_EVENT_LEGACY_COUNT)] = count_minus_1;
    } else {
        // Grouped format: reclaim old RATS arrays (or old legacy RATS arrays on upgrade).
        let (helper_offset, group_count) = match existing {
            Some(SmwUsV1OverworldSilentEventStorage::Grouped {
                helper_offset,
                offsets_ptr,
                flags_ptr,
                source_ptr,
                dest_ptr,
                group_count,
            }) => {
                reclaim_if_rats(&mut raw, offsets_ptr);
                reclaim_if_rats(&mut raw, flags_ptr);
                reclaim_if_rats(&mut raw, source_ptr);
                reclaim_if_rats(&mut raw, dest_ptr);
                (helper_offset, group_count.max(DEFAULT_GROUP_COUNT).min(255))
            }
            other => {
                if let Some(SmwUsV1OverworldSilentEventStorage::Legacy {
                    event_ptr,
                    flags_ptr,
                    source_ptr,
                    dest_ptr,
                    ..
                }) = other
                {
                    reclaim_if_rats(&mut raw, event_ptr);
                    reclaim_if_rats(&mut raw, flags_ptr);
                    reclaim_if_rats(&mut raw, source_ptr);
                    reclaim_if_rats(&mut raw, dest_ptr);
                }

                // Install the `$A0`-byte Grouped helper runtime (`$004B4380`).
                let helper_block = {
                    let mut allocator = FreeSpaceAllocator::new(&mut raw, policy.clone());
                    allocator.allocate(&GROUPED_HELPER_TEMPLATE)?
                };
                let helper_pc = helper_block.payload.start;
                let helper_snes = pc_to_snes(mapper, helper_pc)?;
                let entry2_snes = pc_to_snes(mapper, helper_pc + 0x70)?;
                let bitmask_snes = pc_to_snes(mapper, helper_pc + 0x8f)?;
                let low16 =
                    (pc_to_snes(mapper, off(GROUPED_RELOC_LOW16_TARGET))? as u16).to_le_bytes();
                let snes24 = pc_to_snes(mapper, off(GROUPED_RELOC_SNES24_TARGET))?;
                let iram_1f02 = remap_sa1_iram(mapper, 0x1f02);

                raw[helper_pc + 0x4a] = low16[0];
                raw[helper_pc + 0x4b] = low16[1];
                write_snes24(&mut raw[helper_pc + 0x4d..helper_pc + 0x50], snes24);
                write_snes24(&mut raw[helper_pc + 0x87..helper_pc + 0x8a], helper_snes);
                write_snes24(&mut raw[helper_pc + 0x7f..helper_pc + 0x82], bitmask_snes);
                raw[helper_pc + 0x7c] = iram_1f02[0];
                raw[helper_pc + 0x7d] = iram_1f02[1];
                if matches!(mapper, Mapper::Sa1) {
                    // SA-1 bank remap for $7E/$7F -> $40/$41 ($00442100).
                    raw[helper_pc + 0x5b] = 0x40;
                    raw[helper_pc + 0x61] = 0x41;
                }

                let hook1_off = off(SMW_US_V1_SILENT_EVENT_GROUPED_HOOK_1);
                raw[hook1_off] = 0x22;
                write_snes24(&mut raw[hook1_off + 1..hook1_off + 4], helper_snes);
                raw[hook1_off + 4] = 0xea;

                let hook2_off = off(SMW_US_V1_SILENT_EVENT_GROUPED_HOOK_2);
                raw[hook2_off] = 0x22;
                write_snes24(&mut raw[hook2_off + 1..hook2_off + 4], entry2_snes);
                (helper_pc, DEFAULT_GROUP_COUNT)
            }
        };

        // Group records by event_index `0..group_count`.
        let mut offsets_bytes = Vec::with_capacity((group_count + 1) * 2);
        let mut flags_bytes = Vec::with_capacity(table.records.len().max(1));
        let mut source_bytes = Vec::with_capacity(table.records.len().max(1) * 2);
        let mut dest_bytes = Vec::with_capacity(table.records.len().max(1) * 2);
        let mut cursor = 0usize;
        for group in 0..group_count {
            offsets_bytes.extend_from_slice(&((cursor * 2) as u16).to_le_bytes());
            for record in &table.records {
                if usize::from(record.event_index) == group {
                    flags_bytes.push(record.flags);
                    source_bytes.extend_from_slice(&record.source_tile.to_le_bytes());
                    dest_bytes.extend_from_slice(&record.destination_tile.to_le_bytes());
                    cursor += 1;
                }
            }
        }
        offsets_bytes.extend_from_slice(&((cursor * 2) as u16).to_le_bytes());
        // RATS payloads must be non-empty (`>= 1` byte); pad empty arrays with 1 zero byte (unused since cursor == 0).
        if flags_bytes.is_empty() {
            flags_bytes.push(0);
            source_bytes.extend_from_slice(&[0, 0]);
            dest_bytes.extend_from_slice(&[0, 0]);
        }

        let (b_off, b_fl, b_src, b_dst) = {
            let mut allocator = FreeSpaceAllocator::new(&mut raw, policy);
            let b_off = allocator.allocate(&offsets_bytes)?;
            let b_fl = allocator.allocate(&flags_bytes)?;
            let b_src = allocator.allocate(&source_bytes)?;
            let b_dst = allocator.allocate(&dest_bytes)?;
            (b_off, b_fl, b_src, b_dst)
        };
        let helper_ptrs = [
            (
                helper_offset + 0x0d,
                pc_to_snes(mapper, b_off.payload.start)?,
            ),
            (
                helper_offset + 0x34,
                pc_to_snes(mapper, b_fl.payload.start)?,
            ),
            (
                helper_offset + 0x22,
                pc_to_snes(mapper, b_src.payload.start)?,
            ),
            (
                helper_offset + 0x28,
                pc_to_snes(mapper, b_dst.payload.start)?,
            ),
        ];
        for (ptr_off, snes_addr) in helper_ptrs {
            write_snes24(&mut raw[ptr_off..ptr_off + 3], snes_addr);
        }
    }

    let checksum = compute_snes_checksum(&raw, checksum_field)?;
    raw[checksum_field..checksum_field + 4].copy_from_slice(&checksum.encoded());
    let writes = diff_rom_writes(project.rom.logical_bytes(), &raw);
    Ok(project.apply_writes("save overworld silent events", &writes)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SMW_US_V1_CHECKSUM_FIELD;

    fn synthetic_legacy_rom(mapper: Mapper) -> RomImage {
        let len = if mapper == Mapper::ExLoRom {
            0x50_0000
        } else {
            0x10_0000
        };
        let mut bytes = vec![0x00; len];
        let off = |lorom: usize| mapper_rom_offset(mapper, lorom);
        // Place a 2-entry vanilla legacy table in bank $04 area (untagged).
        let base = off(0x02_7000);
        // Stored in reverse order: index 1 is read first, index 0 second.
        bytes[base..base + 2].copy_from_slice(&[0x05, 0x02]); // events
        bytes[base + 0x10..base + 0x12].copy_from_slice(&[0x01, 0x00]); // flags
        bytes[base + 0x20..base + 0x24].copy_from_slice(&[0x34, 0x12, 0x78, 0x00]); // sources
        bytes[base + 0x30..base + 0x34].copy_from_slice(&[0x00, 0x04, 0x42, 0x01]); // dests

        bytes[off(SMW_US_V1_SILENT_EVENT_LEGACY_COUNT)] = 1; // count - 1 = 1 -> 2 entries
        write_snes24(
            &mut bytes[off(SMW_US_V1_SILENT_EVENT_LEGACY_EVENT_PTR)..],
            pc_to_snes(mapper, base).unwrap(),
        );
        write_snes24(
            &mut bytes[off(SMW_US_V1_SILENT_EVENT_LEGACY_FLAGS_PTR)..],
            pc_to_snes(mapper, base + 0x10).unwrap(),
        );
        write_snes24(
            &mut bytes[off(SMW_US_V1_SILENT_EVENT_LEGACY_SOURCE_PTR)..],
            pc_to_snes(mapper, base + 0x20).unwrap(),
        );
        write_snes24(
            &mut bytes[off(SMW_US_V1_SILENT_EVENT_LEGACY_DEST_PTR)..],
            pc_to_snes(mapper, base + 0x30).unwrap(),
        );
        RomImage::from_bytes(bytes).unwrap()
    }

    #[test]
    fn silent_events_load_legacy_save_legacy_upgrade_grouped_and_undo() {
        for mapper in [Mapper::LoRom, Mapper::ExLoRom, Mapper::Sa1] {
            let rom = synthetic_legacy_rom(mapper);
            let original = rom.logical_bytes().to_vec();
            let checksum_field = if mapper == Mapper::ExLoRom {
                0x40_7fdc
            } else {
                SMW_US_V1_CHECKSUM_FIELD
            };
            let mut project = Project::new(rom);
            let (loaded, storage) =
                load_smw_us_v1_overworld_silent_events_for_mapper(&project.rom, mapper).unwrap();
            assert!(matches!(
                storage,
                SmwUsV1OverworldSilentEventStorage::Legacy { count: 2, .. }
            ));
            assert_eq!(
                loaded.records,
                vec![
                    OverworldSilentEventRecord {
                        event_index: 0x02,
                        flags: 0x00,
                        source_tile: 0x0078,
                        destination_tile: 0x0142,
                    },
                    OverworldSilentEventRecord {
                        event_index: 0x05,
                        flags: 0x01,
                        source_tile: 0x1234,
                        destination_tile: 0x0400,
                    },
                ]
            );

            // Edit in Legacy mode and reopen.
            let mut edited = loaded.clone();
            edited.records.push(OverworldSilentEventRecord {
                event_index: 0x09,
                flags: 0x00,
                source_tile: 0x0055,
                destination_tile: 0x0010,
            });
            save_smw_us_v1_overworld_silent_events_for_mapper(
                &mut project,
                mapper,
                &edited,
                false,
                checksum_field,
            )
            .unwrap();
            let (reopened_legacy, storage) =
                load_smw_us_v1_overworld_silent_events_for_mapper(&project.rom, mapper).unwrap();
            assert!(matches!(
                storage,
                SmwUsV1OverworldSilentEventStorage::Legacy { count: 3, .. }
            ));
            assert_eq!(reopened_legacy, edited);

            // Upgrade to Grouped mode and reopen.
            save_smw_us_v1_overworld_silent_events_for_mapper(
                &mut project,
                mapper,
                &edited,
                true,
                checksum_field,
            )
            .unwrap();
            let (reopened_grouped, storage) =
                load_smw_us_v1_overworld_silent_events_for_mapper(&project.rom, mapper).unwrap();
            assert!(matches!(
                storage,
                SmwUsV1OverworldSilentEventStorage::Grouped { .. }
            ));
            assert_eq!(reopened_grouped, edited);

            // Update Grouped records again.
            let mut updated = edited.clone();
            updated.records.push(OverworldSilentEventRecord {
                event_index: 0x02,
                flags: 0x00,
                source_tile: 0x0099,
                destination_tile: 0x0200,
            });
            save_smw_us_v1_overworld_silent_events_for_mapper(
                &mut project,
                mapper,
                &updated,
                false,
                checksum_field,
            )
            .unwrap();
            let (reopened_updated, _) =
                load_smw_us_v1_overworld_silent_events_for_mapper(&project.rom, mapper).unwrap();
            // Grouped format sorts by event_index ascending.
            assert_eq!(reopened_updated.records.len(), 4);
            assert_eq!(reopened_updated.records[0].event_index, 0x02);
            assert_eq!(reopened_updated.records[1].event_index, 0x02);
            assert_eq!(reopened_updated.records[2].event_index, 0x05);
            assert_eq!(reopened_updated.records[3].event_index, 0x09);

            // Undo all 3 commits -> byte-exact original.
            assert!(project.undo().unwrap());
            assert!(project.undo().unwrap());
            assert!(project.undo().unwrap());
            assert_eq!(project.rom.logical_bytes(), original.as_slice());
        }
    }
}
