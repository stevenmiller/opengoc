# SPDX-License-Identifier: GPL-3.0-or-later
"""Check an independent pack after assembly, including every outfit and direction."""
import argparse
from pathlib import Path

from art_catalog import read_spr
from blender.people import convert, layout


def check(pack):
    graphics = pack / 'Graphics'
    order = (graphics / 'people-poses.txt').read_text(encoding='ascii').split()
    bank = read_spr(graphics / 'PlaceholderPeople.spr')
    if any(len(pixels) != w*h for w, h, pixels in bank):
        raise ValueError('truncated people sprite')
    # Wound overlays may be entirely transparent behind the body.
    if tuple(order[-len(layout.BLOOD):]) == layout.BLOOD:
        del order[-len(layout.BLOOD):]
        del bank[-len(layout.BLOOD)*len(layout.OUTFITS)*layout.DIRECTIONS*layout.FRAMES:]
    convert.check_actions(bank, order)
    return len(bank)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('pack', type=Path)
    try:
        print(f'{check(parser.parse_args().pack)} people pictures checked')
    except (OSError, ValueError) as error:
        parser.error(str(error))
