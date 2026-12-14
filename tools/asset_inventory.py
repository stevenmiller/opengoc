#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Count install files without reading their contents; output is private."""

import os
from collections import defaultdict
from pathlib import Path

# Extensions are ambiguous: a document can describe only some files of a type.
DOCS = {
    '.spr': 'spr.md', '.pal': 'spr.md', '.tyl': 'tyl.md',
    '.smk': 'smk.md', '.raw': 'sound.md', '.wav': 'sound.md',
    '.xtx': 'xtx.md', '.txt': 'tables.md, xtx.md', '.vs': 'vehscript.md',
    '.idx': 'help.md', '.dat': 'help.md, locations.md, misc.md, pack.md, people.md, sound.md, vehicles.md',
    '.hor': 'misc.md', '.ver': 'misc.md',
}


def main():
    root = Path(os.environ['GANGSTERS_DIR'])
    if not root.is_dir():
        raise SystemExit('GANGSTERS_DIR is not a directory')
    totals = defaultdict(lambda: [0, 0])
    for directory, subdirs, files in os.walk(root, followlinks=False):
        subdirs[:] = [d for d in subdirs if not (Path(directory) / d).is_symlink()]
        for name in files:
            path = Path(directory) / name
            if path.is_symlink():
                continue
            relative = path.relative_to(root)
            folder = relative.parts[0] if len(relative.parts) > 1 else '(root)'
            extension = path.suffix.lower() or '(none)'
            item = totals[folder, extension]
            item[0] += 1
            item[1] += path.stat().st_size
    print('folder\textension\tfiles\tbytes\tformat docs (docs/formats/)')
    for (folder, extension), (count, size) in sorted(totals.items()):
        docs = DOCS.get(extension, 'none')
        if ', ' in docs:
            docs = 'ambiguous: ' + docs
        print(f'{folder}\t{extension}\t{count}\t{size}\t{docs}')


if __name__ == '__main__':
    main()
