#!/usr/bin/env python3
"""Builds kwezt-test.gb: a tiny Game Boy program for trying Kwezt in RetroArch.

It shows a blank screen, keeps a frame counter at C000 (so you can see it runs) and a
"lives" value at C100 that starts at 3. The boon pack kwezt-test.json sets the lives to 9.
Written from scratch for Kwezt; no game code or data is included.

Usage: python3 make_test_rom.py [output.gb]
"""
import sys

rom = bytearray(32768)
rom[0x100:0x104] = bytes([0x00, 0xC3, 0x50, 0x01])  # nop; jp $0150
# Standard boot logo bytes (the hardware checks them; mGBA and Gambatte accept them).
rom[0x104:0x134] = bytes.fromhex(
    "CEED6666CC0D000B03730083000C000D0008111F8889000EDCCC6EE6DDDDD999BBBB67636E0EECCCDDDC999FBBB9333E")
rom[0x134:0x143] = b"KWEZT TEST".ljust(15, b"\0")
check = 0
for i in range(0x134, 0x14D):
    check = (check - rom[i] - 1) & 0xFF
rom[0x14D] = check
code = bytes([
    0xF3,              # di
    0x3E, 0x03,        # ld a,3
    0xEA, 0x00, 0xC1,  # ld ($C100),a   lives = 3
    0x21, 0x00, 0xC0,  # ld hl,$C000
    0x34,              # loop: inc (hl)
    0x18, 0xFD,        # jr loop
])
rom[0x150:0x150 + len(code)] = code
glob = sum(rom) - rom[0x14E] - rom[0x14F]
rom[0x14E:0x150] = (glob & 0xFFFF).to_bytes(2, "big")
out = sys.argv[1] if len(sys.argv) > 1 else "kwezt-test.gb"
with open(out, "wb") as f:
    f.write(rom)
print(f"wrote {out}")
