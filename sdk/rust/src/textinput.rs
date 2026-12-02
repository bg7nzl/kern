//! App-Agnostic `os.textinput` Hook IPC Protocol (`textinput.mod`).
//!
//! Allows any KRX package to invoke whichever installed module provides
//! `hook = "os.textinput"` (by default `/apps/textinput.mod`) with zero resident
//! MCU Flash overhead and caller-supplied scratch (zero stack bloat).

use crate::hooks::scan_hooks;
use crate::util::{byte_at, copy_bytes, set_byte, subslice};
use abi::hook_id;
use abi::types::KrxApiTable;

pub const HOOK_POINT: &[u8] = b"os.textinput";
pub const REQ_PATH: &[u8] = b"/user/ti.req";
pub const RES_PATH: &[u8] = b"/user/ti.res";

pub const FLAG_DIGITS_ONLY: u8 = 1 << 0;
pub const FLAG_SINGLE_LINE: u8 = 1 << 1;
pub const FLAG_UPPER: u8 = 1 << 2;

/// Write `/user/ti.req` and launch a known `os.textinput` provider at `provider_path`
/// (zero hook-scan code size when the caller already caches hooks in RAM).
#[inline]
pub fn launch_at_path(
    api: &KrxApiTable,
    provider_path: &[u8],
    scratch: &mut [u8],
    tag: u8,
    title: &[u8],
    initial: &[u8],
    max_len: u8,
    flags: u8,
    return_path: &[u8],
) -> bool {
    if scratch.len() < 16 || provider_path.is_empty() {
        return false;
    }
    let t_len = title.len().min(16);
    let r_len = return_path.len().min(32);
    let avail_init = scratch.len().saturating_sub(6 + t_len + r_len);
    let i_len = initial.len().min(128).min(avail_init);
    set_byte(scratch, 0, tag);
    set_byte(scratch, 1, max_len.clamp(1, 128));
    set_byte(scratch, 2, flags);
    set_byte(scratch, 3, t_len as u8);
    set_byte(scratch, 4, r_len as u8);
    set_byte(scratch, 5, i_len as u8);
    let mut pos = 6usize;
    pos += copy_bytes(scratch, pos, subslice(title, 0, t_len));
    pos += copy_bytes(scratch, pos, subslice(return_path, 0, r_len));
    pos += copy_bytes(scratch, pos, subslice(initial, 0, i_len));
    if !api.write_file(REQ_PATH, subslice(scratch, 0, pos)) {
        return false;
    }
    api.launch_pkg_arg(provider_path, tag as usize)
}

/// Request binary text input from any module hooking `"os.textinput"`.
///
/// Uses caller-provided `scratch` (`>= 64 B`, e.g. a field in `SharedState`) to avoid
/// allocating request buffers on the Cortex-M0+ stack.
#[inline]
pub fn launch_with_scratch(
    api: &KrxApiTable,
    scratch: &mut [u8],
    tag: u8,
    title: &[u8],
    initial: &[u8],
    max_len: u8,
    flags: u8,
    return_path: &[u8],
) -> bool {
    let mut hooks = [crate::hooks::KrxHookEntry::empty(); 1];
    if scan_hooks(api, hook_id(HOOK_POINT), &mut hooks) == 0 {
        return false;
    }
    launch_at_path(
        api,
        hooks[0].path_bytes(),
        scratch,
        tag,
        title,
        initial,
        max_len,
        flags,
        return_path,
    )
}

/// Consume a pending result written by `textinput.mod` (`/user/ti.res`) using caller `scratch`.
///
/// Deletes `/user/ti.res` immediately on read. Returns `Some((tag, confirmed, text_len))`.
#[inline]
pub fn take_result_with_scratch(
    api: &KrxApiTable,
    scratch: &mut [u8],
    out_buf: &mut [u8],
) -> Option<(u8, bool, usize)> {
    let n = api.read_file(RES_PATH, scratch);
    if n < 3 {
        return None;
    }
    let _ = api.remove_file(RES_PATH);
    let tag = byte_at(scratch, 0);
    let confirmed = byte_at(scratch, 1) != 0;
    let t_len = (byte_at(scratch, 2) as usize)
        .min((n as usize) - 3)
        .min(out_buf.len());
    let _ = copy_bytes(out_buf, 0, subslice(scratch, 3, 3 + t_len));
    Some((tag, confirmed, t_len))
}
