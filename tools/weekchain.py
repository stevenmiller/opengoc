# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 35 K4: the played-week chain (re/notes/run35_k4_handover.md, crates/sim/tests/run35_chain.rs).

Repeats K3's week-by-week recipe without a helper per week. For each week:
  1. the port plays the week: `chain_play` loads the kept file of the week before with the emulator's loader seed of
     its golden, runs its week end and processing, ticks the next week and writes re/extract/state/<to>.{bin,sav};
  2. the emulator (EmuMarker, tools/week3case.py spec with the police lists) runs `Week_end` + the processing of
     <to>.bin; `week3case.golden` turns the output into a golden, headed "kept <to> min_sites <n>";
  3. `chain_compare` checks the port against it (draws, serials, police lists, human / AI turns, plans);
  4. when equal, the golden is kept as crates/sim/tests/run35_chain/<tag>_<week>.txt and the next week starts from
     the port's file <to> with the golden's "step 0" seed. A difference stops the chain (the cargo output says where).

    python -I tools/weekchain.py --tag week25 --save "Week 25.011" --from "6:Week 25.011" --seed f004b005 \
        --week 5 --count 4 --gangs 4 --min-sites 9 --frozen <dir> [--proj 12] [--work <dir>] [--prefix r35k4_p]

--frozen: a frozen tools/ghidra_scripts copy (git archive + run35_k2_emumarker.patch; the pc53 patch is in HEAD), so
other helpers' edits of Emu*.java cannot reach the chain. One JVM per --proj (chains sharing one retry). Files under --work (spec, emulator
output, golden, logs) stay out of git. `--redo` re-runs steps whose outputs exist; by default a week whose emulator
output is complete is not emulated again (so a stopped chain resumes after a port fix).
"""
import argparse
import os
import re
import shutil
import subprocess
import sys

TOOLS = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(TOOLS)
sys.path.insert(0, TOOLS)
import week3case  # noqa: E402


def waitslot():
    """Wait while WEEKCHAIN_SLOTS (default 6) or more java / cargo processes run (shared heavy-job budget)."""
    import time
    limit = int(os.environ.get("WEEKCHAIN_SLOTS", "6"))
    while True:
        out = subprocess.run(["tasklist"], capture_output=True, text=True).stdout.splitlines()
        if sum(1 for ln in out if re.match(r"(?i)(java|cargo)\.exe", ln)) < limit:
            return
        time.sleep(60)


def cargo(test, env, log, target_dir):
    waitslot()
    cmd = ["cargo", "test", "--release", "-q", "-p", "sim", "--test", "run35_chain"]
    if target_dir:
        cmd += ["--target-dir", target_dir]
    cmd += ["--", "--ignored", "--exact", test, "--nocapture"]
    e = dict(os.environ)
    e.update(env)
    e.setdefault("CARGO_BUILD_JOBS", "4")
    with open(log, "w") as f:
        r = subprocess.run(cmd, cwd=ROOT, env=e, stdout=f, stderr=subprocess.STDOUT)
    return r.returncode


def emulate(state_stem, gangs, work, frozen, proj, redo):
    spec = os.path.join(work, state_stem + ".spec")
    out = os.path.join(work, state_stem + ".emu")
    if not redo and os.path.exists(out) and done(out):
        return out
    with open(spec, "w", newline="\n") as f:
        f.write(week3case.spec(gangs, list(range(1, gangs)), None, True) + "\n")
    args = ["re\\original", "re\\extract\\state\\%s.bin" % state_stem, spec, "Yre\\notes\\doors_r20.bin", "trig"]
    while True:
        emustream(proj, out, frozen, args + week3case.args().split())
        # another chain holds ghidra_proj<proj> (one JVM per project): wait and retry
        if "Unable to lock project" not in open(out, errors="replace").read():
            return out
        import time
        time.sleep(30)


def emustream(proj, out, script_dir, script_args):
    """tools/emustream.ps1 without PowerShell: EmuMarker.java headless on ghidra_proj<proj> (read-only), the
    script's printed lines streamed to `out`."""
    waitslot()
    headless = os.path.join(os.environ["LOCALAPPDATA"], "Programs", "ghidra_12.1.4_PUBLIC", "support", "analyzeHeadless.bat")
    e = dict(os.environ)
    opts = e.get("JAVA_TOOL_OPTIONS", "")
    if "DontCompileHugeMethods" not in opts:
        e["JAVA_TOOL_OPTIONS"] = (opts + " -XX:-DontCompileHugeMethods").strip()
    project_name = e.get("OPENGOC_GHIDRA_PROJECT")
    program_name = e.get("OPENGOC_GHIDRA_PROGRAM")
    if not project_name or not program_name:
        raise RuntimeError("Set OPENGOC_GHIDRA_PROJECT and OPENGOC_GHIDRA_PROGRAM.")
    cmd = [headless, os.path.join(ROOT, "ghidra_proj%d" % proj), project_name, "-process", program_name, "-noanalysis",
           "-readOnly", "-scriptPath", script_dir, "-postScript", "EmuMarker.java"] + script_args
    pat = re.compile(r"EmuMarker\.java> (.*?)(\s+\(GhidraScript\))?\s*$")
    with open(out, "w", newline="\r\n") as f:
        p = subprocess.Popen(cmd, cwd=ROOT, env=e, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
        for ln in p.stdout:
            m = pat.search(ln)
            if m:
                f.write(m.group(1) + "\n")
            elif "ERROR" in ln or "Exception" in ln:
                f.write(ln.rstrip("\n") + "\n")
            f.flush()
        p.wait()


def done(out):
    """The case ran to its end: the last read (the serial) after the plans."""
    try:
        txt = open(out, errors="replace").read()
    except OSError:
        return False
    return "read #79d59c" in txt and "seed=" in txt


def tail(path, n=25):
    with open(path, errors="replace") as f:
        lines = f.readlines()
    keep = [ln for ln in lines if "panicked" in ln or "left:" in ln or "right:" in ln or ": emu " in ln or "seed" in ln]
    return "".join((keep or lines)[-n:])


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--tag", required=True, help="golden name: run35_chain/<tag>_<week>.txt")
    ap.add_argument("--save", required=True, help="the save's name (kept stems end with it)")
    ap.add_argument("--from", dest="src", required=True, help="kept stem (or k:save) of the week before")
    ap.add_argument("--seed", required=True, help="hex, 'step 0' of the golden of --from")
    ap.add_argument("--week", type=int, required=True, help="number of the first played week made here")
    ap.add_argument("--count", type=int, default=1)
    ap.add_argument("--gangs", type=int, default=4)
    ap.add_argument("--min-sites", type=int, default=8)
    ap.add_argument("--frozen", required=True, help="frozen tools/ghidra_scripts directory")
    ap.add_argument("--proj", type=int, default=12)
    ap.add_argument("--work", default=os.path.join(ROOT, "chainwork"))
    ap.add_argument("--prefix", default="r35k4_p")
    ap.add_argument("--target-dir", default="")
    ap.add_argument("--redo", action="store_true")
    a = ap.parse_args()
    os.makedirs(a.work, exist_ok=True)
    gold_dir = os.path.join(ROOT, "crates", "sim", "tests", "run35_chain")
    os.makedirs(gold_dir, exist_ok=True)
    src, seed = a.src, a.seed
    for week in range(a.week, a.week + a.count):
        to = "%s%d_%s" % (a.prefix, week, a.save)
        bin_ = os.path.join(ROOT, "re", "extract", "state", to + ".bin")
        log = os.path.join(a.work, to + ".play.log")
        if a.redo or not os.path.exists(bin_):
            print("week %d: port plays %s (seed %s) -> %s" % (week, src, seed, to), flush=True)
            if cargo("chain_play", {"CHAIN_FROM": src, "CHAIN_SEED": seed, "CHAIN_TO": to}, log, a.target_dir):
                print("chain_play failed:\n" + tail(log))
                return 1
        print("week %d: emulator on %s" % (week, to), flush=True)
        out = emulate(to, a.gangs, a.work, a.frozen, a.proj, a.redo)
        if not done(out):
            print("emulator run incomplete: " + out)
            return 1
        raw = os.path.join(a.work, to + ".golden.tmp")
        week3case.golden(out, raw)
        gold = os.path.join(a.work, to + ".txt")
        with open(gold, "w", newline="\n") as f:
            f.write("kept %s min_sites %d\nfrom %s seed %s\n" % (to, a.min_sites, src, seed))
            # the "ids" lines without the emulator's object address (K3's goldens strip it too)
            f.write(re.sub(r" obj=\S+", "", open(raw).read()))
        os.remove(raw)
        step0 = next(ln.split()[2] for ln in open(gold) if ln.startswith("step 0 "))
        log = os.path.join(a.work, to + ".cmp.log")
        rc = cargo("chain_compare", {"CHAIN_GOLDEN": gold}, log, a.target_dir)
        keep = os.path.join(gold_dir, "%s_%d.txt" % (a.tag, week))
        if rc:
            print("week %d: DIFFERENT (golden %s, log %s):\n%s" % (week, gold, log, tail(log)))
            print("resume after a fix: --from \"%s\" --seed %s --week %d" % (src, seed, week))
            return 2
        shutil.copyfile(gold, keep)
        print("week %d: equal, kept %s; next --from \"%s\" --seed %s" % (week, keep, to, step0), flush=True)
        src, seed = to, step0
    return 0


if __name__ == "__main__":
    sys.exit(main())
