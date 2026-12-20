# SPDX-License-Identifier: GPL-3.0-or-later
"""Three lookouts. Original cut-colour illustration for the first book tab.

Draw on a 780 by 420 grid: ten units are about one pixel in the large book.
Keep the stroke weight up, particularly the eyes and the lines of the hats.
"""
from PIL import Image, ImageDraw

INK = '#392219'
PAPER = '#ffe4ad'
LINEN = '#edd096'


class Plate:
    def __init__(self):
        self.image = Image.new('RGB', (1560, 840), '#4e502d')
        self.draw = ImageDraw.Draw(self.image)

    def line(self, *points, width=10, ink=INK):
        path = [(2*x, 2*y) for x, y in points]
        self.draw.line(path, ink, 2*width, joint='curve')
        for x, y in (path[0], path[-1]):
            self.draw.ellipse((x-width, y-width, x+width, y+width), ink)

    def cut(self, fill, *points, width=11):
        self.draw.polygon([(2*x, 2*y) for x, y in points], fill)
        if width:
            self.line(*points, points[0], width=width)


def three_piece(p):
    """High chin, a three-piece suit and a cigar turned up in his fist."""
    wool, vest, skin = '#787e63', '#60634d', '#e4a574'
    p.cut(wool, (-20, 450), (-5, 308), (12, 278), (85, 241), (162, 213),
          (258, 237), (314, 301), (305, 450))
    p.cut(vest, (64, 450), (91, 246), (207, 215), (214, 450))
    p.cut(LINEN, (92, 231), (173, 213), (194, 224), (151, 333), width=8)
    p.cut(INK, (121, 264), (145, 249), (163, 266), (152, 282), (162, 306),
          (151, 330), (136, 303), (138, 282), width=4)
    p.line((117, 276), (143, 251), (170, 276), width=7)
    p.cut(wool, (97, 228), (53, 271), (74, 284), (49, 308), (111, 436), width=9)
    p.cut(wool, (198, 209), (222, 256), (197, 268), (217, 283), (146, 413), width=9)
    p.cut(PAPER, (201, 331), (221, 302), (230, 310), (242, 298), (249, 327), width=6)
    p.line((191, 334), (249, 329), width=8)
    p.line((133, 365), (133, 367), width=12)
    p.line((133, 405), (133, 407), width=12)
    p.line((14, 314), (25, 369), width=7)

    # Lift the brim at the front. Leave a wedge of dark hair above the ear.
    p.cut(INK, (20, 133), (222, 69), (259, 66), (244, 86), (157, 139), (42, 152))
    p.cut(skin, (64, 113), (196, 72), (213, 138), (225, 195), (223, 204),
          (178, 217), (176, 233), (144, 255), (94, 235), (88, 195),
          (71, 196), (60, 187), (54, 163), (56, 149), (67, 146))
    p.cut(INK, (119, 224), (184, 209), (173, 236), width=3)
    p.cut('#563123', (56, 151), (45, 118), (194, 78), (197, 90), (104, 123),
          (110, 156), (95, 161), (85, 143), width=4)
    p.line((140, 129), (144, 144), width=13)
    p.line((175, 116), (199, 146), (178, 152), width=10)
    p.line((149, 188), (172, 179), (201, 174), width=12)
    p.cut('#a35f37', (54, 116), (56, 62), (67, 44), (113, 20), (140, 25),
          (161, 13), (174, 17), (201, 79))
    p.cut(INK, (55, 91), (94, 77), (159, 59), (193, 54), (201, 78), (54, 117), width=4)
    p.cut('#be7948', (14, 138), (23, 123), (50, 106), (122, 86), (200, 68),
          (242, 62), (261, 65), (256, 72), (202, 90), (89, 122), (34, 136))

    # Cuff, palm, cigar, then curled fingers.
    p.cut(LINEN, (10, 394), (55, 371), (96, 420), (44, 438), width=8)
    p.cut(skin, (26, 381), (32, 334), (46, 317), (79, 309), (99, 316),
          (96, 339), (103, 348), (96, 383), (82, 399), (48, 403), width=9)
    p.cut('#9b4e2b', (69, 333), (131, 302), (142, 322), (84, 350), width=8)
    p.line((130, 306), (136, 318), ink='#ff7938', width=7)
    p.cut(skin, (45, 345), (70, 330), (95, 331), (105, 342), (99, 355),
          (74, 358), (45, 375), width=0)
    p.line((59, 339), (74, 330), (98, 332), (105, 343), (98, 355), (73, 356), width=8)
    p.line((94, 373), (71, 374), width=7)
    p.cut(wool, (-18, 406), (22, 380), (57, 437), (-20, 451), width=9)


def newsboy(p):
    """Low cloth peak, long cheek and open collar behind the near shoulder."""
    skin, coat, facing = '#d48d5c', '#303e57', '#4c5e73'
    p.cut(coat, (483, 444), (505, 286), (545, 255), (620, 220), (705, 221),
          (765, 253), (790, 292), (815, 444))
    p.cut(LINEN, (576, 256), (659, 199), (717, 240), (747, 435), (641, 435))
    p.line((689, 329), (704, 390), (702, 421), width=8)
    p.line((715, 368), (717, 369), width=7)
    p.cut(facing, (601, 221), (545, 280), (582, 289), (563, 312), (666, 435), width=10)
    p.cut(facing, (697, 214), (751, 263), (732, 277), (756, 295), (736, 428), width=10)
    p.line((779, 330), (766, 417), width=8)
    p.cut(PAPER, (586, 231), (610, 211), (680, 242), (694, 211), (717, 236),
          (723, 299), (696, 277), (678, 307), (649, 273), (622, 309), width=9)
    p.cut(skin, (571, 113), (712, 87), (725, 147), (731, 213), (725, 221),
          (684, 227), (680, 306), (647, 272), (605, 235), (596, 198),
          (572, 194), (561, 184), (557, 160), (564, 146), (577, 143))
    p.cut(INK, (632, 222), (698, 219), (681, 251), width=4)
    p.cut('#47291e', (561, 145), (553, 108), (712, 92), (714, 110), (620, 124),
          (621, 161), (603, 161), (596, 141), width=5)
    p.line((656, 134), (657, 151), width=13)
    p.line((690, 128), (711, 160), (689, 163))
    p.line((656, 190), (679, 185), (705, 188), width=12)
    p.cut('#958878', (553, 143), (540, 126), (534, 104), (544, 78), (565, 48),
          (612, 27), (655, 26), (714, 43), (749, 65), (752, 82), (729, 99), (611, 118))
    p.line((616, 31), (596, 69), (591, 102), (604, 123), width=8)
    p.line((629, 31), (667, 51), (696, 79), (693, 98), width=8)
    p.cut('#b6a893', (585, 132), (618, 109), (679, 89), (735, 83), (756, 89),
          (764, 98), (754, 105), (710, 108), (627, 122), width=10)


def braces(p):
    """Broad shoulders and a cream hat, overlapping the two darker suits."""
    skin, ribbon, tie = '#f0b97c', '#562e20', '#a42726'
    p.cut(PAPER, (210, 450), (234, 361), (254, 321), (284, 302), (353, 272),
          (454, 268), (546, 304), (569, 329), (605, 450))
    p.line((283, 349), (295, 390), width=8)
    p.line((524, 349), (514, 388), width=8)
    p.cut(skin, (219, 442), (230, 386), (286, 397), (275, 442), width=9)
    p.cut(skin, (533, 446), (530, 395), (583, 382), (598, 441), width=9)
    p.cut(LINEN, (204, 415), (219, 381), (250, 371), (282, 377), (301, 395),
          (289, 426), (265, 410), (238, 407), (215, 418), width=9)
    p.cut(LINEN, (520, 420), (510, 390), (531, 375), (564, 369), (590, 376),
          (603, 410), (570, 403), (545, 407), width=9)
    for a, b in ((302, 323), (487, 478)):
        p.cut(ribbon, (a, 296), (a+24, 287), (b+23, 439), (b, 439), width=7)
        p.line((b-2, 389), (b+24, 386), width=10, ink='#be995f')
    p.cut(tie, (400, 352), (426, 347), (451, 444), (388, 444), width=8)
    p.cut(tie, (381, 329), (411, 311), (440, 324), (426, 356), (400, 359), width=8)
    p.cut(LINEN, (335, 282), (357, 255), (446, 260), (471, 283), (457, 354),
          (413, 315), (361, 353), width=9)

    p.cut(INK, (246, 149), (494, 105), (516, 119), (495, 144), (427, 174), (274, 173))
    p.cut(skin, (303, 151), (467, 121), (482, 185), (492, 260), (485, 269),
          (444, 276), (444, 294), (413, 318), (352, 281), (346, 231), (325, 232),
          (310, 220), (306, 192), (310, 179), (318, 176))
    p.cut(INK, (390, 274), (464, 267), (444, 295), width=4)
    p.cut('#63331e', (309, 182), (295, 143), (465, 116), (468, 138), (362, 157),
          (365, 195), (345, 199), (337, 177), width=5)
    p.line((402, 168), (405, 186), width=14)
    p.line((438, 163), (465, 201), (439, 206), width=11)
    p.line((404, 240), (433, 235), (462, 234), width=13)
    p.cut('#ffdc99', (299, 141), (307, 82), (319, 67), (364, 45), (389, 50),
          (421, 39), (438, 47), (475, 117))
    p.cut(ribbon, (302, 112), (336, 99), (395, 87), (455, 81), (467, 108),
          (300, 140), width=7)
    p.cut(PAPER, (244, 153), (266, 137), (305, 124), (381, 108), (465, 97),
          (502, 100), (518, 109), (518, 118), (475, 126), (370, 143), (280, 164), (253, 163))


def illustration():
    import numpy as np

    p = Plate()
    three_piece(p)
    newsboy(p)
    braces(p)
    # Fine paper tooth over a broader mottling, shared across colour channels.
    rng = np.random.default_rng(1932)
    w, h = p.image.size
    flecks = rng.normal(0, 4, (h, w)).astype('f')
    fibres = Image.fromarray(rng.normal(0, 3, (h//5, w//5)).astype('f'))
    grain = flecks + np.asarray(fibres.resize((w, h), Image.Resampling.BILINEAR))
    rgb = np.asarray(p.image) + grain[:, :, None]
    return Image.fromarray(rgb.clip(0, 255).astype('uint8'))


def tab_box(res, frame, *, tab, file):
    """Interior of the selected tile or its resting counterpart in the strip."""
    from . import layout

    w, h, ox, _ = layout.SPRITES[res][file, tab]
    # render.strip and render.tab_pressed both inset the tile by (1, 3);
    # paintings.tab leaves a three-pixel rim on all four sides at both
    # resolutions. The selected picture sits where the resting one does.
    if frame == tab:
        return 4, 6, w-4, h-3
    x = layout.TAB_X[res][tab-1] + ox
    y = layout.TAB_Y[res]
    return x+4, y+6, x+w-4, y+h-3


def stamp(master, res, frame, pixels, colours, *, tab=1, file=0):
    """Print only inside the lip, after indexing the original mixed frame.

    Printing the whole strip again with a different first picture would carry
    diffusion error into the rim and the next tab. Keep even their grain intact.
    """
    from blender.portraits.tab_print import print_tab
    from . import layout

    box = tab_box(res, frame, tab=tab, file=file)
    x0, y0, x1, y1 = box
    palette = [c for rgb in colours for c in rgb]
    insert = print_tab(master.convert('RGBA'), (x1-x0, y1-y0), palette)
    out = Image.frombytes('P', layout.SPRITES[res][file, frame][:2], pixels)
    mask = out.crop(box).point([0]+[255]*255, 'L')
    out.paste(insert, box, mask)
    return out.tobytes()
