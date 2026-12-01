# SPDX-License-Identifier: GPL-3.0-or-later
"""Golden cases for Tram08_tick 0x621020 (helper polcar): fabricated tram + game queues in the emulator, Vehicle_tick
0x611300 stubbed out. Usage: python -I tools/tramcase.py [-Proj N]   prints one line per case:
  name | tram +4 | +8 | +0x4A | +0x6C/+0x70 | +0xE | +0x10 | wp count | head node (8 bytes) | queue heads before/after
The Rust side is crates/sim/src/tick/tram.rs tests (constants copied from this output)."""
import os, subprocess, sys, tempfile, re

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PROJ = sys.argv[sys.argv.index("-Proj") + 1] if "-Proj" in sys.argv else "5"
T = 0x20000000
G = 0x21000000
LISTS = [0x2E0, 0x300, 0x3F0, 0x410]  # game offsets of the four queues of line 0


def w(a, v, s):
    return f"W{a:x}:{v:x}:{s}"


def case(name, heading, x, y, sub, wp_kind, wp_dir, queue, qlist):
    """queue: list of (node index -> tram address); qlist: which of the 4 lists holds them."""
    a = [w(0x7C0024, G, 4), w(T + 4, x & 0xFFFF, 2), w(T + 6, y & 0xFFFF, 2), w(T + 8, sub[0], 1), w(T + 9, sub[1], 1),
         w(T + 0x4A, heading, 1), w(T + 0x120, T + 0x1000, 4), w(T + 0x1000, 4, 1), w(T + 0x184, 0, 1),
         w(T + 0x114, 1, 4), w(T + 0x118, T + 0x2000, 4), w(T + 0x11C, T + 0x2000, 4), w(T + 0x2000, wp_kind, 1),
         w(T + 0x200A, wp_dir[0] & 0xFF, 1), w(T + 0x200B, wp_dir[1] & 0xFF, 1),
         w(0x7A5920, T + 0x3000, 4), w(T + 0x3010, 0, 4), "611300:0:0"]
    # queue: nodes at G+0x2000+0x10*i
    base = G + LISTS[qlist]
    nodes = [G + 0x2000 + 0x10 * i for i in range(len(queue))]
    for i, (n, tr) in enumerate(zip(nodes, queue)):
        a += [w(n, tr, 4), w(n + 4, nodes[i + 1] if i + 1 < len(nodes) else 0, 4), w(n + 8, nodes[i - 1] if i else 0, 4)]
    if nodes:
        a += [w(base, nodes[0], 4), w(base + 4, nodes[-1], 4), w(base + 8, nodes[0], 4), w(base + 0xC, len(nodes), 4), w(base + 0x1C, 1, 4)]
    # other trams ahead: queue entries other than T get a fake tram at 0x20010000 + 0x1000 * i with x, y in the case
    r = [f"R{T+4:x}:4", f"R{T+8:x}:2", f"R{T+0x4A:x}:1", f"R{T+0x6C:x}:8", f"R{T+0xE:x}:1", f"R{T+0x10:x}:1",
         f"R{T+0x114:x}:4", f"R{T+0x3000:x}:8", f"R{T+0x3008:x}:4"]
    for l in LISTS:
        r += [f"R{G+l:x}:8", f"R{G+l+0xC:x}:4"]
    return name, a, r


def run(name, a, r, pre=()):
    out = os.path.join(tempfile.gettempdir(), "tramcase.tsv")
    cmd = ["powershell", "-ExecutionPolicy", "Bypass", "-File", os.path.join(ROOT, "tools", "ghidra.ps1"), "-Proj", PROJ,
           "EmuCall.java", "621020", os.path.join(ROOT, "re", "original"), out, f"@{T:x}"] + list(pre) + a + r
    p = subprocess.run(cmd, capture_output=True, text=True, cwd=ROOT)
    vals = re.findall(r"^R ([0-9a-f]+) = (-?\d+)", p.stdout, re.M)
    print(name, [(a_, int(v)) for a_, v in vals], flush=True)


def main():
    # turns: the tram is the only one in its queue
    for name, h, x, y, sub, ql in [("turn0", 0, 22, -1, (72, 48), 0), ("turn1", 1, 200, 52, (48, 72), 2),
                                   ("turn2", 2, 67, 160, (24, 48), 1), ("turn3", 3, -1, 137, (24, 48), 3)]:
        n, a, r = case(name, h, x, y, sub, 3, (0, 0), [T], ql)
        run(n, a, r)
    # entry wait: heading 0 tram at (22, 160), way-point kind 0 pointing up; the tram ahead at y = 140 / 100
    for name, ay in [("wait140", 140), ("wait100", 100)]:
        n, a, r = case(name, 0, 22, 160, (72, 48), 0, (0, -1), [T + 0x10000, T], 0)
        a += [w(T + 0x10004, 22, 2), w(T + 0x10006, ay, 2), w(T + 0xE, 0x55, 1)]
        run(n, a, r)


main()
