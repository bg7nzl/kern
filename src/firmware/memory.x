MEMORY
{
  /* 118 KB minus top 512 B (0x0801_FE00..0x0802_0000) reserved for on-die A/B Monotonic Security Vault */
  FLASH (rx) : ORIGIN = 0x08002800, LENGTH = 120320
  RAM (rwx)  : ORIGIN = 0x20000000, LENGTH = 16K
}
