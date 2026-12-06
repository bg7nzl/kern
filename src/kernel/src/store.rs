//! Microkernel Fixed-Size Power-of-Two Record Storage Contracts.
//!
//! Enforces $O(1)$ bit-shift record seeking (`offset = 16 + (index << shift)`)
//! and sector-boundary alignment (4 KB KernFS blocks).

use crypto::crc::CrcEngine;

/// Standard 16-byte table header size (`2^4`).
pub const TABLE_HEADER_SIZE: usize = 16;

/// Canonical FourCC table format identifiers (`AGENTS.md` §2).
pub const TABLE_ID_CHANNELS: [u8; 4] = *b"CHAN";
pub const TABLE_ID_CONTACTS: [u8; 4] = *b"CONT";
pub const TABLE_ID_BANDPLANS: [u8; 4] = *b"BNDP";
pub const TABLE_ID_ZONES: [u8; 4] = *b"ZONE";
pub const TABLE_ID_HITS: [u8; 4] = *b"HITS";
pub const TABLE_ID_FM: [u8; 4] = *b"FMBC";

/// Naturally aligned 16-byte (`2^4`) structured table file header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct TableHeader {
    pub ident: [u8; 4],
    pub version: u8,
    pub stride_shift: u8,
    pub flags: u16,
    pub capacity: u16,
    pub count: u16,
    pub crc32: u32,
}

const _: () = assert!(core::mem::size_of::<TableHeader>() == TABLE_HEADER_SIZE);

impl TableHeader {
    pub const fn new(ident: [u8; 4], stride_shift: u8, capacity: u16) -> Self {
        Self {
            ident,
            version: 1,
            stride_shift,
            flags: 0,
            capacity,
            count: 0,
            crc32: 0,
        }
    }

    #[inline(always)]
    pub const fn record_size(&self) -> usize {
        1usize << (self.stride_shift as u32)
    }

    #[inline(always)]
    pub const fn offset_of(&self, index: usize) -> Option<usize> {
        if index < self.capacity as usize {
            Some(record_offset(index, self.stride_shift as u32))
        } else {
            None
        }
    }

    pub fn seal(&mut self) {
        let bytes = unsafe { core::slice::from_raw_parts(self as *const Self as *const u8, 12) };
        self.crc32 = CrcEngine::crc32(bytes);
    }

    pub fn is_valid(&self, expected_ident: [u8; 4]) -> bool {
        let bytes = unsafe { core::slice::from_raw_parts(self as *const Self as *const u8, 12) };
        self.ident == expected_ident
            && self.stride_shift >= 4
            && self.stride_shift <= 9
            && self.crc32 == CrcEngine::crc32(bytes)
    }
}

/// $O(1)$ bit-shift record byte offset inside a 16-byte-headed table file.
#[inline(always)]
pub const fn record_offset(index: usize, stride_shift: u32) -> usize {
    TABLE_HEADER_SIZE + (index << stride_shift)
}

/// 8-byte ($2^3$) sparse checkpoint entry mapping a sorted `key` (e.g. frequency Hz or ID)
/// to its record index inside a packed fixed-record table file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(C, align(4))]
pub struct SparseEntry {
    pub key: u32,
    pub record_index: u32,
}

const _: () = {
    assert!(core::mem::size_of::<SparseEntry>() == 8);
    assert!(core::mem::align_of::<SparseEntry>() == 4);
};

/// Bounded sparse in-RAM index (`64 × 8 B = 512 B`) for 10,000+ record packed KernFS files
/// (Audit §2 & Blueprint Rev 2 §4).
///
/// Narrows any sorted-key lookup to a small `[lo_record..=hi_record]` window in $O(\log B)$
/// without ever loading the full table into SRAM or exceeding KernFS's 128-inode cap.
pub struct SparseTableIndex<const B: usize = 64> {
    entries: [SparseEntry; B],
    len: u16,
    total_records: u32,
}

impl<const B: usize> Default for SparseTableIndex<B> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const B: usize> SparseTableIndex<B> {
    pub const fn new() -> Self {
        Self {
            entries: [SparseEntry {
                key: 0,
                record_index: 0,
            }; B],
            len: 0,
            total_records: 0,
        }
    }

    pub fn clear(&mut self, total_records: u32) {
        self.len = 0;
        self.total_records = total_records;
    }

    #[inline(always)]
    pub const fn len(&self) -> usize {
        self.len as usize
    }

    #[inline(always)]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Append a strictly ascending sparse checkpoint `(key, record_index)`.
    pub fn push(&mut self, key: u32, record_index: u32) -> bool {
        let idx = self.len as usize;
        if idx >= B {
            return false;
        }
        if idx > 0 && key < self.entries[idx - 1].key {
            return false;
        }
        self.entries[idx] = SparseEntry { key, record_index };
        self.len += 1;
        true
    }

    /// Binary-search the sparse index to return the inclusive record window `(lo_idx, hi_idx)`
    /// that can contain `target_key`.
    pub fn narrow_window(&self, target_key: u32) -> Option<(u32, u32)> {
        if self.total_records == 0 {
            return None;
        }
        let n = self.len as usize;
        if n == 0 {
            return Some((0, self.total_records - 1));
        }
        let mut lo = 0usize;
        let mut hi = n;
        while lo < hi {
            let mid = lo + ((hi - lo) >> 1);
            if self.entries[mid].key <= target_key {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let start = if lo == 0 {
            0
        } else {
            self.entries[lo - 1].record_index
        };
        let end = if lo < n {
            self.entries[lo].record_index.saturating_sub(1).max(start)
        } else {
            self.total_records - 1
        };
        Some((start, end.min(self.total_records - 1)))
    }
}

/// Persistence domains tracked by [`WriteCoalescer`] for Two-Tier deferred flash commits.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersistDomain {
    VfoA = 0,
    VfoB = 1,
    Prefs = 2,
    Channels = 3,
    Zones = 4,
    ScannerHits = 5,
    Telemetry = 6,
    UserExt = 7,
}

impl PersistDomain {
    #[inline]
    pub const fn bit(self) -> u8 {
        1u8 << (self as u8)
    }
}

/// Deferred flash write coalescer & wear-budget tracker.
///
/// Absorbs rapid volatile updates (such as rotary VFO tuning or live preference scrubbing)
/// in SRAM and only emits a commit mask once a domain has been quiet for `debounce_ms`
/// — or immediately on [`Self::flush_all_emergency`] (e.g. PVD brownout / power-down).
/// Quantifies exact flash writes saved and remaining NOR flash sector endurance.
#[derive(Debug, Clone, Copy)]
pub struct WriteCoalescer {
    /// Bitmask of currently dirty [`PersistDomain`]s awaiting commit.
    pub dirty_mask: u8,
    /// Last-touched timestamp (ms) per domain.
    last_dirty_ms: [u32; 8],
    /// Debounce window (ms) before an idle dirty domain is eligible to commit.
    pub debounce_ms: u32,
    /// Total volatile mutations absorbed without an immediate flash write.
    pub writes_coalesced: u32,
    /// Total actual flash commit flushes dispatched.
    pub flushes_committed: u32,
    /// Cumulative 4 KiB flash sector erases recorded across the device.
    pub sectors_erased: u32,
    /// Total erasable 4 KiB sectors in the KernFS partition (e.g. 512 for 2 MiB PY25Q16).
    pub total_sectors: u16,
}

impl Default for WriteCoalescer {
    fn default() -> Self {
        Self::new(3_000, 512)
    }
}

impl WriteCoalescer {
    pub const fn new(debounce_ms: u32, total_sectors: u16) -> Self {
        Self {
            dirty_mask: 0,
            last_dirty_ms: [0; 8],
            debounce_ms,
            writes_coalesced: 0,
            flushes_committed: 0,
            sectors_erased: 0,
            total_sectors,
        }
    }

    /// Mark `domain` dirty in SRAM at `now_ms`. Repeated marks while already dirty increment
    /// `writes_coalesced` and push back the idle debounce timer.
    #[inline]
    pub const fn mark_dirty(&mut self, domain: PersistDomain, now_ms: u32) {
        let bit = domain.bit();
        if (self.dirty_mask & bit) != 0 {
            self.writes_coalesced = self.writes_coalesced.saturating_add(1);
        }
        self.dirty_mask |= bit;
        self.last_dirty_ms[domain as usize] = now_ms;
    }

    /// Return the bitmask of dirty domains whose quiet period has elapsed at `now_ms`,
    /// clearing them from `dirty_mask` and incrementing `flushes_committed`.
    pub const fn poll_due(&mut self, now_ms: u32) -> u8 {
        if self.dirty_mask == 0 {
            return 0;
        }
        let mut due = 0u8;
        let mut i = 0usize;
        while i < 8 {
            let bit = 1u8 << i;
            if (self.dirty_mask & bit) != 0
                && now_ms.wrapping_sub(self.last_dirty_ms[i]) >= self.debounce_ms
            {
                due |= bit;
            }
            i += 1;
        }
        if due != 0 {
            self.dirty_mask &= !due;
            self.flushes_committed = self.flushes_committed.saturating_add(1);
        }
        due
    }

    /// Immediately drain all dirty domains (for PVD brownout, graceful power-off, or DFU handoff).
    #[inline]
    pub const fn flush_all_emergency(&mut self) -> u8 {
        let mask = self.dirty_mask;
        if mask != 0 {
            self.dirty_mask = 0;
            self.flushes_committed = self.flushes_committed.saturating_add(1);
        }
        mask
    }

    /// Record `count` 4 KiB flash sector erases performed by the storage layer.
    #[inline]
    pub const fn record_sector_erases(&mut self, count: u32) {
        self.sectors_erased = self.sectors_erased.saturating_add(count);
    }

    /// Estimated remaining NOR flash endurance in permille (`1000` = 100.0% remaining, `0` = worn out),
    /// assuming standard 100,000 program/erase cycles per 4 KiB sector with KernFS wear-leveling.
    pub const fn remaining_life_permille(&self) -> u16 {
        if self.total_sectors == 0 {
            return 0;
        }
        let max_erases = (self.total_sectors as u64) * 100_000;
        if self.sectors_erased as u64 >= max_erases {
            return 0;
        }
        let rem = max_erases - self.sectors_erased as u64;
        ((rem * 1000) / max_erases) as u16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_offset_uses_power_of_two_shift() {
        assert_eq!(record_offset(0, 6), 16);
        assert_eq!(record_offset(1, 6), 80);
        assert_eq!(record_offset(10, 5), 336);
    }

    #[test]
    fn table_header_seals_and_computes_o1_offsets() {
        let mut hdr = TableHeader::new(TABLE_ID_CHANNELS, 6, 512);
        assert_eq!(hdr.record_size(), 64);
        assert_eq!(hdr.offset_of(0), Some(16));
        assert_eq!(hdr.offset_of(511), Some(16 + (511 << 6)));
        assert_eq!(hdr.offset_of(512), None);
        assert!(!hdr.is_valid(TABLE_ID_CHANNELS));
        hdr.seal();
        assert!(hdr.is_valid(TABLE_ID_CHANNELS));
        assert!(!hdr.is_valid(TABLE_ID_CONTACTS));
        hdr.count = 1;
        assert!(!hdr.is_valid(TABLE_ID_CHANNELS));
    }

    #[test]
    fn sparse_table_index_narrows_10k_records_in_512b_sram() {
        let mut idx = SparseTableIndex::<64>::new();
        idx.clear(10_000);
        for b in 0..63u32 {
            let rec = b * 160;
            let freq_hz = 144_000_000 + rec * 5_000;
            assert!(idx.push(freq_hz, rec));
        }
        let (lo, hi) = idx.narrow_window(144_000_000 + 5_000 * 5_000).unwrap();
        assert!(lo <= 5_000 && 5_000 <= hi);
        assert!(hi - lo < 160);
        assert_eq!(record_offset(5_000, 6), 16 + (5_000 << 6));
    }

    #[test]
    fn write_coalescer_debounces_tuning_and_flushes_on_brownout() {
        let mut wc = WriteCoalescer::new(3_000, 512);
        // Simulate 50 rapid VFO frequency steps over 2.5s
        for step in 0..50u32 {
            wc.mark_dirty(PersistDomain::VfoA, step * 50);
        }
        assert_eq!(wc.writes_coalesced, 49);
        assert_eq!(wc.poll_due(4_000), 0); // last touch was at 2450ms -> due at 5450ms
        assert_eq!(wc.poll_due(5_450), PersistDomain::VfoA.bit());
        assert_eq!(wc.dirty_mask, 0);
        assert_eq!(wc.flushes_committed, 1);

        // Emergency PVD brownout flushes immediately regardless of debounce
        wc.mark_dirty(PersistDomain::VfoB, 6_000);
        wc.mark_dirty(PersistDomain::Prefs, 6_010);
        let emerg = wc.flush_all_emergency();
        assert_eq!(
            emerg,
            PersistDomain::VfoB.bit() | PersistDomain::Prefs.bit()
        );
        assert_eq!(wc.dirty_mask, 0);
        assert_eq!(wc.flushes_committed, 2);

        // Wear-leveling endurance math: 512 sectors * 100k = 51.2M erases
        assert_eq!(wc.remaining_life_permille(), 1000);
        wc.record_sector_erases(5_120_000); // 10% worn
        assert_eq!(wc.remaining_life_permille(), 900);
    }
}
