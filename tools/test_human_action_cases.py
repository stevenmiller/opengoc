# SPDX-License-Identifier: GPL-3.0-or-later
import json
import unittest

from tools.human_action_cases import MANIFEST, render


class HumanActionCaseSpecTests(unittest.TestCase):
    def setUp(self):
        self.rows = {row["id"]: row for row in json.loads(MANIFEST.read_text(encoding="utf-8"))["cases"]}

    def test_original_switch_classes_match_native_order_kinds(self):
        self.assertEqual(self.rows["setup-illegal"]["card_class"], "0x02")
        self.assertEqual(self.rows["hit"]["card_class"], "0x16")
        self.assertEqual(self.rows["bribe"]["card_class"], "0x0D")
        self.assertEqual(self.rows["raid"]["card_class"], "0x10")
        self.assertEqual(self.rows["lawyer-police"]["card_class"], "0x1A")

    def test_regular_confirm_builds_card_and_writes_manpower_minus_one(self):
        spec = render({
            "action": "hit",
            "selected_id": "1421",
            "target_id": "1399",
            "manpower": 1,
            "verify_issue": True,
            "output": "private.bin",
        })
        self.assertIn("w $org+2e2c $selected 4", spec)
        self.assertIn("w $org+2dd0 16 4", spec)
        self.assertIn("w $org+2dba 0 1", spec)
        self.assertIn("countlistpre @1421+200 4", spec)
        self.assertIn("readpre #79d59c 4", spec)
        self.assertIn("countlist @1421+200 4", spec)
        self.assertIn("read #79be28 4", spec)
        self.assertIn("pre 5b8dc0 $org", spec)
        self.assertIn("func 5b9c00", spec)

    def test_non_card_senders_do_not_call_order_from_card(self):
        spec = render({"action": "sell", "tile": [1, 2], "output": "private.bin"})
        self.assertNotIn("pre 5b8dc0", spec)
        self.assertIn("func 686740", spec)


if __name__ == "__main__":
    unittest.main()
