//! Multi-VFO Watch Scheduler & Dwell Timing (`Off`, `Dual`, `Triple`, `Priority`, `Adaptive`).

use super::channel::VfoSlot;

/// Multi-VFO watch mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchMode {
    Off,
    Equal { dwell_ms: u16 },
    Priority { priority: VfoSlot, check_ms: u16 },
    Adaptive,
    Triple { dwell_ms: u16 },
}

impl WatchMode {
    #[inline(always)]
    pub const fn code(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Equal { .. } => 1,
            Self::Priority { .. } => 2,
            Self::Adaptive => 3,
            Self::Triple { .. } => 4,
        }
    }

    pub const fn from_code(code: u8, priority: VfoSlot) -> Option<Self> {
        match code {
            0 => Some(Self::Off),
            1 => Some(Self::Equal { dwell_ms: 250 }),
            2 => Some(Self::Priority {
                priority,
                check_ms: 250,
            }),
            3 => Some(Self::Adaptive),
            4 => Some(Self::Triple { dwell_ms: 250 }),
            _ => None,
        }
    }
}

/// Cross-band transmit routing policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CrossBandMode {
    Off = 0,
    FixedTxOnA = 1,
    FixedTxOnB = 2,
    MasterFollowsRx = 3,
}

impl CrossBandMode {
    #[inline(always)]
    pub const fn from_u8(val: u8) -> Option<Self> {
        match val {
            0 => Some(Self::Off),
            1 => Some(Self::FixedTxOnA),
            2 => Some(Self::FixedTxOnB),
            3 => Some(Self::MasterFollowsRx),
            _ => None,
        }
    }
}

/// Transmit VFO selection policy during Dual/Triple Watch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum DwTxPolicy {
    ActiveVfo = 0,
    FollowCarrier = 1,
}

/// Compact multi-VFO dwell and post-carrier hold timer (`6 B`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Watch {
    pub dwell_ms: u16,
    pub hold_ms: u16,
    pub resume_delay_ms: u16,
}

impl Watch {
    pub const DEFAULT_RESUME_MS: u16 = 1500;

    pub const fn new() -> Self {
        Self {
            dwell_ms: 0,
            hold_ms: 0,
            resume_delay_ms: Self::DEFAULT_RESUME_MS,
        }
    }

    #[inline(always)]
    pub fn reset(&mut self) {
        self.dwell_ms = 0;
    }

    #[inline(always)]
    pub fn hold_rx(&mut self) {
        self.hold_ms = self.resume_delay_ms;
    }

    #[inline(always)]
    pub fn on_tx_done(&mut self) {
        self.hold_ms = self.resume_delay_ms;
        self.dwell_ms = 0;
    }

    #[inline(always)]
    pub const fn is_held(&self) -> bool {
        self.hold_ms > 0
    }

    /// Advance by 10 ms; returns `Some(next_slot)` when a watch hop is due.
    pub fn step_10ms(
        &mut self,
        mode: WatchMode,
        listening: VfoSlot,
        rssi_dbm: i16,
        activity: u16,
    ) -> Option<VfoSlot> {
        if self.hold_ms > 0 {
            self.hold_ms = self.hold_ms.saturating_sub(10);
            return None;
        }
        let (target_ms, next) = match mode {
            WatchMode::Off => return None,
            WatchMode::Equal { dwell_ms } => (dwell_ms, listening.other()),
            WatchMode::Triple { dwell_ms } => {
                let next = match listening {
                    VfoSlot::VfoA => VfoSlot::VfoB,
                    VfoSlot::VfoB => VfoSlot::VfoC,
                    _ => VfoSlot::VfoA,
                };
                (dwell_ms, next)
            }
            WatchMode::Priority { priority, check_ms } => {
                if listening != priority {
                    (check_ms, priority)
                } else {
                    (100, priority.other())
                }
            }
            WatchMode::Adaptive => {
                let ms = if rssi_dbm > -105 || activity > 5 {
                    500
                } else {
                    250
                };
                (ms, listening.other())
            }
        };
        if self.dwell_ms >= target_ms {
            self.dwell_ms = 0;
            Some(next)
        } else {
            self.dwell_ms = self.dwell_ms.saturating_add(10);
            None
        }
    }
}
