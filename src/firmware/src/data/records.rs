//! Composite VFO Persistence Snapshot (`/user/vfo_a.vfo`, `/user/vfo_b.vfo`).
//!
//! Pairs the canonical 32-byte `abi::VfoFileHeader` with two 64-byte `ChannelRecord` slots
//! (`160 B` total, CRC-32 protected).

use super::{ChannelRecord, FILE_ID_VFO, VfoFileHeader, VfoOperatingMode};

/// 160-byte composite VFO persistence payload (`/user/vfo_a.vfo`, `/user/vfo_b.vfo`).
///
/// Combines a 32-byte `VfoFileHeader` with two 64-byte `ChannelRecord` slots:
/// - `primary`: The active tuning configuration (or loaded memory channel copy).
/// - `secondary`: The shadow free-tuning VFO (preserved when entering Memory mode so switching
///   `VFO -> MR -> VFO` never loses the user's frequency) or the Split-TX channel profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct VfoSnapshotFile {
    pub header: VfoFileHeader,
    pub primary: ChannelRecord,
    pub secondary: ChannelRecord,
}

const _: () = {
    assert!(core::mem::size_of::<VfoSnapshotFile>() == 160);
    assert!(core::mem::align_of::<VfoSnapshotFile>() == 4);
};

impl VfoSnapshotFile {
    pub const SIZE: usize = 160;

    pub const fn new(vfo_slot: u8, default_freq_hz: u32) -> Self {
        let mut primary = ChannelRecord::empty();
        primary.rx_frequency_hz = default_freq_hz;
        Self {
            header: VfoFileHeader {
                ident: FILE_ID_VFO,
                version: 0x0100,
                vfo_slot,
                operating_mode: VfoOperatingMode::FrequencyVfo as u8,
                memory_index: 0xFFFF,
                active_zone: 0xFF,
                active_bank: 0,
                fine_offset_dhz: 0,
                rit_offset_hz: 0,
                scan_lower_hz: 144_000_000,
                scan_upper_hz: 146_000_000,
                bandplan_index: 0,
                flags: 0,
                reserved: 0,
                crc32: 0,
            },
            primary,
            secondary: primary,
        }
    }

    /// Compute CRC-32 over the 160-byte snapshot (with `header.crc32` field treated as 0).
    pub fn compute_crc32(&self) -> u32 {
        let bytes = self.as_bytes();
        let mut crc = crypto::crc::CrcEngine::crc32(&bytes[0..28]);
        crc ^= crypto::crc::CrcEngine::crc32(&bytes[32..160]).rotate_left(1);
        crc
    }

    pub fn update_crc(&mut self) {
        self.primary.record_crc = self.primary.compute_crc();
        self.secondary.record_crc = self.secondary.compute_crc();
        self.header.crc32 = self.compute_crc32();
    }

    #[inline(always)]
    pub fn is_valid(&self) -> bool {
        self.header.ident == FILE_ID_VFO && self.header.crc32 == self.compute_crc32()
    }

    #[inline(always)]
    pub fn as_bytes(&self) -> &[u8; 160] {
        unsafe { &*(self as *const Self as *const [u8; 160]) }
    }

    #[inline(always)]
    pub fn as_bytes_mut(&mut self) -> &mut [u8; 160] {
        unsafe { &mut *(self as *mut Self as *mut [u8; 160]) }
    }

    #[inline(always)]
    pub fn from_bytes(bytes: &[u8; 160]) -> Self {
        unsafe { core::ptr::read_unaligned(bytes.as_ptr() as *const Self) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vfo_snapshot_roundtrip_and_crc() {
        let mut vfo = VfoSnapshotFile::new(0, 145_500_000);
        vfo.header.fine_offset_dhz = 62;
        vfo.secondary.rx_frequency_hz = 433_500_000;
        vfo.update_crc();
        assert!(vfo.is_valid());
        let vfo_dec = VfoSnapshotFile::from_bytes(vfo.as_bytes());
        assert_eq!(vfo_dec, vfo);
        assert!(vfo_dec.is_valid());
    }
}
