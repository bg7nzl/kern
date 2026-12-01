#include "flashcore.h"

static uint32_t fc_rd32_le(const uint8_t *p) {
    return (uint32_t)p[0]
         | ((uint32_t)p[1] << 8)
         | ((uint32_t)p[2] << 16)
         | ((uint32_t)p[3] << 24);
}

FcImageFormat fc_detect_format(const uint8_t *head, size_t len) {
    if (!head || len < 8u) {
        return FC_FMT_UNKNOWN;
    }
    /* 1. KFW v1.x ("KFW1") */
    if (fc_rd32_le(head) == KFW_FOURCC) {
        return FC_FMT_KFW;
    }
    /* 2. UF2 (0x0A324655, 0x9E5D5157) */
    if (len >= 8u && fc_rd32_le(head) == 0x0A324655u && fc_rd32_le(head + 4) == 0x9E5D5157u) {
        return FC_FMT_UF2;
    }
    /* 3. Intel HEX (starts with ':' followed by hex digits) */
    if (head[0] == ':' && len >= 11u) {
        return FC_FMT_IHEX;
    }
    /* 4. Motorola S-Record ("S0".."S3") */
    if (head[0] == 'S' && head[1] >= '0' && head[1] <= '3') {
        return FC_FMT_SREC;
    }
    /* 5. Raw ARM Cortex-M vector table (MSP in SRAM 0x2000_xxxx, odd Thumb reset in Flash) */
    {
        uint32_t sp = fc_rd32_le(head);
        uint32_t rst = fc_rd32_le(head + 4);
        if ((sp & 3u) == 0u && sp >= 0x20000400u && sp <= 0x20040000u &&
            (rst & 1u) == 1u && rst >= 0x08001001u && rst < 0x08100000u) {
            return FC_FMT_RAW_BIN;
        }
    }
    /* 6. Quansheng XOR-obfuscated updater image (non-ARM first words, >= 16 KB) */
    return FC_FMT_QS_PACK;
}

int fc_has_optbyte_hazard(const uint8_t *data, size_t len) {
    size_t i;
    if (!data || len < 4u) {
        return 0;
    }
    for (i = 0u; i + 4u <= len; i += 4u) {
        uint32_t w = fc_rd32_le(data + i);
        /* PY32F071 FLASH_OPTKEY1 (0x08192A3B) or FLASH_OPTKEY2 (0x4C5D6E7F) */
        if (w == 0x08192A3Bu || w == 0x4C5D6E7Fu) {
            return 1;
        }
    }
    return 0;
}

FcStatus fc_validate_arm_image(
    const uint8_t *page0,
    size_t page0_len,
    uint32_t total_image_bytes,
    int is_guest_slot,
    const FcTargetBounds *bounds
) {
    uint32_t sp, rst, max_end;
    if (!page0 || !bounds || page0_len < 16u || total_image_bytes < 256u) {
        return FC_ERR_BAD_FORMAT;
    }
    max_end = (is_guest_slot && bounds->kboot_base > bounds->app_flash_base)
        ? bounds->kboot_base
        : bounds->app_flash_limit;
    if (bounds->app_flash_base + total_image_bytes > max_end) {
        return FC_ERR_SIZE_OVERFLOW;
    }
    sp = fc_rd32_le(page0);
    if ((sp & 3u) != 0u ||
        sp <= bounds->sram_base ||
        sp > bounds->sram_base + bounds->sram_size) {
        return FC_ERR_BAD_MSP;
    }
    rst = fc_rd32_le(page0 + 4);
    if ((rst & 1u) == 0u) {
        return FC_ERR_BAD_RESET_VEC;
    }
    rst &= ~1u;
    if (rst < bounds->app_flash_base + 8u || rst >= max_end) {
        return FC_ERR_BAD_RESET_VEC;
    }
    if (fc_has_optbyte_hazard(page0, page0_len)) {
        return FC_ERR_OPTBYTE_HAZARD;
    }
    return FC_OK;
}

FcStatus fc_check_power_gate(uint16_t vbat_mv, int usb_vbus_present, const FcTargetBounds *bounds) {
    uint16_t min_mv = (bounds && bounds->min_vbat_mv > 0u) ? bounds->min_vbat_mv : 6800u;
    if (usb_vbus_present || vbat_mv >= min_mv) {
        return FC_OK;
    }
    return FC_ERR_LOW_BATTERY;
}

uint16_t fc_crc16_xmodem(const uint8_t *data, size_t len) {
    uint16_t crc = 0x0000u;
    size_t i;
    for (i = 0u; i < len; i++) {
        uint8_t bit;
        crc ^= (uint16_t)((uint16_t)data[i] << 8);
        for (bit = 0u; bit < 8u; bit++) {
            crc = (crc & 0x8000u) ? (uint16_t)((crc << 1) ^ 0x1021u) : (uint16_t)(crc << 1);
        }
    }
    return crc;
}

uint32_t fc_crc32_ieee(const uint8_t *data, size_t len) {
    uint32_t crc = 0xFFFFFFFFu;
    size_t i;
    for (i = 0u; i < len; i++) {
        uint8_t bit;
        crc ^= (uint32_t)data[i];
        for (bit = 0u; bit < 8u; bit++) {
            crc = (crc & 1u) ? ((crc >> 1) ^ 0xEDB88320u) : (crc >> 1);
        }
    }
    return ~crc;
}
