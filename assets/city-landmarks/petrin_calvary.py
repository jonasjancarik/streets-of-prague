"""Petřín Calvary Chapel, west portal at local Y = 0, right points south."""

import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from shapely.geometry import Polygon, box
from shapely.affinity import translate

ROOT = Path(__file__).resolve().parents[2]
for lib in ["pipeline", "assets/old-town-square", "assets/prague-castle", "assets/national-theatre"]:
    sys.path.insert(0, str(ROOT / lib))

from craft import Atlas, Building, band, lathe, rod
from masonry import Plane, arch, plane_at
from materials import SCALE
from historic_roofs import rounded_tiles
from native_placement import place_native

NAME = "petrin-calvary"
CENTRE = np.array([-4954.64, 2621.03])
ANGLE = -math.pi / 2 + .05
BASE = 324.58
TAU = math.tau
WIDTH = 7.16
EAVE = 7.72
BODY = np.array([[-3.58, 0.], [3.58, 0.], [3.58, 5.84], [2.4, 6.99],
                 [-2.4, 6.99], [-3.58, 5.84]])
OUTLINE = np.array([[-5.25, -2.96], [5.06, -2.96], [5.06, .33], [3.66, .33],
                    [3.66, 6.05], [2.54, 7.29], [-2.54, 7.29], [-3.66, 6.05],
                    [-3.66, .33], [-5.25, .33]])


def engraving():
    # Original two-tone sgraffito. A radiant figure and banner rise over
    # the doorway between two kneeling figures and curling palm fronds.
    lime, ink, faint = "#e7e1d3", "#776c5f", "#b3a995"
    im = Image.new("RGB", (288, 400), lime)
    d = ImageDraw.Draw(im)
    for a in np.arange(32) * TAU / 32:
        dx, dy = math.cos(a), math.sin(a)
        d.line([(144 + dx*r, 71 + dy*r) for r in (16, 25)], faint, 2)
    d.ellipse((129, 55, 159, 86), outline=ink, width=2)
    d.ellipse((137, 64, 151, 81), fill=ink)
    d.line([(140, 70), (142, 76), (147, 76)], lime, 2)
    d.polygon([(143, 79), (154, 85), (169, 97), (184, 86), (186, 91),
               (169, 108), (154, 100), (159, 123), (168, 141), (165, 165),
               (149, 158), (146, 183), (139, 188), (138, 158), (121, 164),
               (126, 137), (134, 116), (133, 100), (122, 114), (104, 109),
               (103, 105), (119, 106), (133, 86)], fill=ink)
    for line in [[(150, 88), (143, 112), (129, 135)], [(154, 122), (144, 138), (140, 151)],
                 [(152, 130), (153, 145), (162, 155)], [(135, 125), (132, 144), (125, 157)]]:
        d.line(line, lime, 2)
    d.line([(104, 42), (104, 161)], ink, 3)
    d.line([(98, 49), (110, 49)], ink, 3)
    d.polygon([(104, 56), (92, 54), (74, 62), (83, 68), (73, 79), (94, 73), (104, 77)], ink)
    d.line([(94, 59), (94, 71)], lime, 2)
    d.line([(85, 65), (101, 65)], lime, 2)
    for sign in (-1, 1):
        def draw_line(points, colour=ink, w=2):
            d.line([(144 + sign*x, y) for x, y in points], colour, w)
        def fill(points, colour):
            d.polygon([(144 + sign*x, y) for x, y in points], colour)
        # Cloud scrolls, palm sprigs, bowed heads and drapery.
        for i in range(5):
            x = 144 + sign * (17 + 14*i)
            y = 190 + i*4
            d.arc((x-13, y-11, x+13, y+10), 165, 348, ink, 2)
        x = 144 + sign*65
        d.ellipse((x-8, 166, x+8, 183), ink)
        fill([(63, 180), (79, 184), (92, 208), (108, 236), (85, 228), (70, 220),
              (53, 201), (60, 195), (46, 190), (42, 178), (52, 185)], ink)
        draw_line([(67, 185), (76, 207), (96, 228)], lime)
        draw_line([(60, 200), (71, 203), (79, 215)], lime)
        for flip in [-1, 1]:
            draw_line([(105, 258), (110 + flip * 4, 221), (112 + flip * 8, 164)], faint, 3)
            for i in range(7):
                x, y = 106 + i, 238 - 11*i
                fill([(x, y), (x + flip*14, y - 18), (x + flip*10, y - 3)], faint)
        for base in (151, 258, 348):
            points = []
            for t in np.linspace(0, 2.45*math.pi, 40):
                r = 18 - 2*t
                points.append((110 + r*math.cos(t), base + r*math.sin(t)))
            draw_line(points, ink)
        for x in (94, 124):
            draw_line([(x, 273), (x, 334)], faint)
        draw_line([(89, 282), (109, 260), (129, 282), (129, 324),
                   (109, 346), (89, 324), (89, 282)], ink)
        for y in range(284, 324, 12):
            fill([(109, y), (115, y+5), (109, y+10), (103, y+5)], faint)
    return im


def textures():
    SCALE["round-ended-clay"] = (2.82, 2.86)
    return Atlas(512, {"round-ended-clay": rounded_tiles(), "resurrection": engraving()}, {
        "ivory": (231, 225, 211), "cream": (219, 211, 191), "pale-lime": (239, 233, 220),
        "plinth": (132, 121, 104), "sandstone": (181, 159, 128),
        "granite": (146, 140, 130), "dark-stone": (106, 102, 94),
        "shadow": (31, 26, 22), "oak": (95, 62, 38), "edge-wood": (136, 99, 64),
        "door-wood": (114, 77, 42), "pane": (53, 62, 62), "iron": (48, 47, 45),
        "brass": (177, 130, 62), "gilt": (223, 173, 68), "lead": (113, 120, 122),
        "zinc": (162, 170, 170), "ridge-clay": (157, 73, 49),
    })

def gate(mesh, wall, u):
    bottom = 1.49
    opening = arch(u, bottom, 2.98, 5.57, "round")
    outer = arch(u, bottom - .04, 3.30, 5.79, "round")
    wall.cuts.append(Polygon(outer))
    wall.strip(outer, outer, 0., .078, "cream")
    wall.strip(outer, opening, .078, .116, "pale-lime")
    wall.strip(opening, opening, .116, -.33, "sandstone")
    wall.fill(Polygon(opening), "oak", -.33)
    light = arch(u, 5.39, 2.69, 1.50, "round")
    wall.fill(Polygon(light), "pane", -.30)
    for a in np.linspace(.08, math.pi - .08, 11):
        rod(mesh, (0., .263, 5.4), (1.34*math.cos(a), .263, 5.43 + 1.47*math.sin(a)),
            .023, "edge-wood")
    wall.relief(arch(u, 5.29, 2.94, .16, "square"), -.225, "edge-wood", -.32)
    for sign in (-1, 1):
        cx = u + .706 * sign
        wall.relief(arch(cx, 1.52, 1.36, 3.74, "square"), -.285, "door-wood", -.33)
        for dx in (-.299, .299):
            for low, high in ((1.74, 2.32), (2.51, 4.93)):
                material = "pane" if low > 2. else "oak"
                wall.relief(arch(cx + dx, low, .485, high-low, "square"), -.267, material, -.285)
            for z in np.arange(2.51, 4.94, .484):
                wall.relief(arch(cx + dx, z, .524, .036, "square"), -.235, "edge-wood", -.285)
        for dx in [-.611, 0., .611]:
            wall.relief(arch(cx + dx, 1.56, .059, 3.68, "square"), -.218, "edge-wood", -.285)
        for z in (2.11, 4.52):
            wall.relief(arch(cx + .325*sign, z, .68, .067, "square"), -.185, "iron", -.285)
        wall.relief(arch(u + .158 * sign, 2.36, .087, .233, "square"), -.172, "brass", -.285)
        rod(mesh, (sign*.158, .121, 2.51), (sign*.32, .121, 2.51), .033, "brass")
        rod(mesh, (sign*.158, .179, 2.51), (sign*.158, .121, 2.51), .033, "brass")
    band(mesh, 0, -.076, 3.36, 1.01, -.43, 1.93, "granite")


def facade(mesh):
    # The shoulders recede on both sides before curving up to the cross.
    half = [(3.68, 8.28), (3.85, 8.46), (3.85, 8.69), (3.55, 8.79), (3.19, 9.16),
            (2.93, 9.62), (2.68, 9.93), (2.31, 10.1), (2.04, 10.12), (1.79, 10.03),
            (1.6, 10.05), (1.33, 10.54), (1.08, 11.02), (.82, 11.38), (.41, 11.69)]
    crest = [(-x, z) for x, z in half] + [(0., 11.77)] + half[::-1]
    wall = plane_at(mesh, (0., 0.), (1., 0.), WIDTH, -3.1, 11.8)
    u = WIDTH / 2
    border = Polygon([(-u, -3.1), (u, -3.1), (u, 8.12), *crest[::-1], (-u, 8.12)])
    wall.shape = translate(border, xoff=u)
    gate(mesh, wall, u)
    wall.bands.append((-3.1, 1.28, "plinth"))
    art = box(u-3.39, 1.52, u+3.39, 11.73).intersection(wall.shape).difference(wall.cuts[0])
    wall.cuts.append(art)
    wall.fill(art, "resurrection", 0., (u-3.39, 1.52, 6.78, 10.21))
    wall.finish("ivory")
    back = plane_at(mesh, (0., .39), (-1., 0.), WIDTH, 8.12, 11.77)
    back.fill(wall.shape.intersection(box(-1, 8.12, WIDTH+1, 12.)), "cream")
    for (x,z), (a,b) in zip(crest, crest[1:]):
        mesh.face([(x,-.12,z), (a,-.12,b), (a,.53,b), (x,.53,z)], "zinc")
        mesh.face([(x,0.,z-.139), (a,0.,b-.139), (a,0.,b), (x,0.,z)], "pale-lime")
        rod(mesh, (x,-.077,z-.085), (a,-.077,b-.085), .092, "pale-lime", 8)
        rod(mesh, (x,-.106,z+.007), (a,-.106,b+.007), .043, "lead", 6)
    for x in (-u,u):
        band(mesh,x,.18,.217,.51,1.21,7.23,"cream")
    cross(mesh, 0, .173, 11.77, .88)


def cross(mesh, x, y, z, height):
    lathe(mesh, x, y, [(z-.09,.06),(z+.08,.133),(z+.21,.066)], "gilt", 10)
    rod(mesh, (x,y,z+.08), (x,y,z+height), .038, "gilt")
    rod(mesh, (x-.24,y,z+.68*height), (x+.24,y,z+.68*height), .034, "gilt")


def nave(mesh):
    for i, (a,b) in enumerate(zip(BODY, np.roll(BODY,-1,axis=0))):
        if i == 0:
            continue
        w = np.linalg.norm(b-a)
        wall = plane_at(mesh, (a+b)/2, (b-a)/w, w, -3.1, EAVE)
        wall.bands.append((-3.1,1.28,"plinth"))
        wall.finish("ivory")
        for z,h,d,key in [(1.26,.111,.084,"sandstone"),(7.27,.11,.07,"cream"),
                          (7.38,.159,.124,"ivory"),(7.539,.18,.21,"pale-lime")]:
            wall.ledge(w/2,z,w+.14,h,d,key)
    # Pitched nave and three hips under the rear spire.
    peak = (0.,4.11,10.73)
    ridge = (0.,.26,10.73)
    for i in range(1,len(BODY)):
        a,b = BODY[i], BODY[(i+1) % len(BODY)]
        points = [(*a,7.70),(*b,7.70),peak]
        if i == 1:
            points.append(ridge)
        elif i == 5:
            points.insert(2,ridge)
        Plane(mesh,np.array(points)).finish("round-ended-clay")
        if i > 1:
            rod(mesh,(*a,7.74),peak,.093,"ridge-clay")
    rod(mesh, ridge, peak, .112, "ridge-clay", 8)
    x,y = 0.,4.92
    band(mesh,x,y,1.63,1.61,9.03,2.34,"cream")
    band(mesh,x,y,1.76,1.74,11.37,.132,"lead")
    lathe(mesh,x,y,[(11.47,.85),(11.69,.67),(11.86,.655)],"zinc",8,math.pi/8)
    for a in np.arange(8)*TAU/8:
        lathe(mesh,x+.536*math.cos(a),y+.536*math.sin(a),
              [(11.85,.106),(12.04,.071),(12.81,.071),(12.93,.107)],"pale-lime",6)
    lathe(mesh,x,y,[(12.14,.28),(12.24,.21),(12.57,.156),(12.67,.053),(12.94,.035)],"brass",8)
    lathe(mesh,x,y,[(12.91,.735),(13.06,.573),(13.37,.48),(13.66,.25),(14.01,.058)],"zinc",8)
    mesh.face([(x+.735*math.cos(a),y+.735*math.sin(a),12.91) for a in -np.arange(8)*TAU/8],"lead")
    cross(mesh,x,y,14.,1.02)

def stairs(mesh):
    # The packed ground already rises at the stair. Each rise follows the
    # centreline samples instead of placing a second staircase on top.
    for i in range(10):
        y = -.51 - i * .388
        bottom = -.44
        z = 1.49 - i * .145
        band(mesh, 0, y, 3.80, .394, bottom, z - bottom, "granite")
        band(mesh, 0, y - .18, 3.82, .061, z - .061, .061, "sandstone")
    for sign in (-1,1):
        for i in range(2):
            band(mesh, sign*1.916, -.48 - 3.62*i, .27, .32,
                 -.63, 2.67 - i*1.38, "dark-stone")
        rod(mesh, (sign*1.916, -.48, 2.04), (sign*1.916, -4.10, .66),
            .145, "sandstone", 8)
        # Curving side walls enclose a small landing.
        pts = [(sign*x,y) for x,y in [(3.46,.0),(4.15,-.34),(4.64,-.93),
                                        (4.91,-1.62),(4.98,-2.62)]]
        for a,b in zip(pts,pts[1:]):
            a,b = np.array(a),np.array(b)
            d = (b-a)/np.linalg.norm(b-a)
            right = np.array([-d[1],d[0]])
            for z,h,w,mat in [(-2.01,2.77,.165,"cream"),(.76,.165,.238,"sandstone")]:
                ring=[a-right*w,b-right*w,b+right*w,a+right*w]
                for v,t in zip(ring,ring[1:]+ring[:1]):
                    mesh.face([(*v,z),(*t,z),(*t,z+h),(*v,z+h)],mat)
                mesh.face([(*v,z+h) for v in ring],mat)
    x,y = -2.72,-.74
    lathe(mesh,x,y,[(-1.32,.31),(.68,.34),(.85,.43),(1.15,.59),
                    (1.39,.72),(1.49,.77)],"sandstone",12)
    # A hollow octagonal preaching pulpit with an open back.
    for a in np.arange(8)*TAU/8:
        if math.sin(a+.39)>.9:
            continue
        def at(t,r,z):
            return x+r*math.cos(t),y+r*math.sin(t),z
        b = a+TAU/8
        for r,z,h,mat in [(.695,1.48,.826,"pale-lime"),(.76,2.306,.137,"sandstone")]:
            mesh.face([at(a,r,z),at(b,r,z),at(b,r,z+h),at(a,r,z+h)],mat)
            mesh.face([at(b,r-.106,z),at(a,r-.106,z),at(a,r-.106,z+h),at(b,r-.106,z+h)],mat)
            mesh.face([at(a,r,z+h),at(b,r,z+h),at(b,r-.106,z+h),at(a,r-.106,z+h)],mat)
        rod(mesh, at(a,.7,1.48), at(a,.7,2.311),.051,"sandstone")


if __name__ == "__main__":
    atlas = textures()
    mesh = Building(atlas)
    nave(mesh)
    facade(mesh)
    stairs(mesh)
    mesh.save(ROOT / f"public/city-landmarks/{NAME}.glb", "Kaple Kalvárie na Petříně",
              "Survey © IPR Praha, CC BY 4.0. Custom exterior: Streets of Prague.")
    place_native(NAME, atlas, CENTRE, ANGLE, BASE, OUTLINE, padding=.16)
