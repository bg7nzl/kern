//! KERN Standalone Package Manager (`/apps/pkgman.mod`, P1 Paged, Unlimited Streaming).
//!
//! - `LIST` view: 4-row Kern Settings rhythm (`y=11,23,35,47`), 1-decimal KB sizes, proper
//!   proportional scrollbar, `*` filter (`Packages` / `Apps` / `Modules`), unlimited `/apps/*` streaming.
//! - `DETAIL` view (`page_detail.rs` P1 block): Single-scrolling Hero Card (`16x16` icon,
//!   bold `MuMatrix` title, `[APP]`/`[MOD]` badge, `[Launch]`/`[Remove]`) + Permissions + Package Details.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    COLOR_FILL, FONT_TOMTHUMB, KRX_EV_ENCODER, KRX_EV_KEY, KRX_EV_MODAL, KRX_OP_EVENT, KRX_OP_EXIT,
    KRX_OP_RENDER, KRX_OP_START, KRX_STATUS_CUSTOM_TITLE, KRX_STATUS_DIVIDER, KRX_STATUS_VISIBLE,
    KRX_WIDGET_MENU_ITEM, KrxApiTable, KrxEvent, KrxStatusBar, KrxWidget,
    MODAL_RESULT_CONFIRMED, Op, key, krx_entry, nth_packed_slice, sub,
};
use shared::*;

static mut STATE: State = unsafe { core::mem::zeroed() };

fn fill_bytes(dst: &mut [u8], v: u8) {
    let mut i = 0;
    while i < dst.len() {
        set_byte(dst, i, v);
        i += 1;
    }
}

#[inline(never)]
fn call_block(api: &KrxApiTable, blk: usize, st: *const State) {
    let addr = api.call_op(Op::ProcExec, sub::proc_exec::PAGED_FAULT as usize, blk, 0);
    if addr != 0 {
        let f: extern "C" fn(u32, &KrxApiTable, *const ()) -> u32 =
            unsafe { core::mem::transmute(addr) };
        let _ = f(0, api, st as *const ());
    }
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

#[inline(always)]
fn scan_window(api: &KrxApiTable, st: &mut State) {
    call_block(api, 2, st as *const State);
}

fn selected_path<'a>(st: &State, buf: &'a mut [u8; 32]) -> &'a [u8] {
    let p = copy_bytes(buf, 0, b"/apps/");
    let end = copy_bytes(buf, p, cstr(&selected_item(st).file));
    subslice(buf, 0, end)
}

fn step_list(api: &KrxApiTable, st: &mut State, dir: i8) {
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
fn open_detail(api: &KrxApiTable, st: &mut State) {
    st.view = 1;
    st.detail_scroll = 0;
    st.btn = 0;
    st.has_icon16 = 0;
    let off = selected_item(st).icon16_off;
    if off != 0 {
        let mut pbuf = [0u8; 32];
        let path = selected_path(st, &mut pbuf);
        if api.read_file_at(path, off as u32, &mut st.detail_icon16) == 32 {
            st.has_icon16 = 1;
        }
    }
    set_title(api, cstr(&selected_item(st).name));
}

fn step_detail(st: &mut State, dir: i8) {
    if dir < 0 {
        if st.detail_scroll > 0 {
            st.detail_scroll -= 1;
        }
    } else if st.detail_scroll + 1 < DETAIL_PAGES {
        st.detail_scroll += 1;
    }
}

#[inline(never)]
fn on_event(api: &KrxApiTable, st: &mut State, ev: &KrxEvent) -> u32 {
    match ev.kind {
        KRX_EV_ENCODER => {
            let dir = if (ev.payload as i32) < 0 { -1 } else { 1 };
            if st.view == 0 {
                step_list(api, st, dir);
            } else {
                step_detail(st, dir);
            }
            1
        }
        KRX_EV_KEY => {
            if ev.payload != key::STATE_PRESSED {
                return 0;
            }
            let k = ev.key;
            if k == key::EXIT {
                if st.view == 1 && st.direct_detail == 0 {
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
                let flip = api.prop_get(kern_sdk::prop::NAV_LAYOUT) != 0;
                if k == key::UP || k == key::KEY2 {
                    step_list(api, st, if k == key::UP && flip { 1 } else { -1 });
                    return 1;
                }
                if k == key::DOWN || k == key::KEY8 {
                    step_list(api, st, if k == key::DOWN && flip { -1 } else { 1 });
                    return 1;
                }
                if (k == key::MENU || k == key::KEY5) && st.total > 0 {
                    open_detail(api, st);
                    return 1;
                }
            } else {
                if k == key::UP || k == key::KEY2 {
                    step_detail(st, -1);
                    return 1;
                }
                if k == key::DOWN || k == key::KEY8 {
                    step_detail(st, 1);
                    return 1;
                }
                if k == key::KEY4 || k == key::KEY6 || k == key::STAR {
                    st.btn ^= 1;
                    st.detail_scroll = 0;
                    return 1;
                }
                if k == key::MENU || k == key::KEY5 {
                    let mut pbuf = [0u8; 32];
                    let path = selected_path(st, &mut pbuf);
                    if st.btn == 0 {
                        if !api.launch_pkg(path) {
                            api.show_toast(b"Launch failed", 1000);
                        }
                    } else {
                        api.show_confirm(
                            MODAL_CONFIRM_DEL,
                            b"Uninstall?",
                            cstr(&selected_item(st).name),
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
fn render_detail_page(api: &KrxApiTable, st: &State) {
    call_block(api, if st.detail_scroll == 0 { 0 } else { 1 }, st as *const State);
    api.draw_scrollbar(123, 11, 51, st.detail_scroll as u16, DETAIL_PAGES as u16, 1);
}

#[inline(never)]
fn render(api: &KrxApiTable, st: &State) {
    api.clear();
    if st.view == 1 {
        render_detail_page(api, st);
        return;
    }
    if st.total == 0 {
        api.draw_text(64, 34, b"No packages", FONT_TOMTHUMB, COLOR_FILL, 1);
        return;
    }
    let mut row = 0u8;
    while row < st.win_len {
        let it = unsafe { st.rows.get_unchecked(row as usize) };
        let mut sz = [0u8; 10];
        let p = push_size_short(&mut sz, 0, it.size);
        let lbl = cstr(&it.name);
        let is_sel = (st.top + row as u16) == st.sel;
        let widget = KrxWidget {
            p0: lbl.as_ptr(),
            p1: sz.as_ptr(),
            x: 2,
            y: 9 + (row as i16) * 13,
            len0: lbl.len() as u16,
            len1: p as u16,
            extra: 0,
            w: 120,
            h: 13,
            a: if is_sel { 1 | 2 } else { 0 },
            b: it.icon_id,
            _pad: [0; 2],
        };
        let _ = api.call_op(
            Op::UiWidget,
            KRX_WIDGET_MENU_ITEM as usize,
            &raw const widget as usize,
            0,
        );
        row += 1;
    }
    // Exact Settings proportional scrollbar (x=124, y=9, h=52, scroll, total, visible=4)
    api.draw_scrollbar(124, 9, 52, st.top, st.total, WINDOW_ROWS as u16);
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
                st.direct_detail = 1;
                scan_window(api, st);
                if st.total > 0 {
                    open_detail(api, st);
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
