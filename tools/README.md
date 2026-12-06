# Kern Developer Tools

Host-side build drivers, binary analyzers, ABI code generators, KRX packers, serial provisioning tools, and in-house `kern-emu` silicon twin helpers.

Most workflows are exposed through the root `./kern` CLI (`./kern help`).

---

## Tool Catalog

### Core CLI & Cross-Platform Foundation
- `cli_ui.py` — Zero-dependency cross-platform CLI foundation shared across all Kern tools (Linux, macOS, Windows). Enforces `NO_COLOR`/`FORCE_COLOR`/TTY detection, Windows VT100 ANSI & UTF-8 console setup, aligned tables, progress bars, `stderr` diagnostics, `os.pathsep` `cargo_env()`, and clean POSIX exit codes (`0`, `1`, `2`, `130`).
- `kern_cli.py` — Unified cross-platform `./kern` (Linux/macOS) and `kern.cmd` (Windows) command dispatcher with grouped help output and `--version`.

### Build, ABI & Static Analysis
- `builder.py` — Core backend for `./kern build`, `./kern check`, `./kern size`, `./kern info`, and `./kern flash`. Resolves `kern.toml` feature gates and hardware target profiles (`UV-K1`, `UV-K5v3`, `UV-K10Pro`), enforces Flash/SRAM budgets, extracts raw/packed binaries, and optionally exports JSON memory telemetry (`--json`).
- `./kern abi [--check]` — KRX ABI header generator. Not a script: it runs the `abigen` host binary of the `src/abi` crate, which prints `sdk/c/krx_ops.h` from the compiled `abi!` and `abi_sub!` tables.
- `bloat.py` — ELF symbol, section, rodata, call-site, and monomorphization analyzer (`./kern bloat`). Supports baseline capture and delta diffing across commits.
- `archlint.py` — Heuristic static architectural smell scanner (`./kern lint`). Flags layer violations, division traps, unaligned packed fields, oversized functions, and duplicate logic.
- `check_firmware_invariants.py` — Strict CI/agent invariant verifier enforcing `R-NO-CHIP-IN-KERNEL` (`src/kernel` & `src/gfx` chip-isolation), zero-heap rules, P0 retirement, single-TX-gate debt tracking, `board.toml` validation, and Flash budget ceilings.
- `check_boards.py` — Declarative `src/board/*/board.toml` validator checking GPIO pin collisions, DMA1 channel conflicts, bootloader/Flash fences, and mandatory TX-safety fields.
- `stackcheck.py` — Static call-graph stack depth analyzer (`./kern stack`) checking Cortex-M0+ worst-case stack frames against the 16 KiB SRAM budget.
- `bench_cpu.py` — Reproducible release Flash/SRAM telemetry and optional `kern-emu` boot/RigWire RTT benchmark with `--json` CI export.
- `release.py` — Automated release packaging and artifact checksum generator for `.kfw` firmware bundles.
- `luau_krx.py` — Zero-VM `--!strict` Luau AOT subset compiler targeting freestanding ARMv6-M Thumb-1 `.krx` binaries against ABI v5 (`sdk/luau/krx.d.luau`).
- `test_rigwire_sdk.py` — Cross-language SDK & protocol verification suite testing `RigWire v2`, Ascon-128 AEAD/MAC, COBS framing, FourCC tables, and `.krx` PIC compilation across Python, ANSI C89/C99, C++98, ES5 JS, Zig (`sdk/zig/krx.zig`), and Luau (`tools/luau_krx.py`).
- `test_packages.py` — End-to-end package build and manifest verification suite for `packages/*`.
- `verify/` — Modular verification runner (`runner.py`, `suites.py`) powering `./kern verify`.

### Packaging & Assets
- `kfw.py` — `.kfw` v1.0 firmware container packer, inspector, verifier, signer, and extractor (`./kern kfw`). Zero-dependency Python stdlib implementation using 100% Ascon cryptography (`Ascon-Hash256`, `Ascon-AEAD128`, `Ascon-128-MAC`, post-quantum `LMS-Ascon`) and Solid `ARMTHUMB+LZMA2` compression.
- `pkg.py` — `./kern pkg` backend: builds or lists every package from its `packages/<group>/<name>/krx.toml` manifest with one compiler invocation, the shared `sdk/krx.ld`, and one set of position-independence and size guards.
- `pack_krx.py` — KRX relocatable package packer and verifier used by `pkg.py`. Capability, icon and scope names resolve against the generated `sdk/c/krx_ops.h`. Supports architecture-agnostic runtime modes (`resident`, `paged`, `fixed`), validates headers, capability bitmasks, demand-paged sections, and CRC-32 checksums, and explicitly rejects retired P0 (`0x11` / `LeafMap`) images.
- `pack_media.py` — Asset and icon pack builder for firmware/UI resources.
- `pack.py` — Stock Quansheng bootloader XOR obfuscator called by `builder.py` to emit `target/firmware_packed.bin`.
- `png_to_splash.py` — Converts PNG artwork to 128×64 1-bit monochrome splash images (`.img` or PackBits `.rle`).

### Serial, Flashing & Provisioning
- `rigwire.py` — Host CLI and Python client library for the RigWire COBS-framed binary protocol (`./kern wire`). Supports KernFS file operations, KRX sideloading, memory inspection, and live telemetry over USB-C CDC or UART.
- `provision.py` — Provisions packages and assets onto a connected radio over RigWire.
- `kernfs_mount.py` — Universal multi-platform KernFS filesystem mounter (`./kern mount`). Exposes the radio's KernFS v2.1 flash volume over RigWire as a hardened localhost-only WebDAV Class 2 drive (native Linux GIO/Nautilus/Dolphin, macOS Finder/`mount_webdav`, Windows Explorer/`net use` — zero kernel drivers) with USB-style volume naming (`Quansheng UV-K1 XXXX`), DNS-rebinding/CSRF guards, RFC 4331 SPI flash quota reporting, ETag caching, OS junk filtering, `/sys/*` & recovery-module protection, pre-write KRX & Kern record-table validation, and zero-wear idempotent writes.
- `dock/` (standalone package, `./kern dock`) — Native GTK4 + Libadwaita 1.8 hardware companion with 12 distinct Quansheng handset & developer bench models (`k1`, `k1-polymer`, `k1-clear`, `k5v3`, `k5-orange`, `k5-black`, `k5-99`, `k5-99-red`, `uv5r-plus`, `k10-pro`, `k1-naked`, `pcb-r51`), BK4829 DDS-accurate headless audio synth, rotary-encoder scroll wheel control, flush-left tabbed workspace (Home, Radio, Files with async GVFS/WebDAV mount, Flasher, Apps with authentic 1-bit pixel-art icons & bounded header reads, Backups with `.kfw`/`.zip`/calib inspector, Colored Hex Inspector, embedded `Vte-3.91` Terminal + RigWire console, Capture), OS System Tray, 0600 local IPC (`./kern dock ctl`), and declarative plugins. See [dock/README.md](../dock/README.md).
- `flasher.py` — Serial bootloader flashing utility invoked by `./kern flash`.

### Hardware Emulation & Integration Tests
- `../emu/` (`kern-emu`) — Native Rust cycle-accurate ARMv6-M + `PY32F071xB` silicon twin (`DIV` @ `0x4002_3800`, 7-channel `DMA1`, `ADC1 JSQR`, `SPI1`/`SPI2`, `USART1` circular DMA, `PY25Q16` 2 MB NOR flash, `ST7565` LCD, `BK4829` RF transceiver). Run tests via `cargo test --manifest-path emu/Cargo.toml --target x86_64-unknown-linux-gnu`.
- `emu.py` — Python controller and CLI for the in-house `kern-emu` silicon twin (`./kern emu`), supporting headless boot, virtual keypad injection, framebuffer capture, and RigWire-over-PTY testing.
- `emulator_helper.py` — Compatibility wrapper forwarding legacy `run` invocations directly to `emu.py`.
- `test_kern_emulator.py` — Headless `kern-emu` integration suite verifying boot sequences, keypad navigation, app lifecycle, and display rendering.
- `test_wire_emu.py` — Headless `kern-emu` integration test for RigWire v2 protocol commands over virtualized serial.
