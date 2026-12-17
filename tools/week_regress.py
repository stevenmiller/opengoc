#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Week-turn regression guard: runs the port's side only, against stored original-side saves, and fails when any
row's difference count goes *up*.

The original's side of the whole-week comparison is deterministic (same copied save, same loader seed, same emulator
run), so its outputs are recorded once and reused. This guard therefore needs no emulator: it drives the port's
harness on each row, prints a table of `differences / fields` per row, compares it with a baseline of accepted counts
and exits non-zero on any increase. Rows may go down (an improvement) but not up.

    python -I tools/week_regress.py --manifest <private manifest.tsv> --exe <frozen compare executable> \
        --tick-exe <frozen tick-compare executable> [--unit-exe <sim-lib-test executable>] \
        [--baseline tools/week_regress_baseline.tsv] \
        [--rows id[,id]] [--update-baseline] [--jobs N]

`--jobs N` (default 1) runs up to N harness processes at the same time. What runs together is independent work only:
every `end` / `proc` / `tick` / `unit` row is its own job, and all rows of one save's `chain:<n>` (or `ticked:<n>`)
group are one job, run in order (one port run, then each week's comparison in manifest order). Each job gets its own
folder under the temp folder, which is removed at the end (`--keep-work` keeps it). The table is printed in manifest
order whatever the finishing order was; the verdicts, the exit code and the baseline file are the same as with
`--jobs 1`. Each harness process is one busy thread, so `--jobs N` uses about N cores.

The manifest is a private TSV (test data paths are game-derived, so they stay outside the repository):

    row<TAB>kind<TAB>dir<TAB>save<TAB>seed<TAB>original<TAB>gangs

    row        a stable label, e.g. `I01-proc`, `chain-city-w2`, `tick-city-1000`
    kind       `end` | `proc`            one whole week end (/ plus processing and the gang turns)
               `chain:<n>`              week n of a week-boundary chain (the port continues live week to week)
               `ticked:<n>`             week n of the **live player loop**: 24,000 `Game_tick` calls, then the weekly
                                        turn, the save and the week-end box's re-arm per week (the emulator's
                                        `EmuWeekSaveLoop` session; `WEEK_REGRESS_TICKS` overrides the tick count)
               `tick:<n>`               n game ticks from the save, then the original's save
               `unit:<test>`            one exact, non-ignored sim library regression (`--unit-exe`)
    dir        the folder holding the *copied* save (never the install's own "Saved Games")
    save       the save's file name in that folder
    seed       the loader seed the original's loader ended with (hex, optionally 0x-prefixed)
    original   the original-side file for this row: an unpacked save container for `end` / `proc` / `chain`,
               the tick oracle's container for `tick`
    gangs      the number of gangs in the world (4 for the shipped saves)

`chain:<n>` rows are compared after one port run of the chain: rows of the same save are grouped, the port plays up
to the highest n once (`WF_WEEKS`) and each week's save is compared with its recorded original. `tick:<n>` rows need
a frozen `tick_compare` executable (`--tick-exe`); its checkpoints come from `TC_TICKS`, its originals from the
manifest. `unit:<test>` rows run one exact sim library regression via `--unit-exe` and record 0 / 0 on success;
a failing or missing test is an error, not a comparison with the native save. `--update-baseline` rewrites the baseline with the counts measured now: only do that for an accepted state
(a new fix lowering a row, or a deliberate new row).

The compare executable is the private harness built from `crates/sim/tests/wf_install.rs`
(`cargo test --release -q -p sim --test wf_install --no-run`, then copy the binary out of `target/release/deps`), the
tick one from `crates/sim/tests/tick_compare.rs`; both are private because they read game-derived files. Everything
here is counts only: no save contents, no values.
"""
import argparse
import csv
import os
import re
import shutil
import subprocess
import sys
import tempfile

GAME = os.environ.get("OPENGOC_GAME_DIR", "")
NO_WINDOW = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0
DIFF = re.compile(r"(?m)^(\d+) differences in (\d+) fields")
TICK = re.compile(r"(?m)^== tick (\d+) \(.*?\): (\d+) differences in (\d+) fields")


def run(exe, test, env, quiet=True):
    # WF_ORDER=1 reaches the harness: list order becomes a leaf (a moved element of a keyed list is then a difference)
    e = {k: v for k, v in os.environ.items() if not k.startswith(("WF_", "TC_")) or k == "WF_ORDER"}
    e.update(env)
    e.setdefault("OPENGOC_GAME_DIR", GAME)
    e.setdefault("RUST_TEST_THREADS", "2")
    args = [exe, "--ignored", test, "--nocapture"]
    r = subprocess.run(args, env=e, capture_output=True, text=True, errors="replace", creationflags=NO_WINDOW)
    out = (r.stdout or "") + (r.stderr or "")
    if not quiet and r.returncode:
        sys.stderr.write(out[-2000:])
    return out, r.returncode


def measure_unit(exe, row):
    """Run one exact library regression; never treat an unmatched test filter as a pass."""
    test = row["kind"].split(":", 1)[1]
    r = subprocess.run([exe, "--exact", test, "--nocapture"], capture_output=True, text=True,
                       errors="replace", creationflags=NO_WINDOW)
    out = (r.stdout or "") + (r.stderr or "")
    if r.returncode != 0 or not re.search(r"test result: ok\. 1 passed;", out):
        return None, out
    return (0, 0), out


def measure_end(exe, row, work):
    out, rc = run(exe, "show", {
        "WF_SAVEDIR": row["dir"], "WF_SAVE": row["save"], "WF_SEED": row["seed"], "WF_KIND": row["kind"],
        "WF_FILE": row["original"], "WF_SHOW": "0",
    })
    m = DIFF.search(out)
    if not m or "test result: ok" not in out:
        return None, out
    return (int(m.group(1)), int(m.group(2))), out


def measure_group(exe, group, work, ticks="0"):
    """One port run for one save's `chain:<n>` rows (or, with `ticks` > 0, its `ticked:<n>` rows: WF_TICKS game ticks
    before every week's turn, the front end's save path); each row is compared with its own recorded original, in
    the order given. `work` is this group's own folder."""
    results = {}
    weeks = max(int(r["kind"].split(":")[1]) for r in group)
    pattern = os.path.join(work, "chain_w{{w}}.bin")
    env = {
        "WF_SAVEDIR": group[0]["dir"], "WF_SAVE": group[0]["save"], "WF_SEED": group[0]["seed"],
        "WF_WEEKS": str(weeks), "WF_OUT": pattern,
    }
    if ticks != "0":
        env["WF_TICKS"] = ticks
    else:
        env["WF_KIND"] = "proc"
    out, rc = run(exe, "chain", env)
    played = len(re.findall(r"(?m)^week \d+:", out))
    for r in group:
        n = int(r["kind"].split(":")[1])
        port = pattern.replace("{w}", str(n))
        if played < n or not os.path.exists(port):
            results[r["row"]] = (None, out)
            continue
        out2, rc2 = run(exe, "pm1_native_pair", {"WF_FILE": r["original"], "WF_PAIR_FILE": port, "WF_SHOW": "0"})
        m = DIFF.search(out2)
        results[r["row"]] = ((int(m.group(1)), int(m.group(2))), out2) if m else (None, out2)
    return results


def group_by_save(rows):
    """Rows of one save (same folder and file) stay together, in manifest order; groups in first-row order."""
    by_save = {}
    for r in rows:
        by_save.setdefault((r["dir"], r["save"]), []).append(r)
    return list(by_save.values())


def measure_tick(exe, row, work):
    n = row["kind"].split(":")[1]
    out, rc = run(exe, "ticks", {
        "TC_SAVEDIR": row["dir"], "TC_SAVE": row["save"], "TC_SEED": row["seed"], "TC_TICKS": n,
        "TC_EMU": row["original"], "TC_SHOW": "0",
    })
    for m in TICK.finditer(out):
        if m.group(1) == n:
            return (int(m.group(2)), int(m.group(3))), out
    m = DIFF.search(out)
    return ((int(m.group(1)), int(m.group(2))), out) if m else (None, out)


def read_manifest(path):
    rows = []
    with open(path, newline="") as f:
        for rec in csv.DictReader(f, delimiter="\t"):
            if not rec.get("row") or rec["row"].startswith("#"):
                continue
            rows.append({k: (v.strip() if isinstance(v, str) else v) for k, v in rec.items()})
    return rows


def read_baseline(path):
    base = {}
    if path and os.path.exists(path):
        with open(path, newline="") as f:
            for rec in csv.DictReader(f, delimiter="\t"):
                if rec.get("row") and not rec["row"].startswith("#"):
                    base[rec["row"]] = (int(rec["diffs"]), int(rec["fields"]))
    return base


def plan_jobs(rows, a, work):
    """Split the rows into independent jobs: a list of (row labels, callable returning {row: (result, output)}).
    One job per `end` / `proc` / `tick` / `unit` row; one job per save for its `chain:<n>` rows and one for its
    `ticked:<n>` rows (those stay together, in order). The long kinds are listed first so that a parallel run does not
    end on one long job."""
    jobs = []
    plain = [r for r in rows if r["kind"] in ("end", "proc")]
    chain = [r for r in rows if r["kind"].startswith("chain:")]
    ticked = [r for r in rows if r["kind"].startswith("ticked:")]
    ticks = [r for r in rows if r["kind"].startswith("tick:")]
    units = [r for r in rows if r["kind"].startswith("unit:")]
    ticked_n = os.environ.get("WEEK_REGRESS_TICKS", "24000")
    seq = [0]

    def folder():
        seq[0] += 1
        d = os.path.join(work, "job%03d" % seq[0])
        os.makedirs(d, exist_ok=True)
        return d

    # the longest jobs first: ticked sessions, chains, 24,000-tick rows (the list order does not change a result)
    for g in group_by_save(ticked):
        jobs.append(([r["row"] for r in g], lambda g=g, d=folder(): measure_group(a.exe, g, d, ticked_n)))
    for g in group_by_save(chain):
        jobs.append(([r["row"] for r in g], lambda g=g, d=folder(): measure_group(a.exe, g, d)))
    for r in ticks:
        if a.tick_exe:
            jobs.append(([r["row"]], lambda r=r: {r["row"]: measure_tick(a.tick_exe, r, work)}))
        else:
            jobs.append(([r["row"]], lambda r=r: {r["row"]: (None, "no --tick-exe")}))
    for r in units:
        if a.unit_exe:
            jobs.append(([r["row"]], lambda r=r: {r["row"]: measure_unit(a.unit_exe, r)}))
        else:
            jobs.append(([r["row"]], lambda r=r: {r["row"]: (None, "no --unit-exe")}))
    for r in plain:
        jobs.append(([r["row"]], lambda r=r: {r["row"]: measure_end(a.exe, r, work)}))
    return jobs


def run_jobs(jobs, n):
    """Run the jobs, `n` at a time (1 = one after the other in this process). A job that raises (a missing
    executable, say) turns each of its rows into an error row; the other jobs carry on."""
    got = {}

    def one(job):
        labels, fn = job
        try:
            return fn()
        except Exception as e:  # noqa: BLE001 - reported as an ERROR row, never swallowed
            return {lab: (None, "harness job failed: %r" % (e,)) for lab in labels}

    if n <= 1 or len(jobs) <= 1:
        for job in jobs:
            got.update(one(job))
        return got
    from concurrent.futures import ThreadPoolExecutor
    # threads only wait on child processes (subprocess.run), so they are cheap; the work is in the children
    with ThreadPoolExecutor(max_workers=n) as pool:
        futures = [pool.submit(one, job) for job in jobs]
        try:
            for f in futures:
                got.update(f.result())
        except BaseException:
            for f in futures:
                f.cancel()
            raise
    return got


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--manifest", required=True)
    ap.add_argument("--exe", required=True, help="the frozen wf_install harness")
    ap.add_argument("--tick-exe", default="", help="the frozen tick_compare harness (needed for tick:<n> rows)")
    ap.add_argument("--unit-exe", default="", help="the sim library test executable (needed for unit:<test> rows)")
    ap.add_argument("--baseline", default=os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
                                                       "tools", "week_regress_baseline.tsv"))
    ap.add_argument("--rows", default="", help="only these row labels (comma list)")
    ap.add_argument("--jobs", type=int, default=1, help="harness processes at the same time (default 1, one after "
                    "the other); chain / ticked rows of one save stay together and in order")
    ap.add_argument("--keep-work", action="store_true", help="keep the temp folder with the port's chain saves")
    ap.add_argument("--update-baseline", action="store_true")
    a = ap.parse_args(argv)
    rows = read_manifest(a.manifest)
    if a.rows:
        want = {x.strip() for x in a.rows.split(",") if x.strip()}
        rows = [r for r in rows if r["row"] in want]
    if not rows:
        print("no rows selected")
        return 1
    if a.jobs < 1:
        ap.error("--jobs must be at least 1")
    base = read_baseline(a.baseline)
    work = tempfile.mkdtemp(prefix="weekregress_")
    try:
        got = run_jobs(plan_jobs(rows, a, work), a.jobs)
    finally:
        if not a.keep_work:  # the chain saves are about 120 MB per full run and were left behind before
            shutil.rmtree(work, ignore_errors=True)
    worst = 0
    up = []
    print("%-22s %8s %7s  %8s %7s  %s" % ("row", "diffs", "fields", "base", "bflds", "verdict"))
    for r in rows:
        (res, out) = got.get(r["row"], (None, "not measured"))
        if res is None:
            print("%-22s %8s %7s  %8s %7s  %s" % (r["row"], "-", "-", "-", "-", "ERROR (see output)"))
            if a.update_baseline:
                continue
            worst = max(worst, 1)
            up.append(r["row"] + " (error)")
            if os.environ.get("WEEK_REGRESS_VERBOSE"):
                print(out[-1500:])
            continue
        d, f = res
        if r["row"] not in base:
            verdict = "NEW" if not a.update_baseline else "recorded"
            worst = max(worst, 1)
            up.append(r["row"] + " (no baseline)")
        else:
            bd, bf = base[r["row"]]
            if d > bd:
                verdict = "UP!"
                worst = max(worst, d - bd)
                up.append(r["row"])
            elif d < bd:
                verdict = "down"
            else:
                verdict = "ok"
            print("%-22s %8d %7d  %8d %7d  %s" % (r["row"], d, f, bd, bf, verdict))
            continue
        print("%-22s %8d %7d  %8s %7s  %s" % (r["row"], d, f, "-", "-", verdict))
    if a.update_baseline:
        with open(a.baseline, "w", newline="") as fh:
            w = csv.writer(fh, delimiter="\t", lineterminator="\n")
            w.writerow(["row", "diffs", "fields"])
            for r in rows:
                res = got.get(r["row"], (None, ""))[0]
                if res:
                    w.writerow([r["row"], res[0], res[1]])
        print("baseline written: " + a.baseline)
        return 0
    if up:
        print("\nFAIL: %d row(s) not within the baseline: %s" % (len(up), ", ".join(up)))
        return 1
    print("\nOK: every row is within the baseline")
    return 0


if __name__ == "__main__":
    sys.exit(main())
