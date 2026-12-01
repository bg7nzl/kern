/*
 * Kern Bootloader Handoff Protocol (KBHP v1.1) — Standalone ANSI C89 Reference Header
 *
 * Vendor-neutral cross-reset RTC register, 64-byte SRAM handoff envelope, and
 * target-parameterized 256-byte Stage-2 AnchorManifest ("AKB2") usable by any
 * Cortex-M handheld radio firmware.
 */
#ifndef KERN_OPEN_KBHP_H
#define KERN_OPEN_KBHP_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define KBHP_RTC_IDENT          0xA5u
#define KBHP_ENVELOPE_FOURCC    0x5048424Bu /* "KBHP" LE */
#define KBHP_ANCHOR_FOURCC      0x32424B41u /* "AKB2" LE */

/* RTC_ALR[15:8] lifecycle & handoff command flags */
#define KBHP_FLAG_CLEAN_REBOOT    (1u << 0)
#define KBHP_FLAG_DIRTY_CRASH     (1u << 1)
#define KBHP_FLAG_SAFE_MODE_REQ   (1u << 2)
#define KBHP_FLAG_DFU_HOLD        (1u << 3)
#define KBHP_FLAG_TRIAL_BOOT      (1u << 4)
#define KBHP_FLAG_ROLLBACK_REQ    (1u << 5)
#define KBHP_FLAG_RECOVERY_REQ    (1u << 6)
#define KBHP_FLAG_EXT_HANDOFF     (1u << 7)

/* Pack/unpack 32-bit RTC_ALR word: [31:24]=0xA5, [23:16]=strikes, [15:8]=flags, [7:0]=slot */
#define KBHP_RTC_PACK(strikes, flags, slot) \
    (((uint32_t)KBHP_RTC_IDENT << 24) | (((uint32_t)(strikes) & 0xFFu) << 16) | \
     (((uint32_t)(flags) & 0xFFu) << 8) | ((uint32_t)(slot) & 0xFFu))

/* 64-Byte SRAM Cross-Reset Envelope */
typedef struct {
    uint32_t fourcc;
    uint16_t version;
    uint16_t board_id;
    uint32_t app_flash_base;
    uint32_t kboot_base;
    uint8_t  command;
    uint8_t  target_slot;
    uint8_t  flags;
    uint8_t  strikes;
    uint32_t arg0;
    uint32_t arg1;
    uint8_t  auth_nonce[16];
    uint8_t  telemetry[16];
    uint32_t crc32;
} KbhpEnvelope;

/* 32-Byte Pre-Resolved Stage-2 Boot Slot (zero-parser KernFS L1 extent streaming) */
typedef struct {
    uint16_t flags;
    uint16_t board_id;
    uint32_t image_size;
    uint32_t image_crc32;
    uint32_t reset_handler;
    uint16_t l1_pages[4];
    uint8_t  name[8];
} KbhpAnchorSlot;

/* 256-Byte Ping-Pong Stage-2 Anchor Manifest (AKB2) */
typedef struct {
    uint32_t       fourcc;
    uint32_t       seq;
    uint32_t       app_flash_base;
    uint8_t        active_slot;
    uint8_t        state;
    uint8_t        boot_limit;
    uint8_t        flags;
    KbhpAnchorSlot kern_slot;
    KbhpAnchorSlot guests[5];
    uint8_t        reserved[44];
    uint32_t       crc32;
} KbhpAnchorManifest;

typedef char kbhp_chk_env[sizeof(KbhpEnvelope) == 64 ? 1 : -1];
typedef char kbhp_chk_slot[sizeof(KbhpAnchorSlot) == 32 ? 1 : -1];
typedef char kbhp_chk_man[sizeof(KbhpAnchorManifest) == 256 ? 1 : -1];

#ifdef __cplusplus
}
#endif
#endif /* KERN_OPEN_KBHP_H */
