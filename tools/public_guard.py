# SPDX-License-Identifier: GPL-3.0-or-later
"""Refuse to stage, commit or push game-derived material, secrets or local-machine text.

usage: python tools/public_guard.py                 check what is staged (index) against the rules
       python tools/public_guard.py --all           check every file git tracks (index)
       python tools/public_guard.py --base REF      check every file changed in REF...HEAD (checkout convenience)
       python tools/public_guard.py --range BASE HEAD check each file's content in every commit BASE..HEAD
       python tools/public_guard.py --range-all HEAD check every commit reachable from HEAD (new remote ref)
       python tools/public_guard.py --text FILE|-   scan one text (issue, commit message, report) for secrets and local paths
       python tools/public_guard.py --list          print the keep-out list

Why: this repo holds an import with game-derived material (see KEEP_OUT) that must never reach a public repo. The repo
is private and stays private until the owner decides otherwise; this guard makes sure nothing on the list is committed
by accident, so a later public split starts from a clean history. Hard rules: no game files, saves, extracted art, sound
or tables, or values copied from them; no decompiled or disassembled code; published text carries ids and addresses only.

A file is a problem when:
  * its path is on the keep-out list (KEEP_OUT) or looks generated from the game (`*_gold*`, `golden.txt`, `*.gold`);
  * its name looks like game data (extension in BAD_EXT) or a numbered save (a name ending in a dot and two or three digits);
  * it is larger than 1 MB;
  * it has 8 or more lines that look like a disassembly listing, or 40 or more lines that look like a numeric table dump;
  * its text holds a secret, or a local-machine path (a drive-letter path under a Users folder).
The patterns are blunt on purpose. If a legitimate file trips one, add the exception to ALLOW with a reason, in the same
commit. Needs no game and no network. Exit code 1 when anything is flagged.
"""
import fnmatch, hashlib, os, pathlib, re, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
NO_WINDOW = subprocess.CREATE_NO_WINDOW if os.name == 'nt' else 0

# Paths (repo-relative, forward slashes) that never go public. A trailing "/" is a folder; anything else is an fnmatch pattern.
KEEP_OUT = [
    're/',
    'crates/sim/tests/',
    'crates/editor/tests/play_original/',
    'crates/game/tests/street_cut/',
    'crates/game/tests/reload_train/',
    'crates/game/tests/team_name/',
    'crates/game/tests/street_sort/',
    'crates/game/tests/plan_marks/',
    'crates/sim/src/tick/*_gold.rs',
    'crates/sim/src/news_gold.txt',
    'crates/sim/src/log_place_gold.txt',
    'crates/sim/src/birds_gold.txt',
    'crates/sim/src/territory_gold.txt',
    'crates/sim/src/path_maps/golden.txt',
    'crates/sim/src/tick/walk_maps/golden.txt',
    'tools/ghidra_scripts/',
    'tools/smk_oracle/',
    'tools/audio_cases/',
    'CLAUDE.md',
    'docs/PROMPT.md',
    'docs/HANDOFF.md',
    'docs/PROGRESS.md',
    'docs/CONTINUE.md',
]
# Name patterns that mean "made from the game" wherever they sit (matched against the whole path and the file name).
GENERATED = ['*_gold*', '*/golden.txt', 'golden.txt', '*.gold']
BAD_EXT = {'.exe', '.dll', '.spr', '.tyl', '.xtx', '.xtable', '.dat', '.raw', '.wav', '.mp3', '.bmp', '.png', '.jpg',
           '.gif', '.ico', '.smk', '.ogg', '.mid', '.pkl', '.bin', '.gob', '.gpr', '.pdb', '.lib', '.obj'}
# Project logos, not extracted art. The approved, rendered menu wordmark is pinned to the reviewed
# mask (see tools/ui_art/assets/title-opengoc.md); neither a font nor a replacement image may pass.
TITLE_MASK = 'tools/ui_art/assets/title-opengoc.png'
TITLE_SHA256 = '9a352861dcb4d7abb46eb722c5ef03d73b2976afb8d3396e3f0f6223323166ea'
# Approved native-size sheets only. Do not trust a digest supplied by the file being checked.
PAINTINGS = {
    'tools/ui_art/painted/tender-800.png': '14870a2a2dcae9caf00ec87a7a42758e025ada005c96af2be0bc69dd049a255f',
    'tools/ui_art/painted/tender-640.png': 'f06936aab98c92627584b83002d787399a875834b0b39a89935e20b4349b165d',
    'tools/ui_art/painted/avenue.png': 'bd8243f34fa3c04536328774c3d9a53b3bf9bfe902f8f61f62c46a2c08c37efe',
    'tools/ui_art/painted/office-640.png': '641e5cefb02aaf203a61406c0d881da9e75f6e59356191a51d876d5af6cb12cc',
    'tools/ui_art/painted/office-800.png': 'cde639e69ad8451caf87f8c0e00e53b4188161fcd27b77881e08af94cc2cb564',
    'tools/ui_art/painted/buttons-640.png': '7d900abc61c134049e2ffc7a4d0289183174ecd7302b5119716e0b427e59063c',
    'tools/ui_art/painted/buttons-800.png': '9eecca9e8c0bbb6d4217f02d1eb66d710a656f4337e16bbc01ca4b103fd1c3d0',
    'tools/ui_art/painted/keys-640.png': 'e70a800dc0a46cd22b205e0fc2618b5a8edaf57ac9a5edcb3880502854018ac1',
    'tools/ui_art/painted/keys-800.png': '8fca6088e44626fb856238b591e0af37130f715075baef4bcdb43b7923238c26',
    'tools/ui_art/painted/profiles-640.png': 'f958e2d9520e7f8a64a96d6719ab10184b84a1613748566b838a7ba79ff95da6',
    'tools/ui_art/painted/profiles-800.png': 'e60413f200882e7b09e25c083d5c2e97cb3906ffb91520d5de45de271fed693b',
    'tools/ui_art/painted/tabs-640.png': '71bd21e1ab39a8ce53fa1a347d2f0fee84143b28b83e4373de3f375fe0ea2140',
    'tools/ui_art/painted/tabs-800.png': 'bc879d55f54479c2f33fe9f16b477392c952a4bf244704eb06b87b67c8f3930f',
}
ARTWORK = frozenset({'assets/opengoc-256.png', 'assets/opengoc-512.png', 'assets/opengoc.ico', 'assets/editor.ico', TITLE_MASK, *PAINTINGS})
SAVE_NUMBER = re.compile(r'\.\d{2,3}$')
MAX_BYTES = 1_000_000
DISASM = re.compile(r'^\s*(?:0x)?[0-9a-f]{6,8}[: ]+(?:[0-9a-f]{2} ){3,}[0-9a-f]{2}\s+[a-z]{2,6}\b', re.I)
DISASM_LINES = 8
TABLE_LINE = re.compile(r'^\s*(?:-?\d+\s*[,;\t]\s*){15,}-?\d+\s*[,;]?\s*$')
TABLE_LINES = 40
SECRET = re.compile(r'\b(?:sk-[A-Za-z0-9]{16,}|ghp_[A-Za-z0-9]{20,}|AKIA[0-9A-Z]{16}|xox[bap]-[A-Za-z0-9-]{10,})\b'
                    r'|(?i:\b(?:api[_ -]?key|secret|token|password)\b["\']?\s*[:=]\s*["\']?[A-Za-z0-9_\-]{16,})')
LOCAL_PATH = re.compile(r'\b[A-Za-z]:[\\/]+Users[\\/]+(?!(?:user|<[^>]*>|%[^%]*%|\*|name)(?![\w-]))[^\\/\s"\']+', re.I)  # generic placeholders pass
# Public-export identifier rules. Split sensitive terms so the guard does not publish their spellings itself.
# The video-filename exception is deliberate: only that required media resource name is exempt.
TITLE = re.compile(r'\bGang' + 'sters' + r'\s*[:–—-]\s*Organized' + r' Crime\b', re.I)
# Owner, 2026-12-24: the README may name the game (as OpenRCT2 names its game). Only the title; the publisher, store,
# executable and install-folder names stay restricted everywhere.
TITLE_ALLOW = {'README.md': 'says which game OpenGOC is compatible with (owner, 2026-12-24)'}
PRIVATE_IDENTIFIERS = [
    TITLE,
    re.compile(r'\bGang' + r'sters Map Editor\b', re.I),
    re.compile(r'\b(?:window(?: title)?|caption|application title)\s*(?:is|[:=])?\s*[\"“]?Gang' + r'sters\b', re.I),
    re.compile(r'\bHot' + r'house(?: Creations)?\b', re.I),
    re.compile(r'\bEi' + r'dos\b', re.I),
    re.compile(r'\bG' + 'O' + r'G(?: Galaxy)?\b', re.I),
    re.compile(r'\bSte' + r'am\b', re.I),
    re.compile(r'\bgang' + r'sters\.exe\b', re.I),
    re.compile(r'\bGames[\\/]+Gang' + r'sters\b', re.I),
]
IDENTIFIER_ALLOW = {}  # path -> reason; required to stay empty
# path -> reason; add an exception only with a reason
ALLOW = {}
# Files whose own text legitimately contains the patterns above (this script).
SELF = {'tools/public_guard.py'}


def git(*args, binary=False):
    r = subprocess.run(['git', *args], cwd=ROOT, capture_output=True, creationflags=NO_WINDOW)
    if r.returncode != 0:
        return b'' if binary else ''
    return r.stdout if binary else r.stdout.decode('utf-8', 'replace')


def keep_out(rel):
    """The reason `rel` may never go public, or None."""
    low = rel.lower()
    for pat in KEEP_OUT:
        if pat.endswith('/'):
            if low.startswith(pat.lower()):
                return 'on the keep-out list (%s)' % pat
        elif fnmatch.fnmatchcase(low, pat.lower()):
            return 'on the keep-out list (%s)' % pat
    name = low.rsplit('/', 1)[-1]
    for pat in GENERATED:
        if fnmatch.fnmatchcase(low, pat) or fnmatch.fnmatchcase(name, pat):
            return 'looks generated from the game (%s)' % pat
    return None


def scan_text(text):
    """Problems inside a text: secrets and local-machine paths."""
    out = []
    if SECRET.search(text):
        out.append('holds a secret-looking value')
    if LOCAL_PATH.search(text):
        out.append('holds a local-machine path')
    return out


def public_export_scope(rel):
    """Whether the path can enter make_public_tree's output (identifier checks use this exact scope)."""
    low = rel.lower()
    if keep_out(rel) or low.startswith('docs/release/') or rel == 'README-SOURCE.txt':
        return False
    if low.startswith('docs/'):
        allowlist = ROOT / 'docs/release/public-docs.txt'
        try:
            listed = {line.strip().replace('\\', '/') for line in allowlist.read_text(encoding='utf-8').splitlines()
                      if line.strip() and not line.lstrip().startswith('#')}
        except OSError:
            return False
        return rel in listed
    if (pathlib.PurePosixPath(low).suffix in BAD_EXT and rel not in ARTWORK) or SAVE_NUMBER.search(low):
        return False
    return True


def check_file(rel, data):
    """Problems with one file, `data` being its bytes (None when unreadable)."""
    if rel in ALLOW:
        return []
    problems = []
    why = keep_out(rel)
    if why:
        problems.append(why)
    low = rel.lower()
    if pathlib.PurePosixPath(low).suffix in BAD_EXT and rel not in ARTWORK:
        problems.append('game-data or binary file type')
    if rel == TITLE_MASK and (not data or hashlib.sha256(data).hexdigest() != TITLE_SHA256):
        problems.append('not the reviewed title mask')
    if rel in PAINTINGS and (not data or hashlib.sha256(data).hexdigest() != PAINTINGS[rel]):
        problems.append('not the reviewed interface painting')
    if SAVE_NUMBER.search(low):
        problems.append('looks like a numbered game save')
    if data is None:
        return problems
    if len(data) > MAX_BYTES:
        problems.append('%.1f MB is over the 1 MB limit' % (len(data) / 1e6))
    elif data and b'\0' not in data:
        try:
            text = data.decode('utf-8')
        except UnicodeDecodeError:
            text = ''
        if rel not in IDENTIFIER_ALLOW and public_export_scope(rel):
            patterns = [p for p in PRIVATE_IDENTIFIERS if not (p is TITLE and rel in TITLE_ALLOW)]
            if any(pattern.search(text) for pattern in patterns):
                problems.append('contains a restricted title, publisher, store, executable, or install-folder name')
        if rel not in SELF:
            lines = text.splitlines()
            if sum(1 for l in lines if DISASM.match(l)) >= DISASM_LINES:
                problems.append('looks like a disassembly listing')
            if sum(1 for l in lines if TABLE_LINE.match(l)) >= TABLE_LINES:
                problems.append('looks like a numeric table dump')
            problems.extend(scan_text(text))
    return problems


def pushed_versions(base, head):
    """Yield each changed file's content at every commit in the push range."""
    revs = git('rev-list', head, *([] if base is None else ['^' + base])).splitlines()
    for rev in revs:
        paths = git('diff-tree', '--root', '--no-commit-id', '--name-only', '-r', '-m', rev).splitlines()
        for rel in set(paths):
            data = git('show', rev + ':' + rel, binary=True)
            if data:
                yield rel, data, rev


def candidates(mode, base):
    """[(path, source rev)]: `:` is the index, `HEAD` the committed tree."""
    if mode == 'base':
        out = git('diff', '--name-only', '--diff-filter=AMR', base + '...HEAD')
        return [(p, 'HEAD') for p in out.splitlines() if p]
    if mode == 'all':
        return [(p, ':') for p in git('ls-files').splitlines() if p]
    out = git('diff', '--cached', '--name-only', '--diff-filter=AMR')
    return [(p, ':') for p in out.splitlines() if p]


def main(argv):
    if '--range' in argv or '--range-all' in argv:
        all_range = '--range-all' in argv
        flag = '--range-all' if all_range else '--range'
        if all_range:
            head, base = argv[argv.index(flag) + 1], None
        else:
            base, head = argv[argv.index(flag) + 1:argv.index(flag) + 3]
        bad = checked = 0
        for rel, data, rev in pushed_versions(base, head):
            checked += 1
            for problem in check_file(rel, data):
                print('public guard: %s at %s: %s' % (rel, rev[:12], problem))
                bad += 1
        if bad:
            print('public guard failed: %d problem(s) in %d commit-file version(s) checked (push range)' % (bad, checked))
            return 1
        print('public guard OK (%d commit-file version(s) checked, push range)' % checked)
        return 0
    if '--list' in argv:
        print('\n'.join(KEEP_OUT + GENERATED))
        return 0
    if '--text' in argv:
        src = argv[argv.index('--text') + 1]
        text = sys.stdin.read() if src == '-' else pathlib.Path(src).read_text(encoding='utf-8', errors='replace')
        probs = scan_text(text)
        for p in probs:
            print('public guard: text %s' % p)
        print('public guard %s' % ('failed' if probs else 'OK'))
        return 1 if probs else 0
    base = argv[argv.index('--base') + 1] if '--base' in argv else None
    mode = 'base' if base else 'all' if '--all' in argv else 'staged'
    bad = 0
    files = candidates(mode, base)
    for rel, rev in files:
        data = git('show', ('HEAD:' if rev == 'HEAD' else ':') + rel, binary=True)
        for m in check_file(rel, data if data else None):
            print('public guard: %s: %s' % (rel, m))
            bad += 1
    if bad:
        print('public guard failed: %d problem(s) in %d file(s) checked (%s). Game-derived material, saves, disassembly and '
              'local paths must never be committed or pushed.' % (bad, len(files), mode))
        return 1
    print('public guard OK (%d file(s) checked, %s)' % (len(files), mode))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
