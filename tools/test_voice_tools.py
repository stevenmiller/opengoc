# SPDX-License-Identifier: GPL-3.0-or-later
"""Voice tools: line script and prompts, generation (network mocked), clean-up and the pack's --voices option.
Synthetic WAVs only; no game files, no real API call."""
import contextlib
import csv
import io
import json
import pathlib
import struct
import subprocess
import sys
import tempfile
import unittest
import urllib.error
import wave

import numpy as np

import voice_generate as gen
import voice_pack as vp
from sound_samples import voices as pack_voices

TOOLS = pathlib.Path(__file__).resolve().parent
TUT = pathlib.PurePosixPath(pack_voices.PLACES[1])  # the narration folder, as the pack tool knows it

VOICES_MD = """# Voices

## Male
voice: ash
A tired dock worker
with a low, rough voice.

## Female
OpenAI voice: `coral`
A quick, dry shop clerk.

## Shared rules
Say only the line. No music.

## Notes
Not part of any prompt.
"""


def write_lines(path, rows):
    with open(path, 'w', encoding='utf-8-sig', newline='') as fh:
        w = csv.DictWriter(fh, fieldnames=gen.COLUMNS)
        w.writeheader()
        for r in rows:
            w.writerow({k: r.get(k, '') for k in gen.COLUMNS})


ROWS = [
    {'folder': 'Samples/Male', 'file': 'OkNormal1.wav', 'voice': 'male', 'speaker': 'own hood',
     'situation': 'Agrees to a plan.', 'line': 'Sounds good.', 'direction': 'Easy, relaxed.', 'target_seconds': '2'},
    {'folder': 'Samples/Female', 'file': 'OkNormal1.wav', 'voice': 'female', 'speaker': 'own hood',
     'situation': 'Agrees to a plan.', 'line': 'Sure, why not.', 'direction': 'Light.', 'target_seconds': '1.5'},
    {'folder': 'Sound', 'file': 'Test.wav', 'voice': 'none', 'line': ''},
]


def tone_wav(rate=48000, channels=2, seconds=1.0, lead=0.3, tail=0.4, amp=0.2, hz=220.0, bits=16, tag=1):
    """A WAV of a voice-like burst (harmonics, a syllable envelope) between stretches of near-silence."""
    t = np.arange(int(seconds * rate)) / rate
    env = np.sin(np.pi * t / seconds) ** 0.5 * (0.6 + 0.4 * np.sin(2 * np.pi * 4 * t) ** 2)
    burst = amp * env * sum(np.sin(2 * np.pi * hz * k * t) / k for k in range(1, 6))
    hiss = np.random.default_rng(1).normal(0, 1e-5, int((lead + seconds + tail) * rate))
    x = hiss.copy()
    start = int(lead * rate)
    x[start:start + len(burst)] += burst
    frames = np.repeat(x[:, None], channels, axis=1)
    if tag == 3:
        body = frames.astype('<f4').tobytes()
    elif bits == 16:
        body = np.round(frames * 32767).astype('<i2').tobytes()
    elif bits == 24:
        v = np.round(frames * (2 ** 23 - 1)).astype('<i4').reshape(-1)
        body = b''.join(int(s & 0xFFFFFF).to_bytes(3, 'little') for s in v.tolist())
    else:
        body = (np.round(frames * 127) + 128).astype(np.uint8).tobytes()
    width = bits // 8
    fmt = struct.pack('<HHIIHH', tag, channels, rate, rate * channels * width, channels * width, bits)
    return b'RIFF' + struct.pack('<I', 36 + len(body)) + b'WAVE' + b'fmt ' + struct.pack('<I', 16) + fmt \
        + b'data' + struct.pack('<I', len(body)) + body


class FakeResponse(io.BytesIO):
    def __enter__(self):
        return self

    def __exit__(self, *a):
        return False


class LineScriptTests(unittest.TestCase):
    def test_read_lines_and_voices(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = pathlib.Path(tmp) / 'lines.csv'
            write_lines(path, ROWS)
            rows = gen.read_lines(path)
            self.assertEqual([gen.pack_path(r) for r in rows],
                             ['Samples/Male/OkNormal1.wav', 'Samples/Female/OkNormal1.wav', 'Sound/Test.wav'])
            self.assertEqual(rows[1]['target_seconds'], 1.5)
            write_lines(path, ROWS + [dict(ROWS[0], file='oknormal1.WAV')])
            with self.assertRaisesRegex(gen.ScriptError, 'twice'):
                gen.read_lines(path)
            write_lines(path, [dict(ROWS[0], voice='robot')])
            with self.assertRaisesRegex(gen.ScriptError, 'voice must be'):
                gen.read_lines(path)
            md = pathlib.Path(tmp) / 'voices.md'
            md.write_text(VOICES_MD, encoding='utf-8')
            v = gen.read_voices(md)
            self.assertEqual(v['male'], ('ash', 'A tired dock worker with a low, rough voice.'))
            self.assertEqual(v['female'][0], 'coral')
            self.assertEqual(v['shared'], 'Say only the line. No music.')
            prompt = gen.instructions(rows[0], v)
            order = [prompt.index(s) for s in ('dock worker', 'Say only the line', 'Situation: Agrees',
                                               'Delivery: Easy', 'Spoken dialogue: Sounds good.',
                                               'Target duration: 2 seconds.')]
            self.assertEqual(order, sorted(order))
            self.assertNotIn('Not part of any prompt', prompt)

    def test_only_patterns_ignore_case_and_skip_unvoiced(self):
        rows = [dict(r, target_seconds=0.0) for r in ROWS]
        self.assertEqual(len(gen.selected(rows, [])), 2)
        self.assertEqual([r['folder'] for r in gen.selected(rows, ['samples/female/*'])], ['Samples/Female'])
        self.assertEqual(len(gen.selected(rows, ['OKNORMAL1.wav'])), 2)
        self.assertEqual(gen.selected(rows, ['Test.wav']), [])


class GenerateTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = pathlib.Path(self.tmp.name)
        self.lines, self.voices, self.out = root / 'lines.csv', root / 'voices.md', root / 'raw'
        write_lines(self.lines, ROWS)
        self.voices.write_text(VOICES_MD, encoding='utf-8')
        self.requests = []

    def tearDown(self):
        self.tmp.cleanup()

    def opener(self, req, timeout=None):
        self.requests.append(req)
        return FakeResponse(tone_wav(24000, 1, 0.5))

    def run_main(self, *extra, environ=None, opener=None):
        args = [str(self.lines), str(self.voices), '--out', str(self.out), *extra]
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            gen.main(args, opener=opener or self.opener, sleep=lambda s: None,
                     environ={'OPENAI_API_KEY': 'sk-test-secret'} if environ is None else environ)
        return buf.getvalue()

    def test_dry_run_makes_no_call_and_counts_characters(self):
        def refuse(*a, **k):
            raise AssertionError('network call in a dry run')
        text = self.run_main('--dry-run', environ={}, opener=refuse)
        rows = gen.read_lines(self.lines)
        v = gen.read_voices(self.voices)
        chars = 3 * sum(len(r['line']) + len(gen.instructions(r, v)) for r in rows if r['voice'] != 'none')
        self.assertIn(f'{chars} characters', text)
        self.assertIn('2 clips, 6 takes to make', text)
        self.assertIn('input: Sure, why not.', text)
        self.assertFalse(self.out.exists())

    def test_takes_request_body_log_and_skip(self):
        self.run_main('--takes', '2', '--only', 'Samples/Male/*')
        self.assertEqual(len(self.requests), 2)
        req = self.requests[0]
        self.assertEqual(req.full_url, gen.ENDPOINT)
        self.assertEqual(req.get_header('Authorization'), 'Bearer sk-test-secret')
        body = json.loads(req.data)
        self.assertEqual((body['model'], body['voice'], body['input'], body['response_format']),
                         (gen.DEFAULT_MODEL, 'ash', 'Sounds good.', 'wav'))
        self.assertIn('Spoken dialogue: Sounds good.', body['instructions'])
        takes = sorted(p.name for p in (self.out / 'Samples' / 'Male').iterdir())
        self.assertEqual(takes, ['OkNormal1.take1.wav', 'OkNormal1.take2.wav'])
        log = [json.loads(l) for l in (self.out / gen.LOG).read_text(encoding='utf-8').splitlines()]
        self.assertEqual([(e['file'], e['take'], e['model'], e['voice']) for e in log],
                         [('Samples/Male/OkNormal1.wav', 1, gen.DEFAULT_MODEL, 'ash'),
                          ('Samples/Male/OkNormal1.wav', 2, gen.DEFAULT_MODEL, 'ash')])
        self.assertEqual(log[0]['path'], 'Samples/Male/OkNormal1.take1.wav')
        for p in self.out.rglob('*'):
            if p.is_file():
                self.assertNotIn(b'sk-test-secret', p.read_bytes())
        text = self.run_main('--takes', '2', '--female-voice', 'nova')
        self.assertIn('2 takes to make (2 already there)', text)
        self.assertEqual(len(self.requests), 4)
        self.assertEqual(json.loads(self.requests[-1].data)['voice'], 'nova')

    def test_missing_key_unknown_voice_and_checkout_are_refused(self):
        with self.assertRaisesRegex(SystemExit, 'OPENAI_API_KEY'):
            self.run_main(environ={})
        with self.assertRaisesRegex(SystemExit, 'unknown OpenAI voice'):
            self.run_main('--male-voice', 'robot')
        (pathlib.Path(self.tmp.name) / '.git').mkdir()
        with self.assertRaisesRegex(SystemExit, 'git checkout'):
            self.run_main()
        self.assertEqual(self.requests, [])

    def test_busy_server_is_retried_and_other_errors_stop(self):
        calls = []

        def flaky(req, timeout=None):
            calls.append(req)
            if len(calls) == 1:
                raise urllib.error.HTTPError(req.full_url, 429, 'busy', {}, io.BytesIO(b'slow down'))
            return FakeResponse(tone_wav(24000, 1, 0.5))
        self.run_main('--takes', '1', '--only', 'Samples/Male/*', opener=flaky)
        self.assertEqual(len(calls), 2)

        def bad(req, timeout=None):
            raise urllib.error.HTTPError(req.full_url, 401, 'no', {}, io.BytesIO(b'invalid key'))
        with self.assertRaisesRegex(SystemExit, '401: invalid key'):
            self.run_main('--takes', '1', '--only', 'Samples/Female/*', opener=bad)


class CleanUpTests(unittest.TestCase):
    def test_reads_common_wav_layouts(self):
        ref = float(np.max(np.abs(vp.read_wav(tone_wav(seconds=0.2, tag=3, bits=32))[0])))
        self.assertGreater(ref, 0.2)
        for kw in ({}, {'bits': 24}, {'bits': 8}, {'channels': 1, 'rate': 22050}):
            frames, rate = vp.read_wav(tone_wav(seconds=0.2, **kw))
            self.assertEqual(rate, kw.get('rate', 48000))
            self.assertEqual(frames.shape[1], kw.get('channels', 2))
            self.assertAlmostEqual(float(np.max(np.abs(frames))), ref, delta=0.01 if kw.get('bits') == 8 else 2e-3)
        data = bytearray(tone_wav(seconds=0.2))
        streamed = bytes(data[:40]) + b'\xff\xff\xff\xff' + bytes(data[44:])  # a streamed header's data size
        self.assertEqual(vp.read_wav(streamed)[0].shape, vp.read_wav(bytes(data))[0].shape)
        ext = bytearray(tone_wav(seconds=0.2))
        fmt = struct.pack('<HHIIHHHHI', 0xFFFE, 2, 48000, 192000, 4, 16, 22, 16, 3) + struct.pack('<H', 1) + bytes(14)
        ext = b'RIFF' + struct.pack('<I', 4 + 8 + len(fmt) + len(ext) - 36) + b'WAVE' + b'fmt ' \
            + struct.pack('<I', len(fmt)) + fmt + bytes(ext[36:])
        self.assertEqual(vp.read_wav(ext)[0].shape[1], 2)
        with self.assertRaises(vp.AudioError):
            vp.read_wav(b'not a wav')

    def test_loudness_meter_matches_the_standard(self):
        rate = 48000
        t = np.arange(rate * 5) / rate
        sine = np.sin(2 * np.pi * 997 * t)
        self.assertAlmostEqual(vp.loudness(sine, rate), -3.01, delta=0.02)
        self.assertAlmostEqual(vp.loudness(sine, rate) - vp.loudness(sine / 2, rate), 6.02, delta=0.01)
        self.assertEqual(vp.loudness(np.zeros(rate), rate), float('-inf'))
        (b, a), (hb, ha) = vp.k_weighting(48000)
        np.testing.assert_allclose(b + a[1:], [1.53512485958697, -2.69169618940638, 1.19839281085285,
                                               -1.69065929318241, 0.73248077421585], atol=1e-9)
        np.testing.assert_allclose(ha[1:], [-1.99004745483398, 0.99007225036621], atol=1e-9)

    def test_resample_keeps_pitch_and_level(self):
        rate = 48000
        t = np.arange(rate) / rate
        y = vp.resample(0.5 * np.sin(2 * np.pi * 1000 * t), rate)
        self.assertEqual(len(y), vp.RATE)
        spectrum = np.abs(np.fft.rfft(y))
        self.assertAlmostEqual(np.argmax(spectrum) * vp.RATE / len(y), 1000, delta=1.5)
        self.assertAlmostEqual(float(np.max(np.abs(y[2000:-2000]))), 0.5, delta=0.01)

    def test_process_trims_fades_and_sets_the_level(self):
        frames, rate = vp.read_wav(tone_wav(48000, 2, 1.0, lead=0.5, tail=0.7, amp=0.05))
        x, report = vp.process(frames, rate)
        self.assertAlmostEqual(report['lufs'], vp.TARGET_LUFS, delta=0.3)
        self.assertLessEqual(float(np.max(np.abs(x))), vp.PEAK + 1e-6)
        self.assertTrue(1.0 < report['seconds'] < 1.15, report['seconds'])
        self.assertEqual((report['in_rate'], report['in_channels']), (48000, 2))
        self.assertAlmostEqual(float(x[0]), 0.0, places=6)
        self.assertLess(abs(float(x[-1])), 1e-3)
        spiky = frames.copy()
        spiky[int(0.9 * rate)::4000] = 0.9  # clicks: a high crest factor needs the limiter
        loud, r2 = vp.process(spiky, rate)
        self.assertGreater(r2['limited_db'], 0)
        self.assertLessEqual(float(np.max(np.abs(loud))), vp.PEAK + 1e-6)
        with self.assertRaises(vp.AudioError):
            vp.process(np.zeros((48000, 1)), 48000)

    def test_limiter_never_passes_the_ceiling(self):
        rng = np.random.default_rng(3)
        x = rng.normal(0, 0.5, 30000)
        y, reduction = vp.limit(x, vp.RATE)
        self.assertLessEqual(float(np.max(np.abs(y))), vp.PEAK + 1e-9)
        self.assertGreater(reduction, 0)
        quiet = x * 0.1
        np.testing.assert_array_equal(vp.limit(quiet, vp.RATE)[0], quiet)


class PackTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.tmp.name)
        self.raw = self.root / 'raw'
        male = self.raw / 'Samples' / 'Male'
        male.mkdir(parents=True)
        (male / 'oknormal1.take1.wav').write_bytes(tone_wav(seconds=0.8))
        (male / 'oknormal1.take2.wav').write_bytes(tone_wav(seconds=3.5, hz=180))
        tut = self.raw / TUT
        tut.mkdir(parents=True)
        (tut / '00100.take1.wav').write_bytes(tone_wav(24000, 1, 1.0))
        log = {'path': 'Samples/Male/oknormal1.take2.wav', 'model': 'gpt-test-tts', 'voice': 'ash',
               'service': 'OpenAI text-to-speech'}
        (self.raw / gen.LOG).write_text(json.dumps(log) + '\n', encoding='utf-8')
        self.lines = self.root / 'lines.csv'
        write_lines(self.lines, ROWS + [{'folder': str(TUT), 'file': '00100.wav', 'voice': 'male',
                                         'line': 'Welcome.', 'target_seconds': '1'}])
        self.picks = self.root / 'picks.csv'
        self.picks.write_text('file,take\nSamples/Male/OkNormal1.wav,2\n', encoding='utf-8')
        self.out = self.root / 'clean'

    def tearDown(self):
        self.tmp.cleanup()

    def pack(self, *args):
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            code = vp.main([str(a) for a in args])
        return code, buf.getvalue()

    def test_raw_folder_with_picks_and_script_names(self):
        code, text = self.pack(self.raw, self.out, '--lines', self.lines, '--picks', self.picks)
        self.assertEqual(code, 0, text)
        clip = self.out / 'Samples' / 'Male' / 'OkNormal1.wav'
        self.assertIn('OkNormal1.wav', [p.name for p in clip.parent.iterdir()])  # the script's spelling
        with wave.open(str(clip)) as w:
            self.assertEqual((w.getnchannels(), w.getsampwidth(), w.getframerate()), (1, 2, 22050))
            self.assertGreater(w.getnframes() / 22050, 3.4)  # take 2, the long one
        self.assertIn('far longer than the target 2 s', text)
        self.assertIn('1 clips of the script have no takes yet', text)
        info = json.loads((self.out / vp.MANIFEST).read_text(encoding='utf-8'))
        self.assertTrue(info['ai_generated'])
        self.assertEqual(info['clips']['Samples/Male/OkNormal1.wav']['take'], 2)
        self.assertEqual(info['clips']['Samples/Male/OkNormal1.wav']['model'], 'gpt-test-tts')
        self.assertTrue((self.out / TUT / '00100.wav').is_file())
        self.picks.write_text('file,take\nSamples/Male/OkNormal1.wav,7\n', encoding='utf-8')
        with self.assertRaisesRegex(SystemExit, 'take 7 does not exist'):
            self.pack(self.raw, self.out, '--picks', self.picks)

    def test_single_take(self):
        src = self.root / 'sample.wav'
        src.write_bytes(tone_wav(seconds=1.2))
        code, text = self.pack('--single', src, '--as', 'samples/male/oknormal1.wav', '--lines', self.lines,
                               '--voice', 'ash', self.out)
        self.assertEqual(code, 0)
        self.assertIn('Samples/Male/OkNormal1.wav: in 48000 Hz 2 ch', text)
        info = json.loads((self.out / vp.MANIFEST).read_text(encoding='utf-8'))
        self.assertEqual(info['clips']['Samples/Male/OkNormal1.wav']['voice'], 'ash')

    def test_art_pack_copies_voices_records_them_and_resets(self):
        code, text = self.pack(self.raw, self.out, '--lines', self.lines, '--picks', self.picks)
        self.assertEqual(code, 0, text)
        pack = self.root / 'pack'
        run = lambda *a: subprocess.run([sys.executable, TOOLS / 'make_art_pack.py', pack, *a],
                                        capture_output=True, text=True, cwd=TOOLS)
        done = run('--voices', self.out)
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual((pack / 'Samples' / 'Male' / 'OkNormal1.wav').read_bytes(),
                         (self.out / 'Samples' / 'Male' / 'OkNormal1.wav').read_bytes())
        self.assertTrue((pack / TUT / '00100.wav').is_file())
        # the voices this folder lacks fall back to the install: no placeholder tone for them
        self.assertFalse((pack / 'Samples' / 'Male' / 'Offer.wav').exists())
        self.assertFalse((pack / 'Samples' / 'Female' / 'OkNormal1.wav').exists())
        manifest = (pack / 'manifest.toml').read_text(encoding='utf-8')
        self.assertIn('voice_provenance = "AI-generated speech (2 voice clips), not human recordings', manifest)
        self.assertIn('OpenAI text-to-speech', manifest)
        self.assertIn('(model gpt-test-tts, unknown; voice ash, unknown)', manifest)
        self.assertTrue((pack / pack_voices.MARKER).is_file())
        again = run()
        self.assertEqual(again.returncode, 0, again.stderr)
        self.assertFalse((pack / TUT.parts[0]).exists())
        self.assertFalse((pack / pack_voices.MARKER).exists())
        self.assertNotIn('voice_provenance', (pack / 'manifest.toml').read_text(encoding='utf-8'))
        with wave.open(str(pack / 'Samples' / 'Male' / 'OkNormal1.wav')) as w:
            self.assertLess(w.getnframes(), 22050)  # the default placeholder tone is back

    def test_art_pack_refuses_unconverted_clips(self):
        (self.out / 'Samples' / 'Male').mkdir(parents=True)
        (self.out / vp.MANIFEST).write_text('{"clips": {}}', encoding='utf-8')
        (self.out / 'Samples' / 'Male' / 'Offer.wav').write_bytes(tone_wav(seconds=0.3))
        with self.assertRaisesRegex(ValueError, 'mono 16-bit'):
            pack_voices.clips(self.out)
        (self.out / 'Samples' / 'Male' / 'Offer.wav').unlink()
        (self.out / 'Graphics').mkdir()
        (self.out / 'Graphics' / 'x.wav').write_bytes(vp.wav_bytes(np.zeros(100)))
        with self.assertRaisesRegex(ValueError, 'not a voice place'):
            pack_voices.clips(self.out)


if __name__ == '__main__':
    unittest.main()
