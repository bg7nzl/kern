//! P1 Block 1: Borderless File Detail Inspector + Scrollable Hex & ASCII Viewer for `explorer.krx`.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_CLEAR, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KrxApiTable,
    krx_entry, nth_packed_slice,
};
use shared::*;

#[inline(never)]
fn draw_small(api: &KrxApiTable, x: i16, y: i16, s: &[u8]) {
    api.draw_text(x, y, s, FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
}

#[inline(never)]
fn hex_nibble(n: u8) -> u8 {
    let v = n & 0xF;
    if v < 10 { b'0' + v } else { b'A' + v - 10 }
}

fn push_hex4(dst: &mut [u8], mut p: usize, v: u16) -> usize {
    let mut s = 12i32;
    while s >= 0 {
        set_byte(dst, p, hex_nibble((v >> s) as u8));
        p += 1;
        s -= 4;
    }
    p
}

fn detect_format(prev: &[u8], icon_id: u8) -> &'static [u8] {
    let mut idx: u8 = 7;
    if prev.len() >= 4 {
        let id = u32::from_le_bytes([
            byte_at(prev, 0),
            byte_at(prev, 1),
            byte_at(prev, 2),
            byte_at(prev, 3),
        ]);
        if id == 0xFE01_DEC0 {
            idx = 0;
        } else if id == 0x3157_464B {
            idx = 1;
        } else if id == 0x4E41_4843 || id == 0x544E_4F43 || id == 0x454E_4F5A {
            idx = 2;
        }
    }
    if idx == 7 {
        idx = if icon_id == kern_sdk::icon::FILE_CFG {
            3
        } else if icon_id == kern_sdk::icon::APP_RADIO {
            4
        } else if icon_id == kern_sdk::icon::FILE_CALIB {
            5
        } else if icon_id == kern_sdk::icon::FILE_LOG {
            6
        } else {
            7
        };
    }
    nth_packed_slice(
        b"KRX2 Package\0KFW Firmware\0ORTF Table\0Kern Config\0VFO State\0Calib Data\0Text / Log\0Binary File\0",
        idx,
    )
}

fn render_detail(api: &KrxApiTable, st: &State) {
    let ent = unsafe { st.items.get_unchecked((st.sel as usize).min(MAX_ITEMS - 1)) };
    let name = cstr(&ent.name);
    let prev = subslice(&st.preview, 0, st.preview_len as usize);

    // Borderless editorial hero: icon + filename + format + size
    api.draw_icon(4, 11, ent.icon_id, COLOR_FILL);
    api.draw_text(15, 18, name, FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);

    let mut sbuf = [0u8; 10];
    let sz = fmt_size(st.detail_size, &mut sbuf);
    api.draw_text(124, 26, sz, FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
    draw_small(api, 4, 26, detect_format(prev, ent.icon_id));
    api.draw_line(4, 28, 120, 28, COLOR_FILL);

    // Scrollable 3-line Hex or Text/ASCII preview (y = 35, 43, 51)
    if prev.is_empty() {
        draw_small(api, 4, 39, b"(Empty file)");
    } else if st.preview_mode == 0 {
        // 3 rows x 8 bytes = 24 bytes per page
        let mut row = 0usize;
        while row < 3 {
            let base = row * 8;
            if base >= prev.len() {
                break;
            }
            let mut lbuf = [0u8; 32];
            let mut p = push_hex4(&mut lbuf, 0, (st.preview_off + base as u32) as u16);
            set_byte(&mut lbuf, p, b':');
            set_byte(&mut lbuf, p + 1, b' ');
            p += 2;
            let mut col = 0usize;
            while col < 8 && base + col < prev.len() {
                let b = byte_at(prev, base + col);
                set_byte(&mut lbuf, p, hex_nibble(b >> 4));
                set_byte(&mut lbuf, p + 1, hex_nibble(b));
                set_byte(&mut lbuf, p + 2, b' ');
                p += 3;
                col += 1;
            }
            draw_small(api, 4, 35 + (row as i16) * 8, subslice(&lbuf, 0, p.saturating_sub(1)));
            row += 1;
        }
    } else {
        // Text/ASCII mode: 3 rows x 20 printable characters = 60 bytes per page
        let mut row = 0usize;
        while row < 3 {
            let base = row * 20;
            if base >= prev.len() {
                break;
            }
            let mut lbuf = [0u8; 20];
            let mut col = 0usize;
            while col < 20 && base + col < prev.len() {
                let b = byte_at(prev, base + col);
                let ch = if b >= 0x20 && b <= 0x7E { b } else { b'.' };
                set_byte(&mut lbuf, col, ch);
                col += 1;
            }
            draw_small(api, 4, 35 + (row as i16) * 8, subslice(&lbuf, 0, col));
            row += 1;
        }
    }

    // Proportional file scroll indicator when file exceeds one page
    let page_bytes: u32 = if st.preview_mode == 0 { 24 } else { 60 };
    if st.detail_size > page_bytes {
        api.draw_scrollbar(
            125,
            30,
            23,
            (st.preview_off >> 3).min(65535) as u16,
            ((st.detail_size + 7) >> 3).min(65535) as u16,
            (page_bytes >> 3).max(1) as u16,
        );
    }

    api.fill_rect(0, 55, 128, 9, COLOR_CLEAR);
    draw_key_badge(api, 2, 56, b"*", if st.preview_mode == 0 { b"Text" } else { b"Hex" });
    draw_key_badge_right(api, 126, 56, b"M", b"Actions");
}

fn page_entry(_cmd: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    if param.is_null() {
        return 0;
    }
    render_detail(api, unsafe { &*(param as *const State) });
    1
}

krx_entry!(page_entry);
