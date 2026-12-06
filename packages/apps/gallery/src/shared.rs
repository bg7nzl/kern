//! Shared State, Multi-Format Image Constants & Helpers for `gallery.krx` (`P1 v2`).
#![allow(dead_code, unused_imports)]

pub use kern_sdk::util::{
    byte_at, call_paged, copy_bytes, draw_key_badge, draw_key_badge_right, fill_bytes,
    push_u16_dec, set_byte, set_status_title as set_title, subslice,
};
use kern_sdk::{KrxApiTable, Op, sub};

#[inline(always)]
pub fn fb_ptr(api: &KrxApiTable) -> *mut u8 {
    api.call_op(Op::GfxDraw, sub::gfx_draw::FB as usize, 0, 0) as *mut u8
}

pub const PAGE_SCAN: u8 = 0;
pub const PAGE_GRID: u8 = 1;
pub const PAGE_VIEW: u8 = 2;
pub const PAGE_OPS: u8 = 3;

pub const VIEW_GRID: u8 = 0;
pub const VIEW_IMAGE: u8 = 1;

pub const MODAL_ACTIONS: u8 = 60;
pub const MODAL_DELETE: u8 = 61;

pub const CMD_OPS_CAPTURE: u8 = 0;
pub const CMD_OPS_SHEET: u8 = 1;
pub const CMD_OPS_SPLASH: u8 = 2;
pub const CMD_OPS_ASK_DEL: u8 = 3;
pub const CMD_OPS_DO_DEL: u8 = 4;

/// Maximum gallery entries indexed in memory (3x3 scrollable grid).
pub const MAX_IMAGES: usize = 9;

/// Thumbnail geometry: 32x16 pixels (4 bytes/row * 16 rows = 64 bytes per thumbnail).
/// Exact 4:1 downscale of 128x64!
pub const THUMB_W: usize = 32;
pub const THUMB_H: usize = 16;
pub const THUMB_BYTES: usize = 64;

/// Supported embedded image format tags.
pub const FMT_RAW: u8 = 0; // 1024 B ST7565 column-major framebuffer
pub const FMT_KRIM: u8 = 1; // 8 B "KRIM" header + PackBits RLE or raw
pub const FMT_BMP: u8 = 2; // 1-bit monochrome Windows BMP
pub const FMT_PBM: u8 = 3; // Netpbm P4 binary 1-bit bitmap

#[inline(always)]
pub fn cstr_len(buf: &[u8]) -> usize {
    let mut n = 0usize;
    while n < buf.len() && byte_at(buf, n) != 0 {
        n += 1;
    }
    n
}

#[inline(always)]
pub fn ascii_lower(b: u8) -> u8 {
    if b >= b'A' && b <= b'Z' { b + 32 } else { b }
}

/// Detect supported image format by filename extension; returns `0xFF` if unsupported.
#[inline(never)]
pub fn detect_ext(name: &[u8]) -> u8 {
    let len = cstr_len(name);
    if len < 4 {
        return 0xFF;
    }
    let mut dot = len;
    let mut i = len;
    while i > 0 {
        i -= 1;
        if byte_at(name, i) == b'.' {
            dot = i;
            break;
        }
    }
    if dot >= len {
        return 0xFF;
    }
    let ext_len = len - dot - 1;
    let c0 = ascii_lower(byte_at(name, dot + 1));
    let c1 = if ext_len >= 2 { ascii_lower(byte_at(name, dot + 2)) } else { 0 };
    let c2 = if ext_len >= 3 { ascii_lower(byte_at(name, dot + 3)) } else { 0 };
    if ext_len == 3 && c0 == b'r' && c1 == b'l' && c2 == b'e' {
        FMT_KRIM
    } else if ext_len == 3 && c0 == b'b' && c1 == b'm' && c2 == b'p' {
        FMT_BMP
    } else if ext_len == 3 && c0 == b'p' && c1 == b'b' && c2 == b'm' {
        FMT_PBM
    } else if (ext_len == 3 && c0 == b'r' && c1 == b'a' && c2 == b'w')
        || (ext_len == 2 && c0 == b'f' && c1 == b'b')
    {
        FMT_RAW
    } else {
        0xFF
    }
}

/// Build `/user/media/<name>` into `dst` and return byte length.
#[inline(never)]
pub fn build_media_path(dst: &mut [u8; 40], name: &[u8; 16]) -> usize {
    let mut p = copy_bytes(dst, 0, b"/user/media/");
    let nlen = cstr_len(name).min(16);
    p = copy_bytes(dst, p, subslice(name, 0, nlen));
    p
}

/// Decode a `KRIM` (fmt 0=raw, 1=PackBits RLE), `BMP` (1-bit), `PBM` (P4), or `RAW` (1024 B)
/// file buffer `src[..slen]` into a 1024-byte ST7565 column-major framebuffer `fb`.
/// Returns `true` if decoded cleanly.
#[inline(never)]
pub fn decode_to_fb(src: &[u8], slen: usize, fmt: u8, fb: &mut [u8; 1024]) -> bool {
    fill_bytes(fb, 0);
    if fmt == FMT_RAW {
        let n = slen.min(1024);
        let _ = copy_bytes(fb, 0, subslice(src, 0, n));
        return n >= 128;
    }
    if fmt == FMT_KRIM {
        if slen < 8
            || byte_at(src, 0) != b'K'
            || byte_at(src, 1) != b'R'
            || byte_at(src, 2) != b'I'
            || byte_at(src, 3) != b'M'
        {
            return false;
        }
        let kind = byte_at(src, 6);
        if kind == 0 {
            let n = (slen - 8).min(1024);
            let _ = copy_bytes(fb, 0, subslice(src, 8, 8 + n));
            return true;
        }
        if kind == 1 {
            // PackBits RLE decode into 1024 B ST7565 page-major buffer
            let mut si = 8usize;
            let mut di = 0usize;
            while si < slen && di < 1024 {
                let hdr = byte_at(src, si) as i8;
                si += 1;
                if hdr >= 0 {
                    let cnt = (hdr as usize) + 1;
                    let mut k = 0usize;
                    while k < cnt && si < slen && di < 1024 {
                        set_byte(fb, di, byte_at(src, si));
                        si += 1;
                        di += 1;
                        k += 1;
                    }
                } else if hdr != -128 {
                    let cnt = (1 - hdr as i16) as usize;
                    if si >= slen {
                        break;
                    }
                    let val = byte_at(src, si);
                    si += 1;
                    let mut k = 0usize;
                    while k < cnt && di < 1024 {
                        set_byte(fb, di, val);
                        di += 1;
                        k += 1;
                    }
                }
            }
            return di > 0;
        }
        return false;
    }
    if fmt == FMT_BMP {
        if slen < 62 || byte_at(src, 0) != b'B' || byte_at(src, 1) != b'M' {
            return false;
        }
        let u32_le = |o: usize| -> u32 {
            (byte_at(src, o) as u32)
                | ((byte_at(src, o + 1) as u32) << 8)
                | ((byte_at(src, o + 2) as u32) << 16)
                | ((byte_at(src, o + 3) as u32) << 24)
        };
        let off = u32_le(10) as usize;
        let bw = u32_le(18) as i32;
        let bh_raw = u32_le(22) as i32;
        let bpp = (byte_at(src, 28) as u16) | ((byte_at(src, 29) as u16) << 8);
        if bpp != 1 || bw <= 0 || bh_raw == 0 || off >= slen {
            return false;
        }
        let top_down = bh_raw < 0;
        let bh = if top_down { -bh_raw } else { bh_raw } as usize;
        let bw = bw as usize;
        let stride = ((bw + 31) >> 5) << 2;
        let ox = if bw < 128 { (128 - bw) >> 1 } else { 0 };
        let oy = if bh < 64 { (64 - bh) >> 1 } else { 0 };
        let max_y = bh.min(64);
        let max_x = bw.min(128);
        let mut y = 0usize;
        while y < max_y {
            let src_row = if top_down { y } else { bh - 1 - y };
            let row_off = off + src_row * stride;
            let dy = oy + y;
            let page = dy >> 3;
            let bit = 1u8 << (dy & 7);
            let mut x = 0usize;
            while x < max_x {
                let bi = row_off + (x >> 3);
                if bi < slen && (byte_at(src, bi) & (0x80u8 >> (x & 7))) != 0 {
                    let fi = (page << 7) + (ox + x);
                    if fi < 1024 {
                        let cur = byte_at(fb, fi);
                        set_byte(fb, fi, cur | bit);
                    }
                }
                x += 1;
            }
            y += 1;
        }
        return true;
    }
    if fmt == FMT_PBM {
        // Netpbm P4 binary 1-bit bitmap: "P4\n<w> <h>\n<packed rows>"
        if slen < 7 || byte_at(src, 0) != b'P' || byte_at(src, 1) != b'4' {
            return false;
        }
        let mut p = 2usize;
        let skip_ws = |i: &mut usize| {
            while *i < slen {
                let c = byte_at(src, *i);
                if c == b'#' {
                    while *i < slen && byte_at(src, *i) != b'\n' {
                        *i += 1;
                    }
                } else if c <= b' ' {
                    *i += 1;
                } else {
                    break;
                }
            }
        };
        let read_num = |i: &mut usize| -> usize {
            let mut v = 0usize;
            while *i < slen {
                let c = byte_at(src, *i);
                if c >= b'0' && c <= b'9' {
                    v = v * 10 + (c - b'0') as usize;
                    *i += 1;
                } else {
                    break;
                }
            }
            v
        };
        skip_ws(&mut p);
        let bw = read_num(&mut p);
        skip_ws(&mut p);
        let bh = read_num(&mut p);
        if p < slen {
            p += 1; // single whitespace delimiter after height
        }
        if bw == 0 || bh == 0 || p >= slen {
            return false;
        }
        let stride = (bw + 7) >> 3;
        let ox = if bw < 128 { (128 - bw) >> 1 } else { 0 };
        let oy = if bh < 64 { (64 - bh) >> 1 } else { 0 };
        let max_y = bh.min(64);
        let max_x = bw.min(128);
        let mut y = 0usize;
        while y < max_y {
            let row_off = p + y * stride;
            let dy = oy + y;
            let page = dy >> 3;
            let bit = 1u8 << (dy & 7);
            let mut x = 0usize;
            while x < max_x {
                let bi = row_off + (x >> 3);
                if bi < slen && (byte_at(src, bi) & (0x80u8 >> (x & 7))) != 0 {
                    let fi = (page << 7) + (ox + x);
                    if fi < 1024 {
                        let cur = byte_at(fb, fi);
                        set_byte(fb, fi, cur | bit);
                    }
                }
                x += 1;
            }
            y += 1;
        }
        return true;
    }
    false
}

/// Downscale a 1024 B ST7565 framebuffer into a 32x16 (64 B) packed row-major thumbnail
/// using 4x4 block majority sampling (>= 4 lit pixels out of 16 lights the thumbnail pixel).
#[inline(never)]
pub fn downscale_fb_to_thumb(fb: &[u8; 1024], thumb: &mut [u8; THUMB_BYTES]) {
    fill_bytes(thumb, 0);
    let mut ty = 0usize;
    while ty < THUMB_H {
        let base_y = ty << 2;
        let page = base_y >> 3;
        let nibble_shift = base_y & 7; // 0 or 4
        let mut tx = 0usize;
        while tx < THUMB_W {
            let base_x = tx << 2;
            let mut lit = 0u8;
            let mut dx = 0usize;
            while dx < 4 {
                let nib = (byte_at(fb, (page << 7) + base_x + dx) >> nibble_shift) & 0x0F;
                // Count set bits in 4-bit nibble
                lit += (nib & 1) + ((nib >> 1) & 1) + ((nib >> 2) & 1) + ((nib >> 3) & 1);
                dx += 1;
            }
            if lit >= 4 {
                let idx = (ty << 2) + (tx >> 3);
                let cur = byte_at(thumb, idx);
                set_byte(thumb, idx, cur | (0x80u8 >> (tx & 7)));
            }
            tx += 1;
        }
        ty += 1;
    }
}

#[repr(C, align(4))]
pub struct GalleryState {
    pub names: [[u8; 16]; MAX_IMAGES],
    pub sizes: [u16; MAX_IMAGES],
    pub fmts: [u8; MAX_IMAGES],
    pub thumb_ready: [u8; MAX_IMAGES],
    pub thumbs: [[u8; THUMB_BYTES]; MAX_IMAGES],
    pub count: u8,
    pub sel: u8,
    pub view: u8,
    pub scanned: u8,
    pub thumb_cursor: u8,
    pub show_hud: u8,
    pub invert: u8,
    pub img_loaded: u8,
    pub cur_y: i16,
    pub target_y: i16,
    pub slide_x: i16,
    pub path_buf: [u8; 40],
    pub fmt_buf: [u8; 32],
    pub sheet_buf: [u8; 96],
    pub io_buf: [u8; 1056],
}
