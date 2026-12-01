/*
 * Kern Firmware Container (KFW v1.1) — Standalone ANSI C89 Reference Header
 *
 * Self-describing, multi-board signed firmware image format preventing cross-model
 * bricks (UV-K1 vs UV-K5v3 vs UV-K10 Pro vs DP32G030) with hardware CRC-32 and
 * optional LMS-Ascon signature footer.
 */
#ifndef KERN_OPEN_KFW_H
#define KERN_OPEN_KFW_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define KFW_FOURCC          0x3157464Bu /* "KFW1" LE */
#define KFW_HEADER_VER      0x0101u

#define KFW_FLAG_KERN_OS    (1u << 0)
#define KFW_FLAG_GUEST_FW   (1u << 1)
#define KFW_FLAG_RAM_EXEC   (1u << 2)
#define KFW_FLAG_SPI_LOCK   (1u << 3)
#define KFW_FLAG_SIGNED     (1u << 4)
#define KFW_FLAG_MULTI_SLICE (1u << 5)

/* 64-Byte Primary KFW v1.1 Header */
typedef struct {
    uint32_t fourcc;
    uint16_t header_ver;
    uint16_t board_id;
    uint32_t image_size;
    uint32_t load_addr;
    uint32_t reset_vector;
    uint32_t image_crc32;
    uint32_t flags;
    uint16_t security_epoch;
    uint8_t  mcu_id;
    uint8_t  slice_count;
    uint8_t  name[16];
    uint8_t  version[12];
    uint32_t header_crc32;
} KfwHeader;

/* 32-Byte Multi-Board Slice Entry (when KFW_FLAG_MULTI_SLICE is set) */
typedef struct {
    uint16_t board_id;
    uint8_t  mcu_id;
    uint8_t  flags;
    uint32_t load_addr;
    uint32_t payload_offset;
    uint32_t payload_size;
    uint32_t payload_crc32;
    uint32_t reset_vector;
    uint8_t  board_tag[8];
} KfwTargetSlice;

typedef char kfw_chk_hdr[sizeof(KfwHeader) == 64 ? 1 : -1];
typedef char kfw_chk_slice[sizeof(KfwTargetSlice) == 32 ? 1 : -1];

#ifdef __cplusplus
}
#endif
#endif /* KERN_OPEN_KFW_H */
