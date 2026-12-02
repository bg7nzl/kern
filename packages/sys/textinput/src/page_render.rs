//! P1 v2 Block 0 (`PAGE_RENDER`): Clean Multiline Editor, Selection Highlight, Suggestions & Presets.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_CLEAR, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB,
    KRX_WIDGET_MENU_ITEM, KrxApiTable, KrxWidget, Op, krx_entry, nth_packed_slice,
};
use shared::*;

const PRESET_LABELS: &[u8] = b"\
CQ CQ DE\0\
73 QSL\0\
QTH:\0\
SIMPLEX\0\
REPEATER\0\
EMERGENCY\0\
TEST 123\0\
UV-K1\0";

fn draw_presets(api: &KrxApiTable, st: &TextState) {
    let top = if st.preset_sel >= 4 { st.preset_sel - 3 } else { 0 };
    let mut r = 0u8;
    while r < 4 {
        let idx = top + r;
        if idx >= 8 {
            break;
        }
        let lbl = nth_packed_slice(PRESET_LABELS, idx);
        let w = KrxWidget {
            p0: lbl.as_ptr(),
            p1: b"".as_ptr(),
            x: 2,
            y: 9 + (r as i16) * 13,
            len0: lbl.len() as u16,
            len1: 0,
            extra: 0,
            w: 120,
            h: 13,
            a: u8::from(idx == st.preset_sel),
            b: 0,
            _pad: [0; 2],
        };
        let _ = api.call_op(Op::UiWidget, KRX_WIDGET_MENU_ITEM as usize, &raw const w as usize, 0);
        r += 1;
    }
    api.draw_scrollbar(124, 9, 52, top as u16, 8, 4);
}

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &*(arg as *const TextState) };

    if st.preset_open != 0 {
        draw_presets(api, st);
        return 0;
    }

    // 1. Clean framed multiline editor box (y = 9..41, 3 lines x 20 chars)
    api.draw_rect(2, 9, 124, 33, COLOR_FILL);
    api.clear_corners(2, 9, 124, 33);

    let (sel_lo, sel_hi) = if st.sel_anchor != 0xFF {
        let a = st.sel_anchor;
        let b = st.cursor;
        if a <= b { (a, b) } else { (b, a) }
    } else {
        (0xFF, 0xFF)
    };

    // Compute cursor visual row + total rows so multiline text scrolls smoothly
    let mut cur_row = 0i16;
    let mut tot_rows = 1i16;
    {
        let mut c = 0i16;
        let mut r = 0i16;
        let mut idx = 0u8;
        while idx <= st.len {
            if idx == st.cursor {
                cur_row = r;
            }
            if idx < st.len {
                if byte_at(&st.buf, idx as usize) == b'\n' {
                    c = 0;
                    r += 1;
                } else {
                    c += 1;
                    if c >= 20 {
                        c = 0;
                        r += 1;
                    }
                }
            }
            idx += 1;
        }
        tot_rows = (r + 1).max(1);
    }
    let scroll_row = if cur_row >= 3 { cur_row - 2 } else { 0 };

    let mut col = 0i16;
    let mut row = 0i16;
    let mut i = 0u8;
    while i <= st.len {
        let is_cur = i == st.cursor;
        let vrow = row - scroll_row;
        let x = 5 + col * 6;
        let y = 12 + vrow * 10;

        if i < st.len {
            let ch = byte_at(&st.buf, i as usize);
            if ch == b'\n' {
                if is_cur && vrow >= 0 && vrow < 3 && (st.blink_ticks & 4) == 0 {
                    api.fill_rect(x, y, 2, 8, COLOR_FILL);
                }
                col = 0;
                row += 1;
                i += 1;
                continue;
            }
            if vrow >= 0 && vrow < 3 {
                let in_sel = sel_lo != 0xFF && i >= sel_lo && i < sel_hi;
                if in_sel {
                    api.fill_rect(x, y, 6, 9, COLOR_FILL);
                }
                let ch_arr = [ch];
                api.draw_text(
                    x,
                    y + 7,
                    &ch_arr,
                    FONT_MUMATRIX,
                    if in_sel { COLOR_CLEAR } else { COLOR_FILL },
                    ALIGN_LEFT,
                );
                if is_cur && (st.blink_ticks & 4) == 0 {
                    api.fill_rect(x, y, 1, 9, if in_sel { COLOR_CLEAR } else { COLOR_FILL });
                }
            }
            col += 1;
            if col >= 20 {
                col = 0;
                row += 1;
            }
        } else if is_cur && vrow >= 0 && vrow < 3 && (st.blink_ticks & 4) == 0 {
            api.fill_rect(x, y, 2, 8, COLOR_FILL);
        }
        i += 1;
    }
    if tot_rows > 3 {
        api.draw_scrollbar(123, 11, 29, scroll_row as u16, tot_rows as u16, 3);
    }

    // 2. Live Suggestion Strip OR Active Multi-Tap Strip (y = 43..52)
    if st.tap_key > 0 {
        let chars = key_chars(st.tap_key - 1, st.mode);
        let active_i = if (st.tap_idx as usize) < chars.len() { st.tap_idx as usize } else { 0 };
        let mut cx = 4i16;
        let mut ci = 0usize;
        while ci < chars.len() && cx < 118 {
            let active = ci == active_i;
            let mut ch = byte_at(chars, ci);
            if ch == b' ' { ch = b'_'; } else if ch == b'\n' { ch = b'~'; }
            if st.mode == MODE_UPPER && ch >= b'a' && ch <= b'z' { ch -= 32; }
            if active {
                api.fill_rect(cx - 1, 44, 7, 9, COLOR_FILL);
            }
            let ca = [ch];
            api.draw_text(
                cx,
                51,
                &ca,
                FONT_TOMTHUMB,
                if active { COLOR_CLEAR } else { COLOR_FILL },
                ALIGN_LEFT,
            );
            cx += 9;
            ci += 1;
        }
    } else if st.sug_len > 0 {
        api.draw_text(4, 51, b"Sug:", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
        api.fill_rect(22, 44, (st.sug_len as u8) * 4 + 6, 9, COLOR_FILL);
        api.draw_text(
            25,
            51,
            subslice(&st.sug_buf, 0, st.sug_len as usize),
            FONT_TOMTHUMB,
            COLOR_CLEAR,
            ALIGN_LEFT,
        );
        api.draw_text(124, 51, b"[S2] Use", FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
    } else if st.sel_anchor != 0xFF {
        api.draw_text(4, 51, b"Selecting: [E] Del", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    } else {
        api.draw_text(4, 51, b"[S1] Presets  [S2] Sel", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    }

    // 3. Minimalist Bottom Key Bar (y = 55..63)
    api.fill_rect(2, 54, 124, 1, COLOR_FILL);
    let mstr = nth_packed_slice(b"Abc\0ABC\0abc\0123\0Sym\0", st.mode.min(4));
    api.draw_text(3, 62, b"[*]", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    api.draw_text(16, 62, mstr, FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    api.draw_text(40, 62, b"[#]Spc", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    api.draw_text(74, 62, b"[M]OK", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    api.draw_text(125, 62, b"[E]Del", FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
    0
}

krx_entry!(page_entry);
