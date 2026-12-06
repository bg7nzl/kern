//! P1 Block 0: Directory Scanner & Kinetic File List Renderer for `explorer.krx`.
#![no_std]
#![no_main]

mod shared;

use kern_sdk::util::draw_key_badge;
use kern_sdk::{
    ALIGN_CENTER, COLOR_CLEAR, COLOR_FILL, FONT_TOMTHUMB, KRX_WIDGET_MENU_ITEM, KrxApiTable,
    KrxDirEntry, KrxWidget, Op, krx_entry, nth_packed_slice,
};
use shared::*;

fn scan_dir(api: &KrxApiTable, st: &mut State) {
    let dir = nth_packed_slice(DIRS, st.dir_idx);
    let mut ent = KrxDirEntry {
        name: [0; 24],
        size: 0,
        is_dir: 0,
        reserved: [0; 3],
    };
    st.count = 0;
    let mut off = 0u32;
    while (st.count as usize) < MAX_ITEMS
        && api.list_dir_page(dir, off, core::slice::from_mut(&mut ent)) > 0
    {
        off += 1;
        let nm = cstr(&ent.name);
        let mut start = 0usize;
        let mut i = 0usize;
        while i < nm.len() {
            if byte_at(nm, i) == b'/' {
                start = i + 1;
            }
            i += 1;
        }
        let short = subslice(nm, start, nm.len());
        let dst = unsafe { st.items.get_unchecked_mut(st.count as usize) };
        fill_bytes(&mut dst.name, 0);
        let _ = copy_bytes(&mut dst.name, 0, short);
        dst.size = ent.size;
        dst.is_dir = ent.is_dir;
        dst.icon_id = icon_for_entry(short, ent.is_dir != 0);
        st.count += 1;
    }
    st.sel = 0;
    st.top = 0;
    st.cur_y = 0;
    st.target_y = 0;
}

fn render_list(api: &KrxApiTable, st: &State) {
    if st.count == 0 {
        api.draw_text(
            64,
            32,
            b"Empty directory",
            FONT_TOMTHUMB,
            COLOR_FILL,
            ALIGN_CENTER,
        );
        draw_key_badge(api, 34, 46, b"*", b"Next Folder");
        return;
    }

    let mut i = 0u8;
    while i < st.count {
        let y = 10 + (i as i16) * ROW_STEP_Y - st.cur_y;
        if y > -12 && y < 64 {
            let ent = unsafe { st.items.get_unchecked(i as usize) };
            let name = cstr(&ent.name);
            let mut sbuf = [0u8; 10];
            let val = if ent.is_dir != 0 {
                b"DIR" as &[u8]
            } else {
                fmt_size(ent.size, &mut sbuf)
            };
            let w = KrxWidget {
                x: 2,
                y,
                w: 120,
                h: 13,
                a: u8::from(i == st.sel),
                b: ent.icon_id,
                extra: 0,
                _pad: [0; 2],
                p0: name.as_ptr(),
                len0: name.len() as u16,
                p1: val.as_ptr(),
                len1: val.len() as u16,
            };
            let _ = api.call_op(
                Op::UiWidget,
                KRX_WIDGET_MENU_ITEM as usize,
                (&w as *const KrxWidget) as usize,
                0,
            );
        }
        i += 1;
    }

    api.fill_rect(0, 0, 128, 9, COLOR_CLEAR);
    if st.count as usize > WINDOW_ROWS {
        api.draw_scrollbar(
            125,
            10,
            52,
            st.cur_y.max(0) as u16,
            (st.count as u16) * (ROW_STEP_Y as u16),
            52,
        );
    }
}

fn page_entry(cmd: u32, api: &KrxApiTable, param: *const ()) -> u32 {
    if param.is_null() {
        return 0;
    }
    if cmd == CMD_SCAN_DIR {
        let st = unsafe { &mut *(param as *mut State) };
        scan_dir(api, st);
    } else {
        let st = unsafe { &*(param as *const State) };
        render_list(api, st);
    }
    1
}

krx_entry!(page_entry);
