//! KERN Standalone Package Manager (`/apps/pkgman.mod`, Clean-Slate, 0-Reloc N1).
//!
//! Replaces Settings' legacy package views with a dedicated, zero-redundancy module:
//! - `LIST` mode: filterable (`*`: All / Apps / Modules) list of `/apps/*` packages.
//! - `INFO` 3-tab sheet (`4/6` or `*` switches tabs): `Info` · `Caps` · `Manage`
//!   with `[Launch]` and `[Remove]` (hold-confirmed).
#![no_std]
#![no_main]

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_CLEAR, COLOR_FILL, FONT_TOMTHUMB, KRX_EV_ENCODER, KRX_EV_KEY,
    KRX_EV_MODAL, KRX_OP_EVENT, KRX_OP_EXIT, KRX_OP_RENDER, KRX_OP_START, KRX_STATUS_CUSTOM_TITLE,
    KRX_STATUS_DIVIDER, KRX_STATUS_VISIBLE, KRX_WIDGET_MENU_ITEM, KrxApiTable, KrxDirEntry,
    KrxEvent, KrxStatusBar, KrxWidget, MODAL_RESULT_CONFIRMED, Op, div_rem_10_u16, icon, key,
    krx_entry, nth_packed_slice,
};

const WINDOW_ROWS: usize = 5;
const MODAL_CONFIRM_DEL: u8 = 1;

#[repr(C)]
#[derive(Clone, Copy)]
struct PkgItem {
    name: [u8; 10],
    file: [u8; 14],
    author: [u8; 8],
    size_kb: u16,
    exec_type: u8,
    icon_id: u8,
    caps: u32,
    ver: [u8; 3],
    _pad: u8,
}

#[repr(C, align(4))]
struct State {
    rows: [PkgItem; WINDOW_ROWS],
    total: u16,
    sel: u16,
    top: u16,
    win_len: u8,
    filter: u8, // 0=All, 1=Apps, 2=Modules
    view: u8,   // 0=List, 1=InfoSheet
    tab: u8,    // 0=Info, 1=Caps, 2=Manage
    btn: u8,    // 0=Launch, 1=Remove
    _pad: u8,
}

static mut STATE: State = unsafe { core::mem::zeroed() };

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
fn rd16(b: &[u8], off: usize) -> u16 {
    (byte_at(b, off) as u16) | ((byte_at(b, off + 1) as u16) << 8)
}

#[inline(always)]
fn rd32(b: &[u8], off: usize) -> u32 {
    (byte_at(b, off) as u32)
        | ((byte_at(b, off + 1) as u32) << 8)
        | ((byte_at(b, off + 2) as u32) << 16)
        | ((byte_at(b, off + 3) as u32) << 24)
}

#[inline(always)]
fn subslice(b: &[u8], start: usize, end: usize) -> &[u8] {
    unsafe { core::slice::from_raw_parts(b.as_ptr().add(start), end.saturating_sub(start)) }
}

#[inline(always)]
fn subslice_mut(b: &mut [u8], start: usize, end: usize) -> &mut [u8] {
    unsafe { core::slice::from_raw_parts_mut(b.as_mut_ptr().add(start), end.saturating_sub(start)) }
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
fn set_title(api: &KrxApiTable, s: &[u8]) {
    let mut sb_buf = [0u8; 64];
    set_byte(
        &mut sb_buf,
        0,
        KRX_STATUS_VISIBLE | KRX_STATUS_DIVIDER | KRX_STATUS_CUSTOM_TITLE,
    );
    let _ = copy_bytes(&mut sb_buf, 12, subslice(s, 0, s.len().min(16)));
    unsafe {
        api.set_status_bar(&*(sb_buf.as_ptr() as *const KrxStatusBar));
    }
}

#[inline(never)]
fn read_at(api: &KrxApiTable, path: &[u8], off: u32, dst: &mut [u8], n: usize) -> usize {
    api.read_file_at(path, off, subslice_mut(dst, 0, n))
}

#[inline(always)]
fn selected_item(st: &State) -> &PkgItem {
    let rel = st.sel.saturating_sub(st.top) as usize;
    unsafe { st.rows.get_unchecked(rel.min(WINDOW_ROWS - 1)) }
}

/// Stream-scan `/apps` with zero upper package cap: counts every matching package (`st.total`)
/// and populates only the `WINDOW_ROWS` (`5`) currently visible rows starting at `st.top`.
#[inline(never)]
fn scan_window(api: &KrxApiTable, st: &mut State) {
    let mut ent = KrxDirEntry {
        name: [0; 24],
        size: 0,
        is_dir: 0,
        reserved: [0; 3],
    };
    let mut path = [0u8; 32];
    let _ = copy_bytes(&mut path, 0, b"/apps/");
    let mut hdr = [0u8; 32];

    let mut matched = 0u16;
    st.win_len = 0;
    let mut off = 0u32;
    while api.list_dir_page(b"/apps", off, core::slice::from_mut(&mut ent)) > 0 {
        off += 1;
        if ent.is_dir != 0 {
            continue;
        }
        let in_win = matched >= st.top && (st.win_len as usize) < WINDOW_ROWS;
        if st.filter == 0 && !in_win {
            matched = matched.saturating_add(1);
            continue;
        }
        let raw = cstr(&ent.name);
        let short = if raw.len() > 6 && byte_at(raw, 0) == b'/' {
            subslice(raw, 6, raw.len())
        } else {
            raw
        };
        let plen = copy_bytes(&mut path, 6, short);
        let full = subslice(&path, 0, plen);

        let mut exec_type = 1u8;
        let dst = unsafe { st.rows.get_unchecked_mut((st.win_len as usize).min(WINDOW_ROWS - 1)) };
        if in_win {
            fill_bytes(
                unsafe {
                    core::slice::from_raw_parts_mut(
                        dst as *mut PkgItem as *mut u8,
                        core::mem::size_of::<PkgItem>(),
                    )
                },
                0,
            );
            dst.size_kb = ((ent.size + 511) >> 10).max(1) as u16;
            dst.ver = [1, 0, 0];
            dst.exec_type = 1;
            dst.icon_id = icon::APPS;
            let _ = copy_bytes(&mut dst.file, 0, short);
            let _ = copy_bytes(&mut dst.name, 0, short);
        }

        if read_at(api, full, 0, &mut hdr, 24) >= 10 && rd16(&hdr, 0) == 0xDEC0 {
            let mut secs = rd16(&hdr, 6);
            let mut soff = 24u32;
            let mut name_off = 0u32;
            while secs > 0 && soff < 768 {
                secs -= 1;
                if read_at(api, full, soff, &mut hdr, 4) < 4 {
                    break;
                }
                let sid = rd16(&hdr, 0);
                let slen = rd16(&hdr, 2) as usize;
                if slen < 4 {
                    break;
                }
                let n = read_at(api, full, soff + 4, &mut hdr, (slen - 4).min(32));
                if sid == 9 && n >= 1 {
                    exec_type = byte_at(&hdr, 0);
                    if in_win {
                        dst.exec_type = exec_type;
                    }
                } else if in_win && sid == 1 && n >= 25 {
                    name_off = rd16(&hdr, 0) as u32;
                    dst.ver = [byte_at(&hdr, 2), byte_at(&hdr, 3), byte_at(&hdr, 4)];
                    let _ = copy_bytes(&mut dst.author, 0, cstr(subslice(&hdr, 7, 19)));
                    let ic = rd16(&hdr, 23);
                    if ic < 255 {
                        dst.icon_id = ic as u8;
                    }
                } else if in_win && sid == 2 && n >= 4 {
                    dst.caps = rd32(&hdr, 0);
                }
                soff += ((slen + 3) & !3) as u32;
            }
            if in_win && name_off >= 24 {
                let nn = read_at(api, full, name_off, &mut hdr, 10);
                let nm = cstr(subslice(&hdr, 0, nn));
                if !nm.is_empty() {
                    fill_bytes(&mut dst.name, 0);
                    let _ = copy_bytes(&mut dst.name, 0, nm);
                }
            }
        }

        let is_mod = exec_type >= 2;
        if (st.filter == 1 && is_mod) || (st.filter == 2 && !is_mod) {
            continue;
        }
        if in_win {
            st.win_len += 1;
        }
        matched = matched.saturating_add(1);
    }
    st.total = matched;
    if st.sel >= st.total {
        st.sel = st.total.saturating_sub(1);
    }
    if st.top > st.sel {
        st.top = st.sel;
    }
}

fn selected_path<'a>(st: &State, buf: &'a mut [u8; 32]) -> &'a [u8] {
    let p = copy_bytes(buf, 0, b"/apps/");
    let it = selected_item(st);
    let end = copy_bytes(buf, p, cstr(&it.file));
    subslice(buf, 0, end)
}

fn step(api: &KrxApiTable, st: &mut State, dir: i8) {
    if st.view == 1 {
        st.tab = if dir < 0 {
            if st.tab == 0 { 2 } else { st.tab - 1 }
        } else if st.tab >= 2 {
            0
        } else {
            st.tab + 1
        };
        return;
    }
    if st.total == 0 {
        return;
    }
    let prev_top = st.top;
    st.sel = if dir < 0 {
        if st.sel == 0 { st.total - 1 } else { st.sel - 1 }
    } else if st.sel + 1 >= st.total {
        0
    } else {
        st.sel + 1
    };
    if st.sel < st.top {
        st.top = st.sel;
    } else if st.sel >= st.top + WINDOW_ROWS as u16 {
        st.top = st.sel - (WINDOW_ROWS as u16 - 1);
    }
    if st.top != prev_top {
        scan_window(api, st);
    }
}

#[inline(never)]
fn on_event(api: &KrxApiTable, st: &mut State, ev: &KrxEvent) -> u32 {
    match ev.kind {
        KRX_EV_ENCODER => {
            step(api, st, if (ev.payload as i32) < 0 { -1 } else { 1 });
            1
        }
        KRX_EV_KEY => {
            if ev.payload != key::STATE_PRESSED {
                return 0;
            }
            let k = ev.key;
            if k == key::EXIT {
                if st.view == 1 {
                    st.view = 0;
                    set_title(api, nth_packed_slice(b"Packages\0Apps\0Modules\0", st.filter));
                    return 1;
                }
                return 0;
            }
            if st.view == 0 {
                if k == key::STAR {
                    st.filter = if st.filter >= 2 { 0 } else { st.filter + 1 };
                    st.sel = 0;
                    st.top = 0;
                    scan_window(api, st);
                    set_title(api, nth_packed_slice(b"Packages\0Apps\0Modules\0", st.filter));
                    return 1;
                }
                if k == key::UP || k == key::KEY2 {
                    step(api, st, -1);
                    return 1;
                }
                if k == key::DOWN || k == key::KEY8 {
                    step(api, st, 1);
                    return 1;
                }
                if (k == key::MENU || k == key::KEY5) && st.total > 0 {
                    st.view = 1;
                    st.tab = 0;
                    st.btn = 0;
                    set_title(api, cstr(&selected_item(st).name));
                    return 1;
                }
            } else {
                if k == key::KEY4 || ((k == key::UP || k == key::KEY2) && st.tab != 2) {
                    step(api, st, -1);
                    return 1;
                }
                if k == key::KEY6 || k == key::STAR || ((k == key::DOWN || k == key::KEY8) && st.tab != 2) {
                    step(api, st, 1);
                    return 1;
                }
                if k == key::UP || k == key::DOWN || k == key::KEY2 || k == key::KEY8 {
                    st.btn ^= 1;
                    return 1;
                }
                if k == key::MENU || k == key::KEY5 {
                    if st.tab < 2 {
                        st.tab = 2;
                        st.btn = 0;
                        return 1;
                    }
                    let mut pbuf = [0u8; 32];
                    let path = selected_path(st, &mut pbuf);
                    if st.btn == 0 {
                        if !api.launch_pkg(path) {
                            api.show_toast(b"Launch failed", 1000);
                        }
                    } else {
                        let it = selected_item(st);
                        api.show_confirm(
                            MODAL_CONFIRM_DEL,
                            b"Uninstall?",
                            cstr(&it.name),
                            b"Hold",
                            b"Cancel",
                            1000,
                        );
                    }
                    return 1;
                }
            }
            0
        }
        KRX_EV_MODAL => {
            if ev.key == MODAL_CONFIRM_DEL && ev.flags == MODAL_RESULT_CONFIRMED && st.total > 0 {
                let mut pbuf = [0u8; 32];
                let path = selected_path(st, &mut pbuf);
                let _ = api.remove_file(path);
                st.view = 0;
                scan_window(api, st);
                set_title(api, b"Packages");
                api.show_toast(b"Removed", 900);
                return 1;
            }
            0
        }
        _ => 0,
    }
}

#[inline(never)]
fn txt(api: &KrxApiTable, x: i16, y: i16, s: &[u8], align: i16) {
    api.draw_text(x, y, s, FONT_TOMTHUMB, COLOR_FILL, align);
}

#[inline(never)]
fn draw_item_row(
    api: &KrxApiTable,
    lbl: &[u8],
    sub: &[u8],
    y: i16,
    w: u8,
    selected: bool,
    ic: u8,
) {
    let widget = KrxWidget {
        p0: lbl.as_ptr(),
        p1: sub.as_ptr(),
        x: 2,
        y,
        len0: lbl.len() as u16,
        len1: sub.len() as u16,
        extra: 0,
        w,
        h: 11,
        a: u8::from(selected),
        b: ic,
        _pad: [0; 2],
    };
    let _ = api.call_op(
        Op::UiWidget,
        KRX_WIDGET_MENU_ITEM as usize,
        &raw const widget as usize,
        0,
    );
}

#[inline(never)]
fn render(api: &KrxApiTable, st: &State) {
    api.clear();
    if st.view == 0 {
        if st.total == 0 {
            txt(api, 64, 34, b"No packages", 1);
            return;
        }
        let mut row = 0u8;
        while row < st.win_len {
            let it = unsafe { st.rows.get_unchecked(row as usize) };
            let mut sz = [0u8; 8];
            let mut p = push_u16(&mut sz, 0, it.size_kb);
            if p < 8 {
                set_byte(&mut sz, p, b'K');
                p += 1;
            }
            draw_item_row(
                api,
                cstr(&it.name),
                subslice(&sz, 0, p),
                9 + (row as i16) * 11,
                120,
                (st.top + row as u16) == st.sel,
                it.icon_id,
            );
            row += 1;
        }
        api.draw_scrollbar(125, 9, 54, st.top, WINDOW_ROWS as u16, st.total);
        return;
    }

    let it = selected_item(st);
    const TABS: &[u8] = b"Info\0Caps\0Manage\0";
    let mut t = 0u8;
    while t < 3 {
        let bx = 2 + (t as i16) * 42;
        api.draw_capsule_button(bx, 9, 40, 10, nth_packed_slice(TABS, t), st.tab == t);
        t += 1;
    }
    api.draw_line(2, 20, 125, 20, COLOR_FILL);

    let mut line = [0u8; 32];
    match st.tab {
        0 => {
            let tb = nth_packed_slice(
                b"APP\0SVC\0DMN\0DRV\0MOD\0",
                it.exec_type.saturating_sub(1).min(4),
            );
            txt(api, 4, 29, b"Type", ALIGN_LEFT);
            api.draw_tag_badge(106, 23, tb, true);

            txt(api, 4, 39, b"Version", ALIGN_LEFT);
            set_byte(&mut line, 0, b'v');
            let p = push_u16(&mut line, 1, it.ver[0] as u16);
            set_byte(&mut line, p, b'.');
            let p = push_u16(&mut line, p + 1, it.ver[1] as u16);
            set_byte(&mut line, p, b'.');
            let p = push_u16(&mut line, p + 1, it.ver[2] as u16);
            txt(api, 124, 39, subslice(&line, 0, p), ALIGN_RIGHT);

            txt(api, 4, 49, b"Author", ALIGN_LEFT);
            txt(api, 124, 49, cstr(&it.author), ALIGN_RIGHT);

            txt(api, 4, 59, cstr(&it.file), ALIGN_LEFT);
            let p = push_u16(&mut line, 0, it.size_kb);
            let p = copy_bytes(&mut line, p, b" KB");
            txt(api, 124, 59, subslice(&line, 0, p), ALIGN_RIGHT);
        }
        1 => {
            const CAP_NAMES: &[u8] = b"Radio\0TX\0Stor\0Disp\0Keys\0Power\0Wire\0Prefs\0Tasks\0";
            const CAP_BITS: [u8; 9] = [0, 1, 2, 5, 18, 10, 6, 25, 19];
            let mut drawn = 0u8;
            let mut ci = 0usize;
            while ci < 9 && drawn < 6 {
                let bit = unsafe { *CAP_BITS.get_unchecked(ci) };
                if (it.caps & (1u32 << bit)) != 0 {
                    let col = (drawn & 1) as i16;
                    let row = (drawn >> 1) as i16;
                    api.draw_tag_badge(
                        4 + col * 62,
                        24 + row * 12,
                        nth_packed_slice(CAP_NAMES, ci as u8),
                        false,
                    );
                    drawn += 1;
                }
                ci += 1;
            }
            if drawn == 0 {
                txt(api, 64, 42, b"Sandboxed", 1);
            }
        }
        _ => {
            let mut row = 0u8;
            while row < 2 {
                draw_item_row(
                    api,
                    nth_packed_slice(b"Launch\0Uninstall\0", row),
                    nth_packed_slice(b"Open\0Hold\0", row),
                    25 + (row as i16) * 13,
                    124,
                    st.btn == row,
                    if row == 0 { icon::PLAY } else { icon::TRASH },
                );
                row += 1;
            }
        }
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
            let arg = param as usize as u32;
            if (arg & 0x8000_0000) != 0 {
                let idx = (arg & 0xFFFF) as u16;
                st.sel = idx;
                st.top = idx.saturating_sub((WINDOW_ROWS - 1) as u16);
                scan_window(api, st);
                if st.total > 0 {
                    st.view = 1;
                    set_title(api, cstr(&selected_item(st).name));
                    return 1;
                }
            } else {
                scan_window(api, st);
            }
            set_title(api, b"Packages");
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
