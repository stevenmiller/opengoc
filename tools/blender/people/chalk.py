# SPDX-License-Identifier: GPL-3.0-or-later
"""The chalk line drawn round a body once it is taken away: the edge of our own figure from chalk_pose.py."""
from random import Random

from PIL import Image, ImageChops, ImageDraw, ImageFilter

from ..vehicles.convert import FRAME, crop

# Near-white and light grey, two greys of the street palette that no art kit quantizes into.
CHALK, WORN = 250, 220
CROSS = ImageFilter.Kernel((3, 3), (0, 1, 0, 1, 1, 1, 0, 1, 0), scale=5)


def silhouette(alpha, rng):
    """The drawn area at street size, a body as a hand would follow it."""
    # Work at the render's three samples per pixel. A slow wobble moves the edge by under half a street pixel.
    grain = Image.new('L', (alpha.width // 14, alpha.height // 14))
    grain.putdata([rng.randrange(100, 141) for _ in range(grain.width * grain.height)])
    grain = grain.resize(alpha.size, Image.Resampling.BICUBIC)
    area = ImageChops.subtract(alpha.filter(ImageFilter.GaussianBlur(1)), grain).point(lambda v: 255 if v else 0)
    area = area.resize(FRAME, Image.Resampling.BOX).point(lambda v: 255 if v >= 128 else 0)
    # A gap closed in by an arm is not drawn round again inside, and no lone pixel sticks out.
    ground = area.copy()
    ImageDraw.floodfill(ground, (0, 0), 128)
    area = ground.point(lambda v: 0 if v == 128 else 255)
    return ImageChops.darker(area, area.filter(CROSS).point(lambda v: 255 if v > 110 else 0))


def joined(line, area):
    """Where the line only touches corner to corner, chalk the corner inside the area: a firm stroke, not dots."""
    w, h = line.size
    drawn, inside = line.load(), area.load()
    corners = []
    for y in range(h - 1):
        for x in range(w - 1):
            for a, b, c, d in (((x, y), (x+1, y+1), (x+1, y), (x, y+1)), ((x+1, y), (x, y+1), (x, y), (x+1, y+1))):
                if drawn[a] and drawn[b] and not drawn[c] and not drawn[d]:
                    corners += [p for p in (c, d) if inside[p]][:1]
    for p in corners:
        drawn[p] = 255
    return line


def outline(path):
    """The outline sprite of one supersampled render, in the same frame and place as the figure in it."""
    with Image.open(path) as raw:
        if raw.mode != 'RGBA' or raw.size != tuple(3 * n for n in FRAME):
            raise ValueError(f'expected a supersampled RGBA sprite: {path}')
        alpha = raw.getchannel('A')
    rng = Random(f'chalk/{path.stem}')  # string seeds do not depend on the Python run
    area = silhouette(alpha, rng)
    # The area's pixels that touch the ground sideways or up and down: a line one pixel wide.
    line = ImageChops.subtract(area, area.filter(CROSS).point(lambda v: 255 if v == 255 else 0))
    line = joined(line, area)
    # A few pixels rubbed fainter, one at a time.
    pixels = bytes((WORN if rng.random() < .07 else CHALK) if p else 0 for p in line.tobytes())
    return crop(Image.frombytes('L', FRAME, pixels))
