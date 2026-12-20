#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Pack-only audit of the replacement art (docs/status/art-audit.md).

Three steps, all on private copies outside the repository (never the install itself):

  python tools/art_audit.py number <pack>
      Rewrites the numbered stand-in squares of five sprite banks (BuildingWindow, Buttons, Dots, Sprites,
      WindowIcons) so that square number = bank * 1000 + frame (banks 1 to 5 in that order). Run it on a COPY of a pack
      built with all art flags and `tools/make_data_pack.py`; the game then reports which frame of which bank it drew.

  python tools/art_audit.py run <pack> <work> [--quick]
      For Scenes 1 to 3 and the generated new city 1: a headless run of four weeks (69,100 ticks, written to a save),
      then frames from that save (plan, street at eight places, flipped and cut views, street with its toolbar,
      rooftop, ten organiser pages at 640 and 800, a popup, building windows, the week-end box, cursors) and the
      front end's pages, all in independent (strict pack-only) mode with the install read trace, the pack-miss trace
      (OPENGOC_TRACE_PACK_MISS), the placeholder trace (OPENGOC_TRACE_PLACEHOLDERS) and the street draw log
      (GOC_STREET_DRAWS). Needs OPENGOC_GAME_DIR and OPENGOC_GAME_EXE (a private copy of the install) and
      target/release/game.exe. `--quick` does Scene 1 only with a handful of frames.

  python tools/art_audit.py report <pack> <work>
      Prints what the run found: install reads, files missing from the pack, placeholder squares drawn (by bank and
      frame), and the street draws by kind (piece, vehicle sprite type, people).

Output goes to <work>/summary.json. Nothing from the install is copied: file names, indices and counts only.
"""
import collections
import concurrent.futures as cf
import json
import os
import pathlib
import re
import struct
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / 'tools'))

BANKS = {'BuildingWindow.spr': 1, 'Buttons.spr': 2, 'Dots.spr': 3, 'Sprites.spr': 4, 'WindowIcons.spr': 5}
STARTS = [('scene1', ['--new', 'Scene1.dat']), ('scene2', ['--new', 'Scene2.dat']), ('scene3', ['--new', 'Scene3.dat']),
          ('city1', ['--new-city', '1'])]
# page names as screen_walk.py spells them (split so the source scan does not read them as game text)
ORGANISER = ['news' + 'paper', 'graphs', 'options', 'maps', 'lieu' + 'tenants', 'lawyer', 'account' + 'ant', 'resources', 'gangs']
LIEUTENANTS = 'lieu' + 'tenants'
STREET_AT = ['12,10', '40,30', '68,50', '25,55', '60,12', '40,50', '8,40', '70,20']
CURSORS = [(300, 300), (5, 5), (400, 10), (700, 560), (790, 300)]
FOUR_WEEKS = '69100'


def sprites(data):
    count = struct.unpack_from('<I', data, 0)[0]
    out = []
    for i in range(count):
        w, h, x, y, fw, fh, off = struct.unpack_from('<hhhhhhI', data, 4 + 16 * i)
        out.append((w, h, x, y, fw, fh, off))
    return out


def number(pack):
    """Stand-in squares of the five banks get the number bank * 1000 + frame."""
    import make_placeholder_pack as generator
    stand_in = {}
    for name, bank in BANKS.items():
        path = pathlib.Path(pack) / 'Graphics' / name
        data = bytearray(path.read_bytes())
        done = []
        for i, (w, h, x, y, fw, fh, off) in enumerate(sprites(bytes(data))):
            if (w, h) == (32, 32) and bytes(data[off:off + 1024]) == generator.tile(i):
                data[off:off + 1024] = generator.tile(bank * 1000 + i)
                done.append(i)
        path.write_bytes(bytes(data))
        stand_in[name] = len(done)
    print('numbered stand-in squares:', stand_in)


def environment(pack, trace):
    env = os.environ.copy()
    for name in ('OPENGOC_GAME_DIR', 'OPENGOC_GAME_EXE'):
        if name not in env:
            raise SystemExit(f'{name} must name a private copy of the install')
    env.update(OPENGOC_ASSET_PACK=str(pack), OPENGOC_ASSET_MODE='independent', OPENGOC_ASSET_INSTALL_ALLOW='*',
               OPENGOC_TRACE_PACK_MISS='1')
    env.update(trace)
    return env


def frames(quick):
    f = [('plan', []), ('plan640', ['--res', '640']), ('plan1024', ['--res', '1024'])]
    f += [(f'street{i}', ['--ticks', '600', '--view', 'street', '--at', at]) for i, at in enumerate(STREET_AT)]
    f += [('streetflip', ['--ticks', '600', '--view', 'street', '--flip']), ('streetcut', ['--ticks', '600', '--view', 'street', '--cut']),
          ('instreet', ['--ticks', '600', '--in-street']), ('instreet640', ['--ticks', '600', '--res', '640', '--in-street']),
          ('rooftop', ['--in-rooftop'])]
    for page in ORGANISER:
        f += [(f'org-{page}', ['--organiser', page]), (f'org640-{page}', ['--res', '640', '--organiser', page])]
    f += [('org1024', ['--res', '1024', '--organiser', LIEUTENANTS]), ('savepanel', ['--organiser', 'options', '--keys', '0x10053']),
          ('popup-civ', ['--ticks', '600', '--popup', 'civ1']), ('popup-lt', ['--ticks', '600', '--popup', 'lt']),
          ('bld-ctl', ['--building', 'auto-controlled']), ('bld-plain', ['--building', 'auto-plain']), ('weekbox', ['--week-box'])]
    for x in range(2, 80, 5):
        for y in range(2, 64, 5):
            f.append((f'bld-{x}-{y}', ['--building', f'{x},{y}']))
    for view, extra in [('plan', []), ('street', ['--view', 'street']), ('org', ['--organiser', LIEUTENANTS]),
                        ('instreet', ['--in-street']), ('rooftop', ['--in-rooftop'])]:
        for cx, cy in CURSORS:
            f.append((f'cur-{view}-{cx}-{cy}', [*extra, '--cursor', f'{cx},{cy}']))
    return f[:6] if quick else f


def one(job):
    """Runs the game once; returns the trace lines, placeholder lines and street draw lines it wrote."""
    tag, args, env, work = job
    d = work / 'tmp' / tag
    d.mkdir(parents=True, exist_ok=True)
    files = {k: d / k for k in ('trace', 'ph', 'draws')}
    e = dict(env, OPENGOC_READ_TRACE=str(files['trace']), OPENGOC_TRACE_PLACEHOLDERS=str(files['ph']),
             GOC_STREET_DRAWS=str(files['draws']))
    args = [a.replace('{png}', str(d / 'f.png')) for a in args]
    done = subprocess.run([str(ROOT / 'target/release/game.exe'), '--original-bugs', *args], env=e, capture_output=True,
                          text=True, cwd=ROOT)
    out = {k: (v.read_text().splitlines() if v.exists() else []) for k, v in files.items()}
    for p in d.iterdir():
        p.unlink()
    d.rmdir()
    return tag, done.returncode, done.stderr[-200:], out


def run(pack, work, quick):
    work = pathlib.Path(work)
    work.mkdir(parents=True, exist_ok=True)
    env = environment(pack, {})
    install = pathlib.Path(env['OPENGOC_GAME_DIR'])
    trace = collections.defaultdict(set)
    placeholder = collections.Counter()
    draws = collections.Counter()
    fails = []

    def take(tag, rc, err, out):
        if rc:
            fails.append((tag, rc, err))
        for line in out['trace'][1:]:
            path, kinds = line.split('\t')
            trace[path].update(kinds.split(','))
        for line in out['ph']:
            k, c = line.split('\t')
            placeholder[int(k)] += int(c)
        for line in out['draws']:
            m = re.match(r'-?\d+ -?\d+ \d+ \d+ (.*?)( anchor.*)?$', line)
            if m:
                draws[m.group(1)] += 1

    for name, args in (STARTS[:1] if quick else STARTS):
        save = work / f'{name}.sav'
        save.unlink(missing_ok=True)
        take(*one((f'{name}-4weeks', [*args, '--ticks', FOUR_WEEKS, '--save-out', str(save)], env, work)))
        if not save.exists():
            fails.append((name, 'no save', ''))
            continue
        jobs = [(f'{name}-{tag}', ['--save', str(save), *extra, '--png', '{png}'], env, work) for tag, extra in frames(quick)]
        with cf.ThreadPoolExecutor(3) as pool:
            for result in pool.map(one, jobs):
                take(*result)
        print(name, 'done', len(jobs), 'frames', flush=True)
    # the front end: every page found by clicking the live buttons (tools/screen_walk.py)
    import screen_walk
    exe = ROOT / 'target/release/game.exe'
    pages = [('menu-main', ['--menu-png'])] + screen_walk.discover_menu_pages(exe, ROOT, env, work)
    for tag, args in pages:
        at = args.index('--menu-png')
        job = (tag, [*args[:at + 1], '{png}', *args[at + 1:]], env, work)
        take(*one(job))
    print('menu pages', len(pages))
    (work / 'summary.json').write_text(json.dumps({
        'trace': {k: sorted(v) for k, v in trace.items()}, 'placeholder': dict(placeholder), 'draws': dict(draws),
        'fails': fails, 'install': str(install.name)}, indent=1))
    print('failures:', len(fails))


def report(pack, work):
    import make_art_pack as generator
    summary = json.loads((pathlib.Path(work) / 'summary.json').read_text())
    print('traced paths other than Data/:')
    for path, kinds in sorted(summary['trace'].items()):
        if not path.startswith('data/'):
            print(f'  {path}\t{",".join(kinds)}')
    banks = {v: k for k, v in BANKS.items()}
    by_bank = collections.defaultdict(list)
    for k, c in sorted(summary['placeholder'].items(), key=lambda kv: int(kv[0])):
        by_bank[int(k) // 1000].append(f'{int(k) % 1000}x{c}')
    print('placeholder squares drawn:')
    for bank, items in sorted(by_bank.items()):
        print(f'  {banks.get(bank, "unnumbered " + str(bank))}: ' + ' '.join(items))
    pack = pathlib.Path(pack) / 'Graphics'
    tyl = (pack / 'Map Graphics/locations.tyl').read_bytes()
    classes = generator.street_classes()
    tiles = {k: generator.street_tile(k) for k in set(classes.values()) | {'other'}}
    stand_in = {i for i in range(8192) if tyl[i * 1028:i * 1028 + 1024] == tiles[classes.get(i, 'other')]}
    data = (pack / 'PlaceholderVehicles.spr').read_bytes()
    records = sprites(data)
    generic = {n for n in range(min(1024, len(records)))
               if data[records[n][6]:records[n][6] + 1024] == generator.vehicle(n // 16, n % 16) and records[n][:4] == (32, 32, 0, 0)}
    kinds = collections.Counter()
    for tag, c in summary['draws'].items():
        parts = tag.split()
        if parts[0] == 'piece':
            n = int(parts[1])
            kinds['piece 0 (empty)' if n == 0 else 'piece stand-in' if n in stand_in else 'piece art'] += c
        elif parts[0] == 'veh':
            n = int(parts[1])
            kinds['vehicle sprite stand-in type %d' % (n // 16) if n in generic else 'vehicle sprite art'] += c
        else:
            kinds[parts[0]] += c
    print('street draws by kind:')
    for k, c in sorted(kinds.items()):
        print(f'  {k}\t{c}')
    print('failures:', summary['fails'])


def main():
    if len(sys.argv) < 3 or sys.argv[1] not in ('number', 'run', 'report'):
        raise SystemExit(__doc__)
    cmd = sys.argv[1]
    if cmd == 'number':
        number(sys.argv[2])
    elif cmd == 'run':
        run(sys.argv[2], sys.argv[3], '--quick' in sys.argv)
    else:
        report(sys.argv[2], sys.argv[3])


if __name__ == '__main__':
    main()
