//! P1 v2 Block 3 (`PAGE_REG`): Continuous Regulatory Marks (FCC & CE Logos), Model FCC ID & Compliance Text.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_CLEAR, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KrxApiTable,
    krx_entry, nth_packed_slice,
};
use shared::*;

/// 15x11 MSB-first row-major FCC monogram bitmap (`22 B`).
const FCC_BMP: [u8; 22] = [
    0xF8, 0xFC, 0xF9, 0xFE, 0xC3, 0x9E, 0xF3, 0x3C, 0xF3, 0x30, 0xC3, 0x30,
    0xC3, 0x30, 0xC3, 0x3C, 0xC3, 0x9E, 0xC1, 0xFE, 0xC0, 0xFC,
];

/// 14x10 MSB-first row-major CE conformity bitmap (`20 B`).
const CE_BMP: [u8; 20] = [
    0x3C, 0x7C, 0x7C, 0xFC, 0xC0, 0xC0, 0xC0, 0xC0, 0xC0, 0xF8, 0xC0, 0xF8,
    0xC0, 0xC0, 0xC0, 0xC0, 0x7C, 0xFC, 0x3C, 0x7C,
];

fn starts_with(hay: &[u8], pfx: &[u8]) -> bool {
    if hay.len() < pfx.len() {
        return false;
    }
    let mut i = 0usize;
    while i < pfx.len() {
        if byte_at(hay, i) != byte_at(pfx, i) {
            return false;
        }
        i += 1;
    }
    true
}

fn model_fcc_id(st: &SysInfoState) -> &'static [u8] {
    let m = cstr(&st.info.model);
    if st.model_idx == 3 || starts_with(m, b"UV-K10") {
        b"XBPUV-K10"
    } else if st.model_idx == 1 || starts_with(m, b"UV-K5") {
        b"XBPUV-K5"
    } else {
        b"XBPUV-K1"
    }
}

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut SysInfoState) };
    let sy = st.cur_y;
    let fcc = model_fcc_id(st);

    // ── Section 5: REGULATORY & COMPLIANCE (y = 228..342) ───────────────────
    let yr = 228 - sy;
    if yr >= 4 && yr <= 62 {
        draw_key_badge(api, 4, yr, b"REGULATORY", b"");
        api.draw_text(121, yr + 5, fcc, FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
    }

    // FCC Monogram Card (15x11 bitmap)
    let yf = 240 - sy;
    if yf >= -10 && yf <= 62 {
        api.draw_bitmap(5, yf, 15, 11, &FCC_BMP);
        api.draw_text(25, yf + 5, b"FCC Pt 15B / 97", FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);
        let p = copy_bytes(&mut st.fmt_buf, 0, b"FCC ID: ");
        let p = copy_bytes(&mut st.fmt_buf, p, fcc);
        api.draw_text(25, yf + 12, subslice(&st.fmt_buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    }

    // CE Conformity Card (14x10 bitmap)
    let yc = 258 - sy;
    if yc >= -10 && yc <= 62 {
        api.draw_bitmap(5, yc, 14, 10, &CE_BMP);
        api.draw_text(25, yc + 5, b"CE RED 2014/53/EU", FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);
        api.draw_text(25, yc + 12, b"SAR EN 62209-1528", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    }

    // Full contained compliance, RF exposure & battery safety lines
    const LINES: &[u8] = b"\
Complies w/ FCC Part 15.\0\
1. No harmful interf.\0\
2. Accept all interf.\0\
Mods void user authority.\0\
Hold TX 25mm from face.\0\
Belt clip for body-worn.\0\
Op: 0-40 C, alt < 2000m.\0\
Valid license reqd to TX.\0\
Use std pack & charger.\0\
Never short/burn battery.\0\
No TX without antenna.\0";

    let mut i = 0u8;
    while i < 11 {
        let yl = 278 + (i as i16) * 6 - sy;
        if yl >= 8 && yl <= 63 {
            api.draw_text(4, yl, nth_packed_slice(LINES, i), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
        }
        i += 1;
    }

    // Top/bottom viewport clip guard + exact Settings proportional scrollbar
    api.fill_rect(0, 0, 128, 9, COLOR_CLEAR);
    api.fill_rect(0, 62, 128, 2, COLOR_CLEAR);
    api.draw_scrollbar(125, 10, 52, sy.max(0) as u16, CONTENT_H as u16, VIEW_H as u16);
    0
}

krx_entry!(page_entry);
