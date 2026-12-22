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


def _car(model, colour, view, exposure=.25):
    def build():
        _square(showroom.stage(model, colour, view), exposure)
    return build


BUILDERS = {
    'sedan': _car('sedan', (.115, .130, .105), (4.4, -10, 2.2), .45),
    'truck': _car('delivery', (.42, .155, .022), (6.2, -10, 3.6)),
    'coupe': _car('coupe', (.56, .012, .022), (9, -8, 4)),
    **{name: _gun(name, exposure) for name, exposure in (('twins', .75), ('tommy', .6), ('rifle', .5), ('shotgun', .5), ('revolver', .6))},
    'bundle': _gun('dynamite', .4),
}
