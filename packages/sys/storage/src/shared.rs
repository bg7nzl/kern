//! Shared State for `storage.mod` (Kinetic-Scrollable Storage & Flash Health Manager).
#![allow(dead_code, unused_imports)]

pub use kern_sdk::util::{
    byte_at, call_paged, copy_bytes, draw_key_badge, draw_key_badge_box, draw_key_badge_right,
    fill_bytes, push_u16_dec, set_byte, set_status_title as set_title, subslice, udiv32,
};

pub const PAGE_SCAN: u8 = 0;
pub const PAGE_RENDER: u8 = 1;

pub const MODAL_FORMAT: u8 = 51;

/// Total scrollable content height (pixels) and viewport height (`y = 9..63` = 54 px).
pub const CONTENT_H: i16 = 132;
pub const VIEW_H: i16 = 54;
pub const MAX_SCROLL: i16 = CONTENT_H - VIEW_H;

#[repr(C, align(4))]
pub struct StorageState {
    pub wear: u32,
    pub dir_bytes: [u32; 4], // [0]=/apps, [1]=/user, [2]=/pref, [3]=/sys
    pub dir_files: [u16; 4],
    pub total_sec: u16,
    pub used_sec: u16,
    pub free_sec: u16,
    pub recl_sec: u16,
    pub active_files: u16,
    pub cur_y: i16,
    pub target_y: i16,
    pub ok: u8,
    pub fmt_focused: u8,
    pub fmt_buf: [u8; 36],
}

impl StorageState {
    pub const fn new() -> Self {
        Self {
            wear: 0,
            dir_bytes: [0; 4],
            dir_files: [0; 4],
            total_sec: 0,
            used_sec: 0,
            free_sec: 0,
            recl_sec: 0,
            active_files: 0,
            cur_y: 0,
            target_y: 0,
            ok: 0,
            fmt_focused: 0,
            fmt_buf: [0; 36],
        }
    }
}
