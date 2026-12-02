//! P1 Block 2 (`page_scan.rs`): Unlimited 4-Row Streaming KernFS Package Scanner.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KrxApiTable, KrxDirEntry, icon, krx_entry};
use shared::*;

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

fn fill_bytes(dst: &mut [u8], v: u8) {
    let mut i = 0;
    while i < dst.len() {
        set_byte(dst, i, v);
        i += 1;
    }
}

#[inline(never)]
fn read_at(api: &KrxApiTable, path: &[u8], off: u32, dst: &mut [u8], n: usize) -> usize {
    api.read_file_at(path, off, subslice_mut(dst, 0, n))
}

fn page_entry(_op: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    if param.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(param as *mut State) };
    let mut ent = KrxDirEntry {
        name: [0; 24],
        size: 0,
        is_dir: 0,
        reserved: [0; 3],
    };
    let mut path = [0u8; 32];
    let _ = copy_bytes(&mut path, 0, b"/apps/");
    let mut hdr = [0u8; 36];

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
            dst.size = ent.size;
            dst.ver = [1, 0, 0];
            dst.exec_type = 1;
            dst.profile = 0x12;
            dst.abi = 5;
            dst.icon_id = icon::APPS;
            let _ = copy_bytes(&mut dst.file, 0, short);
            let _ = copy_bytes(&mut dst.name, 0, short);
        }

        if read_at(api, full, 0, &mut hdr, 24) >= 16 && rd16(&hdr, 0) == 0xDEC0 {
            let mut secs = rd16(&hdr, 6);
            if in_win {
                dst.crc32 = rd32(&hdr, 12);
                if byte_at(&hdr, 4) == 1 {
                    dst.profile = 0x13;
                }
            }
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
                let n = read_at(api, full, soff + 4, &mut hdr, (slen - 4).min(36));
                if sid == 9 && n >= 1 {
                    exec_type = byte_at(&hdr, 0);
                    if in_win {
                        dst.exec_type = exec_type;
                        if n >= 12 {
                            dst.caps = rd32(&hdr, 8);
                        }
                    }
                } else if in_win && sid == 1 && n >= 25 {
                    name_off = rd16(&hdr, 0) as u32;
                    dst.ver = [byte_at(&hdr, 2), byte_at(&hdr, 3), byte_at(&hdr, 4)];
                    dst.abi = byte_at(&hdr, 5);
                    let _ = copy_bytes(&mut dst.author, 0, cstr(subslice(&hdr, 7, 23)));
                    let ic = rd16(&hdr, 23);
                    if ic < 255 {
                        dst.icon_id = ic as u8;
                    }
                } else if in_win && sid == 2 && n >= 27 {
                    let pcode = byte_at(&hdr, 26);
                    if pcode >= 0x10 && pcode <= 0x13 {
                        dst.profile = pcode;
                    }
                } else if in_win && sid == 8 {
                    dst.signed = 1;
                } else if in_win && sid == 4 && n >= 4 {
                    let mut aoff = 0usize;
                    let body_len = slen - 4;
                    while aoff + 4 <= body_len {
                        let mut ah = [0u8; 4];
                        if read_at(api, full, soff + 4 + aoff as u32, &mut ah, 4) < 4 {
                            break;
                        }
                        let kind = byte_at(&ah, 0);
                        let sz = byte_at(&ah, 3) as usize;
                        if kind == 2 && sz == 32 && aoff + 4 + 32 <= body_len {
                            dst.icon16_off = (soff as usize + 8 + aoff) as u16;
                            break;
                        }
                        if sz == 0 {
                            break;
                        }
                        aoff += (4 + sz + 3) & !3;
                    }
                }
                soff += ((slen + 3) & !3) as u32;
            }
            if in_win && name_off >= 24 {
                let nn = read_at(api, full, name_off, &mut hdr, 15);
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
    0
}

krx_entry!(page_entry);
