//! P1 Block 0 (`page_hero.rs`): Native Kern Hero Card + Actions (Scroll 0).
//!
//! Matches Kern's 128×64 visual language:
//! - `16×16` package artwork + bold `FONT_MUMATRIX` title + subtle right-aligned outlined type tag
//! - Metadata hierarchy (`vX.Y.Z · size`, `/apps/file` + `P1 · ABI v5`, `Signed · author`)
//! - Full-weight `FONT_MUMATRIX` rounded action buttons (`[ Launch ]` / `[ Remove ]`) with
//!   clean optical centering and crisp focused/unfocused contrast.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_CENTER, ALIGN_LEFT, ALIGN_RIGHT, COLOR_CLEAR, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB,
    KrxApiTable, icon, krx_entry, nth_packed_slice,
};
use shared::*;

#[inline(never)]
fn txt(api: &KrxApiTable, x: i16, y: i16, s: &[u8], font: u8, color: u8, align: i16) {
    api.draw_text(x, y, s, font, color, align);
}

#[inline(never)]
fn clear_corners(api: &KrxApiTable, x: i16, y: i16, w: u8, h: u8) {
    let wi = w as i16;
    let hi = h as i16;
    api.fill_rect(x, y, 1, 1, COLOR_CLEAR);
    api.fill_rect(x + wi - 1, y, 1, 1, COLOR_CLEAR);
    api.fill_rect(x, y + hi - 1, 1, 1, COLOR_CLEAR);
    api.fill_rect(x + wi - 1, y + hi - 1, 1, 1, COLOR_CLEAR);
}

/// Crisp right-aligned outlined micro-badge (`1px` rounded frame, `TOMTHUMB` centered).
#[inline(never)]
fn draw_type_tag(api: &KrxApiTable, right_x: i16, y: i16, label: &[u8]) {
    let w = (label.len() as u8) * 4 + 5;
    let x = right_x - (w as i16);
    let h = 9u8;
    api.fill_rect(x, y, w, h, COLOR_CLEAR);
    api.draw_rect(x, y, w, h, COLOR_FILL);
    clear_corners(api, x, y, w, h);
    txt(api, x + ((w as i16) >> 1), y + 7, label, FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
}

/// Native Kern rounded action button with bold `FONT_MUMATRIX` centered typography.
#[inline(never)]
fn draw_action_btn(api: &KrxApiTable, x: i16, y: i16, w: u8, h: u8, label: &[u8], active: bool) {
    if active {
        api.fill_rect(x, y, w, h, COLOR_FILL);
        clear_corners(api, x, y, w, h);
        txt(api, x + ((w as i16) >> 1), y + 9, label, FONT_MUMATRIX, COLOR_CLEAR, ALIGN_CENTER);
    } else {
        api.fill_rect(x, y, w, h, COLOR_CLEAR);
        api.draw_rect(x, y, w, h, COLOR_FILL);
        clear_corners(api, x, y, w, h);
        txt(api, x + ((w as i16) >> 1), y + 9, label, FONT_MUMATRIX, COLOR_FILL, ALIGN_CENTER);
    }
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

    // Bold title + subtle right-aligned outlined type tag (`APP` / `MOD` / `SVC` / `DMN`)
    txt(api, tx, hy + 7, cstr(&it.name), FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);
    let tb = nth_packed_slice(
        b"APP\0SVC\0DMN\0DRV\0MOD\0",
        it.exec_type.saturating_sub(1).min(4),
    );
    draw_type_tag(api, 119, hy, tb);

    // Subtitle: `vX.Y.Z · size`
    set_byte(&mut buf, 0, b'v');
    let p = push_u16_dec(&mut buf, 1, it.ver[0] as u16, false);
    set_byte(&mut buf, p, b'.');
    let p = push_u16_dec(&mut buf, p + 1, it.ver[1] as u16, false);
    set_byte(&mut buf, p, b'.');
    let p = push_u16_dec(&mut buf, p + 1, it.ver[2] as u16, false);
    let p = copy_bytes(&mut buf, p, b"  ");
    let p = push_size_short(&mut buf, p, it.size);
    txt(api, tx, hy + 15, subslice(&buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

    // Dotted horizontal rule
    let mut x = 4i16;
    while x < 119 {
        api.fill_rect(x, 29, 2, 1, COLOR_FILL);
        x += 4;
    }

    // Row 1: `/apps/file` (left) | `P1  ABI v5` (right)
    let p = copy_bytes(&mut buf, 0, b"/apps/");
    let p = copy_bytes(&mut buf, p, cstr(&it.file));
    txt(api, 4, 37, subslice(&buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    let prof = nth_packed_slice(b"N0\0P0\0N1\0P1\0", it.profile.wrapping_sub(0x10).min(3));
    let p = copy_bytes(&mut buf, 0, prof);
    let p = copy_bytes(&mut buf, p, b" v");
    let p = push_u16_dec(&mut buf, p, it.abi as u16, false);
    txt(api, 119, 37, subslice(&buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);

    // Row 2: `Signed · author` (left) | `v More` (right)
    let seal_s: &[u8] = if it.signed != 0 { b"Signed" } else { b"Unsigned" };
    let mut p = copy_bytes(&mut buf, 0, seal_s);
    let auth = cstr(&it.author);
    if !auth.is_empty() && p + 2 < 24 {
        p = copy_bytes(&mut buf, p, b"  ");
        p = copy_bytes(&mut buf, p, auth);
    }
    txt(api, 4, 45, subslice(&buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    txt(api, 119, 45, b"v More", FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);

    // Native full-weight MUMATRIX rounded action buttons
    let launch_lbl: &[u8] = if it.exec_type >= 2 { b"Run" } else { b"Launch" };
    draw_action_btn(api, 4, 50, 56, 12, launch_lbl, st.btn == 0);
    draw_action_btn(api, 63, 50, 56, 12, b"Remove", st.btn == 1);

    api.fill_rect(0, 0, 128, 8, COLOR_CLEAR);
    0
}

krx_entry!(page_entry);
