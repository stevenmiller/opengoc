#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Headless balance playtest (stage 5 steps 6 to 8, docs/status/stage5-step6.md to stage5-step8.md).

Runs the port without a window for N weeks (default 12) from a new city and from two scenarios, several seeds each,
and reports per start the cash of the player gang (gang 0) and of the AI gangs, hood counts, businesses owned, arrests
and the week's business bankruptcies. It runs the game against the install the way the game does and writes only
under `--out`; nothing it prints or writes is committed.

    python tools/playtest.py --game <game.exe> --game-exe <the install's own executable> --out <dir> \
        --label inst                                   # install-only data: the reference
    python tools/playtest.py ... --label pack --pack <asset pack dir> --against inst
    python tools/playtest.py ... --label generated --pack <asset pack dir> --independent \
        --starts Scene3 --pack-scenario Harbour.dat --against inst

A run is one start with one seed: a new city takes `--new-city SEED`, a scenario takes `--rng-seed SEED` (the game's
random generator restarted at SEED after the load; the same seed gives the same game). `--seeds N` runs N seeds from `--first-seed` (default 1,
so seeds 1 to 5); a different `--first-seed` gives a hold-out set the rule was not tuned on. `--all-ai` puts the player's gang under the AI as well, otherwise it plays no turns (an idle player).
With `--pack --independent` the start is the independent mode of docs/status/stage5-step2.md with the install
allowance `*`, a mixed start. Choose `--starts city1` or pair one install key with a pack file as above. Finished runs are kept: a second call with the same `--label` reuses the files unless
`--force`.

The criteria are relative to the install (owner's decisions of stage 5 steps 7 and 8). For each start, with n seeds on
each side and k = ceil(0.8 n) (4 of 5):

  survive  every gang that survives the 12 weeks (alive at week 12, game not over earlier) in at least k seeds on the
           install must also survive in at least k seeds on the pack; this includes the player's gang (gang 0);
  median   the median of the AI gangs' cash over the last five weeks (weeks 8 to 12 of 12) and of their businesses owned
           over the same weeks must each be within 0.5 to 2 times the install's median (an install median of 0 or
           below needs a pack median of 0 or below). Stage 5 step 11 replaced the week-12 cash alone (a median of about
           15 numbers, which moved by a factor of two between rule changes that differ only in a count, such as the
           number of storey sequences of the location set) by this window: the unit is one gang in one week, every gang
           alive in that week counts, so a half has about 75 cells instead of 15 and one lucky or unlucky week no longer
           decides, and the business count is a second, steadier view of the same economy (docs/status/stage5-step11.md).
           The week-12 cash median is still printed (not judged). The idle player's cash is reported (it is a few dozen
           dollars, too small for a ratio) but not judged.

With 10 seeds (`--seeds 10`) the judgement is made on seeds 1 to 5 (the tuning half, the seeds a rule may be tuned
on) and on seeds 6 to 10 (the hold-out half) separately, and a start passes only when both halves pass.
`--against LABEL` judges `--label` against the runs of LABEL; exit code 0 when every start passes. The old absolute
per-week table (one seed, criteria collapse / explode) is still `--weekly`.
"""
import argparse
import concurrent.futures
import os
import pathlib
import subprocess
import sys

STARTS = ["Scene1", "Scene3", "city1"]
SCENARIOS = {"Scene1": "Scene1.dat", "Scene3": "Scene3.dat"}
WEEK_TICKS = 24000
COLLAPSE = 0.25
EXPLODE = 10.0
MEDIAN_LOW, MEDIAN_HIGH = 0.5, 2.0
WINDOW = 5  # the judged weeks: the last WINDOW weeks of the run (8 to 12 of 12)


def game_args(name, seed, pack_scenario=None):
    """The game's arguments of one start with one seed."""
    if name == "city1":
        return ["--new-city", str(seed)]
    return ["--new", pack_scenario or SCENARIOS[name], "--rng-seed", str(seed)]


def run_path(out, label, name, seed):
    return pathlib.Path(out) / f"{label}_{name}_s{seed}.tsv"


def run_start(args, label, name, seed):
    out = pathlib.Path(args.out)
    tsv = run_path(out, label, name, seed)
    if tsv.exists() and not args.force:
        return name, seed, tsv, 0
    env = dict(os.environ)
    if args.pack:
        env["OPENGOC_ASSET_PACK"] = str(args.pack)
        if args.independent:
            env["OPENGOC_ASSET_MODE"] = "independent"
            env["OPENGOC_ASSET_INSTALL_ALLOW"] = "*"
    stem = tsv.with_suffix("")
    cmd = [args.game, "--game-exe", args.game_exe] + game_args(name, seed, args.pack_scenario) + [
        "--ticks", str(args.weeks * WEEK_TICKS), "--week-stats", str(tsv), "--stats-label", stem.name,
        "--save-out", str(stem) + ".sav"]
    if args.ai_expansion:
        cmd.extend(["--ai-expansion", args.ai_expansion])
    if args.detectives:
        cmd.extend(["--detectives", args.detectives])
    if args.all_ai:
        cmd.append("--all-ai")
    r = subprocess.run(cmd, env=env, capture_output=True, text=True, errors="replace")
    pathlib.Path(str(stem) + ".log").write_text(r.stdout + r.stderr, encoding="utf-8")
    if r.returncode != 0 and tsv.exists():
        tsv.unlink()
    return name, seed, tsv, r.returncode


def load(tsv):
    rows, tail = [], []
    for line in pathlib.Path(tsv).read_text(encoding="utf-8").splitlines():
        if line.startswith("#"):
            tail.append(line)
        elif line.startswith("start\t"):
            header = line.split("\t")
        else:
            rows.append(dict(zip(header, line.split("\t"))))
    return rows, tail


def summarise(name, tsv):
    """Prints the per-week table of one start and returns its list of problems."""
    rows, tail = load(tsv)
    weeks = sorted({int(r["week"]) for r in rows})
    problems = list(tail)
    print(f"\n== {name} ({weeks[-1]} weeks)")
    print("week | player cash | AI cash min / avg / max | hoods player / AI avg | owned player / AI avg | arrested all | bankruptcies | gangs alive")
    first = {}
    for wk in weeks:
        rs = [r for r in rows if int(r["week"]) == wk]
        pl = [r for r in rs if r["role"] == "player"]
        ai = [r for r in rs if r["role"] == "ai"]
        num = lambda rr, k: [int(r[k]) for r in rr]
        avg = lambda v: sum(v) // len(v) if v else 0
        for r in rs:
            if wk == 0:
                first[r["gang"]] = int(r["cash"])
            if wk > 0 and int(r["cash"]) < 0:
                problems.append(f"week {wk}: gang {r['gang']} has negative cash {r['cash']}")
        alive = sum(int(r["alive"]) for r in rs)
        ac = num(ai, "cash")
        print(f"{wk:4} | {sum(num(pl, 'cash')):11} | {min(ac, default=0):8} / {avg(ac):8} / {max(ac, default=0):8} | "
              f"{sum(num(pl, 'hoods')):3} / {avg(num(ai, 'hoods')):3} | {sum(num(pl, 'owned')):4} / {avg(num(ai, 'owned')):4} | "
              f"{sum(num(rs, 'arrested')):3} | {int(rs[0]['bankruptcies']):3} | {alive}")
    last = [r for r in rows if int(r["week"]) == weeks[-1]]
    for r in last:
        start = first.get(r["gang"], 0)
        end = int(r["cash"])
        if not int(r["alive"]):
            problems.append(f"gang {r['gang']} ({r['role']}) is not alive after week {weeks[-1]}")
        if r["role"] == "ai" and start > 0:
            if end < COLLAPSE * start:
                problems.append(f"gang {r['gang']} ({r['role']}) collapsed: {start} -> {end}")
            if end > EXPLODE * start:
                problems.append(f"gang {r['gang']} ({r['role']}) exploded: {start} -> {end}")
        if r["role"] == "player" and start > 0 and (end < COLLAPSE * start or end > EXPLODE * start):
            print(f"note: the player gang (idle unless --all-ai) went {start} -> {end}; not judged")
    for p in problems:
        print("PROBLEM:", p)
    print(f"{name}: {'PASS' if not problems else 'FAIL'}")
    return problems


def start_cash(tsv):
    """Gang 0's cash at week 0 of one run."""
    rows, _ = load(tsv)
    return next(int(r["cash"]) for r in rows if int(r["week"]) == 0 and int(r["gang"]) == 0)


def final_state(tsv, weeks):
    """(survived, {gang: cash}) of one run: it survived when week `weeks` was reached with every gang listed there
    alive and no game over earlier; cash is the week-`weeks` cash of each gang (the last week reached if it ended)."""
    rows, tail = load(tsv)
    last = max(int(r["week"]) for r in rows)
    cash = {int(r["gang"]): int(r["cash"]) for r in rows if int(r["week"]) == last}
    alive = {int(r["gang"]): bool(int(r["alive"])) and last >= weeks for r in rows if int(r["week"]) == last}
    return alive, cash


def window_cells(tsv, weeks):
    """The (cash, businesses owned) of every AI gang alive in each of the last WINDOW weeks of one run."""
    rows, _ = load(tsv)
    first = max(1, weeks - WINDOW + 1)
    return [(int(r["cash"]), int(r["owned"])) for r in rows
            if r["role"] == "ai" and int(r["alive"]) and first <= int(r["week"]) <= weeks]


def median(values):
    v = sorted(values)
    n = len(v)
    return (v[n // 2] + v[(n - 1) // 2]) / 2 if n else 0


def ratio_ok(inst, pack):
    if inst <= 0:
        return pack <= 0
    return MEDIAN_LOW <= pack / inst <= MEDIAN_HIGH


def judge(args, runs_inst, runs_pack, starts, seeds):
    """Prints the per-start medians and survival table; returns the list of problems. With 10 seeds the first and the
    last five are judged separately (tuning and hold-out) and both must pass."""
    if len(seeds) == 10:
        problems = []
        for label, half in (("tuning seeds", seeds[:5]), ("hold-out seeds", seeds[5:])):
            print(f"\n== {label} {half[0]} to {half[-1]}")
            problems += [f"{label}: {x}" for x in judge_set(args, runs_inst, runs_pack, starts, half)]
        return problems
    return judge_set(args, runs_inst, runs_pack, starts, seeds)


def judge_set(args, runs_inst, runs_pack, starts, seeds):
    k = -(-4 * len(seeds) // 5)  # ceil(0.8 n)
    problems = []
    print(f"\nrelative judgement: {len(seeds)} seeds per start and side, survive = at least {k}; medians of the last {WINDOW} weeks")
    print(f"start | gang 0 start cash | gang 0 cash install / pack (not judged) | AI cash median, weeks {max(1, args.weeks - WINDOW + 1)} to {args.weeks}, install / pack (ratio) | "
          "AI businesses owned median, same weeks | AI cash median at the last week (not judged) | survivals per gang install | pack | verdict")
    for name in starts:
        inst = {s: final_state(runs_inst[(name, s)], args.weeks) for s in seeds}
        pack = {s: final_state(runs_pack[(name, s)], args.weeks) for s in seeds}
        gangs = sorted({g for a, _ in inst.values() for g in a})
        surv = lambda runs, g: sum(1 for a, _ in runs.values() if a.get(g, False))
        si, sp = {g: surv(inst, g) for g in gangs}, {g: surv(pack, g) for g in gangs}
        bad = []
        for g in gangs:
            if si[g] >= k and sp[g] < k:
                bad.append(f"gang {g} survives on the install in {si[g]} of {len(seeds)} seeds but on the pack in {sp[g]}")
        p0i = median([c.get(0, 0) for _, c in inst.values()])
        p0p = median([c.get(0, 0) for _, c in pack.values()])
        aii = median([v for _, c in inst.values() for g, v in c.items() if g != 0])
        aip = median([v for _, c in pack.values() for g, v in c.items() if g != 0])
        ci = [x for sd in seeds for x in window_cells(runs_inst[(name, sd)], args.weeks)]
        cp = [x for sd in seeds for x in window_cells(runs_pack[(name, sd)], args.weeks)]
        wi, wp = median([c for c, _ in ci]), median([c for c, _ in cp])
        oi, op = median([o for _, o in ci]), median([o for _, o in cp])
        rr = lambda a, b: f"{b / a:.2f}" if a > 0 else "n/a"
        w0 = max(1, args.weeks - WINDOW + 1)
        if not ratio_ok(wi, wp):
            bad.append(f"AI median cash {wp:.0f} against {wi:.0f} on the install (weeks {w0} to {args.weeks}) is outside {MEDIAN_LOW} to {MEDIAN_HIGH} times")
        if not ratio_ok(oi, op):
            bad.append(f"AI median businesses owned {op:.0f} against {oi:.0f} on the install (weeks {w0} to {args.weeks}) is outside {MEDIAN_LOW} to {MEDIAN_HIGH} times")
        print(f"{name} | {start_cash(runs_inst[(name, seeds[0])])} | {p0i:.0f} / {p0p:.0f} | {wi:.0f} / {wp:.0f} ({rr(wi, wp)}) | "
              f"{oi:.0f} / {op:.0f} ({rr(oi, op)}) | week {args.weeks}: {aii:.0f} / {aip:.0f} ({rr(aii, aip)}) | "
              f"{' '.join(str(si[g]) for g in gangs)} | {' '.join(str(sp[g]) for g in gangs)} | {'PASS' if not bad else 'FAIL'}")
        for b in bad:
            print(f"  PROBLEM: {b}")
            problems.append(f"{name}: {b}")
    return problems


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--game", required=True, help="the game executable (this tree's build)")
    ap.add_argument("--game-exe", required=True, help="the install's own executable, for --game-exe")
    ap.add_argument("--out", required=True)
    ap.add_argument("--pack", help="asset pack directory (without it: install-only)")
    ap.add_argument("--independent", action="store_true")
    ap.add_argument("--pack-scenario", help="pack title or filename for one --starts scenario; keep its install key for --against")
    ap.add_argument("--ai-expansion", choices=("slow", "normal", "fast"))
    ap.add_argument("--detectives", choices=("40", "60", "80"))
    ap.add_argument("--all-ai", action="store_true")
    ap.add_argument("--weeks", type=int, default=12)
    ap.add_argument("--seeds", type=int, default=5, help="N seeds (default 5)")
    ap.add_argument("--first-seed", type=int, default=1, help="the first seed (default 1: seeds 1 to N); another range is a hold-out")
    ap.add_argument("--jobs", type=int, default=8)
    ap.add_argument("--label", default="run")
    ap.add_argument("--against", help="judge this label against the runs of another label (the install-only reference)")
    ap.add_argument("--force", action="store_true", help="run again even when the files of a run exist")
    ap.add_argument("--weekly", action="store_true", help="print the absolute per-week table of every run")
    ap.add_argument("--starts", default="", help="comma list of " + ", ".join(STARTS) + " (default: all)")
    args = ap.parse_args()
    pathlib.Path(args.out).mkdir(parents=True, exist_ok=True)
    starts = [s for s in STARTS if not args.starts or s in args.starts.split(",")]
    if args.pack_scenario:
        if not (args.pack and args.independent and args.starts in SCENARIOS):
            ap.error("--pack-scenario needs --pack, --independent and one scenario key in --starts")
        print(f"Comparing pack scenario {args.pack_scenario!r} as {args.starts}; use a fresh label or --force when changing scenarios.")
    elif args.independent and any(s in SCENARIOS for s in starts):
        ap.error("select a pack scenario with --pack-scenario and one --starts scenario, or use --starts city1")
    seeds = list(range(args.first_seed, args.first_seed + args.seeds))
    jobs = [(n, sd) for n in starts for sd in seeds]
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as ex:
        results = list(ex.map(lambda j: run_start(args, args.label, j[0], j[1]), jobs))
    failed = []
    for name, seed, tsv, rc in results:
        if rc != 0 or not pathlib.Path(tsv).exists():
            print(f"{name} seed {seed}: the game exited with {rc}; see {tsv.with_suffix('.log')}")
            failed.append(f"{name} seed {seed}: exit {rc}")
    problems = list(failed)
    if args.weekly:
        for name, seed, tsv, rc in results:
            if rc == 0 and pathlib.Path(tsv).exists():
                problems += summarise(f"{name} seed {seed}", tsv)
    if args.against:
        runs_pack = {(n, sd): t for n, sd, t, rc in results if rc == 0}
        runs_inst = {(n, sd): run_path(args.out, args.against, n, sd) for n in starts for sd in seeds}
        missing = [str(p) for p in runs_inst.values() if not p.exists()]
        if missing or failed:
            print("cannot judge: missing runs:", ", ".join(missing + failed))
            problems.append("missing runs")
        else:
            problems += judge(args, runs_inst, runs_pack, starts, seeds)
    print("\nPLAYTEST", "PASS" if not problems else ("FAIL" if args.against else "DONE (no reference: nothing judged)"))
    sys.exit(1 if problems else 0)


if __name__ == "__main__":
    main()
