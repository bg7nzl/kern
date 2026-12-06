//! P1 Block 1: Borderless File Detail Inspector & Preview for `explorer.krx`.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::util::draw_key_badge;
use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_CLEAR, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB, KrxApiTable,
    krx_entry, nth_packed_slice,
};
use shared::*;

#[inline(never)]
fn key_badge(api: &KrxApiTable, x: i16, key: &[u8], lbl: &[u8]) {
    draw_key_badge(api, x, 56, key, lbl);
}

#[inline(never)]
fn hex_nibble(n: u8) -> u8 {
    let v = n & 0xF;
    if v < 10 { b'0' + v } else { b'A' + v - 10 }
}

fn detect_format(prev: &[u8], icon_id: u8) -> &'static [u8] {
    let idx: u8 = if prev.len() >= 4 {
        let id = u32::from_le_bytes([
            byte_at(prev, 0),
            byte_at(prev, 1),
            byte_at(prev, 2),
            byte_at(prev, 3),
        ]);
        if id == 0xFE01_DEC0 {
            0
        } else if id == 0x3157_464B {
            1
        } else if id == 0x4E41_4843 || id == 0x544E_4F43 || id == 0x454E_4F5A {
            2
        } else if icon_id == kern_sdk::icon::FILE_CFG {
            3
        } else if icon_id == kern_sdk::icon::APP_RADIO {
            4
        } else {
            5
        }
    } else if icon_id == kern_sdk::icon::FILE_CFG {
        3
    } else if icon_id == kern_sdk::icon::APP_RADIO {
        4
    } else {
        5
    };
    nth_packed_slice(
        b"KRX2 Executable\0KFW Firmware\0ORTF Table\0Kern Config\0VFO State\0Binary File\0",
        idx,
    )
}

#[inline(never)]
fn draw_action_pill(api: &KrxApiTable, x: i16, y: i16, w: u8, label: &[u8], sel: bool) {
    if sel {
        api.fill_rect(x, y, w, 11, COLOR_FILL);
    } else {
        api.draw_rect(x, y, w, 11, COLOR_FILL);
    }
    api.clear_corners(x, y, w, 11);
    api.draw_text(
        x + 6,
        y + 8,
        label,
        FONT_TOMTHUMB,
        if sel { COLOR_CLEAR } else { COLOR_FILL },
        ALIGN_LEFT,
    );
}

fn render_detail(api: &KrxApiTable, st: &State) {
    let ent = unsafe { st.items.get_unchecked((st.sel as usize).min(MAX_ITEMS - 1)) };
    let name = cstr(&ent.name);
    let path = subslice(&st.cur_path, 0, st.cur_path_len as usize);
    let prev = subslice(&st.preview, 0, st.preview_len as usize);

    // Borderless editorial hero: icon + title + format + size
    api.draw_icon(4, 12, ent.icon_id, COLOR_FILL);
    api.draw_text(15, 19, name, FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);

    let mut sbuf = [0u8; 10];
    let sz = fmt_size(st.detail_size, &mut sbuf);
    api.draw_text(124, 27, sz, FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
    api.draw_text(
        4,
        27,
        detect_format(prev, ent.icon_id),
        FONT_TOMTHUMB,
        COLOR_FILL,
        ALIGN_LEFT,
    );

    // Compact 8-byte hex preview strip
    let mut hbuf = [0u8; 24];
    let n = prev.len().min(8);
    let mut i = 0usize;
    let mut p = 0usize;
    while i < n {
        let b = byte_at(prev, i);
        set_byte(&mut hbuf, p, hex_nibble(b >> 4));
        set_byte(&mut hbuf, p + 1, hex_nibble(b));
        set_byte(&mut hbuf, p + 2, b' ');
        p += 3;
        i += 1;
    }
    if p > 0 {
        api.draw_text(
            4,
            37,
            subslice(&hbuf, 0, p - 1),
            FONT_TOMTHUMB,
            COLOR_FILL,
            ALIGN_LEFT,
        );
    } else {
        api.draw_text(4, 37, path, FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    }

    // Two clean pill actions
    let open_lbl = if ent.icon_id == kern_sdk::icon::APPS {
        b"Launch" as &[u8]
    } else {
        b"HexView" as &[u8]
    };
    draw_action_pill(api, 4, 43, 56, open_lbl, st.btn == 0);
    draw_action_pill(api, 66, 43, 56, b"Delete", st.btn == 1);

    key_badge(api, 4, b"M", b"Run");
    key_badge(api, 52, b"EXIT", b"Back");
}

fn page_entry(_cmd: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    if param.is_null() {
        return 0;
    }
    render_detail(api, unsafe { &*(param as *const State) });
    1
}

krx_entry!(page_entry);
