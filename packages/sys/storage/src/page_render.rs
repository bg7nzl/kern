//! P1 v2 Block 1 (`PAGE_RENDER`): Smooth Kinetic-Scrollable Storage & Flash Health Renderer.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_CENTER, ALIGN_LEFT, ALIGN_RIGHT, COLOR_CLEAR, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB,
    KrxApiTable, krx_entry, nth_packed_slice,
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
    y >= 2 && y <= 68
}

fn page_entry(_cmd: u32, api: &KrxApiTable, arg: *const ()) -> u32 {
    if arg.is_null() {
        return 0;
    }
    let st = unsafe { &mut *(arg as *mut StorageState) };
    if st.ok == 0 {
        api.draw_text(64, 34, b"Storage unavailable", FONT_MUMATRIX, COLOR_FILL, ALIGN_CENTER);
        return 0;
    }

    let sy = st.cur_y;
    let total_kb = (st.total_sec as u32) << 2;
    let used_kb = (st.used_sec as u32) << 2;
    let free_kb = (st.free_sec.saturating_add(st.recl_sec) as u32) << 2;
    let pct = if st.total_sec > 0 {
        udiv32(api, (st.used_sec as u32).saturating_mul(100), st.total_sec as u32).min(100) as u8
    } else {
        0
    };

    // ── Section 1: Capacity Overview (y = 10..42) ───────────────────────────
    let y0 = 17 - sy;
    if vis(y0) {
        let mut p = push_u16_dec(&mut st.fmt_buf, 0, used_kb as u16, 1);
        p = copy_bytes(&mut st.fmt_buf, p, b" / ");
        p = push_u16_dec(&mut st.fmt_buf, p, total_kb as u16, 1);
        p = copy_bytes(&mut st.fmt_buf, p, b" KB");
        api.draw_text(4, y0, subslice(&st.fmt_buf, 0, p), FONT_MUMATRIX, COLOR_FILL, ALIGN_LEFT);

        let mut pp = push_u16_dec(&mut st.fmt_buf, 0, pct as u16, 1);
        pp = copy_bytes(&mut st.fmt_buf, pp, b"%");
        api.draw_text(120, y0, subslice(&st.fmt_buf, 0, pp), FONT_MUMATRIX, COLOR_FILL, ALIGN_RIGHT);
    }

    // Segmented capacity bar: solid=used, dither=reclaimable, empty=free
    let ybar = 21 - sy;
    if ybar >= 8 && ybar <= 58 {
        api.draw_rect(4, ybar, 116, 7, COLOR_FILL);
        if st.total_sec > 0 {
            let u_px = udiv32(api, (st.used_sec as u32) * 114, st.total_sec as u32).min(114) as u8;
            let r_px = udiv32(api, (st.recl_sec as u32) * 114, st.total_sec as u32)
                .min(114u32.saturating_sub(u_px as u32)) as u8;
            if u_px > 0 {
                api.fill_rect(5, ybar + 1, u_px, 5, COLOR_FILL);
            }
            if r_px > 0 {
                let mut x = 5 + u_px as i16;
                let end = x + r_px as i16;
                while x < end {
                    api.fill_rect(x, ybar + 1, 1, 5, COLOR_FILL);
                    x += 2;
                }
            }
        }
    }

    let ysub = 36 - sy;
    if vis(ysub) {
        draw_num_sfx(api, st, 4, ysub, free_kb as u16, b" KB free", ALIGN_LEFT);
        draw_num_sfx(api, st, 120, ysub, st.active_files, b" files", ALIGN_RIGHT);
    }

    // ── Section 2: Folder Breakdown (y = 43..88, zero harsh divider lines!) ─
    let yhdr1 = 44 - sy;
    if yhdr1 >= 8 && yhdr1 <= 56 {
        badge(api, 4, yhdr1, b"FOLDERS", b"");
    }
    const DNAMES: &[u8] = b"Apps & Modules\0User Data\0Preferences\0System\0";
    let mut d = 0u8;
    while d < 4 {
        let yd = 59 + (d as i16) * 9 - sy;
        if vis(yd) {
            api.draw_text(4, yd, nth_packed_slice(DNAMES, d), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
            let kb = (unsafe { *st.dir_bytes.get_unchecked(d as usize) } + 512) >> 10;
            draw_num_sfx(api, st, 120, yd, kb as u16, b" KB", ALIGN_RIGHT);
        }
        d += 1;
    }

    // ── Section 3: Flash Health & Endurance (y = 92..118) ───────────────────
    let yhl = 95 - sy;
    if yhl >= 8 && yhl <= 56 {
        let wear_pct = (st.wear >> 10).min(100) as u8;
        let health = 100u8.saturating_sub(wear_pct);
        let gi = if health >= 80 { 2 } else if health >= 40 { 1 } else { 0 };
        badge(api, 4, yhl, b"HEALTH", nth_packed_slice(b"WORN\0FAIR\0GOOD\0", gi));
        draw_num_sfx(api, st, 120, yhl + 5, health as u16, b"%", ALIGN_RIGHT);
    }
    let yw = 110 - sy;
    if vis(yw) {
        draw_num_sfx(api, st, 4, yw, st.wear.min(65535) as u16, b" erases", ALIGN_LEFT);
        let r_kb = (st.recl_sec as u32) << 2;
        draw_num_sfx(api, st, 120, yw, r_kb as u16, b" KB recl", ALIGN_RIGHT);
    }

    // ── Section 4: Format User Data Action (y = 118..129) ───────────────────
    let ybtn = 118 - sy;
    if ybtn >= 8 && ybtn <= 54 {
        if st.fmt_focused != 0 {
            badge(api, 26, ybtn, b"M", b"Format Storage");
        } else {
            api.draw_text(62, ybtn + 5, b"Format Storage", FONT_TOMTHUMB, COLOR_FILL, ALIGN_CENTER);
        }
    }

    // Clear status bar band + draw proportional scrollbar
    api.fill_rect(0, 0, 128, 8, COLOR_CLEAR);
    api.draw_scrollbar(124, 9, 52, st.cur_y.max(0) as u16, CONTENT_H as u16, VIEW_H as u16);
    0
}

krx_entry!(page_entry);
