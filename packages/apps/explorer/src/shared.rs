//! Shared zero-heap state & byte helpers for `explorer.krx` (`P1 v2`).
#![allow(dead_code)]

use kern_sdk::{div_rem_10_u16, icon};

pub const MAX_ITEMS: usize = 24;
pub const ROW_STEP_Y: i16 = 13;
pub const WINDOW_ROWS: usize = 4;
pub const MODAL_DEL: u8 = 1;

pub const CMD_SCAN_DIR: u32 = 1;
pub const CMD_RENDER_LIST: u32 = 2;
pub const CMD_LOAD_DETAIL: u32 = 1;
pub const CMD_RENDER_DETAIL: u32 = 2;

pub const DIRS: &[u8] = b"/user\0/pref\0/sys\0/apps\0/ext\0/log\0";
pub const DIR_COUNT: u8 = 6;

#[derive(Clone, Copy)]
#[repr(C)]
pub struct FileEntry {
    pub name: [u8; 20],
    pub size: u32,
    pub is_dir: u8,
    pub icon_id: u8,
    pub _pad: [u8; 2],
}

#[repr(C, align(4))]
pub struct State {
    pub items: [FileEntry; MAX_ITEMS],
    pub preview: [u8; 32],
    pub preview_len: u8,
    pub cur_path: [u8; 32],
    pub cur_path_len: u8,
    pub dir_idx: u8,
    pub count: u8,
    pub sel: u8,
    pub top: u8,
    pub view: u8, // 0 = list, 1 = detail
    pub btn: u8,  // 0 = open/launch, 1 = delete
    pub held_key: u8,
    pub repeat_steps: u8,
    pub is_dir_sel: u8,
    pub _pad: u8,
    pub cur_y: i16,
    pub target_y: i16,
    pub repeat_ms: u16,
    pub _pad2: u16,
    pub detail_size: u32,
}

#[inline(always)]
pub fn byte_at(b: &[u8], i: usize) -> u8 {
    unsafe { *b.as_ptr().add(i) }
}

#[inline(always)]
pub fn set_byte(b: &mut [u8], i: usize, v: u8) {
    unsafe {
        *b.as_mut_ptr().add(i) = v;
    }
}

#[inline(always)]
pub fn subslice(b: &[u8], s: usize, e: usize) -> &[u8] {
    let s = if s <= b.len() { s } else { b.len() };
    let e = if e <= b.len() && e >= s { e } else { s };
    unsafe { core::slice::from_raw_parts(b.as_ptr().add(s), e - s) }
}

pub fn fill_bytes(dst: &mut [u8], v: u8) {
    let mut i = 0;
    while i < dst.len() {
        set_byte(dst, i, v);
        i += 1;
    }
}

pub fn copy_bytes(dst: &mut [u8], off: usize, src: &[u8]) -> usize {
    let mut i = 0;
    while i < src.len() && off + i < dst.len() {
        set_byte(dst, off + i, byte_at(src, i));
        i += 1;
    }
    off + i
}

pub fn cstr(buf: &[u8]) -> &[u8] {
    let mut n = 0;
    while n < buf.len() && byte_at(buf, n) != 0 {
        n += 1;
    }
    subslice(buf, 0, n)
}

pub fn push_u16(buf: &mut [u8], mut p: usize, mut v: u16) -> usize {
    if v == 0 {
        if p < buf.len() {
            set_byte(buf, p, b'0');
            p += 1;
        }
        return p;
    }
    let mut tmp = [0u8; 6];
    let mut n = 0usize;
    while v > 0 && n < 6 {
        let (q, r) = div_rem_10_u16(v);
        set_byte(&mut tmp, n, b'0' + r as u8);
        n += 1;
        v = q;
    }
    while n > 0 && p < buf.len() {
        n -= 1;
        set_byte(buf, p, byte_at(&tmp, n));
        p += 1;
    }
    p
}

pub fn fmt_size(size: u32, buf: &mut [u8; 10]) -> &[u8] {
    let mut p = 0usize;
    if size >= 1024 {
        let kb10 = ((size * 10 + 512) >> 10).min(9999) as u16;
        let (whole, frac) = div_rem_10_u16(kb10);
        p = push_u16(buf, p, whole);
        if whole < 100 && p + 2 < buf.len() {
            set_byte(buf, p, b'.');
            set_byte(buf, p + 1, b'0' + frac as u8);
            p += 2;
        }
        if p < buf.len() {
            set_byte(buf, p, b'K');
            p += 1;
        }
    } else {
        p = push_u16(buf, p, size as u16);
        if p < buf.len() {
            set_byte(buf, p, b'B');
            p += 1;
        }
    }
    subslice(buf, 0, p)
}

pub fn ends_with_ci(name: &[u8], ext: &[u8]) -> bool {
    if name.len() < ext.len() {
        return false;
    }
    let start = name.len() - ext.len();
    let mut i = 0;
    while i < ext.len() {
        let mut a = byte_at(name, start + i);
        let mut b = byte_at(ext, i);
        if a >= b'A' && a <= b'Z' {
            a += 32;
        }
        if b >= b'A' && b <= b'Z' {
            b += 32;
        }
        if a != b {
            return false;
        }
        i += 1;
    }
    true
}

pub fn icon_for_entry(name: &[u8], is_dir: bool) -> u8 {
    if is_dir {
        return icon::FILE_FOLDER;
    }
    if ends_with_ci(name, b".krx") || ends_with_ci(name, b".mod") {
        icon::APPS
    } else if ends_with_ci(name, b".cfg") {
        icon::FILE_CFG
    } else if ends_with_ci(name, b".ch")
        || ends_with_ci(name, b".ct")
        || ends_with_ci(name, b".zn")
        || ends_with_ci(name, b".bnd")
    {
        icon::FILE_TABLE
    } else if ends_with_ci(name, b".vfo") {
        icon::APP_RADIO
    } else if ends_with_ci(name, b".dat") || ends_with_ci(name, b".sig") {
        icon::FILE_CALIB
    } else if ends_with_ci(name, b".kfw") || ends_with_ci(name, b".bin") {
        icon::FILE_FW
    } else if ends_with_ci(name, b".log") || ends_with_ci(name, b".hst") {
        icon::FILE_LOG
    } else {
        icon::FILE_DOC
    }
}
