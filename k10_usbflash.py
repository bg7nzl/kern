#!/usr/bin/env python3
"""Upload a K10 Pro application image over the running app's USB CDC port.

Protocol (implemented by `src/firmware/src/bringup.rs`):
    UPLOAD <len> <crc32-hex>\n   -> READY\n | ERR ...\n
    <len raw bytes>              -> OK\n   | BADCRC\n | BADIMG\n | ERR ...\n
    COMMIT\n                     -> GO\n, then the app copies the staged
                                   image over itself and resets.

The staging copy is limited to 60 KiB, which covers bring-up builds. Larger
images still need the stock bootloader (PTT + cold boot).
"""
import argparse
import binascii
import os
import sys
import time

import serial


def read_until(ser, tokens, timeout):
    buf = bytearray()
    deadline = time.time() + timeout
    while time.time() < deadline:
        chunk = ser.read(256)
        if chunk:
            buf += chunk
            for token in tokens:
                if token in buf:
                    return token, bytes(buf)
        else:
            time.sleep(0.003)
    return None, bytes(buf)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("image")
    ap.add_argument("--port", default=os.environ.get("PORT", "/dev/ttyACM1"))
    ap.add_argument("--no-commit", action="store_true")
    ap.add_argument("--chunk", type=int, default=64)
    ap.add_argument("--pace", type=float, default=0.005)
    args = ap.parse_args()

    data = open(args.image, "rb").read()
    if len(data) > 0xF000:
        sys.exit("image is %d B; the USB staging path is limited to 61440 B" % len(data))
    crc = binascii.crc32(data) & 0xFFFFFFFF

    ser = serial.Serial(args.port, 115200, timeout=0.02)
    ser.reset_input_buffer()

    header = ("UPLOAD %d %08x\n" % (len(data), crc)).encode()
    ser.write(header)
    ser.flush()
    token, seen = read_until(ser, [b"READY", b"ERR"], 5.0)
    print("handshake:", token, seen, flush=True)
    if token != b"READY":
        sys.exit("device rejected the upload")

    sent = 0
    started = time.time()
    for offset in range(0, len(data), args.chunk):
        piece = data[offset:offset + args.chunk]
        ser.write(piece)
        sent += len(piece)
        if args.pace:
            time.sleep(args.pace)
        if (offset // args.chunk) % 64 == 0:
            print("  %d/%d B" % (sent, len(data)), flush=True)
    ser.flush()

    token, seen = read_until(ser, [b"OK", b"BADCRC", b"BADIMG", b"ERR"], 30.0)
    print("upload:", token, seen, flush=True)
    if token != b"OK":
        sys.exit("upload failed")
    print("staged %d B in %.1f s" % (len(data), time.time() - started), flush=True)

    if args.no_commit:
        ser.close()
        print("staged only; send COMMIT to apply")
        return

    ser.write(b"COMMIT\n")
    ser.flush()
    token, seen = read_until(ser, [b"GO", b"NOIMG"], 5.0)
    print("commit:", token, seen, flush=True)
    ser.close()
    if token != b"GO":
        sys.exit("commit rejected")
    print("device is copying and resetting; it should re-enumerate shortly")


if __name__ == "__main__":
    main()
