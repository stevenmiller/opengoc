# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 35 N6: week-processing step 8, the goods ledgers (`GoodsLedger_reset` 0x41FA10 + `GoodsLedger_recalc_capacity`
0x41A1D0 on game +0x84A4 + 0x8C g, gangs 0..3 in turn as `WeekProcess_update` 0x7669D0 runs them), on a loaded save
in the emulator (EmuMarker.java). Golden for crates/sim/tests/run35_ledgers.rs (sim::goods_ledger).

    python -I tools/ledgercase.py spec [extra] > l.spec      (extra: the synthetic cases, for Week 25.011)
    tools\emustream.ps1 -Proj 14 -Out l.out -ScriptDir <frozen scripts> re\original "re\extract\state\Saved Games_<save>.bin" l.spec Y<doors.bin> trig
    python -I tools/ledgercase.py golden l.out > crates/sim/tests/run35_ledgers/<save>.txt

Cases: "g<i>" = reset + recalc of gang i alone; "all" = gangs 0..3 in turn (the real step 8). After each case: the
seed, every ledger's +0x0C count and +0x20..+0x88 (26 dwords), each delivery item (chain of the ledger's list:
vehicle game id +0x80, flags, amount, from, to) with its vehicle (position +4, +0x48..+0x63, +0x12C, drive plan kind
[+0x13C], way-point count +0x114 and the first way-point), and the tiles of the gang lists +0x1FC / +0x1DC / +0x23C
(x, y and +0x38..+0x77). Chains read through a null node read address 0 (zeros) and are cut at the first null.
"""
import re
import sys

NODES = 80      # delivery items per ledger read
TILES = 64      # tiles per gang list read


def chain(head, n):
    """Expressions of the first n list nodes whose head pointer is at `head` (node {item, next})."""
    out, node = [], head + "*"
    for _ in range(n):
        out.append(node)
        node = node + "+4*"
    return out


def reads(out):
    out.append("read #9008e4 4")
    for g in range(4):
        led = "g+%x" % (0x84A4 + 0x8C * g)
        out.append("read %s+c 4" % led)
        out.append("read %s+20 104" % led)
        for k, node in enumerate(chain(led, NODES)):
            out.append("read %s 4" % node)                 # node pointer (0 = end)
            it = node + "*"
            out.append("read %s+4 9" % it)                  # flags, amount, from, to
            v = it + "*"
            out.append("read %s+80 4" % v)
            out.append("read %s+4 6" % v)
            out.append("read %s+48 28" % v)
            out.append("read %s+12c 6" % v)
            out.append("read %s+13c*+0 1" % v)
            out.append("read %s+114 4" % v)
            out.append("read %s+118*+0 12" % v)
        gang = "g+%x*" % (0x1FC + 4 * g)
        for lst in (0x1FC, 0x1DC, 0x23C):
            for node in chain("%s+%x" % (gang, lst), TILES):
                out.append("read %s 4" % node)
                t = node + "*"
                out.append("read %s+4 2" % t)
                out.append("read %s+38 64" % t)


# Synthetic cases on Week 25.011 (all four gangs, as "all"): tile writes (x, y, offset, size, value) before the call,
# to reach the counterfeit passes, the proportional shares and the printers (gang 0 owns no type-2 business).
EXTRA = {
    "cf_prop": [(181, 81, 0x68, 2, 3000)],
    "cf_fill": [(181, 81, 0x68, 2, 20000), (191, 76, 0x68, 2, 20000)],
    "liq_prop": [(192, 57, 0x68, 2, 500), (192, 62, 0x68, 2, 300), (192, 67, 0x68, 2, 200)],
    "printer": [(77, 77, 0x54, 1, 2), (77, 77, 0x6C, 2, 5000)],
    "printer_fill": [(77, 77, 0x54, 1, 2), (77, 77, 0x6C, 2, 30000), (181, 81, 0x68, 2, 900)],
}


def all_case(out, name, writes=()):
    out.append("case %s" % name)
    for k, (x, y, off, size, val) in enumerate(writes):
        out += ["tile t%d %d %d" % (k, x, y), "w $t%d+%x %x %d" % (k, off, val, size)]
    for g in range(3):
        led = "g+%x" % (0x84A4 + 0x8C * g)
        out += ["pre 41fa10 %s g+%x*" % (led, 0x1FC + 4 * g), "pre 41a1d0 %s" % led]
    out += ["pre 41fa10 g+%x g+%x*" % (0x84A4 + 0x8C * 3, 0x1FC + 12), "func 41a1d0", "this g+%x" % (0x84A4 + 0x8C * 3)]
    reads(out)
    out.append("end")


def spec(extra=False):
    out = []
    for g in range(4):
        out += ["case g%d" % g, "func 41a1d0", "this g+%x" % (0x84A4 + 0x8C * g),
                "pre 41fa10 g+%x g+%x*" % (0x84A4 + 0x8C * g, 0x1FC + 4 * g)]
        reads(out)
        out.append("end")
    all_case(out, "all")
    if extra:
        for name, writes in EXTRA.items():
            all_case(out, name, writes)
    return "\n".join(out) + "\n"


def golden(path):
    """Compact lines per case: "case <name> <draws> <seed>", "ledger <g> <count> <26 dwords hex>", "item <g> <k> <flags>
    <amount> <from x> <from y> <to x> <to y> <vehicle id> <pos 6> <+0x48 28> <+0x12C 6> <plan kind> <way-points>
    <first way-point 12>" and "tile <g> <list> <k> <x> <y> <+0x38..+0x77>" (hex), each chain cut at its first null node."""
    out, r, name = [], {}, None

    def flush():
        if name is None:
            return
        out.insert(len(out) - len(EXTRA.get(name, ())), "case %s %s %s" % (name, r["draws"], r["#9008e4"][::-1].hex()))
        for g in range(4):
            led = "g+%x" % (0x84A4 + 0x8C * g)
            vals = r[led + "+20"]
            out.append("ledger %d %d %s" % (g, int.from_bytes(r[led + "+c"], "little"),
                                            " ".join("%x" % int.from_bytes(vals[4 * i:4 * i + 4], "little") for i in range(26))))
            for k, node in enumerate(chain(led, NODES)):
                if int.from_bytes(r[node], "little") == 0:
                    break
                it, v = node + "*", node + "**"
                b = r[it + "+4"]
                out.append("item %d %d %x %d %d %d %d %d %x %s %s %s %d %d %s" % (
                    g, k, int.from_bytes(b[0:4], "little"), b[4], b[5], b[6], b[7], b[8],
                    int.from_bytes(r[v + "+80"], "little"), r[v + "+4"].hex(), r[v + "+48"].hex(), r[v + "+12c"].hex(),
                    r[v + "+13c*+0"][0], int.from_bytes(r[v + "+114"], "little"), r[v + "+118*+0"].hex()))
            gang = "g+%x*" % (0x1FC + 4 * g)
            for lst in (0x1FC, 0x1DC, 0x23C):
                for k, node in enumerate(chain("%s+%x" % (gang, lst), TILES)):
                    if int.from_bytes(r[node], "little") == 0:
                        break
                    t = node + "*"
                    xy = r[t + "+4"]
                    out.append("tile %d %x %d %d %d %s" % (g, lst, k, xy[0], xy[1], r[t + "+38"].hex()))

    for line in open(path, encoding="ascii", errors="replace"):
        line = line.strip()
        m = re.match(r"case (\S+) ok=\S+ .*draws=(\d+)", line)
        if m:
            flush()
            r, name = {"draws": m.group(2)}, m.group(1)
            for x, y, off, size, val in EXTRA.get(name, ()):
                out.append("write %d %d %x %d %d" % (x, y, off, size, val))
            continue
        m = re.match(r"read (\S+) = ((?:\d+ ?)+)$", line)
        if m:
            r[m.group(1)] = bytes(int(x) for x in m.group(2).split())
    flush()
    return "\n".join(out) + "\n"


if __name__ == "__main__":
    if sys.argv[1] == "spec":
        sys.stdout.write(spec(len(sys.argv) > 2 and sys.argv[2] == "extra"))
    else:
        sys.stdout.write(golden(sys.argv[2]))
