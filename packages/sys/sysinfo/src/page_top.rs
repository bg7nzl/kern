//! P1 v2 Block 0 (`PAGE_TOP`): Hero Model/Firmware & Device Owner Identity.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KrxApiTable, krx_entry, prop,
};
use shared::*;

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut SysInfoState) };
    let sy = st.cur_y;

    // ── Section 1: Hero Device Model & Firmware Build (y = 10..68) ──────────
    let y0 = 17 - sy;
    if y0 >= 8 && y0 <= 64 {
        let model = cstr(&st.info.model);
        let title = if model.is_empty() { b"Kern Radio" } else { model };
        api.draw_text(4, y0, title, FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);

        let mut p = copy_bytes(&mut st.fmt_buf, 0, b"v");
        p = push_u16_dec(&mut st.fmt_buf, p, st.info.fw_major as u16, 1);
        set_byte(&mut st.fmt_buf, p, b'.');
        p = push_u16_dec(&mut st.fmt_buf, p + 1, st.info.fw_minor as u16, 1);
        set_byte(&mut st.fmt_buf, p, b'.');
        p = push_u16_dec(&mut st.fmt_buf, p + 1, st.info.fw_patch as u16, 1);
        api.draw_text(121, y0, subslice(&st.fmt_buf, 0, p), FONT_MUMATRIX, COLOR_FILL, ALIGN_RIGHT);
    }

    let y1 = 27 - sy;
    if y1 >= 8 && y1 <= 63 {
        let mut p = copy_bytes(&mut st.fmt_buf, 0, cstr(&st.info.git_hash));
        let dt = cstr(&st.info.build_date);
        if !dt.is_empty() {
            set_byte(&mut st.fmt_buf, p, b' ');
            p = copy_bytes(&mut st.fmt_buf, p + 1, dt);
        }
        kv_row(api, y1, b"Build", subslice(&st.fmt_buf, 0, p));
    }

    let y2 = 36 - sy;
    if y2 >= 8 && y2 <= 63 {
        let mut p = copy_bytes(&mut st.fmt_buf, 0, b"v");
        p = push_u16_dec(&mut st.fmt_buf, p, api.prop_get(prop::OS_VERSION) as u16, 1);
        let bv = cstr(&st.info.boot_ver);
        if !bv.is_empty() {
            p = copy_bytes(&mut st.fmt_buf, p, b" / BL ");
            p = copy_bytes(&mut st.fmt_buf, p, bv);
        }
        kv_row(api, y2, b"ABI / BL", subslice(&st.fmt_buf, 0, p));
    }

    let own = cstr(&st.owner);
    kv_row(api, 45 - sy, b"Owner", if own.is_empty() { b"(unset)" } else { own });

    let y5 = 54 - sy;
    if y5 >= 8 && y5 <= 63 {
        let tag = cstr(&st.tag);
        let mut p = copy_bytes(&mut st.fmt_buf, 0, if tag.is_empty() { b"-" } else { tag });
        p = copy_bytes(&mut st.fmt_buf, p, b" / #");
        let (hi, lo) = udivmod32(api, st.radio_id, 10_000);
        if hi > 0 {
            p = push_u16_dec(&mut st.fmt_buf, p, hi as u16, 1);
            p = push_u16_dec(&mut st.fmt_buf, p, lo as u16, 4);
        } else {
            p = push_u16_dec(&mut st.fmt_buf, p, lo as u16, 1);
        }
        kv_row(api, y5, b"Tag / ID", subslice(&st.fmt_buf, 0, p));
    }

    0
}

krx_entry!(page_entry);
