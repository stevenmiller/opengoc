#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Private sounds page: every sound the game plays with a given pack, with a player for each.

    python tools/sound_catalog.py <pack> <private-output-folder> [--install <game dir>]

Writes <out>/index.html and <out>/media/. One row per sound: a player (the pack's own audio), the file or
Sound.dat slot, what event plays it and where (docs/status/sound-inventory.md and the code paths it names),
what the pack's sound is, its source and licence (tools/sound_samples/third_party/ATTRIBUTION.md, the pack
manifest) and whether the game still uses the original's recording there (the pack has no file for it, so a
mixed start reads the install's and a strict start plays nothing).

The pack's audio is copied (as WAV / MP3) into the output; nothing from the install is copied. The install
(`--install`, else OPENGOC_GAME_DIR) is only asked which files exist, so a sound without a replacement has no
player here (a browser does not play another folder's file from a local page anyway).

Keep the output private and outside the repository: it holds pack sounds. Reuses tools/art_catalog.py's
sound-bank reader, inventory parser and waveform drawing.
"""
import argparse
import datetime
import hashlib
import html
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT / 'tools') not in sys.path:
    sys.path.insert(0, str(ROOT / 'tools'))

import art_catalog as ac  # noqa: E402

THIRD = ROOT / 'tools/sound_samples/third_party'
ATTRIBUTION = THIRD / 'ATTRIBUTION.md'
PHRASES_RS = ROOT / 'crates/sim/src/tick/sounds.rs'
JOBCARD_RS = ROOT / 'crates/game/src/organiser/jobcard.rs'
REPORTS_RS = ROOT / 'crates/game/src/organiser/reports.rs'
SLOTS = 75
SYNTH = ('synthesized in code by OpenGOC (tools/sound_samples)', 'CC0-1.0')

# Where the code plays each family (the paths sound-inventory.md names).
CODE = {
    'Weapons and hits — B': 'game/ambient.rs person_sample; sim/tick/sounds.rs sample_of',
    'Explosions and fire — B': 'sim/map_markers.rs create; sim/tick/building_attack.rs; game/ambient.rs queue_sample',
    'Vehicles — B': 'game/ambient.rs vehicle_rec',
    'Ambience and construction': 'game/ambient.rs map_sample',
    'People': 'game/ambient.rs person_sample; sim/tick/sounds.rs sample_of (kinds 4 / 5)',
    'Interface': 'game/main.rs, game/mainmenu.rs -> game/audio.rs (click, not_valid, incoming_message)',
    'Volume test': 'game/organiser/soundopts.rs test_sound -> game/audio.rs',
    'Loading noise': 'game/audio.rs construction_tick',
    'Music': 'game/audio.rs MusicPlayer (music_file, start, start_menu)',
    'Phrases': 'sim/tick/sounds.rs phrase_name / say_xy -> game/audio.rs Speech',
    'Organiser errors': 'game/organiser/jobcard.rs give_sample (orders.rs, law_card.rs, retry.rs) -> Audio::org_sample',
    'Organiser outcomes': 'game/organiser/reports.rs prisoner_sample -> Audio::org_wav',
    'Overview narration': 'game/mainmenu.rs overview_slides',
    'Video': 'game/video.rs Video::open / play',
}

# What the pack's own sound is, by slot (tools/sound_samples/bank.py and effects.py; any place slot not listed falls
# back to its scenery name in bank.PLACES at run time).
PACK_SOUND = {
    0x00: 'electric tram: constant-speed motor and gear whine over the wheels\' hum (loop)',
    0x01: 'tram driver\'s foot gong: two quick strikes of a brass bell',
    0x02: 'old car engine at steady speed (recorded loop)',
    0x03: 'large old truck at steady revs in low gear (recorded loop)',
    0x04: 'car horn: a short honk of a 1964 Chrysler (recording)',
    0x05: 'large old truck: same steady low-gear loop as slot 03',
    0x06: 'train running (loop)',
    0x0A: 'rain on a driveway (street sound, recording)',
    0x07: 'sparrows chirping (street bed) (recording)',
    0x08: 'an American robin singing (street bed) (recording)',
    0x09: 'a northern cardinal singing (street bed) (recording)',
    0x0B: 'a distant dog bark (street bed) (recording)',
    0x0C: 'an antique cash register ringing up a sale (recording)',
    0x0D: 'a shop door opening with its bell, then closing (recording)',
    0x16: 'a roulette ball running round the wheel (recording)',
    0x17: 'a church bell tolling twice (recording)',
    0x18: 'one church bell strike (recording)',
    0x19: 'a platen letterpress running (recording)',
    0x1A: 'three gavel raps (recording)',
    0x1C: 'a hospital trolley rolling down a hallway (recording)',
    0x1D: 'a ticker tape machine ticking (recording)',
    0x1E: 'liquid bubbling and boiling (recording)',
    0x1F: 'deep water bubbles (recording)',
    0x20: 'a newspaper press running (recording)',
    0x21: 'a boxing bell rung once (recording)',
    0x22: 'Morse code over radio static (recording)',
    0x23: 'an old hand bell rung (recording)',
    0x24: 'chalk writing on a blackboard (recording)',
    0x25: 'honky-tonk saloon piano (recording)',
    0x46: 'bed springs creaking (recording)',
    0x47: 'coins counted out by hand (recording)',
    0x48: 'dice shaken and thrown on a wooden table (recording)',
    0x0E: 'car motion accent (short rising tone)',
    0x10: 'train whistle (three-pipe chord)',
    0x11: 'train starting (loop)',
    0x12: 'train fast (loop)',
    0x15: 'car motion accent, high (short rising tone)',
    0x27: 'explosion with debris',
    0x28: 'explosion with debris, earlier fade',
    0x29: 'two pistols (double report)',
    0x2A: 'automatic weapon burst (repeating body)',
    0x2B: 'automatic weapon burst tail',
    0x2C: 'shotgun',
    0x2D: 'pistol',
    0x2E: 'fire (loop)',
    0x3C: 'automatic weapon burst, second set (repeating body)',
    0x3D: 'automatic weapon burst tail, second set',
    0x3E: 'rifle report with a low tail',
    0x45: 'police siren: an old motor siren winding up and down (recording, loop)',
    0x4A: 'window break',
}


def esc(s):
    return html.escape(str(s))


def git_head():
    try:
        return subprocess.run(['git', 'rev-parse', '--short', 'HEAD'], cwd=ROOT, capture_output=True, text=True,
                              check=True).stdout.strip()
    except (OSError, subprocess.CalledProcessError):
        return 'unknown'


# ---------------------------------------------------------------- credits

def recordings():
    """The credited recordings: {pcm file name (relative to third_party): {title, author, url, licence, notes}}."""
    out, cur, names = {}, None, []
    text = ATTRIBUTION.read_text(encoding='utf-8') if ATTRIBUTION.is_file() else ''
    for line in text.splitlines():
        if line.startswith('## '):
            names = re.findall(r'([\w*/]+\.pcm)', line)
            cur = {'heading': line[3:].strip()}
            for n in names:
                out[n] = cur
        elif cur is not None and line.startswith('- '):
            m = re.match(r'- (Title|Source|Licence): (.*)', line)
            if not m:
                continue
            key, val = m.group(1).lower(), m.group(2)
            if key == 'title':
                t = re.match(r'\*\*(.+?)\*\* by \*\*(.+?)\*\*', val)
                cur['title'], cur['author'] = (t.group(1), t.group(2)) if t else (ac.plain(val), '')
            elif key == 'source':
                u = re.search(r'\]\((https?://[^)]+)\)', val)
                cur['url'] = u.group(1) if u else ''
            else:
                lic = re.match(r'\[([^\]]+)\]', val)
                cur['licence'] = lic.group(1) if lic else ac.plain(val).split('.')[0]
    # a wildcard heading (construction/*.pcm) covers the cuts no own heading names
    wild = {k: v for k, v in out.items() if '*' in k}
    for k, v in wild.items():
        folder = THIRD / Path(k).parent
        for p in sorted(folder.glob('*.pcm')) if folder.is_dir() else []:
            rel = f'{Path(k).parent.as_posix()}/{p.name}'
            out.setdefault(rel, v)
        del out[k]
    return out


def short_licence(lic):
    s = lic.replace('Creative Commons Zero 1.0 Universal (CC0)', 'CC0-1.0')
    m = re.search(r'\((CC [^)]+)\)', s)
    return m.group(1) if m else s


class Matcher:
    """Finds which credited recording a pack sound is: the same bytes, or the same opening (an edit of it)."""

    def __init__(self):
        self.credits = recordings()
        self.pcm = {}
        for rel in self.credits:
            p = THIRD / rel
            if p.is_file():
                self.pcm[rel] = p.read_bytes()

    def credit(self, data):
        if not data or len(data) < 4096:
            return None
        for rel, ref in self.pcm.items():
            if data == ref:
                return self.credits[rel], 'the recording as credited'
        for rel, ref in self.pcm.items():
            n = min(len(ref), len(data), 44100)
            if n >= 22050 and data[:n] == ref[:n]:
                return self.credits[rel], 'an edit of the credited recording (same opening, changed ending)'
        return None


# ---------------------------------------------------------------- what plays each sound

def split_top(text):
    """Split at commas outside parentheses."""
    parts, depth, cur = [], 0, ''
    for ch in text:
        depth += ch == '('
        depth -= ch == ')'
        if ch == ',' and depth == 0:
            parts.append(cur.strip())
            cur = ''
        else:
            cur += ch
    if cur.strip():
        parts.append(cur.strip())
    return parts


def ids_of(key):
    ids = []
    for part in re.split(r'[,/→ ]+', key):
        part = part.strip()
        m = re.fullmatch(r'([0-9A-Fa-f]{2})[–-]([0-9A-Fa-f]{2})', part)
        if m:
            ids += range(int(m.group(1), 16), int(m.group(2), 16) + 1)
        elif re.fullmatch(r'[0-9A-Fa-f]{2}', part):
            ids.append(int(part, 16))
    return ids


def slot_events():
    """{slot: [(family, event text)]} from the inventory's bank tables, plus the cries' paragraph."""
    ev = {}
    for h2, key, ids, text in ac.sound_rows():
        fam = h2 if h2 in CODE else ('Ambience and construction' if 'Ambience' in h2 else h2)
        for i in ids:
            ev.setdefault(i, []).append((fam, text))
    for i in range(0x33, 0x3B):
        kinds = 'queued kind 4' if i <= 0x38 else 'queued kind 5'
        early = ' and an early dying cry (selected by sex, once)' if i not in (0x38,) else ''
        ev.setdefault(i, []).append(('People', f'Cry slot: {kinds}{early}.'))
    return ev


def phrase_meanings():
    """{phrase id: meaning} from the inventory's street phrase table."""
    out = {}
    for r in ac.md_rows(ac.SOUNDS_DOC):
        key = r.get('Phrase ID')
        if not key:
            continue
        meaning = ac.plain(r.get('Meaning and sending code under sim/') or r.get('Meaning and sending code under `sim/`') or '')
        groups = [ids_of(g) for g in key.split(',')]
        texts = split_top(meaning)
        if len(texts) == len(groups):
            for g, t in zip(groups, texts):
                for i in g:
                    out[i] = t
        else:
            for g in groups:
                for i in g:
                    out[i] = meaning
    return out


def phrase_stems():
    """The 74 phrase stems in id order (id = index + 2), read from the simulation's own table."""
    src = PHRASES_RS.read_text(encoding='utf-8')
    m = re.search(r'const NAMES: \[&str; 0x[0-9A-Fa-f]+\] = \[(.*?)\];', src, re.S)
    return re.findall(r'"([^"]+)"', m.group(1)) if m else []


def organiser_stems():
    """[(error codes, stem)] of the job card's spoken errors, read from give_sample."""
    src = JOBCARD_RS.read_text(encoding='utf-8')
    body = src.split('fn give_sample', 1)[-1].split('\n}', 1)[0]
    return [(c.replace(' ', ''), s) for c, s in re.findall(r'(-\d+(?:\s*\|\s*-\d+)*)\s*=>\s*"(\w+)"', body)]


def prisoner_paths():
    """The organiser outcome files prisoner_sample can ask for (both spellings of the women's stem)."""
    src = REPORTS_RS.read_text(encoding='utf-8')
    body = src.split('fn prisoner_sample', 1)[-1].split('\n}', 1)[0]
    whats = re.findall(r'=> "(\w+)"', body.split('let who', 1)[0])
    whos = re.findall(r'=> "(\w+)"', body.split('let who', 1)[-1])
    return [f'Samples/{who}{what}.wav' for who in whos for what in whats]


# ---------------------------------------------------------------- rows

class Row:
    def __init__(self, family, name, file, event, code, **kw):
        self.family, self.name, self.file, self.event, self.code = family, name, file, event, code
        self.pack = kw.get('pack', '')          # what the pack's sound is
        self.source = kw.get('source', '')      # where it comes from
        self.licence = kw.get('licence', '')
        self.status = kw.get('status', 'pack')  # pack / recording / original / silent / missing
        self.media = None                       # (path relative to out, waveform png or None)
        self.data = kw.get('data')              # bytes (raw PCM) or Path
        self.note = kw.get('note', '')


def pcm_silent(data):
    return len(data) <= 4 or not any(data)


def build_rows(pack, install):
    match = Matcher()
    rows = []
    bank_path = pack.path('Sound/Sound.dat')
    bank = ac.read_sound_bank(bank_path) if bank_path else {}
    events = slot_events()
    try:
        from sound_samples.bank import PLACES
    except Exception:  # numpy missing or the module moved: descriptions only
        PLACES = {}

    def credit_row(row, data, default=SYNTH):
        c = match.credit(data) if isinstance(data, (bytes, bytearray)) else None
        if c:
            rec, how = c
            row.status = 'recording'
            row.source = f'{rec.get("title", "?")} by {rec.get("author", "?")}' + (f' ({rec["url"]})' if rec.get('url') else '') + f'; {how}'
            row.licence = short_licence(rec.get('licence', ''))
        else:
            row.source, row.licence = default

    # Sound.dat slots
    for i in range(SLOTS):
        evs = events.get(i, [])
        fam = evs[0][0] if evs else 'Unused slots'
        event = ' '.join(f'{t}' for _, t in evs) or ('No current trigger found (sound-inventory.md "Bank coverage"); '
                                                      'the slot is kept so the ids stay in place.')
        code = '; '.join(sorted({CODE.get(f, '') for f, _ in evs if CODE.get(f)})) or '—'
        row = Row(fam, f'Slot {i:02X}', 'Sound/Sound.dat', event, code)
        data = bank.get(i)
        if data is None:
            row.status = 'original' if install and ac.find(install, 'Sound/Sound.dat') else 'missing'
            row.pack = 'no pack bank'
        elif pcm_silent(data):
            row.status = 'silent'
            row.pack = 'one silent frame (reserved slot)'
            row.source, row.licence = SYNTH
        else:
            row.data = data
            row.pack = PACK_SOUND.get(i) or (f'{PLACES[i]} (map scenery)' if i in PLACES else
                                            'cloth movement and a falling object (foley, no voice)' if 0x33 <= i <= 0x3A else
                                            'impact foley' if 0x30 <= i <= 0x44 else 'synthesized effect')
            credit_row(row, data)
        rows.append(row)

    # interface, construction (file names as the loader asks for them)
    from make_placeholder_pack import raw_paths
    interface, construction = raw_paths()
    texts = ['Menu button feedback and accepted interface presses (organiser, week controls). Once.',
             'Refused actions, including an invalid street target.',
             'The message log raises a beep (a new message for your gang).']
    for rel, text in zip(interface, texts):
        rows.append(file_row(pack, install, 'Interface', rel, text, CODE['Interface'], credit_row))
    rows.append(file_row(pack, install, 'Interface', 'Sound/Test.wav',
                         'Game Options -> Volume panel test sound; loops until switched off or the panel closes.',
                         CODE['Volume test'], credit_row, pack_text='cash register (till)'))
    for rel in (c if '/' in c else f'Sound/{c}.raw' for c in construction):
        rows.append(file_row(pack, install, 'Loading construction', rel,
                             'Construction noise during the loading screens (three copies per tool, random pan and level).',
                             CODE['Loading noise'], credit_row, pack_text=f'{Path(rel).stem.lower()} recording'))
    # music
    uses = {1: 'Main rotation piece 1 (CD track 2)', 2: 'Main rotation piece 2 (CD track 3)', 3: 'Main rotation piece 3 (CD track 4)',
            4: 'Main rotation piece 4 (CD track 5)', 5: 'Alternate piece with the ambient option (CD track 6)',
            6: 'Alternate piece with the ambient option (CD track 7)', 7: 'Device smoke check only (CD track 8), not in rotation',
            0: 'Not in normal rotation'}
    titles = {}
    for r in ac.md_rows(ac.SOUNDS_DOC):
        if r.get('File', '').isdigit() and r.get('Original piece'):
            titles[int(r['File'])] = f'"{r["Original piece"]}", {r.get("Arrangement", "")}'
    for n in range(8):
        rel = f'Music/{n}.mp3'
        row = file_row(pack, install, 'Music', rel, uses[n] + ' (city layer and organiser).', CODE['Music'], None,
                       pack_text=titles.get(n, ''))
        if row.status == 'pack':
            size = Path(row.data).stat().st_size
            if size < 65536:  # a few silent frames; the real pieces are over a megabyte
                row.status, row.pack = 'silent', 'silent placeholder frames'
            row.source, row.licence = ('composed and synthesized in code by OpenGOC (tools/sound_samples/rag.py, '
                                       'songbook.py), encoded with FFmpeg', 'CC0-1.0')
        rows.append(row)

    # voices: phrases, organiser errors and outcomes, narration, video
    meaning = phrase_meanings()
    for k, stem in enumerate(phrase_stems()):
        pid = k + 2
        for voice in ('Male', 'Female'):
            rel = f'Samples/{voice}/{stem}.wav'
            rows.append(file_row(pack, install, 'Street speech', rel,
                                 f'Phrase {pid:02X}: {meaning.get(pid, "not documented").rstrip(".")}. Spoken in the street '
                                 '(up to three clips in a row, heard near the view\'s centre).',
                                 CODE['Phrases'], credit_row))
    for codes, stem in organiser_stems():
        for voice in ('Male', 'Female'):
            rel = f'Samples/{voice}/{stem}.wav'
            rows.append(file_row(pack, install, 'Organiser speech', rel,
                                 f'Job card refused (error {codes.replace("|", " / ")}): the person on the card says why.',
                                 CODE['Organiser errors'], credit_row))
    for rel in prisoner_paths():
        note = 'Only with GU2 (the fix spelling).' if 'Woman' in rel and 'Women' not in rel else (
            'The original asks for this spelling, which the game does not ship (BUGS.md GU2).' if 'Women' in rel else '')
        rows.append(file_row(pack, install, 'Organiser speech', rel,
                             'Organiser: a prisoner executed, beaten or beaten to death.', CODE['Organiser outcomes'],
                             credit_row, note=note))
    r = Row('Narration and video', 'Tutorial narration', 'Tutorials/... (WAV beside each overview slide)',
            'Main menu overview slides: each slide plays its narration once.', CODE['Overview narration'])
    tut = ac.find(install, r.file.split('/')[0]) if install else None
    n_tut = sum(1 for _ in tut.rglob('*.wav')) if tut else 0
    r.status = 'original' if n_tut else 'missing'
    r.note = f'{n_tut} WAV files in your install.' if n_tut else 'none found in the install'
    r.pack = 'none (the pack has no voices)'
    rows.append(r)
    vid = ac.find(install, 'Video') if install else None
    n_vid = sum(1 for _ in vid.rglob('*.smk')) if vid else 0
    r = Row('Narration and video', 'Video sound', 'Video/*.smk (first audio track)',
            'Opening, credits and outcome films and the loading movies play their own sound track.', CODE['Video'])
    r.status = 'original' if n_vid else 'missing'
    r.note = f'{n_vid} films in your install.' if n_vid else 'none found in the install'
    r.pack = 'none (the pack has no videos)'
    rows.append(r)
    return rows


def file_row(pack, install, family, rel, event, code, credit_row, pack_text='', note=''):
    row = Row(family, Path(rel).name, rel, event, code, note=note)
    p = pack.path(rel)
    if p is not None:
        row.status = 'pack'
        row.pack = pack_text or 'synthesized effect'
        if p.suffix.lower() == '.raw':
            row.data = p.read_bytes()
            if credit_row:
                credit_row(row, row.data)
        else:
            row.data = p
            if credit_row:
                row.source, row.licence = SYNTH
        return row
    inst = ac.find(install, rel) if install else None
    row.status = 'original' if inst else 'missing'
    row.pack = 'none' + (' (the pack has no voices)' if rel.startswith('Samples') else '')
    return row


# ---------------------------------------------------------------- media and page

def write_media(rows, out):
    media = out / 'media'
    if media.is_dir():
        shutil.rmtree(media)
    media.mkdir(parents=True)
    for n, r in enumerate(rows):
        if r.data is None or r.status == 'silent':
            continue
        stem = f'{n:03d}-{re.sub(r"[^A-Za-z0-9]+", "-", r.name).strip("-")}'
        if isinstance(r.data, Path):
            dst = media / f'{stem}{r.data.suffix.lower()}'
            shutil.copyfile(r.data, dst)
            img = None
            if r.data.suffix.lower() == '.wav':
                import wave
                with wave.open(str(r.data)) as w:
                    frames = w.readframes(w.getnframes())
                img = ac.waveform(frames, media / f'{stem}.png')
        else:
            dst = media / f'{stem}.wav'
            ac.write_wav(dst, r.data)
            img = ac.waveform(r.data, media / f'{stem}.png')
        r.media = (dst.relative_to(out).as_posix(), img.relative_to(out).as_posix() if img else None)


STATUS = {
    'pack': ('OpenGOC sound', 'replaced'),
    'recording': ('Credited recording', 'addition'),
    'original': ('Original recording (your install)', 'not'),
    'silent': ('Silent placeholder', 'unused'),
    'missing': ('Nothing plays', 'unused'),
}

CSS_EXTRA = """
table.snd{width:100%;border-collapse:collapse;font-size:13.5px;margin:6px 0 18px}
table.snd td,table.snd th{vertical-align:top;border-bottom:1px solid #2e3036;padding:6px 8px}
table.snd th{color:#e2e2e6;text-align:left;position:sticky;top:0;background:#17181b}
td.p{width:250px}td.p img{display:block;margin-top:3px}td.id{white-space:nowrap}code{color:#c9d7ff}
main{max-width:1500px}.summary td{padding:2px 12px 2px 0}
"""


ORDER = ['Interface', 'Vehicles — B', 'Ambience and construction', 'Weapons and hits — B', 'Explosions and fire — B',
         'People', 'Loading construction', 'Music', 'Street speech', 'Organiser speech', 'Narration and video',
         'Unused slots']
SHOWN = {'Vehicles — B': 'Vehicles (street bank)', 'Weapons and hits — B': 'Weapons and hits (street bank)',
         'Explosions and fire — B': 'Explosions and fire (street bank)', 'Ambience and construction': 'Places in the city (street bank)',
         'People': 'People (street bank)', 'Unused slots': 'Unused bank slots'}


def page(rows, pack_root, install, out):
    fams = []
    for r in rows:
        if r.family not in fams:
            fams.append(r.family)
    fams.sort(key=lambda f: ORDER.index(f) if f in ORDER else len(ORDER))
    counts = {k: sum(1 for r in rows if r.status == k) for k in STATUS}
    manifest = Path(pack_root) / 'manifest.toml'
    prov = ''
    if manifest.is_file():
        m = re.search(r'^sound_provenance\s*=\s*"(.*)"\s*$', manifest.read_text(encoding='utf-8'), re.M)
        prov = m.group(1).replace('\\"', '"') if m else ''
    head = [
        f'<p>Every sound the game asks for, as this pack supplies it. Generated {datetime.date.today().isoformat()} '
        f'by <code>tools/sound_catalog.py</code> at commit <code>{esc(git_head())}</code> from the pack '
        f'<code>{esc(Path(pack_root).parent.name + "/" + Path(pack_root).name)}</code>. Private: it holds the pack\'s sounds.</p>',
        '<table class="summary">' + ''.join(
            f'<tr><td><span class="badge {STATUS[k][1]}">{STATUS[k][0]}</span></td><td>{counts[k]}</td></tr>' for k in STATUS) + '</table>',
        '<p class="small"><b>Original recording</b> means the pack has no file there: a start with new art and '
        '"original art fills any gaps" plays the install\'s recording, a strict (new art only) start plays nothing. '
        'The street sounds come from one bank of 75 numbered slots (<code>Sound/Sound.dat</code>); which slot plays '
        'when is the game\'s rule, how loud and how often is the pack\'s mix choice. A row\'s player is the pack\'s '
        'own sound.</p>',
        '<p>' + ' · '.join(f'<a href="#{esc(re.sub(r"[^a-z0-9]+", "-", f.lower()))}">{esc(SHOWN.get(f, f))}</a>' for f in fams) + ' · <a href="#credits">Credits</a></p>',
    ]
    body = []
    for f in fams:
        body.append(f'<h2 id="{esc(re.sub(r"[^a-z0-9]+", "-", f.lower()))}">{esc(SHOWN.get(f, f))}</h2>')
        body.append('<table class="snd"><tr><th>Listen</th><th>Sound</th><th>What plays it, where</th>'
                    '<th>The pack\'s sound</th><th>Source and licence</th><th>Status</th></tr>')
        for r in rows:
            if r.family != f:
                continue
            if r.media:
                listen = f'<audio controls preload="none" src="{esc(r.media[0])}"></audio>'
                if r.media[1]:
                    listen += f'<img src="{esc(r.media[1])}" alt="">'
            else:
                listen = '<span class="small">—</span>'
            label, cls = STATUS[r.status]
            src = esc(r.source) if r.source else '<span class="small">—</span>'
            if r.licence:
                src += f'<br><b>{esc(r.licence)}</b>'
            note = f'<div class="note">{esc(r.note)}</div>' if r.note else ''
            body.append(
                f'<tr><td class="p">{listen}</td><td class="id"><b>{esc(r.name)}</b><br><code>{esc(r.file)}</code></td>'
                f'<td>{esc(r.event)}<div class="small">{esc(r.code)}</div>{note}</td><td>{esc(r.pack)}</td><td>{src}</td>'
                f'<td><span class="badge {cls}">{esc(label)}</span></td></tr>')
        body.append('</table>')
    credits = ['<h2 id="credits">Pack credits</h2>']
    if prov:
        credits.append(f'<p class="small">From the pack manifest: {esc(prov)}</p>')
    credits.append('<p class="small">Full licences and edits: tools/sound_samples/third_party/ATTRIBUTION.md and '
                   'docs/art-pack-guide.md "Audio credits and use". OpenGOC\'s own generated sounds and music are '
                   'CC0-1.0.</p>')
    title = 'OpenGOC sounds in use'
    html_text = (f'<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width">'
                 f'<title>{title}</title><style>{ac.CSS}{CSS_EXTRA}</style><main><h1>{title}</h1>'
                 + ''.join(head) + ''.join(body) + ''.join(credits) + '</main></html>')
    (out / 'index.html').write_text(html_text, encoding='utf-8')
    return counts


def build(pack_root, out, install):
    out.mkdir(parents=True, exist_ok=True)
    pack = ac.Pack(pack_root)
    rows = build_rows(pack, install)
    write_media(rows, out)
    return rows, page(rows, pack_root, install, out)


def main(argv=None):
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument('pack', type=Path)
    a.add_argument('out', type=Path, help='private folder outside the repository')
    a.add_argument('--install', type=Path, default=os.environ.get('OPENGOC_GAME_DIR'),
                   help='game folder, asked only which files exist (nothing is copied)')
    o = a.parse_args(argv)
    out = o.out.resolve()
    if out.is_relative_to(ROOT):
        a.error('write the page outside the repository: it holds pack sounds')
    if not o.pack.is_dir():
        a.error(f'no pack folder {o.pack}')
    rows, counts = build(o.pack.resolve(), out, o.install)
    print(f'{len(rows)} sounds: ' + ', '.join(f'{counts[k]} {STATUS[k][0].lower()}' for k in STATUS) + f' -> {out / "index.html"}')
    return 0


if __name__ == '__main__':
    sys.exit(main())
