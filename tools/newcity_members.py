# SPDX-License-Identifier: GPL-3.0-or-later
"""Summarise EmuNewCity6 <prefix>.members: per gang member the wage inputs and wage fields."""
import struct
import sys

tot = {}
for line in open(sys.argv[1]):
    p = line.split()
    if not p or p[0] != "M":
        continue
    g, lst, obj, ty, h = int(p[1]), p[2], p[3], int(p[4], 16), bytes.fromhex(p[5])
    i16 = lambda o: struct.unpack_from("<h", h, o)[0]
    u32 = lambda o: struct.unpack_from("<I", h, o)[0]
    hos = list(h[0x18:0x1C])
    fea = list(h[0x1C:0x20])
    paid = i16(0x7E)
    tot[g] = tot.get(g, 0) + paid
    print("g%d %-5s %s t%02x f84=%08x hos=%s fear=%s paid=%d dem=%d int=%d loy=%d sk=%s" % (
        g, lst, obj, ty, u32(0x84), hos, fea, paid, i16(0x9A), h[0x80], h[0x9C], list(h[0xAC:0xB6])))
print("sum paid", tot)
