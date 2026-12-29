# SPDX-License-Identifier: GPL-3.0-or-later
"""Small models of the City Plan and rooftop markers: gang badges, events, civic pictures and the overlay key.

Every model is drawn about its own centre, x to the right and y down, in printed pixels of the 20 pixel
marker. The framed pictures of the plan use the same models a little smaller or larger (PLAN). They follow
the subject, pose and colours of the original marker at the same number; the shapes are our own.
"""
from math import cos, pi, sin

from buildings import mapkit

# A badge field runs from the first colour at the lower left to the second, paler one at the upper right.
FIELDS = {'red': ('c40c16', 'f4604e'), 'green': ('0c9a24', 'c4ee3c'), 'blue': ('3f78bc', '96dcea'), 'gold': ('ec7006', 'fdc070')}
STEPS = 12


def between(first, last, f):
    return ''.join(f'{round(a + (b-a)*f):02x}' for a, b in zip(bytes.fromhex(first), bytes.fromhex(last)))


PAINTS = {
    **{f'{gang}{i}': between(*ends, i/(STEPS-1)) for gang, ends in FIELDS.items() for i in range(STEPS)},
    'black': '000000', 'ink': '060606 0d0b0c', 'white': 'ffffff', 'rim': 'ffffff', 'rim_warm': 'f0ecd6 e6e2c8 ffffff',
    # headquarters revolver
    'gun_line': '14100f', 'gun_steel': '8e97a3', 'gun_steel_lit': 'e3e9ee', 'gun_steel_low': '474e5a', 'gun_wood': '8f4f22', 'gun_wood_lit': 'c98242',
    # stars
    'star_rim': 'a39279 ab9a83', 'star_line': '55533f 5f5c45',
    'red_low': '9c1a16', 'red_mid': 'cb2015', 'red_hot': 'fb0a06', 'red_core': 'ff7a08',
    'green_low': '2c6a58', 'green_mid': '35927a', 'green_hot': '08d410', 'green_core': '62ff1a',
    'blue_low': '3f6c93', 'blue_mid': '6795cc', 'blue_hot': '7fbfe4', 'blue_core': '8ceef0',
    'dusk_low': '1f4a9a', 'dusk_mid': '5b86b8', 'dusk_hot': '6da2d8', 'dusk_core': '7fd6e8',
    'gold_low': 'b0540c', 'gold_mid': 'e8700e', 'gold_hot': 'ff8408', 'gold_core': 'ffa040',
    # civic pictures
    'stripe_red': 'dd2a4a d8445a cc2a3c e05a5c', 'stripe_pale': 'f0d8d0 eab2b8 dda79a f6eee4', 'canton': '0c0cb4 1414a4',
    'canton_star': '6c9ce0 5a8cd8', 'cross': 'fb0404',
    'brass': 'e0a850 eebc58 d49a48 f8d86c e8b068 c89048', 'brass_mid': 'b07c3a a06c30', 'brass_low': '8a5a24 7a5224 946830', 'brass_lit': 'fff0a0 ffdc6c fbe58c',
    'zinc': '6c6a60 5c5a50 7a776c', 'file': '4a4648 3d3a3c 55504e', 'file_lit': 'a8a89c 8c8a84', 'spanner': '6b9cd8 5f8ecc 7fc0e4', 'spanner_low': '2c4f74 3a5c80',
    'hat': 'a08048 b89458 8c6c38 c0a060', 'hat_lit': 'ecc698 f2d2a4 e8c890', 'hat_low': '4a3816 5a4420 3a2e14', 'shield': '8c8c90 7c7a82 9a98a0',
    'box': '3a3936 2e2f2c 45433d', 'box_lit': '6a685c 5a584e', 'flap': '66655c 57564e 74736a', 'post': '8a3a14 743012 9a4820', 'signal': 'f40808',
    'nemes': '1a22b0 2430a8 1418c0', 'nemes_pale': '8cb0dc b4c4e4 6c9cdc', 'face': 'a8783c b88a4a 98682c c8a050', 'face_lit': 'ecd05c e2be58',
    'face_low': '5c4420 4a3a1c 6a4c2a', 'bronze': '8a6a3c 9c7a48 b48a58', 'bronze_lit': 'ecc898 f6dcb0 e0b888', 'bronze_low': '4a3a1c 3a2e18',
    'enamel': 'd8dcdc c8ccd0 e8ecec d2c8d0', 'enamel_lit': 'ffffff f4f8f8', 'iron': '4c5052 5a5a62 424648 64686a 3a4a4c', 'iron_low': '1c2022 26282c',
    'pipe': '5c7c94 4c6a84', 'skin': 'e2bc90 d8a878 eccca4 c89c74', 'skin_lit': 'fff0d4 fbe6c4', 'skin_low': '6c5a44 8c7258',
    'cuff_navy': '0a0a48 10104c', 'cuff_green': '0c3c2c 14b414 123828', 'dossier': '77787c 6a6c78 84837e 5e6c7c', 'letters': '1c30a0 2c5cb4 2440a8',
    'dossier_low': '2c2624 201c1c', 'slate_board': '24262a 34363a 1a1c1e 4c4e54', 'chalk': '8a8c94 6c6e78', 'easel': '7a3e1c 6a3416 8c4c28',
    'bolt': 'ffff00', 'bolt_edge': 'c0fc10 a8d810',
    # events
    'cash': 'fd0202', 'verdigris': '2f4a2a 38542e 27401f 2c4c34', 'verdigris_lit': '4c6c40 587848',
    'flame0': 'fc0606', 'flame1': 'fc8c04', 'flame2': 'fcfc00',
    'bomb': '131214 1c1a1c 0c0c0e 20201f 1a1420', 'bomb_lit': '6a6868 545458', 'fuse_low': '3c3642 2c2830', 'fuse': 'd8dce0 f0f0f0 b0acb0 8c8494',
    'grave': 'e8e4c8 e2dec0 ece8d0 d6d2b2', 'grave_low': 'a09c84 8c8872 b0ab90', 'grave_cut': 'c4c0c0 a8a48c b6b4ae',
    'token': 'e6cc2c d8b818 f2de58', 'token_lit': 'fff060', 'token_low': '6a3c14 5c3410',
    'token_side': 'b89418', 'token_top': 'fce84c',
    'rock': '9c8c62 b09470 a89a72 c09a7c a6885c 8e8860 b8a27c', 'rock_line': 'eec09c f2c8a4', 'rock_low': '5c5026 4a4420 6c5c34', 'moss': '6c7440 8a7c48 54602c',
    # plan pictures without a marker of their own
    'wood': '7a2c12 6a2410 8c3614 5c1e0c 843a1a', 'wood_low': '2c1008 3a140a', 'wood_lit': 'a44c20 b05a28',
    'speaker': 'a8b0cc c4cce4 8c94b8 b8a8c0 9cb4d4', 'speaker_lit': 'e6eaf4 d8dcec',
    'sheet': 'e4ecec d8e0e2 f0f4f4 d0d6da', 'sheet_lit': 'ffffff', 'sheet_low': '9a9ca4 a8acb0 8c98a0 b4aeb8', 'print': '7c848c 949aa0',
    'anchor': '4c6464 5c7878 3c5456 6c8480', 'anchor_low': '141c1e 0c1214',
    'cover0': '3a1a0c 46240f', 'cover1': '1a1410 241c14', 'cover2': 'd07850 e08a60 bc6440', 'cover3': '6c4624 7c5430', 'leaves': 'f0ecd0 e4dcb8', 'leaves_low': 'b8b098 a49c84',
    'quilt': '45475c 505468 3a4650 5c5a70 34404a', 'quilt_low': '14161c 1c1e28', 'pillow': 'c8d4d4 b4c4c4 dce4e0 a0b4b4', 'headboard': '10104c 0c0c40',
    'curl': 'f8f41c d8cc10 b8a010 fcf850', 'curl_low': '7c7010 948410', 'cheek': 'a09aa0 8c868c b0a8ac', 'cheek_lit': 'd0ccd0 c0bcc0', 'cheek_low': '4a424c 5c5058',
    'mouth': 'a01c1c b42424',
}
GLOSS = {'steel': (.7, .5), 'steel_lit': (.7, .3), 'brass': (.5, .3), 'token': (.6, .3), 'bomb': (.35, 0), 'enamel': (.6, 0), 'spanner': (.5, .2)}
# Printed flat, as an enamelled sign.
GLOW = {'rim', 'white', 'cross', 'signal', 'bolt', 'bolt_edge', 'cash', 'token_low', 'flame0', 'flame1', 'flame2', 'canton', 'canton_star', 'black'} \
    | {f'{c}{i}' for c in FIELDS for i in range(STEPS)}


def paints():
    made = {}
    for name, colours in PAINTS.items():
        gloss, metal = GLOSS.get(name, (0, 0))
        if name in GLOW:
            made[name] = mapkit.paint(name, colours, glow=1.0)
            # Its own light only, so that the sun does not wash the colour out.
            made[name].node_tree.nodes['Principled BSDF'].inputs['Base Color'].default_value = (0, 0, 0, 1)
            for link in list(made[name].node_tree.links):
                if link.to_socket.name == 'Base Color':
                    made[name].node_tree.links.remove(link)
        else:
            made[name] = mapkit.paint(name, colours, gloss, metal)
    return made


def dome(m, ink, outline, height, z=0.0, centre=None, steps=6):
    """A cushion over any outline round its centre."""
    n = len(outline)
    cx, cy = centre or (sum(x for x, _ in outline)/n, sum(y for _, y in outline)/n)
    rows = []
    for j in range(steps+1):
        f = 1 - j/steps
        rows.append([(cx + (x-cx)*f, cy + (y-cy)*f, z + height*(1-f*f)**.5) for x, y in outline])
    m.grid(ink, rows, closed=True)


def arc(x, y, rx, ry, a, b, n=12):
    return [(x + rx*cos(a + (b-a)*i/n), y + ry*sin(a + (b-a)*i/n)) for i in range(n+1)]


def spans(points, y):
    """Where the scan line at `y` crosses an outline."""
    cuts = []
    for (a, b), (c, d) in zip(points, points[1:] + points[:1]):
        if (b <= y) != (d <= y):
            cuts.append(a + (y-b)*(c-a)/(d-b))
    cuts.sort()
    return zip(cuts[::2], cuts[1::2])


def strata(m, points, choose, z=0.0, h=1.0):
    """Fill an outline cell by cell; `choose(x, y)` names the paint."""
    for y in range(-16, 17):
        for a, b in spans(points, y+.5):
            for x in range(-16, 17):
                if a <= x+.5 < b:
                    m.box(choose(x, y), x, y, x+1, y+1, z, h)


# ---------------------------------------------------------------- the gangs

def badge_disc(m, colour):
    """An enamelled field that pales towards the upper right, in a white rim."""
    m.disc('rim', 0, 0, 9.8, 0, .5)
    r = 8.5
    for i in range(STEPS):
        lo, hi = -r + 2*r*i/STEPS, -r + 2*r*(i+1)/STEPS
        a, b = -pi/4, pi/4     # along the diagonal, and across it
        half = [(d, (max(0, r*r - d*d))**.5) for d in (lo + (hi-lo)*k/6 for k in range(7))]
        outline = half + [(d, -h) for d, h in reversed(half)]
        m.poly(f'{colour}{i}', [(d*cos(a) + h*cos(b), d*sin(a) + h*sin(b)) for d, h in outline], .5, .3)


def gun(m):
    """The revolver of the City Plan key that finds this badge (ui_art/scenes_city.py `spot`), muzzle at the left.

    The same outlines at the size of the badge. The barrel keeps to whole printed pixels.
    """
    def part(ink, points, z, h=.3):
        m.poly(ink, [(1.12*x-.8, -1.12*y-1.2) for x, y in points], z, h)
    barrel, frame = [(-7.4, -.1), (-7.4, 2.6), (.3, 2.6), (.3, -.1)], [(0, 2.9), (4.6, 2.9), (6.6, 3.9), (7.2, 2.9), (5.7, 1), (5.6, -1.2), (0, -2)]
    grip = [(3.0, -.4), (5.6, .8), (8.6, -5.4), (7.9, -7.1), (4.2, -6.9)]
    guard = [(1.0, -1), (1.3, -3.6), (3.6, -3.9), (5.0, -1.8), (4.4, -1)]
    for shape_ in (barrel, frame, grip, guard):
        part('gun_line', shape_, 1)
    part('gun_wood', [(3.9, -1), (5.4, -.1), (7.7, -5.4), (7.2, -6.2), (5.0, -6.1)], 1.5)
    part('gun_wood_lit', [(5.0, -.4), (5.4, -.1), (7.7, -5.4), (7.2, -6.0)], 1.8, .2)
    part('gun_steel_low', [(1.9, -1.4), (2.1, -2.9), (3.4, -3.1), (4.1, -1.8), (3.6, -1.4), (3.2, -2.2), (2.6, -2.1), (2.5, -1.4)], 1.5)
    part('gun_steel', [(-6.6, .8), (-6.6, 1.9), (.4, 1.9), (.4, .8)], 1.6)
    part('gun_steel_lit', [(-6.6, 1.35), (-6.6, 1.9), (.4, 1.9), (.4, 1.35)], 1.7)
    part('gun_steel', [(.8, 2.1), (4.4, 2.1), (6.4, 3.0), (5.0, .8), (4.8, -.9), (.8, -1.2)], 1.6)
    part('gun_steel_lit', [(1.0, 1.0), (1.0, 2.1), (3.8, 2.1), (3.8, 1.0)], 1.8)
    part('gun_steel_low', [(1.0, -1.1), (1.0, -.4), (3.8, -.4), (3.8, -1.1)], 1.8)


def star_points(r, inner=.40):
    return [(r*(1 if k % 2 == 0 else inner)*cos(k*pi/5 - pi/2), .4 + r*(1 if k % 2 == 0 else inner)*sin(k*pi/5 - pi/2)) for k in range(10)]


def star(m, colour):
    """A cut star in a tan mount, brightest at the heart."""
    m.poly('star_rim', star_points(12.6, .46), 0, .1)
    m.poly('star_line', star_points(10.8, .41), .1, .1)
    m.poly(f'{colour}_low', star_points(8.5, .36), .2, .1)
    m.poly(f'{colour}_mid', star_points(6.8, .40), .3, .1)
    m.poly(f'{colour}_hot', star_points(4.4, .58), .4, .1)
    m.box(f'{colour}_core', -1, -1, 1, 2, .5, .1)
    m.box(f'{colour}_core', -2, 0, 2, 1, .5, .11)


# ---------------------------------------------------------------- events

def dollar(m, main, lit=None, stroke=1.75, stem=.75, bars=1.7):
    path = [(5.6, -5.2), (5.2, -7.2), (2, -8), (-2, -8), (-5.8, -6.8), (-7, -4.4), (-5.6, -2), (-2, -.6),
            (2.2, .6), (6, 2.2), (7, 4.8), (5.6, 7), (2, 8), (-2, 8), (-5.6, 7.2), (-6.4, 5.2)]
    m.tube(main, [(x, y, 1) for x, y in path], stroke, 8)
    for x, y in (path[0], path[-1]):
        m.ball(main, x, y, 1, stroke + .35)
    for x in (-bars, bars):
        m.box(main, x-stem, -10, x+stem, 10, .2, 1.2)
    if lit:
        m.tube(lit, [(x-.5, y-.6, 2.4) for x, y in path[2:-3]], .6, 6)


def flames(m):
    points = [(-8, 5), (-9, 0), (-8, -4), (-6, -7), (-5, -4), (-4, -5), (-3, -9), (-1, -10), (1, -6), (3, -4),
              (5, -7), (7, -4), (8, 0), (8, 4), (6, 8), (3, 9.6), (5, 5), (3, 2), (1, 4), (-1, 3), (-3, 2), (-5, 4), (-3, 8), (-4, 9.6), (-7, 8)]

    def choose(x, y):
        level = y + (1.6 if x % 3 == 0 else -.8 if x % 3 == 1 else 0) + abs(x)*.12
        return 'flame2' if level < -1.6 else 'flame1' if level < 1.8 else 'flame0'
    strata(m, points, choose)


def bomb(m):
    m.ball('bomb', -1.5, 1.2, 0, 8.4)
    m.ball('bomb_lit', -4.6, -3.2, 7.2, 1.1, 1.3, .4)
    m.ball('fuse_low', 3, 5.6, 6.2, 2, 1.2, .4, turn=-.6)
    m.tube('iron', [(4, -5, 5), (6, -7, 5)], 1.6, 8)
    m.tube('fuse', [(5.4, -6.6, 6), (6, -8.6, 6), (8, -8.8, 6), (9, -7, 6), (8.4, -4.4, 6), (9, -2, 6)], .95, 8)


def grave(m):
    points = [(-6, 10), (-6, -5), *arc(0, -5, 6, 4.6, pi, 2*pi, 12)[1:], (6, 10)]
    m.poly('grave', points, 0, 2, 'grave_low')
    m.box('grave_low', 5, -4, 6, 10, 2, .1)
    m.box('grave_low', -6, -3, -5, 10, 1.95, .1)
    for k, y in enumerate((-4, -1, 1, 3, 5, 7)):
        m.box('grave_cut' if k % 2 == 0 else 'grave_low', -3, y, 3 - (k == 1), y+1, 2, .1)


# ---------------------------------------------------------------- civic pictures

def flag(m):
    """Stars and stripes in a light breeze, one printed row to a stripe."""
    for x in range(-10, 10):
        lift = -1 if x > 5 else 0 if x > -4 else 1 if x < -9 else 0
        dip = 1 if -1 < x < 4 else 0
        for y in range(-7, 8 - (x > 7)):
            if x < -2 and y < 1:
                ink = 'canton_star' if (x + 2*y) % 4 == 0 else 'canton'
            else:
                ink = 'stripe_red' if (y + 7) % 2 == 0 else 'stripe_pale'
            m.box(ink, x, y+lift+dip, x+1, y+lift+dip+1, 0, 1)


def cross(m):
    m.disc('white', 0, 0, 9.4, 0, 1)
    m.box('cross', -3, -9, 3, 9, 1, .2)
    m.box('cross', -9, -3, 9, 3, 1, .2)


def badge(m):
    left = [(0, 9.6), (-3.4, 8.4), (-7, 5.6), (-7.8, 1.6), (-7, -3), (-7.8, -6), (-6.4, -8.2), (-3, -7.6), (0, -9.4)]
    outline = left + [(-x, y) for x, y in left[-2:0:-1]]
    m.poly('brass_low', outline, 0, 1)
    dome(m, 'brass', [(x*.93, y*.93) for x, y in outline], 3, 1, (0, 0))
    m.ring('brass_mid', .6, .6, 4.7, 3.9, 3.4, .5)
    m.disc('brass', .6, .6, 3.4, 3.3, .6)
    m.box('brass_low', -1, -1, 2, 0, 3.9, .1)
    m.box('brass_low', -1, 1, 2, 2, 3.9, .1)
    for x, y in ((-5, -5), (-5, -3), (-6, 0), (-5, 2), (-4, 4), (-3, -6)):
        m.box('brass_lit', x, y, x+1, y+2, 3.2, .4)


def tools(m, metal='file'):
    """A spanner behind a heavy file."""
    m.tube('spanner', [(-5, 6, 1), (6, -5, 1)], 1.5, 8)
    for s in (-1, 1):
        x, y = 7*s, -6.8*s
        ring = arc(x, y, 2.5, 2.5, -pi/4 + (.5 if s > 0 else pi+.5), -pi/4 + (2*pi-.5 if s > 0 else 3*pi-.5), 16)
        m.tube('spanner', [(a, b, 1.2) for a, b in ring], 1.5, 8)
    path = [(-9.4, -9.6), (-7, -7.6), (-3, -4), (1, 0), (5, 4.4), (8, 7.8), (9.8, 9.8)]
    m.tube(metal, [(x, y, 3) for x, y in path], [.6, 2.1, 3, 3.3, 3, 1.9, .5], 10)
    m.tube('file_lit', [(x+.4, y-.5, 5.4) for x, y in path[1:-1]], .5, 6)


def helmet(m):
    """A brass fire helmet from its left, brim down at the back."""
    m.ball('hat_low', .4, .8, 0, 10.6, 7.4, 2, turn=-.55)
    m.ball('hat', 1, 0, 1, 9.6, 6.2, 2.2, turn=-.55)
    m.ball('hat_low', -.6, 1.6, 2, 6.6, 4.4, 2.6, turn=-.5)
    m.ball('hat', 0, -2, 1, 6, 5.2, 7, turn=-.6)
    m.ball('hat_lit', 1.4, -3, 5, 3.1, 3.3, 3.8, turn=-.3)
    m.tube('hat', [(-6, 0, 4), (-3, -5, 7), (1, -7, 7), (4, -6.6, 5)], .9, 8)
    m.tube('hat_lit', [(2, 7.4, 3), (5, 4, 3.4), (7.4, 0, 3.4), (8.6, -3.6, 3)], .85, 8)
    m.poly('shield', [(-10, 1.4), (-7.4, 0), (-4.6, 2), (-4, 5.6), (-6, 6.8), (-8.8, 5)], 5, .8)


def mailbox(m):
    m.tube('post', [(2, 2, 0), (2, 10, 0)], 1.05, 8)
    m.box('signal', -4, -10, -2, -8, 1, 1)
    m.box('signal', -4, -10, -3, -4, 1, 1)
    # The barrel of the box runs up to the right, its door hangs open at the near end.
    m.tube('box', [(-5, .2, 2), (-3.4, 0, 2), (0, -.7, 2), (4, -1.5, 2), (8.6, -2.3, 2)], [3.4, 3.8, 3.9, 3.8, 3.6], 14)
    m.ball('box', -4.4, .2, 2, 1.4, 3.7, 3.6)
    for x in range(-2, 8, 2):
        m.tube('box_lit', [(x, -3.6 - .2*x, 5), (x, 1.6 - .2*x, 5)], .3, 5)
    m.poly('flap', [(-4.6, 3), (-2.6, 5), (-6.6, 9.8), (-9, 9), (-9, 6.6)], 2, .9)


def mask(m):
    """A gilded king in his striped headcloth."""
    outline = [(-6.8, 7), (-7.4, 1), (-6.6, -5), (-4, -8.8), (0, -10), (4, -8.8), (6.6, -5), (7.4, 1), (6.8, 7)]
    m.ball('face_low', 0, 8, -1, 7.4, 3.4, 1.4)

    def stripe(x, y):
        return 'nemes' if (x if x >= 0 else -x-1) % 2 else 'nemes_pale'
    strata(m, outline, stripe, 0, 1)
    m.poly('face_low', [(-5, 5), (5, 5), (9, 9.6), (-9, 9.6)], 1, .4)
    # A long narrow face: brow, eyes, nose, mouth and the braided beard, each a printed row or two.
    m.poly('face_low', [(-4, -4), (4, -4), (4, 2), (2, 6), (-2, 6), (-4, 2)], 1.4, .3)
    m.poly('face', [(-3, -4), (3, -4), (3, 2), (2, 5), (-2, 5), (-3, 2)], 1.7, .3)
    m.box('face_lit', -3, -5, 3, -4, 1.7, .4)
    m.box('face_low', -3, -2, 3, -1, 2, .1)
    for x in (-3, 1):
        m.box('face_lit', x, -1, x+2, 0, 2, .2)
    m.box('ink', -2, -1, -1, 0, 2.2, .1)
    m.box('ink', 1, -1, 2, 0, 2.2, .1)
    m.box('face_lit', -1, 0, 1, 2, 2, .2)
    m.box('mouth', -1, 3, 1, 4, 2, .2)
    m.box('bronze_lit', -1, 5, 1, 9, 2, .3)
    m.box('face_low', -1, 6, 1, 7, 2, .4)
    m.box('face_low', -1, 8, 1, 9, 2, .4)
    m.box('face_lit', 6, 6, 7, 9, 1.4, .2)


def scales(m):
    m.tube('bronze', [(0, -7.6, 1), (0, 7, 1)], [.7, .9], 8)
    m.ball('bronze_low', 0, -7.4, 1, 1.2)
    m.tube('bronze_lit', [(-8, -4.4, 2), (-4, -4.8, 2), (0, -4.4, 2), (4, -4.8, 2), (8, -4.4, 2)], .75, 8)
    m.ball('bronze_lit', 0, -3.2, 2, 1.1)
    for s in (-1, 1):
        for d in (-1.6, 1.6):
            m.tube('bronze_low', [(7*s, -4, 1), (7*s+d, 0, 1)], .32, 5)
        m.ball('bronze_low', 7*s, .8, 1, 2.9, 1.2, 1)
        m.ball('bronze_lit', 7*s, .3, 1.6, 2.8, .75, .8)
    m.ball('bronze', 0, 7, 0, 3.9, 2.3, 1.6)
    m.ball('bronze_lit', -.4, 6.4, .8, 2.6, 1.2, 1.2)


def bath(m):
    """An enamelled tub on claw feet, taps at the left."""
    for x in (-3.4, 4.6):
        m.tube('fuse', [(x, 4, 0), (x+.4, 7, 0), (x, 9.4, 0)], .75, 7)
    m.poly('iron', [(-8.4, -2), (8.6, -1.4), (7.4, 3.4), (4.4, 6.2), (-2.6, 6.2), (-6.4, 3.4)], 0, 3)
    m.poly('iron_low', [(-6, 3.6), (7, 3.6), (4.4, 6.4), (-2.6, 6.4)], 0, 3.2)
    m.ball('enamel', 0, -2.4, 2, 9.8, 4.2, 2.6, turn=.14)
    m.ball('enamel_lit', .8, -2.8, 4, 6.4, 2.3, 1.2, turn=.14)
    m.box('iron_low', -8, 0, 8, 1.4, 4.4, .4)
    m.tube('pipe', [(-6, -5, 4), (-5.6, -8, 4), (-4.6, -9.6, 4)], .9, 7)
    m.box('pipe', -7, -7.6, -3.6, -6.6, 5, .5)


def handshake(m):
    m.poly('cuff_navy', [(-10, -7), (-8.4, -5), (-7.6, .6), (-10, 2)], 0, 3)
    m.poly('cuff_green', [(10, -6.4), (7, -3.4), (6.6, 1.4), (10, 1.2)], 0, 3)
    m.tube('skin', [(-9, -1.4, 1), (-6, -1.4, 1.6), (-2, 0, 2), (1, 2, 2)], [2.4, 3.2, 3.6, 3], 12)
    m.tube('skin_lit', [(8.4, -1.4, 1.4), (5, -.6, 2), (1, 1, 2.4)], [2.5, 3.3, 2.8], 12)
    for k in range(4):   # fingers wrapped round the near hand
        x, y = 3.6 - 1.8*k, 2.2 + 1.15*k - .55*(k == 3)*k
        m.tube('skin_low', [(x+.7, y-.9, 4.2), (x-1.5, y+1.8, 3.2)], .9, 7)
        m.tube('skin' if k % 2 else 'skin_lit', [(x+.2, y-1.2, 4.7), (x-1.9, y+1.5, 3.8)], .85, 7)
    m.tube('skin_lit', [(3.4, -3.6, 4), (.2, -3, 5), (-2.4, -1.4, 5)], [1.3, 1.25, .95], 8)
    m.box('skin_low', -5, -1.4, -3, -.6, 5, .3)


def dossier(m):
    """A bureau case file, seen from below, with its three letters."""
    m.poly('dossier_low', [(-7.4, -9.2), (6.4, -5.6), (5.4, 9), (-3.4, 7.4)], 0, 1.4)
    m.poly('dossier', [(-6.6, -8), (4.6, -5), (3.6, 7.8), (-4.6, 5.8)], 1.4, .5)
    m.poly('letters', [(-6.4, -7.8), (-4.8, -7.4), (-4.6, -1.6), (-5.8, -2)], 1.95, .1)
    for x, rows in ((-4, '111 100 110 100 100'), (-.6, '110 101 110 101 110'), (3, '1 1 1 1 1')):
        for j, row in enumerate(rows.split()):
            for i, bit in enumerate(row):
                if bit == '1':
                    m.box('letters', x+i, -5.8+j+.24*(x+i), x+i+1, -4.8+j+.24*(x+i), 1.95, .2)


def easel(m):
    m.tube('easel', [(0, -9.6, 0), (0, -5, 0)], .8, 6)
    for x0, x1 in ((-2, -3), (2, 3.2)):
        m.tube('easel', [(x0, 2, 0), (x1, 9.8, 0)], .95, 7)
    m.box('slate_board', -5.4, -7, 5.4, 3.4, 1, 1.2, 'ink')
    for x, y, n in ((-4, -5, 2), (0, -5, 3), (-3, -3, 5), (-4, -1, 3), (1, -1, 2), (-2, 1, 4)):
        for i in range(n):
            if (i + x + y) % 3:
                m.box('chalk', x+i, y, x+i+1, y+1, 2.2, .1)


BOLT = [(-4.4, -9.4), (-3.2, -9.4), (1.6, -2), (1.4, 0), (4.6, 1), (3.4, 2.6), (4.4, 9.4), (3.4, 9.4),
        (-1.2, 2.4), (-4.4, -.8), (-1.8, -1.2), (-3, -4.6)]


def bolt(m):
    m.poly('bolt_edge', BOLT, 0, 1)
    m.poly('bolt', [(-4, -9), (1, -1.8), (.8, .8), (3, 1.6), (3.8, 8.8), (-.4, 2), (-2.4, -.4), (-.6, -.8)], 1, .3)


def question(m):
    """A gilt question mark. Its thin square frame is one pixel, lit from above."""
    for ink, box in (('token_top', (-10, -10, 10, -9)), ('token_side', (-10, -10, -9, 10)),
                     ('token_top', (9, -9, 10, 10)), ('token_side', (-10, 9, 9, 10))):
        m.box(ink, *box, 0, .5 + .1*(ink == 'token_top') + .01*(box[1] > 0))
    path = [(-4.6, -5.4), (-3.4, -7.2), (-.6, -8), (2.6, -7.4), (4.2, -5.4), (3.6, -2.8), (1.4, -.8), (0, .8), (-.4, 3)]
    m.tube('token_low', [(x+.2, y+.3, 0) for x, y in path], 2.05, 8)
    m.tube('token', [(x, y, 1.6) for x, y in path], 1.25, 8)
    m.tube('token_lit', [(x-.4, y-.4, 2.8) for x, y in path], .45, 6)
    m.ball('token_low', -.4, 6.9, 0, 2.1)
    m.ball('token', -.5, 6.7, 1.2, 1.4)
    m.box('token_lit', -1.2, 5.8, -.2, 6.8, 2.6, .2)


# ---------------------------------------------------------------- plan pictures only

def radio(m):
    """A round-topped wooden wireless with a cloth speaker."""
    def body(s, dx=0):
        return [(-7.4*s+dx, 11), (-8.2*s+dx, -4), *[(x*s+dx, y) for x, y in arc(0, -4, 8.2, 8, pi, 2*pi, 14)[1:]], (7.6*s+dx, 11)]
    m.poly('wood_low', body(1.05, .5), -1, 1)
    m.poly('wood', body(1), 0, 2)
    m.tube('wood_lit', [(x*.9, y, 2) for x, y in arc(0, -4, 8.2, 7.6, pi, 1.8*pi, 14)], .5, 6)
    m.ring('wood_low', 0, -.8, 6.2, 5.1, 2, .6)
    m.disc('speaker', 0, -.8, 5.2, 2, .4)
    m.ball('speaker_lit', -2, -2.6, 2.2, 1.6, 1.3, .5)
    m.box('wood_lit', -4, 6, 5, 8, 2, .4)


def papers(m):
    """Two folded broadsheets standing against each other."""
    m.poly('sheet_low', [(2, -6), (10, -5.4), (9, 9.4), (3.6, 9.8)], 0, 1)
    for y in range(-3, 8, 2):
        m.box('print', 4, y, 8.6, y+.8, 1, .1)
    m.poly('sheet', [(-6.6, -9.4), (3.6, -8), (1.6, 10), (-9.8, 7.6)], 1, 1)
    m.poly('sheet_lit', [(-.4, -8.6), (3.6, -8), (1.6, 10), (-2.6, 9)], 2, .2)
    m.poly('sheet_low', [(-6.6, -9.4), (-4.6, -9.2), (-7.4, 7.8), (-9.8, 7.6)], 2, .1)
    m.poly('print', [(-4.2, -5), (-1.8, -4.6), (-2.2, -2), (-4.6, -2.4)], 2, .2)


def anchor(m):
    m.ring('anchor', 0, -9, 2.6, 1.1, 1, .9)
    m.tube('anchor', [(0, -7, 1), (0, 11, 1)], 1.05, 8)
    m.tube('anchor', [(-9.6, -5, 1.4), (9.8, -5, 1.4)], .85, 8)
    arms = [(-9.4, 4), (-7.6, 7.4), (-4, 10.4), (0, 11.2), (4, 10.4), (7.6, 7.4), (9.4, 4)]
    m.tube('anchor', [(x, y, 1) for x, y in arms], [.6, 1, 1.15, 1.2, 1.15, 1, .6], 8)
    for s in (-1, 1):
        m.poly('anchor', [(9.6*s, 2.4), (10.6*s, 6.4), (6*s, 6.6)][::s], 1.4, .8)


def books(m):
    """Five bound volumes in a leaning pile, tails and fore-edges by turns."""
    pile = [('cover0', 'leaves_low', -7.4, 5.4), ('cover3', 'cover3', -6.8, 5.8), ('cover1', 'leaves_low', -7.6, 6.2),
            ('cover2', 'cover2', -7, 7.6), ('cover1', 'leaves', -6.4, 6.8), ('cover0', 'leaves', -6.6, 7.4)]
    y = -10
    for cover, page, a, b in pile:
        h = 3.3
        m.box(cover, a, y, b, y+h+.4, 0, 1.4)
        m.box(page, a+1, y+1, b-.6, y+2.4, 1.4, .3)
        y += h


def bed(m):
    """A made bed across the frame: pillow at the upper left, a dark quilt."""
    m.poly('headboard', [(-11, -3.4), (-6.6, -9), (-5.4, -8), (-9.8, -1.6)], 0, 1.4)
    m.poly('pillow', [(-9.8, -4), (-5, -9), (.6, -7.4), (-5, -1.4)], .5, 2)
    m.poly('quilt_low', [(-8.4, -.6), (-1.4, -7), (11, 1), (1.4, 10.8)], 0, 1)
    m.poly('quilt', [(-7.6, -.8), (-1.2, -6.4), (10, .8), (1.6, 9)], 1, 1.4)
    for k in (-3, 1, 5):
        m.tube('quilt_low', [(k-3.6, k*.8+1.6, 2.4), (k+3.6, k*.8-4.6, 2.4)], .3, 5)


def doll(m):
    """A rag doll's head: yellow curls, a painted smile."""
    for k in range(15):
        a = pi*1.02 + (pi*1.06)*k/14
        m.ball('curl_low' if k % 4 == 3 else 'curl', 8*cos(a)+.2, 6.6*sin(a)-.2, 0, 2.4, 2.6, 2)
    for k in range(9):
        a = pi*1.12 + (pi*.8)*k/8
        m.ball('curl', 5.4*cos(a)+.2, 5.2*sin(a)-1, 2, 2.1, 2.4, 2)
    m.ball('cheek', .4, 2.8, 1.6, 6, 6, 4)
    m.ball('cheek_lit', -.4, 1.2, 4.6, 3, 2.4, 1.2)
    m.ball('cheek_low', .8, 7, 3, 4.4, 2, 1.8)
    m.ball('ink', -2, 1, 5.6, .8, 1, .4)
    m.ball('ink', 3, .8, 5.6, .8, 1, .4)
    m.tube('mouth', [(-3, 4, 6), (-1, 5.4, 6), (2, 5.2, 6), (4.6, 3.2, 6), (5, 2, 5)], .65, 6)


# ---------------------------------------------------------------- the overlay key

LEGEND = (28, 106)


def legend(m):
    """The stone surround of the overlay key; the packer lays in the six live inks."""
    w, h = LEGEND
    x0, y0 = -w/2, -h/2
    m.box('rock', x0, y0, x0+w, y0+h, 0, 1)
    for ink, a, up in (('moss', 0, 1.6), ('rock_line', 2, 1.8), ('rock_low', 3, 1.4)):
        m.box(ink, x0+a, y0+a, x0+w-a, y0+a+1, 0, up)
        m.box(ink, x0+a, y0+h-a-1, x0+w-a, y0+h-a, 0, up)
        m.box(ink, x0+a, y0+a, x0+a+1, y0+h-a, 0, up+.01)
        m.box(ink, x0+w-a-1, y0+a, x0+w-a, y0+h-a, 0, up+.01)


def grown(m, draw, scale):
    start = len(m.vertices)
    draw(m)
    m.move(start, lambda x, y, z: (x*scale, y*scale, z))


GANGS = ('red', 'green', 'blue', 'gold')
MARKS = {
    **{f'hq-{c}': (lambda m, c=c: (badge_disc(m, c), gun(m))) for c in GANGS},
    **{f'star-{c}': (lambda m, c=c: star(m, c)) for c in (*GANGS, 'dusk')},
    'cash': lambda m: dollar(m, 'cash', stroke=1.15, stem=.5, bars=1.5), 'flames': flames, 'bomb': bomb, 'grave': grave,
    'flag': flag, 'cross': cross, 'badge': badge, 'tools': tools, 'helmet': helmet, 'mailbox': mailbox, 'mask': mask,
    'scales': scales, 'bath': bath, 'handshake': handshake, 'dossier': lambda m: grown(m, dossier, 1.1), 'easel': easel, 'bolt': bolt,
    'question': question,
}
# The framed pictures: model, scale and centre on the 32 pixel block.
PLAN = {
    'radio': (radio, 1, 15.5, 16), 'bolt': (bolt, 1.1, 16, 16), 'papers': (papers, 1, 15.5, 16), 'anchor': (anchor, .98, 16, 15.4),
    'flag': (flag, 1, 16, 15), 'cross': (cross, .87, 16, 16), 'badge': (badge, .87, 16, 16), 'tools': (lambda m: tools(m, 'zinc'), 1, 16, 15),
    'helmet': (helmet, 1, 15.6, 16), 'mailbox': (mailbox, 1.1, 15.6, 15), 'mask': (mask, 1, 16, 16), 'books': (books, .96, 16, 16),
    'dollar': (lambda m: dollar(m, 'verdigris', 'verdigris_lit', 1.4), 1.05, 16, 16), 'scales': (scales, 1.12, 16, 15.6),
    'bath': (bath, 1.05, 15.8, 16), 'handshake': (handshake, 1.15, 16, 15.6), 'dossier': (dossier, 1.24, 15.8, 16),
    'bed': (bed, 1.06, 15.8, 15.8), 'doll': (doll, 1, 15.6, 16), 'easel': (easel, 1, 16, 16),
}


def fitted(draw, scale, x, y):
    m = mapkit.Sheet()
    draw(m)
    m.move(0, lambda u, v, z: (x + u*scale, y + v*scale, z*scale))
    return m


def jobs():
    for name, draw in MARKS.items():
        yield f'mark-{name}', draw, 1, 10, 10, 20
    for name, (draw, scale, x, y) in PLAN.items():
        yield f'mark-plan-{name}', draw, scale, x, y, 32
    yield 'mark-key', legend, 1, LEGEND[1]/2, LEGEND[1]/2, LEGEND[1]


def render(output, selected):
    todo = [job for job in jobs() if not selected or any(job[0].startswith(s) for s in selected)]
    if not todo:
        return
    scene = mapkit.studio(ambient=.34, key=.74, samples=16, shadows=False)     # they would only blot 20 pixels
    made = paints()
    for i, (name, draw, scale, x, y, size) in enumerate(todo):
        mapkit.photograph(scene, fitted(draw, scale, x, y), name, made, size, output / f'{name}.png', 8,
                          offset=(0, 200))
