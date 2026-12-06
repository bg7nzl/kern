//! Unified Passcode & USB / BLE / Headless RigWire Authorization Broker (`kernel::sec`).
//!
//! Enforces target-hash-bound, time-boxed elevation tokens (`ElevationToken`, 32 B) and
//! a single shared exponential-backoff lockout counter across both keypad UI and RigWire.

use abi::{AuthScope, ElevationToken};

/// Transport origin of an authorization request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum AuthTransport {
    KeypadUi = 0,
    UsbCdc = 1,
    Uart = 2,
    BleWireless = 3,
}

/// Default elevation token lifetime in seconds (`60 s`).
pub const DEFAULT_ELEVATION_TTL_SEC: u16 = 60;

/// Maximum consecutive failed passcode/challenge attempts before lockout engages.
pub const LOCKOUT_THRESHOLD: u8 = 3;

/// Kernel-resident authorization broker (zero-heap, deterministic, host-testable).
#[derive(Debug, Clone, Copy)]
pub struct AuthBroker {
    active_token: Option<ElevationToken>,
    token_issued_sec: u32,
    failed_attempts: u8,
    lockout_until_sec: u32,
    headless_rigwire_allowed: bool,
}

impl Default for AuthBroker {
    fn default() -> Self {
        Self::new()
    }
}

impl AuthBroker {
    pub const fn new() -> Self {
        Self {
            active_token: None,
            token_issued_sec: 0,
            failed_attempts: 0,
            lockout_until_sec: 0,
            headless_rigwire_allowed: false,
        }
    }

    #[inline(always)]
    pub fn set_headless_rigwire_allowed(&mut self, allowed: bool) {
        self.headless_rigwire_allowed = allowed;
    }

    #[inline(always)]
    pub const fn is_headless_rigwire_allowed(&self) -> bool {
        self.headless_rigwire_allowed
    }

    #[inline(always)]
    pub const fn failed_attempts(&self) -> u8 {
        self.failed_attempts
    }

    /// Remaining lockout seconds at `now_sec` (`0` when not locked out).
    #[inline]
    pub const fn lockout_remaining_sec(&self, now_sec: u32) -> u32 {
        if now_sec < self.lockout_until_sec {
            self.lockout_until_sec - now_sec
        } else {
            0
        }
    }

    /// Record a failed keypad or RigWire authentication attempt with exponential backoff
    /// (`15 s`, `30 s`, `60 s`, `120 s`, capped at `300 s`).
    pub fn record_failure(&mut self, now_sec: u32) -> u32 {
        self.failed_attempts = self.failed_attempts.saturating_add(1);
        if self.failed_attempts >= LOCKOUT_THRESHOLD {
            let shift = (self.failed_attempts - LOCKOUT_THRESHOLD).min(4) as u32;
            let penalty = (15u32 << shift).min(300);
            self.lockout_until_sec = now_sec.saturating_add(penalty);
            penalty
        } else {
            0
        }
    }

    /// Clear failure counter after a valid keypad or cryptographic challenge-response proof.
    pub fn record_success(&mut self) {
        self.failed_attempts = 0;
        self.lockout_until_sec = 0;
    }

    /// Mint a scoped, target-hash-bound elevation token (`ttl_sec` clamped to `<= 60 s`).
    pub fn grant(
        &mut self,
        scope: AuthScope,
        transport: AuthTransport,
        session_epoch: u32,
        target_hash: [u8; 16],
        ttl_sec: u16,
        now_sec: u32,
    ) -> Result<ElevationToken, ()> {
        if self.lockout_remaining_sec(now_sec) > 0 {
            return Err(());
        }
        if transport != AuthTransport::KeypadUi && !self.headless_rigwire_allowed {
            // Wire callers without headless mode must elevate via interactive keypad modal
            return Err(());
        }
        let clamped_ttl = ttl_sec.clamp(1, DEFAULT_ELEVATION_TTL_SEC);
        let token = ElevationToken {
            scope: scope as u8,
            transport: transport as u8,
            ttl_sec: clamped_ttl,
            session_epoch,
            target_hash,
            token_mac: (session_epoch as u64)
                ^ ((scope as u64) << 32)
                ^ u64::from_le_bytes([
                    target_hash[0],
                    target_hash[1],
                    target_hash[2],
                    target_hash[3],
                    target_hash[4],
                    target_hash[5],
                    target_hash[6],
                    target_hash[7],
                ]),
        };
        self.active_token = Some(token);
        self.token_issued_sec = now_sec;
        Ok(token)
    }

    /// Verify that an active, unexpired token authorizes `(scope, target_hash, session_epoch)`.
    pub fn is_authorized(
        &mut self,
        scope: AuthScope,
        target_hash: &[u8; 16],
        session_epoch: u32,
        now_sec: u32,
    ) -> bool {
        let Some(tok) = self.active_token else {
            return false;
        };
        let elapsed = now_sec.saturating_sub(self.token_issued_sec);
        if elapsed >= tok.ttl_sec as u32 {
            self.active_token = None;
            return false;
        }
        tok.scope == scope as u8
            && tok.session_epoch == session_epoch
            && &tok.target_hash == target_hash
    }

    /// Immediately revoke any active elevation token (called on USB drop, keypad lock, or completion).
    #[inline]
    pub fn revoke(&mut self) {
        self.active_token = None;
    }

    #[inline]
    pub const fn has_active_token(&self) -> bool {
        self.active_token.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_bound_elevation_expires_and_rejects_swapped_image() {
        let mut broker = AuthBroker::new();
        let img_a = [0xAA; 16];
        let img_b = [0xBB; 16];

        // Headless USB denied until explicitly enabled
        assert!(
            broker
                .grant(
                    AuthScope::FlashUnsigned,
                    AuthTransport::UsbCdc,
                    7,
                    img_a,
                    60,
                    100
                )
                .is_err()
        );

        broker.set_headless_rigwire_allowed(true);
        assert!(
            broker
                .grant(
                    AuthScope::FlashUnsigned,
                    AuthTransport::UsbCdc,
                    7,
                    img_a,
                    30,
                    100
                )
                .is_ok()
        );

        assert!(broker.is_authorized(AuthScope::FlashUnsigned, &img_a, 7, 110));
        // Swapped hash or wrong scope or wrong session must fail
        assert!(!broker.is_authorized(AuthScope::FlashUnsigned, &img_b, 7, 110));
        assert!(!broker.is_authorized(AuthScope::StorageAdmin, &img_a, 7, 110));
        assert!(!broker.is_authorized(AuthScope::FlashUnsigned, &img_a, 8, 110));
        // Expired after TTL
        assert!(!broker.is_authorized(AuthScope::FlashUnsigned, &img_a, 7, 130));
        assert!(!broker.has_active_token());
    }

    #[test]
    fn shared_exponential_lockout_blocks_grants() {
        let mut broker = AuthBroker::new();
        assert_eq!(broker.record_failure(10), 0);
        assert_eq!(broker.record_failure(11), 0);
        assert_eq!(broker.record_failure(12), 15);
        assert_eq!(broker.lockout_remaining_sec(20), 7);
        assert!(
            broker
                .grant(
                    AuthScope::StorageAdmin,
                    AuthTransport::KeypadUi,
                    1,
                    [0; 16],
                    30,
                    20
                )
                .is_err()
        );
        broker.record_success();
        assert_eq!(broker.lockout_remaining_sec(20), 0);
    }
}
