# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests for tools/playtest.py: the verdict logic on synthetic week tables (no game is run)."""
import io
import contextlib
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import playtest as p

HEADER = "start\tweek\tgang\trole\talive\tcash\tincome\twages\thoods\twanted\tarrested\towned\tcontrolled\tbankruptcies\n"


def table(rows):
    """rows: (week, gang, role, alive, cash)."""
    return HEADER + "".join(f"t\t{w}\t{g}\t{role}\t{a}\t{c}\t0\t0\t5\t0\t0\t3\t3\t0\n" for w, g, role, a, c in rows)


def verdict(text):
    with tempfile.TemporaryDirectory() as tmp:
        f = pathlib.Path(tmp) / "t.tsv"
        f.write_text(text, encoding="utf-8")
        with contextlib.redirect_stdout(io.StringIO()) as out:
            problems = p.summarise("t", f)
    return problems, out.getvalue()


class PlaytestTests(unittest.TestCase):
    def test_pack_scenario_changes_only_the_launch_file(self):
        install = p.game_args("Scene3", 7)
        self.assertEqual(install, ["--new", "Scene3.dat", "--rng-seed", "7"])
        self.assertEqual(p.game_args("Scene3", 7, "Quay.dat"), ["--new", "Quay.dat", *install[2:]])
        self.assertEqual(p.game_args("city1", 7), ["--new-city", "7"])

    def test_a_steady_run_passes(self):
        rows = [(w, g, "player" if g == 0 else "ai", 1, 1000 + 100 * w) for w in (0, 1, 2) for g in range(4)]
        problems, out = verdict(table(rows))
        self.assertEqual(problems, [])
        self.assertIn("t: PASS", out)

    def test_collapse_explosion_and_elimination_are_reported(self):
        rows = [(0, g, "ai", 1, 1000) for g in range(4)]
        rows += [(1, 0, "ai", 1, 200), (1, 1, "ai", 1, 20000), (1, 2, "ai", 0, -5), (1, 3, "ai", 1, 900)]
        problems, out = verdict(table(rows))
        text = "\n".join(problems)
        self.assertIn("gang 0 (ai) collapsed: 1000 -> 200", text)
        self.assertIn("gang 1 (ai) exploded: 1000 -> 20000", text)
        self.assertIn("gang 2 (ai) is not alive after week 1", text)
        self.assertIn("week 1: gang 2 has negative cash -5", text)
        self.assertNotIn("gang 3", text)
        self.assertIn("t: FAIL", out)

    def test_the_idle_player_is_noted_not_judged(self):
        rows = [(0, 0, "player", 1, 1000), (0, 1, "ai", 1, 1000), (1, 0, "player", 1, 10), (1, 1, "ai", 1, 1500)]
        problems, out = verdict(table(rows))
        self.assertEqual(problems, [])
        self.assertIn("the player gang", out)

    def test_a_game_over_line_is_a_problem(self):
        rows = [(0, 0, "ai", 1, 1000), (1, 0, "ai", 1, 1000)]
        problems, _ = verdict(table(rows) + "# game over after week 1, ending 8\n")
        self.assertTrue(any("game over after week 1" in x for x in problems))


class JudgeTests(unittest.TestCase):
    """The relative criteria of stage 5 step 7 on synthetic runs: 5 seeds, k = 4."""

    class A:
        weeks = 2

    def runs(self, tmp, label, per_seed, n=5):
        """per_seed: list (one per seed) of {gang: (alive, cash)} at week 2."""
        out = {}
        for s, gangs in enumerate(per_seed, 1):
            f = pathlib.Path(tmp) / f"{label}_{s}.tsv"
            f.write_text(table([(w, g, "ai", int(a), c) for w in (0, 2) for g, (a, c) in gangs.items()]), encoding="utf-8")
            out[("x", s)] = f
        return out

    def judge(self, inst, pack):
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stdout(io.StringIO()) as out:
            ri, rp = self.runs(tmp, "i", inst), self.runs(tmp, "p", pack)
            problems = p.judge(self.A, ri, rp, ["x"], [1, 2, 3, 4, 5])
        return problems, out.getvalue()

    def seeds(self, n, gang0=1000, ai=1000, dead=()):
        """n seeds; gang 1 is out in the seeds listed in `dead`."""
        return [{0: (True, gang0), 1: ((k not in dead), ai if k not in dead else -5), 2: (True, ai), 3: (True, ai)} for k in range(n)]

    def test_equal_runs_pass(self):
        problems, out = self.judge(self.seeds(5), self.seeds(5))
        self.assertEqual(problems, [])
        self.assertIn("| PASS", out)

    def test_ai_medians_must_stay_within_half_to_double(self):
        self.assertEqual(self.judge(self.seeds(5), self.seeds(5, ai=2000))[0], [])
        self.assertEqual(self.judge(self.seeds(5), self.seeds(5, ai=500))[0], [])
        problems, _ = self.judge(self.seeds(5), self.seeds(5, ai=499))
        self.assertTrue(any("AI median cash 499" in x for x in problems))

    def test_the_idle_players_cash_is_not_judged_but_its_survival_is(self):
        self.assertEqual(self.judge(self.seeds(5), self.seeds(5, gang0=1))[0], [])
        self.assertEqual(self.judge(self.seeds(5), self.seeds(5, gang0=-500))[0], [])
        inst = self.seeds(5)
        pack = [{**g, 0: (False, 5)} for g in self.seeds(5)]
        problems, _ = self.judge(inst, pack)
        self.assertTrue(any("gang 0 survives on the install in 5 of 5 seeds but on the pack in 0" in x for x in problems))

    def test_ten_seeds_are_judged_in_two_halves(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stdout(io.StringIO()) as out:
            good = self.seeds(10)
            bad = self.seeds(5) + self.seeds(5, ai=100)  # the hold-out half is far off
            ri, rp = self.runs(tmp, "i", good, 10), self.runs(tmp, "p", bad, 10)
            problems = p.judge(self.A, ri, rp, ["x"], list(range(1, 11)))
        self.assertTrue(problems and all(x.startswith("hold-out seeds") for x in problems), problems)
        self.assertIn("== tuning seeds 1 to 5", out.getvalue())
        self.assertIn("== hold-out seeds 6 to 10", out.getvalue())

    def test_a_gang_that_survives_on_the_install_must_survive_on_the_pack(self):
        # gang 1 survives in 5 of 5 on the install, in 3 of 5 on the pack: fail; in 4 of 5: pass
        problems, _ = self.judge(self.seeds(5), self.seeds(5, dead=(0, 1)))
        self.assertTrue(any("gang 1 survives on the install in 5 of 5 seeds but on the pack in 3" in x for x in problems))
        self.assertEqual(self.judge(self.seeds(5), self.seeds(5, dead=(0,)))[0], [])
        # a gang that does not survive on the install in 4 seeds is not required of the pack
        self.assertEqual(self.judge(self.seeds(5, dead=(0, 1, 2)), self.seeds(5, dead=(0, 1, 2, 3, 4)))[0], [])

    def test_the_window_is_the_last_five_weeks_of_living_ai_gangs(self):
        with tempfile.TemporaryDirectory() as tmp:
            f = pathlib.Path(tmp) / "w.tsv"
            rows = [(w, g, "player" if g == 0 else "ai", 1, 100 * w + g) for w in range(0, 13) for g in range(4)]
            rows += [(12, 3, "ai", 0, -5)]  # a second row of gang 3 at week 12, not alive: left out
            rows = [r for r in rows if not (r[0] == 12 and r[1] == 3 and r[3] == 1)]
            f.write_text(table(rows), encoding="utf-8")
            cells = p.window_cells(f, 12)
            self.assertEqual(len(cells), 3 * 5 - 1)  # 3 AI gangs, weeks 8 to 12, gang 3 gone at week 12
            self.assertEqual(min(c for c, _ in cells), 801)
            self.assertTrue(all(o == 3 for _, o in cells))
            self.assertEqual(len(p.window_cells(f, 3)), 3 * 3)  # a short run: weeks 1 to 3

    def test_one_odd_final_week_does_not_decide_but_a_low_window_does(self):
        class A:
            weeks = 12

        def run(tmp, label, cash, last=None, owned=3):
            f = pathlib.Path(tmp) / f"{label}.tsv"
            rows = [(w, g, "player" if g == 0 else "ai", 1, 1000) for w in range(0, 13) for g in range(4)]
            text = HEADER
            for w, g, role, a, c in rows:
                v = cash if w > 0 else 1000
                if w == 12 and last is not None:
                    v = last
                text += f"t\t{w}\t{g}\t{role}\t{a}\t{v}\t0\t0\t5\t0\t0\t{owned if w else 3}\t3\t0\n"
            f.write_text(text, encoding="utf-8")
            return {("x", s): f for s in (1,)}

        def judge(inst, pack):
            with contextlib.redirect_stdout(io.StringIO()):
                return p.judge_set(A, inst, pack, ["x"], [1])
        with tempfile.TemporaryDirectory() as tmp:
            inst = run(tmp, "i", 1000)
            # the last week alone at a quarter of the install's: the old week-12 median would fail, the window passes
            self.assertEqual(judge(inst, run(tmp, "p1", 1000, last=250)), [])
            # the whole window at 40 percent: fail on cash
            self.assertTrue(any("AI median cash 400 against 1000 on the install (weeks 8 to 12)" in x for x in judge(inst, run(tmp, "p2", 400))))
            # the business count at 40 percent: fail on businesses owned
            self.assertTrue(any("businesses owned 1 against 3" in x for x in judge(inst, run(tmp, "p3", 1000, owned=1))))
            self.assertEqual(judge(inst, run(tmp, "p4", 1000, owned=2)), [])

    def test_median_helper(self):
        self.assertEqual((p.median([3, 1, 2]), p.median([1, 2, 3, 4]), p.median([])), (2, 2.5, 0))
        self.assertTrue(p.ratio_ok(0, -1) and not p.ratio_ok(0, 1) and p.ratio_ok(100, 50) and not p.ratio_ok(100, 201))


if __name__ == "__main__":
    unittest.main()
