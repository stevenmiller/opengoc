# SPDX-License-Identifier: GPL-3.0-or-later
import importlib.util
from pathlib import Path
import unittest


SPEC = importlib.util.spec_from_file_location("weeksavecase", Path(__file__).with_name("weeksavecase.py"))
assert SPEC and SPEC.loader
weeksavecase = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(weeksavecase)


class WeekSaveSpecTests(unittest.TestCase):
    def test_week_end_emits_end_code_page_and_rank(self):
        lines = weeksavecase.spec("proc", "/private/out", gangs=4).splitlines()
        end = lines.index("pre 65fa00 g")
        self.assertEqual(lines[end + 1:end + 5], [
            "readpre g+16d0 1", "readpre g+16d1 1", "readpre g+16d4 4", "readpre #9008e4 4",
        ])


if __name__ == "__main__":
    unittest.main()
