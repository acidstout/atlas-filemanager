"""Draws res/hyas.ico: a night-blue folder carrying the Hyades, the V-shaped
star cluster named after Hyas's sisters, with Aldebaran glowing at its tip.

Run with Pillow: python res/make_icon.py  (writes res/hyas.ico and a preview).
Every size is drawn on its own (8x oversampled), small ones with fewer stars.
"""
import io
import math
import os
import struct

from PIL import Image, ImageDraw, ImageFilter

SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
SS = 8  # oversampling

# The cluster in 256-unit coordinates: (x, y, radius); the vertex is low, the
# arms open upwards, Aldebaran (last) tops the right arm.
STARS_FULL = [(126, 196, 16), (102, 158, 13), (78, 120, 13), (150, 158, 13), (176, 116, 24)]
STARS_SMALL = [(126, 192, 28), (76, 124, 26), (176, 120, 34)]

BACK = ((42, 64, 138), (24, 34, 86))
FRONT = ((66, 92, 186), (31, 44, 112))
GOLD = (255, 214, 102)
ALDEBARAN = (255, 150, 70)


def gradient(size, top, bottom):
    img = Image.new('RGBA', (size, size))
    d = ImageDraw.Draw(img)
    for y in range(size):
        t = y / (size - 1)
        d.line([(0, y), (size, y)], fill=tuple(int(a + (b - a) * t) for a, b in zip(top, bottom)) + (255,))
    return img


def rounded(d, box, r, fill):
    x0, y0, x1, y1 = box
    d.rectangle([x0 + r, y0, x1 - r, y1], fill=fill)
    d.rectangle([x0, y0 + r, x1, y1 - r], fill=fill)
    for cx, cy in [(x0 + r, y0 + r), (x1 - r, y0 + r), (x0 + r, y1 - r), (x1 - r, y1 - r)]:
        d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=fill)


def star(d, cx, cy, r, fill):
    """Four-pointed sparkle."""
    pts = []
    for i in range(8):
        a = math.pi / 2 * (i // 2) + (math.pi / 4 if i % 2 else 0) - math.pi / 2
        rr = r if i % 2 == 0 else r * 0.34
        pts.append((cx + rr * math.cos(a), cy + rr * math.sin(a)))
    d.polygon(pts, fill=fill)


def draw(size):
    n = size * SS
    k = n / 256.0
    S = lambda v: v * k
    small = size <= 24
    diamonds = size <= 40
    img = Image.new('RGBA', (n, n), (0, 0, 0, 0))

    # Back of the folder with its tab.
    mask = Image.new('L', (n, n), 0)
    md = ImageDraw.Draw(mask)
    rounded(md, (S(14), S(40), S(242), S(226)), S(18), 255)
    rounded(md, (S(14), S(26), S(112), S(70)), S(14), 255)
    img.paste(gradient(n, *BACK), (0, 0), mask)

    # Front flap, slightly lower, lighter.
    mask = Image.new('L', (n, n), 0)
    rounded(ImageDraw.Draw(mask), (S(14), S(74), S(242), S(226)), S(18), 255)
    # Soft shadow of the flap on the back.
    shadow = Image.new('RGBA', (n, n), (0, 0, 0, 0))
    sm = mask.filter(ImageFilter.GaussianBlur(S(6)))
    shadow.putalpha(sm.point(lambda a: a * 0.35))
    img = Image.alpha_composite(img, shadow.transform(img.size, Image.AFFINE, (1, 0, 0, 0, 1, S(4))))
    img.paste(gradient(n, *FRONT), (0, 0), mask)

    # A thin highlight along the flap's top edge.
    if not small:
        hl = Image.new('L', (n, n), 0)
        rounded(ImageDraw.Draw(hl), (S(14), S(74), S(242), S(226)), S(18), 255)
        inner = Image.new('L', (n, n), 0)
        rounded(ImageDraw.Draw(inner), (S(14), S(78), S(242), S(230)), S(18), 255)
        edge = Image.composite(Image.new('L', (n, n), 0), hl, inner)
        glow = Image.new('RGBA', (n, n), (150, 175, 255, 0))
        glow.putalpha(edge.point(lambda a: a * 0.55))
        img = Image.alpha_composite(img, glow)

    stars = STARS_SMALL if size <= 32 else STARS_FULL
    # Glow behind the stars (big sizes only: it muddies small ones).
    if size >= 48:
        g = Image.new('RGBA', (n, n), (0, 0, 0, 0))
        gd = ImageDraw.Draw(g)
        for i, (x, y, r) in enumerate(stars):
            c = ALDEBARAN if i == len(stars) - 1 else GOLD
            gd.ellipse([S(x - r * 1.2), S(y - r * 1.2), S(x + r * 1.2), S(y + r * 1.2)], fill=c + (110,))
        img = Image.alpha_composite(img, g.filter(ImageFilter.GaussianBlur(S(9))))
    d = ImageDraw.Draw(img)
    for i, (x, y, r) in enumerate(stars):
        c = ALDEBARAN if i == len(stars) - 1 else GOLD
        if diamonds:
            # Diamonds stay crisp where sparkles would blur into dots.
            d.polygon([(S(x), S(y - r)), (S(x + r * 0.8), S(y)), (S(x), S(y + r)), (S(x - r * 0.8), S(y))], fill=c)
        else:
            star(d, S(x), S(y), S(r), c)
            d.ellipse([S(x - r * 0.22), S(y - r * 0.22), S(x + r * 0.22), S(y + r * 0.22)], fill=(255, 250, 235))
    return img.resize((size, size), Image.LANCZOS)


def save_ico(images, path):
    blobs = []
    for im in images:
        buf = io.BytesIO()
        im.save(buf, 'PNG')
        blobs.append(buf.getvalue())
    head = struct.pack('<HHH', 0, 1, len(images))
    offset = 6 + 16 * len(images)
    entries = b''
    for im, blob in zip(images, blobs):
        w = im.size[0]
        entries += struct.pack('<BBBBHHII', w % 256, w % 256, 0, 0, 1, 32, len(blob), offset)
        offset += len(blob)
    with open(path, 'wb') as f:
        f.write(head + entries + b''.join(blobs))


if __name__ == '__main__':
    here = os.path.dirname(os.path.abspath(__file__))
    images = [draw(s) for s in SIZES]
    save_ico(images, os.path.join(here, 'hyas.ico'))
    # Preview sheet: every size at 1x, then 16/32/48 enlarged, on light and dark.
    sheet = Image.new('RGBA', (900, 640), (255, 255, 255, 255))
    dark = Image.new('RGBA', (900, 320), (32, 32, 32, 255))
    sheet.paste(dark, (0, 320))
    for row, y0 in ((0, 20), (1, 340)):
        x = 20
        for im in images:
            sheet.alpha_composite(im, (x, y0))
            x += im.size[0] + 16
        x = 20
        for im in images[:1] + images[3:4] + images[5:6]:
            big = im.resize((im.size[0] * 4, im.size[1] * 4), Image.NEAREST)
            sheet.alpha_composite(big, (x, y0 + 100 if row else y0 + 100))
            x += big.size[0] + 24
    sheet.save(os.environ.get('ICON_PREVIEW', os.path.join(here, 'hyas-preview.png')))
