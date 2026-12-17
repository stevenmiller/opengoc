# SPDX-License-Identifier: GPL-3.0-or-later
"""Count how much of every startable map the Blender street art covers (docs/status/art-coverage.md).

Run from the repository root with OPENGOC_GAME_DIR pointing at a private COPY of the install, after
`cargo build --release -p formats -p game`. Nothing here is written into the repository:

    python tools/art_coverage.py <work-dir> [--new-city-seed N ...] > table.tsv

It writes <work-dir>/ids.txt (every piece id the building layout supplies), builds the small Rust counter
tools/art_coverage/count.rs, makes a generated new city with `game --new-city`, and prints tab separated rows:
`map <label> ground_missing ground_covered building_missing building_covered`, then
`miss <label> g|b <base id> <missing cells>`.
"""
import os
import pathlib
import subprocess
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from blender.buildings import layout  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent

def maps(game):
    # Every folder of the install that holds scenario or tutorial files: found at run time, never listed here.
    found = {p.parent for pattern in ('Scene*.dat', 'Tutorial*.dat') for p in game.glob(f'*/{pattern}')}
    for folder in sorted(found, key=lambda p: p.name):
        for path in sorted(folder.glob('*.dat'), key=lambda p: (len(p.stem), p.stem)):
            yield f'{folder.name}/{path.name}', path


def main():
    work = pathlib.Path(sys.argv[1])
    work.mkdir(parents=True, exist_ok=True)
    seeds = [int(s) for s in sys.argv[3:]] if len(sys.argv) > 2 and sys.argv[2] == '--new-city-seed' else [1]
    game = pathlib.Path(os.environ['OPENGOC_GAME_DIR'])
    (work / 'ids.txt').write_text(''.join(f'{p}\n' for m in layout.MODULES for p, _, _ in layout.cells(m)))
    deps = ROOT / 'target/release/deps'
    subprocess.run(['rustc', '--edition=2021', str(ROOT / 'tools/art_coverage/count.rs'), '-L', f'dependency={deps}',
                    '--extern', f'formats={ROOT / "target/release/libformats.rlib"}', '-o', str(work / 'count.exe')],
                   check=True, stderr=subprocess.DEVNULL)
    specs = [f'{label}={path}' for label, path in maps(game)]
    exe = os.environ.get('OPENGOC_GAME_EXE')
    for seed in seeds:
        save = work / f'new-city-{seed}.dat'
        subprocess.run([str(ROOT / 'target/release/game.exe'), '--new-city', str(seed), '--save-out', str(save)],
                       check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, cwd=work)
        specs.append(f'New city (seed {seed})={save}')
    out = subprocess.run([str(work / 'count.exe'), str(work / 'ids.txt'), *specs], check=True,
                         capture_output=True, text=True).stdout
    sys.stdout.write(out)


if __name__ == '__main__':
    main()
