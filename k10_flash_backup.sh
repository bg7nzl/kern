#!/usr/bin/env bash
# Flash the backup-only Kern build into the K10 Pro internal app region.
# Stock bootloader (0x08000000..0x08001FFF) and the external 2 MB SPI flash are untouched.
set -euo pipefail
cd "$(dirname "$0")"

PORT="${PORT:-/dev/ttyACM1}"

echo "=== K10 Pro backup firmware flash ==="
echo "1) Power the radio OFF."
echo "2) Hold PTT, then power ON. Keep holding PTT."
echo "3) The stock bootloader answers at 38400 baud."
echo
read -r -p "Press Enter, then hold PTT + power on NOW... " _

python3 tools/flasher.py -p "$PORT" -t uv-k10pro k10_backup.kfw

echo
echo "Done. The radio should reboot into the backup build."
echo "It boots with storage UNMOUNTED and never formats the stock SPI flash."
echo "Next: ./k10_dump_backup.sh"
