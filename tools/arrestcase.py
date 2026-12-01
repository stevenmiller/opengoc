# SPDX-License-Identifier: GPL-3.0-or-later
r"""Emulator oracle for the arrest / escort chain (run 28 piece A, re/notes/run27_arrest_handover.md) on the real save
"Week 25.011" (crates/sim/tests/run28_arrest_golden.rs).

    python -I tools/arrestcase.py spec crates/sim/tests/run28_arrest/cases.txt > <spec>
    tools\ghidra.ps1 -Proj 14 EmuMarker.java re\original "re\extract\state\Saved Games_Week 25.011.bin" <spec> Yre\notes\doors_r20.bin trig > emu.txt
    python -I tools/arrestcase.py golden emu.txt > crates/sim/tests/run28_arrest/golden.txt
(run 32 E: the lc_* / f_* cases ran with "grids" after "trig" (tools/tickdrawcase.py: the router's static bit grids;
without them the emulated vehicle router finds other routes), only those cases, their golden blocks appended.)

Case line: NAME seed=<hex> show=<id,...> then steps separated by " ; "; the last one is measured, the others are set-up
calls ("pre": their draws are not counted but the seed runs on, so the final seed checks the whole chain). Steps (ids
are game ids, hex):
  ord who=<id> ty=<hex> fl=<hex>   a new order (Order_ctor 0x568670 at ORDER + 0x100 k) of that type / flag word as his
                                   current order +0x54 (no call)
  sq who=<id> ids=<id,...>         hoods appended to his +0x114 (List_append_unique 0x435ED0)
  arr det=<id> at=x,y,sx,sy        Detective_arrest_at_tile 0x748C20 (this = det, arg = the position)
  esc det=<id>                     Detective_escort_step 0x746950
  fol det=<id>                     0x747EC0: the prisoner +0xBC follows
  nocar det=<id>                   +0xB8 = 0 (no call)
  ph det=<id> p=<n>                phase bits 10..14 of his order's flag word = n (no call)
  st who=<id> s=<n>                +0x150 bits 2..3 = n (no call)
  nobiz who=<id>                   +0x150 bit 0 cleared (he runs no business; no call)
  mv who=<id> at=x,y,sx,sy         his position +4..+9 (no call; the tile lists are not changed)
  step who=<id> fn=<hex>           an order step function on him (e.g. 4cb0c0 Order_wait_step)
  fbi ldr=<id> at=x,y,sx,sy [pris=<id>]  Fbi_arrest_at_tile 0x585CB0; pris: his +0xB8 first (no call)
  pev who=<id> e=<i>               perpetrator 0 of police event i (police +0xB0 list) = who (no call)
  pl who=<id> at=x,y,sx,sy         his current order's place +0x14 (no call)
  raid det=<id>                    Detective_raid_step 0x7477D0 (this = det)
  wb who=<id> off=<hex> v=<hex>    one byte of him (no call; the Rust test knows +0xC4 weapon, +0x80 intelligence)
  tg who=<id> t=<id>               his current order's target +0x1C = t (no call)
  ch det=<id>                      the chase step 0x747B30 (detective) 
  tt who=<id>                      Gangster_tail_tick 0x5DE910 (detective / leader / gangster tail goal)
  ht who=<id>                      Hood_tail_tick 0x5DE7D0 (officer / plain hood tail goal)
  gd who=<id>                      Gangster_die 0x4C7700 (run 30 E: his business stops)
  fire who=<id>                    the gangster's slot +0x90 0x4E25C0 (set on fire; his business stops)
  fesc ldr=<id>                    FBI leader's escort step 0x583DC0 (run 30 E)
  fnocar ldr=<id>                  the leader's car +0xB4 = 0 (no call)
  fsq ldr=<id> ids=<id,...>        agents appended to the leader's squad +0x94 (List_append_unique 0x435ED0)
  sp who=<id> at=x,y,sx,sy         Civilian_set_pos 0x5D1E50 (vt +4 of gangsters / lieutenants / plain hoods): the
                                   position with the tile lists (run 31 B; "mv" leaves them, so searches miss him)
  lk who=<id> off=<hex> t=<id>     a link of him = t (no call; run 31 B: the Rust test knows +0xBC, +0x88)
  gcar det=<id> car=<id>           the detective's car +0xB8 = that vehicle (no call; run 31 B: another
                                   detective's car, which keeps it too)
  cnt who=<id> v=<n>               his current order's +0x20 (the tail count) = n (no call; run 32 E: a tail
                                   tick with a count >= 1 takes the close branch: phase 4, slot +0xEC)
  fch ldr=<id>                     the FBI leader's chase step 0x584C30 (run 32 E)
  fcar ldr=<id> car=<id>           the FBI leader's car +0xB4 = that vehicle (no call; run 32 E, as gcar)
  gph who=<id> p=<n>               phase +0xC of the first goal of his head (tail) goal's own list +0xC = n (no call)
Run 32 B: EmuMarker loads the real sprite tables (people +0x858, vehicles +0x940) and runs the static constructors
(route grids), so the old options anim=1 (fake animation table) and vz=1 (no door offsets) are gone. Options msg=<id,...>: a gangster's message stack +0x158 (count +0x15C, the newest record's code); f4c=<id,...>: the
message code +0x4C of a person of another class (0x5A40C0); o20=<id,...> (run 31 B): his current order's +0x20 (the
tail count the leader keeps: messages 2 / 5); hg=<id,...> (run 31 B): his head goal's flags +0x18, phase +0x1C and
place +0x10 (x, y) (the order's goal list +0x54: head +0x5C); vz=1 (run 31 B, Rust test only): the emulator's
vehicle sprite table (game +0x940) is zero, so the Rust test drops its door offsets too (car doors at the car).
A shown id "x:<id>" (run 31 B) is written as "@<id>": the Rust test takes his newest retired copy (the id lookup
0x664E30 finds the old plain hood of a hood just made a gangster, gd_biz_sq).
Reads: the order-id counter 0x79D59C, the marker serial 0x79D000, the police custody count (+0xB8 list, count
+0xC; the id lookup of police 10b4 / FBI 1245 returns their civilian part at +0x48), the FBI custody count (+0xF8) and,
for each shown person, "who" (EmuMarker.java: the "p" line; an officer also his squad +0x98).
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import animtable  # noqa: E402

ORDER = 0x30001000
CELL = 0x30000800
POS = 0x30000400


def parse(line):
    name, rest = line.split(None, 1)
    opts = {}
    while rest.split(None, 1)[0].split("=")[0] in ("seed", "show", "msg", "f4c", "o20", "hg"):
        o, rest = rest.split(None, 1)
        k, v = o.split("=")
        opts[k] = v
    out = []
    for s in rest.split(";"):
        p = s.split()
        out.append((p[0], dict(a.split("=", 1) for a in p[1:])))
    return name, opts, out


def pos_bytes(v):
    x, y, sx, sy = (int(a) for a in v.split(","))
    return x.to_bytes(2, "little").hex() + y.to_bytes(2, "little").hex() + bytes([sx, sy]).hex()


def ev(i):
    return "@10b4+b0*" + "+4*" * i + "*"


def spec(path):
    out = ["limit 600"]
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, opts, steps = parse(line)
        out += ["case " + name, "readpre #79d59c 4", "readpre #79d000 4"]
        if "anim" in opts:
            # run 30 E: someone walks; the fake people animation table at game +0x858 (tools/animtable.py)
            out += animtable.spec_lines("g")
        if "seed" in opts:
            out.append("seed " + opts["seed"])
        for k, (f, kv) in enumerate(steps):
            last = k + 1 == len(steps)
            call = None
            if f == "ord":
                o = ORDER + 0x100 * k
                out += ["pre 568670 #%x" % o, "w #%x %s 1" % (o + 0x10, kv["ty"]), "w #%x %s 2" % (o + 0xC, kv["fl"]),
                        "w @%s+54 #%x 4" % (kv["who"], o)]
            elif f == "sq":
                for i, h in enumerate(kv["ids"].split(",")):
                    c = CELL + 0x10 * (k * 16 + i)
                    out += ["w #%x @%s 4" % (c, h), "pre 435ed0 @%s+114 #%x" % (kv["who"], c)]
            elif f == "arr":
                p = POS + 0x10 * k
                out.append("fill #%x %s" % (p, pos_bytes(kv["at"])))
                call = ("748c20", "@" + kv["det"], ["#%x" % p])
            elif f == "esc":
                call = ("746950", "@" + kv["det"], [])
            elif f == "fol":
                call = ("747ec0", "@" + kv["det"], [])
            elif f == "nocar":
                out.append("w @%s+b8 0 4" % kv["det"])
            elif f == "ph":
                out.append("wm @%s+54*+c ffff83ff %x" % (kv["det"], int(kv["p"]) << 10))
            elif f == "mv":
                out.append("fill @%s+4 %s" % (kv["who"], pos_bytes(kv["at"])))
            elif f == "nobiz":
                out.append("wm @%s+150 fffffffe 0" % kv["who"])
            elif f == "st":
                out.append("wm @%s+150 fffffff3 %x" % (kv["who"], int(kv["s"]) << 2))
            elif f == "step":
                call = (kv["fn"], "@" + kv["who"], [])
            elif f == "fbi":
                p = POS + 0x10 * k
                out.append("fill #%x %s" % (p, pos_bytes(kv["at"])))
                if "pris" in kv:
                    out.append("w @%s+b8 @%s 4" % (kv["ldr"], kv["pris"]))
                call = ("585cb0", "@" + kv["ldr"], ["#%x" % p])
            elif f == "pl":
                out.append("fill @%s+54*+14 %s" % (kv["who"], pos_bytes(kv["at"])))
            elif f == "wb":
                out.append("w @%s+%s %s 1" % (kv["who"], kv["off"], kv["v"]))
            elif f == "tg":
                out.append("w @%s+54*+1c @%s 4" % (kv["who"], kv["t"]))
            elif f == "ch":
                call = ("747b30", "@" + kv["det"], [])
            elif f == "tt":
                call = ("5de910", "@" + kv["who"], [])
            elif f == "ht":
                call = ("5de7d0", "@" + kv["who"], [])
            elif f == "gd":
                call = ("4c7700", "@" + kv["who"], [])
            elif f == "fire":
                call = ("4e25c0", "@" + kv["who"], [])
            elif f == "fesc":
                call = ("583dc0", "@" + kv["ldr"], [])
            elif f == "fnocar":
                out.append("w @%s+b4 0 4" % kv["ldr"])
            elif f == "fsq":
                for i, h in enumerate(kv["ids"].split(",")):
                    c = CELL + 0x10 * (k * 16 + i)
                    out += ["w #%x @%s 4" % (c, h), "pre 435ed0 @%s+94 #%x" % (kv["ldr"], c)]
            elif f == "sp":
                p = POS + 0x10 * k
                out.append("fill #%x %s" % (p, pos_bytes(kv["at"])))
                call = ("5d1e50", "@" + kv["who"], ["#%x" % p])
            elif f == "lk":
                out.append("w @%s+%s @%s 4" % (kv["who"], kv["off"], kv["t"]))
            elif f == "gcar":
                out.append("w @%s+b8 @%s 4" % (kv["det"], kv["car"]))
            elif f == "cnt":
                out.append("w @%s+54*+20 %s 4" % (kv["who"], kv["v"]))
            elif f == "fcar":
                out.append("w @%s+b4 @%s 4" % (kv["ldr"], kv["car"]))
            elif f == "fch":
                call = ("584c30", "@" + kv["ldr"], [])
            elif f == "gph":
                out.append("w @%s+54*+5c*+c*+8*+c %s 1" % (kv["who"], kv["p"]))
            elif f == "raid":
                call = ("7477d0", "@" + kv["det"], [])
            elif f == "pev":
                out.append("w %s+10* @%s 4" % (ev(int(kv["e"])), kv["who"]))
            else:
                raise SystemExit("unknown step " + f)
            if call is None:
                if last:
                    raise SystemExit(name + ": the last step must call")
                continue
            fn, this, args = call
            if not last:
                out.append(" ".join(["pre", fn, this] + args))
            else:
                out += ["func " + fn, "this " + this] + ["arg " + a for a in args]
        out += ["read #79d59c 4", "read #79d000 4", "read @10b4+7c 4", "read @1245+bc 4"]
        for s in opts.get("msg", "").split(","):
            if s:
                out += ["read @%s+15c 4" % s, "read @%s+158**+4 4" % s]
        for s in opts.get("f4c", "").split(","):
            if s:
                out.append("read @%s+4c 4" % s)
        for s in opts.get("o20", "").split(","):
            if s:
                out.append("read @%s+54*+20 4" % s)
        for s in opts.get("hg", "").split(","):
            if s:
                out += ["read @%s+54*+5c*+18 4" % s, "read @%s+54*+5c*+1c 4" % s, "read @%s+54*+5c*+10 4" % s]
        for i, s in enumerate(opts.get("show", "").split(",")):
            if s:
                out.append("who %d @%s" % (i, s.split(":")[-1]))
        out.append("end")
    return "\n".join(out)


def golden(path):
    out = []
    raw = open(path, "rb").read()  # PowerShell 5.1 `>` writes UTF-16
    text = raw.decode("utf-16" if raw[:2] == b"\xff\xfe" or raw[1:2] == bytes(1) else "utf-8", errors="replace")
    for line in text.splitlines():
        line = line.strip()
        if line.startswith(("case ", "read ", "pre ", "p ", "error ", "pre-call")):
            out.append(line)
    return "\n".join(out)


if __name__ == "__main__":
    if sys.argv[1] == "spec":
        print(spec(sys.argv[2]))
    elif sys.argv[1] == "golden":
        print(golden(sys.argv[2]))
