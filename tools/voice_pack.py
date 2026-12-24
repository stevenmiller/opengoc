#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Clean raw voice takes into game-ready clips in the pack layout.

    python tools/voice_pack.py RAW_FOLDER OUT_FOLDER [--lines lines.csv] [--picks picks.csv]
    python tools/voice_pack.py --single TAKE.wav --as Samples/Male/OnlyThisMuch.wav OUT_FOLDER [--lines lines.csv]

RAW_FOLDER is the output of tools/voice_generate.py (`<folder>/<stem>.take<N>.wav`, any rate and channel count;
`.mp3` takes too when FFmpeg is on PATH). picks.csv has the columns `file` (the pack path, e.g.
`Samples/Male/Extort1.wav`) and `take` (a number); clips without a pick use their first take.

Each clip becomes mono 16-bit PCM at 22,050 Hz: resampled, leading and trailing silence trimmed, a 5 ms fade in
and a 20 ms fade out, its loudness set to TARGET_LUFS (ITU-R BS.1770 integrated loudness) with a short look-ahead
limiter keeping the peaks below -1 dBFS. It is written as OUT_FOLDER/<folder>/<file>, with the file name of the
line script (the name the game asks for). Clips far longer than their target_seconds, or longer than 4 seconds
outside the tutorials, are reported.

OUT_FOLDER/voice-pack.json records each clip's source take, model and voice (from the generation log) and the
note that the voices are AI-generated; tools/make_art_pack.py --voices copies the clips and that note into a pack.
"""
import argparse
import csv
import fnmatch
import json
import pathlib
import re
import shutil
import struct
import subprocess
import sys

import numpy as np

RATE = 22050
# Integrated loudness of every clip, chosen 2026-12-22 to sit with the original voices (measured privately from an
# install copy; no measurement is kept here). The limiter below holds the peaks under -1 dBFS.
TARGET_LUFS = -14.0
PEAK = 10 ** (-1 / 20)  # -1 dBFS
FADE_IN = 0.005
FADE_OUT = 0.020
LONG_LINE = 4.0
TAKE = re.compile(r'^(?P<stem>.+)\.take(?P<take>\d+)\.(?P<ext>wav|mp3)$', re.IGNORECASE)
MANIFEST = 'voice-pack.json'


class AudioError(ValueError):
    pass


def read_wav(data):
    """(samples as float64 frames x channels in -1..1, rate) of a RIFF WAVE: PCM 8/16/24/32-bit or float 32/64,
    WAVE_FORMAT_EXTENSIBLE too. A streamed header (data size 0 or past the end) reads to the end of the file."""
    if len(data) < 12 or data[:4] != b'RIFF' or data[8:12] != b'WAVE':
        raise AudioError('not a RIFF WAVE file')
    fmt = None
    pos = 12
    body = None
    while pos + 8 <= len(data):
        cid = data[pos:pos + 4]
        size, = struct.unpack_from('<I', data, pos + 4)
        start = pos + 8
        if cid == b'fmt ':
            fmt = data[start:start + size]
        elif cid == b'data':
            end = start + size if 0 < size <= len(data) - start else len(data)
            body = data[start:end]
            break
        pos = start + size + (size & 1)
    if fmt is None or len(fmt) < 16 or body is None:
        raise AudioError('no fmt or data chunk')
    tag, channels, rate, _, align, bits = struct.unpack_from('<HHIIHH', fmt)
    if tag == 0xFFFE and len(fmt) >= 26:
        tag, = struct.unpack_from('<H', fmt, 24)
    if channels < 1 or rate < 1 or bits % 8 or align != channels * bits // 8:
        raise AudioError(f'unsupported layout: {channels} channels, {bits} bits, block {align}')
    width = bits // 8
    body = body[:len(body) // align * align]
    if tag == 1 and width == 1:
        x = (np.frombuffer(body, np.uint8).astype(np.float64) - 128) / 128
    elif tag == 1 and width == 2:
        x = np.frombuffer(body, '<i2').astype(np.float64) / 32768
    elif tag == 1 and width == 3:
        b = np.frombuffer(body, np.uint8).reshape(-1, 3).astype(np.int32)
        v = b[:, 0] | (b[:, 1] << 8) | (b[:, 2] << 16)
        x = np.where(v >= 1 << 23, v - (1 << 24), v).astype(np.float64) / (1 << 23)
    elif tag == 1 and width == 4:
        x = np.frombuffer(body, '<i4').astype(np.float64) / 2 ** 31
    elif tag == 3 and width in (4, 8):
        x = np.frombuffer(body, '<f4' if width == 4 else '<f8').astype(np.float64)
    else:
        raise AudioError(f'unsupported sample format {tag} with {bits} bits')
    return x.reshape(-1, channels), rate


def wav_bytes(samples, rate=RATE):
    """Mono 16-bit PCM WAV of float samples in -1..1."""
    pcm = np.clip(np.round(np.asarray(samples, np.float64) * 32767), -32768, 32767).astype('<i2').tobytes()
    return (b'RIFF' + struct.pack('<I', 36 + len(pcm)) + b'WAVE'
            + b'fmt ' + struct.pack('<IHHIIHH', 16, 1, 1, rate, rate * 2, 2, 16)
            + b'data' + struct.pack('<I', len(pcm)) + pcm)


def load(path, ffmpeg='ffmpeg'):
    path = pathlib.Path(path)
    if path.suffix.lower() == '.mp3':
        exe = shutil.which(ffmpeg)
        if not exe:
            raise AudioError(f'{path.name}: MP3 needs FFmpeg on PATH (or --ffmpeg EXE)')
        run = subprocess.run([exe, '-v', 'error', '-i', str(path), '-f', 'wav', '-acodec', 'pcm_s16le', '-'],
                             capture_output=True, check=False)
        if run.returncode:
            raise AudioError(f'{path.name}: FFmpeg failed: {run.stderr.decode("utf-8", "replace")[:300]}')
        return read_wav(run.stdout)
    return read_wav(path.read_bytes())


def resample(x, rate, new_rate=RATE):
    """Band-limited resampling of mono float samples (FFT, with zero padding against wrap-around)."""
    if rate == new_rate or len(x) == 0:
        return np.asarray(x, np.float64)
    pad = int(rate * 0.05)
    padded = np.concatenate([np.zeros(pad), x, np.zeros(pad)])
    n = len(padded)
    m = int(round(n * new_rate / rate))
    spec = np.fft.rfft(padded)
    out = np.zeros(m // 2 + 1, complex)
    k = min(len(spec), len(out))
    out[:k] = spec[:k]
    if new_rate < rate and m % 2 == 0:
        out[-1] = out[-1].real  # the new Nyquist bin of a real signal
    y = np.fft.irfft(out, m) * (m / n)
    cut = int(round(pad * new_rate / rate))
    length = int(round(len(x) * new_rate / rate))
    return y[cut:cut + length]


def _biquad_response(b, a, n):
    w = np.exp(-1j * np.pi * np.arange(n // 2 + 1) / (n // 2))
    return (b[0] + b[1] * w + b[2] * w * w) / (a[0] + a[1] * w + a[2] * w * w)


def k_weighting(rate):
    """The two BS.1770 K-weighting biquads (shelf, high-pass) for any sample rate: [(b, a), (b, a)], in the
    bilinear form that reproduces the standard's 48 kHz coefficients."""
    f0, gain, q = 1681.974450955533, 3.999843853973347, 0.7071752369554196
    k = np.tan(np.pi * f0 / rate)
    vh = 10 ** (gain / 20)
    vb = vh ** 0.4996667741545416
    a0 = 1 + k / q + k * k
    shelf = ([(vh + vb * k / q + k * k) / a0, 2 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0],
             [1.0, 2 * (k * k - 1) / a0, (1 - k / q + k * k) / a0])
    f0, q = 38.13547087602444, 0.5003270373238773
    k = np.tan(np.pi * f0 / rate)
    a0 = 1 + k / q + k * k
    high_pass = ([1.0, -2.0, 1.0], [1.0, 2 * (k * k - 1) / a0, (1 - k / q + k * k) / a0])
    return [shelf, high_pass]


def loudness(x, rate):
    """BS.1770 integrated loudness (LUFS) of mono samples: K-weighted, 400 ms blocks with 75 % overlap, absolute
    gate -70 LUFS and relative gate -10 LU. A clip shorter than one block is measured as one block. -inf if silent."""
    x = np.asarray(x, np.float64)
    if len(x) == 0:
        return float('-inf')
    n = 1 << int(np.ceil(np.log2(len(x) + rate)))  # room for the filters' tails
    spec = np.fft.rfft(x, n)
    for b, a in k_weighting(rate):
        spec *= _biquad_response(b, a, n)
    y = np.fft.irfft(spec, n)[:len(x)]
    block = int(round(0.4 * rate))
    step = int(round(0.1 * rate))
    if len(y) <= block:
        powers = np.array([np.mean(y * y)])
    else:
        sq = np.concatenate([[0.0], np.cumsum(y * y)])
        starts = np.arange(0, len(y) - block + 1, step)
        powers = (sq[starts + block] - sq[starts]) / block
    lufs = lambda p: -0.691 + 10 * np.log10(p) if p > 0 else float('-inf')
    gated = powers[[lufs(p) > -70 for p in powers]]
    if len(gated) == 0:
        return float('-inf')
    rel = lufs(np.mean(gated)) - 10
    gated = gated[[lufs(p) > rel for p in gated]]
    return float(lufs(np.mean(gated)))


def trim(x, rate, floor_db=-50.0, below_peak_db=40.0, lead=0.02, tail=0.06):
    """The part of x from 20 ms before the first sound to 60 ms after the last (10 ms windows louder than the
    larger of floor_db and the loudest window less below_peak_db)."""
    win = max(1, int(rate * 0.01))
    count = len(x) // win
    if count == 0:
        return x
    rms = np.sqrt(np.mean(x[:count * win].reshape(count, win) ** 2, axis=1))
    with np.errstate(divide='ignore'):
        db = 20 * np.log10(np.maximum(rms, 1e-12))
    threshold = max(floor_db, db.max() - below_peak_db)
    loud = np.nonzero(db > threshold)[0]
    if len(loud) == 0:
        return x[:0]
    start = max(0, loud[0] * win - int(lead * rate))
    end = min(len(x), (loud[-1] + 1) * win + int(tail * rate))
    return x[start:end]


def fade(x, rate, fade_in=FADE_IN, fade_out=FADE_OUT):
    x = np.array(x, np.float64)
    a = min(len(x), int(round(fade_in * rate)))
    b = min(len(x), int(round(fade_out * rate)))
    if a:
        x[:a] *= 0.5 - 0.5 * np.cos(np.pi * np.arange(a) / a)
    if b:
        x[len(x) - b:] *= 0.5 + 0.5 * np.cos(np.pi * (np.arange(b) + 1) / b)
    return x


def db(v):
    return 20 * np.log10(v) if v > 0 else float('-inf')


def limit(x, rate, ceiling=PEAK, lookahead=0.0015, release=0.06):
    """x with its peaks held under `ceiling` by a look-ahead gain envelope (no clipping), and the largest gain
    reduction in dB. The envelope never exceeds the gain each sample needs: a minimum over the look-ahead window,
    a smooth release, then a moving average over the same window."""
    x = np.asarray(x, np.float64)
    if len(x) == 0:
        return x, 0.0
    need = np.minimum(1.0, ceiling / np.maximum(np.abs(x), 1e-12))
    if need.min() >= 1.0:
        return x, 0.0
    span = max(1, int(round(lookahead * rate)))
    # g1[k] = the least need over k..k+span-1, from k = -(span - 1) so the average below starts covered
    padded = np.concatenate([np.ones(span - 1), need, np.ones(span - 1)])
    g1 = np.lib.stride_tricks.sliding_window_view(padded, span).min(axis=1)
    coef = 1 - np.exp(-1 / (release * rate))
    g2 = np.empty_like(g1)
    g = 1.0
    for i, v in enumerate(g1.tolist()):
        g = min(v, g + (1 - g) * coef)
        g2[i] = g
    g3 = np.convolve(g2, np.ones(span) / span, 'valid')
    return x * g3, float(-db(g3.min()))


def process(frames, rate, target_lufs=TARGET_LUFS):
    """(clean mono 22,050 Hz samples, report dict) of one take."""
    if frames.ndim == 1:
        frames = frames[:, None]
    report = {'in_rate': rate, 'in_channels': int(frames.shape[1]), 'in_seconds': round(len(frames) / rate, 3),
              'in_peak_dbfs': round(db(float(np.max(np.abs(frames)))) if len(frames) else float('-inf'), 1)}
    mono = frames.mean(axis=1)
    report['in_lufs'] = round(loudness(mono, rate), 1)
    x = trim(resample(mono - mono.mean(), rate), RATE)
    if len(x) < RATE * 0.05:
        raise AudioError('no sound found (silent take?)')
    x = fade(x, RATE)
    gain = 10 ** ((target_lufs - loudness(x, RATE)) / 20)
    # Limiting lowers the loudness a little; raise the gain by the shortfall and limit again (at most 12 dB).
    for _ in range(4):
        y, reduction = limit(x * gain, RATE)
        short = target_lufs - loudness(y, RATE)
        if abs(short) < 0.1 or reduction >= 12:
            break
        gain *= 10 ** (short / 20)
    report.update(target_lufs=target_lufs, seconds=round(len(y) / RATE, 3), lufs=round(loudness(y, RATE), 1),
                  peak_dbfs=round(db(float(np.max(np.abs(y)))), 1), limited_db=round(reduction, 1))
    return y, report


def warnings(report, row, path):
    out = []
    target = (row or {}).get('target_seconds') or 0
    if target and report['seconds'] > max(target * 1.4, target + 0.75):
        out.append(f'{report["seconds"]:.2f} s, far longer than the target {target:g} s')
    if not path.lower().startswith('tutorials/') and report['seconds'] > LONG_LINE:
        out.append(f'{report["seconds"]:.2f} s, longer than {LONG_LINE:g} s (the speech queue waits for it)')
    if report['limited_db'] > 9:
        out.append(f'peaks held down by {report["limited_db"]} dB: listen for a squashed sound')
    if report['lufs'] < report['target_lufs'] - 1.5:
        out.append(f'{report["lufs"]} LUFS, quieter than the target')
    if report['in_peak_dbfs'] > -0.1:
        out.append('the take touches full scale: listen for clipping')
    return out


def read_picks(path):
    picks = {}
    if path is None:
        return picks
    with open(path, encoding='utf-8-sig', newline='') as fh:
        for n, row in enumerate(csv.DictReader(fh), start=2):
            file = (row.get('file') or '').strip().replace('\\', '/')
            if (row.get('folder') or '').strip():
                file = row['folder'].strip().replace('\\', '/').strip('/') + '/' + file
            take = (row.get('take') or '').strip()
            if not file:
                continue
            if not take.isdigit():
                raise SystemExit(f'{path} line {n}: take must be a number')
            picks[file.lower()] = int(take)
    return picks


def find_takes(raw):
    """{pack path lower: (pack path, {take: file})} of RAW_FOLDER."""
    found = {}
    for p in sorted(pathlib.Path(raw).rglob('*')):
        m = TAKE.match(p.name)
        if not m or not p.is_file():
            continue
        folder = p.parent.relative_to(raw).as_posix()
        rel = f'{folder}/{m["stem"]}.wav' if folder != '.' else f'{m["stem"]}.wav'
        entry = found.setdefault(rel.lower(), (rel, {}))
        entry[1].setdefault(int(m['take']), p)
    return found


def read_log(raw):
    """{take path relative to RAW (posix, lower): log entry} from the generation log."""
    log = pathlib.Path(raw) / 'generation-log.jsonl'
    entries = {}
    if log.is_file():
        for line in log.read_text(encoding='utf-8').splitlines():
            if line.strip():
                e = json.loads(line)
                entries[e.get('path', '').lower()] = e
    return entries


def write_clip(out, rel, samples):
    path = pathlib.Path(out) / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(wav_bytes(samples))
    return path


def describe(report):
    return (f'in {report["in_rate"]} Hz {report["in_channels"]} ch {report["in_seconds"]:.2f} s '
            f'peak {report["in_peak_dbfs"]} dBFS {report["in_lufs"]} LUFS -> '
            f'out {RATE} Hz 1 ch 16-bit {report["seconds"]:.2f} s peak {report["peak_dbfs"]} dBFS {report["lufs"]} LUFS'
            f' (peaks limited {report["limited_db"]} dB)')


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('raw', nargs='?', type=pathlib.Path, help='folder of raw takes (voice_generate.py --out)')
    parser.add_argument('out', type=pathlib.Path, help='output folder in the pack layout')
    parser.add_argument('--lines', type=pathlib.Path, help='the line script: file names and target lengths')
    parser.add_argument('--picks', type=pathlib.Path, help='picks.csv with file and take columns')
    parser.add_argument('--only', action='append', default=[], metavar='PATTERN', help='only matching clips (repeatable)')
    parser.add_argument('--single', type=pathlib.Path, help='clean one take (WAV or MP3) instead of a raw folder')
    parser.add_argument('--as', dest='as_path', help='with --single: its pack path, e.g. Samples/Male/OnlyThisMuch.wav')
    parser.add_argument('--model', default='unknown', help='with --single: the model it was made with (for the credits)')
    parser.add_argument('--voice', default='unknown', help='with --single: the OpenAI voice it was made with')
    parser.add_argument('--target-lufs', type=float, default=TARGET_LUFS, help=f'loudness (default {TARGET_LUFS:g})')
    parser.add_argument('--ffmpeg', default='ffmpeg', help='FFmpeg for MP3 takes')
    args = parser.parse_args(argv)
    if (args.single is None) == (args.raw is None):
        parser.error('give either RAW_FOLDER or --single TAKE')
    if args.single is not None and not args.as_path:
        parser.error('--single needs --as <pack path>')
    rows = {}
    if args.lines is not None:
        sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))  # also under python -I
        from voice_generate import read_lines, pack_path
        rows = {pack_path(r).lower(): r for r in read_lines(args.lines)}
    jobs = []  # (pack path, take number, source path, log entry)
    if args.single is not None:
        rel = args.as_path.replace('\\', '/').strip('/')
        row = rows.get(rel.lower())
        rel = f'{row["folder"]}/{row["file"]}' if row else rel
        jobs.append((rel, None, args.single, {'model': args.model, 'voice': args.voice,
                                              'service': 'OpenAI text-to-speech'}))
    else:
        found = find_takes(args.raw)
        log = read_log(args.raw)
        picks = read_picks(args.picks)
        for key, (rel, takes) in sorted(found.items()):
            row = rows.get(key)
            if rows and row is None:
                print(f'skip {rel}: not in the line script')
                continue
            if row is not None:
                rel = f'{row["folder"]}/{row["file"]}'
            if args.only and not any(fnmatch.fnmatchcase(n, p.lower().replace('\\', '/'))
                                     for p in args.only for n in (key, key.rsplit('/', 1)[-1])):
                continue
            want = picks.pop(key, None)
            if want is not None and want not in takes:
                raise SystemExit(f'{rel}: picked take {want} does not exist (have {sorted(takes)})')
            take = want if want is not None else min(takes)
            src = takes[take]
            jobs.append((rel, take, src, log.get(src.relative_to(args.raw).as_posix().lower(), {})))
        for key in picks:
            print(f'warning: pick {key} has no takes in {args.raw}')
        missing = [r for k, r in rows.items() if r['voice'] != 'none' and k not in found]
        if missing and not args.only:
            print(f'{len(missing)} clips of the script have no takes yet; the game plays the install\'s clips for them')
    if not jobs:
        raise SystemExit('no takes found')
    out = pathlib.Path(args.out)
    manifest_path = out / MANIFEST
    manifest = {'target_lufs': args.target_lufs, 'rate': RATE, 'ai_generated': True, 'clips': {}}
    if manifest_path.is_file():
        manifest['clips'] = json.loads(manifest_path.read_text(encoding='utf-8')).get('clips', {})
    problems = 0
    for rel, take, src, entry in jobs:
        try:
            frames, rate = load(src, args.ffmpeg)
            samples, report = process(frames, rate, args.target_lufs)
        except AudioError as e:
            print(f'FAIL {rel}: {e}')
            problems += 1
            continue
        write_clip(out, rel, samples)
        print(f'{rel}: {describe(report)}')
        for w in warnings(report, rows.get(rel.lower()), rel):
            print(f'  warning: {w}')
        manifest['clips'][rel] = {'source': src.name, 'take': take,
                                  'service': entry.get('service', 'OpenAI text-to-speech'),
                                  'model': entry.get('model', 'unknown'), 'voice': entry.get('voice', 'unknown'),
                                  'seconds': report['seconds'], 'lufs': report['lufs']}
    out.mkdir(parents=True, exist_ok=True)
    manifest_path.write_text(json.dumps(manifest, indent=1, sort_keys=True) + '\n', encoding='utf-8')
    print(f'{len(jobs) - problems} clips written to {out}' + (f', {problems} failed' if problems else ''))
    return 1 if problems else 0


if __name__ == '__main__':
    sys.exit(main())
