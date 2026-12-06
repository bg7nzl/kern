#!/usr/bin/env python3
"""Capture the K10 FT8 app's USB CDC output (decoded hits, diagnostics)."""
import sys
import time

import serial

port = sys.argv[1] if len(sys.argv) > 1 else "/dev/ttyACM1"
s = serial.Serial(port, 115200, timeout=0.5)
print("listening on %s" % port, flush=True)
buf = bytearray()
while True:
    data = s.read(256)
    if not data:
        continue
    buf += data
    while b"\n" in buf:
        line, _, rest = buf.partition(b"\n")
        buf = bytearray(rest)
        print(line.decode("utf-8", "replace"), flush=True)
