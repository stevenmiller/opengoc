# SPDX-License-Identifier: GPL-3.0-or-later
"""Synthetic containers only. Native replay is an opt-in release check."""
import struct
import unittest

from check_save_mode import check_inputs, split_save


def sample(records=b"", data=b"x"):
    raw = struct.pack("<IBII", 1, 1, 0, len(data)) + data
    if records:
        raw += b"GXFAN\x001\x00" + struct.pack("<I", len(records)) + records
    return split_save(raw + b"\0")


class SaveModeTest(unittest.TestCase):
    mode = struct.pack("<BIBB", 0x35, 34, 1, 0) + bytes(32)

    def test_first_or_later_record(self):
        for prefix in (b"", struct.pack("<BI", 1, 1) + b"x"):
            check_inputs(sample(prefix), sample(prefix + self.mode))

    def test_wrong_pair(self):
        for old, new in [
            (sample(), sample(self.mode, b"y")),
            (sample(), sample()),
            (sample(), sample(self.mode[:-1])),
            (sample(), sample(self.mode[:6] + b"\1" + bytes(32))),
            (sample(self.mode), sample(self.mode * 2)),
        ]:
            with self.assertRaises(ValueError):
                check_inputs(old, new)

    def test_short_chunk(self):
        with self.assertRaises(ValueError):
            split_save(struct.pack("<IBII", 1, 1, 0, 3) + b"x")


if __name__ == "__main__":
    unittest.main()
