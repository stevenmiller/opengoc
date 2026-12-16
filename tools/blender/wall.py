# SPDX-License-Identifier: GPL-3.0-or-later
"""Invented wall with recessed-looking windows."""
import os
import sys
sys.path.insert(0, os.path.dirname(__file__))
from common import box, material, render, start
start()
brick = material('brick', (0.53, 0.27, 0.20))
trim = material('trim', (0.65, 0.60, 0.50))
glass = material('glass', (0.10, 0.20, 0.24))
box('wall', (0, 0, 0.85), (3, 0.25, 2.4), brick)
for x in (-0.75, 0.75):
    box('frame', (x, -0.15, 1.15), (0.85, 0.1, 1.1), trim)
    box('glass', (x, -0.22, 1.15), (0.65, 0.04, 0.9), glass)
    box('mullion', (x, -0.25, 1.15), (0.05, 0.03, 0.9), trim)
    box('sill', (x, -0.26, 0.64), (0.94, 0.2, 0.08), trim)
render('wall')
