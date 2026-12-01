/*
 * Open Radio Table Format (ORTF v1.0) — Standalone ANSI C89 Reference Header
 *
 * Zero-malloc, zero-float, 32-bit-clean, power-of-two fixed-stride codeplug & radio
 * table definitions shared across Kern OS, .krx apps, RigWire hosts, and any
 * cooperating third-party amateur radio firmware.
 *
 * Byte Offset Rule: offset(i) = 16u + ((uint32_t)(i) << stride_shift)
 */
#ifndef KERN_OPEN_ORTF_H
#define KERN_OPEN_ORTF_H

#include <stdint.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Canonical Big-Endian FourCC Table Identifiers (stored as LE u32 from BE bytes) */
#define ORTF_ID_CHANNELS   0x4348414Eu /* "CHAN" (stride = 64 B, shift = 6) */
#define ORTF_ID_CONTACTS   0x434F4E54u /* "CONT" (stride = 32 B, shift = 5) */
#define ORTF_ID_BANDPLAN   0x424E4450u /* "BNDP" (stride = 32 B, shift = 5) */
#define ORTF_ID_HITS       0x48495453u /* "HITS" (stride = 32 B, shift = 5) */
#define ORTF_ID_ZONE       0x5A4F4E45u /* "ZONE" (stride = 32 B, shift = 5) */
#define ORTF_ID_FM_STATION 0x464D4243u /* "FMBC" (stride = 16 B, shift = 4) */
#define ORTF_ID_MANIFEST   0x4F525446u /* "ORTF" (64 B codeplug summary)    */
#define ORTF_ID_VFO        0x56464F20u /* "VFO " (32 B hdr + 2x 64 B ch)    */

#define ORTF_VERSION_1_0   0x0100u

/* 16-Byte Table File Header */
typedef struct {
    uint32_t ident;
    uint16_t version;
    uint16_t record_count;
    uint16_t max_records;
    uint16_t record_stride;
    uint8_t  active_bank;
    uint8_t  flags;
    uint16_t crc16;
} OrtfTableHeader;

/* 64-Byte Zero-Archive Codeplug Manifest */
typedef struct {
    uint32_t ident;
    uint16_t version;
    uint16_t flags;
    uint16_t channel_count;
    uint16_t contact_count;
    uint16_t zone_count;
    uint16_t bandplan_count;
    uint16_t fm_count;
    uint16_t schema_caps;
    uint32_t channels_crc32;
    uint32_t contacts_crc32;
    uint32_t zones_crc32;
    uint32_t bandplans_crc32;
    uint32_t modified_utc;
    uint8_t  label[16];
    uint8_t  region_tag[4];
    uint16_t fm_crc16;
    uint16_t header_crc16;
} OrtfCodeplugManifest;

/* 64-Byte Channel Record (/user/channels.ch) */
typedef struct {
    uint32_t rx_frequency_hz;
    uint32_t tx_frequency_hz;
    uint16_t step_hz_x10;
    uint16_t bandwidth_50hz;
    uint8_t  modulation;
    uint8_t  squelch_level;
    uint16_t rx_subaudible;
    uint16_t tx_subaudible;
    uint16_t zone_mask;
    uint16_t flags;
    uint16_t power_mw;
    uint16_t proto_ref;
    uint16_t uid;
    uint8_t  proto;
    uint8_t  scram_mode;
    uint8_t  scram_param;
    uint8_t  scram_hop;
    uint8_t  compand;
    uint8_t  mic_gain;
    uint8_t  ste;
    uint8_t  roger;
    uint8_t  tx_limit;
    uint8_t  audio_flags;
    uint8_t  name[16];
    uint8_t  user_tag[8];
    uint16_t record_crc;
} OrtfChannelRecord;

/* 32-Byte Universal Contact / Group / Topic Record (/user/contacts.ct) */
typedef struct {
    uint8_t  id[8];
    uint16_t parent_group;
    uint16_t flags;
    uint8_t  kind;
    uint8_t  scheme;
    uint8_t  transport;
    uint8_t  routing_policy;
    int8_t   last_rssi_dbm;
    uint8_t  link_metric;
    uint8_t  name[14];
} OrtfContactRecord;

/* 32-Byte Zone / Scanlist Record (/user/zones.zn) */
typedef struct {
    uint8_t  zone_id;
    uint8_t  channel_count;
    uint16_t flags;
    uint16_t home_channel;
    uint16_t priority_channel;
    uint16_t default_contact;
    uint16_t pinned_channels[5];
    uint8_t  name[12];
} OrtfZoneRecord;

/* 32-Byte Bandplan & Band-Stacking Record (/user/bandplans.bnd) */
typedef struct {
    uint32_t start_freq_hz;
    uint32_t end_freq_hz;
    uint32_t last_freq_hz;
    int16_t  repeater_offset_khz;
    uint16_t max_power_mw;
    uint16_t default_step_x10;
    uint16_t flags;
    uint8_t  default_modulation;
    uint8_t  default_bandwidth;
    uint8_t  calib_band_index;
    uint8_t  max_pa_bias;
    uint8_t  name[8];
} OrtfBandPlanRecord;

/* 32-Byte Scanner Hit Record (/user/scanner.hit) */
typedef struct {
    uint32_t freq_hz;
    uint32_t last_seen_sec;
    uint16_t subaudible;
    uint16_t hit_count;
    uint16_t active_duration_sec;
    uint16_t flags;
    int8_t   peak_rssi_dbm;
    uint8_t  noise_floor;
    uint8_t  modulation;
    uint8_t  bandwidth;
    uint16_t matched_contact;
    uint8_t  label[10];
} OrtfScanHitRecord;

/* 16-Byte Broadcast FM Preset Record (/user/fm_radio.fm) */
typedef struct {
    uint32_t freq_khz;
    uint16_t rds_pi;
    uint8_t  flags;
    int8_t   last_rssi_dbm;
    uint8_t  name[8];
} OrtfFmStationRecord;

/* Compile-time exact power-of-two geometry checks */
typedef char ortf_chk_hdr[sizeof(OrtfTableHeader) == 16 ? 1 : -1];
typedef char ortf_chk_mf[sizeof(OrtfCodeplugManifest) == 64 ? 1 : -1];
typedef char ortf_chk_ch[sizeof(OrtfChannelRecord) == 64 ? 1 : -1];
typedef char ortf_chk_ct[sizeof(OrtfContactRecord) == 32 ? 1 : -1];
typedef char ortf_chk_zn[sizeof(OrtfZoneRecord) == 32 ? 1 : -1];
typedef char ortf_chk_bp[sizeof(OrtfBandPlanRecord) == 32 ? 1 : -1];
typedef char ortf_chk_ht[sizeof(OrtfScanHitRecord) == 32 ? 1 : -1];
typedef char ortf_chk_fm[sizeof(OrtfFmStationRecord) == 16 ? 1 : -1];

/* CRC-16/CCITT-FALSE (poly 0x1021, init 0xFFFF, check("123456789") == 0x29B1) */
static uint16_t ortf_crc16_ccitt(const uint8_t *data, size_t len) {
    uint16_t crc = 0xFFFFu;
    size_t i;
    for (i = 0; i < len; i++) {
        uint8_t bit;
        crc ^= (uint16_t)((uint16_t)data[i] << 8);
        for (bit = 0; bit < 8; bit++) {
            crc = (crc & 0x8000u) ? (uint16_t)((crc << 1) ^ 0x1021u) : (uint16_t)(crc << 1);
        }
    }
    return crc;
}

/* O(1) bit-shift record offset: 16 + (index << N) */
static uint32_t ortf_record_offset(uint16_t stride, uint16_t index) {
    uint32_t shift = (stride == 64u) ? 6u : (stride == 32u) ? 5u : 4u;
    return 16u + ((uint32_t)index << shift);
}

#ifdef __cplusplus
}
#endif
#endif /* KERN_OPEN_ORTF_H */
