//! P1 Block 0 (`page_hero.rs`): Minimalist Kern Hero Card + Actions (Scroll 0).
//!
//! Matches Kern's 128×64 visual language cleanly:
//! - `16×16` package artwork + bold `FONT_MUMATRIX` title + subtle right-aligned type label
//! - Clean 2-line metadata (`vX.Y.Z · size · Signed`, `/apps/file · P1`)
//! - Balanced 13px rounded `FONT_MUMATRIX` action pills (`Launch` / `Remove`) matching Settings row height.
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
    let h = 13u8;
    if active {
        api.fill_rect(x, y, w, h, COLOR_FILL);
        api.clear_corners(x, y, w, h);
        api.draw_text(
            x + ((w as i16) >> 1),
            y + 9,
            label,
            FONT_MUMATRIX,
            COLOR_CLEAR,
            ALIGN_CENTER,
        );
    } else {
        api.draw_rect(x, y, w, h, COLOR_FILL);
        api.clear_corners(x, y, w, h);
        api.draw_text(
            x + ((w as i16) >> 1),
            y + 9,
            label,
            FONT_MUMATRIX,
            COLOR_FILL,
            ALIGN_CENTER,
        );
    }
}

fn page_entry(_op: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    if param.is_null() {
        return 0;
    }
    let st = unsafe { &*(param as *const State) };
    let it = selected_item(st);
    let mut buf = [0u8; 40];

    // Top Hero Header (y = 10..26)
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

    // Bold title + clean minimalist type label (no clunky box)
    api.draw_text(tx, hy + 7, cstr(&it.name), FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);
    let tb = nth_packed_slice(
        b"App\0Service\0Daemon\0Driver\0Module\0",
        it.exec_type.saturating_sub(1).min(4),
    );
    api.draw_text(120, hy + 7, tb, FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);

    // Subtitle line 1: `vX.Y.Z  size  [Signed]`
    set_byte(&mut buf, 0, b'v');
    let p = push_u16_dec(&mut buf, 1, it.ver[0] as u16, false);
    set_byte(&mut buf, p, b'.');
    let p = push_u16_dec(&mut buf, p + 1, it.ver[1] as u16, false);
    set_byte(&mut buf, p, b'.');
    let p = push_u16_dec(&mut buf, p + 1, it.ver[2] as u16, false);
    let p = copy_bytes(&mut buf, p, b"  ");
    let p = push_size_short(&mut buf, p, it.size);
    let p = if it.signed != 0 {
        copy_bytes(&mut buf, p, b"  Signed")
    } else {
        p
    };
    api.draw_text(tx, hy + 15, subslice(&buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

    // Subtle hairline divider
    api.fill_rect(4, 30, 116, 1, COLOR_FILL);

    // Metadata line: `/apps/file` (left) | `P1  v5` (right)
    let p = copy_bytes(&mut buf, 0, b"/apps/");
    let p = copy_bytes(&mut buf, p, cstr(&it.file));
    api.draw_text(4, 40, subslice(&buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    let prof = nth_packed_slice(b"N0\0P0\0N1\0P1\0", it.profile.wrapping_sub(0x10).min(3));
    let p = copy_bytes(&mut buf, 0, prof);
    let p = copy_bytes(&mut buf, p, b" v");
    let p = push_u16_dec(&mut buf, p, it.abi as u16, false);
    api.draw_text(120, 40, subslice(&buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);

    // Two balanced 13px rounded action pills matching Settings row height (y = 48..61)
    draw_pill_btn(api, 4, 48, 56, b"Launch", st.btn == 0);
    draw_pill_btn(api, 64, 48, 56, b"Remove", st.btn == 1);
    0
}

krx_entry!(page_entry);
