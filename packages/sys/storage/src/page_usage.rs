//! P1 v2 Block 2 (`PAGE_USAGE`): Partition Usage Horizontal Bar Chart (`Apps`, `User`, `Prefs`, `System`, `Other`).
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_LEFT, ALIGN_RIGHT, COLOR_FILL, FONT_TOMTHUMB, KrxApiTable, krx_entry, nth_packed_slice,
};
use shared::*;

#[inline(never)]
fn draw_num_sfx(api: &KrxApiTable, st: &mut StorageState, x: i16, y: i16, val: u16, sfx: &[u8], align: i16) {
    let p = push_u16_dec(&mut st.fmt_buf, 0, val, 1);
    let p = copy_bytes(&mut st.fmt_buf, p, sfx);
    api.draw_text(x, y, subslice(&st.fmt_buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, align);
}

#[inline(never)]
fn badge(api: &KrxApiTable, x: i16, y: i16, k: &[u8], l: &[u8]) {
    draw_key_badge(api, x, y, k, l);
}

fn vis(y: i16) -> bool {
    y >= 10 && y <= 55
}

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut StorageState) };
    let sy = st.cur_y;

    // ── Section 2: USAGE Horizontal Bar Chart (y = 42..114) ─────────────────
    let yhdr1 = 42 - sy;
    if yhdr1 >= 8 && yhdr1 <= 48 {
        badge(api, 4, yhdr1, b"USAGE", b"");
        let fc = st.scanned_files.max(st.active_files);
        draw_num_sfx(api, st, 120, yhdr1 + 5, fc, b" files", ALIGN_RIGHT);
    }

    const BNAMES: &[u8] = b"Apps\0User\0Prefs\0System\0Other\0";
    let denom = st.total_file_bytes.max(1);
    let mut b = 0u8;
    while b < BUCKET_COUNT as u8 {
        let yrow = 58 + (b as i16) * 12 - sy;
        let bytes = unsafe { *st.dir_bytes.get_unchecked(b as usize) };
        let files = unsafe { *st.dir_files.get_unchecked(b as usize) };
        if vis(yrow) {
            let mut p = copy_bytes(&mut st.fmt_buf, 0, nth_packed_slice(BNAMES, b));
            p = copy_bytes(&mut st.fmt_buf, p, b" (");
            p = push_u16_dec(&mut st.fmt_buf, p, files, 1);
            set_byte(&mut st.fmt_buf, p, b')');
            api.draw_text(4, yrow, subslice(&st.fmt_buf, 0, p + 1), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

            let sn = fmt_size(api, &mut st.fmt_buf, bytes);
            api.draw_text(120, yrow, subslice(&st.fmt_buf, 0, sn), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
        }
        let ymb = yrow + 2;
        if ymb >= 9 && ymb <= 51 {
            // 25% Bayer dither track + solid proportional fill bar
            dither_rect(api, 4, ymb, 116, 3, 4);
            if bytes > 0 {
                let fw = udiv32(api, bytes.saturating_mul(116), denom).clamp(2, 116) as u8;
                api.fill_rect(4, ymb, fw, 3, COLOR_FILL);
            }
        }
        b += 1;
    }

    // ── Section 3: Accurate Flash Health & Endurance (PY25Q16: 100k P/E/sec) ─
    let yhl = 120 - sy;
    let avg_cyc = if st.total_sec > 0 {
        udiv32(api, st.wear, st.total_sec as u32)
    } else {
        0
    };
    let wear_pct = udiv32(api, avg_cyc, 1000).min(100) as u8;
    let health = 100u8.saturating_sub(wear_pct);
    if yhl >= 8 && yhl <= 48 {
        let gi = if health >= 80 { 2 } else if health >= 40 { 1 } else { 0 };
        badge(api, 4, yhl, b"HEALTH", nth_packed_slice(b"WORN\0FAIR\0GOOD\0", gi));
        draw_num_sfx(api, st, 120, yhl + 5, health as u16, b"%", ALIGN_RIGHT);
    }
    let yw1 = 135 - sy;
    if vis(yw1) {
        draw_num_sfx(api, st, 4, yw1, avg_cyc.min(65535) as u16, b" cyc/sec", ALIGN_LEFT);
        draw_num_sfx(api, st, 120, yw1, st.wear.min(65535) as u16, b" erases", ALIGN_RIGHT);
    }
    let yw2 = 144 - sy;
    if vis(yw2) {
        api.draw_text(4, yw2, b"PY25Q16 4K sec", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
        draw_num_sfx(api, st, 120, yw2, st.total_sec, b" blks", ALIGN_RIGHT);
    }
    0
}

krx_entry!(page_entry);
