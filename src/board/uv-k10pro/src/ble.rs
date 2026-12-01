//! `PHY6235SC` BLE 5.4 transparent serial bridge handshake for Quansheng UV-K10 Pro.
//!
//! Verified against `K10Pro Bluetooth module & MCU interface.docx` and `K10PRO_ENG_v8.02.16`:
//! - Transport: `USART3` (`PB10` TX / `PB11` RX, `115200 8N1`, plaintext — no XOR).
//! - GATT profile on peer phone/PC: Service `0xFF12`, Write `0xFFF2`, Notify `0xFFF3`.
//! - Control frame: `AB CD | body_len:u16 | msg_type:u16 | msg_len:u16 | body | crc16_x25:u16 | DC BA`.
//!   - `800` (`0x0320`, BLE -> MCU): `O_BTMS_STARTUP_IND` (`version[16] + mac[6]`)
//!   - `801` (`0x0321`, MCU -> BLE): `O_MSBT_CONN_REQ` (`device_name[20]`)
//!   - `802` (`0x0322`, BLE -> MCU): `O_BTMS_CONN_RSP` (`status:u8`, `0 = ok`)
//!   - `803` (`0x0323`, BLE -> MCU): `O_BTMS_BLE_CONN_IND` (`conn_flag:u8`, `1 = connected`, `0 = disconnected`)
//! - Once `conn_flag == 1`, `PHY6235SC` forwards raw bytes transparently between `USART3` and
//!   GATT `0xFFF2`/`0xFFF3`, carrying COBS-framed `RigWire v2` natively without custom BLE firmware.

pub const MSG_STARTUP_IND: u16 = 0x0320; // 800
pub const MSG_CONN_REQ: u16 = 0x0321; // 801
pub const MSG_CONN_RSP: u16 = 0x0322; // 802
pub const MSG_BLE_CONN_IND: u16 = 0x0323; // 803

pub const GATT_SERVICE_UUID16: u16 = 0xFF12;
pub const GATT_WRITE_UUID16: u16 = 0xFFF2;
pub const GATT_NOTIFY_UUID16: u16 = 0xFFF3;

/// Maximum control frame size (`AB CD` + `len(2)` + `type(2)` + `mlen(2)` + `22 B` + `crc(2)` + `DC BA` = `34 B`).
const CTRL_BUF_CAP: usize = 40;

/// Link lifecycle state for the `PHY6235SC` BLE coprocessor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BleLinkState {
    /// Powered off or awaiting `800` (`O_BTMS_STARTUP_IND`).
    Booting,
    /// Received `800`; waiting for host to send `801` (`O_MSBT_CONN_REQ`) and receive `802`.
    Configuring,
    /// Advertising under the configured BLE name, ready for GATT connection.
    Advertising,
    /// GATT peer connected (`803`, `conn_flag = 1`); transparent `RigWire v2` passthrough active.
    Connected,
}

/// Event yielded when feeding a byte from `USART3` into [`Phy6235Link`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BleRxEvent {
    /// Byte consumed as part of a `PHY6235SC` control frame; no action yet.
    Consumed,
    /// `800` startup indication parsed; caller should transmit `encode_conn_req(...)`.
    StartupReady,
    /// `802` configuration response (`true` if `status == 0`).
    Configured(bool),
    /// `803` BLE connection state changed (`true` = connected, `false` = disconnected).
    ConnectionChanged(bool),
    /// Transparent passthrough payload byte for `SerialRouter` / `RigWire v2`.
    Passthrough(u8),
}

/// CRC-16/X25 (`poly = 0x8408`, `init = 0xFFFF`, `xorout = 0xFFFF`), matching `K10PRO_ENG_v8.02.16`.
pub fn crc16_x25(data: &[u8]) -> u16 {
    let mut crc = 0xFFFFu16;
    for &b in data {
        crc ^= b as u16;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0x8408;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

/// Encode `801` (`O_MSBT_CONN_REQ`) to set the BLE advertising name (up to 20 ASCII bytes).
///
/// Returns the exact 32-byte frame to write over `USART3` at `115200 8N1`.
pub fn encode_conn_req(name: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    out[0] = 0xAB;
    out[1] = 0xCD;
    // body_len = 24 (msg_type:2 + msg_len:2 + device_name:20)
    out[2] = 24;
    out[3] = 0;
    let t = MSG_CONN_REQ.to_le_bytes();
    out[4] = t[0];
    out[5] = t[1];
    out[6] = 20;
    out[7] = 0;
    let copy_len = name.len().min(20);
    out[8..8 + copy_len].copy_from_slice(&name[..copy_len]);
    let crc = crc16_x25(&out[4..28]).to_le_bytes();
    out[28] = crc[0];
    out[29] = crc[1];
    out[30] = 0xDC;
    out[31] = 0xBA;
    out
}

/// Zero-heap `PHY6235SC` control/passthrough demuxer for `USART3`.
pub struct Phy6235Link {
    state: BleLinkState,
    buf: [u8; CTRL_BUF_CAP],
    len: usize,
    expected: usize,
    pub version: [u8; 16],
    pub mac: [u8; 6],
}

impl Phy6235Link {
    pub const fn new() -> Self {
        Self {
            state: BleLinkState::Booting,
            buf: [0u8; CTRL_BUF_CAP],
            len: 0,
            expected: 0,
            version: [0u8; 16],
            mac: [0u8; 6],
        }
    }

    #[inline]
    pub const fn state(&self) -> BleLinkState {
        self.state
    }

    #[inline]
    pub const fn is_connected(&self) -> bool {
        matches!(self.state, BleLinkState::Connected)
    }

    pub fn reset(&mut self) {
        self.state = BleLinkState::Booting;
        self.len = 0;
        self.expected = 0;
    }

    /// Feed one byte received from `USART3`.
    pub fn push_byte(&mut self, b: u8) -> BleRxEvent {
        // Check for control frame start `AB CD` even while connected so `803` disconnect
        // (`conn_flag = 0`) is intercepted cleanly.
        if self.len == 0 {
            if b == 0xAB {
                self.buf[0] = b;
                self.len = 1;
                self.expected = 0;
                return BleRxEvent::Consumed;
            }
            return if self.is_connected() {
                BleRxEvent::Passthrough(b)
            } else {
                BleRxEvent::Consumed
            };
        }

        if self.len == 1 {
            if b == 0xCD {
                self.buf[1] = b;
                self.len = 2;
                return BleRxEvent::Consumed;
            }
            // False `0xAB` inside transparent stream: flush both bytes if connected.
            self.len = 0;
            return if self.is_connected() {
                BleRxEvent::Passthrough(b)
            } else {
                BleRxEvent::Consumed
            };
        }

        if self.len < CTRL_BUF_CAP {
            self.buf[self.len] = b;
            self.len += 1;
        } else {
            self.len = 0;
            self.expected = 0;
            return BleRxEvent::Consumed;
        }

        if self.len == 4 {
            let body_len = u16::from_le_bytes([self.buf[2], self.buf[3]]) as usize;
            let total = body_len + 8; // AB CD (2) + len (2) + body + crc (2) + DC BA (2)
            if body_len < 4 || total > CTRL_BUF_CAP {
                self.len = 0;
                self.expected = 0;
                return BleRxEvent::Consumed;
            }
            self.expected = total;
            return BleRxEvent::Consumed;
        }

        if self.expected > 0 && self.len == self.expected {
            let total = self.expected;
            self.len = 0;
            self.expected = 0;
            return self.parse_frame(total);
        }

        BleRxEvent::Consumed
    }

    fn parse_frame(&mut self, total: usize) -> BleRxEvent {
        if self.buf[total - 2] != 0xDC || self.buf[total - 1] != 0xBA {
            return BleRxEvent::Consumed;
        }
        let body_end = total - 4;
        let rx_crc = u16::from_le_bytes([self.buf[body_end], self.buf[body_end + 1]]);
        if rx_crc != 0xFFFF && rx_crc != crc16_x25(&self.buf[4..body_end]) {
            return BleRxEvent::Consumed;
        }
        let msg_type = u16::from_le_bytes([self.buf[4], self.buf[5]]);
        let payload = &self.buf[8..body_end];
        match msg_type {
            MSG_STARTUP_IND if payload.len() >= 22 => {
                self.version.copy_from_slice(&payload[..16]);
                self.mac.copy_from_slice(&payload[16..22]);
                self.state = BleLinkState::Configuring;
                BleRxEvent::StartupReady
            }
            MSG_CONN_RSP if !payload.is_empty() => {
                let ok = payload[0] == 0;
                if ok {
                    self.state = BleLinkState::Advertising;
                }
                BleRxEvent::Configured(ok)
            }
            MSG_BLE_CONN_IND if !payload.is_empty() => {
                let connected = payload[0] != 0;
                self.state = if connected {
                    BleLinkState::Connected
                } else {
                    BleLinkState::Advertising
                };
                BleRxEvent::ConnectionChanged(connected)
            }
            _ => BleRxEvent::Consumed,
        }
    }
}

impl Default for Phy6235Link {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_ctrl_frame(msg_type: u16, payload: &[u8]) -> [u8; CTRL_BUF_CAP] {
        let mut f = [0u8; CTRL_BUF_CAP];
        let body_len = (4 + payload.len()) as u16;
        f[0] = 0xAB;
        f[1] = 0xCD;
        f[2..4].copy_from_slice(&body_len.to_le_bytes());
        f[4..6].copy_from_slice(&msg_type.to_le_bytes());
        f[6..8].copy_from_slice(&(payload.len() as u16).to_le_bytes());
        f[8..8 + payload.len()].copy_from_slice(payload);
        let crc = crc16_x25(&f[4..8 + payload.len()]);
        f[8 + payload.len()..10 + payload.len()].copy_from_slice(&crc.to_le_bytes());
        f[10 + payload.len()] = 0xDC;
        f[11 + payload.len()] = 0xBA;
        f
    }

    #[test]
    fn crc16_x25_matches_standard_vector() {
        assert_eq!(crc16_x25(b"123456789"), 0x906E);
    }

    #[test]
    fn phy6235_full_bootstrap_and_transparent_passthrough() {
        let mut link = Phy6235Link::new();
        assert_eq!(link.state(), BleLinkState::Booting);

        // 1. BLE -> MCU: 800 Startup Ind (16B version + 6B MAC)
        let mut startup = [0u8; 22];
        startup[..7].copy_from_slice(b"PHY6235");
        startup[16..22].copy_from_slice(&[0x11, 0x22, 0x33, 0x44, 0x55, 0x66]);
        let f800 = build_ctrl_frame(MSG_STARTUP_IND, &startup);
        let mut last = BleRxEvent::Consumed;
        for &b in &f800[..34] {
            last = link.push_byte(b);
        }
        assert_eq!(last, BleRxEvent::StartupReady);
        assert_eq!(link.state(), BleLinkState::Configuring);
        assert_eq!(link.mac, [0x11, 0x22, 0x33, 0x44, 0x55, 0x66]);

        // 2. MCU -> BLE: 801 Conn Req ("KERN-K10P")
        let req = encode_conn_req(b"KERN-K10P");
        assert_eq!(&req[0..2], &[0xAB, 0xCD]);
        assert_eq!(&req[30..32], &[0xDC, 0xBA]);
        assert_eq!(u16::from_le_bytes([req[4], req[5]]), MSG_CONN_REQ);
        assert_eq!(&req[8..17], b"KERN-K10P");

        // 3. BLE -> MCU: 802 Conn Rsp (status = 0)
        let f802 = build_ctrl_frame(MSG_CONN_RSP, &[0]);
        for &b in &f802[..13] {
            last = link.push_byte(b);
        }
        assert_eq!(last, BleRxEvent::Configured(true));
        assert_eq!(link.state(), BleLinkState::Advertising);

        // 4. BLE -> MCU: 803 Connected (conn_flag = 1)
        let f803_on = build_ctrl_frame(MSG_BLE_CONN_IND, &[1]);
        for &b in &f803_on[..13] {
            last = link.push_byte(b);
        }
        assert_eq!(last, BleRxEvent::ConnectionChanged(true));
        assert!(link.is_connected());

        // 5. Transparent RigWire COBS byte passes straight through
        assert_eq!(link.push_byte(0x00), BleRxEvent::Passthrough(0x00));
        assert_eq!(link.push_byte(0x42), BleRxEvent::Passthrough(0x42));

        // 6. BLE -> MCU: 803 Disconnected (conn_flag = 0)
        let f803_off = build_ctrl_frame(MSG_BLE_CONN_IND, &[0]);
        for &b in &f803_off[..13] {
            last = link.push_byte(b);
        }
        assert_eq!(last, BleRxEvent::ConnectionChanged(false));
        assert_eq!(link.state(), BleLinkState::Advertising);
    }
}
