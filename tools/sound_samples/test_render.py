# SPDX-License-Identifier: GPL-3.0-or-later
"""Smoke checks for the audition renderer. Needs NumPy but not an install or encoder."""
import tempfile
from pathlib import Path
import unittest
import wave

import numpy as np

import effects
import rag
import render


class SoundTests(unittest.TestCase):
    def test_effects_are_repeatable_and_fit_the_mixer(self):
        distinct = set()
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'effect.wav'
            for name in effects.EFFECTS:
                pcm = effects.render(name)
                self.assertEqual(pcm.dtype, '<i2')
                self.assertEqual(pcm.ndim, 1)
                self.assertTrue(1000 < np.abs(pcm.astype(float)).max() < 32767)
                self.assertEqual(pcm.tobytes(), effects.render(name).tobytes())
                distinct.add(pcm.tobytes())
                render.wav(path, effects.RATE, 1, pcm)
                with wave.open(str(path)) as audio:
                    self.assertEqual(audio.getparams()[:4], (1, 2, 22050, len(pcm)))
                    self.assertEqual(audio.readframes(len(pcm)), pcm.tobytes())
        self.assertEqual(len(distinct), 12)

    def test_release_follows_three_cycles(self):
        x = effects.render('burst')
        n = round(.166 * effects.RATE)
        np.testing.assert_array_equal(x[:3*n], np.tile(x[:n], 3))
        self.assertGreater(np.abs(x[3*n:]).max(), 500)
        self.assertEqual(x[-1], 0)

    def test_score_and_mix(self):
        self.assertEqual(len(rag.SCORE), 32)
        self.assertEqual(len(rag.SCORE)*4*rag.BEAT, 60)
        pcm = rag.render()
        self.assertEqual(pcm.shape, (61*44100, 2))
        self.assertEqual(pcm.dtype, '<i2')
        self.assertLess(np.abs(pcm.astype(float)).max(), 32767)
        self.assertFalse(np.array_equal(pcm[:, 0], pcm[:, 1]))
        self.assertTrue(np.all(pcm[-1] == 0))


if __name__ == '__main__':
    unittest.main()
