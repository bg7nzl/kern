//! P1 v2 Block 1 (`PAGE_CAT_OPS`): Eviction-Proof Navigation Controller (Confirm, Back, Modal, Adjust).
//!
//! Never nests page calls: always tail-returns `chain_page(pg, cmd, arg)` to the resident root's
//! `run_page()` trampoline! Co-resident in Way 1 alongside `PAGE_CAT_RENDER` in Way 0.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    KrxApiTable, MODAL_RESULT_CONFIRMED, MODAL_RESULT_SHEET_SELECTED, MODAL_RESULT_TEXT_DONE,
    krx_entry, nth_packed_slice,
};
use shared::*;

#[inline(never)]
fn dispatch_action(api: &KrxApiTable, st: &mut SharedState, act: u8) -> u32 {
    match act {
        ACT_INSTALLED_APPS | ACT_SYS_MODULES => {
            st.saved_cat_sel = st.sel;
            st.saved_cat_top = st.top_row;
            chain_page(PAGE_PKG_LIST, CMD_PKG_SCAN, u8::from(act == ACT_SYS_MODULES) | 2)
        }
        ACT_SHORTCUTS => {
            st.saved_cat_sel = st.sel;
            st.saved_cat_top = st.top_row;
            chain_page(PAGE_SC_OPS, CMD_SC_LOAD, 0)
        }
        ACT_BANDPLANS => {
            st.saved_cat_sel = st.sel;
            st.saved_cat_top = st.top_row;
            chain_page(PAGE_BANDPLANS, CMD_BP_LOAD, 0)
        }
        ACT_SUB_BATT_INFO => {
            st.saved_cat_sel = st.sel;
            st.saved_cat_top = st.top_row;
            st.info_sel = 0;
            st.top_row = 0;
            scroll_adjust(st, 0, 6, false);
            enter_view(api, st, VIEW_BATT_INFO, b"Battery Info", 16);
            0
        }
        ACT_SYS_INFO => {
            st.saved_cat_sel = st.sel;
            st.saved_cat_top = st.top_row;
            chain_page(PAGE_PKG_LOAD, CMD_PKG_LAUNCH_MOD, 0)
        }
        ACT_SUB_SPLASH..=ACT_SUB_RUNTIME => {
            let idx = (act - ACT_SUB_SPLASH) as usize;
            let (s, c) = unsafe { *SUB_SLICES.get_unchecked(idx) };
            st.saved_cat_sel = st.sel;
            st.saved_cat_top = st.top_row;
            st.slice_start = s;
            st.slice_count = c;
            st.sel = 0;
            st.top_row = 0;
            scroll_adjust(st, 0, c, false);
            enter_view(api, st, VIEW_SUBMENU, nth_packed_slice(SUB_TITLES, idx as u8), 16);
            chain_page(PAGE_CHOICES, CMD_CH_HYDRATE, 0)
        }
        ACT_RESET_SETTINGS => chain_page(PAGE_SYSTEM, CMD_SYS_REQ_RESET, 0),
        ACT_REBOOT_RADIO => chain_page(PAGE_SYSTEM, CMD_SYS_REQ_REBOOT, 0),
        ACT_ASSET_SPLASH..=ACT_ASSET_JINGLE => chain_page(PAGE_ASSETS, CMD_ASSET_OPEN, act - ACT_ASSET_SPLASH),
        ACT_DEV_MODEL => chain_page(PAGE_DEVICE, CMD_DEV_MODEL_SHEET, 0),
        ACT_DEV_OWNER..=ACT_DEV_RADIO_ID => {
            chain_page(PAGE_DEVICE, CMD_DEV_TEXT_PROMPT, MODAL_TEXT_OWNER + (act - ACT_DEV_OWNER))
        }
        ACT_SEC_PASSCODE => chain_page(PAGE_SYSTEM, CMD_SYS_SEC_OPEN, 0),
        ACT_SEC_EXPOSE..=ACT_SEC_DIGITS => chain_page(PAGE_SYSTEM, CMD_SYS_SEC_TOGGLE, act - ACT_SEC_PASSCODE),
        ACT_SEC_MAX_TRIES => chain_page(PAGE_SYSTEM, CMD_SYS_SEC_TRIES_OPEN, 0),
        ACT_SYS_STORAGE..=ACT_SYS_DFU => chain_page(PAGE_PKG_LOAD, CMD_PKG_LAUNCH_MOD, 1 + (act - ACT_SYS_STORAGE)),
        _ => 0,
    }
}

#[inline(never)]
fn on_confirm(api: &KrxApiTable, st: &mut SharedState) -> u32 {
    match st.view {
        VIEW_HOME => {
            if st.sel == CAT_LANGUAGE {
                return chain_page(PAGE_ASSETS, CMD_ASSET_OPEN, ASSET_LANG);
            }
            st.saved_home_sel = st.sel;
            st.saved_home_top = st.top_row;
            st.cat_idx = st.sel;
            let (s, c) = unsafe { *CAT_SLICES.get_unchecked((st.cat_idx as usize).min(8)) };
            st.slice_start = s;
            st.slice_count = c;
            st.sel = 0;
            st.top_row = 0;
            scroll_adjust(st, 0, c, false);
            enter_view(api, st, VIEW_CATEGORY, nth_packed_slice(CAT_NAMES, st.cat_idx), 16);
            chain_page(PAGE_CHOICES, CMD_CH_HYDRATE, 0)
        }
        VIEW_CATEGORY | VIEW_SUBMENU => {
            if st.editing != 0 {
                let is_tweak = st.editing == 2;
                st.editing = 0;
                return if is_tweak {
                    chain_page(PAGE_DEVICE, CMD_DEV_BATT_TWEAK_SAVE, 0)
                } else {
                    0
                };
            }
            match st.sel_kind {
                KIND_TOGGLE => {
                    let next = u8::from(api.prop_get(st.sel_prop) == 0);
                    if api.pref_set(st.sel_prop, next) {
                        st.dirty = 1;
                    }
                    0
                }
                KIND_NUM => {
                    st.editing = if st.sel_prop == PROP_BATT_TWEAK { 2 } else { 1 };
                    0
                }
                KIND_CHOICE => chain_page(PAGE_CHOICES, CMD_CH_OPEN, 0),
                _ => dispatch_action(api, st, st.sel_meta),
            }
        }
        VIEW_PACKAGES => {
            if st.app_count == 0 {
                0
            } else {
                chain_page(PAGE_PKG_LOAD, CMD_PKG_LOAD_DETAIL, st.app_sel)
            }
        }
        VIEW_PKG_DETAIL => {
            let c = if st.detail_btn == 0 { CMD_PKG_LAUNCH } else { CMD_PKG_REQ_DEL };
            chain_page(PAGE_PKG_LOAD, c, 0)
        }
        VIEW_SHORTCUTS => {
            if st.sel == 1 {
                chain_page(PAGE_SC_OPS, CMD_SC_TOGGLE_DRAWER, 0)
            } else {
                chain_page(PAGE_SC_OPS, CMD_SC_OPEN, st.sel)
            }
        }
        VIEW_BANDPLANS => {
            if st.bp_count > 0 {
                chain_page(PAGE_BANDPLANS, CMD_BP_TOGGLE, st.bp_sel)
            } else {
                0
            }
        }
        _ => 0,
    }
}

#[inline(never)]
fn on_back(api: &KrxApiTable, st: &mut SharedState) -> u32 {
    if st.editing != 0 {
        let is_tweak = st.editing == 2;
        st.editing = 0;
        if is_tweak {
            return chain_page(PAGE_DEVICE, CMD_DEV_BATT_TWEAK_SAVE, 1);
        }
        return 1;
    }
    match st.view {
        VIEW_HOME => 0,
        VIEW_CATEGORY => {
            st.sel = st.saved_home_sel;
            st.top_row = st.saved_home_top;
            scroll_adjust(st, st.sel, st.visible_cats(), false);
            enter_view(api, st, VIEW_HOME, b"Settings", -16);
            1
        }
        VIEW_PKG_DETAIL => chain_page(PAGE_PKG_LIST, CMD_PKG_SCAN, st.mod_only | 4),
        _ => {
            let (s, c) = unsafe { *CAT_SLICES.get_unchecked((st.cat_idx as usize).min(8)) };
            st.slice_start = s;
            st.slice_count = c;
            st.sel = st.saved_cat_sel;
            st.top_row = st.saved_cat_top;
            scroll_adjust(st, st.sel, c, false);
            enter_view(api, st, VIEW_CATEGORY, nth_packed_slice(CAT_NAMES, st.cat_idx), -16);
            chain_page(PAGE_CHOICES, CMD_CH_HYDRATE, 1)
        }
    }
}

#[inline(never)]
fn on_modal(api: &KrxApiTable, st: &mut SharedState, payload: u8) -> u32 {
    let tag = st.modal_tag;
    let res = st.modal_res;
    if res == MODAL_RESULT_SHEET_SELECTED {
        match tag {
            MODAL_CHOICE => chain_page(PAGE_CHOICES, CMD_CH_APPLY, payload),
            MODAL_ASSET_PICK | MODAL_LANG_PICK => chain_page(PAGE_ASSETS, CMD_ASSET_APPLY, payload),
            MODAL_MODEL_PICK => chain_page(PAGE_DEVICE, CMD_DEV_MODEL_PICK, payload),
            MODAL_SHORTCUT_SCOPE => {
                st.sc_scope = payload;
                0
            }
            MODAL_SHORTCUT_PICK => chain_page(PAGE_SC_OPS, CMD_SC_APPLY_PICK, payload),
            MODAL_SEC_TRIES => chain_page(PAGE_SYSTEM, CMD_SYS_SEC_TRIES_PICK, payload),
            MODAL_SEC_ACTION => chain_page(PAGE_SYSTEM, CMD_SYS_SEC_ACTION, payload),
            _ => 0,
        }
    } else if res == MODAL_RESULT_TEXT_DONE {
        if tag >= MODAL_TEXT_OWNER && tag <= MODAL_TEXT_MODEL {
            chain_page(PAGE_DEVICE, CMD_DEV_TEXT_APPLY, tag)
        } else if tag >= MODAL_SEC_VERIFY && tag <= MODAL_SEC_CONFIRM_PIN {
            chain_page(PAGE_SYSTEM, CMD_SYS_SEC_PIN_MODAL, tag)
        } else {
            0
        }
    } else if res == MODAL_RESULT_CONFIRMED {
        match tag {
            MODAL_DELETE_APP => chain_page(PAGE_PKG_LOAD, CMD_PKG_DO_DEL, 0),
            MODAL_RESET_SETTINGS => chain_page(PAGE_SYSTEM, CMD_SYS_DO_RESET, 0),
            MODAL_REBOOT_RADIO => {
                let _ = api.flush();
                api.reboot(0);
                0
            }
            _ => 0,
        }
    } else {
        0
    }
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut SharedState) };
    match cmd as u8 {
        CMD_OPS_CONFIRM => on_confirm(api, st),
        CMD_OPS_BACK => on_back(api, st),
        CMD_OPS_MODAL => {
            let p = st.arg0;
            on_modal(api, st, p)
        }
        CMD_OPS_ADJUST => {
            let dir = (st.arg0 as i8) as i16;
            if st.sel_prop == PROP_BATT_TWEAK {
                let next = clamp_i16(st.batt_tweak_mv + dir * 10, -500, 500);
                let chg = next != st.batt_tweak_mv;
                st.batt_tweak_mv = next;
                u32::from(chg)
            } else {
                let cur = api.prop_get(st.sel_prop) as i16;
                let step = (st.sel_step as i16).max(1);
                let next = clamp_i16(cur + dir * step, st.sel_lo as i16, st.sel_hi as i16) as u8;
                if next != cur as u8 {
                    let _ = api.pref_set(st.sel_prop, next);
                    1
                } else {
                    0
                }
            }
        }
        _ => 0,
    }
}

krx_entry!(page_entry);
