#!/usr/bin/env python3
"""Declarative `board.toml` Validator (`tools/check_boards.py`).

Validates every `src/board/*/board.toml` descriptor against hardware safety &
resource invariants (Audit §3 & Blueprint Rev 2 §D):
  1. Zero GPIO pin collisions across all declared board peripherals.
  2. Zero DMA channel collisions across declared DMA streams.
  3. Valid Flash/linker geometry (bootloader fence, internal Flash ceiling, power-of-two erase/page).
  4. Mandatory TX safety fields (reset_default = "off", boot_release_required = true).
  5. Valid RF chain descriptors and frequency band bounds.
"""

from __future__ import annotations

import os
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def is_pow2(n: int) -> bool:
    return n > 0 and (n & (n - 1)) == 0


def validate_board_toml(path: Path) -> list[str]:
    errs: list[str] = []
    rel = path.relative_to(ROOT)
    try:
        data = tomllib.loads(path.read_text(encoding="utf-8"))
    except Exception as exc:
        return [f"{rel}: failed to parse TOML: {exc}"]

    if data.get("schema") != 1:
        errs.append(f"{rel}: unsupported schema version {data.get('schema')!r} (expected 1)")
    for req in ("id", "mcu", "isa", "clock_hz"):
        if not data.get(req):
            errs.append(f"{rel}: missing required top-level field '{req}'")

    # 1. Flash & linker geometry checks
    fl = data.get("flash", {})
    base = int(fl.get("internal_base", 0))
    total = int(fl.get("internal_bytes", 0))
    boot = int(fl.get("bootloader_bytes", 0))
    origin = int(fl.get("app_origin", 0))
    limit = int(fl.get("app_limit", 0))
    if origin < base + boot:
        errs.append(f"{rel}: app_origin 0x{origin:08X} overlaps bootloader (ends 0x{base + boot:08X})")
    if origin + limit > base + total:
        errs.append(
            f"{rel}: app_origin + app_limit (0x{origin + limit:08X}) exceeds internal flash end 0x{base + total:08X}"
        )
    if not is_pow2(int(fl.get("erase_bytes", 0))) or not is_pow2(int(fl.get("page_bytes", 0))):
        errs.append(f"{rel}: flash erase_bytes and page_bytes must be powers of two")

    # 2. Mandatory TX safety checks
    tx = data.get("tx_safety", {})
    if tx.get("reset_default") != "off":
        errs.append(f"{rel}: tx_safety.reset_default must be 'off'")
    if tx.get("boot_release_required") is not True:
        errs.append(f"{rel}: tx_safety.boot_release_required must be true")
    if not tx.get("ptt_pin") or not tx.get("pa_kill_mechanism"):
        errs.append(f"{rel}: tx_safety must declare both ptt_pin and pa_kill_mechanism")

    # 3. GPIO pin collision check
    pins = data.get("pins", {})
    seen_pins: dict[str, str] = {}
    for role, pin in pins.items():
        norm = str(pin).strip().upper()
        if norm in seen_pins:
            errs.append(f"{rel}: GPIO pin collision on {norm} between '{seen_pins[norm]}' and '{role}'")
        else:
            seen_pins[norm] = role
    ptt_pin = str(tx.get("ptt_pin", "")).strip().upper()
    if ptt_pin and pins.get("ptt", "").strip().upper() != ptt_pin:
        errs.append(f"{rel}: tx_safety.ptt_pin ({ptt_pin}) does not match pins.ptt ({pins.get('ptt')!r})")

    # 4. DMA1 channel collision check
    dma1 = data.get("dma1", {})
    seen_dma: dict[str, str] = {}
    for ch, periph in dma1.items():
        p = str(periph).strip().upper()
        if p in seen_dma:
            errs.append(f"{rel}: duplicate DMA1 peripheral '{p}' on {seen_dma[p]} and {ch}")
        else:
            seen_dma[p] = ch

    # 5. RF chain bounds
    chains = data.get("rf", {}).get("chain", [])
    if not chains:
        errs.append(f"{rel}: must declare at least one [[rf.chain]]")
    seen_ids: set[int] = set()
    for ch in chains:
        cid = int(ch.get("id", -1))
        if cid in seen_ids or cid < 0:
            errs.append(f"{rel}: invalid or duplicate rf.chain id {cid}")
        seen_ids.add(cid)
        for band in ch.get("bands_hz", []):
            if len(band) != 2 or band[0] >= band[1]:
                errs.append(f"{rel}: invalid band range {band!r} on rf.chain {cid}")
    return errs


def check_all_boards() -> list[str]:
    board_dir = ROOT / "src" / "board"
    if not board_dir.is_dir():
        return []
    errors: list[str] = []
    for toml_path in sorted(board_dir.glob("*/board.toml")):
        errors.extend(validate_board_toml(toml_path))
    return errors


def main() -> int:
    errs = check_all_boards()
    if errs:
        for e in errs:
            print(f"[FAIL] {e}")
        return 1
    count = len(list((ROOT / "src" / "board").glob("*/board.toml")))
    print(f"[PASS] Validated {count} declarative board.toml descriptors (0 pin/DMA/linker/TX-safety conflicts).")
    return 0


if __name__ == "__main__":
    sys.exit(main())
