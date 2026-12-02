//! Shared State & Helpers for `power.mod` (Battery Diagnostics & Calibration).
#![allow(dead_code, unused_imports)]

use kern_sdk::{ALIGN_LEFT, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KrxApiTable};
pub use kern_sdk::util::{
    byte_at, call_paged, copy_bytes, draw_key_badge, draw_key_badge_box, draw_key_badge_right,
    push_fixed2, push_signed_fixed1, push_u16_dec, set_byte, set_status_title as set_title,
    subslice, udiv32,
};

pub const PAGE_LIVE: u8 = 0;  // Home dashboard
pub const PAGE_GRAPH: u8 = 1; // Full-screen zoomable Voltage/Current/Power graph
pub const PAGE_LAB: u8 = 2;   // Cell Load-Sag Test & Auto-Calibration subviews
pub const PAGE_STATS: u8 = 3; // Deep Power Diagnostics subview
pub const PAGE_CALIB: u8 = 4; // Automatic Calibration subview

pub const VIEW_HOME: u8 = 0;
pub const VIEW_GRAPH: u8 = 1;
pub const VIEW_TEST: u8 = 2;
pub const VIEW_CALIB: u8 = 3;
pub const VIEW_STATS: u8 = 4;

pub const HOME_ITEMS: u8 = 4;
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
    pub mah_uamp_s: u32, // accumulated mA * half-sec for session mAh estimate
    pub v_mv: u16,
    pub v_min: u16,
    pub v_max: u16,
    pub v_ripple_mv: u16,
    pub adc_raw: u16,
    pub i_ma: u16,
    pub temp_dc: i16,
    pub dv_dt_mv_min: i16,
    // Load-sag internal resistance test
    pub sag_v0: u16,
    pub sag_i0: u16,
    pub sag_v1: u16,
    pub sag_i1: u16,
    pub sag_r_mohm: u16,
    pub sag_load_mw: u16,
    // Automatic calibration reference voltage (mV)
    pub cal_ref_mv: u16,
    pub cal_tweak_mv: i16,
    pub sag_ticks: u8,
    pub sag_active: u8,
    pub sag_saved_torch: u8,
    pub load_mode: u8, // 0=LED load, 1=50-ohm RF load
    pub pct: u8,
    pub view: u8,
    pub home_sel: u8,
    pub home_top: u8,
    pub graph_metric: u8, // 0=Voltage, 1=Current, 2=Power
    pub graph_span: u8,   // 0=30s (64x0.5s), 1=2m, 2=10m
    pub ring_head: u8,
    pub ring_len: u8,
    pub log_count: u8,
    pub v_ring: [u16; RING_CAP],
    pub i_ring: [u16; RING_CAP],
    pub fmt_buf: [u8; 28],
}

impl PowerState {
    pub const fn new() -> Self {
        Self {
            uptime_s: 0,
            sample_ms: 0,
            mah_uamp_s: 0,
            v_mv: 0,
            v_min: 0xFFFF,
            v_max: 0,
            v_ripple_mv: 0,
            adc_raw: 0,
            i_ma: 0,
            temp_dc: 0,
            dv_dt_mv_min: 0,
            sag_v0: 0,
            sag_i0: 0,
            sag_v1: 0,
            sag_i1: 0,
            sag_r_mohm: 0,
            sag_load_mw: 0,
            cal_ref_mv: 7800,
            cal_tweak_mv: 0,
            sag_ticks: 0,
            sag_active: 0,
            sag_saved_torch: 0,
            load_mode: 0,
            pct: 0,
            view: VIEW_HOME,
            home_sel: 0,
            home_top: 0,
            graph_metric: 0,
            graph_span: 0,
            ring_head: 0,
            ring_len: 0,
            log_count: 0,
            v_ring: [0; RING_CAP],
            i_ring: [0; RING_CAP],
            fmt_buf: [0; 28],
        }
    }
}

#[inline(always)]
pub fn call_page(api: &KrxApiTable, page_id: u8, st: &mut PowerState, cmd: u8) -> u32 {
    call_paged(api, page_id, st, cmd)
}

#[inline(always)]
pub fn draw_kv(api: &KrxApiTable, x: i16, y: i16, k: &[u8], v: &[u8]) {
    api.draw_text(x, y, k, FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    api.draw_text(x + 28, y, v, FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);
}
