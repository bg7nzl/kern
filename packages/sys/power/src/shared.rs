//! Shared State & Zero-Panic Formatting Helpers for `power.mod` (Battery & Power Lab).
#![allow(dead_code)]

use kern_sdk::{
    ALIGN_CENTER, ALIGN_LEFT, COLOR_CLEAR, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB,
    KRX_STATUS_CUSTOM_TITLE, KRX_STATUS_DIVIDER, KRX_STATUS_VISIBLE, KrxApiTable, KrxStatusBar,
    Op, div_rem_10_u16,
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
    // Load-sag internal resistance test state
    pub sag_v0: u16,
    pub sag_i0: u16,
    pub sag_r_mohm: u16,
    pub sag_ticks: u8,
    pub sag_active: u8,
    pub sag_saved_torch: u8,
    pub pct: u8,
    pub tab: u8,
    pub graph_mode: u8, // 0 = Voltage mV, 1 = Current mA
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
pub fn byte_at(s: &[u8], i: usize) -> u8 {
    unsafe { *s.as_ptr().add(i) }
}

#[inline(always)]
pub fn set_byte(s: &mut [u8], i: usize, v: u8) {
    unsafe { core::ptr::write_volatile(s.as_mut_ptr().add(i), v) };
}

#[inline(always)]
pub fn subslice(s: &[u8], a: usize, b: usize) -> &[u8] {
    unsafe { core::slice::from_raw_parts(s.as_ptr().add(a), b.saturating_sub(a)) }
}

#[inline(never)]
pub fn copy_bytes(dst: &mut [u8], off: usize, src: &[u8]) -> usize {
    let cap = dst.len().saturating_sub(off);
    let n = src.len().min(cap);
    let mut i = 0usize;
    while i < n {
        set_byte(dst, off + i, byte_at(src, i));
        i += 1;
    }
    off + n
}

#[inline(never)]
pub fn udiv32(api: &KrxApiTable, n: u32, d: u32) -> u32 {
    if d == 0 {
        return 0;
    }
    api.call_op(Op::SysDiv, 0, n as usize, d as usize) as u32
}

#[inline(never)]
pub fn push_u16_dec(buf: &mut [u8], mut pos: usize, mut v: u16, min_digits: u8) -> usize {
    let mut tmp = [0u8; 5];
    let mut n = 0usize;
    while v > 0 || n == 0 || (n as u8) < min_digits {
        let (q, r) = div_rem_10_u16(v);
        set_byte(&mut tmp, n, b'0' + (r as u8));
        n += 1;
        v = q;
        if n >= 5 {
            break;
        }
    }
    while n > 0 {
        n -= 1;
        if pos < buf.len() {
            set_byte(buf, pos, byte_at(&tmp, n));
            pos += 1;
        }
    }
    pos
}

/// Format fixed-point decimal with 2 fractional digits (e.g. `784` -> `"7.84"`).
#[inline(never)]
pub fn push_fixed2(buf: &mut [u8], mut pos: usize, val: u16) -> usize {
    let (hi, r1) = div_rem_10_u16(val);
    let (whole, r10) = div_rem_10_u16(hi);
    pos = push_u16_dec(buf, pos, whole, 1);
    if pos + 3 <= buf.len() {
        set_byte(buf, pos, b'.');
        set_byte(buf, pos + 1, b'0' + (r10 as u8));
        set_byte(buf, pos + 2, b'0' + (r1 as u8));
        pos += 3;
    }
    pos
}

/// Format signed fixed-point decimal with 1 fractional digit (e.g. `-42` -> `"-4.2"`).
#[inline(never)]
pub fn push_signed_fixed1(buf: &mut [u8], mut pos: usize, val: i16, plus: bool) -> usize {
    let abs_v = if val < 0 {
        if pos < buf.len() {
            set_byte(buf, pos, b'-');
            pos += 1;
        }
        val.wrapping_neg() as u16
    } else {
        if plus && pos < buf.len() {
            set_byte(buf, pos, b'+');
            pos += 1;
        }
        val as u16
    };
    let (whole, frac) = div_rem_10_u16(abs_v);
    pos = push_u16_dec(buf, pos, whole, 1);
    if pos + 2 <= buf.len() {
        set_byte(buf, pos, b'.');
        set_byte(buf, pos + 1, b'0' + (frac as u8));
        pos += 2;
    }
    pos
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

#[inline(never)]
pub fn call_page(api: &KrxApiTable, page_id: u8, st: &mut PowerState, cmd: u8) -> u32 {
    let addr = api.call_op(
        Op::ProcExec,
        kern_sdk::sub::proc_exec::PAGED_FAULT as usize,
        page_id as usize,
        0,
    );
    if addr == 0 {
        return 0;
    }
    let f: unsafe extern "C" fn(u32, &KrxApiTable, *mut PowerState) -> u32 =
        unsafe { core::mem::transmute(addr) };
    unsafe { f(cmd as u32, api, st as *mut PowerState) }
}

#[inline(never)]
pub fn set_title(api: &KrxApiTable, title: &[u8]) {
    let mut sb: KrxStatusBar = unsafe { core::mem::zeroed() };
    sb.flags = KRX_STATUS_VISIBLE | KRX_STATUS_DIVIDER | KRX_STATUS_CUSTOM_TITLE;
    sb.signal_level = 0xFF;
    let _ = copy_bytes(&mut sb.title, 0, title);
    api.set_status_bar(&sb);
}

#[inline(always)]
pub fn draw_kv(api: &KrxApiTable, x: i16, y: i16, k: &[u8], v: &[u8]) {
    api.draw_text(x, y, k, FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    api.draw_text(x + 28, y, v, FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);
}
