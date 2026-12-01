//! P1 v2 Block 3 (`PAGE_PKG_LIST`): `/apps/` 2-Pass Scanner & Pure-RAM List Renderer (`<= 2,048 B`).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{COLOR_FILL, KrxApiTable, KrxDirEntry, icon, krx_entry, nth_packed_slice};
use shared::*;

#[inline(never)]
fn scan_apps(api: &KrxApiTable, st: &mut SharedState, mod_only: bool) {
    st.mod_only = u8::from(mod_only);
    let mut ent_slot = core::mem::MaybeUninit::<KrxDirEntry>::uninit();
    let ent = unsafe { ent_slot.assume_init_mut() };
    let mut bp_slot = core::mem::MaybeUninit::<[u8; 32]>::uninit();
    let bp = unsafe { bp_slot.assume_init_mut() };
    let mut pp_slot = core::mem::MaybeUninit::<[u8; 32]>::uninit();
    let pp = unsafe { pp_slot.assume_init_mut() };
    let _ = copy_bytes(pp, 0, b"/apps/");

    let mut matched = 0usize;
    let mut apps_n = 0u8;
    let mut pass = u8::from(mod_only);
    while pass < 2 && matched < APPS_MAX {
        let mut off = 0u32;
        while matched < APPS_MAX
            && api.list_dir_page(b"/apps", off, core::slice::from_mut(ent)) > 0
        {
            let dir_i = off as u8;
            off += 1;
            let short = strip_apps_prefix(cstr_slice(&ent.name));
            let plen = copy_bytes(pp, 6, short);
            let full = subslice(pp, 0, plen);

            let mut exec_type = 1u8;
            let mut icon_id = 0u8;
            let mut name_off = 0u32;
            if api.read_file_at(full, 0, subslice_mut(bp, 0, 24)) >= 10 && rd16(bp, 0) == 0xDEC0 {
                let mut secs = rd16(bp, 6);
                let hlen = (rd16(bp, 8) as u32).min(768);
                let mut soff = 24u32;
                while secs > 0 && soff + 4 <= hlen {
                    secs -= 1;
                    if api.read_file_at(full, soff, subslice_mut(bp, 0, 4)) < 4 {
                        break;
                    }
                    let sid = rd16(bp, 0);
                    let slen = rd16(bp, 2) as usize;
                    if slen < 4 {
                        break;
                    }
                    if sid == 1
                        && slen >= 29
                        && api.read_file_at(full, soff + 4, subslice_mut(bp, 0, 25)) >= 25
                    {
                        name_off = rd16(bp, 0) as u32;
                        let ic = rd16(bp, 23);
                        if ic < 255 {
                            icon_id = ic as u8;
                        }
                    } else if sid == 9
                        && slen >= 5
                        && api.read_file_at(full, soff + 4, subslice_mut(bp, 0, 1)) >= 1
                    {
                        exec_type = byte_at(bp, 0);
                    }
                    soff += ((slen + 3) & !3) as u32;
                }
            }
            if (pass == 0) == (exec_type >= 2) {
                continue;
            }
            let nn = if name_off >= 24 {
                api.read_file_at(full, name_off, subslice_mut(bp, 0, 10))
            } else {
                0
            };
            let nm = cstr_slice(subslice(bp, 0, nn));
            let cache = st.apps_mut();
            let dst = unsafe { cache.names.get_unchecked_mut(matched) };
            fill_bytes(dst, 0);
            let _ = copy_bytes(dst, 0, if nm.is_empty() { short } else { nm });
            let sz = ent.size;
            let enc_sz: u8 = if sz >= 1024 {
                0x80 | ((sz >> 9).min(127) as u8)
            } else {
                (sz >> 4).min(63) as u8
            };
            if icon_id == 0 {
                icon_id = if exec_type <= 1 { icon::APPS } else { icon::SYSTEM };
            }
            unsafe {
                *cache.sizes.get_unchecked_mut(matched) = enc_sz;
                *cache.icons.get_unchecked_mut(matched) = icon_id;
                *cache.types.get_unchecked_mut(matched) = exec_type;
                *cache.dir_idx.get_unchecked_mut(matched) = dir_i;
            }
            matched += 1;
            if pass == 0 {
                apps_n += 1;
            }
        }
        pass += 1;
    }
    st.apps_mut().apps_n = apps_n;
    st.app_count = matched as u8;
    if st.app_sel >= st.app_count {
        st.app_sel = st.app_count.saturating_sub(1);
    }
}

#[inline(never)]
fn render_list(api: &KrxApiTable, st: &mut SharedState) {
    let sy = st.cur_y;
    let count = st.app_count.min(APPS_MAX as u8);
    let sel = st.app_sel;
    let mod_only = st.mod_only != 0;
    let anim = st.anim_tick;
    let apps_n = st.apps().apps_n;
    let has_sep = !mod_only && apps_n > 0 && apps_n < count;

    if count == 0 {
        let lbl: &[u8] = if mod_only { b"No services" } else { b"No packages" };
        draw_row(api, ROW_START_Y, lbl, b"/apps", 0, 0);
        return;
    }
    let mut idx = 0u8;
    while idx < count {
        let sep_off: i16 = if has_sep && idx >= apps_n { 3 } else { 0 };
        let y = ROW_START_Y + (idx as i16) * ROW_STEP_Y + sep_off - sy;
        if y > -ROW_STEP_Y && y < 64 {
            let i = idx as usize;
            let flags = if idx == sel { FLAG_SELECTED | FLAG_CHEVRON } else { 0 };
            let cache = st.apps();
            let et = unsafe { *cache.types.get_unchecked(i) };
            let ic = unsafe { *cache.icons.get_unchecked(i) };
            let enc = unsafe { *cache.sizes.get_unchecked(i) };
            let lbl = cstr_slice(unsafe {
                core::slice::from_raw_parts(cache.names.get_unchecked(i).as_ptr(), 10)
            });
            let val: &[u8] = if et >= 2 {
                nth_packed_slice(b"APP\0SVC\0DMN\0DRV\0MOD\0", et.saturating_sub(1).min(4))
            } else {
                let p = if (enc & 0x80) != 0 {
                    let n = push_u16_dec(&mut st.fmt_buf, 0, ((enc & 0x7F) as u16) * 5, 1);
                    set_byte(&mut st.fmt_buf, n, b'K');
                    n + 1
                } else {
                    let n = push_u16_dec(&mut st.fmt_buf, 0, (enc as u16) << 4, 0);
                    set_byte(&mut st.fmt_buf, n, b'B');
                    n + 1
                };
                subslice(&st.fmt_buf, 0, p)
            };
            draw_row(api, y, lbl, val, (ic as u16) | ((flags as u16) << 8), anim);
        }
        idx += 1;
    }
    if has_sep {
        let dy = ROW_START_Y + (apps_n as i16) * ROW_STEP_Y - sy + 1;
        if dy >= 9 && dy < 63 {
            let mut x = 4i16;
            while x < 120 {
                api.fill_rect(x, dy, 2, 1, COLOR_FILL);
                x += 4;
            }
        }
    }
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut SharedState) };
    match cmd as u8 {
        CMD_PKG_SCAN => {
            let a = st.arg0;
            let mod_only = (a & 1) != 0;
            if (a & 2) != 0 {
                st.app_sel = 0;
                st.top_row = 0;
            }
            scan_apps(api, st, mod_only);
            let sel = st.app_sel;
            let cnt = st.app_count;
            scroll_adjust(st, sel, cnt, false);
            if (a & 6) != 0 {
                let slide = if (a & 4) != 0 { -16 } else { 16 };
                let title: &[u8] = if mod_only { b"Services" } else { b"Packages" };
                enter_view(api, st, VIEW_PACKAGES, title, slide);
            }
            u32::from((a & 4) != 0)
        }
        CMD_PKG_RENDER_LIST => {
            render_list(api, st);
            0
        }
        _ => 0,
    }
}

krx_entry!(page_entry);
