//! Authenticated SMW US revision-0 Layer 2 Overworld Event Tiles, Event Range Groups, and
//! Layer 1 Event-Reveal Substitution Rules.
//!
//! Recovered directly from Lunar Magic 3.63:
//! - Layer 2 Event Tile buffer (`DAT_00d98d98`): `$004B6220` (`LoadExpandedMap16ActsLikeTable`) /
//!   `$004B63C0` (`CommitExpandedMap16ActsLikeTable`)
//! - Layer 2 Event Range Groups: `$004B6750` (`LoadMap16RemapRangeGroups`) /
//!   `$004B6980` (`CommitMap16RemapRangeGroups`) / `$004B6C50` (`ReleaseMap16RemapRangeAllocations`)
//! - Layer 2 6×6 / 2×2 seam-aware placement: `$00559A50` (`ApplyMultiCellOverworldEventTile`)
//! - Layer 1 reveal & special-event substitution tables: `$004B83B0` (`LoadOverworldEventRevealTables`) /
//!   `$00559C00` (`BuildOverworldEventTileRenderState`)

use lm_codec::{CodecError, decode_lz2_prefix, decode_lz3_prefix, encode_lz2, encode_lz3};
use lm_overworld::OverworldLayer;
use lm_project::{Project, RomWrite, TransactionError};
use lm_rats::{AllocationError, AllocationPolicy, FreeSpaceAllocator, HEADER_LEN, parse_at};
use lm_rom::{Mapper, RomError, RomImage, compute_snes_checksum, pc_to_snes, snes_to_pc};
use std::fmt;

/// Maximum number of 16-bit SNES tilemap words in the Layer 2 Event Tile buffer (`0x4000`).
pub const OVERWORLD_L2_EVENT_TILE_BUFFER_WORDS: usize = 0x4000;
/// Sentinel value for unused/blank Layer 2 event tiles (`0xFC7A`).
pub const OVERWORLD_L2_EVENT_TILE_BLANK: u16 = 0xfc7a;
/// Alignment quantum for the 6×6 vs 2×2 split threshold (`8 * 36 = 0x120`).
pub const OVERWORLD_L2_EVENT_SPLIT_ALIGNMENT: u16 = 0x0120;
/// Maximum number of Layer 2 event placements across all events (`0x2000`).
pub const OVERWORLD_L2_EVENT_MAX_PLACEMENTS: usize = 0x2000;
/// Vanilla event group count (`0x78` = 120 events); `<= 120` uses the fixed offsets table.
pub const OVERWORLD_L2_EVENT_VANILLA_GROUPS: usize = 0x78;
/// Maximum expanded event group count (`0xFF` = 255 events).
pub const OVERWORLD_L2_EVENT_MAX_GROUPS: usize = 0xff;

// Layer 2 Event Tile buffer pointer offsets (SMW US v1 headerless logical PC; ExLoROM +0x400000).
pub const SMW_US_V1_L2_EVENT_TILES_HIGH_LOW_WORD: usize = 0x02_5d45; // +0x1DC
pub const SMW_US_V1_L2_EVENT_TILES_HIGH_BANK: usize = 0x02_5d4a; // +0x1E0
pub const SMW_US_V1_L2_EVENT_TILES_LOW_LOW_WORD: usize = 0x02_64bb; // +0x1E4
pub const SMW_US_V1_L2_EVENT_TILES_LOW_BANK: usize = 0x02_64b0; // +0x1E8
pub const SMW_US_V1_L2_EVENT_TILES_LOW_SNES24: usize = 0x02_6cf5; // +0x238
pub const SMW_US_V1_L2_EVENT_SPLIT_THRESHOLD_SITES: [usize; 4] = [
    0x02_64c0, // +0x228
    0x02_6745, // +0x22C
    0x02_6ad8, // +0x230
    0x02_6e5e, // +0x234
];

// Layer 2 Event Range Groups pointer offsets (SMW US v1 headerless logical PC).
pub const SMW_US_V1_L2_EVENT_OFFSETS_PTR_1: usize = 0x02_6471; // +0x1EC (+7 = table+2)
pub const SMW_US_V1_L2_EVENT_OFFSETS_PTR_2: usize = 0x02_66de; // +0x1F0 (+7 = table+2)
pub const SMW_US_V1_L2_EVENT_OFFSETS_FIXED: usize = 0x02_6359; // +0x23C (when <= 120 groups)
pub const SMW_US_V1_L2_EVENT_RECORDS_PTR_PAIRS: [(usize, usize); 3] = [
    (0x02_649f, 0x02_64a4), // +0x1F4, +0x1F8
    (0x02_6709, 0x02_6710), // +0x1FC, +0x200
    (0x02_6e5a, 0x02_6e3f), // +0x204, +0x208
];
pub const SMW_US_V1_L2_EVENT_GROUP_COUNT_SITES: [usize; 2] = [
    0x02_5caa, // +0x20C
    0x02_5859, // +0x210
];

// Layer 1 event reveal & special-event substitution pointer offsets (from $004B83B0).
pub const SMW_US_V1_L1_REVEAL_SOURCE_TILES_PTR: usize = 0x02_5a84; // +0x428 (22 bytes)
pub const SMW_US_V1_L1_REVEAL_DEST_TILES_PTR: usize = 0x02_5a90; // +0x42C (22 bytes)
pub const SMW_US_V1_L1_SPECIAL_TRIGGERS_PTR: usize = 0x02_667c; // +0x438 (24 bytes)
pub const SMW_US_V1_L1_SPECIAL_SOURCE_TILES_PTR: usize = 0x02_66a8; // +0x43C (5 bytes)
pub const SMW_US_V1_L1_SPECIAL_DEST_BOTTOM_PTR: usize = 0x02_66cd; // +0x440 (5 bytes)
pub const SMW_US_V1_L1_SPECIAL_DEST_TOP_PTR: usize = 0x02_66bd; // +0x444 (5 bytes)

/// Full `$4000`-word Layer 2 Event Tile buffer (`6×6` tiles below `split_threshold`, `2×2` above).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OverworldLayer2EventTileBuffer {
    pub tiles: Vec<u16>,
    /// Word offset separating 6×6 blocks (`< split_threshold`) from 2×2 blocks (`>= split_threshold`).
    pub split_threshold: u16,
}

impl Default for OverworldLayer2EventTileBuffer {
    fn default() -> Self {
        Self {
            tiles: vec![OVERWORLD_L2_EVENT_TILE_BLANK; OVERWORLD_L2_EVENT_TILE_BUFFER_WORDS],
            split_threshold: 0x1680,
        }
    }
}

impl OverworldLayer2EventTileBuffer {
    /// Returns `6` for a 6×6 block or `2` for a 2×2 block (`ApplyMultiCellOverworldEventTile`).
    #[must_use]
    pub const fn block_dimension(&self, source_offset: u16) -> usize {
        if source_offset < self.split_threshold {
            6
        } else {
            2
        }
    }

    /// Number of 6×6 event tile blocks before `split_threshold`.
    #[must_use]
    pub const fn block_count_6x6(&self) -> usize {
        (self.split_threshold as usize) / 36
    }

    /// Number of 2×2 event tile blocks at or after `split_threshold`.
    #[must_use]
    pub const fn block_count_2x2(&self) -> usize {
        OVERWORLD_L2_EVENT_TILE_BUFFER_WORDS.saturating_sub(self.split_threshold as usize) / 4
    }

    /// Normalizes a split threshold identically to `LoadAllOverworldEditorData` (`$004BF432`).
    #[must_use]
    pub const fn align_split_threshold(raw: u16) -> u16 {
        let clamped = if raw > 0x4000 { 0x4000 } else { raw };
        let rem = clamped % OVERWORLD_L2_EVENT_SPLIT_ALIGNMENT;
        if rem == 0 {
            clamped
        } else {
            let aligned = clamped - rem + OVERWORLD_L2_EVENT_SPLIT_ALIGNMENT;
            if aligned > 0x4000 { 0x4000 } else { aligned }
        }
    }
}

/// One Layer 2 event tile placement `(source_offset, dest_offset)` within an overworld event.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OverworldLayer2EventPlacement {
    /// Index (`0..0x4000`) into `OverworldLayer2EventTileBuffer::tiles`.
    pub source_offset: u16,
    /// Doubled Layer 2 storage offset (`0..0x4000`, even).
    pub dest_offset: u16,
}

impl OverworldLayer2EventPlacement {
    pub fn validate(&self) -> Result<(), OverworldLayer2EventsError> {
        if self.source_offset >= 0x4000 || self.dest_offset >= 0x4000 {
            return Err(OverworldLayer2EventsError::PlacementOutOfRange {
                source_offset: self.source_offset,
                dest_offset: self.dest_offset,
            });
        }
        Ok(())
    }
}

/// Per-event lists of Layer 2 event tile placements (`0..group_count`, vanilla 120, max 255).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OverworldLayer2EventGroups {
    pub events: Vec<Vec<OverworldLayer2EventPlacement>>,
}

impl Default for OverworldLayer2EventGroups {
    fn default() -> Self {
        Self {
            events: vec![Vec::new(); OVERWORLD_L2_EVENT_VANILLA_GROUPS],
        }
    }
}

impl OverworldLayer2EventGroups {
    #[must_use]
    pub fn total_placements(&self) -> usize {
        self.events.iter().map(Vec::len).sum()
    }
}

/// ROM-backed Layer 1 tile substitution rules for main event reveals and special events (`$004B83B0`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OverworldEventRevealTileRules {
    pub reveal_source_tiles: [u8; 22],
    pub reveal_dest_tiles: [u8; 22],
    pub special_event_triggers: [u8; 24],
    pub special_source_tiles: [u8; 5],
    pub special_dest_bottom_tiles: [u8; 5],
    pub special_dest_top_tiles: [u8; 5],
}

#[derive(Debug)]
pub enum OverworldLayer2EventsError {
    Rom(RomError),
    Codec(CodecError),
    Transaction(TransactionError),
    Allocation(AllocationError),
    TooManyGroups(usize),
    TooManyPlacements(usize),
    PlacementOutOfRange {
        source_offset: u16,
        dest_offset: u16,
    },
    InvalidBufferLength(usize),
}

impl fmt::Display for OverworldLayer2EventsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rom(error) => write!(formatter, "ROM error: {error}"),
            Self::Codec(error) => write!(formatter, "codec error: {error}"),
            Self::Transaction(error) => write!(formatter, "transaction error: {error}"),
            Self::Allocation(error) => write!(formatter, "RATS allocation error: {error}"),
            Self::TooManyGroups(n) => {
                write!(
                    formatter,
                    "at most {OVERWORLD_L2_EVENT_MAX_GROUPS} event groups allowed (got {n})"
                )
            }
            Self::TooManyPlacements(n) => {
                write!(
                    formatter,
                    "at most {OVERWORLD_L2_EVENT_MAX_PLACEMENTS} Layer 2 event placements allowed (got {n})"
                )
            }
            Self::PlacementOutOfRange {
                source_offset,
                dest_offset,
            } => write!(
                formatter,
                "Layer 2 event placement out of range (src={source_offset:04X}, dst={dest_offset:04X})"
            ),
            Self::InvalidBufferLength(len) => write!(
                formatter,
                "Layer 2 event tile buffer must have {OVERWORLD_L2_EVENT_TILE_BUFFER_WORDS} words (got {len})"
            ),
        }
    }
}

impl std::error::Error for OverworldLayer2EventsError {}

impl From<RomError> for OverworldLayer2EventsError {
    fn from(value: RomError) -> Self {
        Self::Rom(value)
    }
}
impl From<CodecError> for OverworldLayer2EventsError {
    fn from(value: CodecError) -> Self {
        Self::Codec(value)
    }
}
impl From<TransactionError> for OverworldLayer2EventsError {
    fn from(value: TransactionError) -> Self {
        Self::Transaction(value)
    }
}
impl From<AllocationError> for OverworldLayer2EventsError {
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

fn read_packed_ptr(
    image: &RomImage,
    mapper: Mapper,
    low_word_off: usize,
    bank_off: usize,
) -> Result<usize, OverworldLayer2EventsError> {
    let low = image.read(low_word_off, 2)?;
    let bank = image.read(bank_off, 1)?[0];
    let snes = (u32::from(bank) << 16) | u32::from(u16::from_le_bytes([low[0], low[1]]));
    Ok(snes_to_pc(mapper, snes)?)
}

fn write_packed_ptr(raw: &mut [u8], low_word_off: usize, bank_off: usize, snes: u32) {
    let low = (snes as u16).to_le_bytes();
    raw[low_word_off] = low[0];
    raw[low_word_off + 1] = low[1];
    raw[bank_off] = ((snes >> 16) & 0xff) as u8;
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

/// Converts a 128×64 Layer 2 canvas tile `(x, y)` into Lunar Magic's doubled destination offset `< 0x4000`.
#[must_use]
pub fn layer2_canvas_to_dest_offset(x: usize, y: usize) -> Option<u16> {
    if x >= 128 || y >= 64 {
        return None;
    }
    let plane = x / 64;
    let lx = x % 64;
    let screen = (y / 32) * 2 + (lx / 32);
    let storage_index = plane * 0x1000 + screen * 0x400 + (y % 32) * 32 + (lx % 32);
    u16::try_from(storage_index * 2).ok()
}

/// Converts Lunar Magic's doubled Layer 2 destination offset `< 0x4000` into 128×64 canvas `(x, y)`.
#[must_use]
pub fn layer2_dest_offset_to_canvas(dest_offset: u16) -> Option<(usize, usize)> {
    if dest_offset >= 0x4000 {
        return None;
    }
    let storage_index = usize::from(dest_offset >> 1);
    let plane = storage_index / 0x1000;
    let rem = storage_index % 0x1000;
    let screen = rem / 0x400;
    let within = rem % 0x400;
    let x = plane * 64 + (screen % 2) * 32 + (within % 32);
    let y = (screen / 2) * 32 + (within / 32);
    Some((x, y))
}

/// Applies one 6×6 or 2×2 Layer 2 event tile placement onto a 128×64 `OverworldLayer` using
/// `ApplyMultiCellOverworldEventTile` (`$00559A50`) exact seam-aware stepping.
pub fn apply_layer2_event_tile(
    layer: &mut OverworldLayer,
    buffer: &OverworldLayer2EventTileBuffer,
    source_offset: u16,
    dest_offset: u16,
) {
    if layer.width != 128 || layer.height != 64 {
        return;
    }
    let dim = buffer.block_dimension(source_offset);
    let mut src = usize::from(source_offset);
    let mut row_dst = u32::from(dest_offset);
    for _ in 0..dim {
        let mut dst = row_dst;
        for _ in 0..dim {
            if src < buffer.tiles.len()
                && dst < 0x4000
                && let Some((x, y)) = layer2_dest_offset_to_canvas(dst as u16)
            {
                let word = buffer.tiles[src];
                if word != OVERWORLD_L2_EVENT_TILE_BLANK {
                    layer.tiles[y * 128 + x] = word;
                }
            }
            src += 1;
            let next = dst + 2;
            dst = if (next & 0x3f) == 0 {
                ((dst + 1) & 0xffc0) + 0x800
            } else {
                next
            };
        }
        let next_row = row_dst + 0x40;
        row_dst = if (next_row & 0x7c0) == 0 {
            (row_dst & 0xf83f) + 0x1000
        } else {
            next_row
        };
    }
}

/// Loads the Layer 2 Event Tile buffer (`$004B6220`) and its 6×6/2×2 split threshold (`$004BF403`).
pub fn load_smw_us_v1_overworld_layer2_event_tiles_for_mapper(
    image: &RomImage,
    mapper: Mapper,
) -> Result<OverworldLayer2EventTileBuffer, OverworldLayer2EventsError> {
    let off = |lorom: usize| mapper_rom_offset(mapper, lorom);
    let high_pc = read_packed_ptr(
        image,
        mapper,
        off(SMW_US_V1_L2_EVENT_TILES_HIGH_LOW_WORD),
        off(SMW_US_V1_L2_EVENT_TILES_HIGH_BANK),
    )?;
    let low_pc = read_packed_ptr(
        image,
        mapper,
        off(SMW_US_V1_L2_EVENT_TILES_LOW_LOW_WORD),
        off(SMW_US_V1_L2_EVENT_TILES_LOW_BANK),
    )?;
    let bytes = image.logical_bytes();
    let stream_end = high_pc.saturating_add(0x8000).min(bytes.len());
    if high_pc >= bytes.len() {
        return Err(RomError::RangeOutOfBounds {
            offset: high_pc,
            len: 1,
            image_len: bytes.len(),
        }
        .into());
    }
    let high_stream = &bytes[high_pc..stream_end];
    // Detect LZ3 vs LZ2 from Lunar Magic's ROM metadata nibble (or fall back to LZ2/LZ3).
    let prefer_lz3 = matches!(
        crate::detect_smw_us_v1_graphics_compression_mode(image),
        Ok(crate::SmwUsV1GraphicsCompressionMode::Lz3)
    );
    let decoded_high = if prefer_lz3 {
        decode_lz3_prefix(high_stream, OVERWORLD_L2_EVENT_TILE_BUFFER_WORDS)
            .map(|d| d.bytes)
            .or_else(|_| {
                decode_lz2_prefix(high_stream, OVERWORLD_L2_EVENT_TILE_BUFFER_WORDS)
                    .map(|d| d.bytes)
            })?
    } else {
        decode_lz2_prefix(high_stream, OVERWORLD_L2_EVENT_TILE_BUFFER_WORDS)
            .map(|d| d.bytes)
            .or_else(|_| {
                decode_lz3_prefix(high_stream, OVERWORLD_L2_EVENT_TILE_BUFFER_WORDS)
                    .map(|d| d.bytes)
            })?
    };
    let count = decoded_high.len().min(OVERWORLD_L2_EVENT_TILE_BUFFER_WORDS);
    let low_bytes = image.read(low_pc, count)?;
    let mut tiles = vec![OVERWORLD_L2_EVENT_TILE_BLANK; OVERWORLD_L2_EVENT_TILE_BUFFER_WORDS];
    for i in 0..count {
        tiles[i] = u16::from_le_bytes([low_bytes[i], decoded_high[i]]);
    }
    // Vanilla normalization ($004B6376): if event tilemap loader marker != 0xA2, 0x0CBA -> 0xFC7A.
    if image.read(off(crate::SMW_US_V1_EVENT_TILEMAP_LOADER_MARKER), 1)?[0] != 0xa2 {
        for word in &mut tiles[..count] {
            if *word == 0x0cba {
                *word = OVERWORLD_L2_EVENT_TILE_BLANK;
            }
        }
    }
    let threshold_bytes = image.read(off(SMW_US_V1_L2_EVENT_SPLIT_THRESHOLD_SITES[0]), 2)?;
    let split_threshold =
        OverworldLayer2EventTileBuffer::align_split_threshold(u16::from_le_bytes([
            threshold_bytes[0],
            threshold_bytes[1],
        ]));
    Ok(OverworldLayer2EventTileBuffer {
        tiles,
        split_threshold,
    })
}

/// Saves the Layer 2 Event Tile buffer (`$004B63C0`) and all four split-threshold sites atomically.
pub fn save_smw_us_v1_overworld_layer2_event_tiles_for_mapper(
    project: &mut Project,
    mapper: Mapper,
    buffer: &OverworldLayer2EventTileBuffer,
    use_lz3: bool,
    checksum_field: usize,
) -> Result<bool, OverworldLayer2EventsError> {
    if buffer.tiles.len() != OVERWORLD_L2_EVENT_TILE_BUFFER_WORDS {
        return Err(OverworldLayer2EventsError::InvalidBufferLength(
            buffer.tiles.len(),
        ));
    }
    let off = |lorom: usize| mapper_rom_offset(mapper, lorom);
    let mut raw = project.rom.logical_bytes().to_vec();

    // Reclaim previous RATS-owned low/high blocks if present.
    if let Ok(old_high) = read_packed_ptr(
        &project.rom,
        mapper,
        off(SMW_US_V1_L2_EVENT_TILES_HIGH_LOW_WORD),
        off(SMW_US_V1_L2_EVENT_TILES_HIGH_BANK),
    ) {
        reclaim_if_rats(&mut raw, old_high);
    }
    if let Ok(old_low) = read_packed_ptr(
        &project.rom,
        mapper,
        off(SMW_US_V1_L2_EVENT_TILES_LOW_LOW_WORD),
        off(SMW_US_V1_L2_EVENT_TILES_LOW_BANK),
    ) {
        reclaim_if_rats(&mut raw, old_low);
    }

    // Trim trailing 0xFC7A words down to minimum 0x10 ($004B63EE..$004B6413).
    let mut trimmed = OVERWORLD_L2_EVENT_TILE_BUFFER_WORDS;
    while trimmed > 0x10 && buffer.tiles[trimmed - 1] == OVERWORLD_L2_EVENT_TILE_BLANK {
        trimmed -= 1;
    }
    let mut low_bytes = Vec::with_capacity(trimmed);
    let mut high_bytes = Vec::with_capacity(trimmed);
    for &word in &buffer.tiles[..trimmed] {
        let le = word.to_le_bytes();
        low_bytes.push(le[0]);
        high_bytes.push(le[1]);
    }
    let compressed_high = if use_lz3 {
        encode_lz3(&high_bytes)
    } else {
        encode_lz2(&high_bytes)
    };

    let policy = free_space_policy_for_mapper(mapper, raw.len());
    let (low_block, high_block) = {
        let mut allocator = FreeSpaceAllocator::new(&mut raw, policy);
        let low_block = allocator.allocate(&low_bytes)?;
        let high_block = allocator.allocate(&compressed_high)?;
        (low_block, high_block)
    };
    let low_snes = pc_to_snes(mapper, low_block.payload.start)?;
    let high_snes = pc_to_snes(mapper, high_block.payload.start)?;

    write_packed_ptr(
        &mut raw,
        off(SMW_US_V1_L2_EVENT_TILES_LOW_LOW_WORD),
        off(SMW_US_V1_L2_EVENT_TILES_LOW_BANK),
        low_snes,
    );
    let low24_off = off(SMW_US_V1_L2_EVENT_TILES_LOW_SNES24);
    write_snes24(&mut raw[low24_off..low24_off + 3], low_snes);
    write_packed_ptr(
        &mut raw,
        off(SMW_US_V1_L2_EVENT_TILES_HIGH_LOW_WORD),
        off(SMW_US_V1_L2_EVENT_TILES_HIGH_BANK),
        high_snes,
    );
    let threshold =
        OverworldLayer2EventTileBuffer::align_split_threshold(buffer.split_threshold).to_le_bytes();
    for site in SMW_US_V1_L2_EVENT_SPLIT_THRESHOLD_SITES {
        let at = off(site);
        raw[at] = threshold[0];
        raw[at + 1] = threshold[1];
    }

    let checksum = compute_snes_checksum(&raw, checksum_field)?;
    raw[checksum_field..checksum_field + 4].copy_from_slice(&checksum.encoded());
    let writes = diff_rom_writes(project.rom.logical_bytes(), &raw);
    Ok(project.apply_writes("save overworld Layer 2 event tiles", &writes)?)
}

/// Loads per-event Layer 2 event tile placement groups (`$004B6750`).
pub fn load_smw_us_v1_overworld_layer2_event_groups_for_mapper(
    image: &RomImage,
    mapper: Mapper,
) -> Result<OverworldLayer2EventGroups, OverworldLayer2EventsError> {
    let off = |lorom: usize| mapper_rom_offset(mapper, lorom);
    let offsets_snes = read_snes24(image.read(off(SMW_US_V1_L2_EVENT_OFFSETS_PTR_1), 3)?);
    let offsets_pc = snes_to_pc(mapper, offsets_snes)?;
    let offsets_bytes_len = if offsets_pc >= HEADER_LEN
        && let Ok(block) = parse_at(image.logical_bytes(), offsets_pc - HEADER_LEN)
        && (2..=0x200).contains(&block.payload.len())
    {
        block.payload.len()
    } else if offsets_pc < mapper_rom_offset(mapper, 0x08_0000) {
        0xf2
    } else {
        0x200
    };
    let offsets_raw = image.read(offsets_pc, offsets_bytes_len)?;
    let group_count = (offsets_bytes_len / 2).saturating_sub(1);
    let mut offsets = Vec::with_capacity(group_count + 1);
    for chunk in offsets_raw.chunks_exact(2) {
        offsets.push(u16::from_le_bytes([chunk[0], chunk[1]]));
    }

    let records_snes = read_snes24(image.read(off(SMW_US_V1_L2_EVENT_RECORDS_PTR_PAIRS[0].0), 3)?);
    let records_pc = snes_to_pc(mapper, records_snes)?;
    let max_idx = offsets
        .iter()
        .copied()
        .filter(|&v| v <= OVERWORLD_L2_EVENT_MAX_PLACEMENTS as u16)
        .max()
        .unwrap_or(0) as usize;
    let records_raw = if max_idx == 0 {
        &[]
    } else {
        image.read(records_pc, max_idx * 4)?
    };

    let mut events = Vec::with_capacity(group_count);
    for group in 0..group_count {
        let start = usize::from(offsets[group]);
        let end = usize::from(offsets[group + 1]);
        let mut placements = Vec::new();
        if start <= end && end <= max_idx {
            for idx in start..end {
                let base = idx * 4;
                let placement = OverworldLayer2EventPlacement {
                    source_offset: u16::from_le_bytes([records_raw[base], records_raw[base + 1]]),
                    dest_offset: u16::from_le_bytes([records_raw[base + 2], records_raw[base + 3]]),
                };
                if placement.validate().is_ok() {
                    placements.push(placement);
                }
            }
        }
        events.push(placements);
    }
    Ok(OverworldLayer2EventGroups { events })
}

/// Saves per-event Layer 2 event tile placement groups (`$004B6980`) atomically.
pub fn save_smw_us_v1_overworld_layer2_event_groups_for_mapper(
    project: &mut Project,
    mapper: Mapper,
    groups: &OverworldLayer2EventGroups,
    checksum_field: usize,
) -> Result<bool, OverworldLayer2EventsError> {
    let group_count = groups.events.len();
    if group_count > OVERWORLD_L2_EVENT_MAX_GROUPS {
        return Err(OverworldLayer2EventsError::TooManyGroups(group_count));
    }
    let total = groups.total_placements();
    if total > OVERWORLD_L2_EVENT_MAX_PLACEMENTS {
        return Err(OverworldLayer2EventsError::TooManyPlacements(total));
    }
    for list in &groups.events {
        for placement in list {
            placement.validate()?;
        }
    }

    let off = |lorom: usize| mapper_rom_offset(mapper, lorom);
    let mut raw = project.rom.logical_bytes().to_vec();

    // Reclaim old RATS-owned offsets and records blocks if present ($004B6C50).
    if let Ok(old_off_slice) = project.rom.read(off(SMW_US_V1_L2_EVENT_OFFSETS_PTR_1), 3)
        && let Ok(old_off_pc) = snes_to_pc(mapper, read_snes24(old_off_slice))
    {
        reclaim_if_rats(&mut raw, old_off_pc);
    }
    if let Ok(old_rec_slice) = project
        .rom
        .read(off(SMW_US_V1_L2_EVENT_RECORDS_PTR_PAIRS[0].0), 3)
        && let Ok(old_rec_pc) = snes_to_pc(mapper, read_snes24(old_rec_slice))
    {
        reclaim_if_rats(&mut raw, old_rec_pc);
    }

    let mut offsets_bytes = Vec::with_capacity((group_count + 1) * 2);
    let mut records_bytes = Vec::with_capacity(total.max(1) * 4);
    let mut cursor = 0usize;
    offsets_bytes.extend_from_slice(&0u16.to_le_bytes());
    for list in &groups.events {
        for placement in list {
            records_bytes.extend_from_slice(&placement.source_offset.to_le_bytes());
            records_bytes.extend_from_slice(&placement.dest_offset.to_le_bytes());
            cursor += 1;
        }
        offsets_bytes.extend_from_slice(&(cursor as u16).to_le_bytes());
    }
    if records_bytes.is_empty() {
        records_bytes.extend_from_slice(&[0u8; 4]);
    }

    let policy = free_space_policy_for_mapper(mapper, raw.len());
    let offsets_pc = if group_count <= OVERWORLD_L2_EVENT_VANILLA_GROUPS {
        let fixed_pc = off(SMW_US_V1_L2_EVENT_OFFSETS_FIXED);
        raw[fixed_pc..fixed_pc + offsets_bytes.len()].copy_from_slice(&offsets_bytes);
        fixed_pc
    } else {
        let block = {
            let mut allocator = FreeSpaceAllocator::new(&mut raw, policy.clone());
            allocator.allocate(&offsets_bytes)?
        };
        block.payload.start
    };
    let records_block = {
        let mut allocator = FreeSpaceAllocator::new(&mut raw, policy);
        allocator.allocate(&records_bytes)?
    };

    let offsets_snes = pc_to_snes(mapper, offsets_pc)?;
    let offsets_plus2_snes = pc_to_snes(mapper, offsets_pc + 2)?;
    for ptr_site in [
        SMW_US_V1_L2_EVENT_OFFSETS_PTR_1,
        SMW_US_V1_L2_EVENT_OFFSETS_PTR_2,
    ] {
        let p = off(ptr_site);
        write_snes24(&mut raw[p..p + 3], offsets_snes);
        let p2 = off(ptr_site + 7);
        write_snes24(&mut raw[p2..p2 + 3], offsets_plus2_snes);
    }

    let records_snes = pc_to_snes(mapper, records_block.payload.start)?;
    let records_plus2_snes = pc_to_snes(mapper, records_block.payload.start + 2)?;
    for (src_site, dst_site) in SMW_US_V1_L2_EVENT_RECORDS_PTR_PAIRS {
        let ps = off(src_site);
        write_snes24(&mut raw[ps..ps + 3], records_snes);
        let pd = off(dst_site);
        write_snes24(&mut raw[pd..pd + 3], records_plus2_snes);
    }

    for count_site in SMW_US_V1_L2_EVENT_GROUP_COUNT_SITES {
        raw[off(count_site)] = group_count as u8;
    }

    let checksum = compute_snes_checksum(&raw, checksum_field)?;
    raw[checksum_field..checksum_field + 4].copy_from_slice(&checksum.encoded());
    let writes = diff_rom_writes(project.rom.logical_bytes(), &raw);
    Ok(project.apply_writes("save overworld Layer 2 event groups", &writes)?)
}

/// Loads the ROM's Layer 1 event-reveal & special-event tile substitution rules (`$004B83B0`).
pub fn load_smw_us_v1_overworld_event_reveal_rules_for_mapper(
    image: &RomImage,
    mapper: Mapper,
) -> Result<OverworldEventRevealTileRules, OverworldLayer2EventsError> {
    let off = |lorom: usize| mapper_rom_offset(mapper, lorom);
    let read_table =
        |ptr_lorom: usize, len: usize| -> Result<Vec<u8>, OverworldLayer2EventsError> {
            let ptr_snes = read_snes24(image.read(off(ptr_lorom), 3)?);
            let table_pc = snes_to_pc(mapper, ptr_snes)?;
            Ok(image.read(table_pc, len)?.to_vec())
        };
    let mut reveal_source_tiles = [0u8; 22];
    reveal_source_tiles.copy_from_slice(&read_table(SMW_US_V1_L1_REVEAL_SOURCE_TILES_PTR, 22)?);
    let mut reveal_dest_tiles = [0u8; 22];
    reveal_dest_tiles.copy_from_slice(&read_table(SMW_US_V1_L1_REVEAL_DEST_TILES_PTR, 22)?);
    let mut special_event_triggers = [0u8; 24];
    special_event_triggers.copy_from_slice(&read_table(SMW_US_V1_L1_SPECIAL_TRIGGERS_PTR, 24)?);
    let mut special_source_tiles = [0u8; 5];
    special_source_tiles.copy_from_slice(&read_table(SMW_US_V1_L1_SPECIAL_SOURCE_TILES_PTR, 5)?);
    let mut special_dest_bottom_tiles = [0u8; 5];
    special_dest_bottom_tiles
        .copy_from_slice(&read_table(SMW_US_V1_L1_SPECIAL_DEST_BOTTOM_PTR, 5)?);
    let mut special_dest_top_tiles = [0u8; 5];
    special_dest_top_tiles.copy_from_slice(&read_table(SMW_US_V1_L1_SPECIAL_DEST_TOP_PTR, 5)?);
    Ok(OverworldEventRevealTileRules {
        reveal_source_tiles,
        reveal_dest_tiles,
        special_event_triggers,
        special_source_tiles,
        special_dest_bottom_tiles,
        special_dest_top_tiles,
    })
}

fn layer1_cell_to_xy(cell: usize) -> Option<(usize, usize)> {
    if cell >= 0x800 {
        return None;
    }
    let plane = cell / 0x400;
    let rem = cell % 0x400;
    let screen = rem / 0x100;
    let within = rem % 0x100;
    let x = plane * 32 + (screen % 2) * 16 + (within % 16);
    let y = (screen / 2) * 16 + (within / 16);
    Some((x, y))
}

/// Applies Lunar Magic's exact Layer 1 main event reveal and special-event substitutions for one
/// passed event index (`BuildOverworldEventTileRenderState`, `$00559C00`).
pub fn apply_layer1_event_reveal_rules(
    layer1: &mut OverworldLayer,
    event_index: usize,
    rules: &OverworldEventRevealTileRules,
    main_reveal_source: Option<u16>,
    special_event_sources: Option<&[u16; 24]>,
) {
    if layer1.width != 64 || layer1.height != 32 {
        return;
    }
    // 1. Main event reveal substitution (22-entry source -> dest table, checked in reverse).
    if let Some(cell) = main_reveal_source.map(usize::from)
        && let Some((x, y)) = layer1_cell_to_xy(cell)
    {
        let cur = (layer1.tiles[y * 64 + x] & 0xff) as u8;
        for idx in (0..22).rev() {
            if cur == rules.reveal_source_tiles[idx] {
                layer1.tiles[y * 64 + x] =
                    (layer1.tiles[y * 64 + x] & 0xff00) | u16::from(rules.reveal_dest_tiles[idx]);
                break;
            }
        }
    }
    // 2. Special event substitution (24 entries; indices 3..5 replace a 2-tile-tall vertical pair).
    if let Some(sources) = special_event_sources {
        for special_idx in (0..24).rev() {
            if usize::from(rules.special_event_triggers[special_idx]) != event_index {
                continue;
            }
            let top_cell = usize::from(sources[special_idx]);
            let Some((tx, ty)) = layer1_cell_to_xy(top_cell) else {
                continue;
            };
            let cur = (layer1.tiles[ty * 64 + tx] & 0xff) as u8;
            for rule_idx in 0..5 {
                if cur != rules.special_source_tiles[rule_idx] {
                    continue;
                }
                let mut bottom_cell = top_cell;
                if rule_idx > 2 {
                    layer1.tiles[ty * 64 + tx] = (layer1.tiles[ty * 64 + tx] & 0xff00)
                        | u16::from(rules.special_dest_top_tiles[rule_idx]);
                    bottom_cell = top_cell + 0x10;
                    if (bottom_cell & 0xf0) == 0 {
                        bottom_cell = top_cell + 0x110;
                    }
                }
                if let Some((bx, by)) = layer1_cell_to_xy(bottom_cell) {
                    layer1.tiles[by * 64 + bx] = (layer1.tiles[by * 64 + bx] & 0xff00)
                        | u16::from(rules.special_dest_bottom_tiles[rule_idx]);
                }
                break;
            }
            break;
        }
    }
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
        let off = |lorom: usize| mapper_rom_offset(mapper, lorom);

        // Seed Layer 2 event tile buffer: 36 words (one 6x6 block) with LZ2-encoded high bytes.
        let low_base = off(0x02_7100);
        let high_base = off(0x02_7200);
        let mut low = vec![0u8; 36];
        let mut high = vec![0u8; 36];
        for i in 0..36 {
            let word = 0x1800u16 + i as u16;
            low[i] = (word & 0xff) as u8;
            high[i] = (word >> 8) as u8;
        }
        let encoded_high = encode_lz2(&high);
        bytes[low_base..low_base + low.len()].copy_from_slice(&low);
        bytes[high_base..high_base + encoded_high.len()].copy_from_slice(&encoded_high);
        let low_snes = pc_to_snes(mapper, low_base).unwrap();
        let high_snes = pc_to_snes(mapper, high_base).unwrap();
        write_packed_ptr(
            &mut bytes,
            off(SMW_US_V1_L2_EVENT_TILES_LOW_LOW_WORD),
            off(SMW_US_V1_L2_EVENT_TILES_LOW_BANK),
            low_snes,
        );
        write_packed_ptr(
            &mut bytes,
            off(SMW_US_V1_L2_EVENT_TILES_HIGH_LOW_WORD),
            off(SMW_US_V1_L2_EVENT_TILES_HIGH_BANK),
            high_snes,
        );
        for site in SMW_US_V1_L2_EVENT_SPLIT_THRESHOLD_SITES {
            let at = off(site);
            bytes[at..at + 2].copy_from_slice(&0x0120u16.to_le_bytes());
        }

        // Seed vanilla 120-group Layer 2 event offsets + 1 placement in event 0.
        let fixed_off = off(SMW_US_V1_L2_EVENT_OFFSETS_FIXED);
        let rec_base = off(0x02_7400);
        bytes[fixed_off..fixed_off + 2].copy_from_slice(&0u16.to_le_bytes());
        for g in 1..=OVERWORLD_L2_EVENT_VANILLA_GROUPS {
            bytes[fixed_off + g * 2..fixed_off + g * 2 + 2].copy_from_slice(&1u16.to_le_bytes());
        }
        let dest = layer2_canvas_to_dest_offset(4, 3).unwrap();
        bytes[rec_base..rec_base + 2].copy_from_slice(&0u16.to_le_bytes());
        bytes[rec_base + 2..rec_base + 4].copy_from_slice(&dest.to_le_bytes());
        let off_snes = pc_to_snes(mapper, fixed_off).unwrap();
        let rec_snes = pc_to_snes(mapper, rec_base).unwrap();
        write_snes24(
            &mut bytes[off(SMW_US_V1_L2_EVENT_OFFSETS_PTR_1)..],
            off_snes,
        );
        write_snes24(
            &mut bytes[off(SMW_US_V1_L2_EVENT_RECORDS_PTR_PAIRS[0].0)..],
            rec_snes,
        );
        RomImage::from_bytes(bytes).unwrap()
    }

    #[test]
    fn layer2_dest_offset_round_trips_every_128x64_cell() {
        for y in 0..64 {
            for x in 0..128 {
                let dest = layer2_canvas_to_dest_offset(x, y).unwrap();
                assert_eq!(dest & 1, 0);
                assert!(dest < 0x4000);
                assert_eq!(layer2_dest_offset_to_canvas(dest), Some((x, y)));
            }
        }
    }

    #[test]
    fn layer2_event_tiles_and_groups_round_trip_and_apply_across_mappers() {
        for mapper in [Mapper::LoRom, Mapper::ExLoRom, Mapper::Sa1] {
            let rom = synthetic_rom(mapper);
            let original = rom.logical_bytes().to_vec();
            let checksum_field = if mapper == Mapper::ExLoRom {
                0x40_7fdc
            } else {
                SMW_US_V1_CHECKSUM_FIELD
            };
            let mut project = Project::new(rom);
            let mut buffer =
                load_smw_us_v1_overworld_layer2_event_tiles_for_mapper(&project.rom, mapper)
                    .unwrap();
            assert_eq!(buffer.split_threshold, 0x0120);
            assert_eq!(buffer.tiles[0], 0x1800);
            assert_eq!(buffer.tiles[35], 0x1823);
            assert_eq!(buffer.tiles[36], OVERWORLD_L2_EVENT_TILE_BLANK);

            let mut groups =
                load_smw_us_v1_overworld_layer2_event_groups_for_mapper(&project.rom, mapper)
                    .unwrap();
            assert_eq!(groups.events.len(), 120);
            assert_eq!(groups.events[0].len(), 1);

            // Apply 6x6 placement onto a blank 128x64 Layer 2 map and verify seam-crossing works.
            let mut layer = OverworldLayer::new(128, 64, vec![0; 128 * 64]).unwrap();
            let seam_dest = layer2_canvas_to_dest_offset(30, 30).unwrap();
            apply_layer2_event_tile(&mut layer, &buffer, 0, seam_dest);
            assert_eq!(layer.tiles[30 * 128 + 30], 0x1800);
            assert_eq!(layer.tiles[35 * 128 + 35], 0x1823);

            // Edit buffer (add a 2x2 block at split_threshold = 0x0120) and add a placement to event 1.
            buffer.tiles[0x0120] = 0x2401;
            buffer.tiles[0x0121] = 0x2402;
            buffer.tiles[0x0122] = 0x2403;
            buffer.tiles[0x0123] = 0x2404;
            groups.events[1].push(OverworldLayer2EventPlacement {
                source_offset: 0x0120,
                dest_offset: layer2_canvas_to_dest_offset(70, 10).unwrap(),
            });

            save_smw_us_v1_overworld_layer2_event_tiles_for_mapper(
                &mut project,
                mapper,
                &buffer,
                false,
                checksum_field,
            )
            .unwrap();
            save_smw_us_v1_overworld_layer2_event_groups_for_mapper(
                &mut project,
                mapper,
                &groups,
                checksum_field,
            )
            .unwrap();

            let reopened_buf =
                load_smw_us_v1_overworld_layer2_event_tiles_for_mapper(&project.rom, mapper)
                    .unwrap();
            assert_eq!(reopened_buf, buffer);
            let reopened_groups =
                load_smw_us_v1_overworld_layer2_event_groups_for_mapper(&project.rom, mapper)
                    .unwrap();
            assert_eq!(reopened_groups, groups);

            // Undo both saves -> byte-exact original ROM.
            assert!(project.undo().unwrap());
            assert!(project.undo().unwrap());
            assert_eq!(project.rom.logical_bytes(), original.as_slice());
        }
    }
}
