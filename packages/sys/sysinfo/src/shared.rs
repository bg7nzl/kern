//! Shared State & Helpers for `sysinfo.krx` (Continuous Settings-Style System Info).
#![allow(dead_code, unused_imports)]

pub use kern_sdk::util::{
    byte_at, call_paged, copy_bytes, draw_key_badge, draw_key_badge_right, fill_bytes,
    push_u16_dec, set_byte, set_status_title as set_title, subslice, udiv32,
};
use kern_sdk::{KrxApiTable, KrxSysInfo, Op};

pub fn udivmod32(api: &KrxApiTable, n: u32, d: u32) -> (u32, u32) {
    let mut rem = 0u32;
    let q = api.call_op(Op::SysDiv, n as usize, d as usize, &raw mut rem as usize) as u32;
    (q, rem)
}

pub const PAGE_TOP: u8 = 0;
pub const PAGE_BOTTOM: u8 = 1;

pub const MODAL_ACTIONS: u8 = 60;
pub const MODAL_REBOOT: u8 = 61;
pub const MODAL_REG: u8 = 62;

/// Total scrollable content height (pixels) and viewport height (`y = 9..54` = 45 px).
pub const CONTENT_H: i16 = 170;
pub const VIEW_H: i16 = 45;
pub const MAX_SCROLL: i16 = CONTENT_H - VIEW_H;

pub fn cstr(b: &[u8]) -> &[u8] {
    let mut n = 0usize;
    while n < b.len() && byte_at(b, n) != 0 {
        n += 1;
    }
    subslice(b, 0, n)
}

pub fn push_hex2(dst: &mut [u8], off: usize, v: u8) -> usize {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    if off + 2 <= dst.len() {
        set_byte(dst, off, byte_at(HEX, ((v >> 4) & 0xF) as usize));
        set_byte(dst, off + 1, byte_at(HEX, (v & 0xF) as usize));
    }
    off + 2
}

#[repr(C, align(4))]
pub struct SysInfoState {
    pub info: KrxSysInfo,
    pub cur_y: i16,
    pub target_y: i16,
    pub tick_ctr: u16,
    pub ok: u8,
    pub _pad: u8,
    pub fmt_buf: [u8; 40],
}

impl SysInfoState {
    pub const fn new() -> Self {
        Self {
            info: unsafe { core::mem::zeroed() },
            cur_y: 0,
            target_y: 0,
            tick_ctr: 0,
            ok: 0,
            _pad: 0,
            fmt_buf: [0; 40],
        }
    }
}
