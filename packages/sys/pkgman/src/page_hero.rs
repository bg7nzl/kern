//! P1 Block 0 (`page_hero.rs`): Borderless Editorial Hero Header & Action Pills (`y = 10..56`).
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

    // ── Borderless Hero Header (y = 11..38) ─────────────────────────────────
    let hy = 11 - sy;
    if hy + 26 >= 9 && hy <= 62 {
        // Generous 20x20 left icon bay so 16x16 app artwork breathes cleanly
        if it.has_icon16 != 0 {
            api.draw_bitmap(5, hy + 3, 16, 16, &it.icon16);
        } else {
            let ic = if it.icon_id != 0 {
                it.icon_id
            } else if it.exec_type >= 2 {
                icon::GEAR
            } else {
                icon::APPS
            };
            api.draw_icon(9, hy + 7, ic, COLOR_FILL);
        }

        // Full human-readable package type pill on the right with balanced 3px/2px padding
        let tb = nth_packed_slice(
            b"App\0Service\0Daemon\0Driver\0Module\0",
            it.exec_type.saturating_sub(1).min(4),
        );
        let tw = (api.measure_text(tb, FONT_TOMTHUMB) + 6).min(38);
        let tx = 122 - tw;
        api.fill_rect(tx, hy + 1, tw as u8, 9, COLOR_FILL);
        api.clear_corners(tx, hy + 1, tw as u8, 9);
        api.draw_text(tx + (tw >> 1), hy + 7, tb, FONT_TOMTHUMB, COLOR_CLEAR, ALIGN_CENTER);

        api.draw_text(26, hy + 9, cstr(&it.name), FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);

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
        api.draw_text(26, hy + 17, subslice(&buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

        let auth = cstr(&it.author);
        if !auth.is_empty() {
            let ap = copy_bytes(&mut buf, 0, b"by ");
            let ap = copy_bytes(&mut buf, ap, auth);
            api.draw_text(26, hy + 25, subslice(&buf, 0, ap), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
        }
    }

    // ── Side-by-Side Rounded Action Pills (y = 41..54) ──────────────────────
    let by = 41 - sy;
    draw_pill_btn(api, 4, by, 57, b"Open", st.btn == 0);
    draw_pill_btn(api, 64, by, 57, b"Remove", st.btn == 1);

    0
}

krx_entry!(page_entry);
