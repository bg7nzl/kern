//! Single Unified TX Safety Gate (`TxGate`) and Non-Blocking TX Sequencer.
//!
//! Every RF emission path (physical PTT, VOX, 1750 Hz burst, hardware FSK,
//! DAC baseband, timed CW/DTMF/WSPR, and RigWire) passes through `TxGate::check`
//! and `TxSeq`. Zero global `power_service()` lookups; all telemetry is passed via
//! `RadioEnv` so every thermal/voltage/BCLO/TOT invariant is host-testable.

use super::claims::{Actor, ClaimTable, RfRes};
use super::modulation::ModulationMode;
use super::record::ChannelRecord;
use super::tone::CssTailMode;

/// Snapshot of system environment fed into `Radio::tick` and `TxGate::check`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RadioEnv {
    pub mcu_temp_deci_c: i16,
    pub vdda_mv: u16,
    pub battery_low: bool,
    pub battery_critical: bool,
    pub is_charging: bool,
    pub calib_valid: bool,
    pub dry_tx: bool,
    pub pvd_quenched: bool,
}

impl RadioEnv {
    pub const NOMINAL: Self = Self {
        mcu_temp_deci_c: 250,
        vdda_mv: 3300,
        battery_low: false,
        battery_critical: false,
        is_charging: false,
        calib_valid: true,
        dry_tx: false,
        pvd_quenched: false,
    };
}

/// Busy Channel Lockout (BCLO) policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BcloPolicy {
    Disabled = 0,
    CarrierOnly = 1,
    ToneMismatchOnly = 2,
}

impl BcloPolicy {
    #[inline(always)]
    pub const fn from_u8(val: u8) -> Option<Self> {
        match val {
            0 => Some(Self::Disabled),
            1 => Some(Self::CarrierOnly),
            2 => Some(Self::ToneMismatchOnly),
            _ => None,
        }
    }
}

/// Physical PTT key behavior policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PttMode {
    Momentary = 0,
    Toggle = 1,
    DoublePressLatch = 2,
}

impl PttMode {
    #[inline(always)]
    pub const fn from_u8(val: u8) -> Self {
        match val {
            1 => Self::Toggle,
            2 => Self::DoublePressLatch,
            _ => Self::Momentary,
        }
    }
}

/// Reason a transmission request was refused (shared between UI and TX gatekeeper).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TxRefusal {
    /// Allowed (used as `0` in compact ABI status fields).
    Granted = 0,
    BusyChannel = 1,
    ResourceLocked = 2,
    TxInhibited = 3,
    TotPenalty = 4,
    BatteryCritical = 5,
    ThermalCutoff = 6,
    ModeRxOnly = 7,
    CalibInvalid = 8,
    PttHeldAtBoot = 9,
    DryTx = 10,
}

impl TxRefusal {
    #[inline(always)]
    pub const fn is_granted(self) -> bool {
        matches!(self, Self::Granted)
    }
}

/// Outcome of processing a physical or logical PTT transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PttOutcome {
    None,
    Started(TxRefusal),
    Stopped,
}

/// Active modulation payload during transmission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TxPayload {
    Voice = 0,
    Tone1750 = 1,
    Fsk = 2,
    Baseband = 3,
}

/// Non-blocking TX sequencer state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TxPhase {
    Idle,
    LeadIn { rem_ms: u16, payload: TxPayload },
    Active { payload: TxPayload },
    Tail { rem_ms: u16, ste: CssTailMode },
}

impl TxPhase {
    #[inline(always)]
    pub const fn is_active(self) -> bool {
        !matches!(self, Self::Idle)
    }

    #[inline(always)]
    pub const fn is_keyed(self) -> bool {
        matches!(self, Self::LeadIn { .. } | Self::Active { .. })
    }
}

/// Pure single-source TX safety gatekeeper.
pub struct TxGate;

impl TxGate {
    #[allow(clippy::too_many_arguments)]
    pub fn check(
        ch: &ChannelRecord,
        env: &RadioEnv,
        claims: &ClaimTable,
        actor: Actor,
        req_tier: u8,
        bclo: BcloPolicy,
        carrier_on_slot: bool,
        tone_matched_on_slot: bool,
        tot_locked_out: bool,
        ptt_released_since_boot: bool,
        already_keyed: bool,
    ) -> TxRefusal {
        if already_keyed {
            return TxRefusal::ResourceLocked;
        }
        if env.dry_tx {
            return TxRefusal::DryTx;
        }
        if !ptt_released_since_boot && actor == Actor::INPUT {
            return TxRefusal::PttHeldAtBoot;
        }
        if !env.calib_valid {
            return TxRefusal::CalibInvalid;
        }
        if env.battery_critical && !env.is_charging {
            return TxRefusal::BatteryCritical;
        }
        let vdda_ok = env.vdda_mv < 1800 || env.vdda_mv >= 2850;
        if env.mcu_temp_deci_c >= 850 || !vdda_ok {
            return TxRefusal::ThermalCutoff;
        }
        if tot_locked_out {
            return TxRefusal::TotPenalty;
        }
        if ch.tx_inhibit() || ch.rx_frequency_hz == 0 || ch.effective_tx_freq().raw() == 0 {
            return TxRefusal::TxInhibited;
        }
        if matches!(
            ch.modulation_mode(),
            ModulationMode::Am | ModulationMode::AmB | ModulationMode::Wfm
        ) {
            return TxRefusal::ModeRxOnly;
        }
        if ch.busy_lock() && carrier_on_slot {
            let eff_bclo = if ch.tone_bclo() {
                BcloPolicy::ToneMismatchOnly
            } else {
                bclo
            };
            match eff_bclo {
                BcloPolicy::Disabled => {}
                BcloPolicy::CarrierOnly => return TxRefusal::BusyChannel,
                BcloPolicy::ToneMismatchOnly => {
                    if !tone_matched_on_slot {
                        return TxRefusal::BusyChannel;
                    }
                }
            }
        }
        if claims.is_blocked(actor, req_tier, RfRes::TX, false) {
            return TxRefusal::ResourceLocked;
        }
        TxRefusal::Granted
    }
}

/// Thermal / supply foldback decision evaluated periodically during TX.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThermalAction {
    None,
    FoldToMed,
    FoldToLow,
    AbortTx,
}

#[inline]
pub fn eval_thermal(env: &RadioEnv, current_power: u8, already_folded: bool) -> ThermalAction {
    let vdda_valid = env.vdda_mv >= 1800;
    if env.mcu_temp_deci_c >= 850 || (vdda_valid && env.vdda_mv < 2850) {
        ThermalAction::AbortTx
    } else if env.mcu_temp_deci_c >= 780 || (vdda_valid && env.vdda_mv < 2950) {
        if !already_folded || current_power != 0 {
            ThermalAction::FoldToLow
        } else {
            ThermalAction::None
        }
    } else if !already_folded
        && (env.mcu_temp_deci_c >= 650 || env.battery_low || (vdda_valid && env.vdda_mv < 3050))
        && current_power >= 2
    {
        ThermalAction::FoldToMed
    } else {
        ThermalAction::None
    }
}
