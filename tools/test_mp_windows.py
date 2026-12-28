# SPDX-License-Identifier: GPL-3.0-or-later
import importlib.util
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

SPEC = importlib.util.spec_from_file_location("mp_windows", Path(__file__).with_name("mp_windows.py"))
assert SPEC and SPEC.loader
mp_windows = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(mp_windows)

# the steps the game's --drive reader knows (crates/game/src/drive.rs)
VERBS = {"menu", "menutext", "sharecode", "typecode", "type", "key", "press", "presslast", "pressif", "page", "phase", "week", "ok", "wait", "shot", "log", "quit"}


def steps(text):
    return [l.split("#")[0].strip() for l in text.splitlines() if l.split("#")[0].strip()]


class ScriptTests(unittest.TestCase):
    def test_every_step_is_one_the_game_reads(self):
        for seat in ("host", "client"):
            for s in steps(mp_windows.script(seat, 3)):
                self.assertIn(s.split(" ")[0], VERBS, s)

    def test_the_host_starts_and_the_client_joins(self):
        host, client = steps(mp_windows.script("host", 1)), steps(mp_windows.script("client", 1))
        self.assertLess(host.index("menu Lan(Host)"), host.index("menu Lan(Start)"))
        self.assertLess(host.index("menu Lan(Host)"), host.index("sharecode"))
        self.assertLess(client.index("menu Lan(Code)"), client.index("typecode"))
        self.assertLess(client.index("typecode"), client.index("menu Lan(Join)"))
        self.assertNotIn("menu Lan(Start)", client)
        for s in (host, client):
            self.assertEqual(s[-1], "quit")
            self.assertIn("log", s)

    def test_each_week_ends_with_ok_and_the_players_take_turns_with_the_speed(self):
        host, client = steps(mp_windows.script("host", 2)), steps(mp_windows.script("client", 2))
        for s in (host, client):
            self.assertEqual(s.count("ok"), 2)
            self.assertEqual([x for x in s if x.startswith("week ")], ["week 1", "week 2"])
        # week 1 the host speeds the clock up, week 2 the client
        self.assertEqual(host.count("key 0x6B"), 4)
        self.assertEqual(client.count("key 0x6B"), 4)
        self.assertLess(host.index("key 0x6B"), host.index("week 1"))
        self.assertGreater(client.index("key 0x6B"), client.index("week 1"))

    def test_the_output_folder_must_be_outside_the_repository(self):
        with mock.patch.object(sys, "argv", ["mp_windows.py", "--exe", "game.exe", "--out", str(mp_windows.REPO / "out")]):
            self.assertEqual(mp_windows.main(), 2)

    def test_changes_are_required_and_logged_every_week(self):
        for seat in ("host", "client"):
            s = steps(mp_windows.script(seat, 2))
            self.assertEqual(s.count("press LtPay"), 4)
            self.assertIn("press PayStep(1)", s)
            self.assertIn("press PayStep(-1)", s)
            self.assertEqual(sum(x.startswith("press Offer(") for x in s), 2)
            self.assertEqual(s.count("log"), 2)
            self.assertEqual(s.count("press HitStreets"), 2)

    def test_equal_final_games_are_not_enough(self):
        first = ("1", "Planning", "4", "120", "ab", "cd")
        second = ("2", "Planning", "8", "240", "ef", "ff")
        self.assertTrue(mp_windows.agreed([first, second], [first, second], 2))
        self.assertFalse(mp_windows.agreed([first], [first], 2))
        self.assertFalse(mp_windows.agreed([first, second], [first[:-1] + ("00",), second], 2))
        for bad in [("1", "Running", "4", "120", "ab", "cd"), ("1", "Planning", "1", "120", "ab", "cd")]:
            self.assertFalse(mp_windows.agreed([bad], [bad], 1))

    def test_never_reuse_an_output_folder(self):
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp) / "host"
            d.mkdir()
            screenshot = d / "sample.png"
            screenshot.touch()
            with mock.patch.object(sys, "argv", ["mp_windows.py", "--exe", "game.exe", "--out", tmp]):
                self.assertEqual(mp_windows.main(), 2)
            self.assertTrue(screenshot.exists())

    def test_state_lines_read_the_log(self):
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp) / "drive.log"
            log.write_text("  1.00 ok   line 1: log\n  1.00 state weeks 2 phase Planning commands 9 windows 240 game ab all cd\n  2.00 STUCK line 3: ok (x)\n", encoding="utf-8")
            self.assertEqual(len(mp_windows.state_lines(log)), 2)
            self.assertEqual(mp_windows.state_lines(Path(tmp) / "none.log"), [])


if __name__ == "__main__":
    unittest.main()
