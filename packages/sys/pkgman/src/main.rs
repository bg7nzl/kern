//! KERN Standalone Package Manager (`/apps/pkgman.mod`, P1 Paged, Zero-Lag Kinetic Cache).
//!
//! - `LIST` view: Background-cached SRAM directory (`0 B` flash I/O on scroll!), 4-row Settings rhythm,
//!   kinetic `cur_y`/`target_y` easing + hold-repeat scrolling, `*` filter (`Packages`/`Apps`/`Modules`).
//! - `DETAIL` view (`page_hero`/`page_inspect` P1 blocks): Hero Card (`16x16` icon, `MuMatrix` title,
//!   `Launch`/`Remove`) + Permissions + Package Details loaded on demand for the selected package only.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    COLOR_CLEAR, COLOR_FILL, FONT_TOMTHUMB, KRX_EV_ENCODER, KRX_EV_KEY, KRX_EV_MODAL, KRX_EV_TICK,
    KRX_OP_EVENT, KRX_OP_EXIT, KRX_OP_RENDER, KRX_OP_START, KRX_STATUS_CUSTOM_TITLE,
    KRX_STATUS_DIVIDER, KRX_STATUS_VISIBLE, KRX_WIDGET_MENU_ITEM, KrxApiTable, KrxEvent,
    KrxStatusBar, KrxWidget, MODAL_RESULT_CONFIRMED, Op, key, krx_entry, nth_packed_slice, prop,
    sub,
};
use shared::*;

static mut STATE: State = unsafe { core::mem::zeroed() };

#[inline(never)]
fn call_block(api: &KrxApiTable, blk: usize, cmd: u32, st: *const State) {
    let addr = api.call_op(Op::ProcExec, sub::proc_exec::PAGED_FAULT as usize, blk, 0);
    if addr != 0 {
        let f: extern "C" fn(u32, &KrxApiTable, *const ()) -> u32 =
            unsafe { core::mem::transmute(addr) };
        let _ = f(cmd, api, st as *const ());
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

fn selected_path<'a>(st: &State, buf: &'a mut [u8; 32]) -> &'a [u8] {
    let p = copy_bytes(buf, 0, b"/apps/");
    let end = copy_bytes(buf, p, cstr(&st.detail.file));
    subslice(buf, 0, end)
}

fn sync_scroll(api: &KrxApiTable, st: &mut State, anim: bool) {
    let total = filtered_lookup(st, u16::MAX).0;
    if total == 0 {
        st.sel = 0;
        st.top = 0;
        st.cur_y = 0;
        st.target_y = 0;
        return;
    }
    if st.sel >= total {
        st.sel = total - 1;
    }
    if st.sel < st.top {
        st.top = st.sel;
    } else if st.sel >= st.top + WINDOW_ROWS as u16 {
        st.top = st.sel - (WINDOW_ROWS as u16 - 1);
    }
    st.target_y = (st.top as i16) * ROW_STEP_Y;
    if !anim || api.prop_get(prop::UI_ANIMATIONS) == 0 {
        st.cur_y = st.target_y;
    }
}

fn step_list(api: &KrxApiTable, st: &mut State, dir: i8) {
    let total = filtered_lookup(st, u16::MAX).0;
    if total == 0 {
        return;
    }
    st.sel = if dir < 0 {
        if st.sel == 0 { total - 1 } else { st.sel - 1 }
    } else if st.sel + 1 >= total {
        0
    } else {
        st.sel + 1
    };
    sync_scroll(api, st, true);
}

#[inline(never)]
fn open_detail(api: &KrxApiTable, st: &mut State) {
    let Some(sum) = filtered_lookup(st, st.sel).1 else {
        return;
    };
    let dir_off = sum.dir_off;
    call_block(
        api,
        2,
        CMD_SCAN_DETAIL | ((dir_off as u32) << 8),
        st as *const State,
    );
    st.view = 1;
    st.detail_scroll = 0;
    st.btn = 0;
    set_title(api, cstr(&st.detail.name));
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

fn list_dir_of(k: u8, flip: bool) -> i8 {
    match k {
        key::UP => if flip { 1 } else { -1 },
        key::DOWN => if flip { -1 } else { 1 },
        key::KEY2 => -1,
        key::KEY8 => 1,
        _ => 0,
    }
}

#[inline(never)]
fn on_event(api: &KrxApiTable, st: &mut State, ev: &KrxEvent) -> u32 {
    match ev.kind {
        KRX_EV_TICK => {
            let mut redraw = false;
            if st.scan_done == 0 {
                call_block(api, 2, CMD_SCAN_STEP, st as *const State);
                sync_scroll(api, st, false);
                redraw = true;
            }
            let diff = st.target_y - st.cur_y;
            if diff != 0 {
                st.cur_y += if diff > 0 { (diff + 1) >> 1 } else { (diff - 1) >> 1 };
                redraw = true;
            }
            if st.held_key != 0 && st.view == 0 {
                let dt = (ev.payload as u16).max(16);
                if st.repeat_ms > dt {
                    st.repeat_ms -= dt;
                } else {
                    let flip = api.prop_get(prop::NAV_LAYOUT) != 0;
                    let d = list_dir_of(st.held_key - 1, flip);
                    if d != 0 {
                        step_list(api, st, d);
                        redraw = true;
                    }
                    let ms = 30u16 + (api.prop_get(prop::REPEAT_RATE).min(3) as u16) * 28;
                    st.repeat_steps = st.repeat_steps.saturating_add(1);
                    st.repeat_ms = if st.repeat_steps >= 4 { (ms >> 1).max(20) } else { ms };
                }
            }
            u32::from(redraw)
        }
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
            if ev.payload == key::STATE_RELEASED {
                st.held_key = 0;
                return 0;
            }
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
                    sync_scroll(api, st, false);
                    set_title(api, nth_packed_slice(b"Packages\0Apps\0Modules\0", st.filter));
                    return 1;
                }
                let flip = api.prop_get(prop::NAV_LAYOUT) != 0;
                let dir = list_dir_of(k, flip);
                if dir != 0 {
                    st.held_key = k.wrapping_add(1);
                    st.repeat_steps = 0;
                    let hd = api.prop_get(prop::HOLD_DELAY).min(3);
                    st.repeat_ms = 250 + (hd as u16) * 125;
                    step_list(api, st, dir);
                    return 1;
                }
                if (k == key::MENU || k == key::KEY5) && filtered_lookup(st, u16::MAX).0 > 0 {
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
                            cstr(&st.detail.name),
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
            if ev.key == MODAL_CONFIRM_DEL && ev.flags == MODAL_RESULT_CONFIRMED {
                let mut pbuf = [0u8; 32];
                let path = selected_path(st, &mut pbuf);
                let _ = api.remove_file(path);
                st.view = 0;
                st.dir_total = 0;
                st.scan_off = 0;
                st.scan_done = 0;
                st.filter = 0;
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
    call_block(
        api,
        if st.detail_scroll == 0 { 0 } else { 1 },
        0,
        st as *const State,
    );
    api.draw_scrollbar(123, 11, 51, st.detail_scroll as u16, DETAIL_PAGES as u16, 1);
}

#[inline(never)]
fn render(api: &KrxApiTable, st: &State) {
    api.clear();
    if st.view == 1 {
        render_detail_page(api, st);
        return;
    }
    let total = filtered_lookup(st, u16::MAX).0;
    if total == 0 {
        let msg: &[u8] = if st.scan_done == 0 { b"Scanning..." } else { b"No packages" };
        api.draw_text(64, 34, msg, FONT_TOMTHUMB, COLOR_FILL, 1);
        return;
    }
    let n = (st.dir_total as usize).min(CACHE_CAP);
    let mut vis_idx = 0u16;
    let mut i = 0usize;
    while i < n {
        let it = unsafe { st.items.get_unchecked(i) };
        if matches_filter(it.exec_type, st.filter) {
            let y = 9 + (vis_idx as i16) * ROW_STEP_Y - st.cur_y;
            if y > -ROW_STEP_Y && y < 64 {
                let mut sz = [0u8; 10];
                let p = push_size_short(&mut sz, 0, it.size);
                let lbl = cstr(&it.name);
                let is_sel = vis_idx == st.sel;
                let widget = KrxWidget {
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
                    b: it.icon_id,
                    _pad: [0; 2],
                };
                let _ = api.call_op(
                    Op::UiWidget,
                    KRX_WIDGET_MENU_ITEM as usize,
                    &raw const widget as usize,
                    0,
                );
            }
            vis_idx += 1;
        }
        i += 1;
    }
    api.fill_rect(0, 0, 128, 9, COLOR_CLEAR);
    api.fill_rect(0, 62, 128, 2, COLOR_CLEAR);
    api.draw_scrollbar(
        124,
        9,
        52,
        st.cur_y.max(0) as u16,
        (total as u16) * (ROW_STEP_Y as u16),
        (WINDOW_ROWS as u16) * (ROW_STEP_Y as u16),
    );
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
                let dir_off = (arg & 0xFFFF) as u16;
                st.direct_detail = 1;
                call_block(
                    api,
                    2,
                    CMD_SCAN_DETAIL | ((dir_off as u32) << 8),
                    st as *const State,
                );
                st.view = 1;
                set_title(api, cstr(&st.detail.name));
                return 1;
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
