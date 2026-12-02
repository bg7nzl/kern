//! Shared state and zero-reloc helpers for `pkgman.mod` (P1 paged).

use kern_sdk::{KrxApiTable, div_rem_10_u16};

pub const WINDOW_ROWS: usize = 4;
pub const DETAIL_PAGES: u8 = 3;
pub const MODAL_CONFIRM_DEL: u8 = 1;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PkgItem {
    pub name: [u8; 16],
    pub file: [u8; 20],
    pub author: [u8; 16],
    pub size: u32,
    pub crc32: u32,
    pub caps: u32,
    pub ver: [u8; 3],
    pub exec_type: u8,
    pub profile: u8,
    pub icon_id: u8,
    pub abi: u8,
    pub signed: u8,
    pub icon16_off: u16,
    pub _pad: u16,
}

#[repr(C, align(4))]
pub struct State {
    pub rows: [PkgItem; WINDOW_ROWS],
    pub detail_icon16: [u8; 32],
    pub has_icon16: u8,
    pub _pad0: u8,
    pub total: u16,
    pub sel: u16,
    pub top: u16,
    pub win_len: u8,
    pub filter: u8,        // 0=All, 1=Apps, 2=Modules
    pub view: u8,          // 0=List, 1=Detail
    pub detail_scroll: u8, // 0=Hero+Actions, 1=Permissions, 2=Binary Details
    pub btn: u8,           // 0=Launch, 1=Remove
    pub direct_detail: u8, // 1 if launched directly into detail from Home Hold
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
pub fn subslice(b: &[u8], start: usize, end: usize) -> &[u8] {
    unsafe { core::slice::from_raw_parts(b.as_ptr().add(start), end.saturating_sub(start)) }
}

#[inline(always)]
pub fn subslice_mut(b: &mut [u8], start: usize, end: usize) -> &mut [u8] {
    unsafe { core::slice::from_raw_parts_mut(b.as_mut_ptr().add(start), end.saturating_sub(start)) }
}

pub fn cstr(b: &[u8]) -> &[u8] {
    let mut i = 0;
    while i < b.len() && byte_at(b, i) != 0 {
        i += 1;
    }
    subslice(b, 0, i)
}

pub fn copy_bytes(dst: &mut [u8], off: usize, src: &[u8]) -> usize {
    let mut i = 0;
    while i < src.len() && off + i < dst.len() {
        set_byte(dst, off + i, byte_at(src, i));
        i += 1;
    }
    off + i
}

pub fn push_u16_dec(dst: &mut [u8], off: usize, mut v: u16, dec1: bool) -> usize {
    let mut tmp = [0u8; 6];
    let mut n = 0usize;
    if v == 0 {
        set_byte(&mut tmp, 0, b'0');
        n = 1;
    } else {
        while v > 0 && n < 5 {
            let (q, r) = div_rem_10_u16(v);
            set_byte(&mut tmp, n, b'0' + r);
            v = q;
            n += 1;
        }
    }
    let mut p = off;
    if dec1 && n == 1 && p + 3 <= dst.len() {
        set_byte(dst, p, b'0');
        set_byte(dst, p + 1, b'.');
        set_byte(dst, p + 2, byte_at(&tmp, 0));
        return p + 3;
    }
    while n > 0 && p < dst.len() {
        if dec1 && n == 1 {
            set_byte(dst, p, b'.');
            p += 1;
        }
        n -= 1;
        if p < dst.len() {
            set_byte(dst, p, byte_at(&tmp, n));
            p += 1;
        }
    }
    p
}

pub fn push_size_short(dst: &mut [u8], off: usize, size: u32) -> usize {
    if size < 1024 {
        let p = push_u16_dec(dst, off, size as u16, false);
        copy_bytes(dst, p, b"B")
    } else {
        let tenths = ((size >> 10) as u16) * 10 + ((((size & 1023) * 10) >> 10) as u16);
        let p = push_u16_dec(dst, off, tenths, true);
        copy_bytes(dst, p, b"K")
    }
}

pub fn push_hex32(dst: &mut [u8], off: usize, val: u32) -> usize {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut p = copy_bytes(dst, off, b"0x");
    let mut shift = 28i32;
    while shift >= 0 && p < dst.len() {
        let nib = ((val >> shift) & 0xF) as usize;
        set_byte(dst, p, byte_at(HEX, nib));
        p += 1;
        shift -= 4;
    }
    p
}

pub fn push_u32(api: &KrxApiTable, dst: &mut [u8], off: usize, mut v: u32) -> usize {
    let mut tmp = [0u8; 10];
    let mut n = 0usize;
    if v == 0 {
        set_byte(&mut tmp, 0, b'0');
        n = 1;
    } else {
        while v > 0 && n < 10 {
            let q = api.udivmod(v, 10);
            let r = (v - q * 10) as u8;
            set_byte(&mut tmp, n, b'0' + r);
            v = q;
            n += 1;
        }
    }
    let mut p = off;
    while n > 0 && p < dst.len() {
        n -= 1;
        set_byte(dst, p, byte_at(&tmp, n));
        p += 1;
    }
    p
}

#[inline(always)]
pub fn selected_item(st: &State) -> &PkgItem {
    let rel = st.sel.saturating_sub(st.top) as usize;
    unsafe { st.rows.get_unchecked(rel.min(WINDOW_ROWS - 1)) }
}
