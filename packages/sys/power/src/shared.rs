//! Shared State & Helpers for `power.mod` (Battery & Power Lab) — powered by `kern_sdk::util`.
#![allow(dead_code)]

use kern_sdk::{
    ALIGN_CENTER, ALIGN_LEFT, COLOR_CLEAR, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KrxApiTable,
};
pub use kern_sdk::util::{
    byte_at, call_paged, copy_bytes, push_fixed2, push_signed_fixed1, push_u16_dec, set_byte,
    set_status_title as set_title, subslice, udiv32,
};

pub const PAGE_LIVE: u8 = 0;
pub const PAGE_GRAPH: u8 = 1;
pub const PAGE_LAB: u8 = 2;

pub const TAB_LIVE: u8 = 0;
pub const TAB_GRAPH: u8 = 1;
pub const TAB_LAB: u8 = 2;

pub const RING_CAP: usize = 64;

/// 16-byte power-of-two snapshot record appended to `/user/battery.hst`.
#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct PowerLogRecord {
    pub uptime_s: u32,
    pub v_mv: u16,
    pub i_ma: i16,
    pub temp_dc: i16,
    pub r_int_mohm: u16,
    pub pct: u8,
    pub flags: u8,
    pub _pad: u16,
}

const _: () = assert!(core::mem::size_of::<PowerLogRecord>() == 16);

#[repr(C, align(4))]
pub struct PowerState {
    pub uptime_s: u32,
    pub sample_ms: u32,
    pub v_mv: u16,
    pub v_min: u16,
    pub v_max: u16,
    pub adc_raw: u16,
    pub i_ma: u16,
    pub temp_dc: i16,
    pub dv_dt_mv_min: i16,
    pub sag_v0: u16,
    pub sag_i0: u16,
    pub sag_r_mohm: u16,
    pub sag_ticks: u8,
    pub sag_active: u8,
    pub sag_saved_torch: u8,
    pub pct: u8,
    pub tab: u8,
    pub graph_mode: u8,
    pub lab_sel: u8,
    pub ring_head: u8,
    pub ring_len: u8,
    pub log_count: u8,
    pub v_ring: [u16; RING_CAP],
    pub i_ring: [u16; RING_CAP],
    pub fmt_buf: [u8; 24],
}

impl PowerState {
    pub const fn new() -> Self {
        Self {
            uptime_s: 0,
            sample_ms: 0,
            v_mv: 0,
            v_min: 0xFFFF,
            v_max: 0,
            adc_raw: 0,
            i_ma: 0,
            temp_dc: 0,
            dv_dt_mv_min: 0,
            sag_v0: 0,
            sag_i0: 0,
            sag_r_mohm: 0,
            sag_ticks: 0,
            sag_active: 0,
            sag_saved_torch: 0,
            pct: 0,
            tab: TAB_LIVE,
            graph_mode: 0,
            lab_sel: 0,
            ring_head: 0,
            ring_len: 0,
            log_count: 0,
            v_ring: [0; RING_CAP],
            i_ring: [0; RING_CAP],
            fmt_buf: [0; 24],
        }
    }
}

#[inline(always)]
pub fn call_page(api: &KrxApiTable, page_id: u8, st: &mut PowerState, cmd: u8) -> u32 {
    call_paged(api, page_id, st, cmd)
}

#[inline(never)]
pub fn draw_tab_bar(api: &KrxApiTable, active: u8) {
    let mut i = 0u8;
    while i < 3 {
        let x = 2 + (i as i16) * 42;
        let sel = i == active;
        if sel {
            api.fill_rect(x, 54, 40, 10, COLOR_FILL);
            api.clear_corners(x, 54, 40, 10);
        } else {
            api.draw_rect(x, 54, 40, 10, COLOR_FILL);
            api.clear_corners(x, 54, 40, 10);
        }
        let lbl = kern_sdk::nth_packed_slice(b"Live\0Graph\0Lab\0", i);
        api.draw_text(
            x + 20,
            61,
            lbl,
            FONT_TOMTHUMB,
            if sel { COLOR_CLEAR } else { COLOR_FILL },
            ALIGN_CENTER,
        );
        i += 1;
    }
}

#[inline(always)]
pub fn draw_kv(api: &KrxApiTable, x: i16, y: i16, k: &[u8], v: &[u8]) {
    api.draw_text(x, y, k, FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    api.draw_text(x + 28, y, v, FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);
}
