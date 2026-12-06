#!/usr/bin/env python3
# K10 Pro stock CPS read-only dump (CONN_REQ + READ_REQ only). No writes.
# Must run against the normal stock firmware over the radio's USB-C CDC port.
import serial, struct, time, os, sys, hashlib

KEY16 = bytes.fromhex("166c14e62e910d402135d5401303e980")
CONN_REQ, CONN_RSP = 700, 701
READ_REQ, READ_RSP = 707, 708
AUTH_REQ, AUTH_RSP, REBOOT_REQ = 725, 726, 1501
CPS_SIZE = 0xD7000

def xor16(b): return bytes(x ^ KEY16[i % 16] for i, x in enumerate(b))
def crc16_x25(d):
    c = 0xFFFF
    for b in d:
        c ^= b
        for _ in range(8):
            c = (c >> 1) ^ 0x8408 if c & 1 else c >> 1
    return ~c & 0xFFFF
def frame(payload):
    body = payload + struct.pack("<H", crc16_x25(payload))
    return b"\xab\xcd" + struct.pack("<H", len(payload)) + xor16(body) + b"\xdc\xba"
def unframe(buf):
    i = buf.find(b"\xab\xcd")
    if i < 0 or len(buf) < i + 8: return None
    n = struct.unpack_from("<H", buf, i + 2)[0]
    end = i + 4 + n + 2
    if len(buf) < end + 2 or buf[end:end+2] != b"\xdc\xba": return None
    body = xor16(buf[i+4:end])
    payload, crc = body[:n], struct.unpack("<H", body[n:])[0]
    if crc != 0xFFFF and crc != crc16_x25(payload): return None
    return payload

def msg_conn_req(magic, utc):
    return struct.pack("<HHII4B3I", CONN_REQ, 4, magic, utc, 0,0,0,0, 0,0,0)
def msg_read_req(addr, length, magic):
    return struct.pack("<HHIHHI", READ_REQ, 12, addr, length, 0, magic)

class Link:
    def __init__(self, port):
        self.s = serial.Serial(port, 115200, timeout=0.05)
        self.s.reset_input_buffer()
        self.magic = int.from_bytes(os.urandom(4), "little") & 0x7FFFFFFF
    def xfer(self, payload, timeout=1.5):
        self.s.reset_input_buffer()
        self.s.write(frame(payload))
        buf = bytearray(); t0 = time.time()
        while time.time() - t0 < timeout:
            chunk = self.s.read(512)
            if chunk:
                buf += chunk
                p = unframe(buf)
                if p is not None:
                    return p
        raise RuntimeError("no response")
    def conn(self):
        p = self.xfer(msg_conn_req(self.magic, int(time.time())))
        t = struct.unpack_from("<H", p)[0]
        if t != CONN_RSP: raise RuntimeError("unexpected CONN response type %d" % t)
        ver = p[4:20].split(b"\0")[0].decode("utf-8", "replace")
        print("CONN_RSP version=%r password_set=%s start_lock=%s params=%s" % (ver, p[20], p[21], p[22]))
        if p[20] == 1: raise RuntimeError("CPS password is set; read needs auth")
        return p
    def read(self, addr, n):
        out = bytearray(); a = addr
        while a < addr + n:
            k = min(128, addr + n - a)
            for attempt in range(4):
                try:
                    p = self.xfer(msg_read_req(a, k, self.magic))
                    t, _, ra, rn = struct.unpack_from("<HHIH", p)
                    if t != READ_RSP or ra != a:
                        raise RuntimeError("bad READ_RSP type=%d addr=0x%X" % (t, ra))
                    out += p[12:12+k]
                    break
                except Exception:
                    if attempt == 3: raise
                    time.sleep(0.05)
            a += k
        return bytes(out)
    def close(self): self.s.close()

def main():
    port = sys.argv[1] if len(sys.argv) > 1 else "/dev/ttyACM1"
    outdir = sys.argv[2] if len(sys.argv) > 2 else "backup"
    os.makedirs(outdir, exist_ok=True)
    l = Link(port)
    l.conn()

    print("reading calibration @0x010000 512 B ...")
    calib = l.read(0x010000, 512)
    open(os.path.join(outdir, "k10_calib_0x010000.bin"), "wb").write(calib)
    print("  calib head:", calib[:64].hex())
    print("  calib all-FF:", all(b == 0xFF for b in calib))

    print("reading CPS area 0x000000..0x%05X (%d B) ..." % (CPS_SIZE, CPS_SIZE))
    data = bytearray()
    t0 = time.time()
    step = 0x4000
    while len(data) < CPS_SIZE:
        n = min(step, CPS_SIZE - len(data))
        data += l.read(len(data), n)
        print("  %6d / %d  (%.1f%%)" % (len(data), CPS_SIZE, 100.0 * len(data) / CPS_SIZE), flush=True)
    out = os.path.join(outdir, "k10_cps_stock_0xD7000.bin")
    open(out, "wb").write(data)
    print("saved", out, len(data), "bytes in %.1fs" % (time.time() - t0))

    # Probe beyond the codeplug area, just in case the CPS address space maps the whole SPI flash.
    for addr in (0x100000, 0x1FF000):
        try:
            p = l.read(addr, 128)
            print("probe 0x%05X: %s" % (addr, p[:32].hex()))
        except Exception as e:
            print("probe 0x%05X failed: %s" % (addr, e))

    l.close()
    print("SHA-256:")
    for name in ("k10_calib_0x010000.bin", "k10_cps_stock_0xD7000.bin"):
        p = os.path.join(outdir, name)
        print(" ", hashlib.sha256(open(p, "rb").read()).hexdigest(), name)

if __name__ == "__main__":
    main()
