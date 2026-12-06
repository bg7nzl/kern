//! Microkernel Priority Classes.

/// Scheduling Priority Band.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    /// Background telemetry, housekeeping, diagnostics
    Idle = 0,
    /// User interface and rendering tasks
    Ui = 1,
    /// Radio state machine, squelch, tone detection
    Radio = 2,
    /// Packet capture, high-speed audio, DSP buffers
    Capture = 3,
    /// Emergency power cutoff, thermal/battery safety
    Safety = 4,
}

impl Priority {
    /// Convert a raw byte priority value back into a `Priority` variant.
    #[inline(always)]
    pub const fn from_u8(val: u8) -> Option<Self> {
        if val <= 4 {
            Some(unsafe { core::mem::transmute::<u8, Self>(val) })
        } else {
            None
        }
    }
}

/// Zero-allocation cooperative event-loop WCET & WFI residency telemetry
/// (Blueprint Rev 2 §F/§G.3 & Overhaul Plan §3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(C, align(4))]
pub struct LoopTelemetry {
    /// Worst-case observed execution slice (µs) per `Priority` class (`Idle..=Safety`).
    pub max_slice_us: [u16; 5],
    /// Worst-case observed IRQ-masked critical section (µs).
    pub irq_off_max_us: u16,
    /// Number of cooperative slices that exceeded their configured WCET budget.
    pub deadline_misses: u16,
    /// Cumulative time spent in active thread execution (µs).
    pub active_us: u32,
    /// Cumulative time spent sleeping in `WFI` (µs).
    pub wfi_sleep_us: u32,
}

impl LoopTelemetry {
    pub const fn new() -> Self {
        Self {
            max_slice_us: [0; 5],
            irq_off_max_us: 0,
            deadline_misses: 0,
            active_us: 0,
            wfi_sleep_us: 0,
        }
    }

    /// Record a completed cooperative slice for `prio` against `budget_us` (`0` = unbounded).
    #[inline]
    pub fn record_slice(&mut self, prio: Priority, elapsed_us: u16, budget_us: u16) {
        let idx = prio as usize;
        if elapsed_us > self.max_slice_us[idx] {
            self.max_slice_us[idx] = elapsed_us;
        }
        if budget_us > 0 && elapsed_us > budget_us {
            self.deadline_misses = self.deadline_misses.saturating_add(1);
        }
        self.active_us = self.active_us.saturating_add(elapsed_us as u32);
    }

    /// Record an IRQ-disabled critical section duration (µs).
    #[inline(always)]
    pub fn record_irq_off(&mut self, elapsed_us: u16) {
        if elapsed_us > self.irq_off_max_us {
            self.irq_off_max_us = elapsed_us;
        }
    }

    /// Record time spent asleep in `WFI` (µs).
    #[inline(always)]
    pub fn record_wfi(&mut self, sleep_us: u32) {
        self.wfi_sleep_us = self.wfi_sleep_us.saturating_add(sleep_us);
    }

    /// Compute `WFI` sleep residency in permille (`0..=1000`, where `950` = `95.0%`).
    pub fn wfi_residency_permille(&self) -> u16 {
        let total = self.active_us.saturating_add(self.wfi_sleep_us);
        if total == 0 {
            return 0;
        }
        (((self.wfi_sleep_us as u64) * 1000) / (total as u64)).min(1000) as u16
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

/// Wrap-safe tickless deadline tracker for cooperative periodic timers (Overhaul Plan §3 C1).
#[derive(Debug, Clone, Copy)]
pub struct TicklessDeadlines<const N: usize = 6> {
    due_ms: [u32; N],
    armed_mask: u32,
}

impl<const N: usize> Default for TicklessDeadlines<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> TicklessDeadlines<N> {
    pub const fn new() -> Self {
        Self {
            due_ms: [0; N],
            armed_mask: 0,
        }
    }

    /// Arm timer `slot` to fire at `now_ms.wrapping_add(delay_ms)`.
    #[inline]
    pub fn arm(&mut self, slot: usize, now_ms: u32, delay_ms: u32) {
        if slot < N && slot < 32 {
            self.due_ms[slot] = now_ms.wrapping_add(delay_ms);
            self.armed_mask |= 1u32 << slot;
        }
    }

    /// Disarm timer `slot` (e.g. keypad scanner suspended while EXTI wake is armed).
    #[inline]
    pub fn disarm(&mut self, slot: usize) {
        if slot < N && slot < 32 {
            self.armed_mask &= !(1u32 << slot);
        }
    }

    /// Returns `true` if `slot` is armed and due at `now_ms` (wrap-safe).
    #[inline]
    pub const fn is_due(&self, slot: usize, now_ms: u32) -> bool {
        if slot >= N || slot >= 32 || (self.armed_mask & (1u32 << slot)) == 0 {
            return false;
        }
        (now_ms.wrapping_sub(self.due_ms[slot]) as i32) >= 0
    }

    /// Compute milliseconds until the earliest armed deadline (`0` if any timer is already due,
    /// `max_sleep_ms` if no timers are armed).
    pub const fn next_wakeup_ms(&self, now_ms: u32, max_sleep_ms: u32) -> u32 {
        let mut best = max_sleep_ms;
        let mut i = 0usize;
        while i < N && i < 32 {
            if (self.armed_mask & (1u32 << i)) != 0 {
                let rem = self.due_ms[i].wrapping_sub(now_ms) as i32;
                if rem <= 0 {
                    return 0;
                }
                if (rem as u32) < best {
                    best = rem as u32;
                }
            }
            i += 1;
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loop_telemetry_tracks_wcet_misses_and_wfi_residency() {
        let mut t = LoopTelemetry::new();
        t.record_slice(Priority::Radio, 120, 500);
        t.record_slice(Priority::Radio, 640, 500); // miss
        t.record_slice(Priority::Ui, 240, 500);
        t.record_irq_off(14);
        t.record_wfi(19_000);

        assert_eq!(t.max_slice_us[Priority::Radio as usize], 640);
        assert_eq!(t.max_slice_us[Priority::Ui as usize], 240);
        assert_eq!(t.irq_off_max_us, 14);
        assert_eq!(t.deadline_misses, 1);
        // 19000 / (1000 + 19000) = 950 permille (95.0% WFI)
        assert_eq!(t.wfi_residency_permille(), 950);
    }

    #[test]
    fn tickless_deadlines_compute_exact_wakeup_across_u32_wrap() {
        let mut d = TicklessDeadlines::<4>::new();
        let now = u32::MAX - 10;
        d.arm(0, now, 50); // wraps past 0 -> due at 39
        d.arm(1, now, 5); // due at u32::MAX - 5
        assert_eq!(d.next_wakeup_ms(now, 1000), 5);
        assert!(!d.is_due(1, now));
        assert!(d.is_due(1, now.wrapping_add(5)));
        d.disarm(1);
        assert_eq!(d.next_wakeup_ms(now.wrapping_add(5), 1000), 45);
        assert!(d.is_due(0, now.wrapping_add(50)));
    }
}
