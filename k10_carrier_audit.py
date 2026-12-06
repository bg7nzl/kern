#!/usr/bin/env python3
"""Carrier audit: scan every ADC pin while cycling BK4829 GPIO test patterns.

Run this, then hold an unmodulated FM carrier on 144.460. Each scan takes
~2 s and prints one `CHn ... ac=` line per pin; `K` advances the GPIO pattern
(GPS LDO / GPIO2 / GPIO7 combinations). Compare the `ac` column with and
without the carrier: the real discriminator tap goes quiet (or shows the tone)
while floating pins do not change.
"""
import sys
import time

import serial

port = sys.argv[1] if len(sys.argv) > 1 else "/dev/ttyACM1"
seconds = float(sys.argv[2]) if len(sys.argv) > 2 else 100.0

s = serial.Serial(port, 115200, timeout=0.15)
time.sleep(0.4)
start = time.time()
print("start", flush=True)

buf = bytearray()


def drain(dur):
    end = time.time() + dur
    while time.time() < end:
        data = s.read(256)
        if not data:
            continue
        buf.extend(data)
        while b"\n" in buf:
            line, _, rest = buf.partition(b"\n")
            buf.clear()
            buf.extend(rest)
            text = line.decode("utf-8", "replace")
            if text:
                print("t=%5.1f %s" % (time.time() - start, text), flush=True)


while time.time() - start < seconds:
    s.write(b"P\n")
    s.flush()
    drain(0.3)
    s.write(b"C\n")
    s.flush()
    drain(2.5)
    s.write(b"K\n")
    s.flush()
    drain(0.3)

s.close()
print("done", flush=True)
