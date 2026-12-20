# SPDX-License-Identifier: GPL-3.0-or-later
"""Optional character variations on the standard Classic sitting, for the study only."""
from math import exp

import render
from classic import Features


# C: a separate silhouette for each of the six sitters. Keep the hat seat,
# collar and interchangeable features in the same boxes as B.
CHARACTER = {
    2: Features(2.1, 2.7, .65, -.05, -.6, 3.2),
    11: Features(-1, -.7, -.4, .07, -.5, 1),
    24: Features(1.4, .3, 1, -.065, .75, -1),
    7: Features(-1.5, -1.7, .45, .045, .4, 4),
    36: Features(-.6, -.7, -.35, -.08, .65, -.5),
    21: Features(.3, 2.5, .3, .065, -.4, 1),
}


class Painted(render.Model):
    """C only: tint the skin, not the lamps or the finished pixels."""

    def tint(self, skin, woman, age):
        self.skin = skin
        self.colours = []
        for x, y, z in self.vertices:
            def patch(cx, cz, w, h):
                return exp(-((abs(x)-cx)/w)**2 - ((z-cz)/h)**2)
            flush = patch(10, 40, 5.8, 4.5) + .75*patch(0, 39, 3.5, 2.8)
            socket = patch(7, 47.8, 5.3, 2.8) + .44*age*patch(7, 44, 3.6, 1.2)
            beard = (not woman)*patch(0, 29, 14, 6)
            light = 1 - .23*socket - .14*(abs(x)/17)**2 + .09*patch(0, 44, 2, 6)
            tones = (light-.18*beard, light-.15*flush-.14*beard, light-.18*flush-.08*beard)
            self.colours.extend((c*t/255)**2.2 for c, t in zip(bytes.fromhex(skin), tones))
            self.colours.append(1)

    def place(self, x):
        obj = super().place(x)
        mesh = obj.data
        layer = mesh.color_attributes.new(name='Complexion', type='FLOAT_COLOR', domain='POINT')
        layer.data.foreach_set('color', self.colours + [1.] * (4*len(self.vertices)-len(self.colours)))
        # Keep the shared studio material untouched.
        mat = render.paint(self.skin).copy()
        mesh.materials[self.materials[self.skin]] = mat
        tree = mat.node_tree
        pigment = tree.nodes.new('ShaderNodeVertexColor')
        pigment.layer_name = layer.name
        tree.links.new(pigment.outputs['Color'], tree.nodes['Principled BSDF'].inputs['Base Color'])
        return obj


def sitting(number, take, character):
    if character:
        m = Painted()
        render.sitting(m, number, take, CHARACTER[number], m.tint)
    else:
        m = render.Model()
        render.sitting(m, number, take)
    return m
