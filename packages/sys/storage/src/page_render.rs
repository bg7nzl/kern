//! P1 v2 Block 1 (`PAGE_RENDER`): Smooth Kinetic-Scrollable Storage & Flash Health Renderer.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::{
    ALIGN_CENTER, ALIGN_LEFT, ALIGN_RIGHT, COLOR_CLEAR, COLOR_FILL, FONT_MUMATRIX, FONT_TOMTHUMB,
    KrxApiTable, krx_entry, nth_packed_slice,
};
use shared::*;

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
        let mut p = push_u16_dec(&mut st.fmt_buf, 0, free_kb as u16, 1);
        p = copy_bytes(&mut st.fmt_buf, p, b" KB free");
        api.draw_text(4, ysub, subslice(&st.fmt_buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

        let mut f = push_u16_dec(&mut st.fmt_buf, 0, st.active_files, 1);
        f = copy_bytes(&mut st.fmt_buf, f, b" files");
        api.draw_text(120, ysub, subslice(&st.fmt_buf, 0, f), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
    }

    // ── Section 2: Folder Breakdown (y = 43..88) ────────────────────────────
    let ydiv1 = 41 - sy;
    if ydiv1 >= 9 && ydiv1 <= 63 {
        api.fill_rect(4, ydiv1, 116, 1, COLOR_FILL);
    }
    let yhdr1 = 49 - sy;
    if vis(yhdr1) {
        api.draw_text(4, yhdr1, b"Folders", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
    }
    const DNAMES: &[u8] = b"Apps & Modules\0User Data\0Preferences\0System\0";
    let mut d = 0u8;
    while d < 4 {
        let yd = 59 + (d as i16) * 9 - sy;
        if vis(yd) {
            api.draw_text(4, yd, nth_packed_slice(DNAMES, d), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
            let kb = (unsafe { *st.dir_bytes.get_unchecked(d as usize) } + 512) >> 10;
            let mut p = push_u16_dec(&mut st.fmt_buf, 0, kb as u16, 1);
            p = copy_bytes(&mut st.fmt_buf, p, b" KB");
            api.draw_text(120, yd, subslice(&st.fmt_buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
        }
        d += 1;
    }

    // ── Section 3: Flash Health & Endurance (y = 92..118) ───────────────────
    let ydiv2 = 91 - sy;
    if ydiv2 >= 9 && ydiv2 <= 63 {
        api.fill_rect(4, ydiv2, 116, 1, COLOR_FILL);
    }
    let yhl = 100 - sy;
    if vis(yhl) {
        let wear_pct = udiv32(api, st.wear, 1000).min(100) as u8;
        let health = 100u8.saturating_sub(wear_pct);
        api.draw_text(4, yhl, b"Flash Health", FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);
        let mut p = push_u16_dec(&mut st.fmt_buf, 0, health as u16, 1);
        p = copy_bytes(&mut st.fmt_buf, p, b"%");
        api.draw_text(120, yhl, subslice(&st.fmt_buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
    }
    let yw = 110 - sy;
    if vis(yw) {
        let mut p = push_u16_dec(&mut st.fmt_buf, 0, st.wear.min(65535) as u16, 1);
        p = copy_bytes(&mut st.fmt_buf, p, b" erases");
        api.draw_text(4, yw, subslice(&st.fmt_buf, 0, p), FONT_TOMTHUMB, COLOR_FILL, ALIGN_LEFT);

        let r_kb = (st.recl_sec as u32) << 2;
        let mut rp = push_u16_dec(&mut st.fmt_buf, 0, r_kb as u16, 1);
        rp = copy_bytes(&mut st.fmt_buf, rp, b" KB recl");
        api.draw_text(120, yw, subslice(&st.fmt_buf, 0, rp), FONT_TOMTHUMB, COLOR_FILL, ALIGN_RIGHT);
    }

    // ── Section 4: Format User Data Pill (y = 116..129) ─────────────────────
    let ybtn = 116 - sy;
    if ybtn >= 8 && ybtn <= 52 {
        let active = st.fmt_focused != 0;
        if active {
            api.fill_rect(14, ybtn, 96, 13, COLOR_FILL);
            api.clear_corners(14, ybtn, 96, 13);
            api.draw_text(62, ybtn + 9, b"Format Storage", FONT_MUMATRIX, COLOR_CLEAR, ALIGN_CENTER);
        } else {
            api.draw_rect(14, ybtn, 96, 13, COLOR_FILL);
            api.clear_corners(14, ybtn, 96, 13);
            api.draw_text(62, ybtn + 9, b"Format Storage", FONT_MUMATRIX, COLOR_FILL, ALIGN_CENTER);
        }
    }

    // Clear status bar band + draw proportional scrollbar
    api.fill_rect(0, 0, 128, 8, COLOR_CLEAR);
    api.draw_scrollbar(124, 9, 52, st.cur_y.max(0) as u16, CONTENT_H as u16, VIEW_H as u16);
    0
}

krx_entry!(page_entry);
