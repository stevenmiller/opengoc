# SPDX-License-Identifier: GPL-3.0-or-later
"""Original miniature props. Centre the relief on a front-facing illustration."""
from math import cos, sin, tau

import bpy

from portraits.render import paint

GOLD = 'f1b94c'
STEEL = 'b7cada'
DARK = '151b28'


def finish(obj, colour, bevel=0):
    obj.data.materials.append(paint(colour))
    if bevel:
        edge = obj.modifiers.new('Rolled lip','BEVEL')
        edge.width, edge.segments = bevel, 4
    return obj


def slab(colour, depth, thickness, points, bevel=.25):
    """Outline in the x,z plane. Positive depth comes towards the camera."""
    n = len(points)
    verts = [(x,-d,z) for d in (depth,depth+thickness) for x,z in points]
    faces = [tuple(reversed(range(n))), tuple(range(n,2*n))]
    faces.extend((j,(j+1)%n,(j+1)%n+n,j+n) for j in range(n))
    mesh = bpy.data.meshes.new('Cutout')
    mesh.from_pydata(verts, [], faces)
    obj = bpy.data.objects.new('Cutout',mesh)
    bpy.context.collection.objects.link(obj)
    return finish(obj,colour,bevel)


def block(colour,x,z,d,w,h,t=1,b=.3,a=0):
    corners = [(x+u*cos(a)-v*sin(a),z+v*cos(a)+u*sin(a))
               for u,v in ((-w/2,-h/2),(w/2,-h/2),(w/2,h/2),(-w/2,h/2))]
    return slab(colour,d,t,corners,b)


def oval(colour,x,z,d,w,h,t=1,b=.28):
    return slab(colour,d,t,[(x+w/2*cos(i*tau/40),z+h/2*sin(i*tau/40)) for i in range(40)],b)


def line(colour,d,r,*points):
    curve = bpy.data.curves.new('Fillet','CURVE')
    curve.dimensions = '3D'
    curve.bevel_depth,curve.bevel_resolution = r,3
    path = curve.splines.new('POLY')
    path.points.add(len(points)-1)
    for v,(x,z) in zip(path.points,points):
        v.co = (x,-d,z,1)
    obj = bpy.data.objects.new('Fillet',curve)
    bpy.context.collection.objects.link(obj)
    return finish(obj,colour)


def kill():
    # A short nickel revolver with a walnut grip.
    slab('482819',1,4,[(3,3),(10,5),(15,-10),(9,-12),(6,-4)],.9)
    slab('a45326',5,1.7,[(5,2),(9,2),(14,-9),(9,-10)],.6)
    for z in range(4):
        block('713718',9+z*.57,-2-1.8*z,6.75,3,.53,.25,.08,.32)
    oval(GOLD,9,-3,7,2,2)
    block(DARK,-4,5,2,22,5.4,4,.9)
    block(STEEL,-8,6,6,14,2.5,2,.75)
    block('5a7485',-8,3.4,6,11,1.65,2,.48)
    block('f5f7ff',-8,6.6,8,12,.46,.35,.16)
    block('456075',-14,5,8,1,3,.4,.12)
    block('242630',-6,1.34,4,6.3,1.28,1,.31)
    block(DARK,-13,8.2,5,2.8,2,1,.29)
    block(DARK,3,4,3,13,9.8,4,1.4)
    block(STEEL,3,7.7,7,12,1.8,1,.32)
    block('4c5d6d',1,4,7,8.8,8,3,1)
    for z in (1.6,4,6.3):
        block(STEEL,1,z,10,7.7,1.5,1,.52)
    block('455360',9,8,5,2,5,2,.41,-.63)
    line(DARK,5,1.05,(-2,1),(-3,-2),(-2,-4),(2,-5),(5,-4),(6,-1))
    line('35434c',6,.78,(1,0),(.7,-1.9),(2.2,-3))
    oval(GOLD,7,3,7,1.6,1.6)
    for x in (-1.5,3.5):
        block('f2f6fc',x,4.3,11,.57,5,.41,.14)
    block('d58748',10.98,-4.2,7.2,1,8,.56,.24,.4)


def fire():
    # A kicked-up, high-laced oxblood boot.
    slab('562a1b',2,5,[(-15,9),(-6,-12),(2,-10),(15,-4),(14,1),(10,2),(3,0),(-1,2),(-6,13)],1)
    slab('994825',7,1.6,[(-14,8),(-6,-9),(14,-2),(12,1),(5,0),(0,-1),(-7,12)],.6)
    line('331e1c',7,1.47,(-6,-11),(3,-8),(12,-4),(15,-2))
    line('edb75d',9,.51,(-7,-9),(5,-5),(14,-1))
    block('42231b',-4.3,-10,6,6.5,4.3,2,.32,.36)
    block('c68b56',-10,10,8,11,2.3,2,.56,.45)
    for i in range(4):
        x,z=-6.1+1.33*i,7.6-2.42*i
        block('f2d59a',x,z,9,5,1.1,1,.42,.46)
        oval(GOLD,x-2,z-.96,9.6,1.7,1.7)
    line('efb884',9,.55,(7,0),(11,.8),(13,0))
    line('743420',9,.45,(7,.5),(5,-1),(4,-4))
    for i in range(6):
        block('482312',3+i*2,-8.2+i*.76,7.5,1.5,1.85,1,.17,.36)
    for i in range(6):
        block('ffc388',-12+i*.95,7-i*2,9,.35,1.3,.3,.12,.43)
