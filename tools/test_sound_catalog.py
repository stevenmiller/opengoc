# SPDX-License-Identifier: GPL-3.0-or-later
"""The private sounds page (tools/sound_catalog.py), on a small generated pack: no game files needed."""
import struct
import tempfile
import unittest
from pathlib import Path

import sound_catalog as sc


def bank(slots):
    """A Sound.dat in the game's layout: 13 header words, 36 bytes a slot, then the PCM."""
    count = sc.SLOTS
    header = struct.pack('<13I', *([0] * 8), count, 8, 0, 0, 0)
    directory, payload = bytearray(), bytearray()
    for i in range(count):
        raw = slots.get(i, b'\0\0')
        offset = len(header) + count * 36 + len(payload)
        directory += struct.pack('<9I', offset, len(raw), i, 18, 3100, 710, 116, 0, 0)
        payload += raw
    return header + directory + payload


def tone(n=30000, step=7):
    return b''.join(struct.pack('<h', ((k * step) % 2000) - 1000) for k in range(n))


class SoundCatalogTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = Path(self.tmp.name)
        self.pack, self.install, self.out = root / 'pack', root / 'install', root / 'out'
        (self.pack / 'Sound').mkdir(parents=True)
        (self.pack / 'Music').mkdir()
        car = (sc.THIRD / 'car.pcm').read_bytes()
        (self.pack / 'Sound/Sound.dat').write_bytes(bank({0: tone(), 2: car, 0x28: car[:44100] + bytes(200)}))
        (self.pack / 'Sound/Click.raw').write_bytes(tone(5000))
        (self.pack / 'Music/0.mp3').write_bytes(b'\xff\xfb' * 100)
        (self.pack / 'Music/1.mp3').write_bytes(b'\xff\xfb' * 50000)
        stem = sc.phrase_stems()[0]
        (self.install / 'Samples/Male').mkdir(parents=True)
        (self.install / 'Samples/Male' / f'{stem}.wav').write_bytes(b'RIFF-not-copied')
        self.stem = stem

    def tearDown(self):
        self.tmp.cleanup()

    def test_rows_status_credits_and_players(self):
        rows, counts = sc.build(self.pack, self.out, self.install)
        by = {(r.name, r.file): r for r in rows}
        self.assertEqual(by[('Slot 00', 'Sound/Sound.dat')].status, 'pack')
        self.assertEqual(by[('Slot 00', 'Sound/Sound.dat')].licence, 'CC0-1.0')
        car = by[('Slot 02', 'Sound/Sound.dat')]
        self.assertEqual(car.status, 'recording')
        self.assertIn('craigsmith', car.source)
        self.assertEqual(car.licence, 'CC0-1.0')
        edit = by[('Slot 28', 'Sound/Sound.dat')]
        self.assertEqual(edit.status, 'recording')
        self.assertIn('edit of', edit.source)
        self.assertEqual(by[('Slot 0F', 'Sound/Sound.dat')].status, 'silent')
        self.assertEqual(by[('Click.raw', 'Sound/Click.raw')].status, 'pack')
        self.assertEqual(by[('0.mp3', 'Music/0.mp3')].status, 'silent', 'a few frames are the placeholder')
        self.assertEqual(by[('1.mp3', 'Music/1.mp3')].status, 'pack')
        male = by[(f'{self.stem}.wav', f'Samples/Male/{self.stem}.wav')]
        female = by[(f'{self.stem}.wav', f'Samples/Female/{self.stem}.wav')]
        self.assertEqual(male.status, 'original', 'the pack has no voices: the install\'s recording plays')
        self.assertEqual(female.status, 'missing')
        self.assertIn('Phrase 02', male.event)
        # every bank slot is listed once, with what plays it
        slots = [r for r in rows if r.file == 'Sound/Sound.dat']
        self.assertEqual(len(slots), sc.SLOTS)
        self.assertIn('Tram', by[('Slot 01', 'Sound/Sound.dat')].event)
        self.assertIn('vehicle_rec', by[('Slot 04', 'Sound/Sound.dat')].code)
        page = (self.out / 'index.html').read_text(encoding='utf-8')
        self.assertIn('Original recording (your install)', page)
        self.assertIn('<audio', page)
        media = sorted(p.name for p in (self.out / 'media').iterdir())
        self.assertTrue(any(n.endswith('.wav') for n in media))
        self.assertTrue(any(n.endswith('.mp3') for n in media))
        self.assertFalse(any(self.stem in n for n in media), 'nothing of the install is copied')
        for p in (self.out / 'media').iterdir():
            self.assertNotEqual(p.read_bytes(), b'RIFF-not-copied')
        self.assertEqual(sum(counts.values()), len(rows))

    def test_code_tables_and_credits(self):
        self.assertEqual(len(sc.phrase_stems()), 0x4A)
        stems = sc.organiser_stems()
        self.assertEqual(len(stems), 9)
        self.assertTrue(all(code.startswith('-') for code, _ in stems))
        paths = sc.prisoner_paths()
        self.assertEqual(len(paths), 9, 'three outcomes for the man and both spellings of the woman')
        rec = sc.recordings()
        self.assertEqual(sc.short_licence(rec['car.pcm']['licence']), 'CC0-1.0')
        self.assertEqual(sc.short_licence(rec['construction/Jackhammer.pcm']['licence']), 'CC BY 3.0')
        self.assertEqual(sc.short_licence(rec['construction/Saw.pcm']['licence']), 'CC BY 4.0')
        self.assertTrue(rec['debris.pcm']['url'].startswith('https://freesound.org/'))

    def test_refuses_an_output_inside_the_repository(self):
        with self.assertRaises(SystemExit):
            sc.main([str(self.pack), str(sc.ROOT / 'tools' / 'sound-page-test')])
        self.assertFalse((sc.ROOT / 'tools' / 'sound-page-test').exists())


if __name__ == '__main__':
    unittest.main()
