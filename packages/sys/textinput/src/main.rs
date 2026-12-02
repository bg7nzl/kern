//! `textinput.mod` — Full-Featured Standalone P1 Text Input Module (`hook = "os.textinput"`).
//!
//! Features: Multiline editing, cursor movement, text selection, T9 multi-tap with live
//! character strip, live amateur-radio dictionary suggestions, and quick presets — at 0 B
//! resident MCU Flash cost.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::textinput::{
    FLAG_DIGITS_ONLY, FLAG_SINGLE_LINE, FLAG_UPPER, REQ_PATH, RES_PATH,
};
use kern_sdk::{
    KRX_EV_ENCODER, KRX_EV_KEY, KRX_EV_TICK, KRX_OP_EVENT, KRX_OP_EXIT, KRX_OP_RENDER,
    KRX_OP_START, KrxApiTable, KrxEvent, key, krx_entry, prop,
};
use shared::*;

static mut STATE: TextState = TextState::new();
static mut IO_SCRATCH: [u8; 192] = [0; 192];

fn key_to_digit(k: u8) -> Option<u8> {
    match k {
        key::KEY0 => Some(0),
        key::KEY1 => Some(1),
        key::KEY2 => Some(2),
        key::KEY3 => Some(3),
        key::KEY4 => Some(4),
        key::KEY5 => Some(5),
        key::KEY6 => Some(6),
        key::KEY7 => Some(7),
        key::KEY8 => Some(8),
        key::KEY9 => Some(9),
        _ => None,
    }
}

fn commit_tap(st: &mut TextState) {
    st.tap_key = 0;
    st.tap_idx = 0;
    st.tap_ms = 0;
}

fn delete_selection(st: &mut TextState) -> bool {
    if st.sel_anchor == 0xFF {
        return false;
    }
    let a = st.sel_anchor.min(st.cursor) as usize;
    let b = st.sel_anchor.max(st.cursor) as usize;
    st.sel_anchor = 0xFF;
    if b <= a || b > st.len as usize {
        return false;
    }
    let shift = b - a;
    let mut i = a;
    while i + shift < st.len as usize {
        let v = byte_at(&st.buf, i + shift);
        set_byte(&mut st.buf, i, v);
        i += 1;
    }
    st.len -= shift as u8;
    st.cursor = a as u8;
    true
}

fn insert_char(st: &mut TextState, ch: u8) {
    let _ = delete_selection(st);
    if (st.len as usize) >= (st.max_len as usize) || (st.len as usize) >= MAX_TEXT {
        return;
    }
    let pos = (st.cursor as usize).min(st.len as usize);
    let mut i = st.len as usize;
    while i > pos {
        let prev = byte_at(&st.buf, i - 1);
        set_byte(&mut st.buf, i, prev);
        i -= 1;
    }
    set_byte(&mut st.buf, pos, ch);
    st.len += 1;
    st.cursor = (pos + 1) as u8;
}

fn backspace(st: &mut TextState) {
    commit_tap(st);
    if delete_selection(st) {
        return;
    }
    if st.cursor == 0 || st.len == 0 {
        return;
    }
    let pos = (st.cursor as usize) - 1;
    let mut i = pos;
    while i + 1 < st.len as usize {
        let next = byte_at(&st.buf, i + 1);
        set_byte(&mut st.buf, i, next);
        i += 1;
    }
    st.len -= 1;
    st.cursor -= 1;
}

fn apply_case(st: &TextState, ch: u8, pos: usize) -> u8 {
    if ch < b'a' || ch > b'z' {
        return ch;
    }
    let want_upper = match st.mode {
        MODE_UPPER => true,
        MODE_ABC_TITLE => pos == 0 || matches!(byte_at(&st.buf, pos - 1), b' ' | b'\n'),
        _ => false,
    };
    if want_upper { ch - 32 } else { ch }
}

fn finish_session(api: &KrxApiTable, st: &mut TextState, confirmed: bool) -> u32 {
    commit_tap(st);
    let io = unsafe { &mut *core::ptr::addr_of_mut!(IO_SCRATCH) };
    set_byte(io, 0, st.req_tag);
    set_byte(io, 1, u8::from(confirmed));
    let n = if confirmed { st.len as usize } else { 0 };
    set_byte(io, 2, n as u8);
    if n > 0 {
        let _ = copy_bytes(io, 3, subslice(&st.buf, 0, n));
    }
    let _ = api.write_file(RES_PATH, subslice(io, 0, 3 + n));
    if st.ret_len > 0 {
        let _ = api.launch_pkg_arg(subslice(&st.ret_path, 0, st.ret_len as usize), 0);
        return 1;
    }
    if confirmed {
        api.show_toast(b"Saved Text", 900);
    }
    0
}

fn handle_digit(api: &KrxApiTable, st: &mut TextState, d: u8) {
    let chars = key_chars(d, st.mode);
    if chars.is_empty() {
        return;
    }
    let tk = d + 1;
    if st.tap_key == tk && st.cursor > 0 && chars.len() > 1 {
        let mut next = st.tap_idx + 1;
        if (next as usize) >= chars.len() {
            next = 0;
        }
        // Skip newline in single-line fields
        if st.multiline == 0 && byte_at(chars, next as usize) == b'\n' {
            next = if ((next + 1) as usize) >= chars.len() { 0 } else { next + 1 };
        }
        st.tap_idx = next;
        let pos = (st.cursor as usize) - 1;
        let ch = apply_case(st, byte_at(chars, st.tap_idx as usize), pos);
        set_byte(&mut st.buf, pos, ch);
        st.tap_ms = 650;
    } else {
        commit_tap(st);
        let pos = st.cursor as usize;
        let ch = apply_case(st, byte_at(chars, 0), pos);
        insert_char(st, ch);
        if chars.len() > 1 {
            st.tap_key = tk;
            st.tap_idx = 0;
            st.tap_ms = 650;
        }
    }
    let _ = call_paged(api, PAGE_DICT, st, 0);
}

fn accept_suggestion(st: &mut TextState) {
    if st.sug_len == 0 {
        return;
    }
    commit_tap(st);
    let start = st.sug_word_start as usize;
    let cur = st.cursor as usize;
    // Remove typed partial prefix
    if cur > start {
        st.sel_anchor = start as u8;
        let _ = delete_selection(st);
    }
    let mut i = 0usize;
    while i < st.sug_len as usize {
        insert_char(st, byte_at(&st.sug_buf, i));
        i += 1;
    }
    insert_char(st, b' ');
    st.sug_len = 0;
}

fn on_event(api: &KrxApiTable, st: &mut TextState, ev: &KrxEvent) -> u32 {
    match ev.kind {
        KRX_EV_TICK => {
            st.blink_ticks = st.blink_ticks.wrapping_add(1);
            let mut redraw = (st.blink_ticks & 3) == 0;
            if st.tap_key != 0 {
                let dt = (ev.payload as u16).max(16);
                if st.tap_ms > dt {
                    st.tap_ms -= dt;
                } else {
                    commit_tap(st);
                    redraw = true;
                }
            }
            u32::from(redraw)
        }
        KRX_EV_ENCODER => {
            let dir = if (ev.payload as i32) < 0 { -1i8 } else { 1i8 };
            if st.preset_open != 0 {
                st.preset_sel = ((st.preset_sel as i8 + dir + 8) % 8) as u8;
            } else {
                commit_tap(st);
                let next = (st.cursor as i16 + dir as i16).clamp(0, st.len as i16) as u8;
                st.cursor = next;
                let _ = call_paged(api, PAGE_DICT, st, 0);
            }
            1
        }
        KRX_EV_KEY => {
            if ev.payload == key::STATE_HELD && ev.key == key::EXIT {
                return finish_session(api, st, false);
            }
            if ev.payload != key::STATE_PRESSED {
                return 0;
            }
            let flip = api.prop_get(prop::NAV_LAYOUT) != 0;
            let k = ev.key;

            if st.preset_open != 0 {
                match k {
                    key::EXIT => st.preset_open = 0,
                    key::UP | key::KEY2 => {
                        let d = if k == key::UP && flip { 1i8 } else { -1i8 };
                        st.preset_sel = ((st.preset_sel as i8 + d + 8) % 8) as u8;
                    }
                    key::DOWN | key::KEY8 => {
                        let d = if k == key::DOWN && flip { -1i8 } else { 1i8 };
                        st.preset_sel = ((st.preset_sel as i8 + d + 8) % 8) as u8;
                    }
                    key::MENU | key::KEY5 => {
                        let _ = call_paged(api, PAGE_DICT, st, 1);
                    }
                    _ => {}
                }
                return 1;
            }

            if let Some(d) = key_to_digit(k) {
                handle_digit(api, st, d);
                return 1;
            }
            match k {
                key::STAR => {
                    commit_tap(st);
                    if (st.req_flags & FLAG_DIGITS_ONLY) == 0 {
                        st.mode = if st.mode >= MODE_SYM { 0 } else { st.mode + 1 };
                    }
                    1
                }
                key::HASH => {
                    commit_tap(st);
                    if (st.req_flags & FLAG_DIGITS_ONLY) == 0 {
                        insert_char(st, b' ');
                        st.sug_len = 0;
                    }
                    1
                }
                key::UP => {
                    commit_tap(st);
                    let d = if flip { 1i16 } else { -1i16 };
                    st.cursor = (st.cursor as i16 + d).clamp(0, st.len as i16) as u8;
                    let _ = call_paged(api, PAGE_DICT, st, 0);
                    1
                }
                key::DOWN => {
                    commit_tap(st);
                    let d = if flip { -1i16 } else { 1i16 };
                    st.cursor = (st.cursor as i16 + d).clamp(0, st.len as i16) as u8;
                    let _ = call_paged(api, PAGE_DICT, st, 0);
                    1
                }
                key::SIDE1 => {
                    commit_tap(st);
                    st.preset_open = 1;
                    st.preset_sel = 0;
                    1
                }
                key::SIDE2 => {
                    if st.sug_len > 0 {
                        accept_suggestion(st);
                    } else if st.sel_anchor == 0xFF {
                        st.sel_anchor = st.cursor;
                    } else {
                        st.sel_anchor = 0xFF;
                    }
                    1
                }
                key::EXIT => {
                    if st.len > 0 && (st.cursor > 0 || st.sel_anchor != 0xFF) {
                        backspace(st);
                        let _ = call_paged(api, PAGE_DICT, st, 0);
                        1
                    } else {
                        finish_session(api, st, false)
                    }
                }
                key::MENU => finish_session(api, st, true),
                _ => 0,
            }
        }
        _ => 0,
    }
}

fn app_entry(op: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    let st = unsafe { &mut *core::ptr::addr_of_mut!(STATE) };
    match op {
        KRX_OP_START => {
            let raw = unsafe {
                core::slice::from_raw_parts_mut(
                    st as *mut TextState as *mut u8,
                    core::mem::size_of::<TextState>(),
                )
            };
            fill_bytes(raw, 0);
            st.max_len = 120;
            st.sel_anchor = 0xFF;
            st.multiline = 1;
            set_title(api, b"Text Input");
            // Load structured request from /user/ti.req:
            // [tag, max_len, flags, title_len, ret_len, init_len, title..., ret..., init...]
            let io = unsafe { &mut *core::ptr::addr_of_mut!(IO_SCRATCH) };
            let nr = api.read_file(REQ_PATH, io);
            if nr >= 6 {
                let _ = api.remove_file(REQ_PATH);
                st.req_tag = byte_at(io, 0);
                st.max_len = byte_at(io, 1).clamp(1, MAX_TEXT as u8);
                st.req_flags = byte_at(io, 2);
                if (st.req_flags & FLAG_DIGITS_ONLY) != 0 {
                    st.mode = MODE_DIGITS;
                } else if (st.req_flags & FLAG_UPPER) != 0 {
                    st.mode = MODE_UPPER;
                }
                if (st.req_flags & FLAG_SINGLE_LINE) != 0 {
                    st.multiline = 0;
                }
                let t_len = (byte_at(io, 3) as usize).min(16);
                let r_len = (byte_at(io, 4) as usize).min(32);
                let i_len = (byte_at(io, 5) as usize).min(st.max_len as usize);
                let mut pos = 6usize;
                if pos + t_len <= nr && t_len > 0 {
                    let _ = copy_bytes(&mut st.title, 0, subslice(io, pos, pos + t_len));
                    set_title(api, subslice(&st.title, 0, t_len));
                }
                pos += t_len;
                if pos + r_len <= nr && r_len > 0 {
                    let _ = copy_bytes(&mut st.ret_path, 0, subslice(io, pos, pos + r_len));
                    st.ret_len = r_len as u8;
                }
                pos += r_len;
                if pos + i_len <= nr && i_len > 0 {
                    let _ = copy_bytes(&mut st.buf, 0, subslice(io, pos, pos + i_len));
                    st.len = i_len as u8;
                    st.cursor = i_len as u8;
                }
            }
            1
        }
        KRX_OP_EVENT => {
            if param.is_null() {
                0
            } else {
                on_event(api, st, unsafe { &*(param as *const KrxEvent) })
            }
        }
        KRX_OP_RENDER => {
            api.clear();
            let _ = call_paged(api, PAGE_RENDER, st, 0);
            1
        }
        KRX_OP_EXIT => 1,
        _ => 0,
    }
}

krx_entry!(app_entry);
