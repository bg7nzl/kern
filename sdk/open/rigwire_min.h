/*
 * RigWire v2.1 Minimal Wire Protocol — Standalone ANSI C89 Reference Header
 *
 * Firmware-agnostic, naturally aligned 8-byte WireHeader, terminator-only COBS
 * framing, channel/op constants, typed status codes, 4-byte ResourceHandle,
 * 16-byte SemanticCap, and 12-byte TableDesc for MCU and host implementations.
 */
#ifndef KERN_OPEN_RIGWIRE_MIN_H
#define KERN_OPEN_RIGWIRE_MIN_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define RW_PROTO_VERSION          2u
#define RW_MAX_PAYLOAD_LEN        264u
#define RW_HEADER_SIZE            8u

/* Frame flags */
#define RW_FLAG_REQUEST           0x00u
#define RW_FLAG_RESPONSE          0x01u
#define RW_FLAG_EVENT             0x02u
#define RW_FLAG_ERROR             0x04u
#define RW_FLAG_ENCRYPTED         0x08u

/* Channels */
#define RW_CH_CORE                0x00u
#define RW_CH_CONTROL             0x01u
#define RW_CH_EVENTS              0x02u
#define RW_CH_DATA                0x03u

/* CH_CORE opcodes */
#define RW_OP_CORE_HELLO          0x01u
#define RW_OP_CORE_AUTH           0x02u
#define RW_OP_CORE_PING           0x03u
#define RW_OP_CORE_TIME_SYNC      0x04u
#define RW_OP_CORE_GET_TIME       0x05u
#define RW_OP_CORE_RUNLEVEL       0x06u
#define RW_OP_CORE_CAPS           0x07u
#define RW_OP_CORE_TABLES         0x08u

/* CH_CONTROL opcodes */
#define RW_OP_HANDLE_GET          0x01u
#define RW_OP_HANDLE_SET          0x02u
#define RW_OP_HANDLE_INVOKE       0x03u
#define RW_OP_HANDLE_STREAM       0x04u

/* CH_CONTROL domains */
#define RW_DOMAIN_SYSTEM          0x00u
#define RW_DOMAIN_RADIO           0x01u
#define RW_DOMAIN_UI              0x02u
#define RW_DOMAIN_INPUT           0x03u
#define RW_DOMAIN_CONFIG          0x04u
#define RW_DOMAIN_APP             0x05u
#define RW_DOMAIN_STORAGE         0x06u

/* CH_DATA opcodes */
#define RW_OP_TRANSFER_OPEN       0x01u
#define RW_OP_TRANSFER_CHUNK      0x02u
#define RW_OP_TRANSFER_CLOSE      0x03u
#define RW_OP_TRANSFER_ABORT      0x04u
#define RW_OP_TRANSFER_STAT       0x05u
#define RW_OP_TRANSFER_LIST       0x06u
#define RW_OP_TRANSFER_REMOVE     0x07u
#define RW_OP_TRANSFER_SECTOR_HASH 0x08u

/* Canonical abi::Status codes */
#define RW_STATUS_OK              0x00u
#define RW_STATUS_INVALID_ARG     0x01u
#define RW_STATUS_BAD_LENGTH      0x02u
#define RW_STATUS_UNSUPPORTED     0x03u
#define RW_STATUS_PERMISSION      0x04u
#define RW_STATUS_NOT_FOUND       0x05u
#define RW_STATUS_BUSY            0x06u
#define RW_STATUS_NO_SPACE        0x07u
#define RW_STATUS_IO_ERROR        0x08u
#define RW_STATUS_CORRUPT_DATA    0x09u
#define RW_STATUS_BAD_SESSION     0x0Au
#define RW_STATUS_SAFETY_BLOCKED  0x0Bu
#define RW_STATUS_INCOMPAT_ABI    0x0Cu
#define RW_STATUS_LOW_POWER       0x0Du

/* Naturally-aligned 8-Byte WireHeader (2^3 B) */
typedef struct {
    uint8_t  channel;
    uint8_t  op;
    uint8_t  flags;
    uint8_t  seq;
    uint16_t len;
    uint16_t crc16;
} RwWireHeader;

/* 4-Byte Universal ResourceHandle (2^2 B) */
typedef struct {
    uint8_t  domain;
    uint8_t  instance;
    uint16_t facet;
} RwResourceHandle;

/* 16-Byte Semantic Capability Descriptor (2^4 B) */
typedef struct {
    uint8_t  class_fourcc[4];
    uint8_t  driver_fourcc[4];
    uint8_t  instance;
    uint8_t  version;
    uint16_t flags;
    uint32_t feature_mask;
} RwSemanticCap;

/* 12-Byte Table Discovery Descriptor */
typedef struct {
    uint8_t  table_fourcc[4];
    uint16_t record_size;
    uint16_t max_records;
    uint8_t  schema_version;
    uint8_t  flags;
    uint16_t reserved;
} RwTableDesc;

typedef char rw_assert_hdr_size[sizeof(RwWireHeader) == 8 ? 1 : -1];
typedef char rw_assert_handle_size[sizeof(RwResourceHandle) == 4 ? 1 : -1];
typedef char rw_assert_cap_size[sizeof(RwSemanticCap) == 16 ? 1 : -1];
typedef char rw_assert_table_size[sizeof(RwTableDesc) == 12 ? 1 : -1];

/* Terminator-only COBS encode (appends trailing 0x00 delimiter). Returns encoded length or 0. */
static size_t rw_cobs_encode(const uint8_t *src, size_t len, uint8_t *dst, size_t dst_cap) {
    size_t read_idx = 0u;
    size_t write_idx = 1u;
    size_t code_idx = 0u;
    uint8_t code = 1u;
    if (dst_cap < 2u) return 0u;
    while (read_idx < len) {
        if (src[read_idx] == 0u) {
            dst[code_idx] = code;
            code = 1u;
            code_idx = write_idx++;
            if (write_idx >= dst_cap) return 0u;
        } else {
            if (write_idx >= dst_cap) return 0u;
            dst[write_idx++] = src[read_idx];
            code++;
            if (code == 0xFFu) {
                dst[code_idx] = code;
                code = 1u;
                code_idx = write_idx++;
                if (write_idx >= dst_cap) return 0u;
            }
        }
        read_idx++;
    }
    dst[code_idx] = code;
    if (write_idx >= dst_cap) return 0u;
    dst[write_idx++] = 0u;
    return write_idx;
}

/* COBS decode (excludes trailing 0x00). Returns decoded length or 0 on malformed frame. */
static size_t rw_cobs_decode(const uint8_t *src, size_t len, uint8_t *dst, size_t dst_cap) {
    size_t read_idx = 0u;
    size_t write_idx = 0u;
    while (read_idx < len) {
        uint8_t code = src[read_idx++];
        uint8_t i;
        if (code == 0u) return 0u;
        for (i = 1u; i < code; i++) {
            if (read_idx >= len || write_idx >= dst_cap) return 0u;
            dst[write_idx++] = src[read_idx++];
        }
        if (code < 0xFFu && read_idx < len) {
            if (write_idx >= dst_cap) return 0u;
            dst[write_idx++] = 0u;
        }
    }
    return write_idx;
}

#ifdef __cplusplus
}
#endif

#endif /* KERN_OPEN_RIGWIRE_MIN_H */
