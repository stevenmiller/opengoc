# SPDX-License-Identifier: GPL-3.0-or-later
"""Field layouts of the polymorphic object lists in save chunks, from an EmuLoad log.

    python -I tools/objchunk.py <emu log> <unpacked save .bin> <chunk> <type-read caller hex> [count-read caller hex]

A chunk like 5 is: u32 count, then per object a type byte (read by the loader at <type-read caller>) and the
object's own fields (read by its class's load method). This splits the read log at every type-byte read, reads the
type value from the save, and prints per type: how many objects, the allocation site of the object (= its class),
and the field list "size@offset" (offset inside the object; "S" = a temporary, "A<site>+off" = a sub-object).
Types whose objects do not all have the same layout are marked VARIES and show the shortest and longest.
"""
import struct
import sys


def chunks_of(path):
    d = open(path, "rb").read()
    n = struct.unpack_from("<I", d)[0]
    p, out = 4, {}
    for _ in range(n):
        cid, size = d[p], struct.unpack_from("<I", d, p + 5)[0]
        out[cid] = d[p + 9:p + 9 + size]
        p += 9 + size
    return out


def main():
    log, binf, chunk, type_caller = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4].lower()
    data = chunks_of(binf)[int(chunk)]
    allocs = {}
    for line in open(log + ".allocs.tsv"):
        f = line.rstrip("\n").split("\t")
        if f[0] != "id":
            allocs[f[0]] = f[3]
    objects = []  # [type, [(off_in_chunk, size, alloc_id, alloc_off, caller)]]
    for line in open(log):
        f = line.rstrip("\n").split("\t")
        if f[0] != chunk:
            continue
        off, size, alloc, aoff, caller = int(f[1]), int(f[2]), f[4], f[5], f[6].lower()
        if caller == type_caller:
            objects.append([data[off], []])
        elif objects:
            objects[-1][1].append((off, size, alloc, aoff, caller))
    by_type = {}
    for t, reads in objects:
        if not reads:
            by_type.setdefault(t, []).append(("-", ()))
            continue
        main_alloc = reads[0][2]
        site = allocs.get(main_alloc, "?")
        fields = []
        for _, size, alloc, aoff, caller in reads:
            if alloc == main_alloc:
                fields.append("%d@%s" % (size, aoff))
            elif alloc in ("-", "FAIL"):
                fields.append("%d@S" % size)
            else:
                fields.append("%d@A%s+%s" % (size, allocs.get(alloc, "?"), aoff))
        by_type.setdefault(t, []).append((site, tuple(fields)))
    print("chunk %s: %d objects" % (chunk, len(objects)))
    for t in sorted(by_type):
        objs = by_type[t]
        sites = sorted(set(s for s, _ in objs))
        layouts = sorted(set(f for _, f in objs), key=len)
        tag = "" if len(layouts) == 1 else "  VARIES (%d layouts)" % len(layouts)
        print("\ntype 0x%02x: %d objects, alloc site %s%s" % (t, len(objs), ",".join(sites), tag))
        print("  " + " ".join(layouts[0]))
        if len(layouts) > 1:
            print("  longest: " + " ".join(layouts[-1]))


if __name__ == "__main__":
    main()
