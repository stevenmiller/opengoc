# SPDX-License-Identifier: GPL-3.0-or-later
"""Print the order miniatures and job card keys into their sockets, after the palette is chosen."""
from functools import lru_cache
from pathlib import Path

from PIL import Image, ImageChops

import edges
import key_print
import layout
import order_plan as plan
import verbs

SHEET, ACROSS, SIDE = 'order-keys.png', 10, plan.SIDE


def _cell(i):
    x, y = i % ACROSS*SIDE, i//ACROSS*SIDE
    return x, y, x+SIDE, y+SIDE


def save(folder, studio):
    """Carry the sitting with its kit. Older studios keep their old keys."""
    path = Path(folder)/SHEET
    names = [f'order-{name}-{cut}' for name, cut in plan.MASTERS]
    if not any(name in studio for name in names):
        path.unlink(missing_ok=True)
        return
    page = Image.new('RGBA', (ACROSS*SIDE, -(-len(names)//ACROSS)*SIDE))
    for i, name in enumerate(names):
        im = studio.get(name)
        if im is None or im.size != (SIDE, SIDE) or im.mode != 'RGBA' or not im.getchannel('A').getextrema()[1]:
            raise ValueError(f'Missing or invalid order miniature: {name}')
        page.paste(im, _cell(i)[:2])
    page.save(path)


def load(folder):
    path = Path(folder)/SHEET
    if not path.is_file():
        return {}
    with Image.open(path) as page:
        if page.size != (ACROSS*SIDE, -(-len(plan.MASTERS)//ACROSS)*SIDE) or page.mode != 'RGBA':
            raise ValueError(f'Invalid order sheet: {path}')
        return {key: page.crop(_cell(i)) for i, key in enumerate(plan.MASTERS)}


@lru_cache(maxsize=2)
def seats(res):
    """Bank address -> [(subject, rectangle, state, round)]. A rail holds one well per order."""
    result = {}

    def rail(bank, bg, pressed, names):
        for row, verb in enumerate(names):
            for cover in (None, pressed+row):
                x, y, side = layout.rail_key(res, bank, bg, row, cover)
                result.setdefault((bank, bg if cover is None else cover), []).append(
                    (plan.VERBS[verb], (x+3, y+3, x+side-3, y+side-3), int(cover is not None), False))

    def key(bank, index, name, state, rim, circular):
        w, h = layout.SIZES[res, bank, index][:2]
        result[bank, index] = [(name, (rim, rim, w-rim, h-rim), state, circular)]

    for bg, pressed, names in verbs.STACKS:
        rail(2, bg, pressed, names)
    rail(11, 0, 1, verbs.CRIMES)
    for first, name in plan.STAFF.items():
        for state in (0, 1):
            key(0, first+state, name, state, 2, False)
    for run, names in plan.CARD.items():
        for state, (index, name) in enumerate(zip(run, names)):
            if name == 'fedora':
                key(7, index, name, state, 2, False)
            else:
                # The compact resting keys are cut shallow, so give them a thinner rim.
                small = res == '640'
                rim = 4 if state == 1 or index in (93, 94) and not small else 2 if small and index in (1, 3, 11, 13, 56) else 3
                key(7, index, name, state, rim, True)
    if res == '640':
        for run, names in plan.SLIP.items():
            for state, (index, name) in enumerate(zip(run, names)):
                key(7, index, name, state, 2, index <= 33)
    return result


def radial(size, strength=1.):
    w, h = size
    return Image.frombytes('L', size, bytes(
        round(255*strength*(1-min(1, ((2*x/w-1)**2+(2*y/h-1)**2)**.5))) for y in range(h) for x in range(w)))


def glow(size, colour, strength):
    """The pool of light behind a chosen object."""
    page = key_print.paper(size, key_print.Random(1927))
    page.paste(colour, mask=radial(size, strength))
    return page


def picture(shots, res, name, size, state, circular):
    cut = 'small' if res == '640' else 'large'
    stock = None
    if state == 1 and name in ('bottle', 'cash', 'vase'):
        stock = glow(size, '#c8571c', .95)
    elif name == 'fedora':
        # Felt on tan card, lit up while the hat is worn.
        stock = Image.blend(key_print.paper(size, key_print.Random(1931)), Image.new('RGB', size, '#bba982'), .72)
        if state == 1:
            stock = Image.composite(glow(size, '#fffbe6', 1.), stock, radial(size))
    page = key_print.proof(shots[name, cut], plan.cuts(name)[cut][0], size, state == 2, stock=stock)
    if state == 1 and name == 'private':
        page = ImageChops.multiply(page, Image.new('RGB', size, '#c9a36c'))
    return page


def claim(miniatures, colours, spare, fixed, table, count, reach):
    """Fold near-identical creams and give their slots to colours that `miniatures` lack.

    The trained palette spends about a hundred slots on creams a few levels apart. Only
    `spare` slots may go: text or the game may name any other. `table` holds the moves made
    so far. The slots they freed carry another set's inks: those are neither folded nor a
    target, and a cream that already took in a twin stays put, so no pixel moves twice.
    Rather bring fewer inks than move another page by more than `reach` levels.

    Returns the palette, the slots claimed and the table of just these moves.
    """
    taken = {i for i in range(256) if table[i] != i}
    settled = {table[i] for i in taken}
    live = [i for i in range(256) if i not in fixed and i not in taken]
    pairs = sorted((max(steps), sum(steps), i, j) for i in live for j in live if i != j and j in spare and j not in settled
                   for steps in [[abs(a-b) for a, b in zip(colours[i], colours[j])]])
    moves, dropped, targets = bytearray(range(256)), [], set()
    for step, _, i, j in pairs:
        if len(dropped) == count or step > reach:
            break
        if i in dropped or j in dropped or j in targets:
            continue
        moves[j] = i
        targets.add(i)
        dropped.append(j)
    # Only the poorly matched pixels vote.
    left = [c for i, c in enumerate(colours) if i and i not in dropped and c != colours[0]]
    votes, near = bytearray(), {}
    for page in miniatures:
        data = page.tobytes()
        for at in range(0, len(data), 3):
            pixel = data[at:at+3]
            if pixel not in near:
                r, g, b = pixel
                near[pixel] = min(3*(r-p)**2+4*(g-q)**2+2*(b-s)**2 for p, q, s in left) > 9*14**2
            if near[pixel]:
                votes += pixel
    if not votes or not dropped:
        return list(colours), set(), bytes(range(256))
    sample = Image.frombytes('RGB', (len(votes)//3, 1), bytes(votes))
    fresh = sample.quantize(len(dropped), method=Image.Quantize.MEDIANCUT, kmeans=4, dither=Image.Dither.NONE).getpalette()
    rich = list(colours)
    for slot, n in zip(sorted(dropped), range(0, len(fresh), 3)):
        rich[slot] = tuple(fresh[n:n+3])
    return rich, set(dropped), bytes(moves)


def resting(seats_of, picture_of):
    """Each subject once per book, as it prints at rest."""
    for res in layout.SETS:
        seen = set()
        for wells in seats_of(res).values():
            for name, (x0, y0, x1, y1), state, circular in wells:
                if name not in seen and not state:
                    seen.add(name)
                    yield picture_of(res, name, (x1-x0, y1-y0), state, circular)


def inks(shots, colours, spare, fixed, twins=bytes(range(256)), count=32, reach=6):
    """Room for the order miniatures: the book's palette, the one these scenes print from,
    and the table that moves everything printed before.

    `twins` is the table of the attribute scenes (convert.attribute_inks), whose inks the
    orders do not use.
    """
    if not shots:
        return colours, colours, bytes(range(256))
    own = [colours[0] if twins[i] != i else c for i, c in enumerate(colours)]
    pages = resting(seats, lambda *spec: picture(shots, *spec))
    own, claimed, moved = claim(pages, own, spare, fixed, twins, count, reach)
    return [own[i] if i in claimed else c for i, c in enumerate(colours)], own, moved


def stamp(shots, res, bank, frame, pixels, colours, later=None):
    wells = seats(res).get((bank, frame))
    if not wells:
        return pixels
    size = layout.SIZES[res, bank, frame][:2]
    target = Image.frombytes('L', size, pixels)
    for name, rect, state, circular in wells:
        inside = rect[2]-rect[0], rect[3]-rect[1]
        old = target.crop(rect)
        # A transparent pixel stays transparent, whatever the shape of the well.
        mask = old.point(lambda v: 255 if v else 0)
        # A round picture is printed square: edges.finish cuts it to the disc and lays the rim over it.
        page = picture(shots, res, name, inside, state, circular)
        if circular and (bank, layout.index_800(res, bank, frame)) not in edges.ROUND:
            # the compact book's shop slip: a ring printed on the paper
            under = Image.frombytes('P', inside, old.tobytes())
            under.putpalette([v for rgb in colours for v in rgb])
            page = edges.inlay(page, under.convert('RGB'), '#3a2f26' if state != 2 else '#94896f')
        target.paste(Image.frombytes('L', inside, key_print.etch(page, colours).translate(later)), rect[:2], mask)
    return target.tobytes()
