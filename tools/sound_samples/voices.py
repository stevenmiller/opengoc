# SPDX-License-Identifier: GPL-3.0-or-later
"""Optional voice layer of the art generator (`make_art_pack.py --voices DIR`): copies the clips that
tools/voice_pack.py made into the pack and records that they are AI-generated. Standard library only.

Only clips the folder has are copied; every other voice keeps falling back to the install. A rebuild removes the
clips an earlier build copied (only while they are unchanged), so a pack never keeps stale voices.
"""
import hashlib
import json
from pathlib import Path
import shutil
import wave

MARKER = 'voices.sha256'
MANIFEST = 'voice-pack.json'
# Where the game looks for voices: street lines and job errors, prisoner sounds, tutorial narration, sound test.
PLACES = ('samples/', 'tutorials/wav/')
SINGLE = ('sound/test.wav',)
RATE = 22050


def _sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def clips(src):
    """The pack paths (posix) of the WAVs in a voice_pack.py folder, checked: place and format."""
    src = Path(src)
    if not (src / MANIFEST).is_file():
        raise ValueError(f'{src}: no {MANIFEST}; make the folder with tools/voice_pack.py')
    out = []
    for path in sorted(src.rglob('*')):
        if not path.is_file() or path.suffix.lower() != '.wav':
            continue
        rel = path.relative_to(src).as_posix()
        low = rel.lower()
        if not (low.startswith(PLACES) or low in SINGLE):
            raise ValueError(f'{rel}: not a voice place (Samples/..., Tutorials/WAV/..., Sound/Test.wav)')
        try:
            with wave.open(str(path), 'rb') as w:
                fmt = (w.getnchannels(), w.getsampwidth(), w.getframerate(), w.getcomptype())
        except (wave.Error, EOFError) as e:
            raise ValueError(f'{rel}: not a readable WAV ({e})') from None
        if fmt != (1, 2, RATE, 'NONE'):
            raise ValueError(f'{rel}: must be mono 16-bit PCM at {RATE} Hz (run tools/voice_pack.py)')
        out.append(rel)
    if not out:
        raise ValueError(f'{src}: no voice clips')
    return out


def provenance(src, count):
    """The manifest value: AI-generated, by which service, models and voices (from voice-pack.json)."""
    info = json.loads((Path(src) / MANIFEST).read_text(encoding='utf-8'))
    entries = info.get('clips', {}).values()
    models = sorted({e.get('model', 'unknown') for e in entries}) or ['unknown']
    names = sorted({e.get('voice', 'unknown') for e in entries}) or ['unknown']
    services = sorted({e.get('service', 'OpenAI text-to-speech') for e in entries}) or ['OpenAI text-to-speech']
    return (f'AI-generated speech ({count} voice clip{"" if count == 1 else "s"}), not human recordings: made with {", ".join(services)} '
            f'(model {", ".join(models)}; voice {", ".join(names)}) from lines written for OpenGOC, then trimmed, '
            f'converted to {RATE} Hz mono and loudness-matched by tools/voice_pack.py. Disclose this in the credits.')


def reset(root):
    """Remove the clips an earlier --voices build copied, where they are unchanged, and the marker."""
    root = Path(root)
    marker = root / MARKER
    if not marker.is_file():
        return
    for line in marker.read_text(encoding='utf-8').splitlines():
        digest, _, rel = line.partition('  ')
        path = root / rel
        if rel and '..' not in Path(rel).parts and path.is_file() and _sha(path) == digest:
            path.unlink()
            folder = path.parent
            while folder != root and folder.is_dir() and not any(folder.iterdir()):
                folder.rmdir()
                folder = folder.parent
    marker.unlink()


def install(root, src):
    """Copy the clips of `src` into the pack `root` and append their provenance to its manifest."""
    root, src = Path(root), Path(src)
    rels = clips(src)
    lines = []
    for rel in rels:
        dest = root / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src / rel, dest)
        lines.append(f'{_sha(dest)}  {rel}\n')
    (root / MARKER).write_text(''.join(lines), encoding='utf-8')
    value = provenance(src, len(rels)).replace('\\', '\\\\').replace('"', '\\"')
    with (root / 'manifest.toml').open('a', encoding='utf-8') as out:
        out.write(f'voice_provenance = "{value}"\n')
    return len(rels)
