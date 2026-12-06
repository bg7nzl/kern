//! P1 v2 Block 3 (`PAGE_REG`): Framed Regulatory Cards (FCC & CE Marks), Model FCC ID & Compliance Text.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KrxApiTable, krx_entry, nth_packed_slice,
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

    // ── Section: REGULATORY (y = 284..434) ──────────────────────────────────
    sec_hdr(api, 284 - sy, b"REGULATORY", fcc);

    // Framed FCC Monogram Card (y = 291..313)
    let yf = 291 - sy;
    if yf + 22 >= 9 && yf <= 62 {
        api.draw_rect(4, yf, 118, 22, COLOR_FILL);
        api.draw_bitmap(8, yf + 5, 15, 11, &FCC_BMP);
        api.draw_text(28, yf + 10, b"FCC Part 15B / 97", FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);
        let p = copy_bytes(&mut st.fmt_buf, 0, b"FCC ID: ");
        let p = copy_bytes(&mut st.fmt_buf, p, fcc);
        api.draw_text(28, yf + 18, subslice(&st.fmt_buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    }

    // Framed CE Conformity Card (y = 317..339)
    let yc = 317 - sy;
    if yc + 22 >= 9 && yc <= 62 {
        api.draw_rect(4, yc, 118, 22, COLOR_FILL);
        api.draw_bitmap(8, yc + 6, 14, 10, &CE_BMP);
        api.draw_text(28, yc + 10, b"CE RED 2014/53/EU", FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);
        api.draw_text(28, yc + 18, b"SAR EN 62209-1528", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    }

    // Breathable 8px compliance, RF exposure & battery safety notice
    const LINES: &[u8] = b"\
Complies with FCC Part 15.\0\
No harmful interference.\0\
Must accept interference.\0\
Mods void user authority.\0\
Hold TX 25mm from face.\0\
Use belt clip body-worn.\0\
Temp 0-40C, alt < 2000m.\0\
Amateur license to TX.\0\
Never TX without antenna.\0\
Use approved Li-Ion pack.\0";

    let mut i = 0u8;
    while i < 10 {
        let yl = 350 + (i as i16) * 8 - sy;
        if yl >= 6 && yl <= 65 {
            api.draw_text(4, yl, nth_packed_slice(LINES, i), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
        }
        i += 1;
    }

    0
}

krx_entry!(page_entry);
