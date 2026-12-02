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

/// Hysteresis-latched dynamic TX power derating governor (`4 B`).
///
/// Smoothly folds TX power (`High -> Mid -> Low`) before hard thermal (`85.0 °C`) or
/// brownout (`2.85 V`) cutoffs, with `3.0 °C` cooldown hysteresis so PA bias never
/// oscillates when hovering near a thermal threshold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TxPowerGovernor {
    /// Active power cap: `2` = unlimited (High), `1` = Mid max, `0` = Low max.
    pub max_allowed_power: u8,
    pub thermal_folded: bool,
    pub battery_folded: bool,
    _pad: u8,
}

impl TxPowerGovernor {
    pub const fn new() -> Self {
        Self {
            max_allowed_power: 2,
            thermal_folded: false,
            battery_folded: false,
            _pad: 0,
        }
    }

    /// Evaluate live environment and return `(effective_power_level, derated)`.
    pub fn evaluate(&mut self, env: &RadioEnv, requested_power: u8) -> (u8, bool) {
        let req = requested_power.min(2);
        let vdda_valid = env.vdda_mv >= 1800;

        // Thermal ceiling with 3.0 °C hysteresis bands:
        // Enter Low @ >= 78.0 °C (clears <= 75.0 °C)
        // Enter Mid @ >= 70.0 °C (clears <= 67.0 °C)
        let thermal_cap = if env.mcu_temp_deci_c >= 780
            || (self.max_allowed_power == 0 && self.thermal_folded && env.mcu_temp_deci_c > 750)
        {
            self.thermal_folded = true;
            0u8
        } else if env.mcu_temp_deci_c >= 700
            || (self.thermal_folded && env.mcu_temp_deci_c > 670)
        {
            self.thermal_folded = true;
            1u8
        } else {
            self.thermal_folded = false;
            2u8
        };

        // Supply / battery-sag cap (protects against mid-TX voltage collapse)
        let supply_cap = if vdda_valid && env.vdda_mv < 2950 {
            self.battery_folded = true;
            0u8
        } else if env.battery_low || (vdda_valid && env.vdda_mv < 3050) {
            self.battery_folded = true;
            1u8
        } else {
            self.battery_folded = false;
            2u8
        };

        self.max_allowed_power = thermal_cap.min(supply_cap);
        let eff = req.min(self.max_allowed_power);
        (eff, eff < req)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tx_power_governor_progressive_foldback_and_hysteresis() {
        let mut gov = TxPowerGovernor::new();
        let mut env = RadioEnv::NOMINAL;

        // Nominal -> full requested High power
        assert_eq!(gov.evaluate(&env, 2), (2, false));

        // 71.0 °C -> folds High to Mid
        env.mcu_temp_deci_c = 710;
        assert_eq!(gov.evaluate(&env, 2), (1, true));
        // 68.5 °C stays latched at Mid (3.0 °C hysteresis prevents flapping!)
        env.mcu_temp_deci_c = 685;
        assert_eq!(gov.evaluate(&env, 2), (1, true));
        // 79.0 °C -> folds further to Low
        env.mcu_temp_deci_c = 790;
        assert_eq!(gov.evaluate(&env, 2), (0, true));
        // 76.0 °C stays latched at Low
        env.mcu_temp_deci_c = 760;
        assert_eq!(gov.evaluate(&env, 2), (0, true));
        // 74.0 °C recovers from Low -> Mid (still > 67.0 °C)
        env.mcu_temp_deci_c = 740;
        assert_eq!(gov.evaluate(&env, 2), (1, true));
        // 66.0 °C recovers cleanly to full High
        env.mcu_temp_deci_c = 660;
        assert_eq!(gov.evaluate(&env, 2), (2, false));

        // Low battery folds High -> Mid; severe rail droop folds to Low
        env.battery_low = true;
        assert_eq!(gov.evaluate(&env, 2), (1, true));
        assert_eq!(gov.evaluate(&env, 1), (1, false));
        env.vdda_mv = 2900;
        assert_eq!(gov.evaluate(&env, 2), (0, true));
    }
}
