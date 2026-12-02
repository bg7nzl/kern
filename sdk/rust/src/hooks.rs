//! Generic, App-Agnostic Inter-App Extension Hook Discovery (`abi::scope::HOOK`).
//!
//! Any `.krx` / `.mod` application defines its own extension points by name (e.g.
//! `"settings.battery"`, `"vfo.menu"`, `"explorer.open"`) and calls `scan_hooks`
//! to discover installed packages declaring `[[action]] hook = "<point>"` in `krx.toml`.
//! Zero central registry, zero resident firmware Flash overhead, zero panic/reloc bloat.

use crate::{KrxApiTable, KrxDirEntry, scope};

/// Discovered extension hook entry (`48 B`, zero heap, C-layout).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct KrxHookEntry {
    pub path: [u8; 28],
    pub label: [u8; 12],
    pub hook_id: u16,
    pub arg: u8,
    pub icon_id: u8,
    pub path_len: u8,
    pub label_len: u8,
    /// `KrxPreamble.app_type` (`0 = App`, `1 = Service`, `2 = Daemon`, `3 = Driver`, `4 = Module`).
    pub pkg_type: u8,
    pub _pad: u8,
}

impl KrxHookEntry {
    pub const fn empty() -> Self {
        Self {
            path: [0; 28],
            label: [0; 12],
            hook_id: 0,
            arg: 0,
            icon_id: 0,
            path_len: 0,
            label_len: 0,
            pkg_type: 0,
            _pad: 0,
        }
    }

    #[inline(always)]
    pub fn is_background(&self) -> bool {
        self.pkg_type == 1 || self.pkg_type == 2 || self.pkg_type == 3
    }

    #[inline(always)]
    pub fn path_bytes(&self) -> &[u8] {
        let n = (self.path_len as usize).min(self.path.len());
        unsafe { core::slice::from_raw_parts(self.path.as_ptr(), n) }
    }

    #[inline(always)]
    pub fn label_bytes(&self) -> &[u8] {
        let n = (self.label_len as usize).min(self.label.len());
        unsafe { core::slice::from_raw_parts(self.label.as_ptr(), n) }
    }

    /// Invoke this hook: launches foreground `App`/`Module` into Zone B (returning to caller on exit)
    /// or starts a background `Service`/`Daemon`/`Driver` in Zone A without leaving the host app.
    #[inline(always)]
    pub fn invoke(&self, api: &KrxApiTable) -> bool {
        let start_arg = ((self.arg as usize) << 16) | (self.hook_id as usize);
        api.launch_pkg_arg(self.path_bytes(), start_arg)
    }
}

#[inline(always)]
fn byte_at(buf: &[u8], idx: usize) -> u8 {
    unsafe { *buf.as_ptr().add(idx) }
}

#[inline(always)]
fn slice_at(buf: &[u8], start: usize, len: usize) -> &[u8] {
    unsafe { core::slice::from_raw_parts(buf.as_ptr().add(start), len) }
}

#[inline(always)]
fn copy_raw(dst: &mut [u8], off: usize, src: &[u8]) {
    let dp = dst.as_mut_ptr();
    let sp = src.as_ptr();
    let mut i = 0usize;
    while i < src.len() {
        unsafe { core::ptr::write_volatile(dp.add(off + i), *sp.add(i)) };
        i += 1;
    }
}

#[inline(always)]
fn zero_raw(ptr: *mut u8, len: usize) {
    let mut i = 0usize;
    while i < len {
        unsafe { core::ptr::write_volatile(ptr.add(i), 0) };
        i += 1;
    }
}

#[inline(always)]
fn rd_u16_le(buf: &[u8], off: usize) -> u16 {
    (byte_at(buf, off) as u16) | ((byte_at(buf, off + 1) as u16) << 8)
}

/// Scan `/apps` for installed `.krx`/`.mod` packages declaring `scope::HOOK` matching
/// `target_hook_id` (or ALL hooks if `target_hook_id == 0`), writing up to `out.len()`
/// entries into `out` using caller-supplied `hdr_scratch` (`>= 384 B` recommended).
#[inline(never)]
pub fn scan_hooks(
    api: &KrxApiTable,
    target_hook_id: u16,
    hdr_scratch: &mut [u8],
    out: &mut [KrxHookEntry],
) -> usize {
    if out.is_empty() || hdr_scratch.len() < 40 {
        return 0;
    }
    let mut ent = core::mem::MaybeUninit::<KrxDirEntry>::uninit();
    let ent = unsafe { ent.assume_init_mut() };
    let mut pbuf = core::mem::MaybeUninit::<[u8; 28]>::uninit();
    let pbuf = unsafe { pbuf.assume_init_mut() };
    let mut found = 0usize;
    let mut dir_off = 0u32;

    while found < out.len() {
        if api.list_dir_page(b"/apps", dir_off, core::slice::from_mut(ent)) == 0 {
            break;
        }
        dir_off += 1;
        if ent.is_dir != 0 {
            continue;
        }
        let mut nlen = 0usize;
        while nlen < 24 && byte_at(&ent.name, nlen) != 0 {
            nlen += 1;
        }
        if nlen < 5 {
            continue;
        }
        let has_pfx = nlen > 6
            && byte_at(&ent.name, 0) == b'/'
            && byte_at(&ent.name, 1) == b'a'
            && byte_at(&ent.name, 5) == b'/';
        let short_start = if has_pfx { 6 } else { 0 };
        let short_len = nlen - short_start;
        if short_len + 6 > 28 {
            continue;
        }
        copy_raw(pbuf, 0, b"/apps/");
        copy_raw(pbuf, 6, slice_at(&ent.name, short_start, short_len));
        let plen = 6 + short_len;

        let nread = api.read_file_at(slice_at(pbuf, 0, plen), 0, hdr_scratch);
        if nread < 28
            || byte_at(hdr_scratch, 0) != b'K'
            || byte_at(hdr_scratch, 1) != b'R'
            || byte_at(hdr_scratch, 2) != b'X'
            || byte_at(hdr_scratch, 3) != b'2'
        {
            continue;
        }
        let hdr_len = (rd_u16_le(hdr_scratch, 8) as usize).min(nread);
        let mut off = 24usize;
        let mut pkg_icon = crate::icon::APPS;
        let mut act_off = 0usize;
        let mut act_end = 0usize;

        while off + 4 <= hdr_len {
            let sid = rd_u16_le(hdr_scratch, off);
            let slen = rd_u16_le(hdr_scratch, off + 2) as usize;
            if slen < 4 || off + slen > hdr_len {
                break;
            }
            if sid == 0x0001 && slen >= 14 {
                pkg_icon = byte_at(hdr_scratch, off + 12);
            } else if sid == 0x000B && slen >= 20 {
                act_off = off + 4;
                act_end = off + slen;
            }
            off += slen;
        }

        if act_off == 0 {
            continue;
        }
        let mut pos = act_off;
        while pos + 16 <= act_end && found < out.len() {
            let aid = rd_u16_le(hdr_scratch, pos);
            let smask = byte_at(hdr_scratch, pos + 2);
            let flags = byte_at(hdr_scratch, pos + 3);
            if (smask & scope::HOOK) != 0 && (target_hook_id == 0 || aid == target_hook_id) {
                let dst = unsafe { out.get_unchecked_mut(found) };
                zero_raw(
                    dst as *mut KrxHookEntry as *mut u8,
                    core::mem::size_of::<KrxHookEntry>(),
                );
                copy_raw(&mut dst.path, 0, slice_at(pbuf, 0, plen));
                dst.path_len = plen as u8;
                let mut llen = 0usize;
                while llen < 12 && byte_at(hdr_scratch, pos + 4 + llen) != 0 {
                    unsafe {
                        *dst.label.as_mut_ptr().add(llen) = byte_at(hdr_scratch, pos + 4 + llen);
                    }
                    llen += 1;
                }
                dst.label_len = llen as u8;
                dst.hook_id = aid;
                dst.arg = flags;
                dst.icon_id = pkg_icon;
                dst.pkg_type = byte_at(hdr_scratch, 4);
                found += 1;
            }
            pos += 16;
        }
    }
    found
}
