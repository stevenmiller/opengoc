# SPDX-License-Identifier: GPL-3.0-or-later
"""Generate icons from the supplied project artwork, using Pillow.

Run from the repository root: python tools/generate_icons.py
The 512px source is project-owned artwork.
"""
from pathlib import Path
from PIL import Image

assets = Path(__file__).resolve().parents[1] / 'assets'
source = Image.open(assets / 'opengoc-512.png').convert('RGBA')
assert source.size == (512, 512)
source.resize((256, 256), Image.Resampling.LANCZOS).save(assets / 'opengoc-256.png')
source.save(assets / 'opengoc.ico', sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])
# Cool blue colour treatment distinguishes the editor while retaining the shape.
r, g, b, a = source.split()
editor = Image.merge('RGBA', (b, g, r, a))
editor.save(assets / 'editor.ico', sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])
