# SPDX-License-Identifier: GPL-3.0-or-later
"""Skill sorter: the raised rail and individual selected keys use the same scenes."""
from PIL import Image, ImageDraw

import paintings


# skill_bars (organiser.rs): intelligence, then skill bytes 9,3,7,1,8,0,5,6,2,4.
SCENES = paintings.KEYS[:11]


def tile(index, side, pressed=False):
    return paintings.key(SCENES[index], side, side, pressed, rating=index)


def rail(w, h):
    # Centre each under its pressed frame, accounting for the small background's offset.
    x, y, step, side = (27,9,43,40) if w > 60 else (20,9,34,32)
    image = Image.new('RGBA', (w,h))
    ImageDraw.Draw(image).rounded_rectangle((x-3,1,w-1,h-2), 3, '#b1a487', '#615344')
    for i in range(len(SCENES)):
        image.alpha_composite(tile(i,side), (x,y+step*i))
    return image
