/*
 * P1 Block 3: Flash-resident Live Status Tab Formatter (Battery, Temp, Uptime, Stack).
 */

#include "sysinfo_shared.h"

static const char BATT_PACKS[] =
    "1600 mAh\0" "2200 mAh\0" "3500 mAh\0" "1400 mAh\0" "2500 mAh\0" "Custom";

static u8 put_str3(char* dst, const char* src, u8 max_n) {
    u8 i = 0;
    while (i < max_n && src[i]) {
        dst[i] = src[i];
        i++;
    }
    dst[i] = 0;
    return i;
}

__attribute__((section(".text.entry")))
u32 leaf3_entry(u32 op, const KrxApiTable* api, void* param) {
    (void)op;
    KrxLeafContext* ctx = (KrxLeafContext*)param;
    if (!ctx || !api) return 1;

    char* buf = (char*)(unsigned long)ctx->arg;
    if (!buf) return 1;
    u8 idx = (u8)buf[0];
    buf[0] = 0;

    if (idx == 0u) {
        u16 mv = (u16)krx_prop_get32(api, KRX_PROP_BATT_MV);
        u8 pct = krx_prop_get(api, KRX_PROP_BATT_PCT);
        u8 chg = krx_prop_get(api, KRX_PROP_CHARGING);
        u8 crit = krx_prop_get(api, KRX_PROP_BATT_CRIT);
        u8 low = krx_prop_get(api, KRX_PROP_BATT_LOW);
        u32 rem = 0, volts = si_udivmod(api, mv, 1000u, &rem);
        u32 centi = si_udivmod(api, rem, 10u, 0);
        u8 p = si_put_uint(api, buf, volts);
        buf[p++] = '.';
        si_put_2d(api, buf + p, centi);
        p += 2u;
        buf[p++] = 'V';
        buf[p++] = ' ';
        p += si_put_uint(api, buf + p, pct);
        buf[p++] = '%';
        if (chg) {
            put_str3(buf + p, " CHG", 4u);
        } else if (crit) {
            put_str3(buf + p, " CRIT", 5u);
        } else if (low) {
            put_str3(buf + p, " LOW", 4u);
        } else {
            buf[p] = 0;
        }
    } else if (idx == 1u) {
        u16 ma = (u16)krx_prop_get32(api, KRX_PROP_BATT_MA);
        u8 p = si_put_uint(api, buf, ma);
        put_str3(buf + p, " mA", 3u);
    } else if (idx == 2u) {
        u8 btype = krx_prop_get(api, KRX_PROP_BATT_TYPE);
        if (btype > 5u) btype = 5u;
        put_str3(buf, si_nth(BATT_PACKS, btype), 20u);
    } else if (idx == 3u) {
        u16 raw = (u16)krx_prop_get32(api, KRX_PROP_BATT_ADC);
        u8 p = put_str3(buf, "raw ", 4u);
        p += si_put_uint(api, buf + p, raw);
        buf[p] = 0;
    } else if (idx == 4u) {
        i16 deci_c = (i16)krx_prop_get32(api, KRX_PROP_MCU_TEMP);
        u8 p = 0;
        if (deci_c < 0) {
            buf[p++] = '-';
            deci_c = (i16)(-deci_c);
        }
        u32 tenths = 0;
        u32 whole = si_udivmod(api, (u32)(u16)deci_c, 10u, &tenths);
        p += si_put_uint(api, buf + p, whole);
        buf[p++] = '.';
        buf[p++] = (char)('0' + tenths);
        buf[p++] = ' ';
        buf[p++] = 'C';
        buf[p] = 0;
    } else if (idx == 5u) {
        u32 secs = krx_uptime_secs(api);
        u32 s = 0, mins = si_udivmod(api, secs, 60u, &s);
        u32 m = 0, h = si_udivmod(api, mins > 5999u ? 5999u : mins, 60u, &m);
        si_put_2d(api, buf + 0, h);
        buf[2] = ':';
        si_put_2d(api, buf + 3, m);
        buf[5] = ':';
        si_put_2d(api, buf + 6, s);
        buf[8] = 0;
    } else {
        u16 cur = krx_sys_stack_free(api);
        u8 p = si_put_uint(api, buf, cur);
        buf[p++] = 'B';
        buf[p] = 0;
    }

    ctx->continuation.kind = KRX_LEAF_KIND_DONE;
    return 0;
}
