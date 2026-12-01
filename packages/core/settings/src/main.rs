//! Kern OS Settings — Ultra-Lean `P1 v2` Resident Root (`<= 2,048 B` incl. `SharedState`).
//!
//! Leaves `4,096 B` (`2 × 2,048 B` SRAM cache ways) in Zone B for 12-cycle `.data.ramfunc`
//! domain-block execution, with 0 page faults on Home and 0-I/O kinetic scrolling everywhere.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    KRX_EV_ENCODER, KRX_EV_KEY, KRX_EV_MODAL, KRX_EV_TICK, KRX_OP_EVENT, KRX_OP_EXIT,
    KRX_OP_RENDER, KRX_OP_START, KrxApiTable, KrxEvent, Op, icon, key, krx_entry, nth_packed_slice,
    prop, sub,
};
use shared::*;

const CAT_ICONS: [u8; 9] = [
    icon::DISPLAY,
    icon::AUDIO,
    icon::BUTTONS,
    icon::BATTERY,
    icon::DEVICE,
    icon::APPS,
    icon::GLOBE,
    icon::SYSTEM,
    icon::SECURITY,
];

static mut STATE: SharedState = SharedState::new();

#[inline(never)]
fn cur_count(st: &SharedState) -> u8 {
    match st.view {
        VIEW_HOME => st.visible_cats(),
        VIEW_CATEGORY | VIEW_SUBMENU => st.slice_count,
        VIEW_PACKAGES => st.app_count,
        VIEW_SHORTCUTS => 21,
        VIEW_BANDPLANS => st.bp_count,
        VIEW_BATT_INFO => 6,
        VIEW_SYS_INFO => 7,
        _ => 0,
    }
}

#[inline(never)]
fn key_dir(k: u8, nav: u8, editing: bool) -> i8 {
    if k == key::UP || k == key::KEY2 {
        if editing || nav != 0 { 1 } else { -1 }
    } else if k == key::DOWN || k == key::KEY8 {
        if editing || nav != 0 { -1 } else { 1 }
    } else if k == key::KEY4 {
        -1
    } else if k == key::KEY6 {
        1
    } else {
        0
    }
}

#[inline(never)]
fn step_dir(api: &KrxApiTable, st: &mut SharedState, dir: i8) {
    if st.view == VIEW_PKG_DETAIL {
        st.detail_btn ^= 1;
        return;
    }
    if st.editing != 0 {
        if run_page(api, PAGE_CAT_OPS, st, CMD_OPS_ADJUST, dir as u8) != 0 {
            st.dirty = 1;
        }
        return;
    }
    let total = cur_count(st);
    if total == 0 {
        return;
    }
    let anim = api.prop_get(prop::UI_ANIMATIONS) != 0;
    const SEL_OFF: [u8; 9] = [
        core::mem::offset_of!(SharedState, sel) as u8,
        core::mem::offset_of!(SharedState, sel) as u8,
        core::mem::offset_of!(SharedState, sel) as u8,
        core::mem::offset_of!(SharedState, app_sel) as u8,
        core::mem::offset_of!(SharedState, sel) as u8,
        core::mem::offset_of!(SharedState, sel) as u8,
        core::mem::offset_of!(SharedState, bp_sel) as u8,
        core::mem::offset_of!(SharedState, info_sel) as u8,
        core::mem::offset_of!(SharedState, info_sel) as u8,
    ];
    let off = unsafe { *SEL_OFF.get_unchecked((st.view as usize).min(8)) } as usize;
    let s = unsafe { &mut *(st as *mut SharedState as *mut u8).add(off) };
    let next = if dir < 0 {
        if *s == 0 { total - 1 } else { *s - 1 }
    } else if *s + 1 >= total {
        0
    } else {
        *s + 1
    };
    *s = next;
    scroll_adjust(st, next, total, anim);
}

#[inline(never)]
fn on_event(api: &KrxApiTable, st: &mut SharedState, ev: &KrxEvent) -> u32 {
    match ev.kind {
        KRX_EV_TICK => {
            st.tick_ctr = st.tick_ctr.wrapping_add(1);
            let mut redraw = st.view == VIEW_BATT_INFO || st.view == VIEW_SYS_INFO;
            let diff = st.target_y - st.cur_y;
            if diff != 0 {
                st.cur_y += if diff > 0 { (diff + 1) >> 1 } else { (diff - 1) >> 1 };
                redraw = true;
            }
            if st.slide_x != 0 {
                st.slide_x = if st.slide_x > 0 { st.slide_x >> 1 } else { -((-st.slide_x) >> 1) };
                redraw = true;
            }
            if st.held_key != 0 {
                let dt = (ev.payload as u16).max(16);
                if st.repeat_ms > dt {
                    st.repeat_ms -= dt;
                } else {
                    let d = key_dir(st.held_key - 1, api.prop_get(prop::NAV_LAYOUT), st.editing != 0);
                    if d != 0 {
                        step_dir(api, st, d);
                        redraw = true;
                    }
                    let ri = api.prop_get(prop::REPEAT_RATE).min(3) as usize;
                    let mut ms = unsafe { *prop::options::REPEAT_RATE_MS.get_unchecked(ri) } as u16;
                    if api.prop_get(prop::FAST_SCROLL) != 0 && st.repeat_steps >= 4 {
                        ms = (ms >> 1).max(20);
                    }
                    st.repeat_steps = st.repeat_steps.saturating_add(1);
                    st.repeat_ms = ms;
                }
            }
            if (st.tick_ctr & 7) == 0 && api.prop_get(prop::UI_ANIMATIONS) != 0 {
                redraw = true;
            }
            u32::from(redraw)
        }
        KRX_EV_ENCODER => {
            step_dir(api, st, if (ev.payload as i32) < 0 { -1 } else { 1 });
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
            st.slide_x = 0;
            let k = ev.key;
            if k == key::EXIT {
                return run_page(api, PAGE_CAT_OPS, st, CMD_OPS_BACK, 0);
            }
            if k == key::MENU || k == key::KEY5 {
                if (st.view == VIEW_CATEGORY || st.view == VIEW_SUBMENU) && st.editing == 0 {
                    let row = st.sel;
                    run_page(api, PAGE_CAT_RENDER, st, CMD_CAT_LOAD_SEL, row);
                }
                run_page(api, PAGE_CAT_OPS, st, CMD_OPS_CONFIRM, 0);
                return 1;
            }
            let dir = key_dir(k, api.prop_get(prop::NAV_LAYOUT), st.editing != 0);
            if dir != 0 {
                st.held_key = k.wrapping_add(1);
                st.repeat_steps = 0;
                let hd = api.prop_get(prop::HOLD_DELAY).min(3) as usize;
                st.repeat_ms = (unsafe { *prop::options::HOLD_DELAY_CS.get_unchecked(hd) } as u16) * 10;
                step_dir(api, st, dir);
                return 1;
            }
            0
        }
        KRX_EV_MODAL => {
            st.modal_tag = ev.key;
            st.modal_res = ev.flags;
            run_page(api, PAGE_CAT_OPS, st, CMD_OPS_MODAL, ev.payload as u8);
            1
        }
        _ => 0,
    }
}

#[inline(never)]
fn render(api: &KrxApiTable, st: &mut SharedState) {
    api.clear();
    st.anim_tick = if api.prop_get(prop::UI_ANIMATIONS) != 0 {
        (((st.tick_ctr >> 2) as u16) << 1) | 1
    } else {
        0
    };
    let v = st.view;
    if v == VIEW_HOME {
        let count = st.visible_cats();
        let mut i = 0u8;
        while i < count {
            let y = ROW_START_Y + (i as i16) * ROW_STEP_Y - st.cur_y;
            let is_sel = i == st.sel;
            let mut flags = u8::from(is_sel);
            let val: &[u8] = if i == CAT_LANGUAGE {
                cstr_slice(&st.str_fields[3])
            } else {
                if is_sel { flags |= FLAG_CHEVRON; }
                b""
            };
            let ic = unsafe { *CAT_ICONS.get_unchecked(i as usize) };
            draw_row(api, y, nth_packed_slice(CAT_NAMES, i), val, (ic as u16) | ((flags as u16) << 8), st.anim_tick);
            i += 1;
        }
        finish_list_frame(api, st.cur_y, count);
    } else {
        // Table-driven subview render dispatch `(page_id, cmd)`
        const VIEW_PAGES: [(u8, u8); 8] = [
            (PAGE_CAT_RENDER, CMD_CAT_RENDER),
            (PAGE_CAT_RENDER, CMD_CAT_RENDER),
            (PAGE_PKG_LIST, CMD_PKG_RENDER_LIST),
            (PAGE_PKG_DETAIL, CMD_PKG_RENDER_DETAIL),
            (PAGE_SC_RENDER, CMD_SC_RENDER),
            (PAGE_BANDPLANS, CMD_BP_RENDER),
            (PAGE_INFO, CMD_INFO_BATT),
            (PAGE_INFO, CMD_INFO_SYS),
        ];
        let (pg, cmd) = unsafe { *VIEW_PAGES.get_unchecked(((v - 1) as usize).min(7)) };
        run_page(api, pg, st, cmd, 0);
        if v != VIEW_PKG_DETAIL {
            finish_list_frame(api, st.cur_y, cur_count(st));
        }
    }
    if st.slide_x != 0 {
        let _ = api.call_op(Op::GfxDraw, sub::gfx_draw::SCROLL as usize, (st.slide_x as u8) as usize, 0);
    }
}

fn app_entry(op: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    let st = unsafe { &mut *core::ptr::addr_of_mut!(STATE) };
    match op {
        KRX_OP_START => {
            let raw = unsafe {
                core::slice::from_raw_parts_mut(
                    st as *mut SharedState as *mut u8,
                    core::mem::size_of::<SharedState>(),
                )
            };
            fill_bytes(raw, 0);
            st.sec_status = api.sec_status();
            run_page(api, PAGE_BOOT, st, CMD_ASSETS_BOOT, 0);
            scroll_adjust(st, 0, st.visible_cats(), false);
            set_status_title(api, st, b"Settings");
            1
        }
        KRX_OP_EVENT => {
            if param.is_null() { 0 } else { on_event(api, st, unsafe { &*(param as *const KrxEvent) }) }
        }
        KRX_OP_RENDER => {
            render(api, st);
            1
        }
        KRX_OP_EXIT => {
            if st.dirty != 0 {
                let _ = api.flush();
            }
            1
        }
        _ => 0,
    }
}

krx_entry!(app_entry);
