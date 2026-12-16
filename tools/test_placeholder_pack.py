# SPDX-License-Identifier: GPL-3.0-or-later
"""Coverage check for source-known sound cues emitted by the placeholder pack."""
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]


class PlaceholderPackTests(unittest.TestCase):
    def test_each_static_sound_cue_is_present(self):
        with tempfile.TemporaryDirectory() as temporary:
            pack = pathlib.Path(temporary) / "pack"
            subprocess.run([sys.executable, str(ROOT / "tools/make_placeholder_pack.py"), str(pack)], check=True)
            audio = (ROOT / "crates/game/src/audio.rs").read_text(encoding="utf-8")
            sounds = (ROOT / "crates/sim/src/tick/sounds.rs").read_text(encoding="utf-8")
            raw = re.findall(r'raw\("(Sound/[^"\n]+\.raw)"\)', audio)
            construction_block = audio.split("pub const CONSTRUCTION_FILES:", 1)[1].split("];", 1)[0]
            construction = re.findall(r'"([^"\n]+)"', construction_block)
            phrases_block = sounds.split("const NAMES:", 1)[1].split("];", 1)[0]
            phrases = re.findall(r'"([^"\n]+)"', phrases_block)
            required = raw + [f"Sound/{name}.raw" for name in construction]
            required += ["Sound/Test.wav"]
            required += [f"Samples/{gender}/{name}.wav" for gender in ("Male", "Female") for name in phrases]
            missing = [rel for rel in required if not (pack / rel).is_file()]
            self.assertFalse(missing, f"source-known cues missing from generated pack: {missing}")
            self.assertTrue(all((pack / rel).stat().st_size > 44 for rel in required if rel.endswith(".wav")))
            payloads = [(pack / rel).read_bytes() for rel in required]
            self.assertEqual(len(payloads), len(set(payloads)), "every generated cue must be distinguishable")


if __name__ == "__main__":
    unittest.main()
