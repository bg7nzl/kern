#!/usr/bin/env bash
# Read the stock external SPI flash + MCU/OTP out of the K10 Pro over RigWire.
# Run after the backup build (no_storage_format) has booted.
set -euo pipefail
cd "$(dirname "$0")"

PORT="${PORT:-/dev/ttyUSB0}"
BAUD="${BAUD:-115200}"
OUT="${OUT:-backup}"

mkdir -p "$OUT"

echo "=== Waiting for RigWire on $PORT @ $BAUD ==="
ok=0
for _ in $(seq 1 90); do
    if timeout 4 python3 tools/rigwire.py -p "$PORT" -b "$BAUD" hello >/tmp/k10_hello.txt 2>&1; then
        ok=1
        break
    fi
    sleep 1
done
if [ "$ok" != 1 ]; then
    echo "RigWire did not answer."
    echo "Check: radio is ON, backup build booted, $PORT is free."
    tail -20 /tmp/k10_hello.txt || true
    exit 1
fi
cat /tmp/k10_hello.txt

echo
echo "=== Dumping raw stock SPI flash 0x010000..0x0101FF (factory calibration) ==="
python3 tools/rigwire.py -p "$PORT" -b "$BAUD" \
    dump flash 0x010000 512 "$OUT/k10_calib_0x010000.bin"

echo
echo "=== Dumping entire 2 MB PY25Q16 (may take several minutes) ==="
python3 tools/rigwire.py -p "$PORT" -b "$BAUD" \
    dump flash 0x000000 0x200000 "$OUT/k10_spi_stock_2m.bin"

echo
echo "=== Dumping MCU flash 0x08000000..0x0801FFFF (bootloader + current app) ==="
python3 tools/rigwire.py -p "$PORT" -b "$BAUD" \
    dump mem 0x08000000 0x20000 "$OUT/k10_mcu_after_flash_128k.bin"

echo
echo "=== Dumping OTP/UID/option-byte window 0x1FFF0000..0x1FFF3FFF ==="
if ! python3 tools/rigwire.py -p "$PORT" -b "$BAUD" \
    dump mem 0x1FFF0000 0x4000 "$OUT/k10_otp_uid_ob.bin"; then
    echo "OTP/UID dump failed (not fatal; keep the SPI/MCU dumps)"
fi

echo
echo "=== Sizes ==="
stat -c '%n  %s bytes' "$OUT"/*

echo
echo "=== Sanity checks ==="
calib_sz=$(stat -c %s "$OUT/k10_calib_0x010000.bin")
if [ "$calib_sz" != "512" ]; then
    echo "ERROR: calibration dump is $calib_sz bytes, expected 512"
    exit 1
fi
spi_sz=$(stat -c %s "$OUT/k10_spi_stock_2m.bin")
if [ "$spi_sz" != "2097152" ]; then
    echo "WARNING: SPI dump is $spi_sz bytes, expected 2097152 (rerun if truncated)"
fi
calib_hex=$(od -An -tx1 -v "$OUT/k10_calib_0x010000.bin" | tr -d ' \n')
if [ "$calib_hex" = "$(printf 'ff%.0s' {1..512})" ]; then
    echo "WARNING: calibration 0x010000 is all 0xFF"
fi

echo
echo "=== Calibration head (first 64 bytes) ==="
od -An -tx1 -N64 "$OUT/k10_calib_0x010000.bin" || true

echo
echo "=== SHA-256 ==="
sha256sum "$OUT"/* | tee "$OUT/SHA256SUMS.txt"

echo
echo "Now copy $OUT off this host, e.g. from your laptop:"
echo "  scp -P <PORT> -r <user>@<host>:~/k10/$OUT ./k10_backup_2026-12-06/"
