//! `gallery.krx` — Screenshot Capture & Animated Multi-Format Image Gallery (`P1 v2`).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    KRX_EV_ENCODER, KRX_EV_KEY, KRX_EV_MODAL, KRX_EV_TICK, KRX_OP_EVENT, KRX_OP_EXIT,
    KRX_OP_RENDER, KRX_OP_START, KrxApiTable, KrxEvent, MODAL_RESULT_CONFIRMED,
    MODAL_RESULT_SHEET_SELECTED, key, krx_entry, prop,
};
use shared::*;

static mut STATE: core::mem::MaybeUninit<GalleryState> = core::mem::MaybeUninit::uninit();

#[inline(never)]
fn sync_grid_scroll(api: &KrxApiTable, st: &mut GalleryState, anim: bool) {
    let row = (st.sel / 3) as i16;
    let row_y = row * 22;
    let mut ty = st.target_y;
    if row_y < ty {
        ty = row_y;
    } else if row_y + 21 > ty + 44 {
        ty = row_y + 21 - 44;
    }
    let total_rows = ((st.count + 2) / 3) as i16;
    let max_scroll = (total_rows * 22 - 44).max(0);
    st.target_y = ty.clamp(0, max_scroll);
    if !anim || api.prop_get(prop::UI_ANIMATIONS) == 0 {
        st.cur_y = st.target_y;
    }
}

#[inline(never)]
fn step_sel(api: &KrxApiTable, st: &mut GalleryState, delta: i8) {
    if st.count == 0 {
        return;
    }
    let n = st.count as i16;
    let mut next = (st.sel as i16) + (delta as i16);
    while next < 0 {
        next += n;
    }
    while next >= n {
        next -= n;
    }
    st.sel = next as u8;
    if st.view == VIEW_GRID {
        sync_grid_scroll(api, st, true);
    } else {
        st.img_loaded = 0;
        if api.prop_get(prop::UI_ANIMATIONS) != 0 {
            st.slide_x = if delta > 0 { 64 } else { -64 };
        }
    }
}

#[inline(never)]
fn on_event(api: &KrxApiTable, st: &mut GalleryState, ev: &KrxEvent) -> u32 {
    if ev.kind == KRX_EV_TICK {
        let mut dirty = false;
        if st.scanned == 0 {
            st.scanned = 1;
            let _ = call_paged(api, PAGE_SCAN, st, 0);
            dirty = true;
        } else if st.view == VIEW_GRID && st.thumb_cursor < st.count {
            // Decode 1 thumbnail per tick so opening Gallery never stalls audio/UI!
            let idx = st.thumb_cursor;
            st.thumb_cursor += 1;
            let _ = call_paged(api, PAGE_SCAN, st, idx.wrapping_add(1));
            dirty = true;
        }
        let dy = st.target_y - st.cur_y;
        if dy != 0 {
            st.cur_y += if dy > 0 { (dy + 3) >> 2 } else { (dy - 3) >> 2 };
            dirty = true;
        }
        if st.slide_x != 0 {
            let sx = st.slide_x;
            st.slide_x -= if sx > 0 { (sx + 3) >> 2 } else { (sx - 3) >> 2 };
            dirty = true;
        }
        return u32::from(dirty);
    }
    if ev.kind == KRX_EV_ENCODER {
        step_sel(api, st, if (ev.payload as i32) < 0 { -1 } else { 1 });
        return 1;
    }
    if ev.kind == KRX_EV_MODAL {
        if ev.key == MODAL_ACTIONS && ev.flags == MODAL_RESULT_SHEET_SELECTED {
            match ev.payload as u8 {
                0 => {
                    st.invert ^= 1;
                }
                1 => {
                    let _ = call_paged(api, PAGE_OPS, st, CMD_OPS_SPLASH);
                }
                2 => {
                    let _ = call_paged(api, PAGE_OPS, st, CMD_OPS_ASK_DEL);
                }
                3 => {
                    st.scanned = 0;
                    st.thumb_cursor = 0;
                    api.show_toast(b"Refreshing...", 700);
                }
                _ => {}
            }
            return 1;
        }
        if ev.key == MODAL_DELETE && ev.flags == MODAL_RESULT_CONFIRMED {
            let _ = call_paged(api, PAGE_OPS, st, CMD_OPS_DO_DEL);
            st.view = VIEW_GRID;
            st.scanned = 0;
            st.thumb_cursor = 0;
            set_title(api, b"Gallery");
            return 1;
        }
        return 0;
    }
    if ev.kind == KRX_EV_KEY {
        let k = ev.key;
        if ev.payload == key::STATE_RELEASED {
            if k == key::EXIT {
                if st.view == VIEW_IMAGE {
                    st.view = VIEW_GRID;
                    st.slide_x = 0;
                    set_title(api, b"Gallery");
                    return 1;
                }
                // Root grid: require hold-EXIT to close cleanly
                return 1;
            }
            return 0;
        }
        if ev.payload != key::STATE_PRESSED {
            return 0;
        }
        if k == key::EXIT {
            return 1;
        }
        let flip = api.prop_get(prop::NAV_LAYOUT) != 0;
        if st.view == VIEW_GRID {
            match k {
                key::UP => {
                    step_sel(api, st, if flip { 3 } else { -3 });
                    1
                }
                key::DOWN => {
                    step_sel(api, st, if flip { -3 } else { 3 });
                    1
                }
                key::KEY2 => {
                    step_sel(api, st, -3);
                    1
                }
                key::KEY8 => {
                    step_sel(api, st, 3);
                    1
                }
                key::KEY4 | key::SIDE1 => {
                    step_sel(api, st, -1);
                    1
                }
                key::KEY6 | key::SIDE2 => {
                    step_sel(api, st, 1);
                    1
                }
                key::STAR => {
                    let _ = call_paged(api, PAGE_OPS, st, CMD_OPS_CAPTURE);
                    st.scanned = 0;
                    st.thumb_cursor = 0;
                    1
                }
                key::MENU | key::KEY5 => {
                    if st.count > 0 {
                        st.view = VIEW_IMAGE;
                        st.img_loaded = 0;
                        st.show_hud = 1;
                        st.slide_x = if api.prop_get(prop::UI_ANIMATIONS) != 0 { 48 } else { 0 };
                    }
                    1
                }
                _ => 0,
            }
        } else {
            match k {
                key::UP | key::KEY4 | key::SIDE1 => {
                    step_sel(api, st, -1);
                    1
                }
                key::DOWN | key::KEY6 | key::SIDE2 => {
                    step_sel(api, st, 1);
                    1
                }
                key::STAR => {
                    st.show_hud ^= 1;
                    1
                }
                key::MENU | key::KEY5 => {
                    let _ = call_paged(api, PAGE_OPS, st, CMD_OPS_SHEET);
                    1
                }
                _ => 0,
            }
        }
    } else {
        0
    }
}

fn app_entry(op: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    let st = unsafe { (*core::ptr::addr_of_mut!(STATE)).assume_init_mut() };
    match op {
        KRX_OP_START => {
            let raw = unsafe {
                core::slice::from_raw_parts_mut(
                    st as *mut GalleryState as *mut u8,
                    core::mem::size_of::<GalleryState>(),
                )
            };
            fill_bytes(raw, 0);
            // Action ID 1 ("Screenshot"): capture live screen right now & return immediately!
            if (param as usize) == 1 {
                let _ = call_paged(api, PAGE_OPS, st, CMD_OPS_CAPTURE);
                return 0;
            }
            st.show_hud = 1;
            set_title(api, b"Gallery");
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
            if st.view == VIEW_GRID {
                api.clear();
                let _ = call_paged(api, PAGE_GRID, st, 0);
            } else {
                let _ = call_paged(api, PAGE_VIEW, st, 0);
            }
            1
        }
        KRX_OP_EXIT => 1,
        _ => 0,
    }
}

krx_entry!(app_entry);
