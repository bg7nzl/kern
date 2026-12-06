//! P1 Block 0 (`page_hero.rs`): Continuous Kinetic Framed Hero Card & Action Row (`y = 10..68`).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_CENTER, ALIGN_LEFT, ALIGN_RIGHT, COLOR_CLEAR, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB,
    KrxApiTable, icon, krx_entry, nth_packed_slice,
};
use shared::*;

#[inline(never)]
fn draw_pill_btn(api: &KrxApiTable, x: i16, y: i16, w: u8, label: &[u8], active: bool) {
    if y < -13 || y > 64 {
        return;
    }
    let h = 13u8;
    if active {
        api.fill_rect(x, y, w, h, COLOR_FILL);
        api.clear_corners(x, y, w, h);
        api.draw_text(x + ((w as i16) >> 1), y + 9, label, FONT_MUMATRIX, COLOR_CLEAR, ALIGN_CENTER);
    } else {
        api.draw_rect(x, y, w, h, COLOR_FILL);
        api.clear_corners(x, y, w, h);
        api.draw_text(x + ((w as i16) >> 1), y + 9, label, FONT_MUMATRIX, COLOR_FILL, ALIGN_CENTER);
    }
}

fn page_entry(_op: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    if param.is_null() {
        return 0;
    }
    let st = unsafe { &*(param as *const State) };
    let it = &st.detail;
    let sy = st.det_cur_y;
    let mut buf = [0u8; 36];

    // ── Framed Hero Card (y = 11..39) ───────────────────────────────────────
    let hy = 11 - sy;
    if hy + 28 >= 9 && hy <= 62 {
        api.draw_rect(4, hy, 118, 28, COLOR_FILL);
        if it.has_icon16 != 0 {
            api.draw_bitmap(8, hy + 6, 16, 16, &it.icon16);
        } else {
            api.draw_rect(8, hy + 6, 16, 16, COLOR_FILL);
            let ic = if it.icon_id != 0 {
                it.icon_id
            } else if it.exec_type >= 2 {
                icon::GEAR
            } else {
                icon::APPS
            };
            api.draw_icon(12, hy + 10, ic, COLOR_FILL);
        }

        api.draw_text(28, hy + 10, cstr(&it.name), FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);
        let tb = nth_packed_slice(b"APP\0SVC\0DMN\0DRV\0MOD\0", it.exec_type.saturating_sub(1).min(4));
        api.draw_text(118, hy + 10, tb, FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);

        // Version + Size + Trust
        set_byte(&mut buf, 0, b'v');
        let p = push_u16_dec(&mut buf, 1, it.ver[0] as u16, false);
        set_byte(&mut buf, p, b'.');
        let p = push_u16_dec(&mut buf, p + 1, it.ver[1] as u16, false);
        set_byte(&mut buf, p, b'.');
        let p = push_u16_dec(&mut buf, p + 1, it.ver[2] as u16, false);
        set_byte(&mut buf, p, b' ');
        let p = push_size_short(&mut buf, p + 1, it.size);
        let p = if it.signed != 0 { copy_bytes(&mut buf, p, b" Signed") } else { p };
        api.draw_text(28, hy + 18, subslice(&buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

        let auth = cstr(&it.author);
        if !auth.is_empty() {
            let ap = copy_bytes(&mut buf, 0, b"by ");
            let ap = copy_bytes(&mut buf, ap, auth);
            api.draw_text(28, hy + 25, subslice(&buf, 0, ap), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
        }
    }

    // ── Side-by-Side Pill Action Buttons + Friendly Hint (y = 43..65) ──────
    let by = 43 - sy;
    draw_pill_btn(api, 4, by, 57, b"Open", st.btn == 0);
    draw_pill_btn(api, 65, by, 57, b"Remove", st.btn == 1);

    let yhint = 63 - sy;
    if yhint >= 6 && yhint <= 65 {
        api.draw_text(64, yhint, b"4/6:Switch  M:Run  U/D:Info", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
    }

    0
}

krx_entry!(page_entry);
