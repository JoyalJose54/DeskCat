"""Procedural pixel-art ginger Persian cat. Renders every animation frame as PNGs."""
import math, os, sys
from PIL import Image, ImageDraw
import numpy as np

W, H = 72, 56          # art pixels per frame
GROUND = 52
S = 3                  # screen pixels per art pixel

COAT = (226, 152, 86)
COAT_D = (196, 118, 58)     # far legs / shade
STRIPE = (178, 98, 44)
LIGHT = (246, 206, 150)
CREAM = (252, 232, 196)
OUTL = (92, 46, 24)
EYE = (238, 168, 44)
EYE_D = (190, 110, 20)
PUPIL = (38, 20, 10)
NOSE = (236, 142, 140)
EAR_IN = (240, 160, 150)
WHITE = (255, 255, 255)

OUTFIT = "none"
OUTFITS = ["none", "santa", "party", "crown", "flower", "sunglasses", "bow", "headphones"]


def accessory(d, cx, cy, r, look=1.0, eyes="open"):
    """Draw the current OUTFIT on a head centred at (cx, cy) facing right."""
    o = OUTFIT
    R = lambda v: int(round(v))
    if o == "santa":
        base_l, base_r = (cx - r * 0.95, cy - r * 0.55), (cx + r * 0.75, cy - r * 0.8)
        tip = (cx - r * 1.45, cy - r * 1.75)
        d.polygon([(R(base_l[0]), R(base_l[1])), (R(base_r[0]), R(base_r[1])), (R(cx + r * 0.1), R(cy - r * 1.45)),
                   (R(tip[0]), R(tip[1]))], fill=(214, 40, 48))
        d.line((R(cx - r * 0.3), R(cy - r * 1.2), R(cx + r * 0.4), R(cy - r * 0.95)), fill=(170, 20, 30))
        for k in range(8):
            t = k / 7
            ell(d, base_l[0] + (base_r[0] - base_l[0]) * t, base_l[1] + (base_r[1] - base_l[1]) * t, 1.8, 1.6, WHITE)
        ell(d, tip[0], tip[1], 2.2, 2.2, WHITE)
    elif o == "party":
        bx, by = cx + 1, cy - r * 0.85
        tip = (cx + 2.5, cy - r * 2.05)
        d.polygon([(R(bx - 4.5), R(by + 1)), (R(bx + 4.5), R(by)), (R(tip[0]), R(tip[1]))], fill=(80, 170, 240))
        for k, col in ((0.3, (250, 220, 60)), (0.6, (240, 90, 160))):
            y = by - (by - tip[1]) * k
            w = 4.5 * (1 - k)
            d.line((R(bx - w + k * 1.5), R(y), R(bx + w + k * 1.5), R(y - 0.5)), fill=col)
        ell(d, tip[0], tip[1], 1.8, 1.8, (250, 220, 60))
        d.line((R(cx - r * 0.7), R(cy - r * 0.2), R(bx - 4), R(by + 1)), fill=(250, 250, 250))
    elif o == "crown":
        y0 = cy - r * 0.75
        xs = [cx - r * 0.75 + i * r * 0.375 for i in range(5)]
        pts = [(R(xs[0]), R(y0))]
        for i, x in enumerate(xs):
            pts.append((R(x), R(y0 - (5 if i % 2 == 0 else 2.5))))
        pts += [(R(xs[-1]), R(y0)), ]
        d.polygon(pts, fill=(250, 200, 40))
        d.line((R(xs[0]), R(y0), R(xs[-1]), R(y0)), fill=(200, 140, 20))
        for i, x in enumerate(xs):
            if i % 2 == 0:
                d.point((R(x), R(y0 - 5)), fill=(230, 40, 80))
        d.point((R(cx), R(y0 - 1.5)), fill=(60, 140, 240))
    elif o == "flower":
        fx, fy = cx - r * 0.75, cy - r * 0.75
        for k in range(5):
            a = k / 5 * 2 * math.pi
            ell(d, fx + math.cos(a) * 2.2, fy + math.sin(a) * 2.2, 1.6, 1.6, (255, 130, 180))
        ell(d, fx, fy, 1.3, 1.3, (255, 220, 70))
        d.line((R(fx + 2), R(fy + 3), R(fx + 4), R(fy + 5)), fill=(80, 160, 70))
    elif o == "sunglasses":
        ex1, ex2 = cx - 3.5 + look * 2, cx + 4.0 + look * 2
        ey = cy - 0.5
        for ex in (ex1, ex2):
            d.rectangle((R(ex - 2.5), R(ey - 1.8), R(ex + 2.5), R(ey + 1.8)), fill=(25, 25, 35))
            d.point((R(ex - 1.5), R(ey - 1)), fill=(150, 170, 220))
        d.line((R(ex1 + 2.5), R(ey - 1), R(ex2 - 2.5), R(ey - 1)), fill=(25, 25, 35))
        d.line((R(ex1 - 2.5), R(ey - 1), R(cx - r * 0.95), R(ey - 2)), fill=(25, 25, 35))
    elif o == "bow":
        bx, by = cx + r * 0.5, cy - r * 0.9
        d.polygon([(R(bx), R(by)), (R(bx - 4), R(by - 3)), (R(bx - 4), R(by + 2))], fill=(240, 80, 140))
        d.polygon([(R(bx), R(by)), (R(bx + 4), R(by - 3)), (R(bx + 4), R(by + 2))], fill=(240, 80, 140))
        ell(d, bx, by, 1.2, 1.2, (255, 170, 200))
    elif o == "headphones":
        d.arc((R(cx - r * 1.05), R(cy - r * 1.35), R(cx + r * 1.05), R(cy + r * 0.5)), 190, 350,
              fill=(40, 40, 50), width=2)
        for ex in (cx - r * 0.95, cx + r * 0.95):
            d.rectangle((R(ex - 1.8), R(cy - 2.5), R(ex + 1.8), R(cy + 2.5)), fill=(40, 40, 50))
            d.point((R(ex), R(cy)), fill=(60, 220, 230))



def ell(d, cx, cy, rx, ry, col):
    d.ellipse((round(cx - rx), round(cy - ry), round(cx + rx), round(cy + ry)), fill=col)


def limb(d, x0, y0, ang, length, width, col, paw=CREAM):
    """Leg from hip (x0,y0) pointing at angle (deg, 0 = straight down, + = forward)."""
    a = math.radians(ang)
    x1 = x0 + math.sin(a) * length
    y1 = y0 + math.cos(a) * length
    steps = max(2, int(length))
    for i in range(steps + 1):
        t = i / steps
        x = x0 + (x1 - x0) * t; y = y0 + (y1 - y0) * t
        r = width / 2 * (1.0 - 0.15 * t)
        ell(d, x, y, r, r, col)
    ell(d, x1 + 0.5, y1, width / 2 + 0.3, width / 2 - 0.3, paw)
    return x1, y1


def tail(d, pts, col, tip=LIGHT, w0=4.5, w1=3.2):
    n = len(pts)
    for i, (x, y) in enumerate(pts):
        t = i / (n - 1)
        r = w0 * (1 - t) + w1 * t
        ell(d, x, y, r, r * 0.95, tip if t > 0.85 else col)


def bezier(p0, p1, p2, n=14):
    out = []
    for i in range(n):
        t = i / (n - 1)
        x = (1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * p1[0] + t ** 2 * p2[0]
        y = (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * p1[1] + t ** 2 * p2[1]
        out.append((x, y))
    return out


def fluffy_body(d, cx, cy, rx, ry, ang=0):
    a = math.radians(ang)
    ca, sa = math.cos(a), math.sin(a)
    ell(d, cx, cy, rx, ry, COAT)
    # fluff bumps around the outline (fixed positions relative to body)
    for k in range(14):
        th = k / 14 * 2 * math.pi
        if 0.15 * math.pi < th < 0.85 * math.pi:   # skip underside
            continue
        px, py = math.cos(th) * rx * 0.92, math.sin(th) * ry * 0.92
        X = cx + px * ca - py * sa; Y = cy + px * sa + py * ca
        ell(d, X, Y, 2.6, 2.2, COAT)
    # back stripes
    for k in (-0.45, -0.1, 0.25):
        px, py = rx * k, -ry * 0.75
        X = cx + px * ca - py * sa; Y = cy + px * sa + py * ca
        d.line((round(X), round(Y), round(X - 1), round(Y + 3)), fill=STRIPE)


def head(d, cx, cy, r=9.5, look=1.0, eyes="open", ear=0, mouth=False):
    """Round Persian head, 3/4 view facing right. look shifts the face a bit (+right)."""
    # ears
    for ex, sgn in ((cx - r * 0.55, -1), (cx + r * 0.35, 1)):
        tip_y = cy - r * 1.25 - (ear if sgn > 0 else 0)
        d.polygon([(round(ex - 3.5), round(cy - r * 0.55)), (round(ex + 3.5), round(cy - r * 0.65)),
                   (round(ex + sgn * 0.5), round(tip_y))], fill=COAT)
        d.polygon([(round(ex - 1.5), round(cy - r * 0.65)), (round(ex + 1.5), round(cy - r * 0.7)),
                   (round(ex + sgn * 0.5), round(tip_y + 2.5))], fill=EAR_IN)
    ell(d, cx, cy, r + 0.5, r, COAT)
    # cheek fluff
    ell(d, cx - r * 0.55, cy + r * 0.45, r * 0.55, r * 0.45, LIGHT)
    ell(d, cx + r * 0.45, cy + r * 0.5, r * 0.6, r * 0.45, LIGHT)
    for k in range(-3, 4):
        ell(d, cx + k * r * 0.28, cy + r * 0.9, 1.6, 1.4, LIGHT)
    # forehead stripes (tabby "M")
    fx = cx + look * 1.5
    for dx in (-2, 1):
        d.line((round(fx + dx), round(cy - r * 0.8), round(fx + dx), round(cy - r * 0.55)), fill=STRIPE)
    # face
    ex1, ex2 = cx - 3.5 + look * 2, cx + 4.0 + look * 2
    ey = cy - 0.5
    for i, ex in enumerate((ex1, ex2)):
        if eyes == "closed":
            d.line((round(ex - 1.5), round(ey + 1), round(ex + 1.5), round(ey + 1)), fill=OUTL)
            d.point((round(ex - 2), round(ey)), fill=OUTL); d.point((round(ex + 2), round(ey)), fill=OUTL)
        elif eyes == "happy":
            d.line((round(ex - 1.5), round(ey + 1), round(ex), round(ey - 0.5)), fill=OUTL)
            d.line((round(ex), round(ey - 0.5), round(ex + 1.5), round(ey + 1)), fill=OUTL)
        else:
            rr = 2.0 if eyes == "open" else 1.3
            ell(d, ex, ey, rr, rr if eyes == "open" else 1.0, OUTL)
            ell(d, ex, ey, rr - 0.6, (rr - 0.6) if eyes == "open" else 0.5, EYE)
            if eyes == "open":
                d.line((round(ex + look * 0.5), round(ey - 1), round(ex + look * 0.5), round(ey + 1)), fill=PUPIL)
                d.point((round(ex - 1), round(ey - 1)), fill=WHITE)
    nx, ny = cx + 0.5 + look * 2.2, cy + 2.5
    d.point((round(nx), round(ny)), fill=NOSE); d.point((round(nx + 1), round(ny)), fill=NOSE)
    d.point((round(nx), round(ny + 1)), fill=(170, 80, 80))
    if mouth:
        d.line((round(nx - 1), round(ny + 2), round(nx + 2), round(ny + 2)), fill=OUTL)
        d.point((round(nx), round(ny + 3)), fill=(200, 70, 80))
    # whiskers
    for dy in (0, 2):
        d.line((round(nx + 3), round(ny + dy), round(nx + 8), round(ny - 1 + dy * 1.5)), fill=(255, 245, 230))
    accessory(d, cx, cy, r, look, eyes)


def finish(img):
    """Add 1px dark outline and return RGBA."""
    a = np.array(img)
    A = a[..., 3] > 0
    P = np.pad(A, 1)
    ring = P[:-2, 1:-1] | P[2:, 1:-1] | P[1:-1, :-2] | P[1:-1, 2:]
    ring &= ~A
    a[ring] = (*OUTL, 255)
    return Image.fromarray(a)


def new():
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    return im, ImageDraw.Draw(im)


# ------------------------------------------------------------------ poses
def standing(phase, gait="walk", bob=0.0, look=1.0, eyes="open", tail_amp=1.0):
    im, d = new()
    run = gait == "run"
    bx, by = (37, GROUND - 19 - bob) if run else (33, GROUND - 20 - bob)
    rx, ry = (16, 8) if run else (15, 9)
    leg_len = 12 if run else 11.5
    amp = 38 if run else 28
    s = math.sin(phase); c = math.cos(phase)
    # leg angles: diagonal pairs for walk, bound for run
    if run:
        fa, fb = 30 + 35 * s, 22 + 35 * math.sin(phase - 0.6)
        ba, bb = -25 - 35 * s, -18 - 35 * math.sin(phase - 0.6)
    else:
        fa, fb = amp * s, -amp * s
        ba, bb = -amp * s, amp * s
    hip_b = (bx - rx * 0.6, by + 3); hip_f = (bx + rx * 0.6, by + 3)
    # tail
    sway = math.sin(phase * 0.5) * 3 * tail_amp
    if run:
        pts = bezier((bx - rx + 2, by - 2), (bx - rx - 7, by - 5 + sway), (bx - rx - 12, by - 13 + sway))
    else:
        pts = bezier((bx - rx + 2, by - 3), (bx - rx - 9, by - 8), (bx - rx - 8 + sway, by - 19))
    tail(d, pts, COAT)
    # far legs
    limb(d, hip_b[0] + 1, hip_b[1], bb, leg_len, 5, COAT_D, LIGHT)
    limb(d, hip_f[0] - 1, hip_f[1], fb, leg_len, 5, COAT_D, LIGHT)
    fluffy_body(d, bx, by, rx, ry, -4 if run else 0)
    ell(d, bx + rx * 0.55, by + 2, 6, 6, LIGHT)        # chest fluff
    # near legs
    limb(d, hip_b[0], hip_b[1] + 1, ba, leg_len, 6, COAT)
    limb(d, hip_f[0], hip_f[1] + 1, fa, leg_len, 6, COAT)
    mx, my = bx + rx * 0.8, by - ry * 0.2
    for k in range(7):
        th = -0.3 + k * 0.45
        ell(d, mx + math.cos(th) * 7, my + math.sin(th) * 6, 3, 2.6, LIGHT if k > 2 else COAT)
    head(d, bx + rx * 0.95, by - ry * 0.9 + (1 if run else 0), look=look, eyes=eyes)
    return finish(im)


def sitting(blink=False, tail_flick=0, look=0.6, happy=False, ear=0, head_dx=0, head_dy=0,
            paw_near=4, paw_far=2):
    im, d = new()
    cx = 34
    # tail wrapped around the front
    pts = bezier((cx - 12, GROUND - 5), (cx - 2, GROUND + 1), (cx + 12 + tail_flick, GROUND - 3 - abs(tail_flick)))
    # haunch + chest
    ell(d, cx - 6, GROUND - 10, 11, 10, COAT)          # haunch
    for k in range(8):
        th = math.pi + k / 7 * math.pi
        ell(d, cx - 6 + math.cos(th) * 10, GROUND - 10 + math.sin(th) * 9, 2.5, 2.2, COAT)
    ell(d, cx + 2, GROUND - 18, 8.5, 12, COAT)         # upright torso
    ell(d, cx + 5, GROUND - 16, 6, 9, LIGHT)            # chest fluff
    ell(d, cx + 5, GROUND - 22, 5, 4, CREAM)
    # front legs
    far_len = 11 if paw_far < 60 else 9
    near_len = 11 if paw_near < 60 else 9
    if paw_far < 60:
        limb(d, cx + 3, GROUND - 14 if paw_far < 60 else GROUND - 20, paw_far, far_len, 5, COAT_D, LIGHT)
    if paw_near < 60:
        limb(d, cx + 7, GROUND - 13, paw_near, near_len, 5.5, COAT)
    tail(d, pts, COAT, w0=4, w1=3.6)
    for k in range(8):
        th = 0.2 + k * 0.4
        ell(d, cx + 4 + head_dx * 0.5 + math.cos(th) * 9, GROUND - 27 + math.sin(th) * 5, 3, 2.6, LIGHT)
    if paw_far >= 60:
        limb(d, cx + 4, GROUND - 22, paw_far, far_len, 5, COAT_D, LIGHT)
    head(d, cx + 4 + head_dx, GROUND - 32 + head_dy, r=10, look=look,
         eyes=("happy" if happy else ("closed" if blink else "open")), ear=ear, mouth=happy)
    if paw_near >= 60:
        limb(d, cx + 8, GROUND - 21, paw_near, near_len, 5.5, COAT)
    return finish(im)


def eating(munch):
    """Crouched over the bowl/fish, head down at the front."""
    im, d = new()
    cx = 30
    pts = bezier((cx - 14, GROUND - 10), (cx - 22, GROUND - 16), (cx - 20, GROUND - 25))
    tail(d, pts, COAT)
    limb(d, cx - 8, GROUND - 9, -10, 7, 5, COAT_D, LIGHT)
    fluffy_body(d, cx, GROUND - 12, 15, 8, 10)
    limb(d, cx + 9, GROUND - 8, 10, 7, 5, COAT_D, LIGHT)
    limb(d, cx - 9, GROUND - 8, 0, 7, 6, COAT)
    limb(d, cx + 11, GROUND - 7, 5, 7, 6, COAT)
    hx, hy = cx + 19, GROUND - 9 + (1 if munch else 0)
    for ex in (hx - 5, hx + 3):
        d.polygon([(ex - 3, hy - 6), (ex + 3, hy - 7), (ex + 1, hy - 12)], fill=COAT)
    ell(d, hx, hy, 9, 8, COAT)
    ell(d, hx + 2, hy + 4, 6, 3.5, LIGHT)
    for ex in (hx - 2, hx + 4):
        d.line((ex - 1, hy + 1, ex + 1, hy + 1), fill=OUTL)
    if munch:
        d.line((hx + 2, hy + 6, hx + 5, hy + 6), fill=(200, 70, 80))
    accessory(d, hx + 1, hy + 1, 8.5, 0.6, "closed")
    return finish(im)


def item_fish():
    im = Image.new("RGBA", (16, 9), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    d.ellipse((3, 1, 12, 7), fill=(120, 170, 220))
    d.polygon([(0, 1), (4, 4), (0, 7)], fill=(90, 140, 200))
    d.line((5, 5, 10, 5), fill=(220, 235, 250))
    d.point((10, 3), fill=(20, 20, 40))
    return finish(im)


def item_parcel():
    im = Image.new("RGBA", (12, 10), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    d.rectangle((1, 2, 10, 8), fill=(240, 240, 250))
    d.line((1, 2, 5, 5), fill=(170, 170, 200)); d.line((10, 2, 6, 5), fill=(170, 170, 200))
    d.rectangle((7, 0, 9, 2), fill=(235, 70, 110))
    return finish(im)


def mouse_frame(step=0, scared=False, sit=False):
    """Little grey mouse facing right."""
    im = Image.new("RGBA", (22, 13), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    G, GD, P = (170, 170, 180), (130, 130, 145), (240, 160, 170)
    # tail
    tw = 1 if step % 2 else -1
    d.line((0, 7 + tw, 3, 8), fill=P); d.line((3, 8, 6, 9), fill=P)
    if sit:
        ell(d, 10, 7, 5, 4.5, G); ell(d, 15, 4.5, 3.5, 3, G)
    else:
        ell(d, 10, 8, 6, 3.5, G); ell(d, 16, 7, 3.5, 2.8, G)
    hx, hy = (15, 4.5) if sit else (16, 7)
    ell(d, hx - 1.5, hy - 3, 1.8, 1.8, GD); d.point((int(hx - 1.5), int(hy - 3)), fill=P)   # ear
    d.point((int(hx + 3.5), int(hy + 0.5)), fill=P)                                         # nose
    d.point((int(hx + 1), int(hy - 0.5)), fill=(20, 20, 20) if not scared else (255, 255, 255))
    if scared:
        d.point((int(hx + 1), int(hy - 1.5)), fill=(20, 20, 20))
    # feet
    if not sit:
        o = 1 if step % 2 else 0
        d.point((7 + o, 11), fill=GD); d.point((13 - o, 11), fill=GD)
    return finish(im)


def item_yarn(rot=0):
    im = Image.new("RGBA", (14, 14), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    ell(d, 7, 7, 6, 6, (220, 80, 120))
    a = rot * math.pi / 4
    for k in (-2, 0, 2):
        x0 = 7 + math.cos(a) * 6; y0 = 7 + math.sin(a) * 6
        d.arc((1 + k, 1 - k * 0.5, 13 + k, 13 - k * 0.5), int(math.degrees(a)) + 20, int(math.degrees(a)) + 160,
              fill=(255, 150, 185))
    d.line((7, 13, 10, 13), fill=(220, 80, 120))
    return finish(im)


def item_box():
    """Front of a cardboard box (the cat sits behind it)."""
    im = Image.new("RGBA", (50, 22), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    BR, BD, TP = (196, 150, 98), (160, 116, 70), (230, 210, 160)
    d.polygon([(1, 5), (8, 0), (14, 5)], fill=BD)                     # left flap
    d.polygon([(35, 5), (42, 0), (48, 5)], fill=BD)                   # right flap
    d.rectangle((2, 5, 47, 21), fill=BR)
    d.line((2, 5, 47, 5), fill=BD)
    d.rectangle((20, 5, 29, 9), fill=TP)                              # tape
    d.line((10, 14, 16, 14), fill=BD); d.line((33, 16, 40, 16), fill=BD)
    return finish(im)


def item_laser():
    im = Image.new("RGBA", (7, 7), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    ell(d, 3, 3, 3, 3, (255, 90, 90)); ell(d, 3, 3, 1.5, 1.5, (255, 0, 0)); d.point((2, 2), fill=(255, 220, 220))
    return im


def item_envelope():
    im = Image.new("RGBA", (12, 9), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    d.rectangle((0, 0, 11, 8), fill=(250, 250, 255))
    d.line((0, 0, 6, 5), fill=(120, 130, 200)); d.line((11, 0, 6, 5), fill=(120, 130, 200))
    return finish(im)


def item_phone():
    im = Image.new("RGBA", (9, 14), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    d.rectangle((0, 0, 8, 13), fill=(40, 40, 55)); d.rectangle((1, 1, 7, 11), fill=(90, 200, 120))
    d.point((4, 12), fill=(200, 200, 200))
    return finish(im)


def item_note():
    im = Image.new("RGBA", (8, 10), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    d.ellipse((0, 6, 4, 9), fill=(110, 90, 230)); d.line((4, 1, 4, 7), fill=(110, 90, 230))
    d.line((4, 1, 7, 2), fill=(110, 90, 230)); d.line((4, 2, 7, 3), fill=(110, 90, 230))
    return im


def loaf(blink=False, look=0.8):
    """Lying down like in his photos (paws tucked, tail around)."""
    im, d = new()
    cx = 33
    pts = bezier((cx - 16, GROUND - 6), (cx - 24, GROUND - 3), (cx - 27, GROUND - 1))
    tail(d, pts, COAT, w0=4.5, w1=4)
    fluffy_body(d, cx - 3, GROUND - 9, 17, 8.5)
    ell(d, cx + 9, GROUND - 7, 7, 6, LIGHT)
    limb(d, cx + 8, GROUND - 4, 90, 7, 5, COAT, LIGHT)    # front paw stretched forward
    limb(d, cx + 5, GROUND - 3, 85, 6, 5, COAT_D, LIGHT)
    head(d, cx + 10, GROUND - 19, r=10, look=look, eyes="closed" if blink else "open")
    return finish(im)


def sleeping(breath=0.0):
    im, d = new()
    cx, cy = 36, GROUND - 9 - breath * 0.6
    fluffy_body(d, cx, cy, 17 + breath * 0.4, 9 + breath * 0.6)
    pts = bezier((cx - 15, cy + 3), (cx - 4, cy + 12), (cx + 14, cy + 6))
    tail(d, pts, COAT, w0=4.5, w1=4)
    # head tucked on the front
    hx, hy = cx + 11, cy - 1
    for ex in (hx - 5, hx + 2):
        d.polygon([(ex - 3, hy - 6), (ex + 3, hy - 7), (ex + 1, hy - 12)], fill=COAT)
    ell(d, hx, hy, 8.5, 7, COAT)
    ell(d, hx + 1, hy + 3, 6, 3.5, LIGHT)
    for ex in (hx - 3, hx + 3):
        d.line((ex - 1, hy, ex + 1, hy + 1), fill=OUTL)
    d.point((hx + 1, hy + 3), fill=NOSE)
    accessory(d, hx, hy, 8, 0.3, "closed")
    return finish(im)


def jumping(t):
    """t: 0 crouch, 1 stretched in air, 2 landing."""
    im, d = new()
    if t == 0:
        return standing(0.3, bob=-3, eyes="open")
    if t == 1:
        bx, by = 33, GROUND - 22
        pts = bezier((bx - 14, by), (bx - 24, by + 2), (bx - 30, by - 4))
        tail(d, pts, COAT)
        limb(d, bx - 10, by + 3, -70, 10, 5, COAT_D, LIGHT)
        limb(d, bx + 10, by + 1, 70, 10, 5, COAT_D, LIGHT)
        fluffy_body(d, bx, by, 18, 7.5, -12)
        ell(d, bx + 10, by, 5, 5, LIGHT)
        limb(d, bx - 11, by + 4, -60, 10, 6, COAT)
        limb(d, bx + 11, by + 2, 80, 10, 6, COAT)
        head(d, bx + 17, by - 9, look=1.3)
        return finish(im)
    return standing(1.2, bob=-2)


def stretch():
    im, d = new()
    bx = 32
    pts = bezier((bx - 12, GROUND - 22), (bx - 16, GROUND - 32), (bx - 10, GROUND - 40))
    tail(d, pts, COAT)
    limb(d, bx - 9, GROUND - 18, -5, 13, 5, COAT_D, LIGHT)
    fluffy_body(d, bx, GROUND - 15, 15, 7.5, 22)
    limb(d, bx + 8, GROUND - 8, 80, 12, 5, COAT_D, LIGHT)
    limb(d, bx - 10, GROUND - 17, 0, 13, 6, COAT)
    limb(d, bx + 9, GROUND - 7, 85, 13, 6, COAT)
    head(d, bx + 17, GROUND - 13, r=9, look=1.0, eyes="closed", mouth=True)
    return finish(im)


def hanging(k):
    """Being picked up: body hangs, legs dangle."""
    im, d = new()
    cx = 36
    sw = math.sin(k) * 10
    pts = bezier((cx, GROUND - 14), (cx + sw * 0.3, GROUND - 4), (cx + sw, GROUND + 2))
    limb(d, cx - 4, GROUND - 14, sw * 0.6, 9, 5, COAT_D, LIGHT)
    tail(d, pts, COAT, w0=4, w1=3.5)
    ell(d, cx, GROUND - 22, 9, 13, COAT)
    ell(d, cx + 1, GROUND - 22, 5.5, 9, LIGHT)
    limb(d, cx + 4, GROUND - 14, sw * 0.6, 9, 6, COAT)
    limb(d, cx - 6, GROUND - 30, -20 + sw * 0.3, 8, 5, COAT)
    limb(d, cx + 6, GROUND - 30, 20 + sw * 0.3, 8, 5, COAT)
    head(d, cx + 1, GROUND - 38, r=10, look=0.2, eyes="open")
    return finish(im)


# ------------------------------------------------------------------ export
def make_anims():
    anims = {}
    anims["walk"] = [standing(i / 8 * 2 * math.pi, "walk", bob=abs(math.sin(i / 8 * 2 * math.pi)) * 1)
                     for i in range(8)]
    anims["run"] = [standing(i / 6 * 2 * math.pi, "run", bob=abs(math.sin(i / 6 * 2 * math.pi)) * 2.5)
                    for i in range(6)]
    anims["sit"] = [sitting(), sitting(), sitting(), sitting(blink=True), sitting(tail_flick=2),
                    sitting(tail_flick=4), sitting(tail_flick=2), sitting()]
    anims["happy"] = [sitting(happy=True), sitting(happy=True, ear=1)]
    anims["loaf"] = [loaf(), loaf(), loaf(), loaf(blink=True)]
    anims["sleep"] = [sleeping(0), sleeping(0.5), sleeping(1), sleeping(0.5)]
    anims["jump"] = [jumping(0), jumping(1), jumping(2)]
    anims["stretch"] = [stretch()]
    anims["hang"] = [hanging(i / 6 * 2 * math.pi) for i in range(6)]
    anims["eat"] = [eating(0), eating(1)]
    anims["dance"] = [sitting(head_dx=-2, head_dy=1, paw_near=120, look=0.2, happy=True),
                      sitting(head_dx=0, head_dy=-1, look=0.6, happy=True),
                      sitting(head_dx=2, head_dy=1, paw_near=95, look=1.0, happy=True),
                      sitting(head_dx=0, head_dy=-1, look=0.6, happy=True, ear=1)]
    anims["swat"] = [sitting(paw_near=75, look=1.2), sitting(paw_near=125, look=1.2)]
    anims["sulk"] = [loaf(blink=True), loaf(blink=True)]
    return anims


def save_anims(anims, od, sc):
    os.makedirs(od, exist_ok=True)
    for name, frames in anims.items():
        for i, f in enumerate(frames):
            big = f.resize((W * sc, H * sc), Image.NEAREST)
            big.save(f"{od}/{name}_{i}.png")
            big.transpose(Image.FLIP_LEFT_RIGHT).save(f"{od}/{name}_{i}_l.png")


def export(out_dir, scales=(2, 3, 4), outfits=None):
    global OUTFIT
    os.makedirs(out_dir, exist_ok=True)
    first = None
    for o in (outfits or OUTFITS):
        OUTFIT = o
        anims = make_anims()
        first = first or anims
        for sc in scales:
            od = f"{out_dir}/x{sc}" if o == "none" else f"{out_dir}/outfits/{o}/x{sc}"
            save_anims(anims, od, sc)
    OUTFIT = "none"
    items = {"fish": item_fish(), "parcel": item_parcel(), "note": item_note(), "box": item_box(),
             "laser": item_laser(), "envelope": item_envelope(), "phone": item_phone()}
    for k in range(4):
        items[f"yarn_{k}"] = item_yarn(k)
    for k, (st, sc_, sit) in enumerate(((0, False, False), (1, False, False), (0, True, False), (0, False, True))):
        items[f"mouse_{k}"] = mouse_frame(st, sc_, sit)
    for sc in scales:
        os.makedirs(f"{out_dir}/x{sc}", exist_ok=True)
        for n, im in items.items():
            big = im.resize((im.width * sc, im.height * sc), Image.NEAREST)
            big.save(f"{out_dir}/x{sc}/{n}.png")
            if n.startswith("mouse_"):
                big.transpose(Image.FLIP_LEFT_RIGHT).save(f"{out_dir}/x{sc}/{n}_l.png")
    return first


if __name__ == "__main__":
    anims = export(sys.argv[1] if len(sys.argv) > 1 else "sprites")
    rows = list(anims.items())
    sheet = Image.new("RGBA", (W * 8 * 2, H * len(rows) * 2), (70, 70, 200, 255))
    for r, (name, frames) in enumerate(rows):
        for i, f in enumerate(frames[:8]):
            sheet.alpha_composite(f.resize((W * 2, H * 2), Image.NEAREST), (i * W * 2, r * H * 2))
    sheet.save("cat_sheet.png")
