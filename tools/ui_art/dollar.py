# SPDX-License-Identifier: GPL-3.0-or-later
"""The pack's one dollar sign: an S with a single bar through both bowls, standing clear of it at each end.

Shared by the Blender scenes and the flat drawings, so no imports from either. The S is a
centre line within a unit box: x and y from -1 to 1, y up. `REACH` is how far the bar's ends go in
the same units. Always draw the bar last: behind the S it only shows as two stubs, and the sign reads as a letter.
"""

BOWLS = ((.98, .51), (.80, .81), (.38, .97), (-.02, 1), (-.62, .88), (-.99, .56), (-.80, .225), (-.30, .065),
         (.30, -.065), (.80, -.225), (.99, -.56), (.62, -.88), (.02, -1), (-.38, -.97), (-.80, -.81), (-.98, -.51))
REACH = 1.42


def bowls(x=0., y=0., rx=1., ry=1., steps=6):
    """The S as a polyline round (x, y). A negative `ry` is for canvases whose y runs down."""
    keys = [BOWLS[0], *BOWLS, BOWLS[-1]]
    points = []
    for a, b, c, d in zip(keys, keys[1:], keys[2:], keys[3:]):
        for i in range(steps):
            t = i/steps
            points.append(tuple(.5*(2*q+(r-p)*t+(2*p-5*q+4*r-s)*t*t+(3*q-p-3*r+s)*t**3) for p, q, r, s in zip(a, b, c, d)))
    points.append(BOWLS[-1])
    return [(x+u*rx, y+v*ry) for u, v in points]


def bar(x=0., y=0., ry=1., reach=REACH):
    return [(x, y-ry*reach), (x, y+ry*reach)]
