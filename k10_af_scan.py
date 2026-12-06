#!/usr/bin/env python3
"""Cycle the K10 BK4829 AF routing while logging audio stats.

FM/RF is fixed at 144.460. Every 5 s this advances the AF type
(0 Fm, 1 Baseband1, 2 Baseband2, 3 Byp, 4 Am) with `M`, and polls `S`/`P`
twice a second. `L` is sent first to enable the speaker PA. Timestamps make it
easy to line the log up with a transmission.
"""
import sys
import time

import serial

port = sys.argv[1] if len(sys.argv) > 1 else "/dev/ttyACM1"
seconds = float(sys.argv[2]) if len(sys.argv) > 2 else 120.0

s = serial.Serial(port, 115200, timeout=0.15)
time.sleep(0.4)
start = time.time()
print("start %.1f" % start, flush=True)
s.write(b"L\n")
s.flush()

af = 0
next_af = start + 5.0
buf = bytearray()
last_poll = 0.0

while time.time() - start < seconds:
    now = time.time()
    if now >= next_af:
        af = (af + 1) % 5
        s.write(b"M\n")
        s.flush()
        print("t=%.1f M -> af=%d" % (now - start, af), flush=True)
        next_af = now + 5.0
    if now - last_poll >= 0.5:
        last_poll = now
        s.write(b"S\nP\n")
        s.flush()
    data = s.read(256)
    if data:
        buf += data
        while b"\n" in buf:
            line, _, rest = buf.partition(b"\n")
            buf = bytearray(rest)
            text = line.decode("utf-8", "replace")
            if text.startswith(("SPEC", "FT8", "AUD", "AF", "SPK")):
                print("t=%.1f %s" % (time.time() - start, text), flush=True)
s.close()
print("done", flush=True)
