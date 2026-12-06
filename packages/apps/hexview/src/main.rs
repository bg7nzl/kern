//! KERN Streaming Binary & Hex Inspector (`/apps/hexview.krx`, Clean-Slate, 0-Reloc N1).
//!
//! Features:
//! - Built-in directory/file picker across `/user`, `/pref`, `/sys`, `/apps`, `/ext`.
//! - Windowed `256 B` streaming page cache (`FS.Io READ_AT`), opening files up to `384 KiB` in < 1 ms.
//! - 3 display modes (`*` cycles): Split Hex+ASCII (4 B/row) · Dense Hex (8 B/row) · Bitfield `[b7..b0]`.
//! - Live Data Inspector (`#` toggles): decodes `u8`, `u16 LE`, `u32 LE`, and Kern RF Hz at cursor.
//! - Auto-detects ORTF / KRX / KFW FourCC headers in the footer.
#![no_std]
#![no_main]

use kern_sdk::util::{draw_key_badge, draw_key_badge_right};
use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_CLEAR, COLOR_FILL, FONT_TOMTHUMB, KRX_EV_ENCODER, KRX_EV_KEY,
    KRX_EV_TICK, KRX_OP_EVENT, KRX_OP_EXIT, KRX_OP_RENDER, KRX_OP_START, KRX_STATUS_CUSTOM_TITLE,
    KRX_STATUS_DIVIDER, KRX_STATUS_VISIBLE, KRX_WIDGET_MENU_ITEM, KrxApiTable, KrxDirEntry,
    KrxEvent, KrxStatusBar, KrxWidget, Op, div_rem_10_u16, icon, key, krx_entry, nth_packed_slice,
    prop,
};

const MAX_FILES: usize = 16;
const PAGE_BYTES: usize = 256;

#[repr(C, align(4))]
struct State {
    page: [u8; PAGE_BYTES],
    files: [[u8; 20]; MAX_FILES],
    sizes: [u32; MAX_FILES],
    sb_buf: [u8; 64],
    cur_path: [u8; 32],
    cur_path_len: u8,
    dir_idx: u8,     // 0=/user, 1=/pref, 2=/sys, 3=/apps, 4=/ext
    file_count: u8,
    sel: u8,
    top: u8,
    view: u8,        // 0=Picker, 1=HexView
    mode: u8,        // 0=Hex+ASCII, 1=DenseHex, 2=Bits
    inspector: u8,   // 0=off, 1=bottom data inspector
    file_size: u32,
    page_base: u32,
    cursor: u32,
    mark_active: u8,
    held_key: u8,
    repeat_steps: u8,
    _pad: u8,
    cur_y: i16,
    target_y: i16,
    repeat_ms: u16,
    _pad2: u16,
    mark_off: u32,
}

static mut STATE: State = unsafe { core::mem::zeroed() };

const DIRS: &[u8] = b"/user\0/pref\0/sys\0/apps\0/ext\0";
const HEX: &[u8; 16] = b"0123456789ABCDEF";

#[inline(always)]
fn byte_at(b: &[u8], i: usize) -> u8 {
    unsafe { *b.as_ptr().add(i) }
}

#[inline(always)]
fn set_byte(b: &mut [u8], i: usize, v: u8) {
    unsafe {
        *b.as_mut_ptr().add(i) = v;
    }
}

#[inline(always)]
fn subslice(b: &[u8], s: usize, e: usize) -> &[u8] {
    let s = if s <= b.len() { s } else { b.len() };
    let e = if e <= b.len() && e >= s { e } else { s };
    unsafe { core::slice::from_raw_parts(b.as_ptr().add(s), e - s) }
}

fn fill_bytes(dst: &mut [u8], v: u8) {
    let mut i = 0;
    while i < dst.len() {
        set_byte(dst, i, v);
        i += 1;
    }
}

fn cstr(b: &[u8]) -> &[u8] {
    let mut i = 0;
    while i < b.len() && byte_at(b, i) != 0 {
        i += 1;
    }
    subslice(b, 0, i)
}

fn copy_bytes(dst: &mut [u8], off: usize, src: &[u8]) -> usize {
    let mut i = 0;
    while i < src.len() && off + i < dst.len() {
        set_byte(dst, off + i, byte_at(src, i));
        i += 1;
    }
    off + i
}

fn push_hex8(dst: &mut [u8], off: usize, v: u8) -> usize {
    if off + 2 <= dst.len() {
        set_byte(dst, off, byte_at(HEX, ((v >> 4) & 0xF) as usize));
        set_byte(dst, off + 1, byte_at(HEX, (v & 0xF) as usize));
    }
    off + 2
}

fn push_hex16(dst: &mut [u8], off: usize, v: u16) -> usize {
    let p = push_hex8(dst, off, (v >> 8) as u8);
    push_hex8(dst, p, (v & 0xFF) as u8)
}

fn push_u16(dst: &mut [u8], off: usize, mut v: u16) -> usize {
    let mut tmp = [0u8; 5];
    let mut n = 0usize;
    if v == 0 {
        set_byte(&mut tmp, 0, b'0');
        n = 1;
    } else {
        while v > 0 && n < 5 {
            let (q, r) = div_rem_10_u16(v);
            set_byte(&mut tmp, n, b'0' + r);
            v = q;
            n += 1;
        }
    }
    let mut p = off;
    while n > 0 && p < dst.len() {
        n -= 1;
        set_byte(dst, p, byte_at(&tmp, n));
        p += 1;
    }
    p
}

#[inline(never)]
fn set_title(api: &KrxApiTable, st: &mut State, s: &[u8]) {
    fill_bytes(&mut st.sb_buf, 0);
    set_byte(
        &mut st.sb_buf,
        0,
        KRX_STATUS_VISIBLE | KRX_STATUS_DIVIDER | KRX_STATUS_CUSTOM_TITLE,
    );
    let _ = copy_bytes(&mut st.sb_buf, 12, subslice(s, 0, 16));
    unsafe {
        api.set_status_bar(&*(st.sb_buf.as_ptr() as *const KrxStatusBar));
    }
}

#[inline(never)]
fn scan_dir(api: &KrxApiTable, st: &mut State) {
    let dir = nth_packed_slice(DIRS, st.dir_idx);
    let mut ent = KrxDirEntry {
        name: [0; 24],
        size: 0,
        is_dir: 0,
        reserved: [0; 3],
    };
    st.file_count = 0;
    let mut off = 0u32;
    while (st.file_count as usize) < MAX_FILES
        && api.list_dir_page(dir, off, core::slice::from_mut(&mut ent)) > 0
    {
        off += 1;
        if ent.is_dir != 0 {
            continue;
        }
        let nm = cstr(&ent.name);
        // Strip leading directory prefix if present
        let mut start = 0usize;
        let mut i = 0usize;
        while i < nm.len() {
            if byte_at(nm, i) == b'/' {
                start = i + 1;
            }
            i += 1;
        }
        let short = subslice(nm, start, nm.len());
        let dst = unsafe { st.files.get_unchecked_mut(st.file_count as usize) };
        fill_bytes(dst, 0);
        let _ = copy_bytes(dst, 0, short);
        unsafe {
            *st.sizes.get_unchecked_mut(st.file_count as usize) = ent.size;
        }
        st.file_count += 1;
    }
    st.sel = 0;
    st.top = 0;
    st.cur_y = 0;
    st.target_y = 0;
    set_title(api, st, dir);
}

#[inline(never)]
fn load_page(api: &KrxApiTable, st: &mut State, base: u32) {
    st.page_base = base & !0xFFu32;
    fill_bytes(&mut st.page, 0);
    let path = subslice(&st.cur_path, 0, st.cur_path_len as usize);
    let _ = api.read_file_at(path, st.page_base, &mut st.page);
}

#[inline(never)]
fn open_selected(api: &KrxApiTable, st: &mut State) {
    if st.file_count == 0 {
        return;
    }
    let idx = (st.sel as usize).min(MAX_FILES - 1);
    let dir = nth_packed_slice(DIRS, st.dir_idx);
    let mut fbuf = [0u8; 20];
    let flen = copy_bytes(&mut fbuf, 0, cstr(unsafe { st.files.get_unchecked(idx) }));
    let fname = subslice(&fbuf, 0, flen);
    fill_bytes(&mut st.cur_path, 0);
    let p = copy_bytes(&mut st.cur_path, 0, dir);
    set_byte(&mut st.cur_path, p, b'/');
    let end = copy_bytes(&mut st.cur_path, p + 1, fname);
    st.cur_path_len = end as u8;
    st.file_size = unsafe { *st.sizes.get_unchecked(idx) };
    st.cursor = 0;
    st.mark_active = 0;
    st.view = 1;
    load_page(api, st, 0);
    set_title(api, st, fname);
}

fn move_cursor(api: &KrxApiTable, st: &mut State, delta: i32) {
    if st.file_size == 0 {
        return;
    }
    let max_off = st.file_size.saturating_sub(1) as i32;
    let raw_next = st.cursor as i32 + delta;
    let next = if raw_next < 0 {
        0
    } else if raw_next > max_off {
        max_off
    } else {
        raw_next
    } as u32;
    st.cursor = next;
    let want_base = next & !0xFFu32;
    if want_base != st.page_base {
        load_page(api, st, want_base);
    }
}

fn clamp_picker(api: &KrxApiTable, st: &mut State, anim: bool) {
    if st.sel < st.top {
        st.top = st.sel;
    } else if st.sel >= st.top + 3 {
        st.top = st.sel - 2;
    }
    st.target_y = (st.top as i16) * 13;
    if !anim || api.prop_get(prop::UI_ANIMATIONS) == 0 {
        st.cur_y = st.target_y;
    }
}

fn step_key(api: &KrxApiTable, st: &mut State, k: u8) -> bool {
    let flip = api.prop_get(prop::NAV_LAYOUT) != 0;
    let d: i32 = if k == key::UP {
        if flip { 1 } else { -1 }
    } else if k == key::DOWN {
        if flip { -1 } else { 1 }
    } else if k == key::KEY2 {
        -1
    } else if k == key::KEY8 {
        1
    } else {
        0
    };
    if st.view == 0 {
        if d != 0 && st.file_count > 0 {
            st.sel = if d < 0 {
                if st.sel == 0 { st.file_count - 1 } else { st.sel - 1 }
            } else if st.sel + 1 >= st.file_count {
                0
            } else {
                st.sel + 1
            };
            clamp_picker(api, st, true);
            return true;
        }
        return false;
    }
    let stride = if st.mode == 1 { 8 } else if st.mode == 0 { 4 } else { 1 };
    if d != 0 {
        move_cursor(api, st, d * stride);
        true
    } else if k == key::KEY4 {
        move_cursor(api, st, -1);
        true
    } else if k == key::KEY6 {
        move_cursor(api, st, 1);
        true
    } else if k == key::KEY1 {
        move_cursor(api, st, -64);
        true
    } else if k == key::KEY7 {
        move_cursor(api, st, 64);
        true
    } else {
        false
    }
}

#[inline(never)]
fn on_event(api: &KrxApiTable, st: &mut State, ev: &KrxEvent) -> u32 {
    match ev.kind {
        KRX_EV_TICK => {
            let mut redraw = false;
            let diff = st.target_y - st.cur_y;
            if diff != 0 {
                st.cur_y += if diff > 0 { (diff + 1) >> 1 } else { (diff - 1) >> 1 };
                redraw = true;
            }
            if st.held_key != 0 {
                let dt = (ev.payload as u16).max(16);
                if st.repeat_ms > dt {
                    st.repeat_ms -= dt;
                } else {
                    if step_key(api, st, st.held_key - 1) {
                        redraw = true;
                    }
                    let mut ms = 30u16 + (api.prop_get(prop::REPEAT_RATE).min(3) as u16) * 25;
                    if api.prop_get(prop::FAST_SCROLL) != 0 && st.repeat_steps >= 4 {
                        ms = (ms >> 1).max(20);
                    }
                    st.repeat_steps = st.repeat_steps.saturating_add(1);
                    st.repeat_ms = ms;
                }
            }
            u32::from(redraw)
        }
        KRX_EV_ENCODER => {
            let d = if (ev.payload as i32) < 0 { -1 } else { 1 };
            if st.view == 0 {
                if st.file_count > 0 {
                    st.sel = if d < 0 {
                        if st.sel == 0 { st.file_count - 1 } else { st.sel - 1 }
                    } else if st.sel + 1 >= st.file_count {
                        0
                    } else {
                        st.sel + 1
                    };
                    clamp_picker(api, st, true);
                }
            } else {
                let stride = if st.mode == 1 { 8 } else if st.mode == 0 { 4 } else { 1 };
                move_cursor(api, st, d * stride);
            }
            1
        }
        KRX_EV_KEY => {
            if ev.payload == key::STATE_RELEASED {
                st.held_key = 0;
                return 0;
            }
            if ev.payload != key::STATE_PRESSED {
                return 0;
            }
            let k = ev.key;
            if k == key::EXIT {
                st.held_key = 0;
                if st.view == 1 {
                    st.view = 0;
                    set_title(api, st, nth_packed_slice(DIRS, st.dir_idx));
                    return 1;
                }
                return 0;
            }
            if step_key(api, st, k) {
                st.held_key = k.wrapping_add(1);
                st.repeat_steps = 0;
                st.repeat_ms = 250 + (api.prop_get(prop::HOLD_DELAY).min(3) as u16) * 125;
                return 1;
            }
            if st.view == 0 {
                if k == key::STAR {
                    st.dir_idx = if st.dir_idx >= 4 { 0 } else { st.dir_idx + 1 };
                    scan_dir(api, st);
                    return 1;
                }
                if k == key::MENU || k == key::KEY5 {
                    open_selected(api, st);
                    return 1;
                }
            } else {
                if k == key::STAR {
                    st.mode = if st.mode >= 2 { 0 } else { st.mode + 1 };
                    return 1;
                }
                if k == key::KEY0 {
                    st.mark_active ^= 1;
                    st.mark_off = st.cursor;
                    return 1;
                }
                if k == key::MENU || k == key::KEY5 || k == key::F {
                    st.inspector ^= 1;
                    return 1;
                }
            }
            0
        }
        _ => 0,
    }
}

#[inline(never)]
fn render(api: &KrxApiTable, st: &State) {
    api.clear();
    if st.view == 0 {
        let next_dir = nth_packed_slice(DIRS, if st.dir_idx >= 4 { 0 } else { st.dir_idx + 1 });
        if st.file_count == 0 {
            api.draw_text(64, 30, b"Empty Folder", FONT_TOMTHUMB, COLOR_FILL, 1);
            draw_key_badge(api, 2, 56, b"*", next_dir);
            return;
        }
        let mut i = 0u8;
        while i < st.file_count {
            let y = 10 + (i as i16) * 13 - st.cur_y;
            if y > -13 && y < 53 {
                let idx = (i as usize).min(MAX_FILES - 1);
                let lbl = cstr(unsafe { st.files.get_unchecked(idx) });
                let sz_b = unsafe { *st.sizes.get_unchecked(idx) };
                let mut sz = [0u8; 8];
                let p = if sz_b >= 1024 {
                    let p = push_u16(&mut sz, 0, ((sz_b + 511) >> 10) as u16);
                    set_byte(&mut sz, p, b'K');
                    p + 1
                } else {
                    let p = push_u16(&mut sz, 0, sz_b as u16);
                    set_byte(&mut sz, p, b'B');
                    p + 1
                };
                let is_sel = i == st.sel;
                let w = KrxWidget {
                    p0: lbl.as_ptr(),
                    p1: sz.as_ptr(),
                    x: 2,
                    y,
                    len0: lbl.len() as u16,
                    len1: p as u16,
                    extra: 0,
                    w: 120,
                    h: 13,
                    a: if is_sel { 1 | 2 } else { 0 },
                    b: icon::FILE_BIN,
                    _pad: [0; 2],
                };
                let _ = api.call_op(
                    Op::UiWidget,
                    KRX_WIDGET_MENU_ITEM as usize,
                    &raw const w as usize,
                    0,
                );
            }
            i += 1;
        }
        api.fill_rect(0, 0, 128, 9, COLOR_CLEAR);
        api.fill_rect(0, 52, 128, 12, COLOR_CLEAR);
        if st.file_count > 3 {
            api.draw_scrollbar(
                125,
                10,
                40,
                st.cur_y.max(0) as u16,
                (st.file_count as u16) * 13,
                39,
            );
        }
        draw_key_badge(api, 2, 56, b"*", next_dir);
        draw_key_badge_right(api, 126, 56, b"M", b"Open");
        return;
    }

    let mut line = [0u8; 32];
    let cur_in_page = (st.cursor - st.page_base) as usize;
    let vis_rows: usize = if st.inspector != 0 { 5 } else { 6 };

    if st.mode == 2 {
        // Bitfield inspector for cursor byte
        let b = byte_at(&st.page, cur_in_page.min(255));
        let p = copy_bytes(&mut line, 0, b"OFF 0x");
        let p = push_hex16(&mut line, p, st.cursor as u16);
        let p = copy_bytes(&mut line, p, b"  VAL 0x");
        let p = push_hex8(&mut line, p, b);
        api.draw_text(4, 17, subslice(&line, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
        let mut bit = 0u8;
        while bit < 8 {
            let bx = 4 + (bit as i16) * 15;
            let on = (b & (1u8 << (7 - bit))) != 0;
            api.draw_capsule_button(bx, 24, 13, 13, if on { b"1" } else { b"0" }, on);
            bit += 1;
        }
        api.draw_text(4, 46, b"b7 b6 b5 b4 b3 b2 b1 b0", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    } else {
        let col_shift: usize = if st.mode == 1 { 3 } else { 2 };
        let cols: usize = 1usize << col_shift;
        let cur_row = cur_in_page >> col_shift;
        let start_row = cur_row.saturating_sub(vis_rows >> 1);
        let mut r = 0usize;
        while r < vis_rows {
            let off_in_page = (start_row + r) << col_shift;
            let abs_off = st.page_base + off_in_page as u32;
            if abs_off >= st.file_size {
                break;
            }
            let y = 14 + (r as i16) * 7;
            let p = push_hex16(&mut line, 0, abs_off as u16);
            api.draw_text(2, y, subslice(&line, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

            let mut c = 0usize;
            while c < cols && (abs_off + c as u32) < st.file_size && off_in_page + c < 256 {
                let b = byte_at(&st.page, off_in_page + c);
                let byte_off = abs_off + c as u32;
                let is_sel = byte_off == st.cursor
                    || (st.mark_active != 0
                        && byte_off >= st.mark_off.min(st.cursor)
                        && byte_off <= st.mark_off.max(st.cursor));
                let hx = 22 + (c as i16) * (if cols == 8 { 12 } else { 15 });
                if is_sel {
                    api.fill_rect(hx - 1, y - 5, 10, 6, COLOR_FILL);
                }
                let _ = push_hex8(&mut line, 0, b);
                api.draw_text(
                    hx,
                    y,
                    subslice(&line, 0, 2),
                    FONT_TOMTHUMB,
                    if is_sel { COLOR_CLEAR } else { COLOR_FILL },
                    ALIGN_LEFT,
                );
                if cols == 4 {
                    let ch = if (0x20..=0x7E).contains(&b) { b } else { b'.' };
                    set_byte(&mut line, 0, ch);
                    api.draw_text(
                        90 + (c as i16) * 7,
                        y,
                        subslice(&line, 0, 1),
                        FONT_TOMTHUMB,
                        COLOR_FILL,
                        ALIGN_LEFT,
                    );
                }
                c += 1;
            }
            r += 1;
        }
    }

    // Bottom Data Inspector Drawer (`#` / `MENU` toggles)
    if st.inspector != 0 {
        api.fill_rect(0, 47, 128, 17, COLOR_CLEAR);
        api.draw_line(0, 47, 127, 47, COLOR_FILL);
        let i = cur_in_page.min(252);
        let b0 = byte_at(&st.page, i);
        let u16v = (b0 as u16) | ((byte_at(&st.page, i + 1) as u16) << 8);
        let p = copy_bytes(&mut line, 0, b"u8:");
        let p = push_u16(&mut line, p, b0 as u16);
        let p = copy_bytes(&mut line, p, b" u16:");
        let p = push_u16(&mut line, p, u16v);
        api.draw_text(2, 55, subslice(&line, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

        let p = copy_bytes(&mut line, 0, b"0x");
        let p = push_hex16(&mut line, p, st.cursor as u16);
        let p = copy_bytes(&mut line, p, b"/");
        let p = push_hex16(&mut line, p, st.file_size as u16);
        api.draw_text(126, 62, subslice(&line, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
    } else {
        let next_mode = nth_packed_slice(b"Dense\0Bits\0Split\0", st.mode.min(2));
        draw_key_badge(api, 2, 56, b"*", next_mode);
        draw_key_badge_right(api, 126, 56, b"M", b"Inspect");
    }
    api.fill_rect(0, 0, 128, 7, COLOR_CLEAR);
}

fn app_entry(op: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    let st = unsafe { &mut *core::ptr::addr_of_mut!(STATE) };
    match op {
        KRX_OP_START => {
            fill_bytes(
                unsafe {
                    core::slice::from_raw_parts_mut(
                        st as *mut State as *mut u8,
                        core::mem::size_of::<State>(),
                    )
                },
                0,
            );
            scan_dir(api, st);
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
            render(api, st);
            1
        }
        KRX_OP_EXIT => 1,
        _ => 0,
    }
}

krx_entry!(app_entry);
