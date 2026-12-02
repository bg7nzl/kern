//! Hardware 32÷32 Divider (`DIV` @ `0x4002_3800`) driver for PY32F071.
//!
//! Replaces ~150-cycle Cortex-M0+ software division loops (`__aeabi_uidivmod` / `__aeabi_idivmod`)
//! with ~8-cycle AHB hardware division across the entire firmware. Critical-section guarded so both
//! thread mode and ISRs can divide safely without corrupting `DIV_DEND` / `DIV_SOR`.

#[cfg(all(target_arch = "arm", not(test)))]
use pac::{div, rcc};

/// Core hardware 32÷32 divider returning `(quot as u64) | ((rem as u64) << 32)` in `r0:r1`
/// (exact ARM AAPCS return layout for `__aeabi_uidivmod` / `__aeabi_idivmod`, zero stack sret).
#[cfg(all(target_arch = "arm", not(test)))]
#[inline(never)]
fn hw_divmod_raw(num: u32, den: u32, signed: u32) -> u64 {
    if den == 0 {
        return (num as u64) << 32;
    }
    if signed != 0 && num == 0x8000_0000 && den == 0xFFFF_FFFF {
        return 0x8000_0000;
    }
    cortex_m::interrupt::free(|_| unsafe {
        let ahb = rcc::RCC_AHBENR.read_volatile();
        if (ahb & rcc::AHBENR_DIV) == 0 {
            rcc::RCC_AHBENR.write_volatile(ahb | rcc::AHBENR_DIV);
        }
        div::DIV_SIGN.write_volatile(signed);
        div::DIV_DEND.write_volatile(num);
        div::DIV_SOR.write_volatile(den);
        while (div::DIV_STAT.read_volatile() & div::STAT_DIV_END) == 0 {}
        let q = div::DIV_QUOT.read_volatile();
        let r = div::DIV_REMA.read_volatile();
        (q as u64) | ((r as u64) << 32)
    })
}

/// Compute `(num / den, num % den)` using the PY32F071 hardware divider (`(0, num)` when `den == 0`).
#[inline(always)]
pub fn udivmod(num: u32, den: u32) -> (u32, u32) {
    #[cfg(all(target_arch = "arm", not(test)))]
    {
        let qr = hw_divmod_raw(num, den, 0);
        (qr as u32, (qr >> 32) as u32)
    }
    #[cfg(not(all(target_arch = "arm", not(test))))]
    {
        if den == 0 {
            (0, num)
        } else {
            (num / den, num % den)
        }
    }
}

/// Compute `num / den` (`0` when `den == 0`) via the PY32F071 hardware divider.
#[inline(always)]
pub fn udiv(num: u32, den: u32) -> u32 {
    udivmod(num, den).0
}

/// Signed 32÷32 hardware division `(num / den, num % den)` (`(0, num)` on `den == 0`).
#[inline(always)]
pub fn sdivmod(num: i32, den: i32) -> (i32, i32) {
    #[cfg(all(target_arch = "arm", not(test)))]
    {
        let qr = hw_divmod_raw(num as u32, den as u32, 1);
        (qr as u32 as i32, (qr >> 32) as u32 as i32)
    }
    #[cfg(not(all(target_arch = "arm", not(test))))]
    {
        if den == 0 {
            (0, num)
        } else if num == i32::MIN && den == -1 {
            (i32::MIN, 0)
        } else {
            (num / den, num % den)
        }
    }
}

/// Override ARM EABI software division intrinsics with the PY32F071 8-cycle hardware `DIV` unit.
/// Automatically accelerates every `/` and `%` across all crates while letting `--gc-sections`
/// discard `compiler_builtins`'s ~240 B software long-division routines.
#[cfg(all(target_arch = "arm", not(test)))]
#[unsafe(no_mangle)]
pub extern "aapcs" fn __aeabi_uidivmod(num: u32, den: u32) -> u64 {
    hw_divmod_raw(num, den, 0)
}

#[cfg(all(target_arch = "arm", not(test)))]
#[unsafe(no_mangle)]
pub extern "aapcs" fn __aeabi_uidiv(num: u32, den: u32) -> u32 {
    hw_divmod_raw(num, den, 0) as u32
}

#[cfg(all(target_arch = "arm", not(test)))]
#[unsafe(no_mangle)]
pub extern "aapcs" fn __aeabi_idivmod(num: i32, den: i32) -> u64 {
    hw_divmod_raw(num as u32, den as u32, 1)
}

#[cfg(all(target_arch = "arm", not(test)))]
#[unsafe(no_mangle)]
pub extern "aapcs" fn __aeabi_idiv(num: i32, den: i32) -> i32 {
    hw_divmod_raw(num as u32, den as u32, 1) as u32 as i32
}
