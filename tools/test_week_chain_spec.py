# SPDX-License-Identifier: GPL-3.0-or-later
import importlib.util
from pathlib import Path
import unittest


SPEC = importlib.util.spec_from_file_location("week_chain_spec", Path(__file__).with_name("week_chain_spec.py"))
assert SPEC and SPEC.loader
week_chain_spec = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(week_chain_spec)


class WeekChainSpecTests(unittest.TestCase):
    def test_week_end_emits_the_ending_code_and_menu_page(self):
        text = week_chain_spec.spec("/private/out", weeks=1, ticks=0, gangs=4, kind="proc")
        lines = text.splitlines()
        end = lines.index("pre 65fa00 g")
        self.assertEqual(lines[end + 1:end + 3], ["readpre g+16d0 1", "readpre g+16d1 1"])

    def test_ai_slot_calls_match_the_supplied_gang_count(self):
        for gang_count in (1, 2, 3, 4, 8):
            with self.subTest(gang_count=gang_count):
                text = week_chain_spec.spec("/private/out", weeks=1, ticks=0, gangs=gang_count, kind="proc")
                ai_calls = [line for line in text.splitlines() if line.startswith("pre 6d6070 ")]
                expected = [f"pre 6d6070 g+{0x1FC + 4 * i:x}*" for i in range(1, gang_count)]
                self.assertEqual(ai_calls, expected)
                self.assertEqual(len(ai_calls), gang_count - 1)


if __name__ == "__main__":
    unittest.main()
