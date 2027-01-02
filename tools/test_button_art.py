# SPDX-License-Identifier: GPL-3.0-or-later
'''Check the independent button masters before indexing.

Set OPENGOC_UI_STUDIO to the Blender output directory. Only the named
subjects are needed: scene_models.py pointer thumb_down thumb_up deals arrests crimes charity deaths politics front and
order_models.py palm, with the output directory before the subject names.
'''
import os
from pathlib import Path
import unittest

import numpy as np
from PIL import Image


@unittest.skipUnless(os.environ.get('OPENGOC_UI_STUDIO'), 'needs rendered interface masters')
class ButtonArtTests(unittest.TestCase):
    def test_clip_stamp_centred_on_the_gold_band(self):
        path = Path(os.environ['OPENGOC_UI_STUDIO']) / 'desk-extras.png'
        if not path.is_file():
            self.skipTest('needs the desk extras strip')
        with Image.open(path) as strip:
            side = strip.height
            bill = strip.crop((strip.width-side, 0, strip.width, side)).convert('RGBA')
        # The gold band runs through the middle of the last exposure.
        # Undo its rotation and compare the bronze disc with the gold ends.
        r, g, b, a = np.asarray(bill.rotate(16.6), dtype=int).transpose(2, 0, 1)
        band = (a > 230) & (r-b > 60) & (r-g > 20)
        y, x = np.where(band)
        self.assertGreater(len(x), side**2*.01)
        middle = (x.min()+x.max())/2
        row = round(float(np.median(y)))
        centre = band[row-5:row+6] & (g[row-5:row+6] < 135)
        _, marks = np.where(centre)
        self.assertLess(abs(np.median(marks)-middle), side*.02)

    def test_disabled_news_stays_legible_and_lighter_than_active(self):
        from ui_art import scene_plan, scene_print
        for name in scene_plan._SEALS:
            shots = {(name, cut): Image.fromarray(im.astype('uint8'))
                     for cut, im in zip(('small', 'large'), self.masters('scene-'+name))}
            for res in ('640', '800'):
                frame = 3*scene_plan._SEALS.index(name)+2
                _, (x, y, right, bottom), _, _ = scene_print.seats(res)[18, frame][0]
                def contrast(state):
                    page = scene_print.picture(shots, res, name, (right-x, bottom-y), state, True)
                    lo, hi = np.percentile(np.asarray(page.convert('L')), (3, 97))
                    return hi-lo
                active, muted = contrast(0), contrast(2)
                self.assertTrue(.45*active < muted < .6*active, (name, res, active, muted))

    def test_thumb_direction_at_every_print_size(self):
        from ui_art import layout, scene_print
        shots = {(name, cut): Image.fromarray(master.astype('uint8'))
                 for name in ('thumb_up', 'thumb_down')
                 for cut, master in zip(('small', 'large'), self.masters('scene-'+name))}
        sides = {16, 24}  # tagged person and prompt
        for res in layout.SETS:
            for index in (0, 4, 5, 9, 10, 14, 54, 55):
                sides.add(min(layout.SIZES[res, 7, index][:2])-6)
        for side in sorted(sides):
            for name, direction in [('thumb_up', -1), ('thumb_down', 1)]:
                rgb = np.asarray(scene_print.picture(shots, '800', name, (side, side), 0, False), dtype=int)
                r, g, b = rgb[:, :, :3].transpose(2, 0, 1)
                skin = (r-g > 32) & (g-b > 18)
                y, x = np.where(skin)
                self.assertGreater(len(x), side**2*.09, (name, side))
                # Measure the thumb relative to the knuckles. The whole hand
                # has a wider margin when the small master is reduced again.
                knuckles = y[x < side*.34]
                centre = y[(x >= side*.34) & (x < side*.6)]
                extension = (centre.mean() - knuckles.mean()) * direction
                self.assertGreater(extension, 1, (name, side))

    def masters(self, name):
        for cut in ('small', 'large'):
            with Image.open(Path(os.environ['OPENGOC_UI_STUDIO']) / f'{name}-{cut}.png') as im:
                yield np.asarray(im.convert('RGBA'), dtype=int)

    def test_grid_has_a_red_pointer_and_no_blue_strokes(self):
        for image in self.masters('scene-pointer'):
            r, g, b, _ = image.transpose(2, 0, 1)
            self.assertFalse(((b > r+20) & (b > g+8)).any())
            self.assertGreater(((r > 2*g) & (r > 2*b)).mean(), .04)
            # The left half still has alternating blocks and streets.
            self.assertGreater(np.ptp(r[len(r)//2, :len(r)//3]), 30)

    def test_only_the_up_hand_shows_curled_fingers(self):
        for up, down in zip(self.masters('scene-thumb_up'), self.masters('scene-thumb_down')):
            # Across the closed fist, the dark lines between fingers
            # are visible only from the palm side.
            def contrast(image):
                side = len(image)
                strip = image[side*32//100:side//2, side*38//100:side*43//100, 0]
                return np.abs(np.diff(strip.mean(axis=1))).sum()

            self.assertLess(contrast(down), 120)
            self.assertGreater(contrast(up[::-1]), 200)

            # Sample the highlights so creases do not distort the comparison.
            def light(image):
                n = len(image)
                patch = image[n*30//100:n*48//100, n//3:n*46//100, :3]
                return np.percentile(patch, 85, axis=(0, 1))

            np.testing.assert_allclose(light(down), light(up[::-1]), atol=12)

    def test_raised_fingers_stay_close_but_thumb_is_separate(self):
        for image in self.masters('order-palm'):
            silhouette = image[:, :, 3] > 127
            side = len(image)

            def spans(row):
                return np.flatnonzero(np.diff(silhouette[row]))

            # Include the thumb but exclude the white cuff when checking
            # the centre. Allow one pixel of the final print.
            red, _, blue, _ = image.transpose(2, 0, 1)
            y, x = np.nonzero(silhouette & (red > 135) & (red-blue > 45))
            for axis in (x, y):
                self.assertAlmostEqual((axis.min()+axis.max())/2, side/2, delta=side//24)

            # Check the lit skin just above the finger webs. A single
            # broad band here makes the outer fingers look oversized.
            row = side//3
            skin = silhouette[row] & (image[row, :, 0] > 135)
            edges = np.flatnonzero(np.diff(skin))
            self.assertEqual(len(edges), 8)
            pinky, ring, middle, index = edges[1::2]-edges[::2]
            self.assertLess(pinky, ring)
            self.assertLess(index, middle)
            fingers = spans(row)
            hand = spans(side//2)
            self.assertEqual(len(hand), 4)
            self.assertGreater(hand[2]-hand[1], side*.02)
            self.assertLess(fingers[-1]-fingers[0], (hand[1]-hand[0])*1.08)
