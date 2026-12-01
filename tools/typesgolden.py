# SPDX-License-Identifier: GPL-3.0-or-later
# Usage: python tools/typesgolden.py <EmuWeek V dump .tsv> crates/sim/tests/run26_types/w25_classes.tsv (run 26 piece E)
# emulator V dump -> sorted "type id count" of every loaded object of a class with a type byte
import sys, collections
VT = {0x780118:0x0F,0x7803c0:0x10,0x77f530:0x11,0x782360:0x12,0x77e000:0x13,0x77fd68:0x14,0x77e6f8:0x15,0x77f400:0x16,
      0x77e5b8:0x18,0x781e58:0x19,0x77ec80:0x1A,0x782568:0x1B,0x77ef60:0x1C,0x781878:0x1D,0x781428:0x1E,0x77e848:0x1F,
      0x781748:0x23,0x780d28:0x24,0x780930:0x08,0x77f858:0x09,0x7821f0:0x0A,0x780728:0x0C,0x780560:0x0D}
GARAGE = {0x77ef30:0x20,0x77fd50:0x21,0x77f3c8:0x22}
c = collections.Counter()
for l in open(sys.argv[1]):
    if l.startswith('#'): continue
    r = l.rstrip('\n').split('\t'); vt = int(r[4],16); ty = int(r[5],16)
    if vt in VT:
        assert ty == VT[vt], l
        c[(ty, int(r[7] if ty < 0x0F else r[6], 16))] += 1
    elif vt in GARAGE:
        assert int(r[9],16) == GARAGE[vt], l
        c[(GARAGE[vt], int(r[10],16))] += 1
with open(sys.argv[2], 'w', newline='\n') as f:
    f.write("# Week 25.011 loaded in the emulator (EmuWeek V, run 26): type, id (hex), number of objects\n")
    for (t, i), n in sorted(c.items()):
        f.write(f"{t:x}\t{i:x}\t{n}\n")
print(sum(c.values()), len(c))
