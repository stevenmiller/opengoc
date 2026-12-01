# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 34 J: goldens and comparisons for the week processing (tools/week2case.py runs, tests/run34_week2.rs).

    python -I tools/week2golden.py golden <emu.out> <out.txt>
        the golden file: the "Q" probe lines (pc id seed) from the first diplomacy 0x6DD950 on (gang-object pcs with
        id 0), the "plans" lines and "seed <hex>" (the case's seed after the last call)
    python -I tools/week2golden.py q <emu.out> <rust.txt> [pcs,hex] [start pc hex] [nth]
        first difference of the Q probe sequences (rust.txt: `run34_week2::print_processing` output, "Q pc id seed")
    python -I tools/week2golden.py jobs <emu.out> <rust.txt>
        first differing job order list (emulator "J"/"jo" lines of the "O6e78a0" probe vs the Rust notes)
    python -I tools/week2golden.py grids <emu.out> <rust.txt>
        the block-order grids ("G6753b0" probe vs the Rust "G" notes)
    python -I tools/week2golden.py draws <from seed hex> <to seed hex>
        number of game rand() draws between two seeds
"""
import re
import sys

PCS = {0x6DD950, 0x6D4690, 0x677DE0, 0x48F860, 0x4917D0, 0x48FF60, 0x496310, 0x6DBFE0, 0x6D6390, 0x6D87A0, 0x49C1A0, 0x49CA80}
GANG = {0x6DD950, 0x6D4690, 0x677DE0, 0x6DBFE0, 0x6D6390, 0x6DF710, 0x6D6860, 0x6D6070}


def golden(emu, dst):
    out, started, seed = [], False, None
    for ln in open(emu, errors="replace"):
        t = ln.split()
        if not t:
            continue
        if t[0] == "Q":
            pc = int(t[1], 16)
            started |= pc == 0x6DD950
            if started and pc in PCS:
                out.append("Q %x %x %s" % (pc, 0 if pc in GANG else int(t[3], 16), t[4]))
        elif t[0] == "case" and "seed=" in ln:
            seed = re.search(r"seed=([0-9a-f]+)", ln).group(1)
        elif t[0] == "plans":
            out.append(ln.rstrip("\n"))
    out.append("seed %s" % seed)
    open(dst, "w", newline="\n").write("\n".join(out) + "\n")
    print(len(out), "lines")


def qlist(path, emu):
    v = []
    for ln in open(path, errors="replace"):
        t = ln.split()
        if not t or t[0] != "Q":
            continue
        pc, gid, seed = (t[1], t[3], t[4]) if emu else (t[1], t[2], t[3])
        p = int(pc, 16)
        v.append((p, 0 if p in GANG else int(gid, 16), int(seed, 16)))
    return v


def qcmp(emu, rust, pcs=None, start=None, nth=1):
    e, r = qlist(emu, True), qlist(rust, False)
    if pcs:
        e = [x for x in e if x[0] in pcs]
        r = [x for x in r if x[0] in pcs]
    if start is not None:
        def cut(v):
            n = 0
            for i, x in enumerate(v):
                if x[0] == start:
                    n += 1
                    if n == nth:
                        return v[i:]
            return []
        e, r = cut(e), cut(r)
    i = 0
    while i < min(len(e), len(r)) and e[i] == r[i]:
        i += 1
    print("emu %d rust %d equal prefix %d" % (len(e), len(r), i))
    f = lambda x: "%x %x %08x" % x
    for k in range(max(0, i - 4), min(max(len(e), len(r)), i + 4)):
        a = f(e[k]) if k < len(e) else "-"
        b = f(r[k]) if k < len(r) else "-"
        print("%4d %s %-26s | %s" % (k, "  " if a == b else "!!", a, b))


def jlists(path, emu):
    lists = []
    for ln in open(path, errors="replace"):
        ln = ln.rstrip("\n")
        if ln.startswith("J "):
            t = ln.split()
            lists.append([" ".join([t[0]] + t[2:] if emu else t)])
        elif ln.startswith("jo ") and lists:
            lists[-1].append(re.sub(r" raw=\S*", "", ln))
    return lists


def jcmp(emu, rust):
    e, r = jlists(emu, True), jlists(rust, False)
    print("emu lists %d rust lists %d" % (len(e), len(r)))
    for i in range(max(len(e), len(r))):
        a = e[i] if i < len(e) else []
        b = r[i] if i < len(r) else []
        if a != b:
            print("list %d differs" % i)
            for k in range(max(len(a), len(b))):
                x = a[k] if k < len(a) else "-"
                y = b[k] if k < len(b) else "-"
                print("  %s E %s" % ("  " if x == y else "!!", x))
                if x != y:
                    print("     R %s" % y)
            return
    print("all equal")


def gcmp(emu, rust):
    e = [re.sub(r"^G \S+ seed=\S+ ", "G ", l.rstrip("\n")) for l in open(emu, errors="replace") if l.startswith("G ")]
    r = [l.rstrip("\n") for l in open(rust, errors="replace") if l.startswith("G ")]
    print("emu grids %d rust grids %d" % (len(e), len(r)))
    for i, (a, b) in enumerate(zip(e, r)):
        if a != b:
            ea = set(a.split(":")[2].split(";")) - {""}
            rb = set(b.split(":")[2].split(";")) - {""}
            print(i, "E", a[:100])
            print(i, "R", b[:100])
            print("   only E", sorted(ea - rb)[:20])
            print("   only R", sorted(rb - ea)[:20])
            return
    print("equal" if len(e) == len(r) else "prefix equal")


def draws(a, b, mx=10_000_000):
    a, b, n = int(a, 16), int(b, 16), 0
    while a != b and n < mx:
        a = (a * 214013 + 2531011) & 0xFFFFFFFF
        n += 1
    print(n if a == b else "not within %d" % mx)


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[0] == "golden":
        golden(a[1], a[2])
    elif a[0] == "q":
        pcs = {int(x, 16) for x in a[3].split(",")} if len(a) > 3 and a[3] else None
        start = int(a[4], 16) if len(a) > 4 else None
        qcmp(a[1], a[2], pcs, start, int(a[5]) if len(a) > 5 else 1)
    elif a[0] == "jobs":
        jcmp(a[1], a[2])
    elif a[0] == "grids":
        gcmp(a[1], a[2])
    elif a[0] == "draws":
        draws(a[1], a[2])
