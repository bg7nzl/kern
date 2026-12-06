#!/usr/bin/env python3
"""K10 Pro stock-bootloader flasher (protocol recovered from IJV RadioManager).

Frames:
  AB CD | len:u16 | XOR16(message || CRC16-X25(message)) | DC BA
  message = type:u16 | len:u16 | data

Commands:
  704 (0x02C0) announce (radio -> host)
  728 (0x02D8) connect, data = 16-byte ASCII app version
  705 (0x02C1) page, data = sequence u32 | page u16 | total u16 | 256
                 | 256-byte page
  706 (0x02C2) page response, data[4:6] = page, data[6] = error

Usage:
  python3 k10_bl.py [--port /dev/ttyACM1] wait
  python3 k10_bl.py [--port /dev/ttyACM1] flash IMAGE.bin
"""
import argparse, os, struct, sys, time, binascii
import serial

KEY16 = bytes.fromhex("166c14e62e910d402135d5401303e980")

MSG_K10_ANNOUNCE = 704
MSG_K10_PAGE = 705
MSG_K10_PAGE_RESP = 706
MSG_K10_CONNECT = 728

PAGE_SIZE = 256
CONNECT_APP_VERSION = "8.01.10"

def xor16(b):
    return bytes(x ^ KEY16[i % 16] for i, x in enumerate(b))

def crc16_x25(d):
    c = 0xFFFF
    for b in d:
        c ^= b
        for _ in range(8):
            c = (c >> 1) ^ 0x8408 if c & 1 else c >> 1
    return (~c) & 0xFFFF

def packetize(message):
    body = message + struct.pack("<H", crc16_x25(message))
    return (b"\xab\xcd" + struct.pack("<H", len(message))
            + xor16(body) + b"\xdc\xba")

def parse_message(buf):
    """Return (message, consumed) or (None, 0). message = type|len|data."""
    i = buf.find(b"\xab\xcd")
    if i < 0:
        return None, 0
    if len(buf) < i + 8:
        return None, 0
    n = struct.unpack_from("<H", buf, i + 2)[0]
    end = i + 4 + n + 2
    if len(buf) < end + 2:
        return None, 0
    if buf[end:end + 2] != b"\xdc\xba":
        return None, i + 2
    body = xor16(buf[i + 4:end])
    msg = body[:n]
    crc = struct.unpack_from("<H", body, n)[0]
    if crc not in (0xFFFF, crc16_x25(msg)):
        return None, i + 2
    return msg, end + 2

def msg_data(msg):
    """Payload after the 4-byte type+len header."""
    return msg[4:]

def read_available(ser, buf, seconds):
    t0 = time.time()
    while time.time() - t0 < seconds:
        chunk = ser.read(512)
        if chunk:
            buf += chunk
    return buf

def next_message(ser, buf):
    while True:
        msg, used = parse_message(buf)
        if msg is not None:
            return msg, buf[used:]
        if used:
            buf = buf[used:]
            continue
        chunk = ser.read(512)
        if chunk:
            buf += chunk
        else:
            return None, buf

def wait_announce(ser, required=5):
    buf = bytearray()
    count = 0
    last = 0.0
    deadline = time.time() + 60.0
    while time.time() < deadline:
        buf = read_available(ser, buf, 0.05)
        msg, rest = next_message(ser, buf)
        while msg is not None:
            buf = rest
            if struct.unpack_from("<H", msg, 0)[0] == MSG_K10_ANNOUNCE:
                now = time.time()
                dt = (now - last) * 1000 if last else 0
                last = now
                if 5 <= dt <= 1000 or count == 0:
                    count += 1
                else:
                    count = 1
                data = msg_data(msg)
                uid = data[:16]
                ver = data[16:32].split(b"\0")[0].decode("ascii", "replace")
                print("announce %d/%d uid=%s ver=%s" % (
                    count, required, binascii.hexlify(uid).decode(), ver), flush=True)
                if count >= required:
                    return uid, ver
            msg, rest = next_message(ser, buf)
    return None

def send_message(ser, message):
    pkt = packetize(message)
    for i in range(0, len(pkt), 64):
        ser.write(pkt[i:i + 64])
        time.sleep(0.001)
    ser.flush()

def connect_message(app_version=CONNECT_APP_VERSION):
    m = bytearray(20)
    struct.pack_into("<HH", m, 0, MSG_K10_CONNECT, 24)
    v = app_version.encode("ascii")[:16]
    m[4:4 + len(v)] = v
    return bytes(m)

def page_message(image, sequence, page_index, total_pages):
    m = bytearray(272)
    struct.pack_into("<HH", m, 0, MSG_K10_PAGE, len(m))
    struct.pack_into("<I", m, 4, sequence)
    struct.pack_into("<H", m, 8, page_index)
    struct.pack_into("<H", m, 10, total_pages)
    struct.pack_into("<H", m, 12, PAGE_SIZE)
    off = page_index * PAGE_SIZE
    m[16:16 + min(PAGE_SIZE, len(image) - off)] = image[off:off + PAGE_SIZE]
    return bytes(m)

def wait_page_result(ser, page_index, timeout):
    buf = bytearray()
    deadline = time.time() + timeout
    while time.time() < deadline:
        buf = read_available(ser, buf, 0.05)
        msg, rest = next_message(ser, buf)
        while msg is not None:
            buf = rest
            if struct.unpack_from("<H", msg, 0)[0] == MSG_K10_PAGE_RESP:
                data = msg_data(msg)
                if len(data) >= 7:
                    pi = struct.unpack_from("<H", data, 4)[0]
                    if pi == page_index:
                        return data[6]
            msg, rest = next_message(ser, buf)
    return None

def flash(ser, image):
    total = (len(image) + PAGE_SIZE - 1) // PAGE_SIZE
    sequence = int.from_bytes(os.urandom(4), "little") & 0x7FFFFFFF
    print("image=%d B pages=%d seq=0x%08X" % (len(image), total, sequence))
    send_message(ser, connect_message())
    time.sleep(0.3)
    ser.reset_input_buffer()
    for i in range(total):
        msg = page_message(image, sequence, i, total)
        result = None
        for attempt in range(5):
            send_message(ser, msg)
            result = wait_page_result(ser, i, 30.0 if i == 0 and attempt == 0 else 5.0)
            if result is not None:
                break
        if result is None:
            print("page %d: timeout" % i)
            return False
        if result != 0:
            print("page %d: bootloader error 0x%02X" % (i, result))
            return False
        if (i + 1) % 16 == 0 or i + 1 == total:
            print("  %d/%d (%d%%)" % (i + 1, total, (i + 1) * 100 // total), flush=True)
    print("done. Power-cycle the radio WITHOUT PTT.")
    return True

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", default="/dev/ttyACM1")
    ap.add_argument("action", choices=["wait", "flash"])
    ap.add_argument("image", nargs="?")
    args = ap.parse_args()

    ser = serial.Serial(args.port, 38400, timeout=0.02)
    ser.reset_input_buffer()
    print("waiting for K10 bootloader on", args.port)
    info = wait_announce(ser)
    if not info:
        print("no K10 announce")
        return 1
    if args.action == "wait":
        print("OK: bootloader alive")
        return 0
    if not args.image:
        print("missing image")
        return 1
    image = open(args.image, "rb").read()
    ok = flash(ser, image)
    return 0 if ok else 1

if __name__ == "__main__":
    sys.exit(main())
