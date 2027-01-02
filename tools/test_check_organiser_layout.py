# SPDX-License-Identifier: GPL-3.0-or-later
"""Synthetic failures for the organiser walk, without a game install."""
import struct
import unittest

import check_organiser_layout as audit
import pack_layout as layout


class OrganiserWalkTests(unittest.TestCase):
    def test_navigation_and_render_steps(self):
        book = layout.book()
        for width in (640, 800, 1024):
            commands, sections = audit.script(width, book)
            self.assertTrue(set(audit.PAGES).issubset(sections.values()))
            self.assertEqual(len(set(sections.values())), len(sections))
            for line in sections:
                self.assertEqual(commands.splitlines()[line-1], "buttons")

    def test_ink_and_moved_button(self):
        log = """[1] buttons
BOX 8 14 40 16
INK 8 14 0 3 40 18
BOX 8 36 40 16
INK 8 36 0 3 41 18
BOX 8 60 40 16
INK 8 60 0 3 40 20
    10,30 32x32 Pg(ClosePage)
[2] buttons
INK 8 60 0 3 40 20
"""
        got, errors, skips, checked = audit.parse(log, {1: "maps", 2: "options"})
        self.assertEqual(checked, 3)
        self.assertEqual(len(errors), 2)
        self.assertFalse(skips)
        normal = {"maps": {"Pg(ClosePage)": (10, 31)}, "options": {}}
        self.assertEqual(len(list(audit.shifts(got, normal))), 1)
        self.assertFalse(list(audit.shifts(got, got)))

    def test_shifted_price_detected_in_each_bank(self):
        for width in (640, 800, 1024):
            data = bytearray(layout.book())
            self.assertFalse(list(audit.centred(data, width)))
            offset = layout.GANGS+0x464-layout.BASE+len(layout.MAGIC)
            if width == 640:
                offset -= layout.STRIDE
            struct.pack_into("<h", data, offset+2, 0)
            self.assertEqual(len(list(audit.centred(data, width))), 1)


if __name__ == "__main__":
    unittest.main()
