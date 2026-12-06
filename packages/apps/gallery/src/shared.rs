//! Shared State, Multi-Format Image Constants & Helpers for `gallery.krx` (`P1 v2`).
#![allow(dead_code, unused_imports)]

pub use kern_sdk::util::{
    byte_at, call_paged, copy_bytes, draw_key_badge, draw_key_badge_right, fill_bytes,
    push_u16_dec, set_byte, set_status_title as set_title, subslice, subslice_mut,
};
use kern_sdk::{KrxApiTable, Op, sub};

pub const PAGE_SCAN: u8 = 0;
pub const PAGE_GRID: u8 = 1;
pub const PAGE_VIEW: u8 = 2;
pub const PAGE_OPS: u8 = 3;
pub const PAGE_DECODE: u8 = 4;

pub const VIEW_GRID: u8 = 0;
pub const VIEW_IMAGE: u8 = 1;

pub const CMD_OPS_CAPTURE: u8 = 0;
pub const CMD_OPS_SHEET: u8 = 1;
pub const CMD_OPS_SPLASH: u8 = 2;
pub const CMD_OPS_ASK_DEL: u8 = 3;
pub const CMD_OPS_DO_DEL: u8 = 4;
pub const CMD_OPS_PICK_DONE: u8 = 5;
pub const CMD_OPS_GRID_SHEET: u8 = 6;

pub const MODAL_ACTIONS: u8 = 60;
pub const MODAL_DELETE: u8 = 61;
pub const MODAL_GRID_OPTS: u8 = 62;

pub const LAYOUT_GRID: u8 = 0;  // 3x2 compact thumbnails
pub const LAYOUT_LARGE: u8 = 1; // 2x1 large cards
pub const LAYOUT_LIST: u8 = 2;  // 3-row editorial list with mini-thumbs

/// IPC handoff slot for File Explorer / SSTV -> Gallery image viewing & picking intents.
pub const HANDOFF_GALLERY_PATH: u8 = 7;

/// Maximum gallery entries indexed in memory (full 24-byte filenames, zero truncation!).
pub const MAX_IMAGES: usize = 8;

/// Error codes returned by `decode_to_fb` / stored in `st.img_err`.
pub const ERR_NONE: u8 = 0;
pub const ERR_READ: u8 = 1;
pub const ERR_UNSUP: u8 = 2;
pub const ERR_CORRUPT: u8 = 3;

/// Thumbnail geometry: 32x16 pixels (4 bytes/row * 16 rows = 64 bytes per thumbnail).
/// Exact 4:1 downscale of 128x64!
pub const THUMB_W: usize = 32;
pub const THUMB_H: usize = 16;
pub const THUMB_BYTES: usize = 64;

/// Supported embedded image format tags.
pub const FMT_RAW: u8 = 0;  // 1024 B ST7565 column-major framebuffer / splash (.raw, .fb, .spl)
pub const FMT_KRIM: u8 = 1; // 8 B "KRIM" header + PackBits RLE or raw (.rle)
pub const FMT_BMP: u8 = 2;  // 1-bit monochrome Windows BMP (.bmp)
pub const FMT_PBM: u8 = 3;  // Netpbm P4 binary 1-bit bitmap (.pbm)
pub const FMT_ROW: u8 = 4;  // 1024 B row-major 1-bit monochrome (.kbm, .img)

#[inline(always)]
pub fn fb_ptr(api: &KrxApiTable) -> *mut u8 {
    api.call_op(Op::GfxDraw, sub::gfx_draw::FB as usize, 0, 0) as *mut u8
}

/// Draw a 50% Bayer-dithered rectangle (e.g. crisp hairline footer border when `h = 1, prog = 8`).
#[inline(always)]
pub fn dither_rect(api: &KrxApiTable, x: i16, y: i16, w: i16, h: i16, progress: u8) {
    let a0 = (sub::gfx_draw::DITHER as usize) | ((progress as usize) << 16);
    let a1 = (x as u16 as usize) | ((y as u16 as usize) << 16);
    let a2 = (w as u16 as usize) | ((h as u16 as usize) << 16);
    let _ = api.call_op(Op::GfxDraw, a0, a1, a2);
}

/// Show or completely hide the top status bar (prevents overlap in full-screen viewer).
#[inline(never)]
pub fn set_fullscreen_bar(api: &KrxApiTable, st: &mut GalleryState, fullscreen: bool) {
    if fullscreen {
        fill_bytes(subslice_mut(&mut st.io_buf, 0, 64), 0);
        let _ = api.call_op(
            Op::UiModal,
            sub::ui_modal::SET_BAR as usize,
            st.io_buf.as_ptr() as usize,
            0,
        );
    } else {
        set_title(api, b"Gallery");
    }
}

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

/// Detect supported embedded image format by filename extension; returns `0xFF` if unsupported.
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
    if ext_len < 2 || ext_len > 3 {
        return 0xFF;
    }
    let c0 = ascii_lower(byte_at(name, dot + 1)) as u32;
    let c1 = ascii_lower(byte_at(name, dot + 2)) as u32;
    let c2 = if ext_len == 3 { ascii_lower(byte_at(name, dot + 3)) as u32 } else { 0 };
    match (c0 << 16) | (c1 << 8) | c2 {
        0x726C65 => FMT_KRIM,                         // rle
        0x626D70 => FMT_BMP,                          // bmp
        0x70626D => FMT_PBM,                          // pbm
        0x6B626D | 0x696D67 => FMT_ROW,               // kbm, img
        0x726177 | 0x73706C | 0x666200 => FMT_RAW,    // raw, spl, fb
        _ => 0xFF,
    }
}

/// Build full path for entry `idx` (`/user/media/<name>` or `/user/splash/<name>`, or intent path).
#[inline(never)]
pub fn build_entry_path(st: &mut GalleryState, idx: usize) -> usize {
    if st.from_intent != 0 {
        return st.intent_len as usize;
    }
    let dir_id = unsafe { *st.dirs.get_unchecked(idx) };
    let prefix: &[u8] = if dir_id == 1 { b"/user/splash/" } else { b"/user/media/" };
    let mut p = copy_bytes(&mut st.path_buf, 0, prefix);
    let mut k = 0usize;
    while k < 24 && p < st.path_buf.len() {
        let b = byte_at(unsafe { st.names.get_unchecked(idx) }, k);
        if b == 0 {
            break;
        }
        set_byte(&mut st.path_buf, p, b);
        p += 1;
        k += 1;
    }
    p
}

#[inline(never)]
fn blit_1bit_rows(
    src: &[u8],
    slen: usize,
    off: usize,
    bw: usize,
    bh: usize,
    stride: usize,
    top_down: bool,
    fb: &mut [u8; 1024],
) -> bool {
    if bw == 0 || bh == 0 || off >= slen {
        return false;
    }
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
    true
}

/// Decode & strictly validate `KRIM`/PackBits `.rle`, 1-bit `.bmp`, P4 `.pbm`, `.kbm`/`.img`,
/// or `.raw`/`.fb`/`.spl` into a 1024 B ST7565 framebuffer. Returns `ERR_NONE` (0) on success.
#[inline(never)]
pub fn decode_to_fb(src: &[u8], slen: usize, fmt: u8, fb: &mut [u8; 1024]) -> u8 {
    fill_bytes(fb, 0);
    if slen < 2 {
        return ERR_CORRUPT;
    }
    if fmt == FMT_RAW {
        if slen < 128 {
            return ERR_CORRUPT;
        }
        let _ = copy_bytes(fb, 0, subslice(src, 0, slen.min(1024)));
        return ERR_NONE;
    }
    if fmt == FMT_ROW {
        return if slen >= 128 && blit_1bit_rows(src, slen, 0, 128, 64, 16, true, fb) {
            ERR_NONE
        } else {
            ERR_CORRUPT
        };
    }
    if fmt == FMT_KRIM {
        // Supports BOTH KRIM-headed .rle (fmt 0=raw, 1=PackBits) AND Kern native headerless PackBits .rle!
        let mut si = 0usize;
        if slen >= 8
            && byte_at(src, 0) == b'K'
            && byte_at(src, 1) == b'R'
            && byte_at(src, 2) == b'I'
            && byte_at(src, 3) == b'M'
        {
            let kind = byte_at(src, 6);
            if kind > 1 || byte_at(src, 4) > 128 || byte_at(src, 5) > 64 {
                return ERR_UNSUP;
            }
            if kind == 0 {
                let n = (slen - 8).min(1024);
                let _ = copy_bytes(fb, 0, subslice(src, 8, 8 + n));
                return if n >= 128 { ERR_NONE } else { ERR_CORRUPT };
            }
            si = 8;
        }
        let mut di = 0usize;
        while si < slen && di < 1024 {
            let hdr = byte_at(src, si);
            si += 1;
            if hdr <= 127 {
                let cnt = (hdr as usize) + 1;
                if si + cnt > slen {
                    return ERR_CORRUPT;
                }
                let mut k = 0usize;
                while k < cnt && di < 1024 {
                    set_byte(fb, di, byte_at(src, si));
                    si += 1;
                    di += 1;
                    k += 1;
                }
            } else if hdr > 128 {
                if si >= slen {
                    return ERR_CORRUPT;
                }
                let cnt = 257usize - (hdr as usize);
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
        return if di >= 128 { ERR_NONE } else { ERR_CORRUPT };
    }
    if fmt == FMT_BMP {
        if slen < 62 || byte_at(src, 0) != b'B' || byte_at(src, 1) != b'M' {
            return ERR_CORRUPT;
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
        if bpp != 1 {
            return ERR_UNSUP;
        }
        let top_down = bh_raw < 0;
        let bh = if top_down { -bh_raw } else { bh_raw };
        if bw <= 0 || bw > 256 || bh <= 0 || bh > 128 || off >= slen {
            return ERR_CORRUPT;
        }
        let bw = bw as usize;
        let bh = bh as usize;
        return if blit_1bit_rows(src, slen, off, bw, bh, ((bw + 31) >> 5) << 2, top_down, fb) {
            ERR_NONE
        } else {
            ERR_CORRUPT
        };
    }
    if fmt == FMT_PBM {
        if slen < 7 || byte_at(src, 0) != b'P' || byte_at(src, 1) != b'4' {
            return ERR_UNSUP;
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
            p += 1;
        }
        if bw == 0 || bw > 256 || bh == 0 || bh > 128 || p >= slen {
            return ERR_CORRUPT;
        }
        return if blit_1bit_rows(src, slen, p, bw, bh, (bw + 7) >> 3, true, fb) {
            ERR_NONE
        } else {
            ERR_CORRUPT
        };
    }
    ERR_UNSUP
}

/// Downscale a 1024 B ST7565 framebuffer into a 32x16 (64 B) packed row-major thumbnail.
#[inline(never)]
pub fn downscale_fb_to_thumb(fb: &[u8; 1024], thumb: &mut [u8; THUMB_BYTES]) {
    fill_bytes(thumb, 0);
    let mut ty = 0usize;
    while ty < THUMB_H {
        let base_y = ty << 2;
        let page = base_y >> 3;
        let nibble_shift = base_y & 7;
        let mut tx = 0usize;
        while tx < THUMB_W {
            let base_x = tx << 2;
            let mut lit = 0u8;
            const POP4: [u8; 16] = [0, 1, 1, 2, 1, 2, 2, 3, 1, 2, 2, 3, 2, 3, 3, 4];
            let mut dx = 0usize;
            while dx < 4 {
                let nib = (byte_at(fb, (page << 7) + base_x + dx) >> nibble_shift) & 0x0F;
                lit += unsafe { *POP4.get_unchecked(nib as usize) };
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
    pub names: [[u8; 24]; MAX_IMAGES],
    pub fmts: [u8; MAX_IMAGES],
    pub dirs: [u8; MAX_IMAGES], // 0 = /user/media/, 1 = /user/splash/
    pub thumb_ready: [u8; MAX_IMAGES], // 0 = pending, 1 = ok, 2 = error
    pub thumbs: [[u8; THUMB_BYTES]; MAX_IMAGES],
    pub count: u8,
    pub sel: u8,
    pub view: u8,
    pub scanned: u8,
    pub thumb_cursor: u8,
    pub invert: u8,
    pub img_loaded: u8,
    pub img_err: u8,
    pub from_intent: u8,
    pub pick_mode: u8,
    pub layout_mode: u8, // 0=Grid (3x2), 1=Large (2x1), 2=List
    pub sel_mask: u8,    // Multi-select bitmask over 0..MAX_IMAGES
    pub intent_len: u8,
    pub intent_fmt: u8,
    pub hud_div: u8,
    pub held_key: u8,
    pub m_down: u8,
    pub repeat_ms: u16,
    pub cur_y: i16,
    pub target_y: i16,
    pub sel_x: i16,
    pub sel_y: i16,
    pub target_sx: i16,
    pub target_sy: i16,
    pub slide_x: i16,
    pub hud_y: i16,      // 0 = visible at y=53, 12 = slid smoothly off-screen
    pub hud_target: i16, // 0 or 12
    pub hud_timer_ms: u16,
    pub path_buf: [u8; 36],
    pub fmt_buf: [u8; 20],
    pub io_buf: [u8; 1024],
}
