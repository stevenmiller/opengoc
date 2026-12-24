# SPDX-License-Identifier: GPL-3.0-or-later
"""Build or play a self-contained OpenGOC pack. No installed game required.

Every build needs Blender 5.2 or newer: the interface art renders some pictures with it. The quick build stops
there and uses simple stand-ins for people, vehicles and buildings; --full renders those in 3D as well (much longer).
--sound adds the project's own sound effects and music (needs FFmpeg); without it the game starts muted.
"""
import argparse
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

TOOLS = Path(__file__).resolve().parent
BLENDER_NEEDED = (5, 2)
SOUND_MARKER = 'synth-audio.sha256'  # sound_samples/build.py MARKER: the pack has the generated sound and music
BLENDER_HELP = ('Install Blender 5.2 or newer (see docs/player/independent-mode.md) and put `blender` on your PATH, '
                'or pass --blender with the path to the Blender program.')


def blender_version(text):
    """The (major, minor) of Blender's `--version` output, or None."""
    found = re.search(r'Blender (\d+)\.(\d+)', text)
    return (int(found.group(1)), int(found.group(2))) if found else None


def check_blender(blender):
    """The usable Blender command, or SystemExit with a message a beginner can act on."""
    path = shutil.which(blender) or (blender if Path(blender).is_file() else None)
    if path is None:
        raise SystemExit(f'Blender not found ({blender}). Every build needs it, the quick build too. {BLENDER_HELP}')
    try:
        run = subprocess.run([path, '-b', '--factory-startup', '--version'], capture_output=True, text=True,
                             errors='replace', timeout=300)
    except OSError as e:
        raise SystemExit(f'Blender ({path}) does not start: {e}. {BLENDER_HELP}')
    output = run.stdout + run.stderr
    version = blender_version(output)
    if run.returncode != 0 or version is None:
        hint = ''
        if 'shared librar' in output and sys.platform.startswith('linux'):
            hint = (' A system library is missing. On Ubuntu or Debian try: '
                    'sudo apt install libsm6 libice6 libopengl0 libxt6 libxi6 libxxf86vm1 libxrender1 libxkbcommon0')
        last = output.strip().splitlines()[-3:]
        raise SystemExit(f'Blender ({path}) failed to run:\n  ' + '\n  '.join(last) + hint)
    if version < BLENDER_NEEDED:
        raise SystemExit(f'Blender {version[0]}.{version[1]} is too old ({path}). {BLENDER_HELP}')
    return path


def check_python():
    if sys.version_info < (3, 10):
        raise SystemExit('Python 3.10 or newer is needed (this is %d.%d).' % sys.version_info[:2])
    missing = []
    for module, package in (('PIL', 'Pillow'), ('numpy', 'numpy')):
        try:
            __import__(module)
        except ImportError:
            missing.append(package)
    if missing:
        raise SystemExit(f'Missing Python packages: run  {Path(sys.executable).name} -m pip install {" ".join(missing)}')


def finished_beside(out):
    """The finished builds next to `out`, as a hint for --play."""
    try:
        found = sorted(p.name for p in out.parent.iterdir() if (p / 'pack' / 'manifest.toml').is_file())
    except OSError:
        found = []
    return f' Finished builds in {out.parent}: {", ".join(found)}' if found else ''


def check_ffmpeg():
    path = shutil.which('ffmpeg')
    if path is None:
        hint = ' On Ubuntu or Debian: sudo apt install ffmpeg' if sys.platform.startswith('linux') else ''
        raise SystemExit('--sound needs FFmpeg on your PATH.' + hint)
    return path


def build(out, blender, full=False, ffmpeg=None):
    """Keep the intermediate artwork beside the pack, never in an install."""
    out.mkdir(parents=True, exist_ok=False)
    pack = out / 'pack'
    options = []

    def python(script, *args):
        subprocess.run([sys.executable, TOOLS / script, *args], check=True)

    if full:
        for option, script in [('--vehicle-pngs', 'vehicles/render'), ('--people-pngs', 'people/render'),
                               ('--building-pngs', 'buildings/render'), ('--damage-pngs', 'buildings/render'),
                               ('--overhead-pngs', 'buildings/overhead'), ('--portrait-pngs', 'portraits/render'),
                               ('--cursor-pngs', 'loading/render')]:
            kit = option.removeprefix('--').removesuffix('-pngs')
            cmd = [blender, '-b', '--factory-startup', '-t', '2', '--python-exit-code', '1',
                   '-P', TOOLS / 'blender' / (script + '.py'), '--', out / kit]
            if kit == 'damage':
                cmd.append('--damage')
            subprocess.run(cmd, check=True)
            # Small second steps into the same folder.
            more = {'people': 'people/chalk_pose.py', 'vehicle': 'vehicles/sundries.py'}.get(kit)
            if more:
                cmd[cmd.index('-P') + 1] = TOOLS / 'blender' / more
                subprocess.run(cmd, check=True)
            options.extend([option, out / kit])
        python('ui_art/cursors.py', out / 'cursor')
    python('ui_art/render.py', out / 'ui', '--blender', blender)
    if ffmpeg:
        options.extend(['--sound', '--ffmpeg', ffmpeg])
    python('make_art_pack.py', pack, '--ui-pngs', out / 'ui', *options)
    python('make_data_pack.py', pack)
    print('Pack ready:', pack, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('folder', type=Path, help='new output folder, or the existing one with --play')
    parser.add_argument('--blender', default='blender', help='Blender 5.2+ program (default: blender on the PATH)')
    parser.add_argument('--full', action='store_true', help='also render people, vehicles and buildings in 3D (long)')
    parser.add_argument('--sound', action='store_true', help='also make sound effects and music (needs FFmpeg)')
    parser.add_argument('--play', action='store_true', help='reuse a finished build instead of generating one')
    parser.add_argument('--game', type=Path, help='start this OpenGOC executable after building or with --play')
    parser.add_argument('--new', action='store_true', help='go straight to the independent scenario')
    args = parser.parse_args()
    out = args.folder.expanduser().resolve()
    if (args.play or args.new) and not args.game:
        parser.error('--play and --new require --game')
    if args.play and (args.full or args.sound):
        parser.error('--full and --sound are for building, not --play')
    game = None
    if args.game:
        game = args.game.expanduser().resolve()
        if not game.is_file():
            exe = ' (on Linux and macOS the program has no .exe)' if game.suffix == '.exe' else ''
            parser.error(f'no game program at {game}{exe}. Build it first: cargo build --release -p game')
    if args.play:
        if not (out / 'pack' / 'manifest.toml').is_file():
            parser.error(f'no finished build in {out}: build it first, without --play.' + finished_beside(out))
    else:
        if out.exists():
            parser.error('choose a new output folder or use --play with an existing build')
        check_python()
        ffmpeg = check_ffmpeg() if args.sound else None
        build(out, check_blender(args.blender), args.full, ffmpeg)
    if game:
        env = os.environ.copy()
        for name in ('OPENGOC_GAME_EXE', 'OPENGOC_GAME_DIR', 'GANGSTERS_DIR', 'OPENGOC_ASSET_INSTALL_ALLOW'):
            env.pop(name, None)
        env.update(OPENGOC_ASSET_MODE='independent', OPENGOC_ASSET_PACK=str(out / 'pack'))
        # a pack without the sound build has only placeholder sounds: start muted
        cmd = [game] if (out / 'pack' / SOUND_MARKER).is_file() else [game, '--mute']
        if args.new:
            cmd.extend(['--new', 'Dockside Dues'])
        return subprocess.call(cmd, cwd=out, env=env)


if __name__ == '__main__':
    sys.exit(main())
