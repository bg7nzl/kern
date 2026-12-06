#!/usr/bin/env python3
"""Wait for the K10 stock bootloader (36b7:0001), then flash the USB/DFU image."""
import os, sys, time
import serial
from serial.tools import list_ports

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import k10_bl as kb

IMAGE = os.environ.get("IMAGE", "k10_bringup_usb.bin")
WAIT = float(os.environ.get("WAIT", "150"))
print("waiting for 36b7:0001 (hold ONLY PTT, full power removal, knob ON)", flush=True)

port = None
deadline = time.time() + WAIT
while time.time() < deadline:
    for p in list_ports.comports():
        if (p.vid, p.pid) == (0x36B7, 0x0001):
            port = p.device
            break
    if port:
        break
    time.sleep(0.2)

if not port:
    print("NO BL: 36b7:0001 did not appear", flush=True)
    sys.exit(1)

print("BL detected on %s" % port, flush=True)
ser = serial.Serial(port, 38400, timeout=0.02)
ser.reset_input_buffer()
info = kb.wait_announce(ser, required=5)
if not info:
    print("NO announce from BL", flush=True)
    ser.close()
    sys.exit(1)

print("flashing %s" % IMAGE, flush=True)
ok = kb.flash(ser, open(IMAGE, "rb").read())
ser.close()
print("FLASH OK" if ok else "FLASH FAILED", flush=True)
sys.exit(0 if ok else 1)
