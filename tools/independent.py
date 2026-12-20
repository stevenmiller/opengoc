# SPDX-License-Identifier: GPL-3.0-or-later
"""Build or play a self-contained OpenGOC pack. No installed game required."""
import argparse
import os
from pathlib import Path
import subprocess
import sys

TOOLS = Path(__file__).resolve().parent


def build(out, blender):
    """Keep the intermediate artwork beside the pack, never in an install."""
    out.mkdir(parents=True, exist_ok=False)
    pack = out / 'pack'
    options = []

    def python(script, *args):
        subprocess.run([sys.executable, TOOLS / script, *args], check=True)

    if blender:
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
            options.extend([option, out / kit])
        python('ui_art/cursors.py', out / 'cursor')
    python('ui_art/render.py', out / 'ui')
    python('make_art_pack.py', pack, '--ui-pngs', out / 'ui', *options)
    python('make_data_pack.py', pack)
    print('Pack ready:', pack, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path, help='new output folder, or the existing one with --play')
    parser.add_argument('--blender', help='Blender executable for full 3D artwork (otherwise use simple graphics)')
    parser.add_argument('--play', action='store_true', help='reuse a finished build instead of generating one')
    parser.add_argument('--game', type=Path, help='start this OpenGOC executable after building or with --play')
    parser.add_argument('--new', action='store_true', help='go straight to the independent scenario')
    args = parser.parse_args()
    out = args.folder.expanduser().resolve()
    if (args.play or args.new) and not args.game:
        parser.error('--play and --new require --game')
    if args.play and args.blender:
        parser.error('--blender is for building, not --play')
    if not args.play:
        if out.exists():
            parser.error('choose a new output folder or use --play with an existing build')
        build(out, args.blender)
    if args.game:
        env = os.environ.copy()
        for name in ('OPENGOC_GAME_EXE', 'OPENGOC_GAME_DIR', 'GANGSTERS_DIR', 'OPENGOC_ASSET_INSTALL_ALLOW'):
            env.pop(name, None)
        env.update(OPENGOC_ASSET_MODE='independent', OPENGOC_ASSET_PACK=str(out / 'pack'))
        cmd = [args.game.resolve(), '--mute']
        if args.new:
            cmd.extend(['--new', 'Dockside Dues'])
        return subprocess.call(cmd, cwd=out, env=env)


if __name__ == '__main__':
    sys.exit(main())
