# SPDX-License-Identifier: GPL-3.0-or-later
"""Render the later sittings of painted keys.

Run in Blender 5.2: -P scene_models.py -- STUDIO [--sitting TAG] [subject ...]
"""
from importlib import import_module
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import order_models
import scene_plan


def main(folder, names, tag=None):
    for sitting in scene_plan.SITTINGS:
        if tag not in (None, sitting.tag):
            continue
        wanted = [name for name in names if name in sitting.SUBJECTS]
        if not names or wanted:
            order_models.main(folder, wanted, sitting, import_module(scene_plan.MODULES[sitting.tag]).BUILDERS, 'scene-')


if __name__ == '__main__':
    target, *subjects = sys.argv[sys.argv.index('--')+1:]
    tag = None
    if subjects[:1] == ['--sitting']:
        tag, subjects = subjects[1], subjects[2:]
    main(Path(target).resolve(), subjects, tag)
