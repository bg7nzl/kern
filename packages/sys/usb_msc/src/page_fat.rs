//! P1 v2 Block 0 (`PAGE_FAT`): KernFS Catalog Scan & Virtual FAT16 Sector Synthesizer.
#![no_std]
#![no_main]

mod shared;

use core::mem::MaybeUninit;
use kern_sdk::{KrxApiTable, KrxDirEntry, krx_entry};
use shared::*;

#[inline(never)]
fn scan_dir(api: &KrxApiTable, st: &mut MscState, dir: &[u8], dir_id: u8, next_cl: &mut u16) {
    let mut ent_u = MaybeUninit::<KrxDirEntry>::uninit();
    let ent = unsafe { ent_u.assume_init_mut() };
    let mut off = 0u32;
    while (st.file_count as usize) < MAX_FILES
        && api.list_dir_page(dir, off, core::slice::from_mut(ent)) > 0
    {
        off += 1;
        if ent.is_dir != 0 || ent.size == 0 {
            continue;
        }
        let idx = st.file_count as usize;
        let dst = unsafe { st.names.get_unchecked_mut(idx) };
        fill_bytes(dst, 0);
        let mut s = 0usize;
        let mut len = 0usize;
        while len < 20 && byte_at(&ent.name, len) != 0 {
            if byte_at(&ent.name, len) == b'/' {
                s = len + 1;
            }
            len += 1;
        }
        let short = subslice(&ent.name, s, len);
        let _ = copy_bytes(dst, 0, subslice(short, 0, short.len().min(19)));
        unsafe {
            *st.dirs.get_unchecked_mut(idx) = dir_id;
            *st.sizes.get_unchecked_mut(idx) = ent.size;
            *st.start_clust.get_unchecked_mut(idx) = *next_cl;
        }
        let clusters = ((ent.size + 2047) >> 11).max(1) as u16;
        *next_cl = next_cl.saturating_add(clusters);
        st.file_count += 1;
    }
}

#[inline(never)]
fn wr16(buf: &mut [u8], off: usize, v: u16) {
    set_byte(buf, off, (v & 0xFF) as u8);
    set_byte(buf, off + 1, (v >> 8) as u8);
}

#[inline(never)]
fn wr32(buf: &mut [u8], off: usize, v: u32) {
    wr16(buf, off, v as u16);
    wr16(buf, off + 2, (v >> 16) as u16);
}

#[inline(never)]
fn format_83(src: &[u8], dst: &mut [u8], off: usize) {
    let mut i = 0usize;
    while i < 11 {
        set_byte(dst, off + i, b' ');
        i += 1;
    }
    let mut dot = 20usize;
    let mut len = 0usize;
    while len < 20 && byte_at(src, len) != 0 {
        if byte_at(src, len) == b'.' {
            dot = len;
        }
        len += 1;
    }
    let base_end = dot.min(len).min(8);
    let mut k = 0usize;
    while k < base_end {
        let c = byte_at(src, k);
        set_byte(dst, off + k, if c >= b'a' && c <= b'z' { c - 32 } else { c });
        k += 1;
    }
    if dot < len {
        let mut e = 0usize;
        while e < 3 && dot + 1 + e < len {
            let c = byte_at(src, dot + 1 + e);
            set_byte(dst, off + 8 + e, if c >= b'a' && c <= b'z' { c - 32 } else { c });
            e += 1;
        }
    }
}

#[inline(never)]
fn synth_sector(api: &KrxApiTable, st: &mut MscState, lba: u32) {
    fill_bytes(&mut st.sec_buf, 0);
    if lba == 0 {
        // FAT16 Boot Sector (BPB)
        let _ = copy_bytes(&mut st.sec_buf, 0, &[0xEB, 0x3C, 0x90]);
        let _ = copy_bytes(&mut st.sec_buf, 3, b"KERNFS21");
        wr16(&mut st.sec_buf, 11, 512); // bytes/sector
        set_byte(&mut st.sec_buf, 13, SECTORS_PER_CLUSTER as u8);
        wr16(&mut st.sec_buf, 14, 1); // reserved sectors
        set_byte(&mut st.sec_buf, 16, 1); // 1 FAT copy
        wr16(&mut st.sec_buf, 17, 32); // max root entries
        wr16(&mut st.sec_buf, 19, TOTAL_SECTORS as u16);
        set_byte(&mut st.sec_buf, 21, 0xF8); // media
        wr16(&mut st.sec_buf, 22, FAT_SECTORS as u16);
        wr16(&mut st.sec_buf, 24, 32); // sectors/track
        wr16(&mut st.sec_buf, 26, 2); // heads
        set_byte(&mut st.sec_buf, 38, 0x29);
        wr32(&mut st.sec_buf, 39, 0x4B45_524E);
        let _ = copy_bytes(&mut st.sec_buf, 43, b"KERN RADIO ");
        let _ = copy_bytes(&mut st.sec_buf, 54, b"FAT16   ");
        set_byte(&mut st.sec_buf, 510, 0x55);
        set_byte(&mut st.sec_buf, 511, 0xAA);
        return;
    }
    if lba >= FAT_START_LBA && lba < ROOT_START_LBA {
        let fat_sec = (lba - FAT_START_LBA) as usize;
        let base_entry = fat_sec << 8;
        if fat_sec == 0 {
            wr16(&mut st.sec_buf, 0, 0xFFF8);
            wr16(&mut st.sec_buf, 2, 0xFFFF);
        }
        let mut f = 0usize;
        while f < st.file_count as usize {
            let sc = unsafe { *st.start_clust.get_unchecked(f) } as usize;
            let sz = unsafe { *st.sizes.get_unchecked(f) };
            let ncl = ((sz + 2047) >> 11).max(1) as usize;
            let mut c = 0usize;
            while c < ncl {
                let cl = sc + c;
                if cl >= base_entry && cl < base_entry + 256 {
                    let val = if c + 1 < ncl { (cl + 1) as u16 } else { 0xFFFF };
                    wr16(&mut st.sec_buf, (cl - base_entry) << 1, val);
                }
                c += 1;
            }
            f += 1;
        }
        return;
    }
    if lba >= ROOT_START_LBA && lba < DATA_START_LBA {
        let sec_idx = (lba - ROOT_START_LBA) as usize;
        let mut slot = 0usize;
        if sec_idx == 0 {
            let _ = copy_bytes(&mut st.sec_buf, 0, b"KERN RADIO ");
            set_byte(&mut st.sec_buf, 11, 0x08); // Volume label
            slot = 1;
        }
        let first_f = if sec_idx == 0 { 0 } else { 15 };
        let mut f = first_f;
        while f < st.file_count as usize && slot < 16 {
            let off = slot << 5;
            let nm = unsafe { st.names.get_unchecked(f) };
            format_83(nm, &mut st.sec_buf, off);
            set_byte(&mut st.sec_buf, off + 11, 0x01); // Read-only
            wr16(&mut st.sec_buf, off + 26, unsafe { *st.start_clust.get_unchecked(f) });
            wr32(&mut st.sec_buf, off + 28, unsafe { *st.sizes.get_unchecked(f) });
            slot += 1;
            f += 1;
        }
        return;
    }
    if lba >= DATA_START_LBA {
        let rel = lba - DATA_START_LBA;
        let clust = (rel >> 2) as u16 + 2;
        let mut f = 0usize;
        while f < st.file_count as usize {
            let sc = unsafe { *st.start_clust.get_unchecked(f) };
            let sz = unsafe { *st.sizes.get_unchecked(f) };
            let ncl = ((sz + 2047) >> 11).max(1) as u16;
            if clust >= sc && clust < sc + ncl {
                let file_off = ((clust - sc) as u32 * 2048) + ((rel & 3) * 512);
                let dir_id = unsafe { *st.dirs.get_unchecked(f) };
                let pfx: &[u8] = if dir_id == 0 {
                    b"/user/media/"
                } else if dir_id == 1 {
                    b"/user/scripts/"
                } else {
                    b"/apps/"
                };
                let mut p = copy_bytes(&mut st.path_buf, 0, pfx);
                let nm = unsafe { st.names.get_unchecked(f) };
                let mut k = 0usize;
                while k < 20 && byte_at(nm, k) != 0 && p < st.path_buf.len() {
                    set_byte(&mut st.path_buf, p, byte_at(nm, k));
                    p += 1;
                    k += 1;
                }
                let _ = api.read_file_at(
                    subslice(&st.path_buf, 0, p),
                    file_off,
                    &mut st.sec_buf,
                );
                return;
            }
            f += 1;
        }
    }
}

fn page_entry(cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut MscState) };
    if cmd == 0 {
        st.file_count = 0;
        let mut next_cl = 2u16;
        scan_dir(api, st, b"/user/media", 0, &mut next_cl);
        scan_dir(api, st, b"/user/scripts", 1, &mut next_cl);
        scan_dir(api, st, b"/apps", 2, &mut next_cl);
        st.scanned = 1;
        return 1;
    }
    if cmd == 1 {
        synth_sector(api, st, st.cur_lba);
        return 1;
    }
    0
}

krx_entry!(page_entry);
