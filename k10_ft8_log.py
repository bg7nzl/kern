#!/usr/bin/env python3
"""Capture the K10 FT8 app's USB CDC output, surviving USB re-enumeration.

Every 5 s it asks for the current audio peak/hold (`P`) and the strongest
decoder spectrum bin (`S`), so the log shows whether the USB/SSB baseband is
actually landing in the 800..1800 Hz window.
"""
import sys
import time

import serial

port = sys.argv[1] if len(sys.argv) > 1 else "/dev/ttyACM1"

while True:
    try:
        s = serial.Serial(port, 115200, timeout=0.5)
        print("listening on %s" % port, flush=True)
        buf = bytearray()
        last_poll = 0.0
        while True:
            now = time.time()
            if now - last_poll >= 2.0:
                last_poll = now
                try:
                    s.write(b"R\nS\nP\n")
                    s.flush()
                except Exception:
                    pass
            data = s.read(256)
            if not data:
                continue
            buf += data
            while b"\n" in buf:
                line, _, rest = buf.partition(b"\n")
                buf = bytearray(rest)
                print(line.decode("utf-8", "replace"), flush=True)
    except Exception as exc:
        print("reconnect: %r" % (exc,), flush=True)
        time.sleep(1.0)
