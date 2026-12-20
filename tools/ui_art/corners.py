# SPDX-License-Identifier: GPL-3.0-or-later
"""Small mitres for printed rectangles. Never fill a transparent pixel or resize the cell."""


def soften(image, corners=('tl', 'tr', 'bl', 'br'), cut=None):
    w, h = image.size
    if cut is None:
        cut = min(4, (min(w,h)+5)//11)
    if cut < 1:
        return image
    if image.readonly:
        image = image.copy()
    px = image.load()
    clear = 0 if image.mode == 'L' else (0,0,0,0)
    for corner in corners:
        x, dx = (0,1) if corner[1] == 'l' else (w-1,-1)
        y, dy = (0,1) if corner[0] == 't' else (h-1,-1)
        # Continue the top/bottom rule along the cut instead of slicing it off.
        edge = px[x+dx*cut,y]
        for j in range(cut):
            for i in range(cut-j):
                px[x+dx*i,y+dy*j] = clear
            pt = x+dx*(cut-j), y+dy*j
            visible = px[pt] and edge if image.mode == 'L' else px[pt][3] and edge[3]
            if visible:
                px[pt] = edge
    return image
