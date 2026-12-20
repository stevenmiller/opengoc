# SPDX-License-Identifier: GPL-3.0-or-later
"""Shared camera and naming conventions. No Pillow or Blender dependencies."""
from math import radians

# Projected feet and shadow radii in the common frame. Unlike a car, furniture
# shares its anchor with the shadow. Compensate for class 1's rightward shift
# in street_draw::anchor so the trunk sits on the same line as the lamp posts.
PROPS = {
    'lamp': ((64, 90), (8, 4)),
    'lamp-twin': ((64, 90), (9, 4)),
    'tree-round': ((42, 86), (21, 9)),
    'tree-columnar': ((42, 86), (19, 9)),
    'hydrant': ((63, 89), (6, 3)),
    'bin': ((64, 90), (10, 5)),
}
CROWNS = ('tree-round-v1', 'tree-round-v2', 'tree-round-v3', 'tree-round-v4')
CARS = ('sedan', 'pickup', 'police', 'coupe', 'delivery')
# Additional bodies. The tram repeats its four views to fill a full turntable.
STYLES = ('taxi', 'crates', 'van', 'tram')
# Period repaints: model k is `<model><k>`, model 0 keeps its plain name and paint. The game chooses a
# repaint per vehicle (street_draw.rs:pack_variant); police cars keep their one look.
REPAINTS = {'sedan': 5, 'coupe': 3, 'pickup': 3, 'crates': 3, 'delivery': 3, 'van': 3}
BODIES = (*CARS, *STYLES, *(f'{m}{k}' for m, n in REPAINTS.items() for k in range(1, n + 1)))
MODELS = (*CARS, *PROPS, *BODIES[len(CARS):])
# Legacy kits include two pavement trees in the car atlas. The current kit
# renders every tree separately through the taller furniture gate.
CURRENT_MODELS = tuple(name for name in MODELS if not name.startswith('tree-'))
DIRECTIONS = 16
WIDTH, HEIGHT = 128, 96
SCALE = 19  # pixels per metre across the view
GROUND = 64  # projected chassis origin, measured from top of frame
# Class 8: the rail pairs cross the anchor at lifts 34 and 36 in
# opposite views. Use the midpoint for all four reversible headings.
TRAM_GROUND = HEIGHT - 35
PITCH = radians(30)


def yaw(direction):
    # In street_draw::anchor, -sy goes up-left and +sx goes up-right.
    return radians(135 - direction * 360 / DIRECTIONS)


def tram_yaw(direction):
    # Tram08_tick supplies heading + 1 in a four-way bank, not a car's
    # sixteen-way heading. Direction zero travels down-left on the street.
    return yaw(((direction - 1) % 4) * (DIRECTIONS // 4))


def filename(model, direction):
    return f'{model}-{direction:02d}.png'
