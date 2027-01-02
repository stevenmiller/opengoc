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
    def test_reports_have_a_sharp_attack_and_darker_decay(self):
        for name in ('pistol', 'shotgun', 'burst'):
            samples = effects.render(name)
            np.testing.assert_array_equal(samples, effects.render(name))
            x = samples.astype(float) / 32768
            self.assertLess(np.max(np.abs(x)), .9)
            attack = x[:round(.015*effects.RATE)]
            tail = x[-round(.65*effects.RATE):-round(.45*effects.RATE)]
            self.assertGreater(attack.std(), 3*tail.std())
            self.assertGreater(tail.std(), .0005)
            self.assertGreater(np.diff(attack).std()/attack.std(),
                               np.diff(tail).std()/tail.std())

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
                         'a48f2ffd8186f17567dab27d8d844cf283dd0052bea4b8e28aa46c090a487699')
        self.assertEqual(len(car), 77175)
        self.assertIn(2, bank.LOOPS)
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            build.generate(root, None)
            credit = (root/'manifest.toml').read_text(encoding='utf-8')
            for item in ('craigsmith', '481679', 'Large Old Auto', '487162', 'Truck Drives in Low Gear'):
                self.assertIn(item, credit)
            import tomllib
            manifest = tomllib.loads(credit)
            self.assertIn('"Hammering Nails, Close, A.wav"', manifest['sound_provenance'])
        truck = bank.sample(3)
        self.assertEqual(hashlib.sha256(truck.tobytes()).hexdigest(),
                         '8f7a245110728021dd6f0466ff418b09e8864a62219c25b8bbe1e180f42dd96c')
        self.assertEqual(len(truck), 77175)
        np.testing.assert_array_equal(bank.sample(5), truck)
        self.assertTrue({3, 5} <= bank.LOOPS)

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

    def test_tram_whine_stays_at_cruising_speed(self):
        x = bank.sample(0)
        spectrum = abs(np.fft.rfft(x))
        hz = np.fft.rfftfreq(len(x), 1/effects.RATE)
        # A winding motor puts strong side tones around its gear pitch.
        nearby = (abs(hz - 465) <= 3) & (hz != 465)
        self.assertGreater(spectrum[np.argmin(abs(hz - 465))], 4 * max(spectrum[nearby]))

    def test_recorded_motors_hold_pitch_and_level_across_the_loop(self):
        for slot, band, target in [(2, (170, 205), 186), (3, (280, 350), 324)]:
            # Follow the car's main tone or the truck's strong second harmonic.
            x = bank.sample(slot).astype(float)
            size = effects.RATE // 4
            f = np.fft.rfftfreq(32768, 1/effects.RATE)
            bins = np.flatnonzero((f >= band[0]) & (f <= band[1]))
            levels = []
            for i in range(0, len(x), size // 2):
                part = x.take(i + np.arange(size), mode='wrap')
                spectrum = abs(np.fft.rfft(part * np.hanning(size), 32768))
                peak = f[bins[spectrum[bins].argmax()]]
                self.assertLess(abs(peak - target), 3, (slot, i, peak))
                levels.append(10*np.log10(np.mean(part**2)))
            self.assertLess(np.ptp(levels), 1.0, slot)  # dB peak-to-trough, including the seam
            self.assertLess(abs(x[0] - x[-1]), np.percentile(abs(np.diff(x)), 95))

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

    def test_car_horn_is_the_credited_chrysler_recording(self):
        # Owner choice 2026-12-21: a recorded 1964 Chrysler honk (CC BY 4.0) replaces the synthesized motor horn.
        horn = bank.sample(4)
        self.assertEqual(hashlib.sha256(horn.tobytes()).hexdigest(),
                         '0b13f4dbdf014cdec9fcbe1908a75e9d7e4e746a71eeceb315825a450ccf46cf')
        self.assertTrue(.6 < len(horn)/effects.RATE < 1)
        self.assertEqual(horn[-1], 0)
        self.assertNotIn(4, bank.LOOPS)
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            build.generate(root, None)
            credit = (root/'manifest.toml').read_text(encoding='utf-8')
            for item in ('lonemonk', 'sounds/217138/', '1964 Chrysler Horn Honk', 'CC BY 4.0'):
                self.assertIn(item, credit)

    def test_police_siren_is_the_credited_looping_recording(self):
        # Owner choice 2026-12-21: one wail of CGEffex's old police siren (CC BY 4.0), looped.
        siren = bank.sample(0x45)
        self.assertEqual(hashlib.sha256(siren.tobytes()).hexdigest(),
                         'a515f57f32e31bc1c15dd294609f4d7760243bb782d8e6f807f155b5ed4ad4a3')
        self.assertEqual(len(siren), 67465)
        self.assertIn(0x45, bank.LOOPS)
        # The join is no bigger than an ordinary step inside the clip.
        steps = np.abs(np.diff(siren.astype(int)))
        self.assertLess(abs(int(siren[-1]) - int(siren[0])), np.percentile(steps, 90))
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            build.generate(root, None)
            credit = (root/'manifest.toml').read_text(encoding='utf-8')
            for item in ('CGEffex', 'sounds/121902/', 'Old Police Siren'):
                self.assertIn(item, credit)

    def test_rain_is_the_credited_recording(self):
        # Owner choice 2026-12-21: rain on a driveway by Trashcan_Studios (CC BY 4.0) for the rain street bed.
        rain = bank.sample(10)
        self.assertEqual(bank.PLACES[10], 'rain')
        self.assertEqual(hashlib.sha256(rain.tobytes()).hexdigest(),
                         '112a7d83eb45fc38e6c3fbdc54c3f1a24c8afa7d351e67b918715c01f367b760')
        self.assertEqual(len(rain), 6*effects.RATE)
        self.assertEqual((rain[0], rain[-1]), (0, 0))
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            build.generate(root, None)
            credit = (root/'manifest.toml').read_text(encoding='utf-8')
            for item in ('Trashcan_Studios', 'sounds/575465/', 'Rain on Driveway'):
                self.assertIn(item, credit)

    def test_places_in_the_city_are_the_credited_recordings(self):
        # Owner request 2026-12-21: the synthesized place sounds were bad and did not fit; each slot is now a cut of a
        # CC0 or CC BY 4.0 recording chosen for its site (third_party/ATTRIBUTION.md). Slot A (rain) has its own test.
        want = {
            0x07: (70560, '31f6c263ff51788ac795b2f77b2a8078c24ddcb32df7337fbc9e79cba4126816'),
            0x08: (66150, '2eb6c3ec8b11c5e204fd383307c4a671d423fae58cba71d227f33a2e0c51c7b5'),
            0x09: (70560, '970d657bb97a79b6fae26384e69ac14fd9c4292b206924e79e7fb5931534e1ca'),
            0x0B: (22050, '98adf17313f23d542c95a17dec84d235815af391e19146e7bd45dc0ed55dbb8c'),
            0x0C: (61739, 'f35a98eec80aa8428733bba66214375777c8a7a1aec87a792faea93591eaec84'),
            0x0D: (130095, 'bcb2033453b72bf78e42b085ec23a141e2cd2e5cc962ece71632446894962fa0'),
            0x16: (44100, '80c11b37be753fc97aaa768605171f62c74563450f647f76766bb8c350f9e4b3'),
            0x17: (110250, 'a15d49890447bbfe4794da0b55cfd632275f4b774fa5520d99b4211a1fa5d194'),
            0x18: (70560, '5765b882aef2fc471c7fd48466a07fde9ae9987ab405af5b523bbac55d06cb86'),
            0x19: (59535, '057f3893554cc0cc26ae7059455e7d889023b5d02cc7fddb8fda83cfacf6bf67'),
            0x1A: (39690, 'e6f2a5210fd0824b534ed0245a908fac0cefbe056ae71f57cb0a0627d851af5e'),
            0x1C: (77175, '3356866ae50ec08b6d6c2316f7217bd9735f4dab0fea155b27fd24f5b275b2fc'),
            0x1D: (52920, 'ca2f4c8c83b05cfbe87943a85c3569be788c284e1fe1fa5a5d94bf137e59b987'),
            0x1E: (52920, 'ccb27beaaa8fd294eacf4452c562dd4c2189acf79ca95ca256738d3affd12b75'),
            0x1F: (52920, '598c849466978f989c5a5450ecc91dc1307f6a66a1aac7915055ef52b4f3150d'),
            0x20: (55125, '16eb28c80162b19443aef15934afb6a0ed0289c7ec138897fbd0a00ffc100e14'),
            0x21: (70560, '0b237a3e262d6020fb1dff50eb45e52b8e3d0e1c55abb17f4c06c2c1b94b98ca'),
            0x22: (55125, '9732f29b36bc7684d6c6ecea5d9d5b39a6a11434e4ba149752b693619ca8afaa'),
            0x23: (121275, '0c7762e26eeab17bbb18c4b98f724239b0c80153d43f865cc1d2e0f23dc41be7'),
            0x24: (52920, '87497abdfe5be33e7349a2488fd4f8d04bde95e5844335492e58649a152fdd32'),
            0x25: (132300, 'bc68d45a4fcfdd72d483066da81bf4c5bea82b306741435824c9b0fa24cd4ed3'),
            0x46: (50714, 'b66ea5ce370351e2c48fd872d09b6ca6108c9885b64402c9e04b084355940cc2'),
            0x47: (52920, '13058586784dccf892497f91d4873b46a00257e90c11f6779e0f21e6a77c96e5'),
            0x48: (52920, 'e838f5a6b7079b61a0250b71c7ac126b9cbda9b07ae25b4c5d30950930a76dd8'),
        }
        self.assertEqual(set(want) | {10}, set(bank.PLACES))
        for slot, (frames, digest) in want.items():
            with self.subTest(slot=hex(slot)):
                x = bank.sample(slot)
                self.assertEqual(len(x), frames)
                self.assertLessEqual(len(x), 6*effects.RATE)
                self.assertEqual(hashlib.sha256(x.tobytes()).hexdigest(), digest)
                self.assertEqual((x[0], x[-1]), (0, 0))
                self.assertLessEqual(np.max(np.abs(x))/32767, .9)
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            build.generate(root, None)
            credit = (root/'manifest.toml').read_text(encoding='utf-8')
            # every CC BY 4.0 author, with the link and licence; the CC0 ones are credited too
            for item in ('sh_Antique_Cash_Register_Sale_Ringup.wav by shall555', 'shall555/sounds/140222/',
                         'sh_shop_door_bell_openclose.wav by shall555', 'shall555/sounds/72197/',
                         'Church Bell by freekit', 'freekit/sounds/863045/', 'morse static.wav by ERH', 'ERH/sounds/34418/',
                         'writing-chalk-med-03.wav by newagesoup', 'newagesoup/sounds/377836/',
                         'https://creativecommons.org/licenses/by/4.0/'):
                self.assertIn(item, credit)
            for author in ('Kimskell', 'TRP', 'itinerantmonk108', 'qubodup', 'f_ilippo', 'kgeshev', 'simongray', 'Stefan021',
                           'hja', 'martinimeniscus', 'plamdi1', 'Kinoton', 'mr101986', 'WebbFilmsUK', 'vdublin', 'bmusic92',
                           'jankisjes', 'AnikadeBeer_231312'):
                self.assertIn(f' by {author} (Freesound ', credit)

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
        active = {}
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
                active[i] = pcm
            if flags >> 16:
                loops.add(i)
            cursor += n
        self.assertEqual(len(active), 66)
        self.assertEqual(active.pop(5), active[3])  # Two moving states, one truck engine.
        self.assertEqual(len(set(active.values())), 65)
        self.assertEqual(len(data), cursor)
        self.assertEqual(loops, bank.LOOPS)

    def test_engine_loops_sit_back_in_a_five_voice_mix(self):
        # Check the encoded bank, including both moving states of the truck.
        data = bank.bank()
        self.assertEqual(struct.unpack_from('<I', data, 36)[0], 5)
        level = {i: struct.unpack_from('<I', data, 52+i*36+16)[0] for i in range(75)}
        self.assertEqual(level[1], bank.ROAD_LEVEL)
        db = {i: 40*np.log10(level[i]/bank.ROAD_LEVEL) for i in (0, 2, 3, 5)}
        for i in (0, 2):
            self.assertAlmostEqual(db[i], -5, delta=.01)
        for i in (3, 5):
            self.assertAlmostEqual(db[i], -8, delta=.01)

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
