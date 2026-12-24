#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Make voice takes with OpenAI text-to-speech from a line script (run by the project owner only).

    python tools/voice_generate.py LINES.csv VOICES.md --out RAW_FOLDER [--takes 3] [--only PATTERN] [--dry-run]

LINES.csv has the columns folder, file, voice (male / female / none), speaker, situation, line, direction,
target_seconds, notes. VOICES.md holds one base voice description for the male set and one for the female set,
plus shared rules (sections `## Male`, `## Female` and `## Shared rules`; a line `voice: NAME` inside the male or
female section names the OpenAI voice). The instructions sent with a clip are: base voice, shared rules,
situation, delivery, the line and the target duration; the input is the line itself.

Takes are saved as `RAW_FOLDER/<folder>/<stem>.take<N>.wav`. A take that already exists is skipped, so the
command can be run again after an interruption. Every new take is logged in `RAW_FOLDER/generation-log.jsonl`
(model, voice, input, instructions, file hash), which tools/voice_pack.py reads for the pack's credits.

The API key is read from the OPENAI_API_KEY environment variable only and is never written anywhere.
`--dry-run` prints the prompts and the character count and makes no network call.

Keep RAW_FOLDER outside every git checkout (checked) and outside the game install. The speech models this uses
are announced by OpenAI to shut down on 2027-01-06; check the current docs before a run.
"""
import argparse
import csv
import datetime
import fnmatch
import hashlib
import json
import os
import pathlib
import sys
import time
import urllib.error
import urllib.request

ENDPOINT = 'https://api.openai.com/v1/audio/speech'
DEFAULT_MODEL = 'gpt-4o-mini-tts-2025-12-15'
# Models of the speech endpoint that accept the `instructions` field (tts-1 and tts-1-hd do not).
INSTRUCTION_MODELS = ('gpt-4o-mini-tts', 'gpt-4o-mini-tts-2025-12-15', 'gpt-4o-mini-tts-2025-03-20')
VOICES = ('alloy', 'ash', 'ballad', 'coral', 'echo', 'fable', 'nova', 'onyx', 'sage', 'shimmer', 'verse',
          'marin', 'cedar')
DEFAULT_VOICES = {'male': 'cedar', 'female': 'marin'}
MAX_CHARS = 4096
COLUMNS = ('folder', 'file', 'voice', 'speaker', 'situation', 'line', 'direction', 'target_seconds', 'notes')
LOG = 'generation-log.jsonl'


class ScriptError(ValueError):
    pass


def read_lines(path):
    """The rows of a line script (UTF-8, an Excel byte-order mark allowed), checked."""
    with open(path, encoding='utf-8-sig', newline='') as fh:
        reader = csv.DictReader(fh)
        missing = [c for c in COLUMNS if c not in (reader.fieldnames or ())]
        if missing:
            raise ScriptError(f'{path}: missing columns {", ".join(missing)}')
        rows = []
        seen = set()
        for n, row in enumerate(reader, start=2):
            row = {k: (row.get(k) or '').strip() for k in COLUMNS}
            if not any(row.values()):
                continue
            row['voice'] = row['voice'].lower()
            if row['voice'] not in ('male', 'female', 'none'):
                raise ScriptError(f'{path} line {n}: voice must be male, female or none, not {row["voice"]!r}')
            if not row['folder'] or not row['file']:
                raise ScriptError(f'{path} line {n}: folder and file are required')
            if not row['file'].lower().endswith('.wav') or '/' in row['file'] or '\\' in row['file']:
                raise ScriptError(f'{path} line {n}: file must be a plain .wav name, not {row["file"]!r}')
            row['folder'] = row['folder'].replace('\\', '/').strip('/')
            if '..' in row['folder'].split('/'):
                raise ScriptError(f'{path} line {n}: folder must stay inside the pack')
            try:
                row['target_seconds'] = float(row['target_seconds'] or 0)
            except ValueError:
                raise ScriptError(f'{path} line {n}: target_seconds is not a number') from None
            if row['voice'] != 'none' and not row['line']:
                raise ScriptError(f'{path} line {n}: a voiced clip needs a line')
            key = pack_path(row).lower()
            if key in seen:
                raise ScriptError(f'{path} line {n}: {pack_path(row)} appears twice')
            seen.add(key)
            rows.append(row)
    return rows


def pack_path(row):
    return f'{row["folder"]}/{row["file"]}'


def stem(row):
    return row['file'][:-4]


def unwrap(lines):
    """Markdown-style text: lines of a paragraph joined with spaces, paragraphs and list items kept apart."""
    paras, cur = [], []
    for line in lines:
        line = line.strip()
        if not line or line.startswith(('- ', '* ')):
            if cur:
                paras.append(' '.join(cur))
            cur = [line] if line else []
        else:
            cur.append(line)
    if cur:
        paras.append(' '.join(cur))
    return '\n\n'.join(p for p in paras if p)


def read_voices(path):
    """{'male': (voice, description), 'female': (voice, description), 'shared': text} from VOICES.md."""
    sections = {}
    current = None
    for raw in pathlib.Path(path).read_text(encoding='utf-8-sig').splitlines():
        if raw.startswith('## '):
            title = raw[3:].strip().lower()
            current = next((k for k in ('female', 'male', 'shared') if title.startswith(k)), None)
            if current is not None:
                sections[current] = []
            continue
        if raw.startswith('# '):
            current = None
            continue
        if current is not None:
            sections[current].append(raw)
    out = {}
    for key in ('male', 'female', 'shared'):
        if key not in sections:
            raise ScriptError(f'{path}: no "## {key.title()}" section')
        voice = None
        text = []
        for line in sections[key]:
            label, _, value = line.partition(':')
            if key != 'shared' and label.strip().lower() in ('voice', 'openai voice') and value.strip():
                voice = value.strip().strip('`').lower()
            else:
                text.append(line)
        body = unwrap(text)
        if not body:
            raise ScriptError(f'{path}: the {key} section is empty')
        out[key] = body if key == 'shared' else (voice, body)
    return out


def instructions(row, voices):
    _, base = voices[row['voice']]
    parts = [base, voices['shared']]
    if row['situation']:
        parts.append(f'Situation: {row["situation"]}')
    if row['direction']:
        parts.append(f'Delivery: {row["direction"]}')
    parts.append(f'Spoken dialogue: {row["line"]}')
    if row['target_seconds'] > 0:
        parts.append(f'Target duration: {row["target_seconds"]:g} seconds.')
    return '\n\n'.join(parts)


def selected(rows, patterns):
    """The voiced rows whose pack path or file name matches one of the patterns (case-insensitive)."""
    out = []
    for row in rows:
        if row['voice'] == 'none':
            continue
        names = (pack_path(row).lower(), row['file'].lower())
        if not patterns or any(fnmatch.fnmatchcase(n, p.lower().replace('\\', '/')) for p in patterns for n in names):
            out.append(row)
    return out


def take_path(out, row, take):
    return pathlib.Path(out) / row['folder'] / f'{stem(row)}.take{take}.wav'


def inside_git_checkout(path):
    path = pathlib.Path(path).resolve()
    return any((p / '.git').exists() for p in (path, *path.parents))


def request_speech(api_key, model, voice, text, instr, opener=urllib.request.urlopen, timeout=120):
    """One POST to the speech endpoint; the WAV bytes."""
    body = {'model': model, 'voice': voice, 'input': text, 'response_format': 'wav'}
    if instr:
        body['instructions'] = instr
    req = urllib.request.Request(ENDPOINT, data=json.dumps(body).encode('utf-8'), method='POST',
                                 headers={'Authorization': f'Bearer {api_key}', 'Content-Type': 'application/json'})
    with opener(req, timeout=timeout) as resp:
        return resp.read()


def call_with_retry(fn, tries=4, sleep=time.sleep):
    for attempt in range(tries):
        try:
            return fn()
        except urllib.error.HTTPError as e:
            detail = ''
            try:
                detail = e.read().decode('utf-8', 'replace')[:500]
            except Exception:
                pass
            finally:
                e.close()
            if e.code not in (408, 409, 429, 500, 502, 503, 504) or attempt == tries - 1:
                raise SystemExit(f'OpenAI answered {e.code}: {detail or e.reason}') from None
        except urllib.error.URLError as e:
            if attempt == tries - 1:
                raise SystemExit(f'network error: {e.reason}') from None
        sleep(2 ** attempt * 2)
    raise AssertionError('unreachable')


def plan(rows, voices, args):
    """[(row, voice name, instructions)] for the chosen rows; checks lengths and voice names."""
    out = []
    for row in rows:
        voice = getattr(args, f'{row["voice"]}_voice') or voices[row['voice']][0] or DEFAULT_VOICES[row['voice']]
        if voice not in VOICES:
            raise ScriptError(f'unknown OpenAI voice {voice!r} for {pack_path(row)} (known: {", ".join(VOICES)})')
        instr = instructions(row, voices)
        if len(instr) > MAX_CHARS or len(row['line']) > MAX_CHARS:
            raise ScriptError(f'{pack_path(row)}: the prompt is longer than {MAX_CHARS} characters')
        out.append((row, voice, instr))
    return out


def main(argv=None, opener=urllib.request.urlopen, sleep=time.sleep, environ=os.environ):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('lines', type=pathlib.Path, help='the line script (lines.csv)')
    parser.add_argument('voices', type=pathlib.Path, help='the base voices (voices.md)')
    parser.add_argument('--out', type=pathlib.Path, required=True, help='folder for the raw takes (outside every repository)')
    parser.add_argument('--takes', type=int, default=3, help='takes per clip (default 3)')
    parser.add_argument('--only', action='append', default=[], metavar='PATTERN',
                        help='only clips whose file or folder/file matches, e.g. "OnlyThisMuch.wav" or "Samples/Male/*" (repeatable)')
    parser.add_argument('--model', default=DEFAULT_MODEL, help=f'speech model (default {DEFAULT_MODEL})')
    parser.add_argument('--male-voice', help='override the male voice of VOICES.md')
    parser.add_argument('--female-voice', help='override the female voice of VOICES.md')
    parser.add_argument('--dry-run', action='store_true', help='print the prompts and the character count; no network call')
    args = parser.parse_args(argv)
    if args.takes < 1:
        parser.error('--takes must be at least 1')
    if args.model not in INSTRUCTION_MODELS:
        parser.error(f'--model must accept instructions: {", ".join(INSTRUCTION_MODELS)}')
    try:
        rows = selected(read_lines(args.lines), args.only)
        jobs = plan(rows, read_voices(args.voices), args)
    except ScriptError as e:
        raise SystemExit(str(e)) from None
    if not jobs:
        raise SystemExit('no voiced clip matches')
    if inside_git_checkout(args.out):
        raise SystemExit(f'{args.out} is inside a git checkout; choose a folder outside every repository')
    todo = [(row, voice, instr, take) for row, voice, instr in jobs for take in range(1, args.takes + 1)
            if not take_path(args.out, row, take).is_file()]
    chars = sum(len(row['line']) + len(instr) for row, _, instr, _ in todo)
    seconds = sum(row['target_seconds'] for row, _, _, _ in todo)
    if args.dry_run:
        for row, voice, instr in jobs:
            print(f'=== {pack_path(row)}  voice {voice}  model {args.model}')
            print(f'input: {row["line"]}')
            print('instructions:')
            print(instr)
            print()
    print(f'{len(jobs)} clips, {len(todo)} takes to make ({len(jobs) * args.takes - len(todo)} already there); '
          f'{chars} characters to send (input and instructions), about {seconds:.0f} seconds of speech.')
    if args.dry_run:
        print('Dry run: nothing was sent. Check the current prices on the OpenAI pricing page.')
        return 0
    key = environ.get('OPENAI_API_KEY', '').strip()
    if not key:
        raise SystemExit('set OPENAI_API_KEY first (see HOW-TO); nothing was sent')
    log = pathlib.Path(args.out) / LOG
    for i, (row, voice, instr, take) in enumerate(todo, start=1):
        path = take_path(args.out, row, take)
        print(f'[{i}/{len(todo)}] {pack_path(row)} take {take}', flush=True)
        data = call_with_retry(lambda: request_speech(key, args.model, voice, row['line'], instr, opener), sleep=sleep)
        if data[:4] != b'RIFF' or data[8:12] != b'WAVE':
            raise SystemExit(f'{pack_path(row)}: the answer was not a WAV file ({len(data)} bytes)')
        path.parent.mkdir(parents=True, exist_ok=True)
        part = path.with_name(path.name + '.part')
        part.write_bytes(data)
        os.replace(part, path)
        entry = {'time': datetime.datetime.now(datetime.timezone.utc).isoformat(timespec='seconds'),
                 'file': pack_path(row), 'take': take, 'path': path.relative_to(args.out).as_posix(),
                 'service': 'OpenAI text-to-speech', 'endpoint': ENDPOINT, 'model': args.model, 'voice': voice,
                 'input': row['line'], 'instructions': instr, 'sha256': hashlib.sha256(data).hexdigest()}
        with log.open('a', encoding='utf-8') as fh:
            fh.write(json.dumps(entry, ensure_ascii=False) + '\n')
    print(f'done: {len(todo)} takes in {args.out}')
    return 0


if __name__ == '__main__':
    sys.exit(main())
