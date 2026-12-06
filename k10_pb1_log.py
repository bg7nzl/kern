#!/usr/bin/env python3
"""PB1-only carrier log: no scans, no GPIO changes, no screen freezes.

Polls `S`/`P` twice a second for the given number of seconds. Use it while a
plain FM carrier is keyed: a connected discriminator tap drops its AC RMS
(FM quieting); a deaf RF path leaves RSSI flat.
"""
import sys
import time

import serial

port = sys.argv[1] if len(sys.argv) > 1 else "/dev/ttyACM1"
seconds = float(sys.argv[2]) if len(sys.argv) > 2 else 90.0

s = serial.Serial(port, 115200, timeout=0.15)
time.sleep(0.4)
start = time.time()
print("start", flush=True)
buf = bytearray()
last = 0.0

while time.time() - start < seconds:
    now = time.time()
    if now - last >= 0.5:
        last = now
        s.write(b"S\nP\n")
        s.flush()
    data = s.read(256)
    if not data:
        continue
    buf.extend(data)
    while b"\n" in buf:
        line, _, rest = buf.partition(b"\n")
        buf = bytearray(rest)
        text = line.decode("utf-8", "replace")
        if text:
            print("t=%5.1f %s" % (time.time() - start, text), flush=True)
s.close()
print("done", flush=True)
