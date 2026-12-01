//! Asynchronous Radio Subsystem Events and Bus Serialization.

use super::channel::VfoSlot;
use super::claims::{Actor, RfRes};
use crate::ipc::{BusEvent, Topic, radio_events};

/// Asynchronous events emitted by `Radio::tick_10ms`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadioEvent {
    None,
    CarrierOpened(VfoSlot),
    CarrierClosed(VfoSlot),
    DualWatchSwitched(VfoSlot),
    FskSyncDetected(VfoSlot),
    FskFrameFinished(VfoSlot),
    FskLockReleased(VfoSlot),
    ClaimChanged {
        actor: Actor,
        res: RfRes,
        slot: VfoSlot,
    },
    PacketReceived,
    TxEnded,
    TotWarning {
        remaining_sec: u8,
    },
    TotExpired,
}

impl RadioEvent {
    /// Convert radio event into a microkernel `BusEvent` for asynchronous IPC delivery.
    pub fn to_bus_event(&self, sender: u8) -> Option<BusEvent> {
        match *self {
            Self::None => None,
            Self::CarrierOpened(slot) => Some(BusEvent::new(
                Topic::RADIO,
                sender,
                radio_events::CARRIER_OPENED,
                slot.index() as u32,
            )),
            Self::CarrierClosed(slot) => Some(BusEvent::new(
                Topic::RADIO,
                sender,
                radio_events::CARRIER_CLOSED,
                slot.index() as u32,
            )),
            Self::DualWatchSwitched(slot) => Some(BusEvent::new(
                Topic::RADIO,
                sender,
                radio_events::DUAL_WATCH_SWITCHED,
                slot.index() as u32,
            )),
            Self::FskSyncDetected(slot) => Some(BusEvent::new(
                Topic::RADIO,
                sender,
                radio_events::FSK_SYNC_DETECTED,
                slot.index() as u32,
            )),
            Self::FskFrameFinished(slot) => Some(BusEvent::new(
                Topic::RADIO,
                sender,
                radio_events::FSK_FRAME_FINISHED,
                slot.index() as u32,
            )),
            Self::FskLockReleased(slot) => Some(BusEvent::new(
                Topic::RADIO,
                sender,
                radio_events::FSK_LOCK_RELEASED,
                slot.index() as u32,
            )),
            Self::ClaimChanged {
                actor,
                res: _,
                slot,
            } => Some(BusEvent::new(
                Topic::RADIO,
                sender,
                radio_events::LOCK_ACQUIRED,
                (actor.tag_u32() & 0x00FF_FFFF) | ((slot.index() as u32) << 24),
            )),
            Self::PacketReceived => Some(BusEvent::new(
                Topic::RADIO,
                sender,
                radio_events::PACKET_RECEIVED,
                0,
            )),
            Self::TxEnded => Some(BusEvent::new(
                Topic::RADIO,
                sender,
                radio_events::TX_ENDED,
                0,
            )),
            Self::TotWarning { remaining_sec } => Some(BusEvent::new(
                Topic::RADIO,
                sender,
                radio_events::TOT_WARNING,
                remaining_sec as u32,
            )),
            Self::TotExpired => Some(BusEvent::new(
                Topic::RADIO,
                sender,
                radio_events::TOT_EXPIRED,
                0,
            )),
        }
    }

    /// Reconstruct `RadioEvent` from a microkernel `BusEvent`.
    pub fn from_bus_event(bus_ev: &BusEvent) -> Option<Self> {
        if !bus_ev.is_radio() {
            return None;
        }
        let slot = match bus_ev.data & 0x03 {
            0 => VfoSlot::VfoA,
            1 => VfoSlot::VfoB,
            2 => VfoSlot::VfoC,
            _ => VfoSlot::VfoD,
        };
        match bus_ev.event_id {
            radio_events::CARRIER_OPENED => Some(Self::CarrierOpened(slot)),
            radio_events::CARRIER_CLOSED => Some(Self::CarrierClosed(slot)),
            radio_events::DUAL_WATCH_SWITCHED => Some(Self::DualWatchSwitched(slot)),
            radio_events::FSK_SYNC_DETECTED => Some(Self::FskSyncDetected(slot)),
            radio_events::FSK_FRAME_FINISHED => Some(Self::FskFrameFinished(slot)),
            radio_events::FSK_LOCK_RELEASED => Some(Self::FskLockReleased(slot)),
            radio_events::PACKET_RECEIVED => Some(Self::PacketReceived),
            radio_events::TX_ENDED => Some(Self::TxEnded),
            radio_events::TOT_WARNING => Some(Self::TotWarning {
                remaining_sec: bus_ev.data as u8,
            }),
            radio_events::TOT_EXPIRED => Some(Self::TotExpired),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radio_event_bus_roundtrip() {
        for ev in [
            RadioEvent::CarrierOpened(VfoSlot::VfoB),
            RadioEvent::CarrierClosed(VfoSlot::VfoA),
            RadioEvent::DualWatchSwitched(VfoSlot::VfoC),
            RadioEvent::TotWarning { remaining_sec: 10 },
            RadioEvent::TotExpired,
        ] {
            let bus = ev.to_bus_event(2).unwrap();
            assert_eq!(RadioEvent::from_bus_event(&bus), Some(ev));
        }
        assert_eq!(RadioEvent::None.to_bus_event(2), None);
    }
}
