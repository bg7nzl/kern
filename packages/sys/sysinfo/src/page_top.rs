//! P1 v2 Block 0 (`PAGE_TOP`): Hero Model/Firmware Banner Card & Radio Identity.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KrxApiTable, icon,
    krx_entry, prop,
};
use shared::*;

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut SysInfoState) };
    let sy = st.cur_y;

    // ── Hero Device Banner Card (y = 11..38) ────────────────────────────────
    let y0 = 11 - sy;
    if y0 + 27 >= 9 && y0 <= 62 {
        api.draw_rect(4, y0, 118, 27, COLOR_FILL);
        api.draw_icon(8, y0 + 3, icon::DEVICE, COLOR_FILL);

        let model = cstr(&st.info.model);
        let title = if model.is_empty() { b"Kern Radio" } else { model };
        api.draw_text(19, y0 + 10, title, FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);

        let mut p = copy_bytes(&mut st.fmt_buf, 0, b"v");
        p = push_u16_dec(&mut st.fmt_buf, p, st.info.fw_major as u16, 1);
        set_byte(&mut st.fmt_buf, p, b'.');
        p = push_u16_dec(&mut st.fmt_buf, p + 1, st.info.fw_minor as u16, 1);
        set_byte(&mut st.fmt_buf, p, b'.');
        p = push_u16_dec(&mut st.fmt_buf, p + 1, st.info.fw_patch as u16, 1);
        api.draw_text(118, y0 + 10, subslice(&st.fmt_buf, 0, p), FONT_MUMATRIX, COLOR_FILL, ALIGN_RIGHT);

        api.draw_line(7, y0 + 14, 118, y0 + 14, COLOR_FILL);

        // Build hash + date on left, ABI + Bootloader on right
        let mut b = copy_bytes(&mut st.fmt_buf, 0, cstr(&st.info.git_hash));
        let dt = cstr(&st.info.build_date);
        if !dt.is_empty() {
            set_byte(&mut st.fmt_buf, b, b' ');
            b = copy_bytes(&mut st.fmt_buf, b + 1, dt);
        }
        api.draw_text(8, y0 + 23, subslice(&st.fmt_buf, 0, b), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

        let mut r = copy_bytes(&mut st.fmt_buf, 0, b"ABI ");
        r = push_u16_dec(&mut st.fmt_buf, r, api.prop_get(prop::OS_VERSION) as u16, 1);
        let bv = cstr(&st.info.boot_ver);
        if !bv.is_empty() {
            r = copy_bytes(&mut st.fmt_buf, r, b" BL ");
            r = copy_bytes(&mut st.fmt_buf, r, bv);
        }
        api.draw_text(118, y0 + 23, subslice(&st.fmt_buf, 0, r), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
    }

    // ── Section: IDENTITY (y = 48..105) ─────────────────────────────────────
    sec_hdr(api, 48 - sy, b"IDENTITY", b"");

    let own = cstr(&st.owner);
    kv_row(api, 59 - sy, b"Owner", if own.is_empty() { b"(unset)" } else { own });

    let tag = cstr(&st.tag);
    kv_row(api, 69 - sy, b"Tag", if tag.is_empty() { b"-" } else { tag });

    let yid = 79 - sy;
    if yid >= 6 && yid <= 65 {
        let mut p = copy_bytes(&mut st.fmt_buf, 0, b"#");
        let (hi, lo) = udivmod32(api, st.radio_id, 10_000);
        if hi > 0 {
            p = push_u16_dec(&mut st.fmt_buf, p, hi as u16, 1);
            p = push_u16_dec(&mut st.fmt_buf, p, lo as u16, 4);
        } else {
            p = push_u16_dec(&mut st.fmt_buf, p, lo as u16, 1);
        }
        kv_row(api, yid, b"Radio ID", subslice(&st.fmt_buf, 0, p));
    }

    kv_row(api, 89 - sy, b"Serial", cstr(&st.info.serial));

    let ymac = 99 - sy;
    if ymac >= 6 && ymac <= 65 {
        let mut p = 0usize;
        let mut i = 0usize;
        while i < 6 {
            if i > 0 {
                set_byte(&mut st.fmt_buf, p, b':');
                p += 1;
            }
            p = push_hex2(&mut st.fmt_buf, p, byte_at(&st.info.mac, i));
            i += 1;
        }
        kv_row(api, ymac, b"MAC", subslice(&st.fmt_buf, 0, p));
    }

    0
}

krx_entry!(page_entry);
