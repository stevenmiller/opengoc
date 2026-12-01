# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the positions the police business steps give the people they renew (run 18,
crates/sim/tests/run18_police_pos.rs): guards 0x575330 as a set-up call, patrols 0x575F40 measured, on a real save
(the same set-up as tools/run16_patrols_cases.py). Reads after: the station `+0xEE8` (8 bytes), the last POOL entries
of the pool `+0x1B8` from its tail (0x90 bytes of each person), and of every guard detective of `+0x118` from its head
the first 0x90 bytes plus its squad list `+0x98` (16 bytes, count at +0xC).

    python -I tools/run18_police_pos.py spec crates/sim/tests/run18_police_pos/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 6 EmuSteps.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> fast Y<doors.bin> > emu.txt
    python -I tools/run18_police_pos.py golden emu.txt > crates/sim/tests/run18_police_pos/golden.txt

Case line: NAME police=<game id> seed=<hex> pool=<n> guards=<n> [orders=<first guard index with a new order>]:
for those guards the head order of the queue `+0x7C` (id +4/+6, time +8, flags +0xC, type +0x10, pos +0x14) is read too.
Run 19 (patrol order 0xE): `want=<list>.<record>:<n>,...` sets the wanted count `+4` of police item records (list
`+0xBD8 + 0x20 * list`, node +0 record, +4 next) before both calls (each record's first 0x30 bytes are read before);
`patrols=<first>:<n>` reads patrol detectives first..first+n of `+0x138` after: 0x90 bytes, the head order of the
queue `+0x7C` (0x70 bytes) and its grid `+0x28` data (160 bytes, 40 x 32 blocks).
Run 20: `serial=1` reads the order counter global 0x79D59C (2 bytes) before both calls (`pre`) and after them
(the last read). Case `cases_guard.txt`: `want=` on kind-1 (guard) records with no officers, so 0x575330 really
creates guard detectives (with `orders=` their type-1 orders).
"""
import codecs
import sys


def spec(path):
    out = ["limit 900"]
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        p = line.split()
        kv = dict(a.split("=", 1) for a in p[1:])
        head = ["let g g", "let p @%s" % kv["police"], "let q $p-48"]
        pre = []
        for a in filter(None, kv.get("want", "").split(",")):
            lr, n = a.split(":")
            li, ri = (int(v) for v in lr.split("."))
            rec = "$q+%x*" % (0xBD8 + 0x20 * li) + "+4*" * ri + "*"
            pre += ["readpre %s 48" % rec, "w %s+4 %x 4" % (rec, int(n))]
        if kv.get("serial"):
            pre.append("readpre #79d59c 2")
        rd = ["read $q+ee8 8"]
        for i in range(int(kv["pool"])):
            rd.append("read $q+1bc*" + "+8*" * i + "* 144")
        for i in range(int(kv["guards"])):
            node = "$q+118*" + "+4*" * i
            rd.append("read %s* 144" % node)
            rd.append("read %s*+98 16" % node)
            if i >= int(kv.get("orders", kv["guards"])):  # new guards: the queue head order +0x7C (0x40 bytes)
                rd.append("read %s*+7c* 64" % node)
        if "patrols" in kv:
            first, n = (int(v) for v in kv["patrols"].split(":"))
            for i in range(first, first + n):
                node = "$q+138*" + "+4*" * i
                rd += ["read %s* 144" % node, "read %s*+7c* 112" % node, "read %s*+7c*+28* 160" % node]
        if kv.get("serial"):
            rd.append("read #79d59c 2")
        out += ["case " + p[0]] + head + pre + ["pre 575330 $q", "func 575f40", "this $q", "seed %s" % kv["seed"]] + rd + ["end"]
    return "\n".join(out)


def golden(path):
    raw = open(path, "rb").read()  # PowerShell 5.1 `>` writes UTF-16
    text = raw.decode("utf-16" if raw[:2] == codecs.BOM_UTF16_LE or raw[1:2] == bytes(1) else "utf-8", errors="replace")
    return "\n".join(l.strip() for l in text.splitlines() if l.strip().startswith(("case ", "read ", "pre ", "error ")))


if __name__ == "__main__":
    print(spec(sys.argv[2]) if sys.argv[1] == "spec" else golden(sys.argv[2]))
