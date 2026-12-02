//! P1 Block 1 (`page_inspect.rs`): Full Permissions & Package Details (Scroll 1..=2).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_CLEAR, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KrxApiTable,
    krx_entry, nth_packed_slice,
};
use shared::*;

#[inline(never)]
fn draw_kv(api: &KrxApiTable, y: i16, k: &[u8], v: &[u8]) {
    api.draw_text(4, y, k, FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    api.draw_text(119, y, v, FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
}

fn page_entry(_op: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    if param.is_null() {
        return 0;
    }
    let st = unsafe { &*(param as *const State) };
    let it = selected_item(st);
    let mut buf = [0u8; 32];

    let title: &[u8] = if st.detail_scroll == 1 {
        b"Permissions"
    } else {
        b"Package Details"
    };
    api.draw_text(4, 17, title, FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);
    let mut x = 4i16;
    while x < 120 {
        api.fill_rect(x, 20, 2, 1, COLOR_FILL);
        x += 4;
    }

    if st.detail_scroll == 1 {
        const CAP_NAMES: &[u8] =
            b"Radio RX\0Transmit PA\0Storage Read\0Storage Write\0Display\0Serial/Wire\0Power\0Keypad\0Task Control\0Preferences\0";
        const CAP_BITS: [u8; 10] = [0, 1, 2, 3, 5, 6, 10, 18, 19, 25];
        let mut row = 0i16;
        let mut ci = 0usize;
        while ci < 10 && row < 4 {
            let bit = unsafe { *CAP_BITS.get_unchecked(ci) };
            if (it.caps & (1u32 << bit)) != 0 {
                draw_kv(
                    api,
                    29 + row * 9,
                    nth_packed_slice(CAP_NAMES, ci as u8),
                    b"Allowed",
                );
                row += 1;
            }
            ci += 1;
        }
        if row == 0 {
            api.draw_text(60, 40, b"Sandboxed (No HW)", FONT_TOMTHUMB, COLOR_FILL, 1);
        }
    } else {
        let tname = nth_packed_slice(
            b"Application\0Service\0Daemon\0Driver\0System Module\0",
            it.exec_type.saturating_sub(1).min(4),
        );
        draw_kv(api, 29, b"Type", tname);

        let pname = nth_packed_slice(
            b"N0 Fixed\0P0 Leaf\0N1 Native\0P1 Paged\0",
            it.profile.wrapping_sub(0x10).min(3),
        );
        draw_kv(api, 38, b"Profile", pname);

        let p = push_u32(api, &mut buf, 0, it.size);
        let p = copy_bytes(&mut buf, p, b" B");
        draw_kv(api, 47, b"Size", subslice(&buf, 0, p));

        let p = push_hex32(&mut buf, 0, it.crc32);
        draw_kv(api, 56, b"CRC-32", subslice(&buf, 0, p));
    }

    api.fill_rect(0, 0, 128, 8, COLOR_CLEAR);
    0
}

krx_entry!(page_entry);
