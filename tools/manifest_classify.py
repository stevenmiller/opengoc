# SPDX-License-Identifier: GPL-3.0-or-later
r"""Routine manifest (docs/routine-manifest.md): classify every routine the original ran in the emulated week(s) by what the
port has for it.

    python -I tools/manifest_classify.py <repo root> <funcs.tsv> <out table.tsv> <label>=<cov.tsv> [<label>=<cov.tsv> ...]

Inputs (the tables are private, they hold the original's function names; never commit them):
  funcs.tsv  every function of the analysed project: "<entry hex>\t<size in addresses>\t<fn|thunk|ext>\t<name>"
             (tools/ghidra_scripts/ListFuncs.java is a 10-line script that writes it; see the doc)
  cov.tsv    "<entry hex>\t<calls>\t<name>" per emulated run (tools/ghidra_scripts/CovWeekSave.java, env COV_OUT)
Output: the table "<entry>\t<calls per run ...>\t<total>\t<class>" and a summary on stdout (counts only).

Classes (see the doc for the wording):
  d   library / glue: entry >= LIB_START (0x769000: the import jump stubs and the C runtime; the exe has one code section)
  a1  named in crates/*/src AND the entry routine of a golden that was re-run on this machine (RERUN below)
  a2  named in crates/*/src AND mentioned (6-digit hex, 0x prefix) in crates/*/tests/**/*.rs or tools/*.py (a test or a
      case generator exists; whether it can run here depends on the saves it needs)
  b   named in crates/*/src only
  c1  not named by its entry, but an address inside the routine's body (entry < a < entry + size) is named in the port
  c2  nothing in the port names it
"named" = the entry address appears as 0x + 6 hex digits (any case) in a .rs file under crates/*/src (also the
`#[cfg(test)]` modules inside src; they are not told apart).
"""
import os
import re
import sys

LIB_START = 0x769000
# entries of the goldens re-run on this machine: plancases / electioncases (tools/pe_emu.py reproduces their committed
# goldens), run20_courts (staff, remove, convict), run35_fbi_leader (+ run53b dead): the `func` of each case spec
RERUN = {0x4917D0, 0x492E80, 0x4BC040, 0x4BCCC0, 0x663080, 0x484CF0, 0x580360}
HEX = re.compile(r"0x([0-9A-Fa-f]{6})\b")


def scan(root, pred, exts):
    seen = set()
    for d, dirs, fs in os.walk(root):
        dirs[:] = [x for x in dirs if x not in ("target", ".git", "re", "node_modules")]
        for f in fs:
            p = os.path.join(d, f)
            if f.endswith(exts) and pred(p):
                for m in HEX.finditer(open(p, encoding="utf-8", errors="replace").read()):
                    seen.add(int(m.group(1), 16))
    return seen


def main():
    root, funcs_p, out_p = sys.argv[1:4]
    runs = [a.split("=", 1) for a in sys.argv[4:]]
    sep = os.sep
    src = scan(os.path.join(root, "crates"), lambda p: f"{sep}src{sep}" in p, (".rs",))
    tst = scan(os.path.join(root, "crates"), lambda p: f"{sep}tests{sep}" in p, (".rs",))
    tst |= scan(os.path.join(root, "tools"), lambda p: os.path.dirname(p).endswith("tools"), (".py",))
    funcs = {}
    for l in open(funcs_p):
        a, n, k, nm = l.rstrip("\n").split("\t")
        funcs[int(a, 16)] = (int(n), k)
    srt = sorted(src)
    import bisect

    def interior(a, size):
        i = bisect.bisect_right(srt, a)
        return i < len(srt) and srt[i] < a + size

    calls = {}
    for label, path in runs:
        for l in open(path):
            a, n = l.split("\t")[:2]
            calls.setdefault(int(a, 16), {})[label] = int(n)
    labels = [r[0] for r in runs]

    def klass(a):
        if a >= LIB_START:
            return "d"
        if a in src:
            return "a1" if a in RERUN else ("a2" if a in tst else "b")
        return "c1" if interior(a, funcs.get(a, (1, ""))[0]) else "c2"

    rows = []
    for a, per in calls.items():
        rows.append((a, per, sum(per.values()), klass(a)))
    rows.sort(key=lambda r: -r[2])
    with open(out_p, "w") as w:
        for a, per, tot, k in rows:
            w.write("%x\t%s\t%d\t%s\n" % (a, "\t".join(str(per.get(l, 0)) for l in labels), tot, k))

    def summary(title, group):
        """Routines called in the runs of `group` (a list of labels), weighted by the calls made in those runs."""
        rs = [(r[0], sum(r[1].get(l, 0) for l in group), r[3]) for r in rows]
        rs = [r for r in rs if r[1] > 0]
        tc = sum(r[1] for r in rs)
        print(f"== {title}: {len(rs)} routines, {tc} calls")
        for k in ("a1", "a2", "b", "c1", "c2", "d"):
            kr = [r for r in rs if r[2] == k]
            kc = sum(r[1] for r in kr)
            print(f"   {k:3} routines {len(kr):5} ({100 * len(kr) / max(len(rs), 1):5.1f} %)  calls {kc:12} ({100 * kc / max(tc, 1):5.1f} %)")
        nl = [r for r in rs if r[2] != "d"]
        nc = sum(r[1] for r in nl)
        named = [r for r in nl if r[2] in ("a1", "a2", "b")]
        print(f"   non-library: routines {len(nl)}, named {len(named)} ({100 * len(named) / max(len(nl), 1):.1f} %), calls {nc}, named calls {sum(r[1] for r in named)} ({100 * sum(r[1] for r in named) / max(nc, 1):.1f} %)")

    print(f"named addresses in crates/*/src: {len(src)}; in tests / tools: {len(tst)}; functions in the project: {len(funcs)}")
    summary("all runs together", labels)
    ticks = [l for l in labels if l.startswith("tick")]
    weekly = [l for l in labels if not l.startswith("tick")]
    if ticks and weekly:
        summary("week boundary runs (" + ", ".join(weekly) + ")", weekly)
        summary("tick runs (" + ", ".join(ticks) + ")", ticks)
    for l in labels:
        summary(l, [l])
    # the same with calls of each run counted for itself
    print("== 30 most called class c (c1 + c2) routines, all runs together (entry, calls, class)")
    for a, per, tot, k in [r for r in rows if r[3] in ("c1", "c2")][:30]:
        print(f"   0x{a:06X} {tot:10} {k}")
    print("== non-library routines with no call count above 1 in any run:", sum(1 for r in rows if r[3] != "d" and r[2] <= 1))


if __name__ == "__main__":
    main()
