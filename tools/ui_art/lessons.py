# SPDX-License-Identifier: GPL-3.0-or-later
"""The independent pack's Overview slides: our own words typed on cards over the pack's own Tutorials backdrop.

The menu's Overview button shows `Tutorials/Tutorial1.txt` (a count, then a picture and a narration per slide). The
independent pack has no narration, so each slide names `-` and its buttons come at once. The words are written from
OpenGOC's player help (docs/player/help-more.md) and use the independent pack's own terms.
"""
from functools import cache
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

LIST = 'Tutorials/Tutorial1.txt'
FOLDER = 'Graphics/Menu/Lessons'
BACKDROP = 'Graphics/Menu/Tutorial.bmp'
# The card leaves the button row (y 440..464 on the 640 x 480 page) clear.
CARD = (52, 26, 588, 428)

SLIDES = [
    ("Welcome to the city",
     ["You lead a new gang in a city shared with rival gangs, officials who can be bought and federal agents who "
      "watch everyone.",
      "The game goes one week at a time. You plan the week at your desk, then watch it play out on the streets.",
      "Press Next to read on, or Cancel to go back to the menu."]),
    ("Plan the week",
     ["The organiser is your desk. Open a lieutenant's page and give him his jobs for the coming week.",
      "Every job uses some of his time: the journey, the work and waiting for his men. A few jobs close together "
      "get more done than many jobs across the city."]),
    ("Your men",
     ["Hoods with no team wait in the hood pool. They are paid but do no work until you give them to a lieutenant.",
      "The lieutenant picks who does each job from his team, so the team's skills matter as much as his own.",
      "An underpaid hood loses loyalty fast."]),
    ("Money",
     ["Buy premises, open businesses and take protection money from the shops in your blocks.",
      "Wages are paid from your cash when the week ends. If the cash does not cover them, loyalty drops across "
      "the gang. End a week with less than one dollar and the game is lost."]),
    ("Start the working week",
     ["When the jobs are planned, start the working week. Your men carry the jobs out on the map, and the results "
      "come in when the week ends.",
      "In the street view you can pick your own people and give them direct orders. The game saves by itself as "
      "you leave the desk."]),
    ("The law",
     ["The federal agents' suspicion grows with your illegal income compared with your legal income, so legal "
      "businesses are also your cover. A smart accountant slows it down.",
      "Your lawyer pays off officials, hires police and defends you in court."]),
    ("Rival gangs",
     ["Set your stance towards each rival gang on the diplomacy page. If you are more hostile to them than they "
      "are to you, their hostility grows.",
      "The newspaper and the graphs show what the rivals did last week and who is growing fastest."]),
    ("Winning",
     ["In a free game you win by becoming mayor, by going legal and staying legal for a few weeks, or when no rival "
      "gang is left. You lose when your boss is convicted or your gang is out of the game.",
      "To learn about any control, press the question mark button and then click it. Good luck."]),
]


@cache
def _font(name, size):
    path = Path.home() / '.cache' / 'opengoc' / name
    return ImageFont.truetype(str(path), size) if path.is_file() else None


def fonts():
    """(heading, body, small) fonts, or None when the private font cache lacks them (see THIRD_PARTY.md)."""
    heading, text = _font('AlfaSlabOne-Regular.ttf', 30), _font('CourierPrime-Regular.ttf', 19)
    if heading is None or text is None:
        return None
    small = text.font_variant(size=14)
    return heading, text, small


def _wrap(draw, text, font, width):
    lines, line = [], ''
    for word in text.split():
        trial = f'{line} {word}'.strip()
        if line and draw.textlength(trial, font=font) > width:
            lines.append(line)
            line = word
        else:
            line = trial
    return [*lines, line] if line else lines


def slide(backdrop, index, faces):
    """One 640 x 480 RGB slide: the backdrop, a typed card with its shadow, and the slide's words."""
    heading, body, small = faces
    title, paragraphs = SLIDES[index]
    page = backdrop.convert('RGB')
    x0, y0, x1, y1 = CARD
    shadow = Image.new('L', page.size, 0)
    ImageDraw.Draw(shadow).rectangle((x0 + 6, y0 + 8, x1 + 6, y1 + 8), fill=150)
    page.paste((12, 10, 8), mask=shadow.filter(ImageFilter.GaussianBlur(6)))
    card = Image.new('RGB', (x1 - x0, y1 - y0), (232, 222, 196))
    d = ImageDraw.Draw(card)
    d.rectangle((0, 0, card.width - 1, card.height - 1), outline=(150, 132, 104), width=2)
    d.line((22, 64, card.width - 22, 64), fill=(170, 62, 48), width=2)
    for y in range(92, card.height - 34, 26):
        d.line((22, y + 4, card.width - 22, y + 4), fill=(196, 206, 214), width=1)
    d.text((24, 20), title.upper(), font=heading, fill=(52, 38, 30))
    y, width = 72, card.width - 48
    for paragraph in paragraphs:
        for line in _wrap(d, paragraph, body, width):
            if y > card.height - 52:
                raise ValueError(f'slide {index + 1}: the words do not fit the card')
            d.text((24, y), line, font=body, fill=(30, 28, 34))
            y += 26
        y += 12
    mark = f'{index + 1} of {len(SLIDES)}'
    d.text((card.width - 24 - d.textlength(mark, font=small), card.height - 30), mark, font=small, fill=(110, 96, 80))
    page.paste(card, (x0, y0))
    return page


def write(root):
    """Writes the slides and their list into the pack at `root` from its own backdrop. Returns the slide count, 0
    (and writes nothing) when the pack has no backdrop or the private fonts are missing."""
    from ui_art.convert import bmp
    root = Path(root)
    source = root / BACKDROP
    faces = fonts()
    if not source.is_file() or faces is None:
        return 0
    with Image.open(source) as raw:
        backdrop = raw.convert('RGB')
        colours = raw.getpalette()[:768]
    colours += [0] * (768 - len(colours))
    swatch = Image.new('P', (1, 1))
    swatch.putpalette(colours)
    folder = root / FOLDER
    folder.mkdir(parents=True, exist_ok=True)
    names = []
    for i in range(len(SLIDES)):
        picture = slide(backdrop, i, faces).quantize(palette=swatch, dither=Image.Dither.NONE)
        name = f'Lesson{i + 1}.bmp'
        triples = [tuple(colours[j:j + 3]) for j in range(0, 768, 3)]
        (folder / name).write_bytes(bmp(640, 480, triples, picture.tobytes()))
        names.append(f'{FOLDER}/{name}'.replace('/', '\\'))
    # Each entry ends at a line end (spaces belong to the name): the picture, then its narration on the next line.
    lines = ['# Overview slides of the independent pack: our own pictures and words, no narration (-).',
             '# Generated by tools/ui_art/lessons.py; not original data.', str(len(names))]
    for name in names:
        lines += [name, '-']
    (root / LIST).parent.mkdir(parents=True, exist_ok=True)
    (root / LIST).write_text('\n'.join(lines) + '\n', encoding='ascii')
    return len(names)
