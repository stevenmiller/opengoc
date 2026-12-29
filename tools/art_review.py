# SPDX-License-Identifier: GPL-3.0-or-later
"""Build a private, single-revision review of the optional artwork.

Set OPENGOC_GAME_DIR and OPENGOC_GAME_EXE to a private copy. With Blender, Cargo,
Pillow and numpy available, run in a clean checkout:

    python tools/art_review.py <private-parent> [--blender <exe>] [--jobs 2] [--no-cache]

Blender renders are kept in <private-parent>/.render-cache and reused while their
scripts, data files, arguments and Blender version are unchanged. --no-cache renders
everything and neither reads nor writes that folder.

Sound is included. FFmpeg is found on PATH or, on this Windows PC, at
%ProgramFiles%/Krita (x64)/bin/ffmpeg.exe. Override with --ffmpeg EXE.
Without FFmpeg the pack still includes effects but music is silent.

Open <private-parent>/<short-commit>/index.html. The separate .work-* directory
contains the pack, raw renders, logs and two synthetic save files. Keep it private;
no previous work area is consulted. A commit that already has a review needs another parent.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import html
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from PIL import Image, ImageDraw

import art_audit
import render_cache

ROOT = Path(__file__).resolve().parents[1]
KITS = {
    'portrait': 'blender/portraits/render.py', 'people': 'blender/people/render.py',
    'vehicle': 'blender/vehicles/render.py', 'building': 'blender/buildings/render.py',
    'overhead': 'blender/buildings/overhead.py', 'damage': 'blender/buildings/render.py',
    'cursor': 'blender/loading/render.py', 'ui': 'ui_art/render.py',
}
FLAGS = {name: f'--{name}-pngs' for name in KITS}
# The organiser tabs as the owner chose them (2026-12-20): the gang trio as a soft illustration (chest-up crop B),
# the accountant in the same style (A); the counsel, rivals, options, newspaper and
# statistics tabs painted as objects. Printed at full detail: the owner found the medium digitized print too blurry
# in play (2026-12-20) and asked for the previous, undigitized tabs back.
TABS = ['--tailored-trio', 'B', '--tailored-accountant', 'A', '--tailored-counsel', 'P1', '--tailored-rivals', 'P1',
        '--tailored-options', 'A', '--tailored-newspaper', 'B', '--tailored-stats', 'A',
        '--tailored-map']
MENUS = {
    'main': '', 'new-game': '320,99', 'details': '320,99;320,151', 'game-options': '320,99;320,345',
    'advanced': '320,99;320,345;320,451', 'scene-select': '320,99;320,345;320,54', 'load': '320,174',
    'lesson-list': '320,254', 'network-notice': '320,214', 'hall': '320,296', 'next-best': '320,296;80,451',
    'credits': '320,334', 'short': '320,99;320,345;523,54',
}
# Record the most recent non-merge change to each kit as well as the full source revision.
CURSOR_PATHS = ['tools/ui_art/' + f + '.py' for f in ('cursors', 'cursor_convert', 'loading')]
KIT_PATHS = {
    'ui': ['tools/ui_art', 'tools/blender/portraits', 'tools/blender/buildings/overhead.py',
           'tools/blender/office', 'tools/blender/vehicles/showroom.py',
           'tools/blender/gunshop.py', 'tools/blender/third_party', *[':(exclude)' + p for p in CURSOR_PATHS]],
    'cursor': [*CURSOR_PATHS, 'tools/blender/loading'],
    'building': ['tools/blender/buildings', ':(exclude)tools/blender/buildings/damage*',
                  ':(exclude)tools/blender/buildings/overhead*'],
    'damage': ['tools/blender/buildings/damage*', 'tools/blender/buildings/render.py'],
    'overhead': ['tools/blender/buildings/overhead*', 'tools/blender/buildings/landmark*',
                 'tools/blender/buildings/emblems.py', 'tools/blender/vehicles/map_*.py'],
}


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT, text=True).strip()


def revision():
    if git('status', '--porcelain', '--', 'crates', 'tools', 'Cargo.*'):
        raise SystemExit('Commit the renderers and game before making a review.')
    return git('rev-parse', 'HEAD')


def run(log, args, cwd=ROOT, env=None):
    print(log.stem, flush=True)
    with log.open('w') as stream:
        result = subprocess.run(args, cwd=cwd, env=env, stdout=stream, stderr=subprocess.STDOUT)
    if result.returncode:
        raise RuntimeError(f'{log.stem} failed: see {log}')


def render(work, blender, jobs, opus_tabs=False, opus_buildings=False, cache=None):
    def studio(script, target, threads=None):
        # OPENGOC_BLENDER_THREADS: threads per Blender (default 2, light enough to share the PC). The cache key is
        # always made with 2, so another thread count reuses the same renders.
        threads = threads or os.environ.get('OPENGOC_BLENDER_THREADS', '2')
        return [blender, '-b', '--factory-startup', '-t', threads, '--python-exit-code', '1', '-P', script, '--', target]

    def blend(step, script, target, *extra):
        log = work/f'{step}.log'

        def into(folder):
            run(log, [*studio(script, folder), *extra])

        if cache is None:
            into(target)
        # The arguments, without the Blender path and the work folder.
        elif cache.render(step, target, into, [script], [*studio(script.name, 'OUT', '2')[1:], *extra]):
            log.write_text('Copied from the render cache.\n')

    def kit(name):
        script = ROOT / 'tools' / KITS[name]
        target = work / name
        if name == 'ui':
            reuse = [] if cache is None else ['--cache', cache.folder]
            run(work/'enamel.log',
                [sys.executable, script.with_name('enamel.py'), blender, work/'portrait', work/'studio', *reuse])
            run(work/'ui.log', [sys.executable, script, target, '--studio', work/'studio', '--portrait-pngs', work/'portrait'])
            blend('desk-props', ROOT/'tools/blender/office/desk_props.py', target)
        else:
            blend(name, script, target, *(['--damage'] if name == 'damage' else []))
        if name == 'vehicle':
            blend('street-sundries', script.with_name('sundries.py'), target)
        if name == 'people':
            blend('people-chalk', script.with_name('chalk_pose.py'), target)
            blend('people-blood', script.with_name('blood.py'), target)
        if name == 'cursor':
            run(work/'pointers.log', [sys.executable, ROOT/'tools/ui_art/cursors.py', target])
        if name == 'portrait':
            kit('ui')  # the studio needs the completed portrait strips
            if opus_tabs:
                blend('opus-tabs', ROOT/'tools/ui_art/tab_models.py', work/'opus-tabs')

    with ThreadPoolExecutor(max_workers=jobs) as pool:
        tasks = [pool.submit(kit, name) for name in KITS if name != 'ui']
        if opus_buildings:
            # The Opus 5.6 street buildings (tools/blender/buildings_opus), packed over the ordinary building kit.
            tasks.append(pool.submit(blend, 'opus-buildings', ROOT/'tools/blender/buildings_opus/render.py',
                                     work/'opus-buildings'))
        for task in tasks:
            task.result()


def find_ffmpeg(exe=None):
    if exe:
        return shutil.which(exe)
    path = shutil.which('ffmpeg')
    if not path and os.environ.get('ProgramFiles'):
        path = shutil.which(str(Path(os.environ['ProgramFiles'])/'Krita (x64)/bin/ffmpeg.exe'))
    return path


def pack(work, install, ffmpeg=None, opus_tabs=False, opus_buildings=False):
    args = [sys.executable, ROOT/'tools/make_art_pack.py', work/'pack']
    for folder, flag in FLAGS.items():
        args.extend([flag, work/folder])
    # Review strict pictures with the same traffic placement and movement rules as the install.
    args.extend(['--font-metrics', install, '--traffic-layout', install/'Graphics/MEDMAP_VEHICLES.spr'])
    args.extend(TABS)
    if opus_tabs:
        args.extend(['--opus-tabs', work/'opus-tabs'])
    if opus_buildings:
        args.extend(['--opus-buildings', work/'opus-buildings'])
    args.append('--sound')
    encoder = find_ffmpeg(ffmpeg)
    if encoder:
        args.extend(['--ffmpeg', str(Path(encoder).resolve())])
    else:
        print('FFmpeg not found: building effects only, skipping music. Use --ffmpeg EXE.', flush=True)
        args.append('--no-music')
    run(work/'pack.log', args)
    return bool(encoder)


def build(work):
    """Get the actual binaries from Cargo, not a potentially stale target/release directory."""
    log = work/'build.log'
    run(log, ['cargo', 'build', '--locked', '--release', '-p', 'game', '-p', 'formats', '--message-format=json'])
    products = {}
    dependency_dirs = set()
    for line in log.read_text(encoding='utf8', errors='replace').splitlines():
        if line.startswith('{'):
            item = json.loads(line)
            if item.get('reason') == 'compiler-artifact':
                products[item['target']['name']] = item
                # Cargo 1.101 splits dependencies across per-package output directories.
                dependency_dirs.update(Path(p).parent for p in item['filenames']
                                       if p.endswith(('.rlib', '.dll', '.so', '.dylib')))
    exe = Path(products['game']['executable'])
    lib = next(Path(p) for p in products['formats']['filenames'] if p.endswith('.rlib'))
    fixture = work/('fixture' + exe.suffix)
    search = [arg for path in sorted(dependency_dirs) for arg in ('-L', f'dependency={path}')]
    run(work/'fixture-build.log', ['rustc', '--edition=2021', *search,
                                  '--extern', f'formats={lib}', ROOT/'tools/art_review_damage.rs', '-o', fixture])
    return exe, fixture


def screens(damage):
    """Names are stable keys for comparing reviews. Menus have a single native size."""
    for name, clicks in MENUS.items():
        yield name, ['--menu', *(['--menu-click', clicks] if clicks else []), '--menu-png']
    yield 'desk-1024', [*art_audit.STARTS[0][1], '--res', '1024', '--organiser', art_audit.LIEUTENANTS, '--png']
    for width in ('800', '640'):
        res = ['--res', width]
        first = [*art_audit.STARTS[0][1], *res]
        for page in [*art_audit.ORGANISER, 'recruit']:
            yield f'book-{page}-{width}', [*first, '--organiser', page, '--png']
        # Secondary views use a click inside each control, not sprite origins.
        info, fleet = ('128,140', '346,479') if width == '800' else ('105,110', '276,384')
        yield f'book-info-{width}', [*first, '--organiser', 'options', '--click', info, '--png']
        yield f'book-fleet-{width}', [*first, '--organiser', 'resources', '--click', fleet, '--png']
        yield f'week-box-{width}', [*first, '--week-box', '--png']
        for name, start in art_audit.STARTS[:3]:
            yield f'street-{name}-{width}', [*start, *res, '--ticks', '600', '--in-street', '--png']
        yield f'damage-{width}', ['--save', damage, *res, '--view', 'street', '--at', '27,27', '--no-cut', '--png']
        for name, extra in [('roof', ['--in-rooftop']), ('plan', []), ('popup', ['--popup', 'lt']),
                            ('building', ['--building', 'auto-controlled', '--building-buttons']),
                            ('log', ['--in-street', '--log', '0']), ('tip', ['--in-street', '--hover', '134,32'])]:
            yield f'{name}-{width}', [*first, '--ticks', '600', *extra, '--png']


def capture(work, game, fixture, install, game_exe):
    # Clear inherited pack, trace, mod and edition settings for both halves of the proof.
    env = {k: v for k, v in os.environ.items() if not k.startswith('OPENGOC_')}
    env.update(OPENGOC_GAME_DIR=str(install), OPENGOC_GAME_EXE=str(game_exe), XDG_DATA_HOME=str(work))
    strict = dict(env, OPENGOC_ASSET_MODE='packonly', OPENGOC_ASSET_PACK=str(work/'pack'))
    original, damage = work/'start.sav', work/'damage.sav'
    if original.exists() or damage.exists():
        raise FileExistsError('The review needs a fresh work directory.')
    run(work/'start.log', [game, *art_audit.STARTS[0][1], '--ticks', '600', '--save-out', original], work, strict)
    run(work/'damage.log', [fixture, original, damage], work, env)
    for label, source, settings in [('new', work/'pack', strict), ('install', install, env)]:
        dest = work/label
        dest.mkdir()
        for key, args in screens(damage):
            run(dest/f'{key}.log', [game, *args, dest/f'{key}.png'], dest, settings)
        # Menu captures have one native size. Check both game resolution requests
        # against that image, rather than pretending a scaled copy is another layout.
        for key in ('main', 'new-game', 'scene-select', 'short'):
            with Image.open(dest/f'{key}.png') as native:
                for width in ('640', '800'):
                    probe = dest/f'{key}-{width}.png'
                    click = ['--menu-click', MENUS[key]] if MENUS[key] else []
                    run(probe.with_suffix('.log'), [game, '--res', width, '--menu', *click, '--menu-png', probe], dest, settings)
                    with Image.open(probe) as alternate:
                        if alternate.size != native.size or alternate.convert('RGB').tobytes() != native.convert('RGB').tobytes():
                            raise ValueError(f'{key}: resolution {width} needs its own sheet')
        for width in (800, 640):
            # The loading stills are not reached by the headless switch.
            for subject in ('Loading', 'Prison'):
                with Image.open(source/'Graphics'/f'{subject}{width}.bmp') as im:
                    im.convert('RGB').save(dest/f'{subject.lower()}-{width}.png')
            with Image.open(dest/f'street-scene1-{width}.png') as im:
                w, h = im.size
                im.crop((w-128, h-120, w, h)).save(dest/f'clock-{width}.png')
            with Image.open(dest/f'book-{art_audit.LIEUTENANTS}-{width}.png') as im:
                im.crop((0, 0, width//2, width*3//4)).save(dest/f'person-card-{width}.png')
            # Integer enlargement keeps individual ink and outline pixels visible.
            for key, page, bounds in [('skills', 'gangs', (428, 52, 484, 540)),
                                      ('ratings', 'gangs', (560, 48, 677, 336)),
                                      ('pay', art_audit.LIEUTENANTS, (54, 154, 310, 208))]:
                with Image.open(dest/f'book-{page}-{width}.png') as im:
                    cut = im.crop(tuple(round(v*width/800) for v in bounds))
                    cut.resize((cut.width*3, cut.height*3), Image.Resampling.NEAREST).save(dest/f'{key}-3x-{width}.png')


def publish(work, output, head, music):
    stage = work/'review'
    stage.mkdir()
    lines = [f'Art review {head}', 'Left: new, strict packonly. Right: install, no pack.',
             'All flags on: ' + ' '.join(FLAGS.values()) + ' --font-metrics --traffic-layout --sound',
             'Six music tracks included.' if music else 'FFmpeg not found: --no-music, effects only.',
             'The private copy supplies font and traffic metrics and local simulation rules, not replacement pixels.',
             'Kit source commits (last change; an unchanged render may come from the cache):']
    for kit in KITS:
        paths = KIT_PATHS.get(kit, ['tools/' + Path(KITS[kit]).parent.as_posix()])
        lines.append(f"  {kit}: " + git('log', '-1', '--no-merges', '--format=%h', head, '--', *paths))
    lines += ['Both columns use the same game build and private data. The menus have one native size.',
              'Both 640 and 800 requests for main, new-game, scene-select and short match their native menu frame.',
              'The book opens on each page. Info and fleet use clicks. The week box follows a weekly turn.',
              'Person card and clock are native crops of the book and street.',
              'Skills, ratings and pay details are 3x nearest-neighbour crops of those same frames.',
              'City views use 600 ticks. Damage is staged on a new temporary save; no live attack or effects.',
              'Loading and prison are decoded stills, not live transitions. Credits do not play the movie.',
              'Private review only. Do not commit these images, save fixtures or the pack.']
    names = [key for key, _ in screens(None)]
    names += [f'{key}-{width}' for width in (800, 640) for key in ('loading', 'prison', 'clock', 'person-card', 'skills-3x', 'ratings-3x', 'pay-3x')]
    cards = []
    for key in names:
        with Image.open(work/'new'/f'{key}.png') as left, Image.open(work/'install'/f'{key}.png') as right:
            if left.size != right.size:
                raise ValueError(f'{key}: mismatched frames {left.size}, {right.size}')
            w, h = left.size
            sheet = Image.new('RGB', (2*w+4, h+24), '#272521')
            for x, tag, image in [(0, 'new', left), (w+4, 'install', right)]:
                sheet.paste(image, (x, 24))
                ImageDraw.Draw(sheet).text((x+6, 5), tag, fill='#ffedcc')
            sheet.save(stage/f'{key}.png')
        cards.append(f'<section id="{key}"><h2><a href="{key}.png">{key}</a></h2>'
                     f'<img loading="lazy" src="{key}.png" alt="{key}, new then install"></section>')
    notes = '\n'.join(lines) + '\n'
    (stage/'README.txt').write_text(notes, encoding='utf8')
    links = ' '.join(f'<a href="#{key}">{key}</a>' for key in names)
    page = ('<!doctype html><meta charset="utf-8"><title>Art review ' + head[:8] + '</title>'
            '<style>body{background:#242320;color:#eee4ce;font:16px/1.6 sans-serif;margin:2em}'
            'a{color:#ecc680;margin-right:1em}img{max-width:100%}pre{white-space:pre-wrap}</style>'
            '<pre>' + html.escape(notes) + '</pre><nav>' + links + '</nav>' + '\n'.join(cards))
    (stage/'index.html').write_text(page, encoding='utf8')
    if output.exists():
        raise FileExistsError(output)
    stage.rename(output)
    print(output, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('output', type=Path, help='private parent directory outside git; creates a commit subdirectory')
    parser.add_argument('--blender', default='blender')
    parser.add_argument('--ffmpeg', help='FFmpeg executable with libmp3lame')
    # The Opus 5.6 tab set (tab_models.py) is the default since the owner chose it on 2026-12-21;
    # --tailored-tabs prints the earlier tailored set (TABS) instead.
    parser.add_argument('--tailored-tabs', dest='opus_tabs', action='store_false',
                        help='print the earlier tailored tab pictures (TABS) instead of the Blender set')
    parser.add_argument('--opus-tabs', dest='opus_tabs', action='store_true', default=True,
                        help='print the Blender tab pictures and Help (the default)')
    # The Opus 5.6 street buildings are the default too (owner choice 2026-12-21); --classic-buildings prints the
    # ordinary building kit alone.
    parser.add_argument('--classic-buildings', dest='opus_buildings', action='store_false',
                        help='print the ordinary street buildings instead of the Opus 5.6 set')
    parser.add_argument('--opus-buildings', dest='opus_buildings', action='store_true', default=True,
                        help='print the Opus 5.6 street buildings (the default)')
    parser.add_argument('--jobs', type=int, choices=range(1, 5), default=2)
    parser.add_argument('--no-cache', dest='cache', action='store_false',
                        help='render everything; neither read nor write <output>/.render-cache')
    args = parser.parse_args()
    head = revision()
    install = Path(os.environ['OPENGOC_GAME_DIR']).resolve(strict=True)
    game_exe = Path(os.environ['OPENGOC_GAME_EXE']).resolve(strict=True)
    parent = args.output.resolve()
    if parent.is_relative_to(ROOT) or parent.is_relative_to(install):
        parser.error('choose a private output folder outside the checkout and install')
    output = parent/git('rev-parse', '--short', head)
    if output.exists():
        parser.error(f'{output} already exists; choose a fresh parent')
    parent.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix='.work-', dir=parent))
    print('Private work area:', work, flush=True)
    with ThreadPoolExecutor(max_workers=1) as pool:
        binaries = pool.submit(build, work)
        cache = render_cache.Cache(parent/'.render-cache', args.blender) if args.cache else None
        render(work, args.blender, args.jobs, args.opus_tabs, args.opus_buildings, cache)
        music = pack(work, install, args.ffmpeg, args.opus_tabs, args.opus_buildings)
        game, fixture = binaries.result()
    capture(work, game, fixture, install, game_exe)
    if head != revision():
        raise SystemExit('Source changed during the review; not publishing.')
    publish(work, output, head, music)


if __name__ == '__main__':
    main()
