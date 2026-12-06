//! Hardware Timer PWM Driver for PY32F071 (`TIM14`, `TIM16`, `TIM3`).
//!
//! Offloads LCD backlight dimming (`PF8` on UV-K1, RGB channels on UV-K10 Pro)
//! to hardware timer compare registers, eliminating 1,000 Hz `SysTick` wakeups
//! (Overhaul Plan §3 C1).

use crate::div::udiv;
use pac::tim::{TIM3_BASE, TIM14_BASE, TIM16_BASE, TimerInstance};

/// Hardware PWM Channel-1 controller over a PY32F071 timer peripheral.
#[derive(Clone, Copy)]
pub struct TimerPwm {
    tim: TimerInstance,
    arr: u16,
}

impl TimerPwm {
    #[inline(always)]
    pub const fn tim14() -> Self {
        Self {
            tim: TimerInstance(TIM14_BASE),
            arr: 999,
        }
    }

    #[inline(always)]
    pub const fn tim16() -> Self {
        Self {
            tim: TimerInstance(TIM16_BASE),
            arr: 999,
        }
    }

    #[inline(always)]
    pub const fn tim3() -> Self {
        Self {
            tim: TimerInstance(TIM3_BASE),
            arr: 999,
        }
    }

    /// Initialize Channel 1 in edge-aligned PWM Mode 1 (`OC1M = 110`, preload enabled).
    ///
    /// Caller must enable the timer's RCC clock and configure the output GPIO pin's AF.
    pub fn init_ch1(&mut self, prescaler: u16, arr: u16) {
        self.arr = arr.max(1);
        unsafe {
            // Stop counter before reconfiguring
            self.tim.cr1().write_volatile(0);
            self.tim.psc().write_volatile(prescaler as u32);
            self.tim.arr().write_volatile(self.arr as u32);
            self.tim.ccr1().write_volatile(0);
            // CCMR1: OC1M = 0b110 (PWM Mode 1, bits 6:4), OC1PE = 1 (bit 3)
            self.tim.ccmr1().write_volatile((0b110 << 4) | (1 << 3));
            // CCER: CC1E = 1 (enable Channel 1 output)
            self.tim.ccer().write_volatile(1 << 0);
            // EGR: UG = 1 (latch PSC/ARR/CCR1 shadow registers)
            self.tim.egr().write_volatile(1 << 0);
            // CR1: ARPE = 1 (bit 7), CEN = 1 (bit 0)
            self.tim.cr1().write_volatile((1 << 7) | (1 << 0));
        }
    }

    /// Set hardware PWM duty cycle in permille (`0..=1000`) using the PY32F071 hardware divider.
    #[inline]
    pub fn set_duty_permille(&self, permille: u16) {
        let clamped = permille.min(1000) as u32;
        let ccr = if clamped == 0 {
            0
        } else if clamped >= 1000 {
            (self.arr as u32) + 1
        } else {
            udiv(((self.arr as u32) + 1) * clamped, 1000)
        };
        unsafe {
            self.tim.ccr1().write_volatile(ccr);
        }
    }

    /// Disable Channel 1 output and stop the timer counter.
    #[inline]
    pub fn disable(&self) {
        unsafe {
            self.tim.ccr1().write_volatile(0);
            self.tim.ccer().write_volatile(0);
            self.tim.cr1().write_volatile(0);
        }
    }
}
