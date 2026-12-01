# SPDX-License-Identifier: GPL-3.0-or-later
r"""Driver for the week-boundary chain: unpacks one copied save, runs the original's weekly turn N times in the
Ghidra p-code emulator with a save after each week (spec from tools/week_chain_spec.py) and leaves the checkpoints,
the spec and the log in a work folder outside the repository. The port's side and the field-by-field comparison are
private harnesses (docs/week-diff-triage.md "Week-boundary chain"): pass the commands with `--port-cmd` and
`--compare-cmd` to have them run here too, or run them yourself on the checkpoints.

    python -I tools/week_chain.py --save "<copied save>" --work D:\scratch\chain --weeks 4 \
        --game-dir "<install>" --ghidra C:\Tools\ghidra_12.1.4_PUBLIC --project D:\scratch\gproj

Options as the other oracles: `--ticks 24000` for the full player loop, `--kind end` for Week_end alone, `--gangs`,
and `--proj-name` for the analysed project's file name. The install path is converted to its 8.3 short path for Ghidra.
The save is
read from `--save-dir` when given (the copies), else from the install's "Saved Games"; nothing in the game folder is
written. `--redo` runs again even when the checkpoints exist. `--script EmuWeekSaveLoop.java --ticks 24000 --weeks 3` is the
ticked multi-week loop; put that script (tools/oracle) next to the author's Emu*.java files, which it needs
(`-scriptPath` is one directory).
"""
import argparse
import os
import re
import subprocess
import sys

TOOLS = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(TOOLS)
sys.path.insert(0, TOOLS)
import week_chain_spec  # noqa: E402


def run(cmd, log, env=None, cwd=ROOT):
    with open(log, "w", newline="\r\n") as f:
        p = subprocess.run(cmd, cwd=cwd, env=env, stdout=f, stderr=subprocess.STDOUT, text=True)
    return p.returncode


def short_path(path):
    """Return the Windows 8.3 path Ghidra's batch launcher accepts without drive mapping."""
    if os.name != "nt":
        return path.replace("\\", "/")
    import ctypes
    get_short_path = ctypes.windll.kernel32.GetShortPathNameW
    get_short_path.argtypes = [ctypes.c_wchar_p, ctypes.c_wchar_p, ctypes.c_uint]
    get_short_path.restype = ctypes.c_uint
    size = get_short_path(path, None, 0)
    if not size:
        raise OSError("could not get 8.3 short path for the game directory")
    buf = ctypes.create_unicode_buffer(size)
    if not get_short_path(path, buf, size):
        raise OSError("could not get 8.3 short path for the game directory")
    return buf.value.replace("\\", "/")


def loader_seed(log):
    txt = open(log, errors="replace").read()
    m = re.search(r"loader: (true|false) seed=(-?\d+)", txt)
    return (m.group(1) == "true", int(m.group(2)) & 0xFFFFFFFF) if m else (None, None)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--save", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--weeks", type=int, default=4)
    ap.add_argument("--ticks", type=int, default=0)
    ap.add_argument("--gangs", type=int, default=4)
    ap.add_argument("--kind", choices=["proc", "end"], default="proc")
    ap.add_argument("--save-dir", default="")
    ap.add_argument("--game-dir", required=True)
    ap.add_argument("--ghidra", required=True)
    ap.add_argument("--jdk21", default=os.environ.get("JAVA_HOME", ""))
    ap.add_argument("--project", required=True, help="a COPY of the analysed project folder")
    ap.add_argument("--proj-name", default="analysis")
    ap.add_argument("--script", default="EmuWeekSave.java",
                    help="EmuWeekSave.java, or EmuWeekSaveLoop.java (tools/oracle) when --ticks runs several weeks: "
                         "the author's gamesave stops the case, the loop copy lets Game_save return so ticks follow")
    ap.add_argument("--clip", default="", help="a copied save whose unpacked container carries the clip chunk")
    ap.add_argument("--doors", default="", help="doors.bin (tools/run14_doors.rs dump_doors_bin); skipped when empty")
    ap.add_argument("--redo", action="store_true")
    a = ap.parse_args(argv)
    os.makedirs(a.work, exist_ok=True)
    short = re.sub(r"[^A-Za-z0-9]", "", a.save).lower()
    container = os.path.join(a.work, short + ".bin")
    box = os.path.join(a.work, short + "_chain%d" % a.weeks + ("_t%d" % a.ticks if a.ticks else "") + ".bin")
    spec = os.path.join(a.work, short + "_chain%d%s.spec" % (a.weeks, "_t%d" % a.ticks if a.ticks else ""))
    log = os.path.join(a.work, short + "_chain%d%s.out" % (a.weeks, "_t%d" % a.ticks if a.ticks else ""))
    # 1. the save as an unpacked container (the emulator reads containers)
    if a.redo or not os.path.exists(container):
        rc = run(["cargo", "run", "--release", "-q", "-p", "formats", "--example", "unpack_save", "--",
                  os.path.join(a.save_dir or os.path.join(a.game_dir, "Saved Games"), a.save), container],
                 os.path.join(a.work, short + "_unpack.log"))
        if rc:
            print("unpack failed: " + os.path.join(a.work, short + "_unpack.log"))
            return 1
    # 2. the spec
    with open(spec, "w", newline="\n") as f:
        f.write(week_chain_spec.spec(a.work, a.weeks, a.ticks, a.gangs, a.kind))
    # 3. the emulator (analyzeHeadless, EmuWeekSave.java), using the install's 8.3 short path
    if a.redo or not os.path.exists(box):
        env = dict(os.environ)
        if a.jdk21:
            env["JAVA_HOME"] = a.jdk21
        env["JAVA_TOOL_OPTIONS"] = (env.get("JAVA_TOOL_OPTIONS", "") + " -XX:-DontCompileHugeMethods").strip()
        extra = [x for x in (["Y" + a.doors] if a.doors else []) + ["trig"] + (["grids"] if a.ticks else []) if x]
        program_name = env.get("OPENGOC_GHIDRA_PROGRAM")
        if not program_name:
            raise SystemExit("Set OPENGOC_GHIDRA_PROGRAM to the selected analysis executable name.")
        cmd = [os.path.join(a.ghidra, "support", "analyzeHeadless.bat"), a.project, a.proj_name, "-process",
               program_name, "-noanalysis", "-readOnly", "-scriptPath", os.path.join(ROOT, "tools", "ghidra_scripts"),
               "-postScript", a.script, short_path(a.game_dir), container, spec] + extra
        rc = run(cmd, log, env=env)
        if rc:
            print("emulator run failed (rc %d): %s" % (rc, log))
            return 1
    ok, seed = loader_seed(log)
    saves = len(re.findall(r"gamesave .* reached=true", open(log, errors="replace").read()))
    print("load ok=%s seed=0x%08x saves=%d/%d" % (ok, seed or 0, saves, a.weeks))
    print("checkpoints: " + ", ".join(os.path.join(a.work, "w%d.bin" % w) for w in range(1, a.weeks + 1)))
    print("log: " + log)
    return 0 if ok and saves == a.weeks else 2


if __name__ == "__main__":
    sys.exit(main())
