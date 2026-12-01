/*
 * Kern Crash & Silicon Core Dump (KCD v1.0) — Standalone ANSI C89 Reference Header
 *
 * Portable forensic crash record ("KCRD", 256 B) and dump container ("KCD1", 32 B)
 * directly loadable by kern-emu, RigWire debuggers, and panic.mod.
 */
#ifndef KERN_OPEN_KCD_H
#define KERN_OPEN_KCD_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define KCD_FILE_FOURCC    0x3144434Bu /* "KCD1" LE */
#define KCD_RECORD_FOURCC  0x4452434Bu /* "KCRD" LE */

/* 32-Byte KCD Container Header */
typedef struct {
    uint32_t fourcc;
    uint16_t version;
    uint16_t board_id;
    uint32_t app_flash_base;
    uint32_t sram_base;
    uint32_t sram_dump_len;
    uint32_t code_dump_addr;
    uint32_t code_dump_len;
    uint32_t header_crc32;
} KcdFileHeader;

/* 256-Byte Forensic Crash Record (matches abi::CrashRecord byte-for-byte) */
typedef struct {
    uint32_t ident;
    uint16_t version;
    uint8_t  severity;
    uint8_t  cause;
    uint8_t  pid;
    uint8_t  app_id;
    uint8_t  active_op;
    uint8_t  strikes;
    uint32_t r0;
    uint32_t r1;
    uint32_t r2;
    uint32_t r3;
    uint32_t r12;
    uint32_t lr;
    uint32_t pc;
    uint32_t xpsr;
    uint32_t msp;
    uint32_t psp;
    uint32_t exc_return;
    uint32_t rcc_csr;
    uint32_t uptime_ms;
    uint32_t pkg_crc32;
    uint16_t stack_peak;
    uint8_t  unwind_count;
    uint8_t  flags;
    uint32_t callers[4];
    uint8_t  snapshot[164];
    uint32_t record_crc32;
} KcdCrashRecord;

typedef char kcd_chk_file[sizeof(KcdFileHeader) == 32 ? 1 : -1];
typedef char kcd_chk_rec[sizeof(KcdCrashRecord) == 256 ? 1 : -1];

#ifdef __cplusplus
}
#endif
#endif /* KERN_OPEN_KCD_H */
