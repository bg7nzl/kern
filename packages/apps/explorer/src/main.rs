//! KERN File Explorer (`/apps/explorer.krx`, P1 v2 Paged).
//!
//! Browse `/user`, `/pref`, `/sys`, `/apps`, `/ext`, `/log` with kinetic scrolling,
//! file-type icons, FourCC/ASCII preview, `.krx` launching, and protected deletion.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    KRX_EV_ENCODER, KRX_EV_KEY, KRX_EV_MODAL, KRX_EV_TICK, KRX_OP_EVENT, KRX_OP_EXIT,
    KRX_OP_RENDER, KRX_OP_START, KRX_STATUS_CUSTOM_TITLE, KRX_STATUS_DIVIDER, KRX_STATUS_VISIBLE,
    KrxApiTable, KrxEvent, KrxStatusBar, MODAL_RESULT_CONFIRMED, Op, key, krx_entry,
    nth_packed_slice, prop, sub,
};
use shared::*;

static mut STATE: core::mem::MaybeUninit<State> = core::mem::MaybeUninit::uninit();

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
    unsafe { api.set_status_bar(&*(sb_buf.as_ptr() as *const KrxStatusBar)) };
}

fn sync_scroll(api: &KrxApiTable, st: &mut State, anim: bool) {
    if st.count == 0 {
        st.sel = 0;
        st.top = 0;
        st.cur_y = 0;
        st.target_y = 0;
        return;
    }
    if st.sel >= st.count {
        st.sel = st.count - 1;
    }
    if st.sel < st.top {
        st.top = st.sel;
    } else if st.sel >= st.top + WINDOW_ROWS as u8 {
        st.top = st.sel - (WINDOW_ROWS as u8 - 1);
    }
    st.target_y = (st.top as i16) * ROW_STEP_Y;
    if !anim || api.prop_get(prop::UI_ANIMATIONS) == 0 {
        st.cur_y = st.target_y;
    }
}

fn step_list(api: &KrxApiTable, st: &mut State, dir: i8) {
    if st.count == 0 {
        return;
    }
    st.sel = if dir < 0 {
        if st.sel == 0 { st.count - 1 } else { st.sel - 1 }
    } else if st.sel + 1 >= st.count {
        0
    } else {
        st.sel + 1
    };
    sync_scroll(api, st, true);
}

fn nav_dir(k: u8, flip: bool) -> i8 {
    if k == key::UP {
        if flip { 1 } else { -1 }
    } else if k == key::DOWN {
        if flip { -1 } else { 1 }
    } else if k == key::KEY2 {
        -1
    } else if k == key::KEY8 {
        1
    } else {
        0
    }
}

#[inline(never)]
fn scan_current_dir(api: &KrxApiTable, st: &mut State) {
    call_block(api, 0, CMD_SCAN_DIR, st as *const State);
    sync_scroll(api, st, false);
    set_title(api, nth_packed_slice(DIRS, st.dir_idx));
}

#[inline(never)]
fn open_selected(api: &KrxApiTable, st: &mut State) {
    if st.count == 0 {
        return;
    }
    call_block(api, 2, CMD_LOAD_DETAIL, st as *const State);
    st.btn = 0;
    st.view = 1;
    let ent = unsafe { st.items.get_unchecked((st.sel as usize).min(MAX_ITEMS - 1)) };
    set_title(api, cstr(&ent.name));
}

#[inline(never)]
fn on_event(api: &KrxApiTable, st: &mut State, ev: &KrxEvent) -> u32 {
    if ev.kind == KRX_EV_TICK {
        let mut redraw = false;
        let d = st.target_y - st.cur_y;
        if d != 0 {
            st.cur_y += if d > 0 { (d + 1) >> 1 } else { (d - 1) >> 1 };
            redraw = true;
        }
        if st.held_key != 0 && st.view == 0 {
            let dt = (ev.payload as u16).max(16);
            if st.repeat_ms > dt {
                st.repeat_ms -= dt;
            } else {
                let dir = nav_dir(st.held_key - 1, api.prop_get(prop::NAV_LAYOUT) != 0);
                if dir != 0 {
                    step_list(api, st, dir);
                    redraw = true;
                }
                let ms = 30u16 + (api.prop_get(prop::REPEAT_RATE).min(3) as u16) * 28;
                st.repeat_steps = st.repeat_steps.saturating_add(1);
                st.repeat_ms = if st.repeat_steps >= 4 {
                    (ms >> 1).max(20)
                } else {
                    ms
                };
            }
        }
        return u32::from(redraw);
    }
    if ev.kind == KRX_EV_ENCODER {
        let dir = if (ev.payload as i32) < 0 { -1 } else { 1 };
        if st.view == 0 {
            step_list(api, st, dir);
        } else {
            st.btn ^= 1;
        }
        return 1;
    }
    if ev.kind == KRX_EV_MODAL {
        if ev.key == MODAL_DEL && ev.flags == MODAL_RESULT_CONFIRMED {
            let path = subslice(&st.cur_path, 0, st.cur_path_len as usize);
            let _ = api.remove_file(path);
            st.view = 0;
            scan_current_dir(api, st);
            api.show_toast(b"Deleted", 900);
            return 1;
        }
        return 0;
    }
    if ev.kind == KRX_EV_KEY {
        if ev.payload == key::STATE_RELEASED {
            st.held_key = 0;
            return 0;
        }
        if ev.payload != key::STATE_PRESSED {
            return 0;
        }
        let k = ev.key;
        if k == key::EXIT {
            if st.view == 1 {
                st.view = 0;
                set_title(api, nth_packed_slice(DIRS, st.dir_idx));
                return 1;
            }
            return 0;
        }
        if st.view == 0 {
            if k == key::STAR {
                st.dir_idx = if st.dir_idx + 1 >= DIR_COUNT {
                    0
                } else {
                    st.dir_idx + 1
                };
                scan_current_dir(api, st);
                api.show_toast(nth_packed_slice(DIRS, st.dir_idx), 700);
                return 1;
            }
            let dir = nav_dir(k, api.prop_get(prop::NAV_LAYOUT) != 0);
            if dir != 0 {
                st.held_key = k.wrapping_add(1);
                st.repeat_steps = 0;
                st.repeat_ms = 250 + (api.prop_get(prop::HOLD_DELAY).min(3) as u16) * 125;
                step_list(api, st, dir);
                return 1;
            }
            if k == key::MENU || k == key::KEY5 {
                open_selected(api, st);
                return 1;
            }
        } else {
            if k == key::UP || k == key::DOWN || k == key::KEY4 || k == key::KEY6 {
                st.btn ^= 1;
                return 1;
            }
            if k == key::MENU || k == key::KEY5 {
                let path = subslice(&st.cur_path, 0, st.cur_path_len as usize);
                if st.btn == 0 {
                    if ends_with_ci(path, b".krx") || ends_with_ci(path, b".mod") {
                        if !api.launch_pkg(path) {
                            api.show_toast(b"Launch failed", 900);
                        }
                    } else if !api.launch_pkg(b"/apps/hexview.krx") {
                        api.show_toast(b"HexView missing", 900);
                    }
                } else if st.dir_idx == 2 {
                    api.show_toast(b"Protected /sys", 900);
                } else {
                    let ent = unsafe { st.items.get_unchecked((st.sel as usize).min(MAX_ITEMS - 1)) };
                    api.show_confirm(
                        MODAL_DEL,
                        b"Delete File?",
                        cstr(&ent.name),
                        b"Hold",
                        b"Cancel",
                        1000,
                    );
                }
                return 1;
            }
        }
    }
    0
}

fn app_entry(op: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    let st = unsafe { (*core::ptr::addr_of_mut!(STATE)).assume_init_mut() };
    if op == KRX_OP_START {
        fill_bytes(
            unsafe {
                core::slice::from_raw_parts_mut(
                    st as *mut State as *mut u8,
                    core::mem::size_of::<State>(),
                )
            },
            0,
        );
        scan_current_dir(api, st);
        return 1;
    }
    if op == KRX_OP_EVENT {
        return if param.is_null() {
            0
        } else {
            on_event(api, st, unsafe { &*(param as *const KrxEvent) })
        };
    }
    if op == KRX_OP_RENDER {
        api.clear();
        if st.view == 0 {
            call_block(api, 0, CMD_RENDER_LIST, st as *const State);
        } else {
            call_block(api, 1, CMD_RENDER_DETAIL, st as *const State);
        }
        return 1;
    }
    if op == KRX_OP_EXIT {
        return 1;
    }
    0
}

krx_entry!(app_entry);
