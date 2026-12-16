# SPDX-License-Identifier: GPL-3.0-or-later
"""Invented paving slabs and kerb."""
import os
import sys
sys.path.insert(0, os.path.dirname(__file__))
from common import box, material, render, start
start()
base = material('paving', (0.52, 0.49, 0.43))
edge = material('edge', (0.68, 0.64, 0.56))
gap = material('gap', (0.25, 0.24, 0.22))
box('base', (0, 0, 0), (3.5, 3.5, 0.14), gap)
for x in (-1.1, 0, 1.1):
    for y in (-0.8, 0.2, 1.2):
        box('slab', (x, y, 0.09), (1.03, 0.93, 0.1), base)
box('kerb', (0, -1.48, 0.17), (3.5, 0.48, 0.26), edge)
render('kerb')
