//! P1 Block 0 (`page_hero.rs`): Polished Hero Card + Actions (Scroll 0).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_CLEAR, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KrxApiTable,
    icon, krx_entry, nth_packed_slice,
};
use shared::*;

#[inline(never)]
fn txt(api: &KrxApiTable, x: i16, y: i16, s: &[u8], font: u8, align: i16) {
    api.draw_text(x, y, s, font, COLOR_FILL, align);
}

fn page_entry(_op: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    if param.is_null() {
        return 0;
    }
    let st = unsafe { &*(param as *const State) };
    let it = selected_item(st);
    let mut buf = [0u8; 40];

    let hy = 10i16;
    let tx: i16 = if st.has_icon16 != 0 {
        api.draw_bitmap(4, hy, 16, 16, &st.detail_icon16);
        24
    } else {
        let ic = if it.icon_id != 0 {
            it.icon_id
        } else if it.exec_type <= 1 {
            icon::APPS
        } else {
            icon::SYSTEM
        };
        api.draw_icon(5, hy + 4, ic, COLOR_FILL);
        17
    };
    txt(api, tx, hy + 7, cstr(&it.name), FONT_MUMATRIX, ALIGN_LEFT);
    let tb = nth_packed_slice(
        b"APP\0SVC\0DMN\0DRV\0MOD\0",
        it.exec_type.saturating_sub(1).min(4),
    );
    api.draw_tag_badge(100, hy, tb, true);

    set_byte(&mut buf, 0, b'v');
    let p = push_u16_dec(&mut buf, 1, it.ver[0] as u16, false);
    set_byte(&mut buf, p, b'.');
    let p = push_u16_dec(&mut buf, p + 1, it.ver[1] as u16, false);
    set_byte(&mut buf, p, b'.');
    let p = push_u16_dec(&mut buf, p + 1, it.ver[2] as u16, false);
    let p = copy_bytes(&mut buf, p, b" ");
    let p = push_size_short(&mut buf, p, it.size);
    let auth = cstr(&it.author);
    let p = if !auth.is_empty() && p + 2 < 36 {
        let p = copy_bytes(&mut buf, p, b" ");
        copy_bytes(&mut buf, p, auth)
    } else {
        p
    };
    txt(api, tx, hy + 15, subslice(&buf, 0, p), FONT_TOMTHUMB, ALIGN_LEFT);

    let mut x = 4i16;
    while x < 120 {
        api.fill_rect(x, hy + 18, 2, 1, COLOR_FILL);
        x += 4;
    }

    let p = copy_bytes(&mut buf, 0, b"/apps/");
    let p = copy_bytes(&mut buf, p, cstr(&it.file));
    txt(api, 4, 36, subslice(&buf, 0, p), FONT_TOMTHUMB, ALIGN_LEFT);
    let prof = nth_packed_slice(b"N0\0P0\0N1\0P1\0", it.profile.wrapping_sub(0x10).min(3));
    txt(api, 119, 36, prof, FONT_TOMTHUMB, ALIGN_RIGHT);

    let p = copy_bytes(&mut buf, 0, b"ABI v");
    let p = push_u16_dec(&mut buf, p, it.abi as u16, false);
    let seal_s: &[u8] = if it.signed != 0 { b"  Signed" } else { b"  Unsigned" };
    let p = copy_bytes(&mut buf, p, seal_s);
    txt(api, 4, 44, subslice(&buf, 0, p), FONT_TOMTHUMB, ALIGN_LEFT);
    txt(api, 119, 44, b"v More", FONT_TOMTHUMB, ALIGN_RIGHT);

    let launch_lbl: &[u8] = if it.exec_type >= 2 { b"Run" } else { b"Launch" };
    api.draw_capsule_button(4, 49, 55, 12, launch_lbl, st.btn == 0);
    api.draw_capsule_button(63, 49, 56, 12, b"Remove", st.btn == 1);

    api.fill_rect(0, 0, 128, 8, COLOR_CLEAR);
    0
}

krx_entry!(page_entry);
