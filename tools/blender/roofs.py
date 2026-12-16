# SPDX-License-Identifier: GPL-3.0-or-later
"""Three small invented rooftop models."""
import os
import sys
sys.path.insert(0, os.path.dirname(__file__))
from common import box, material, render, start

for variant in range(3):
    start(20)
    roof = material('roof', ((0.38, 0.15, 0.10), (0.23, 0.26, 0.28), (0.39, 0.36, 0.29))[variant])
    rim = material('rim', (0.47, 0.44, 0.37))
    metal = material('metal', (0.30, 0.33, 0.34))
    box('roof', (0, 0, 0), (3, 3, 0.18), roof)
    for x in (-1.45, 1.45):
        box('parapet', (x, 0, 0.18), (0.12, 3, 0.3), rim)
    for y in (-1.45, 1.45):
        box('parapet', (0, y, 0.18), (3, 0.12, 0.3), rim)
    if variant == 0:
        for y in (-0.9, -0.45, 0, 0.45, 0.9):
            box('seam', (0, y, 0.1), (2.75, 0.045, 0.03), rim)
        box('chimney', (0.65, 0.55, 0.4), (0.4, 0.4, 0.65), rim)
    elif variant == 1:
        box('vent', (0, 0, 0.3), (0.8, 0.65, 0.42), metal)
        box('cap', (0, 0, 0.54), (1.0, 0.85, 0.08), rim)
    else:
        box('skylight', (0, 0, 0.24), (1.3, 0.9, 0.25), metal)
        for x in (-0.45, 0, 0.45):
            box('bar', (x, 0, 0.38), (0.05, 0.9, 0.04), rim)
    render('roof' + str(variant))
