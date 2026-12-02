//! P1 v2 Block 1 (`PAGE_DICT`): Live Prefix Dictionary Suggestions & Quick Amateur Radio Presets.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{KrxApiTable, krx_entry, nth_packed_slice};
use shared::*;

/// Curated amateur radio + everyday dictionary (zero-reloc packed byte table).
const DICT: &[u8] = b"\
CQ\0DE\0QTH\0QSL\0QRZ\0QRM\0QRN\0QSO\073\0\
TEST\0LOCAL\0SIMPLEX\0REPEATER\0EMERGENCY\0\
CALLING\0MOBILE\0PORTABLE\0BASE\0BEACON\0\
VHF\0UHF\0FM\0AM\0SSB\0CW\0APRS\0DMR\0\
KERN\0RADIO\0HOME\0SCAN\0FREQ\0TONE\0POWER\0\
CHANNEL\0ZONE\0CONTACT\0NOTES\0BACKUP\0";

const DICT_COUNT: u8 = 39;

pub const PRESETS: &[u8] = b"\
CQ CQ DE \0\
73 QSL \0\
QTH: \0\
SIMPLEX\0\
REPEATER\0\
EMERGENCY\0\
TEST 123\0\
UV-K1\0";

pub const PRESET_COUNT: u8 = 8;

fn to_upper(b: u8) -> u8 {
    if b >= b'a' && b <= b'z' { b - 32 } else { b }
}

/// cmd 0: Update live suggestion in `st.sug_buf` matching the word before `st.cursor`.
fn update_suggestion(st: &mut TextState) {
    st.sug_len = 0;
    let cur = (st.cursor as usize).min(st.len as usize);
    let mut start = cur;
    while start > 0 {
        let ch = byte_at(&st.buf, start - 1);
        if ch == b' ' || ch == b'\n' {
            break;
        }
        start -= 1;
    }
    let wlen = cur - start;
    st.sug_word_start = start as u8;
    if wlen == 0 || wlen > 12 {
        return;
    }

    let mut idx = 0u8;
    while idx < DICT_COUNT {
        let cand = nth_packed_slice(DICT, idx);
        if cand.len() > wlen {
            let mut m = 0usize;
            while m < wlen && to_upper(byte_at(cand, m)) == to_upper(byte_at(&st.buf, start + m)) {
                m += 1;
            }
            if m == wlen {
                let n = copy_bytes(&mut st.sug_buf, 0, cand);
                st.sug_len = n as u8;
                return;
            }
        }
        idx += 1;
    }
}

/// cmd 1: Insert preset `st.preset_sel` at cursor.
fn insert_preset(st: &mut TextState) {
    let p = nth_packed_slice(PRESETS, st.preset_sel.min(PRESET_COUNT - 1));
    let mut i = 0usize;
    while i < p.len() && (st.len as usize) < (st.max_len as usize) {
        let pos = st.cursor as usize;
        let mut j = st.len as usize;
        while j > pos {
            let prev = byte_at(&st.buf, j - 1);
            set_byte(&mut st.buf, j, prev);
            j -= 1;
        }
        set_byte(&mut st.buf, pos, byte_at(p, i));
        st.len += 1;
        st.cursor += 1;
        i += 1;
    }
    st.preset_open = 0;
    st.sug_len = 0;
}

fn page_entry(cmd: u32, _api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut TextState) };
    if cmd == 1 {
        insert_preset(st);
    } else {
        update_suggestion(st);
    }
    0
}

krx_entry!(page_entry);
