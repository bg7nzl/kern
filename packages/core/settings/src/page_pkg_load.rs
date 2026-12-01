//! P1 v2 Block 4 (`PAGE_PKG_LOAD`): Package Header/Icon Parser & Launch/Remove Operations.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KrxApiTable, KrxDirEntry, krx_entry};
use shared::*;

#[inline(never)]
fn load_detail(api: &KrxApiTable, st: &mut SharedState, sel: u8) {
    let dir_i = unsafe { *st.apps().dir_idx.get_unchecked((sel as usize).min(APPS_MAX - 1)) } as u32;
    let mut ent_slot = core::mem::MaybeUninit::<KrxDirEntry>::uninit();
    let ent = unsafe { ent_slot.assume_init_mut() };
    if api.list_dir_page(b"/apps", dir_i, core::slice::from_mut(ent)) == 0 {
        return;
    }
    let ent_sz = ent.size;
    let m = st.meta_mut();
    fill_bytes(
        unsafe {
            core::slice::from_raw_parts_mut(m as *mut AppMeta as *mut u8, core::mem::size_of::<AppMeta>())
        },
        0,
    );
    let short = strip_apps_prefix(cstr_slice(&ent.name));
    m.name_len = copy_bytes(&mut m.name, 0, short) as u8;
    let p = copy_bytes(&mut m.path, 0, b"/apps/");
    m.path_len = copy_bytes(&mut m.path, p, short) as u8;
    m.size = ent_sz;
    m.ver_major = 1;
    m.exec_type = 1;
    m.profile = 0x12;

    let mut buf_slot = core::mem::MaybeUninit::<[u8; 96]>::uninit();
    let buf = unsafe { buf_slot.assume_init_mut() };
    let path = subslice(&m.path, 0, m.path_len as usize);
    if api.read_file_at(path, 0, subslice_mut(buf, 0, 24)) >= 10 && rd16(buf, 0) == 0xDEC0 {
        let mut secs = rd16(buf, 6);
        let mut off = 24u32;
        let mut name_off = 0u32;
        while secs > 0 && off < 768 {
            secs -= 1;
            if api.read_file_at(path, off, subslice_mut(buf, 0, 4)) < 4 {
                break;
            }
            let sid = rd16(buf, 0);
            let slen = rd16(buf, 2) as usize;
            if slen < 4 {
                break;
            }
            let blen = (slen - 4).min(96);
            let n = api.read_file_at(path, off + 4, subslice_mut(buf, 0, blen));
            if sid == 1 && n >= 25 {
                name_off = rd16(buf, 0) as u32;
                m.ver_major = byte_at(buf, 2);
                m.ver_minor = byte_at(buf, 3);
                m.ver_patch = byte_at(buf, 4);
                m.author_len = copy_bytes(&mut m.author, 0, cstr_slice(subslice(buf, 7, 19))) as u8;
                let ic = rd16(buf, 23);
                if ic > 0 && ic < 255 {
                    m.icon_id = ic as u8;
                }
            } else if sid == 9 && n >= 12 {
                m.exec_type = byte_at(buf, 0);
                m.caps = (rd16(buf, 8) as u32) | ((rd16(buf, 10) as u32) << 16);
            } else if sid == 2 && n >= 27 {
                m.profile = byte_at(buf, 26);
            } else if sid == 4 && n >= 36 {
                let mut ao = 0usize;
                while ao + 4 <= n {
                    let aw = byte_at(buf, ao + 1) as usize;
                    let ah = byte_at(buf, ao + 2) as usize;
                    let sz = ((aw + 7) >> 3) * ah;
                    if ao + 4 + sz > n {
                        break;
                    }
                    if aw == 16 && ah == 16 && sz == 32 {
                        let _ = copy_bytes(&mut m.icon_16, 0, subslice(buf, ao + 4, ao + 36));
                        m.has_icon16 = 1;
                        break;
                    }
                    ao += 4 + sz;
                }
            }
            off += ((slen + 3) & !3) as u32;
        }
        if name_off >= 24 {
            let nn = api.read_file_at(path, name_off, subslice_mut(buf, 0, 20));
            let nm = cstr_slice(subslice(buf, 0, nn));
            if !nm.is_empty() {
                m.name_len = copy_bytes(&mut m.name, 0, nm) as u8;
            }
        }
    }
    st.detail_btn = 0;
    enter_view(api, st, VIEW_PKG_DETAIL, b"Package", 16);
}

#[inline(never)]
fn eq_bytes(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0usize;
    while i < b.len() {
        if byte_at(a, i) != byte_at(b, i) {
            return false;
        }
        i += 1;
    }
    true
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut SharedState) };
    match cmd as u8 {
        CMD_PKG_LOAD_DETAIL => {
            let s = st.arg0;
            load_detail(api, st, s);
            0
        }
        CMD_PKG_LAUNCH => {
            let plen = (st.meta().path_len as usize).min(32);
            if plen > 6 {
                let path = unsafe { core::slice::from_raw_parts(st.meta().path.as_ptr(), plen) };
                if !api.launch_pkg(path) {
                    api.show_toast(b"Launch Failed", 1200);
                }
            }
            0
        }
        CMD_PKG_REQ_DEL => {
            let plen = (st.meta().path_len as usize).min(32);
            if plen > 6 {
                let short = unsafe { core::slice::from_raw_parts(st.meta().path.as_ptr().add(6), plen - 6) };
                if eq_bytes(short, b"settings.krx") {
                    api.show_toast(b"Core Settings App", 1200);
                } else {
                    show_confirm_res(api, st, MODAL_DELETE_APP, b"Remove Package?", short, b"Hold", b"Cancel", 1000);
                }
            }
            0
        }
        CMD_PKG_DO_DEL => {
            let plen = (st.meta().path_len as usize).min(32);
            if plen > 6 {
                let path = unsafe { core::slice::from_raw_parts(st.meta().path.as_ptr(), plen) };
                if api.remove_file(path) {
                    api.show_toast(b"Removed", 1200);
                    return chain_page(PAGE_PKG_LIST, CMD_PKG_SCAN, st.mod_only | 4);
                } else {
                    api.show_toast(b"Remove Failed", 1200);
                }
            }
            0
        }
        CMD_PKG_LAUNCH_MOD => {
            let path = kern_sdk::nth_packed_slice(
                b"/apps/sysinfo.krx\0/apps/storage.mod\0/apps/calib.mod\0/apps/dfu.mod\0",
                st.arg0.min(3),
            );
            let exists = api.read_file_at(path, 0, subslice_mut(&mut st.fmt_buf, 0, 4)) > 0;
            if exists && api.launch_pkg(path) {
                return 0;
            }
            if st.arg0 == 0 {
                return chain_page(PAGE_INFO, 2, 0);
            }
            api.show_toast(b"Not Installed", 1200);
            0
        }
        _ => 0,
    }
}

krx_entry!(page_entry);
