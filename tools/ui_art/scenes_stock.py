# SPDX-License-Identifier: GPL-3.0-or-later
"""The Resources stock: the approved weapon models and our own street cars, lit and painted
nearer to the original rows. The cameras stay where gunshop.py and showroom.py put them, so
that every outline still fits its frame.
"""
from pathlib import Path
import sys

import key_models as k
import scene_plan

# The studios have modules named like some of ours (loading, layout). Look at theirs alone.
_ours = sys.path[:]
sys.path[:] = [str(Path(__file__).resolve().parents[1]/'blender')]+[p for p in _ours if Path(p) != Path(__file__).resolve().parent]
import gunshop
from vehicles import showroom
sys.path[:] = _ours


def _square(scene, exposure):
    scene.render.resolution_x = scene.render.resolution_y = scene_plan.STOCK.SIDE
    scene.cycles.samples = 48
    scene.view_settings.view_transform, scene.view_settings.look = 'AgX', 'AgX - High Contrast'
    scene.view_settings.exposure = exposure
    k.scene = scene


def _gun(name, exposure=.55):
    def build():
        _square(gunshop.stage(name), exposure)
    return build


def _car(name, colour, exposure=.25):
    def build():
        _square(showroom.stage(name, colour), exposure)
    return build


BUILDERS = {
    'saloon': _car('saloon', (.100, .095, .060), .5),
    'sedan': _car('sedan', (.100, .095, .060), .5),
    'truck': _car('van', (.27, .115, .020), .1),
    'coupe': _car('coupe', (.56, .012, .022), .1),
    **{name: _gun(name, exposure) for name, exposure in (('twins', .75), ('tommy', .6), ('rifle', .5), ('shotgun', .5), ('revolver', .6))},
    'bundle': _gun('dynamite', .4),
}
