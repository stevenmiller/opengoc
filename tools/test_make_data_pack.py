# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests for tools/make_data_pack.py: determinism, the documented rule, and the engine's pack limits."""
import pathlib
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import make_data_pack as m

ROOT = pathlib.Path(__file__).resolve().parents[1]


def ints(text):
    """The engine's token rules: `#` lines are comments, then whitespace-separated ints."""
    return [int(t) for line in text.splitlines() if not line.lstrip().startswith("#") for t in line.split()]


def parse(text):
    """A weapon table: row count, then per row a length and its cells."""
    it = iter(ints(text))
    rows = [[next(it) for _ in range(next(it))] for _ in range(next(it))]
    assert next(it, None) is None, "data after the last row"
    return rows


class DataPackTests(unittest.TestCase):
    def test_hit_rule_and_limits(self):
        rows = m.hit_table()
        m.validate_hit_table(rows)
        self.assertEqual(len(rows), 9)
        for i in m.RANGED_ROWS:
            self.assertEqual(len(rows[i]), 10)
            self.assertEqual(rows[i][0], m.BASES[i])
            self.assertEqual(rows[i], sorted(rows[i], reverse=True))
            self.assertTrue(all(v > 0 for v in rows[i]))
        for i in (4, 5, 6, 7):
            self.assertEqual(rows[i], [m.BASES[i], m.BASES[i] // 2, 0])

    def test_damage_rule_and_cross_check(self):
        rows = m.damage_table()
        m.validate_damage_table(rows)
        self.assertEqual([len(r) for r in rows], [80] * 4 + [24] * 4)
        # the documented rule at a few cells: closest range of a ranged row, and the caps
        self.assertEqual(rows[0][:8], [4, 4, 4, 4, 3, 3, 2, 2])
        self.assertEqual(rows[0][72:80], [4 if k < 0 else 3 if k < 2 else 2 if k < 4 else 1 for k in range(8)])
        self.assertEqual(max(rows[4]), 2)
        self.assertEqual(max(rows[5]), 3)
        self.assertTrue(all(min(r) >= 1 for r in rows))
        m.cross_check_hit_damage(m.hit_table(), rows)
        short = [r[:] for r in rows]
        short[0] = short[0][:72]
        with self.assertRaisesRegex(ValueError, "row 0 can hit at range 9 .* needs 80"):
            m.cross_check_hit_damage(m.hit_table(), short)

    def test_suspicion_and_income_rules(self):
        s = m.suspicion_table()
        m.validate_suspicion(s)
        self.assertEqual((len(s), len(s[0]), s[0][:4], s[1][:4]), (150, 15, [0, 2, 1, 0], [1, 0, 2, 1]))
        inc = m.income_table()
        m.validate_income(inc)
        self.assertEqual((len(inc), len(inc[0])), (16, 64))
        self.assertEqual(inc[0][:4], [0, 1, 2, 3])
        self.assertEqual(inc[6][:4], [15, 16, 17, 15])
        self.assertEqual(max(max(r) for r in inc), 17)

    def test_cart_rule_and_limits(self):
        c = m.cart_table()
        m.validate_cart(c)
        self.assertEqual(len(c), 16)
        # attack 0: two miss results behind (7, 10), two hits behind, front: two misses and three hits
        self.assertEqual([[r[0] for r in lst] for lst in c[0]], [[7, 10], [0, 1], [7, 10], [0, 2, 3]])
        self.assertEqual([[r[0] for r in lst] for lst in c[11]], [[7], [0, 1, 5], [7], [0, 2, 3, 5, 8]])
        self.assertTrue(all(r[4] == 0 for t in c for lst in (t[0], t[2]) for r in lst))
        self.assertTrue(all(1 <= r[4] <= 4 for t in c for lst in (t[1], t[3]) for r in lst))
        self.assertTrue(all(len(lst) >= 1 and r[2] == 0 for t in c for lst in t for r in lst))
        for bad, msg in (
            (c[:15], "15 attack types"),
            (c[:3] + [[[]] + c[3][1:]] + c[4:], "attack type 3 list miss from behind has 0 results"),
            (c[:3] + [[[(13, 0, 0, 0, 0)]] + c[3][1:]] + c[4:], "id is 13"),
            (c[:3] + [[[(7, 0, 0, 0, 1)]] + c[3][1:]] + c[4:], "damage is 1, expected 0 to 0"),
            (c[:3] + [c[3][:1] + [[(0, 0, 1, 0, 1)]] + c[3][2:]] + c[4:], "wait time is 1"),
            (c[:3] + [c[3][:1] + [[(0, 0, 0, 2, 1)]] + c[3][2:]] + c[4:], "miss turns is 2"),
            (c[:3] + [c[3][:1] + [[(0, 0, 0, 0, 16)]] + c[3][2:]] + c[4:], "damage is 16"),
        ):
            with self.assertRaisesRegex(ValueError, msg):
                m.cart_text(bad)

    def test_character_generation_rule_and_limits(self):
        t = m.character_generation_table()
        m.validate_character_generation(t)
        self.assertEqual(len(t), 20)
        self.assertEqual(t[0], (5, (32, 64), [(4 * (j % 8), 16 + 2 * 0) for j in range(10)]))
        self.assertEqual(max(lo + rg - 1 for _, _, sk in t for lo, rg in sk), 59)
        self.assertEqual(max(i[0] + i[1] - 1 for _, i, _ in t), 151)
        self.assertEqual(sum(w for w, _, _ in t), 4 * (5 + 10 + 15 + 20 + 25))
        for bad, msg in (
            (t[:16], "16 types"),
            ([(0,) + t[0][1:]] + t[1:], "weight is 0"),
            ([(1001,) + t[0][1:]] + t[1:], "weight is 1001"),
            ([(5, (32, 0), t[0][2])] + t[1:], "intellect is min 32 range 0"),
            ([(5, (200, 100), t[0][2])] + t[1:], "intellect is min 200 range 100"),
            ([(5, t[0][1], t[0][2][:3] + [(60, 5)] + t[0][2][4:])] + t[1:], "skill row 3 is min 60 range 5"),
        ):
            with self.assertRaisesRegex(ValueError, msg):
                m.character_generation_text(bad)

    def test_hoods_rule_cross_check_and_limits(self):
        h = m.hoods_table()
        m.validate_hoods(h)
        self.assertEqual(len(h), 24)
        self.assertEqual(h[0], [0, 96] + [20 + 5 * j % 30 for j in range(10)] + [0, 3, 5, 1, 0, 0, 0, 0, 0])
        names = m.names_table()
        m.cross_check_hoods_names(h, names)
        for bad, msg in (
            ([], "0 records"),
            (h + h[:17], "41 records"),
            ([[2] + h[0][1:]] + h[1:], "sex id is 2"),
            ([h[0][:12] + [15] + h[0][13:]] + h[1:], "group id is 15"),
            ([h[0][:16] + [64] + h[0][17:]] + h[1:], "head id is 64"),
            ([h[0][:2] + [64] + h[0][3:]] + h[1:], "skill row 0 is 64"),
        ):
            with self.assertRaisesRegex(ValueError, msg):
                m.hoods_text(bad)
        short = dict(names, groups=[dict(g, male=g["male"][:3]) for g in names["groups"]])
        with self.assertRaisesRegex(ValueError, "first name index 3 is not in group 0"):
            m.cross_check_hoods_names(h, short)

    def test_names_rule_and_limits(self):
        n = m.names_table()
        m.validate_names(n)
        self.assertEqual(len(n["groups"]), 15)
        self.assertTrue(all(len(g[k]) == 256 for g in n["groups"] for k in ("male", "female", "surnames")))
        self.assertEqual(len(n["nicknames"]), 256)
        self.assertEqual((n["groups"][0]["male"][:3], n["groups"][0]["female"][0], n["groups"][0]["surnames"][0]), (["Bao", "Daan", "Faus"], "Bea", "Bison"))
        self.assertEqual((n["nicknames"][0], n["nicknames"][255]), ("Lucky Fox", "Grim Crab"))
        self.assertIn("rule names-v1", n["provenance"])
        import copy
        for edit, msg in (
            (lambda x: x["groups"].pop(), "14 groups"),
            (lambda x: x.update(provenance=" "), "provenance"),
            (lambda x: x["groups"][2]["male"].append("Extra"), "group 2 male first names has 257 entries"),
            (lambda x: x["groups"][2]["female"].clear(), "group 2 female first names has 0 entries"),
            (lambda x: x["groups"][2]["surnames"].__setitem__(5, x["groups"][2]["surnames"][4]), "group 2 surnames entry 5 repeats"),
            (lambda x: x["nicknames"].__setitem__(7, "Bad1"), "nicknames entry 7 is not a name"),
            (lambda x: x["nicknames"].__setitem__(7, "A" * 32), "nicknames entry 7 is not a name"),
        ):
            bad = copy.deepcopy(n)
            edit(bad)
            with self.assertRaisesRegex(ValueError, msg):
                m.names_text(bad)

    def test_texts_round_trip_and_are_deterministic(self):
        for fam, fn in m.FAMILIES.items():
            self.assertEqual(fn(), fn(), fam)
            self.assertTrue(fn().isascii(), fam)
        self.assertEqual(parse(m.hit_table_text()), m.hit_table())
        self.assertEqual(parse(m.damage_table_text()), m.damage_table())
        flat = ints(m.suspicion_text())
        self.assertEqual(flat, [v for r in m.suspicion_table() for v in r])
        inc = ints(m.income_text())
        self.assertEqual((inc[0], inc[1:]), (64, [v for r in m.income_table() for v in r]))

    def test_validators_reject_each_fault(self):
        good = m.hit_table()
        for bad, msg in (
            (good[:8], "8 rows"),
            (good[:3] + [[]] + good[4:], "row 3 has length 0"),
            (good[:3] + [[1] * 33] + good[4:], "row 3 has length 33"),
            (good[:3] + [[5, 101]] + good[4:], "row 3 cell 1 is 101"),
            (good[:3] + [[5, -1]] + good[4:], "row 3 cell 1 is -1"),
            (good[:3] + [[0, 0]] + good[4:], "row 3 never hits"),
        ):
            with self.assertRaisesRegex(ValueError, msg):
                m.hit_table_text(bad)
        d = m.damage_table()
        for bad, msg in (
            (d[:7], "7 rows"),
            (d[:2] + [d[2][:12]] + d[3:], "row 2 has length 12"),
            (d[:2] + [[5] * 8] + d[3:], "row 2 cell 0 is 5"),
            (d[:2] + [[0] * 8] + d[3:], "row 2 never does damage"),
            (d[:5] + [[1] * 8] + d[6:], "needs 16"),
        ):
            with self.assertRaisesRegex(ValueError, msg):
                m.damage_table_text(bad)
        s = m.suspicion_table()
        with self.assertRaisesRegex(ValueError, "row 0 column 0 is 3"):
            m.suspicion_text([[3] + s[0][1:]] + s[1:])
        with self.assertRaisesRegex(ValueError, "150 rows of 15"):
            m.suspicion_text(s[:149])
        i = m.income_table()
        with self.assertRaisesRegex(ValueError, "row 1 column 2 is 18"):
            m.income_text([i[0], i[1][:2] + [18] + i[1][3:]] + i[2:])
        with self.assertRaisesRegex(ValueError, "row 1 has 63 cells"):
            m.income_text([i[0], i[1][:63]] + i[2:])

    def test_command_line_writes_the_family_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            subprocess.run([sys.executable, str(ROOT / "tools/make_data_pack.py"), tmp], check=True, capture_output=True)
            files = sorted(p.relative_to(tmp).as_posix() for p in pathlib.Path(tmp).rglob("*") if p.is_file())
            self.assertEqual(files, sorted(m.target(f) for f in m.FAMILIES))
            for fam, fn in m.FAMILIES.items():
                self.assertEqual((pathlib.Path(tmp) / m.target(fam)).read_text(), fn())
        with tempfile.TemporaryDirectory() as tmp:
            subprocess.run([sys.executable, str(ROOT / "tools/make_data_pack.py"), tmp, "--families", "DAMAGE_TABLE"], check=True, capture_output=True)
            self.assertEqual([p.name for p in pathlib.Path(tmp).rglob("*.txt")], ["DAMAGE_TABLE.txt"])
            r = subprocess.run([sys.executable, str(ROOT / "tools/make_data_pack.py"), tmp, "--families", "NOPE"], capture_output=True, text=True)
            self.assertNotEqual(r.returncode, 0)


if __name__ == "__main__":
    unittest.main()
