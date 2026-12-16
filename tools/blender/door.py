# SPDX-License-Identifier: GPL-3.0-or-later
"""Invented door in a masonry surround."""
import os
import sys
sys.path.insert(0, os.path.dirname(__file__))
from common import box, material, render, start
start()
stone = material('stone', (0.57, 0.54, 0.48))
wood = material('wood', (0.27, 0.15, 0.09))
metal = material('metal', (0.75, 0.62, 0.31))
box('wall', (0, 0, 0.85), (3, 0.25, 2.4), stone)
box('frame', (0, -0.17, 0.65), (1.25, 0.12, 2), wood)
box('door', (0, -0.25, 0.65), (0.95, 0.06, 1.75), wood)
for z in (0.25, 1.0):
    box('panel', (0, -0.29, z), (0.68, 0.03, 0.5), stone)
box('handle', (0.3, -0.33, 0.65), (0.12, 0.08, 0.1), metal)
render('door')
