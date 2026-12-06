//! Shared State for `usb_msc.mod` — High-Speed Pinned Bulk-Only Transport + FAT16 Virtual Drive.
#![allow(dead_code, unused_imports)]

pub use kern_sdk::util::{
    byte_at, call_paged, copy_bytes, draw_key_badge_right, fill_bytes, push_u16_dec, set_byte,
    set_status_title, subslice, subslice_mut,
};
use kern_sdk::types::KrxUsbExt;

pub const MAX_FILES: usize = 16;
pub const TOTAL_SECTORS: u32 = 2048; // 1 MiB virtual FAT16 drive (512 B sectors)
pub const FAT_START_LBA: u32 = 1;
pub const FAT_SECTORS: u32 = 8;
pub const ROOT_START_LBA: u32 = 9;
pub const ROOT_SECTORS: u32 = 2; // 32 root entries (16 files)
pub const DATA_START_LBA: u32 = 11;
pub const SECTORS_PER_CLUSTER: u32 = 4; // 2 KiB clusters

pub const MSC_IDLE: u8 = 0;
pub const MSC_DATA_IN: u8 = 1;
pub const MSC_DATA_OUT: u8 = 2;
pub const MSC_SEND_CSW: u8 = 3;

#[repr(C, align(4))]
pub struct MscState {
    pub ext: KrxUsbExt,
    pub cfg: [u8; 32],
    pub names: [[u8; 20]; MAX_FILES],
    pub dirs: [u8; MAX_FILES], // 0=/user/media/, 1=/user/scripts/, 2=/apps/
    pub sizes: [u32; MAX_FILES],
    pub start_clust: [u16; MAX_FILES],
    pub file_count: u8,
    pub scanned: u8,
    pub bot_state: u8,
    pub csw_status: u8,
    pub cbw_tag: u32,
    pub cur_lba: u32,
    pub rem_blocks: u16,
    pub sec_off: u16,
    pub tx_len: u16,
    pub rx_rem: u32,
    pub kb_read: u16,
    pub sec_buf: [u8; 512],
    pub path_buf: [u8; 40],
    pub fmt: [u8; 24],
}
