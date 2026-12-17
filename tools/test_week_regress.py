# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests for tools/week_regress.py's scheduling (`--jobs`), chain grouping, table order and error handling.

Run: python tools/test_week_regress.py
No game data: the harness executables are replaced by a small fake (a Python script behind a launcher) that answers
the few commands the guard sends, in the harness's output format, and logs every call with its start and end time.
The fake's "original" files hold the text the port's file must have, so a row paired with the wrong week or the wrong
group folder shows up as a difference.
"""
from __future__ import annotations

import contextlib
import io
import json
import os
import pathlib
import stat
import sys
import tempfile
import unittest

TOOLS = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))
import week_regress as wr  # noqa: E402

FAKE = r'''
import json, os, sys, time
args = sys.argv[1:]
env = os.environ
test = args[1]
t0 = time.time()
save = env.get("WF_SAVE", env.get("TC_SAVE", ""))
# a save named "s<digit>..." sleeps (9 - digit) * unit: earlier rows are slower, so a parallel run finishes them last
delay = float(env.get("FAKE_UNIT", "0")) * (9 - int(save[1])) if save[:1] == "s" and save[1:2].isdigit() else 0.0
time.sleep(delay)
out = []
if test == "show":
    want = open(env["WF_FILE"]).read().strip()
    out.append("%s differences in 50 fields" % want)
    out.append("test result: ok. 1 passed;")
elif test == "ticks":
    n = env["TC_TICKS"]
    out.append("== tick %s (x): %s differences in 70 fields" % (n, open(env["TC_EMU"]).read().strip()))
elif test == "chain":
    weeks = int(env["WF_WEEKS"])
    played = 2 if save.startswith("short") else weeks
    for w in range(1, played + 1):
        with open(env["WF_OUT"].replace("{w}", str(w)), "w") as f:
            f.write("%s:%d" % (save, w))
        out.append("week %d: done ticks=%s" % (w, env.get("WF_TICKS", "-")))
    out.append("test result: ok. 1 passed;")
elif test == "pm1_native_pair":
    a = open(env["WF_FILE"]).read().strip()
    b = open(env["WF_PAIR_FILE"]).read().strip()
    out.append("%d differences in 9 fields" % (0 if a == b else 7))
elif args[0] == "--exact":
    pass
if args[0] == "--exact":
    name = args[1]
    if "fail" in name:
        out.append("test result: FAILED. 0 passed; 1 failed;")
        rc = 101
    else:
        out.append("test result: ok. 1 passed; 0 failed;")
        rc = 0
else:
    rc = 0
with open(env["FAKE_LOG"], "a") as f:
    f.write(json.dumps({"test": args[1], "save": save, "weeks": env.get("WF_WEEKS"), "ticks": env.get("WF_TICKS"),
                        "out": env.get("WF_OUT"), "t0": t0, "t1": time.time()}) + "\n")
print("\n".join(out))
sys.exit(rc)
'''


class Fake:
    """A temp folder with the fake harness, a launcher for it, a log and helpers to write manifests."""

    def __init__(self, tmp: pathlib.Path):
        self.tmp = tmp
        (tmp / "orig").mkdir()
        (tmp / "fake.py").write_text(FAKE, encoding="utf-8")
        if os.name == "nt":
            self.exe = str(tmp / "harness.cmd")
            (tmp / "harness.cmd").write_text('@"%s" "%s" %%*\r\n' % (sys.executable, tmp / "fake.py"), encoding="ascii")
        else:
            self.exe = str(tmp / "harness.sh")
            p = tmp / "harness.sh"
            p.write_text('#!/bin/sh\nexec "%s" "%s" "$@"\n' % (sys.executable, tmp / "fake.py"), encoding="ascii")
            p.chmod(p.stat().st_mode | stat.S_IXUSR)
        self.log = tmp / "calls.jsonl"
        self.rows = []

    def add(self, row, kind, save, original):
        f = self.tmp / "orig" / ("%s.txt" % row)
        f.write_text(original, encoding="ascii")
        self.rows.append("\t".join([row, kind, str(self.tmp), save, "1234abcd", str(f), "4"]))

    def manifest(self):
        p = self.tmp / "manifest.tsv"
        p.write_text("row\tkind\tdir\tsave\tseed\toriginal\tgangs\n" + "\n".join(self.rows) + "\n", encoding="ascii")
        return str(p)

    def baseline(self, entries):
        p = self.tmp / "baseline.tsv"
        p.write_text("row\tdiffs\tfields\n" + "".join("%s\t%d\t%d\n" % e for e in entries), encoding="ascii")
        return str(p)

    def calls(self):
        if not self.log.exists():
            return []
        return [json.loads(x) for x in self.log.read_text().splitlines()]

    def run(self, jobs, baseline, extra=(), exe=None, rows=None):
        argv = ["--manifest", self.manifest(), "--exe", exe or self.exe, "--baseline", baseline, "--jobs", str(jobs),
                *extra]
        if rows:
            argv += ["--rows", rows]
        os.environ["FAKE_LOG"] = str(self.log)
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            code = wr.main(argv)
        return code, buf.getvalue()


def max_overlap(calls):
    events = sorted([(c["t0"], 1) for c in calls] + [(c["t1"], -1) for c in calls], key=lambda e: (e[0], e[1]))
    cur = best = 0
    for _, d in events:
        cur += d
        best = max(best, cur)
    return best


class WeekRegressTests(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        self.fake = Fake(pathlib.Path(self._tmp.name))
        self._env = {k: os.environ.get(k) for k in ("FAKE_UNIT", "FAKE_LOG", "WEEK_REGRESS_TICKS")}
        self.addCleanup(self._restore_env)
        os.environ.pop("WEEK_REGRESS_TICKS", None)
        os.environ["FAKE_UNIT"] = "0"

    def _restore_env(self):
        for k, v in self._env.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v

    def mixed(self):
        """end/proc rows, two chain groups interleaved in the manifest, a ticked group, a tick row, a unit row."""
        f = self.fake
        f.add("e1", "end", "s1", "3")
        f.add("c-a-w1", "chain:1", "s2a", "s2a:1")
        f.add("c-b-w1", "chain:1", "s3b", "s3b:1")
        f.add("p2", "proc", "s2", "0")
        f.add("c-a-w2", "chain:2", "s2a", "s2a:2")
        f.add("c-b-w3", "chain:3", "s3b", "s3b:3")
        f.add("c-a-w3", "chain:3", "s2a", "s2a:3")
        f.add("t-w1", "ticked:1", "s4t", "s4t:1")
        f.add("t-w2", "ticked:2", "s4t", "s4t:2")
        f.add("tk", "tick:1000", "s5", "2")
        f.add("u1", "unit:some::test", "s6", "")
        f.add("p3", "proc", "s7", "5")
        f.add("e4", "end", "s8", "0")
        return f.baseline([("e1", 3, 50), ("c-a-w1", 0, 9), ("c-b-w1", 0, 9), ("p2", 0, 50), ("c-a-w2", 0, 9),
                           ("c-b-w3", 0, 9), ("c-a-w3", 0, 9), ("t-w1", 0, 9), ("t-w2", 0, 9), ("tk", 2, 70),
                           ("u1", 0, 0), ("p3", 5, 50), ("e4", 0, 50)])

    def test_table_is_in_manifest_order_and_identical_for_any_jobs(self):
        base = self.mixed()
        os.environ["FAKE_UNIT"] = "0.05"
        outs = {}
        for jobs in (1, 3, 8):
            code, text = self.fake.run(jobs, base, extra=["--unit-exe", self.fake.exe, "--tick-exe", self.fake.exe])
            self.assertEqual(code, 0, text)
            outs[jobs] = text
        self.assertEqual(outs[1], outs[3])
        self.assertEqual(outs[1], outs[8])
        labels = [ln.split()[0] for ln in outs[1].splitlines()[1:14]]
        self.assertEqual(labels, [r.split("\t")[0] for r in self.fake.rows])
        self.assertIn("OK: every row is within the baseline", outs[1])

    def test_chain_rows_of_one_save_make_one_run_in_order(self):
        base = self.mixed()
        os.environ["FAKE_UNIT"] = "0.03"
        code, text = self.fake.run(4, base, extra=["--unit-exe", self.fake.exe, "--tick-exe", self.fake.exe])
        self.assertEqual(code, 0, text)
        calls = self.fake.calls()
        chains = [c for c in calls if c["test"] == "chain"]
        by_save = {c["save"]: c for c in chains}
        self.assertEqual(sorted(by_save), ["s2a", "s3b", "s4t"])
        self.assertEqual(len(chains), 3, "one port run per save")
        self.assertEqual(by_save["s2a"]["weeks"], "3")
        self.assertEqual(by_save["s3b"]["weeks"], "3")
        self.assertEqual(by_save["s4t"]["weeks"], "2")
        # each group has its own output folder, and a plain chain run sends no tick count
        self.assertEqual(len({os.path.dirname(c["out"]) for c in chains}), 3)
        self.assertEqual(by_save["s2a"]["ticks"], None)
        self.assertEqual(by_save["s4t"]["ticks"], "24000")
        # the comparisons of a group come after its run and follow the manifest order (w1, w2, w3)
        pairs = [c for c in calls if c["test"] == "pm1_native_pair"]
        self.assertEqual(len(pairs), 7)

    def test_pair_comparisons_follow_the_group_run(self):
        f = self.fake
        f.add("a-w2", "chain:2", "s1x", "s1x:2")
        f.add("a-w1", "chain:1", "s1x", "s1x:1")
        base = f.baseline([("a-w2", 0, 9), ("a-w1", 0, 9)])
        code, text = f.run(2, base)
        self.assertEqual(code, 0, text)
        calls = f.calls()
        self.assertEqual([c["test"] for c in calls], ["chain", "pm1_native_pair", "pm1_native_pair"])
        self.assertEqual(calls[0]["weeks"], "2")
        self.assertTrue(calls[0]["t1"] <= calls[1]["t0"] <= calls[1]["t1"] <= calls[2]["t0"])

    def test_parallel_really_overlaps_and_serial_does_not(self):
        f = self.fake
        for i in range(1, 7):
            f.add("r%d" % i, "proc", "s%d" % i, "0")
        base = f.baseline([("r%d" % i, 0, 50) for i in range(1, 7)])
        os.environ["FAKE_UNIT"] = "0.15"
        code, _ = f.run(1, base)
        self.assertEqual(code, 0)
        self.assertEqual(max_overlap(f.calls()), 1)
        f.log.unlink()
        code, _ = f.run(3, base)
        self.assertEqual(code, 0)
        self.assertGreater(max_overlap(f.calls()), 1)
        self.assertLessEqual(max_overlap(f.calls()), 3)

    def test_default_is_one_job(self):
        f = self.fake
        for i in range(1, 4):
            f.add("r%d" % i, "proc", "s%d" % i, "0")
        base = f.baseline([("r%d" % i, 0, 50) for i in range(1, 4)])
        os.environ["FAKE_UNIT"] = "0.1"
        os.environ["FAKE_LOG"] = str(f.log)
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            code = wr.main(["--manifest", f.manifest(), "--exe", f.exe, "--baseline", base])
        self.assertEqual(code, 0)
        self.assertEqual(max_overlap(f.calls()), 1)

    def test_increase_fails_and_decrease_does_not_for_any_jobs(self):
        f = self.fake
        f.add("up", "proc", "s1", "4")
        f.add("down", "proc", "s2", "1")
        f.add("same", "end", "s3", "2")
        base = f.baseline([("up", 3, 50), ("down", 2, 50), ("same", 2, 50)])
        for jobs in (1, 3):
            code, text = f.run(jobs, base)
            self.assertEqual(code, 1)
            self.assertRegex(text, r"(?m)^up\s+4\s+50\s+3\s+50\s+UP!")
            self.assertRegex(text, r"(?m)^down\s+1\s+50\s+2\s+50\s+down")
            self.assertIn("FAIL: 1 row(s) not within the baseline: up", text)

    def test_missing_baseline_row_fails(self):
        f = self.fake
        f.add("known", "proc", "s1", "0")
        f.add("fresh", "proc", "s2", "0")
        base = f.baseline([("known", 0, 50)])
        code, text = f.run(2, base)
        self.assertEqual(code, 1)
        self.assertIn("fresh (no baseline)", text)

    def test_failures_become_error_rows_and_other_rows_still_run(self):
        f = self.fake
        f.add("ok1", "proc", "s1", "0")
        f.add("short-w3", "chain:3", "short1", "short1:3")
        f.add("short-w2", "chain:2", "short1", "short1:2")
        f.add("unit-fail", "unit:some::fail_case", "s2", "")
        f.add("ok2", "end", "s3", "0")
        f.add("nounit", "tick:5", "s4", "0")
        base = f.baseline([("ok1", 0, 50), ("short-w3", 0, 9), ("short-w2", 0, 9), ("unit-fail", 0, 0),
                           ("ok2", 0, 50), ("nounit", 0, 70)])
        for jobs in (1, 4):
            code, text = f.run(jobs, base, extra=["--unit-exe", f.exe])  # no --tick-exe
            self.assertEqual(code, 1, text)
            self.assertRegex(text, r"(?m)^ok1\s+0\s+50\s+0\s+50\s+ok")
            self.assertRegex(text, r"(?m)^ok2\s+0\s+50\s+0\s+50\s+ok")
            self.assertRegex(text, r"(?m)^short-w3\s+-\s+-\s+-\s+-\s+ERROR")  # only 2 weeks were played
            self.assertRegex(text, r"(?m)^short-w2\s+0\s+9\s+0\s+9\s+ok")
            self.assertRegex(text, r"(?m)^unit-fail\s+-\s+-\s+-\s+-\s+ERROR")
            self.assertRegex(text, r"(?m)^nounit\s+-\s+-\s+-\s+-\s+ERROR")
            self.assertIn("unit-fail (error)", text)

    def test_missing_executable_is_an_error_row_not_a_crash(self):
        f = self.fake
        f.add("a", "proc", "s1", "0")
        f.add("b", "chain:1", "s2", "s2:1")
        base = f.baseline([("a", 0, 50), ("b", 0, 9)])
        for jobs in (1, 3):
            code, text = f.run(jobs, base, exe=str(f.tmp / "no-such-harness.exe"))
            self.assertEqual(code, 1)
            self.assertRegex(text, r"(?m)^a\s+-\s+-\s+-\s+-\s+ERROR")
            self.assertRegex(text, r"(?m)^b\s+-\s+-\s+-\s+-\s+ERROR")

    def test_update_baseline_writes_manifest_order_and_skips_errors(self):
        f = self.fake
        f.add("z", "proc", "s1", "2")
        f.add("a", "proc", "s2", "0")
        f.add("lost", "unit:x", "s3", "")  # no --unit-exe: an error row, left out of the new baseline
        base = f.baseline([("z", 9, 50)])
        code, text = f.run(3, base, extra=["--update-baseline"])
        self.assertEqual(code, 0, text)
        self.assertEqual(pathlib.Path(base).read_text().split(), ["row", "diffs", "fields", "z", "2", "50", "a", "0", "50"])

    def test_rows_filter_and_bad_jobs(self):
        f = self.fake
        f.add("a", "proc", "s1", "0")
        f.add("b", "proc", "s2", "0")
        base = f.baseline([("a", 0, 50), ("b", 0, 50)])
        code, text = f.run(2, base, rows="b")
        self.assertEqual(code, 0)
        self.assertEqual([c["save"] for c in f.calls()], ["s2"])
        with self.assertRaises(SystemExit):
            with contextlib.redirect_stderr(io.StringIO()):
                f.run(0, base)

    def test_work_folder_is_removed_unless_kept(self):
        f = self.fake
        f.add("c-w1", "chain:1", "s1", "s1:1")
        base = f.baseline([("c-w1", 0, 9)])
        made = []
        real = wr.tempfile.mkdtemp
        wr.tempfile.mkdtemp = lambda **kw: made.append(real(dir=str(f.tmp), **kw)) or made[-1]
        try:
            code, _ = f.run(2, base)
            self.assertEqual(code, 0)
            self.assertFalse(os.path.exists(made[0]))
            code, _ = f.run(2, base, extra=["--keep-work"])
            self.assertEqual(code, 0)
            self.assertTrue(os.path.isdir(made[1]))
            self.assertTrue(any(n.startswith("job") for n in os.listdir(made[1])))
        finally:
            wr.tempfile.mkdtemp = real

    def test_ticked_ticks_override_reaches_the_harness(self):
        f = self.fake
        f.add("t-w1", "ticked:1", "s1", "s1:1")
        base = f.baseline([("t-w1", 0, 9)])
        os.environ["WEEK_REGRESS_TICKS"] = "60"
        code, _ = f.run(2, base)
        self.assertEqual(code, 0)
        self.assertEqual(f.calls()[0]["ticks"], "60")


if __name__ == "__main__":
    unittest.main()
