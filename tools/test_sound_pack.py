# SPDX-License-Identifier: GPL-3.0-or-later
"""Independent sound assets, tested without recordings or game files."""
import hashlib
from pathlib import Path
import struct
import tempfile
import unittest
from unittest.mock import patch

import numpy as np

from sound_samples import bank, build, effects, rag, songbook


class BankTests(unittest.TestCase):
    def test_recorded_blast_and_window_break(self):
        blast = effects.render('blast')
        self.assertEqual(hashlib.sha256(blast.tobytes()).hexdigest(),
                         'd59e1e3392bf1dd88cdd23f84bce11c7ffe99e0b3ffde56cb46b8a1ada198c4a')
        self.assertEqual(len(blast), round(2.95*effects.RATE))
        np.testing.assert_array_equal(bank.sample(0x27), blast)
        alt = bank.sample(0x28)
        np.testing.assert_array_equal(alt[:2*effects.RATE], blast[:2*effects.RATE])
        self.assertLess(np.linalg.norm(alt[-10000:].astype(float)), np.linalg.norm(blast[-10000:].astype(float)))
        for clip in (blast, alt):
            self.assertEqual((clip[0], clip[-1]), (0, 0))
            self.assertTrue(.8 < np.max(np.abs(clip))/32767 < .9)
        smash = bank.sample(0x4A)
        self.assertEqual(hashlib.sha256(smash.tobytes()).hexdigest(),
                         '47ea32060c6b20f072ce246d9c61367406a9f94ac5018fe608cd133938e66e67')
        np.testing.assert_array_equal(smash, bank.sample(0x4A, 'b'))
        self.assertEqual(len(smash), 56910)
        self.assertEqual((smash[0], smash[-1]), (0, 0))

    def test_car_and_truck_engines_are_credited_recordings_and_no_road_loop_beats_like_the_train(self):
        car = bank.sample(2)
        self.assertEqual(hashlib.sha256(car.tobytes()).hexdigest(),
                         '6f7076dea05f4f65639d8cd63c9be39a2fe73671246715947f80f7c9478f6153')
        self.assertEqual(len(car), 77175)
        self.assertIn(2, bank.LOOPS)
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            build.generate(root, None)
            credit = (root/'manifest.toml').read_text(encoding='utf-8')
            for item in ('craigsmith', '481679', 'Large Old Auto', '487162', 'Truck Drives in Low Gear'):
                self.assertIn(item, credit)
        hashes = {3: 'a28cbbdbcf14188a8a261d4a1197a3d1ef26250f2e59c6c654617ab61dbc9517',
                  5: 'dfd301b73bece5febc1f51ec0bcf3d4f46b0114796b43bd89ae1f471d6b2a60d'}
        for slot, digest in hashes.items():
            truck = bank.sample(slot)
            self.assertEqual(hashlib.sha256(truck.tobytes()).hexdigest(), digest)
            self.assertEqual(len(truck), 77175)
            self.assertIn(slot, bank.LOOPS)

        def beat(slot):
            # How strongly the loudness of the low band pulses between 1.5 and 14 times a second.
            x = bank.sample(slot).astype(float)
            spectrum = np.fft.rfft(x)
            f = np.fft.rfftfreq(len(x), 1/effects.RATE)
            spectrum[(f < 50) | (f > 600)] = 0
            low = np.abs(np.fft.irfft(spectrum, n=len(x)))
            env = low[:len(low)//110*110].reshape(-1, 110).mean(1)
            m = np.abs(np.fft.rfft((env - env.mean())*np.hanning(len(env))))
            rate = np.fft.rfftfreq(len(env), 110/effects.RATE)
            band = (rate > 1.5) & (rate < 14)
            return m[band].max()/m[band].mean()

        tram, train = bank.sample(0), bank.sample(0x11)
        self.assertNotEqual(tram.tobytes(), train.tobytes())
        for slot in (0, 2, 3, 5):
            self.assertLess(beat(slot), 3, slot)
        self.assertGreater(beat(0x11), 4)
        # The loop repeats a whole number of times: the step across the join is an ordinary one.
        steps = np.abs(np.diff(tram.astype(int)))
        self.assertLess(abs(int(tram[0]) - int(tram[-1])), np.percentile(steps, 99))
        self.assertEqual(len(bank.sample(1)), round(1.4*effects.RATE))

    def test_debris_alternative_is_exclusive_and_credited(self):
        a = bank.sample(0x27).tobytes()
        b = bank.sample(0x27, 'b').tobytes()
        self.assertEqual(hashlib.sha256(b).hexdigest(),
                         'd9cbebe06d1e0b791ab33445b479e8b3436e26279f3131ff52f1b15c08f2ae33')
        self.assertEqual(len(a), len(b))
        self.assertNotIn(b, bank.bank())
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            build.generate(root, None, 'b')
            data = (root/'Sound/Sound.dat').read_bytes()
            self.assertIn(b, data)
            self.assertIn(bank.sample(0x28, 'b').tobytes(), data)
            self.assertNotIn(a, data)
            self.assertNotIn(bank.sample(0x28).tobytes(), data)
            credit = (root/'manifest.toml').read_text(encoding='utf-8')
            for item in ('juskiddink', '108641', 'CC BY 4.0', 'licenses/by/4.0/', 'trimmed'):
                self.assertIn(item, credit)

    def test_car_horn_is_a_short_rising_and_falling_motor_horn(self):
        # Owner play-test 2026-12-20: "ah-oo-gah" instead of the old two-pipe tone. The pitch runs up, holds
        # near 450 Hz and falls back as the horn dies away, all within a second.
        horn = bank.sample(4)
        self.assertEqual(horn.tobytes(), bank.sample(4).tobytes())
        self.assertTrue(.6 < len(horn)/effects.RATE < 1)
        self.assertEqual((horn[0], horn[-1]), (0, 0))
        x = horn.astype(float)

        def pitch(at):
            seg = x[round(at*effects.RATE):][:1024]*np.hanning(1024)
            ac = np.correlate(seg, seg, 'full')[1023:]
            lo, hi = effects.RATE//700, effects.RATE//100
            return effects.RATE/(lo + np.argmax(ac[lo:hi]))
        start, top, end = pitch(.01), pitch(.4), pitch(.72)
        self.assertTrue(400 < top < 500, top)
        self.assertLess(start, top - 120)
        self.assertLess(end, top - 50)

    def test_construction_cues_are_credited_recording_cuts(self):
        hashes = {'Jackhammer': '572a5714087f82a724ea4e343124121045e123b89b4e12e0becbbb4a692a9e19',
                  'Bulldozer': '4c7d5bcb6779df0c7ed0f2270121128db7feb63f94ecda876fb668b68db25092',
                  'Excavator': '772f35a9c78445bb5a37151b84a14e8027e0b868751970018e79d9911ada7ac6',
                  'Saw': 'b1e339193b1190e069cbc641bf5a375c2b12cb786a7d4093e45144dfd40af957',
                  'Hammering': '66bb32a706df23dc6d442e5b07edb1bf895728956ae615500cfde0f3bc7f62df'}
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            build.generate(root, None)
            for name, digest in hashes.items():
                data = (root/'Sound'/(name+'.raw')).read_bytes()
                self.assertEqual(hashlib.sha256(data).hexdigest(), digest)
                clip = np.frombuffer(data, dtype='<i2')
                self.assertEqual((clip[0], clip[-1]), (0, 0))
                self.assertTrue(2 < len(clip)/effects.RATE < 4)
            credit = (root/'manifest.toml').read_text(encoding='utf-8')
            for item in ('Tomlija', '98859', 'CC BY 3.0', 'licenses/by/3.0/', 'InspectorJ', '406048', 'jshaw.co.uk', 'JoelAudio', '135860', 'newlocknew', '706600', 'jasonlee3071', '688611'):
                self.assertIn(item, credit)

    def test_directory_covers_all_active_indices(self):
        data = bank.bank()
        count = struct.unpack_from('<I', data, 32)[0]
        self.assertEqual(count, 75)
        cursor = 52+count*36
        active = set()
        loops = set()
        for i in range(count):
            start, n, index, flags, level, far, near, _, _ = struct.unpack_from('<9I', data, 52+i*36)
            self.assertEqual((start, index, n%2), (cursor, i, 0))
            self.assertTrue(1000 < level < 5000 and 0 < near < far)
            pcm = data[start:start+n]
            if i in bank.UNUSED:
                self.assertEqual(pcm, b'\0\0')
            else:
                self.assertGreater(np.max(np.abs(np.frombuffer(pcm, '<i2'))), 1000)
                active.add(pcm)
            if flags >> 16:
                loops.add(i)
            cursor += n
        self.assertEqual(len(active), 66)
        self.assertEqual(len(data), cursor)
        self.assertEqual(loops, bank.LOOPS)

    def test_gain_curve_and_raw(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            bank.write_effects(root)
            curve = np.fromfile(root/'Data/Log.dat', dtype='<i2')
            self.assertEqual((len(curve), curve[0], curve[-1]), (5000, -10000, 0))
            self.assertTrue(np.all(np.diff(curve) >= 0))
            self.assertEqual(len({p.read_bytes() for p in (root/'Sound').glob('*.raw')}), 8)

    def test_reset_only_removes_own_unedited_extras(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root/'Sound').mkdir()
            (root/'Data').mkdir()
            bank_file, curve = [root/p for p in build.EXTRAS]
            bank_file.write_bytes(b'other bank')
            with self.assertRaises(ValueError):
                build.check_destination(root, True)
            build.reset(root)
            self.assertEqual(bank_file.read_bytes(), b'other bank')
            bank_file.unlink()
            with patch.object(songbook, 'write_music'):
                build.generate(root, 'unused')
            saved = curve.read_bytes()
            curve.write_bytes(b'edited')
            with self.assertRaises(ValueError):
                build.reset(root)
            self.assertTrue(bank_file.is_file())
            self.assertEqual(curve.read_bytes(), b'edited')
            curve.write_bytes(saved)
            build.reset(root)
            self.assertFalse(any(p.exists() for p in (curve, bank_file, root/build.MARKER)))

    def test_distinct_scores(self):
        self.assertEqual(len(songbook.TRACKS), 6)
        scores = set()
        for _, settings in songbook.TRACKS:
            score = settings[0] if settings else rag.SCORE
            scores.add(tuple(score))
            for chords, line in score:
                self.assertTrue(all(c in rag.HARMONY for c in chords.split()))
                self.assertEqual(len(line.split()), 8)
                for token in line.split():
                    if token not in ('.', '-'):
                        self.assertTrue(40 < rag.key(token) < 90)
        self.assertEqual(len(scores), 6)


if __name__ == '__main__':
    unittest.main()
