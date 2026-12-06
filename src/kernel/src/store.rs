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
}
