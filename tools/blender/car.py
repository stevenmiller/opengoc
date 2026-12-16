# SPDX-License-Identifier: GPL-3.0-or-later
"""Invented low-poly car."""
import os
import sys
sys.path.insert(0, os.path.dirname(__file__))
from common import box, material, render, start
start()
paint = material('paint', (0.55, 0.10, 0.08))
glass = material('glass', (0.17, 0.28, 0.34))
tire = material('tires', (0.06, 0.06, 0.06))
box('body', (0, 0, 0.42), (1.4, 2.8, 0.55), paint)
box('cabin', (0, 0.12, 0.83), (1.2, 1.25, 0.45), glass)
box('roof', (0, 0.12, 1.08), (1.25, 1.3, 0.08), paint)
for x in (-0.72, 0.72):
    for y in (-0.9, 0.9):
        box('wheel', (x, y, 0.22), (0.25, 0.5, 0.4), tire)
render('car')
