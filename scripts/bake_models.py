"""Models and paints models.bin (lightrender's LSPR layout), all of it our own.

Run by scripts/bake-models.sh as

    blender -b -P bake_models.py -- models.bin

Metres, Y up. The boat's bow and a fish's nose are toward +Z. The rod's
parts and the hands share one frame: the rod runs along +Y through the
origin, where the upper hand holds it, and the wrists are toward +Z.
"""

import struct
import sys
import zlib
from pathlib import Path

import bpy
import numpy as np
from mathutils.bvhtree import BVHTree

SIDE = 512
PLAIN, FABRIC, METAL, STONE = 0, 9, 10, 14
FLOOR, STRIPS, PLANKS, SKIN, MACKEREL, BASS, MAHI, TUNA, ISLAND = range(9)
WHITE, NAVY, ANTIFOUL, VARNISH, STEEL, ROPE, CORK, FOAM = range(8)
# Where a spinning reel's crank turns, in the reel's frame.
CRANK = (0.026, -0.097, -0.078)

rng = np.random.default_rng(7)


# --- pictures -----------------------------------------------------------


def noise(u, v, nu, nv, seed):
    """Smooth value noise over the unit square, repeating at its edges."""
    grid = np.random.default_rng(seed).random((nv, nu))
    x, y = np.asarray(u) * nu, np.asarray(v) * nv
    i, j = np.floor(x).astype(int), np.floor(y).astype(int)
    fx, fy = x - i, y - j
    fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
    at = lambda a, b: grid[(j + b) % nv, (i + a) % nu]
    top = at(0, 0) * (1 - fx) + at(1, 0) * fx
    low = at(0, 1) * (1 - fx) + at(1, 1) * fx
    return top * (1 - fy) + low * fy


def fbm(u, v, nu, nv, seed, octaves=4):
    out, gain, total = 0, 1.0, 0
    for k in range(octaves):
        out = out + gain * noise(u, v, nu << k, nv << k, seed + k)
        total += gain
        gain *= 0.5
    return out / total


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def mix(a, b, t):
    t = np.asarray(t)[..., None]
    return np.asarray(a, float) * (1 - t) + np.asarray(b, float) * t


def square(n=SIDE):
    c = (np.arange(n) + 0.5) / n
    return np.meshgrid(c, c)


def grain(u, v, seed, along=2):
    """Wood's figure, running along v: 0 dark late wood to 1."""
    warp = fbm(u, v, 3, along, seed) * 0.35
    rings = 0.5 + 0.5 * np.sin((u + warp) * 2 * np.pi * 9)
    fibre = fbm(u, v, 96, 3, seed + 20, 3)
    pores = step(0.62, 0.8, noise(u, v, 170, 10, seed + 40))
    return np.clip(0.35 + 0.35 * rings * fbm(u, v, 5, 2, seed + 9) * 1.4 + 0.5 * (fibre - 0.5) - 0.3 * pores, 0, 1)


def floor():
    u, v = square()
    g = grain(u, v, 100)
    c = mix([0.27, 0.205, 0.145], [0.555, 0.455, 0.345], g)
    # Trodden and salted: greyer where it is worn.
    worn = step(0.45, 0.75, fbm(u, v, 4, 3, 130))
    c = mix(c, c.mean(-1, keepdims=True) * [1.07, 1.02, 0.93] + 0.05, worn * 0.65)
    return c * (0.86 + 0.28 * fbm(u, v, 3, 5, 140))[..., None]


def planks():
    """The inside of the hull: old white paint on four planks, along u."""
    u, v = square()
    g = grain(v, u, 200)
    c = np.ones(u.shape + (3,)) * [0.80, 0.785, 0.735] * (0.92 + 0.1 * g)[..., None]
    stain = fbm(u, v, 5, 4, 210)
    c = mix(c, [0.62, 0.575, 0.475], step(0.5, 0.85, stain) * 0.55)
    runs = step(0.6, 0.85, fbm(u, v, 40, 2, 220)) * 0.35
    c = mix(c, [0.55, 0.47, 0.36], runs)
    bare = step(0.69, 0.73, fbm(u, v, 9, 12, 230, 5))
    c = mix(c, mix([0.36, 0.26, 0.17], [0.56, 0.44, 0.31], g), bare)
    seam = np.abs((v * 4) % 1 - 0.5) * 2
    c *= (1 - 0.72 * step(0.955, 0.985, seam))[..., None]
    # Copper nails where the ribs are, one each side of every seam.
    du = np.abs((u * 5 / 2) % 1 - 0.5) * 2 / 5 * SIDE
    dv = np.minimum(np.abs((v * 4) % 1 - 0.14), np.abs((v * 4) % 1 - 0.86)) / 4 * SIDE
    return mix(c, [0.36, 0.33, 0.27], step(3.4, 2.0, np.hypot(du, dv)) * 0.8)


def strips():
    """Eight finishes, each a band along u, for whatever is long and thin."""
    out = np.zeros((SIDE, SIDE, 3))
    h = SIDE // 8
    u, v = np.meshgrid((np.arange(SIDE) + 0.5) / SIDE, (np.arange(h) + 0.5) / h)
    f = fbm(u, v, 12, 2, 300)
    fine = fbm(u, v, 128, 16, 310, 2)
    dirt = step(0.5, 0.8, f)[..., None]
    white = [0.82, 0.80, 0.74] * (0.93 + 0.1 * fine[..., None]) * (1 - 0.16 * dirt)
    out[WHITE * h : (WHITE + 1) * h] = mix(white, [0.5, 0.4, 0.29], step(0.72, 0.78, fbm(u, v, 20, 3, 320)))
    navy = np.array([0.055, 0.13, 0.19]) * (0.85 + 0.35 * fine[..., None])
    out[NAVY * h : (NAVY + 1) * h] = mix(navy, [0.27, 0.33, 0.36], step(0.7, 0.8, fbm(u, v, 24, 3, 330)) * 0.6)
    out[ANTIFOUL * h : (ANTIFOUL + 1) * h] = np.array([0.36, 0.085, 0.06]) * (0.75 + 0.45 * f[..., None])
    g = grain(v, u, 340, 3)
    varnish = mix([0.21, 0.115, 0.062], [0.475, 0.295, 0.165], g)
    out[VARNISH * h : (VARNISH + 1) * h] = varnish * (0.85 + 0.3 * f[..., None])
    out[STEEL * h : (STEEL + 1) * h] = np.array([0.40, 0.41, 0.42]) * (0.8 + 0.3 * noise(u, v, 4, 64, 350)[..., None])
    lay = 0.5 + 0.5 * np.sin(2 * np.pi * (u * 32 + v * 3))
    rope = mix([0.30, 0.235, 0.15], [0.78, 0.68, 0.50], lay**0.6)
    out[ROPE * h : (ROPE + 1) * h] = rope * (0.75 + 0.4 * fine[..., None])
    pits = step(0.62, 0.74, fbm(u, v, 48, 6, 360, 3))
    out[CORK * h : (CORK + 1) * h] = mix([0.70, 0.52, 0.34], [0.33, 0.21, 0.12], pits) * (0.86 + 0.25 * fine[..., None])
    out[FOAM * h : (FOAM + 1) * h] = np.array([0.055, 0.057, 0.06]) * (0.7 + 0.8 * fine[..., None])
    return out


def palette(rgb):
    """An sRGB picture as 256 colours, split by median cut."""
    img = np.clip(np.round(rgb * 255), 0, 255).astype(np.uint8)
    flat = img.reshape(-1, 3)
    boxes = [flat[rng.permutation(len(flat))[:60000]].astype(np.int32)]
    while len(boxes) < 256:
        spread = [np.ptp(b, axis=0).max() * len(b) ** 0.5 if len(b) > 1 else 0 for b in boxes]
        k = int(np.argmax(spread))
        if spread[k] == 0:
            break
        b = boxes.pop(k)
        b = b[np.argsort(b[:, np.argmax(np.ptp(b, axis=0))], kind="stable")]
        boxes += [b[: len(b) // 2], b[len(b) // 2 :]]
    colours = np.array([b.mean(0) for b in boxes])
    index = np.concatenate(
        [((part[:, None].astype(np.float32) - colours[None]) ** 2).sum(2).argmin(1) for part in np.array_split(flat, 64)]
    ).astype(np.uint8)
    return colours.round().astype(np.uint8), index.reshape(img.shape[:2])


def png(rgb):
    colours, index = palette(rgb)
    raw = b"".join(b"\0" + row.tobytes() for row in index)
    part = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    head = struct.pack(">IIBBBBB", SIDE, SIDE, 8, 3, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + part(b"IHDR", head)
        + part(b"PLTE", colours.tobytes())
        + part(b"IDAT", zlib.compress(raw, 9))
        + part(b"IEND", b"")
    )


# --- shapes -------------------------------------------------------------


def unit(v):
    v = np.asarray(v, float)
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def band(strip, v):
    """Where `v`, 0..1 across, lies in a strip, clear of its neighbours."""
    return (strip + 0.12 + 0.76 * np.asarray(v)) / 8


class Model:
    def __init__(self, name, reach=0.5):
        self.name, self.reach = name, reach
        self.pos, self.normal, self.uv, self.extra, self.tris = [], [], [], [], []
        self.count = 0

    def add(self, pos, normal, uv, tris, layer, material):
        pos = np.asarray(pos, float)
        self.pos.append(pos)
        self.normal.append(unit(normal))
        self.uv.append(np.asarray(uv, float))
        self.extra.append(np.tile([layer, material], (len(pos), 1)))
        self.tris.append(np.asarray(tris, int) + self.count)
        self.count += len(pos)

    def grid(self, p, uv, layer, material=PLAIN, round=False, out=None):
        """A sheet of points (rows, columns, 3). `round` joins its last
        column to its first. Faces away from its middle, or toward `out`."""
        p = np.asarray(p, float)
        n, m = p.shape[:2]
        i = np.arange(n * m).reshape(n, m)
        a, b, c, d = i[:-1, :-1].ravel(), i[:-1, 1:].ravel(), i[1:, 1:].ravel(), i[1:, :-1].ravel()
        tris = np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)])
        flat = p.reshape(-1, 3)
        face = np.cross(flat[tris[:, 1]] - flat[tris[:, 0]], flat[tris[:, 2]] - flat[tris[:, 0]])
        size = np.linalg.norm(face, axis=1)
        tris, face = tris[size > 1e-12], face[size > 1e-12]
        middle = flat[tris].mean(1)
        toward = (middle - p.mean(1)[np.minimum(tris[:, 0] // m, n - 1)]) if out is None else np.asarray(out)
        if (face * toward).sum() < 0:
            tris, face = tris[:, ::-1], -face
        normal = np.zeros_like(flat)
        for k in range(3):
            np.add.at(normal, tris[:, k], face)
        normal = normal.reshape(n, m, 3)
        if round:
            normal[:, 0] = normal[:, -1] = normal[:, 0] + normal[:, -1]
        # A pole: every point of the row is one.
        for r in (0, -1):
            if np.ptp(p[r], axis=0).max() < 1e-9:
                normal[r] = normal[r].sum(0)
        self.add(flat, normal.reshape(-1, 3), np.asarray(uv).reshape(-1, 2), tris, layer, material)

    def fan(self, ring, uv, layer, material, out):
        """A flat cap over `ring`."""
        ring = np.asarray(ring, float)
        n = len(ring)
        tris = np.stack([np.full(n - 2, 0), np.arange(1, n - 1), np.arange(2, n)], 1)
        face = np.cross(ring[1:-1] - ring[0], ring[2:] - ring[0]).sum(0)
        if face @ np.asarray(out, float) < 0:
            tris = tris[:, ::-1]
        self.add(ring, np.tile(out, (n, 1)), np.broadcast_to(uv, (n, 2)), tris, layer, material)

    def sweep(self, path, section, strip, up=(0, 1, 0), material=PLAIN, per=0.5, scale=None, caps=True, layer=STRIPS, turn=0.0):
        """Carries `section`, points (side, up), along `path`."""
        path, section = np.asarray(path, float), np.asarray(section, float)
        along = unit(np.gradient(path, axis=0))
        side = unit(np.cross(np.broadcast_to(up, along.shape), along))
        rise = np.cross(along, side)
        scale = np.ones((len(path), 2)) if scale is None else np.asarray(scale, float).reshape(len(path), -1) * np.ones(2)
        ring = np.concatenate([section, section[:1]])
        p = path[:, None] + side[:, None] * (ring[None, :, :1] * scale[:, None, :1]) + rise[:, None] * (ring[None, :, 1:] * scale[:, None, 1:])
        far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))]) / per
        around = np.abs(np.linspace(-1, 1, len(ring)))
        u = np.repeat((far + turn)[:, None], len(ring), 1)
        v = np.repeat(band(strip, around)[None], len(path), 0)
        self.grid(p, np.stack([u, v], -1), layer, material, round=True)
        if caps:
            for end, sign in ((0, -1), (-1, 1)):
                self.fan(p[end, :-1], (0.3, float(band(strip, 0.5))), layer, material, along[end] * sign)

    def tube(self, path, radius, strip, sides=10, **kw):
        a = np.arange(sides) / sides * 2 * np.pi
        r = np.broadcast_to(radius, (len(path),))
        up = kw.pop("up", (0.13, 0.98, 0.21))
        self.sweep(path, np.stack([np.cos(a), np.sin(a)], 1), strip, up=up, scale=np.repeat(r[:, None], 2, 1), **kw)

    def lathe(self, profile, strip, centre=(0, 0, 0), axis="y", sides=24, material=PLAIN, per=0.2):
        """Turns `profile`, points (radius, along), about an axis."""
        profile = np.asarray(profile, float)
        # Doubled where it turns a corner, so that stays sharp.
        for a, b in self.pieces(profile):
            r, y = profile[a:b, 0], profile[a:b, 1]
            t = np.linspace(0, 2 * np.pi, sides + 1)
            p = np.stack([r[:, None] * np.cos(t), np.repeat(y[:, None], sides + 1, 1), r[:, None] * np.sin(t)], -1)
            run = np.concatenate([[0], np.cumsum(np.hypot(np.diff(r), np.diff(y)))]) / per
            fold = np.abs((np.arange(sides + 1) / sides * 4) % 2 - 1)
            uv = np.stack([np.repeat(run[:, None] + y[0] / per, sides + 1, 1), np.repeat(band(strip, fold)[None], b - a, 0)], -1)
            d = np.array([r[-1] - r[0], y[-1] - y[0]])
            if abs(d[0]) > abs(d[1]) * 3:
                out = np.array([0, np.sign(y.mean() - profile[:, 1].mean() + 1e-9), 0])
            else:
                out = None
            if axis == "x":
                p = p[..., [1, 0, 2]]
                out = None if out is None else out[[1, 0, 2]]
            self.grid(p + centre, uv, STRIPS, material, round=True, out=out)

    @staticmethod
    def pieces(profile):
        d = unit(np.diff(profile, axis=0))
        cuts = [0] + [i + 1 for i in range(len(d) - 1) if d[i] @ d[i + 1] < 0.75] + [len(profile) - 1]
        return [(a, b + 1) for a, b in zip(cuts, cuts[1:])]

    def arrays(self):
        join = lambda parts, kind: np.concatenate(parts).astype(kind)
        return join(self.pos, float), join(self.normal, float), join(self.uv, float), join(self.extra, int), join(self.tris, int)

    def shaded(self, rays=72):
        """How open each point is to the sky and what is round it, 0..1."""
        pos, normal, *_, tris = self.arrays()
        tree = BVHTree.FromPolygons(pos.tolist(), tris.tolist())
        k = np.arange(rays) + 0.5
        up = np.sqrt(1 - k / rays)
        turn = k * np.pi * (1 + 5**0.5)
        flat = np.sqrt(1 - up**2)
        dirs = np.stack([flat * np.cos(turn), flat * np.sin(turn), up], 1)
        helper = np.where(np.abs(normal[:, 1:2]) < 0.9, [[0.0, 1.0, 0.0]], [[1.0, 0.0, 0.0]])
        side = unit(np.cross(helper, normal))
        other = np.cross(normal, side)
        out = np.ones(len(pos))
        for i in range(len(pos)):
            start = (pos[i] + normal[i] * self.reach * 0.006).tolist()
            world = dirs[:, :1] * side[i] + dirs[:, 1:2] * other[i] + dirs[:, 2:] * normal[i]
            shut = 0.0
            for d in world.tolist():
                far = tree.ray_cast(start, d, self.reach)[3]
                if far is not None:
                    shut += 1 - far / self.reach
            out[i] = 1 - shut / rays
        return out

    def packed(self):
        pos, normal, uv, extra, tris = self.arrays()
        assert len(pos) < 65536, self.name
        form = np.dtype([("pos", "<f4", 3), ("normal", "i1", 4), ("uv", "<f4", 2), ("extra", "u1", 4)])
        v = np.zeros(len(pos), form)
        v["pos"], v["uv"] = pos, uv
        v["normal"][:, :3] = np.round(unit(normal) * 127)
        v["extra"][:, 0], v["extra"][:, 2] = extra[:, 0], extra[:, 1]
        v["extra"][:, 1] = np.round(255 * np.clip(0.22 + 0.86 * self.shaded(), 0, 1))
        t = tris.astype("<u2")
        low, high = pos.min(0), pos.max(0)
        print(f"{self.name}: {len(pos)} vertices, {len(t)} triangles, {np.round(low, 3).tolist()} to {np.round(high, 3).tolist()}")
        name = self.name.encode()
        return bytes([len(name)]) + name + struct.pack("<I", len(v)) + v.tobytes() + struct.pack("<I", t.size) + t.tobytes()


def slab(w, h, r=0.006, n=3):
    """A rectangle's outline, `w` by `h`, its corners rounded."""
    out = []
    for cx, cy, a0 in ((1, 1, 0), (-1, 1, 90), (-1, -1, 180), (1, -1, 270)):
        for a in np.radians(a0 + np.linspace(0, 90, n)):
            out.append([cx * (w / 2 - r) + r * np.cos(a), cy * (h / 2 - r) + r * np.sin(a)])
    return np.array(out)


def smooth_path(points, n):
    """A Catmull-Rom curve through `points`."""
    p = np.asarray(points, float)
    p = np.concatenate([[2 * p[0] - p[1]], p, [2 * p[-1] - p[-2]]])
    t = np.linspace(0, len(p) - 3 - 1e-6, n)
    i = t.astype(int)
    f = (t - i)[:, None]
    a, b, c, d = p[i], p[i + 1], p[i + 2], p[i + 3]
    return 0.5 * (2 * b + (c - a) * f + (2 * a - 5 * b + 4 * c - d) * f**2 + (3 * b - a - 3 * c + d) * f**3)


# --- the boat -----------------------------------------------------------

HALF = 2.6
THICK = 0.03
DECK = 1.62


def plan(z):
    s = np.clip(np.asarray(z, float) / HALF, -1, 1)
    return 0.95 * np.maximum(1 - np.maximum(s, 0) ** 2.4 - 0.12 * np.minimum(s, 0) ** 2, 0)


def sheer(z):
    s = np.asarray(z, float) / HALF
    return 0.55 + 0.20 * np.maximum(s, 0) ** 2 + 0.04 * np.minimum(s, 0) ** 2


def half(z, y):
    """The hull's outside half width at `z`, `y` up."""
    w = plan(z)
    s = np.asarray(z, float) / HALF
    top = np.clip(y / sheer(z), 0, 1)
    flare = (0.05 + 0.10 * step(0.2, 0.9, s)) * step(0, 0.35, w) * top**0.8
    vee = 0.38 + 0.35 * step(0.1, 1, s)
    under = np.clip((np.asarray(y) + 0.35) / 0.35, 0, 1) ** vee
    return np.where(np.asarray(y) >= 0, w + flare, w * under)


def rake(z, y):
    """The stem leans forward above the water and is cut away below it."""
    return np.asarray(z) + 0.16 * step(0.55, 1, np.asarray(z) / HALF) * np.asarray(y)


def boat():
    m = Model("boat", 0.55)
    zs = np.concatenate([np.linspace(-HALF, 1.5, 22), HALF - (HALF - 1.5) * np.linspace(1, 0, 18)[1:] ** 1.5])
    for side in (-1, 1):
        # Below the water, then five lapped strakes above it.
        ys = np.array([-0.35, -0.33, -0.28, -0.2, -0.1, -0.03, 0.03])
        Z, Y = np.meshgrid(zs, ys, indexing="ij")
        p = np.stack([side * half(Z, Y), Y, rake(Z, Y)], -1)
        uv = np.stack([Z / 1.5, band(ANTIFOUL, np.tile(np.linspace(0, 1, len(ys)), (len(zs), 1)))], -1)
        m.grid(p, uv, STRIPS, out=(side, -0.3, 0))
        for k in range(5):
            t = np.array([0.0, 0.0, 0.06, 0.55, 1.0])
            lap = np.array([-0.004, 0.012, 0.0125, 0.006, 0.0])
            low, high = 0.03 + (sheer(zs) - 0.03) * k / 5, 0.03 + (sheer(zs) - 0.03) * (k + 1) / 5
            Y = low[:, None] + (high - low)[:, None] * t
            Z = np.repeat(zs[:, None], len(t), 1)
            x = half(Z, Y) + lap * step(0.0, 0.12, plan(Z))
            p = np.stack([side * x, Y, rake(Z, Y)], -1)
            strip = WHITE if k in (0, 4) else NAVY
            uv = np.stack([Z / 1.5 + 0.37 * k, np.repeat(band(strip, t)[None], len(zs), 0)], -1)
            m.grid(p, uv, STRIPS, out=(side, 0, 0))
        # The inside, from the floor up.
        inside = zs[zs < 2.42]
        t = np.linspace(-0.12, 1, 7)
        Z = np.repeat(inside[:, None], len(t), 1)
        Y = 0.05 + (sheer(Z) - 0.05) * t
        x = np.maximum(half(Z, Y) - THICK, 0.002)
        p = np.stack([side * x, Y, rake(Z, Y)], -1)
        m.grid(p, np.stack([Z / 1.05, 1 - Y / 0.62], -1), PLANKS, out=(-side, 0, 0))
        # Ribs, standing off the planking.
        for z in np.arange(-2.31, 2.2, 0.42):
            y = np.linspace(0.0, float(sheer(z)) - 0.02, 6)
            path = np.stack([side * (half(z, y) - THICK - 0.008), y, np.full(6, rake(z, 0.3))], 1)
            m.sweep(path, slab(0.034, 0.026, 0.004, 1), WHITE, up=(-side, 0.0, 0), turn=z)
        # A stringer the seats rest on.
        z = np.linspace(-2.5, 2.0, 26)
        path = np.stack([side * (half(z, 0.33) - THICK - 0.029), np.full(26, 0.33), z], 1)
        m.sweep(path, slab(0.02, 0.055, 0.005), WHITE)
        # The gunwale: a varnished cap, and a rubbing strake outside it.
        top = sheer(zs)
        path = np.stack([side * np.maximum(half(zs, top) - 0.012, 0.0), top + 0.012, rake(zs, top)], 1)
        m.sweep(path, slab(0.078, 0.03, 0.011, 3), VARNISH, per=1.1, scale=np.stack([np.where(plan(zs) < 0.06, 0.8, 1), np.ones(len(zs))], 1))
        low = top - 0.045
        path = np.stack([side * (half(zs, low) + 0.014), low, rake(zs, low)], 1)
        m.sweep(path, slab(0.028, 0.036, 0.012), VARNISH, per=1.1, turn=0.4)
    # The stem, up the front.
    y = np.linspace(-0.3, float(sheer(HALF)) + 0.05, 12)
    path = np.stack([np.zeros(12), y, rake(np.full(12, HALF), y) + 0.008], 1)
    m.sweep(path, slab(0.05, 0.075, 0.012), VARNISH, up=(0, 0, 1), per=1.0)
    # The transom.
    y = np.linspace(-0.35, float(sheer(-HALF)) + 0.03, 14)
    w = half(-HALF, y)
    for z, out in ((-HALF, -1), (-HALF + 0.045, 1)):
        p = np.stack([w[:, None] * np.linspace(-1, 1, 13), np.repeat(y[:, None], 13, 1), np.full((14, 13), z)], -1)
        uv = np.stack([p[..., 0] / 0.9, band(VARNISH, np.repeat(np.abs(np.linspace(-1, 1, 14))[:, None], 13, 1))], -1)
        m.grid(p, uv, STRIPS, out=(0, 0, out))
    x = np.linspace(-0.88, 0.88, 12)
    m.sweep(np.stack([x, np.full(12, 0.605) + 0.02 * (1 - (x / 0.88) ** 2), np.full(12, -HALF + 0.02)], 1), slab(0.085, 0.035, 0.012, 4), VARNISH)

    # The floor: loose boards over a dark bilge.
    z = np.linspace(-2.54, 2.3, 26)
    w = np.maximum(half(z, 0.0) - THICK - 0.012, 0.0)
    p = np.stack([w[:, None] * np.linspace(-1, 1, 7), np.full((26, 7), 0.012), np.repeat(z[:, None], 7, 1)], -1)
    m.grid(p, np.stack([p[..., 0], np.full((26, 7), band(FOAM, 0.5))], -1), STRIPS, FABRIC, out=(0, 1, 0))
    wide = 0.142
    for k in range(-6, 7):
        a, b = k * wide - wide / 2 + 0.0035, k * wide + wide / 2 - 0.0035
        z = np.concatenate([np.linspace(-2.53, 0.8, 9), np.linspace(0.85, 2.32, 20)])
        w = half(z, 0.05) - THICK - 0.018
        lo, hi = np.clip(a, -w, w), np.clip(b, -w, w)
        keep = hi - lo > 0.006
        if keep.sum() < 3:
            continue
        z, lo, hi = z[keep], lo[keep], hi[keep]
        r = np.minimum(0.004, (hi - lo) / 3)
        tilt = 0.0015 * np.sin(k * 2.4)
        cross = [(lo, 0.03), (lo, 0.046), (lo + r, 0.05 + tilt), (hi - r, 0.05 - tilt), (hi, 0.046), (hi, 0.03)]
        p = np.stack([np.stack([x, np.full(len(z), y), z], -1) for x, y in cross], 1)
        u = (p[..., 0] - k * wide) / 0.30 + 0.5 + 0.31 * k
        m.grid(p, np.stack([u, p[..., 2] / 1.25 + 0.43 * k], -1), FLOOR, PLAIN, out=(0, 1, 0))
        # Screws, in pairs, at the bearers.
        for zz in np.arange(-2.0, 2.0, 0.84):
            if np.interp(zz, z, hi - lo) > wide * 0.8:
                for x in (a + 0.03, b - 0.03):
                    ring = np.arange(8) / 8 * 2 * np.pi
                    m.fan(np.stack([x + 0.0055 * np.cos(ring), np.full(8, 0.0516), zz + 0.0055 * np.sin(ring)], 1), (0.2, float(band(STEEL, 0.2))), STRIPS, METAL, (0, 1, 0))

    # Seats: across the stern, and the thwart behind the angler.
    for z, y, deep in ((-0.9, 0.375, 0.27), (-2.32, 0.375, 0.36)):
        for k, off in enumerate((-0.25, 0.25)):
            zz = z + off * deep
            w = float(half(zz, y)) - THICK - 0.004
            x = np.linspace(-w, w, 14)
            m.sweep(np.stack([x, np.full(14, y), np.full(14, zz)], 1), slab(deep / 2 - 0.005, 0.034, 0.008, 4), VARNISH, per=0.9, turn=0.37 * k + z)
    m.sweep([[0, 0.05, -0.9], [0, 0.2, -0.9], [0, 0.36, -0.9]], slab(0.05, 0.05, 0.006), WHITE, up=(0, 0, 1))

    # The foredeck, laid fore and aft, and the beam at its edge.
    lap = 0.092
    for k in range(-8, 9):
        z = np.concatenate([np.linspace(DECK, 2.3, 10), np.linspace(2.33, 2.58, 6)])
        y = sheer(z) - 0.012
        w = np.maximum(half(z, y) - 0.03, 0)
        lo, hi = np.clip(k * lap - lap / 2 + 0.002, -w, w), np.clip(k * lap + lap / 2 - 0.002, -w, w)
        keep = hi - lo > 0.003
        if keep.sum() < 2:
            continue
        crown = lambda x, i: y[i] + 0.035 * (1 - (x / np.maximum(w[i], 0.05)) ** 2) * step(0, 0.3, w[i])
        i = np.where(keep)[0]
        cross = [(lo[i], -0.002), (lo[i] + 0.002, 0), (hi[i] - 0.002, 0), (hi[i], -0.002)]
        p = np.stack([np.stack([x, crown(x, i) + d, rake(z[i], 0.6)], -1) for x, d in cross], 1)
        v = band(VARNISH, np.linspace(0.05, 0.95, 4))
        uv = np.stack([p[..., 2] / 0.9 + 0.29 * k, np.repeat(v[None], len(i), 0)], -1)
        m.grid(p, uv, STRIPS, out=(0, 1, 0))
    z = DECK
    w = float(half(z, sheer(z))) - 0.03
    x = np.linspace(-w, w, 16)
    y = float(sheer(z)) - 0.012 + 0.035 * (1 - (x / w) ** 2)
    zr = float(rake(z, 0.6))
    # Caulking under the boards, then the coaming across their ends.
    zz = np.linspace(DECK, 2.56, 14)
    ww = np.maximum(half(zz, sheer(zz)) - 0.008, 0.001)
    q = np.linspace(-1, 1, 9)
    p = np.stack([ww[:, None] * q, (sheer(zz) - 0.016)[:, None] + 0.035 * (1 - q**2) * step(0, 0.3, ww)[:, None], np.repeat(rake(zz, 0.6)[:, None], 9, 1)], -1)
    m.grid(p, np.stack([p[..., 0], np.full(p.shape[:2], band(FOAM, 0.5))], -1), STRIPS, FABRIC, out=(0, 1, 0))
    m.grid(p - [0, 0.012, 0], np.stack([p[..., 0], np.full(p.shape[:2], band(WHITE, 0.5))], -1), STRIPS, out=(0, -1, 0))
    m.sweep(np.stack([x, y - 0.03, np.full(16, zr - 0.012)], 1), slab(0.026, 0.105, 0.01, 4), VARNISH, per=0.8)
    # A bulkhead under it, set back in the shade.
    yb = np.linspace(0.04, float(sheer(1.9)) - 0.03, 8)
    wb = half(1.9, yb) - THICK
    p = np.stack([wb[:, None] * np.linspace(-1, 1, 9), np.repeat(yb[:, None], 9, 1), np.full((8, 9), float(rake(1.9, 0.3)))], -1)
    m.grid(p, np.stack([p[..., 1] / 1.05 + 0.1, p[..., 0] / 0.62], -1), PLANKS, out=(0, 0, -1))

    def cleat(at, turn):
        """A horned cleat on its base, its horns lying along `turn`."""
        at, along = np.asarray(at, float), np.array([np.sin(turn), 0, np.cos(turn)])
        t = np.linspace(-1, 1, 11)
        horns = at + along * t[:, None] * 0.078 + np.array([0, 1, 0]) * (0.034 + 0.008 * t[:, None] ** 2)
        m.tube(horns, 0.0095 * (1 - 0.45 * np.abs(t) ** 2), STEEL, 10, material=METAL)
        for s in (-0.024, 0.024):
            post = at + along * s
            m.tube([post, post + [0, 0.018, 0], post + [0, 0.034, 0]], [0.012, 0.0085, 0.0095], STEEL, 10, material=METAL)
        m.sweep([at - along * 0.045 + [0, 0.002, 0], at, at + along * 0.045 + [0, 0.002, 0]], slab(0.034, 0.008, 0.003), STEEL, material=METAL)

    deck = lambda z: float(sheer(z)) - 0.012 + 0.035
    cleat((0, deck(2.0) - 0.002, 2.09), 0.0)
    for side in (-1, 1):
        for z in (0.75, -1.75):
            lean = np.arctan2(float(half(z + 0.1, 0.5) - half(z - 0.1, 0.5)), 0.2) * side
            cleat((side * (float(half(z, sheer(z))) - 0.012), float(sheer(z)) + 0.026, z), lean)

    # The bow line: coiled on the floorboards, and up over the deck's edge.
    a = np.linspace(0, 2 * np.pi * 5.6, 130)
    r = 0.165 - 0.0125 * ((a / (2 * np.pi)) % 2.8) + 0.004 * np.sin(a * 2.7)
    lift = 0.061 + 0.021 * np.floor(a / (2 * np.pi) / 2.8) + 0.003 * np.sin(a * 1.7)
    coil = np.stack([0.36 + r * np.cos(a), lift, 1.12 + r * np.sin(a)], 1)
    m.tube(coil, 0.0105, ROPE, 6, per=0.42)
    end = coil[-1]
    line = smooth_path([end, end + [0.02, 0.0, 0.12], [0.33, 0.063, 1.42], [0.16, 0.12, 1.60], [0.09, 0.40, 1.655], [0.07, 0.615, 1.66], [0.05, 0.668, 1.735], [0.03, 0.683, 1.88], [0.017, 0.70, 2.03], [0.0, 0.705, 2.09], [-0.017, 0.70, 2.14]], 44)
    m.tube(line, 0.0105, ROPE, 6, per=0.42)
    a = np.linspace(0, 2 * np.pi * 2.6, 36)
    turns = np.stack([0.023 * np.sin(a), deck(2.0) + 0.017 + 0.0016 * a, 2.09 + 0.045 * np.cos(a)], 1)
    m.tube(turns, 0.0095, ROPE, 6, per=0.42)

    # An oar stowed along each side, resting on the stringer.
    for side in (-1, 1):
        z = np.linspace(-1.5, 1.28, 34)
        x = side * (np.minimum(half(z, 0.36), half(1.3, 0.36)) - THICK - 0.085 - 0.03 * (1.3 - z) / 2.8)
        t = (z + 1.5) / 2.78
        blade = step(0.76, 0.86, t)
        grip = step(0.055, 0.045, t)
        path = np.stack([x, np.full(34, 0.385) + 0.0 * t, z], 1)
        a = np.arange(12) / 12 * 2 * np.pi
        scale = np.stack([0.023 - 0.006 * grip - 0.013 * blade, 0.023 - 0.006 * grip + 0.045 * blade], 1)
        m.sweep(path, np.stack([np.cos(a), np.sin(a)], 1), VARNISH, per=0.8, scale=scale, turn=side * 0.2)
        # The leather it turns on.
        m.tube(path[11:14], 0.0255, CORK, 12, per=0.2)
        # A rowlock in the gunwale.
        g = np.array([side * (float(half(-0.15, 0.55)) - 0.012), float(sheer(-0.15)) + 0.028, -0.15])
        b = np.linspace(-0.25 * np.pi, 1.25 * np.pi, 14)
        horn = np.stack([np.full(14, g[0]), g[1] + 0.075 - 0.04 * np.sin(b), g[2] + 0.04 * np.cos(b)], 1)
        m.tube(horn, 0.0065, STEEL, 8, material=METAL, up=(1, 0.1, 0))
        m.tube([g - [0, 0.004, 0], g + [0, 0.02, 0], g + [0, 0.037, 0]], [0.013, 0.008, 0.008], STEEL, 8, material=METAL)

    # A tackle box, to port.
    c = np.array([-0.42, 0.05, 1.02])
    for y, w, h, strip in ((0.075, 0.36, 0.15, NAVY), (0.166, 0.375, 0.032, NAVY)):
        z = np.linspace(-0.105, 0.105, 4) * (w / 0.36)
        m.sweep(np.stack([np.full(4, c[0]), np.full(4, c[1] + y), c[2] + z], 1), slab(w, h, 0.012, 4), strip, per=1.0)
    m.tube(smooth_path([c + [-0.07, 0.185, 0], c + [-0.06, 0.215, 0], c + [0.06, 0.215, 0], c + [0.07, 0.185, 0]], 14), 0.0065, FOAM, 8, up=(0, 0.1, 1))
    for x in (-0.11, 0.11):
        m.sweep([c + [x, 0.115, -0.112], c + [x, 0.145, -0.114], c + [x, 0.172, -0.114]], slab(0.032, 0.006, 0.002), STEEL, up=(0, 0, -1), material=METAL)
    return m


# --- the rod ------------------------------------------------------------


def rod_handle():
    m = Model("rod-handle", 0.05)
    m.lathe([(0, -0.45), (0.010, -0.45), (0.0165, -0.446), (0.0185, -0.438), (0.0185, -0.420), (0.0165, -0.412)], FOAM, material=FABRIC)
    m.lathe([(0.0165, -0.412), (0.0168, -0.36), (0.0152, -0.30), (0.0140, -0.24), (0.0142, -0.19), (0.0150, -0.155)], CORK)
    m.lathe([(0.0150, -0.155), (0.0162, -0.154), (0.0162, -0.148), (0.0125, -0.146)], STEEL, material=METAL)
    # The seat: threads, the ring that tightens on them, the barrel, the hoods.
    y = np.linspace(-0.146, -0.112, 25)
    m.lathe(np.stack([0.0118 + 0.0005 * np.cos(np.arange(25) * np.pi), y], 1), STEEL, material=METAL, sides=20)
    ring = np.linspace(-0.124, -0.108, 5)
    m.lathe([(0.0122, -0.1245)] + [(0.0156, v) for v in ring] + [(0.0128, -0.1075)], STEEL, material=METAL)
    m.lathe([(0.0128, -0.1075), (0.0148, -0.106), (0.0150, -0.094), (0.0126, -0.090)], STEEL, material=METAL)
    m.lathe([(0.0122, -0.090), (0.0122, -0.034)], FOAM)
    m.lathe([(0.0126, -0.036), (0.0150, -0.033), (0.0148, -0.022), (0.0136, -0.020)], STEEL, material=METAL)
    # The foregrip, under the upper hand, then the winding down to the blank.
    m.lathe([(0.0136, -0.020), (0.0142, -0.010), (0.0138, 0.02), (0.0140, 0.06), (0.0148, 0.095), (0.0140, 0.112), (0.0115, 0.118)], CORK)
    m.lathe([(0.0115, 0.118), (0.0118, 0.119), (0.0118, 0.124), (0.0086, 0.126)], STEEL, material=METAL)
    m.lathe([(0.0086, 0.126), (0.0078, 0.150), (0.0074, 0.182)], NAVY)
    m.lathe([(0.0074, 0.182), (0.0078, 0.183), (0.0078, 0.188), (0.0073, 0.189)], VARNISH, material=METAL)
    m.lathe([(0.0073, 0.189), (0.0066, 0.245), (0.0060, 0.300)], FOAM)
    return m


def reel():
    m = Model("reel", 0.05)
    z = -0.078
    axis = (0, 0, z)
    # The foot, clamped to the seat, and the stem down from it.
    foot = np.linspace(-0.100, -0.026, 11)
    t = np.linspace(-1, 1, 11)
    m.sweep(np.stack([np.zeros(11), foot, np.full(11, -0.0135)], 1), slab(0.013, 0.005, 0.0022), NAVY, up=(0, 0, 1), material=METAL, scale=np.stack([np.ones(11), 1 - 0.6 * t**2], 1))
    stem = smooth_path([[0, -0.066, -0.014], [0, -0.071, -0.030], [0, -0.083, -0.046], [0, -0.095, -0.064]], 14)
    m.sweep(stem, slab(0.011, 0.024, 0.005, 4), NAVY, up=(0, 1, 0), material=METAL, scale=np.linspace(0.8, 1.2, 14))
    # The gearbox: a flattened round body, its tail tapering back.
    ys = np.linspace(-1, 1, 15)
    a = np.linspace(0, 2 * np.pi, 25)
    rr = np.sqrt(np.maximum(1 - np.abs(ys) ** 2.6, 0))
    p = np.stack([0.0165 * rr[:, None] * np.sign(np.cos(a)) * np.abs(np.cos(a)) ** 0.75, -0.099 + 0.027 * np.repeat(ys[:, None], 25, 1), z + 0.024 * rr[:, None] * np.sin(a)], -1)
    m.grid(p, np.stack([np.repeat(a[None] / 6.28, 15, 0), band(NAVY, np.repeat(np.abs(ys)[:, None], 25, 1))], -1), STRIPS, METAL, round=True)
    # Where the crank goes in, both sides.
    for s in (-1, 1):
        m.lathe([(0.0, s * 0.026), (0.0095, s * 0.0255), (0.0115, s * 0.023), (0.0125, s * 0.012)], STEEL, (0, CRANK[1], z), "x", 20, METAL)
    m.lathe([(0.004, -0.137), (0.0085, -0.135), (0.0105, -0.128), (0.0110, -0.118)], FOAM, axis, sides=20)
    # The rotor's cup.
    m.lathe([(0.012, -0.074), (0.022, -0.0725), (0.0262, -0.066), (0.0270, -0.050), (0.0268, -0.040), (0.0245, -0.0395)], NAVY, axis, material=METAL)
    m.lathe([(0.0272, -0.0505), (0.0276, -0.049), (0.0276, -0.046), (0.0271, -0.0445)], STEEL, axis, material=METAL)
    # The spool, line wound on it, and the drag knob.
    m.lathe([(0.0225, -0.040), (0.0238, -0.0385), (0.0238, -0.030), (0.0195, -0.029)], STEEL, axis, material=METAL)
    y = np.linspace(-0.0285, -0.0035, 23)
    m.lathe(np.stack([0.0205 + 0.00035 * np.cos(np.arange(23) * np.pi) + 0.0006 * np.sin(np.linspace(0, np.pi, 23)), y], 1), WHITE, axis)
    m.lathe([(0.0200, -0.003), (0.0234, -0.0022), (0.0238, 0.0), (0.0225, 0.0018), (0.0150, 0.0026)], STEEL, axis, material=METAL)
    m.lathe([(0.0150, 0.0026), (0.0142, 0.0040), (0.0138, 0.0105), (0.0120, 0.0128), (0.0, 0.0132)], NAVY, axis, material=METAL)
    m.sweep([[-0.0125, 0.0135, z], [0, 0.0145, z], [0.0125, 0.0135, z]], slab(0.004, 0.008, 0.0015), STEEL, material=METAL)
    # The bail's arms and wire.
    for s in (-1, 1):
        arm = smooth_path([[s * 0.0265, -0.052, z], [s * 0.0315, -0.038, z], [s * 0.0325, -0.018, z - 0.001], [s * 0.0325, -0.006, z - 0.003]], 12)
        m.sweep(arm, slab(0.011, 0.004, 0.0018), NAVY, up=(s, 0, 0), material=METAL, scale=np.stack([np.linspace(1.5, 0.75, 12), np.ones(12)], 1))
        m.lathe([(0.0, s * 0.0362), (0.0045, s * 0.0358), (0.0052, s * 0.034), (0.0052, s * 0.031)], STEEL, (0, -0.007, z - 0.003), "x", 16, METAL)
    a = np.linspace(0, np.pi, 26)
    wire = np.stack([0.0335 * np.cos(a), -0.007 + 0.017 * np.sin(a), z - 0.003 - 0.034 * np.sin(a)], 1)
    m.tube(wire, 0.0011, STEEL, 8, material=METAL)
    m.lathe([(0.003, 0.0225), (0.0042, 0.0240), (0.0036, 0.0262), (0.0042, 0.0285), (0.003, 0.0300)], STEEL, (0.0, -0.007, z - 0.003), "x", 16, METAL)
    return m


def crank():
    m = Model("reel-crank", 0.03)
    m.lathe([(0.0, 0.0125), (0.0050, 0.0120), (0.0065, 0.0100), (0.0065, 0.0), (0.0045, -0.004)], STEEL, axis="x", sides=20, material=METAL)
    arm = smooth_path([[0.007, 0.0, 0], [0.0085, 0.012, 0], [0.0135, 0.032, 0], [0.0150, 0.050, 0], [0.0150, 0.057, 0]], 18)
    m.sweep(arm, slab(0.0105, 0.0042, 0.0018), NAVY, up=(1, 0, 0), material=METAL, scale=np.stack([np.linspace(1.15, 0.85, 18), np.ones(18)], 1))
    at = (0, 0.053, 0)
    m.lathe([(0.0032, 0.015), (0.0032, 0.022)], STEEL, at, "x", 12, METAL)
    m.lathe([(0.0032, 0.0205), (0.0075, 0.0212), (0.0095, 0.0250), (0.0085, 0.0320), (0.0105, 0.0400), (0.0118, 0.0465), (0.0100, 0.0520), (0.0055, 0.0545), (0.0, 0.0548)], FOAM, at, "x", 24, FABRIC, per=0.1)
    return m


# --- the hands ----------------------------------------------------------


def around(degrees, r, y):
    """Round the handle from the back of the hand, by way of the knuckles."""
    a = np.radians(degrees)
    return np.array([-np.cos(a) * r, y, -np.sin(a) * r])


FINGERS = []
for y0, y1, r, size in ((0.031, 0.0275, 0.0094, 1.0), (0.0105, 0.0095, 0.0098, 1.04), (-0.0100, -0.0085, 0.0093, 1.0), (-0.0290, -0.0245, 0.0082, 0.92)):
    mcp = np.array([-0.0345, y0, -0.004 + 0.006 * abs(y0 - 0.008) / 0.03])
    FINGERS.append((mcp, around(97, 0.0325 * size + 0.0005, (y0 + y1) / 2), around(167, 0.0262, y1), around(222, 0.0228, y1 * 0.98), r))
WRIST = np.array([-0.020, 0.0, 0.086])
THUMB = [np.array([-0.010, 0.024, 0.060]), np.array([0.001, 0.036, 0.0375]), np.array([0.0232, 0.0465, 0.0165]), np.array([0.0262, 0.0535, -0.0105])]


def capsule(p, a, b, ra, rb):
    ab = b - a
    t = np.clip(((p - a) @ ab) / (ab @ ab), 0, 1)
    return np.linalg.norm(p - a - t[..., None] * ab, axis=-1) - (ra + (rb - ra) * t), t


def blend(a, b, k):
    h = np.clip(0.5 + 0.5 * (b - a) / k, 0, 1)
    return b * (1 - h) + a * h - k * h * (1 - h)


def fist(p):
    """Signed distance to the left hand, and whether each point is glove."""
    hand = np.full(p.shape[:-1], 9.0)
    for mcp, pip, dip, tip, r in FINGERS:
        base = WRIST + (mcp - WRIST) * 0.16 + [0, mcp[1] * 0.25, 0]
        d, _ = capsule(p, base, mcp + [0.004, 0, 0.004], 0.0165, r * 1.12)
        hand = blend(hand, d, 0.010)
    palm, _ = capsule(p, np.array([-0.014, -0.026, 0.062]), np.array([-0.004, -0.028, 0.032]), 0.0155, 0.0125)
    hand = blend(hand, palm, 0.012)
    heel, _ = capsule(p, THUMB[0], THUMB[1], 0.0175, 0.0135)
    hand = blend(hand, heel, 0.012)
    digits = np.full(p.shape[:-1], 9.0)
    for mcp, pip, dip, tip, r in FINGERS:
        one, _ = capsule(p, mcp, pip, r * 1.10, r * 1.0)
        # The knuckle stands proud of the back of the hand.
        one = blend(one, np.linalg.norm(p - mcp - [-0.0015, 0, -0.001], axis=-1) - r * 1.13, 0.004)
        two, _ = capsule(p, pip, dip, r * 0.99, r * 0.90)
        three, _ = capsule(p, dip, tip, r * 0.90, r * 0.78)
        one = blend(blend(one, two, 0.0022), three, 0.0022)
        digits = blend(digits, one, 0.0018)
    t1, _ = capsule(p, THUMB[1], THUMB[2], 0.0122, 0.0106)
    t2, _ = capsule(p, THUMB[2], THUMB[3], 0.0108, 0.0088)
    thumb = blend(t1, t2, 0.003)
    whole = blend(blend(hand, digits, 0.005), blend(hand, thumb, 0.008), 0.0015)
    wrist, t = capsule(p, WRIST + [0, 0, -0.012], WRIST + [0.004, 0, 0.034], 0.0265, 0.0320)
    whole = blend(whole, np.maximum(wrist, p[..., 2] - 0.112), 0.010)
    return whole


def covered(p):
    """Metres inside the glove's edge: it ends past each middle joint."""
    edge = np.full(p.shape[:-1], 1.0)
    near = np.full(p.shape[:-1], 9.0)
    for mcp, pip, dip, tip, r in FINGERS:
        d1, t1 = capsule(p, mcp, pip, r, r)
        d2, t2 = capsule(p, pip, dip, r, r)
        d3, t3 = capsule(p, dip, tip, r, r)
        far = np.where(d1 < np.minimum(d2, d3), t1 * 0.044, np.where(d2 < d3, 0.044 + t2 * 0.03, 0.074 + t3 * 0.025))
        d = np.minimum(np.minimum(d1, d2), d3)
        edge = np.where(d < near, 0.033 - far, edge)
        near = np.minimum(near, d)
    d1, t1 = capsule(p, THUMB[1], THUMB[2], 0.011, 0.011)
    d2, t2 = capsule(p, THUMB[2], THUMB[3], 0.010, 0.010)
    d = np.minimum(d1, d2)
    far = np.where(d1 < d2, t1 * 0.031, 0.031 + t2 * 0.028)
    edge = np.where(d < near, 0.024 - far, edge)
    near = np.minimum(near, d)
    body, _ = capsule(p, WRIST, np.array([-0.026, 0.0, 0.010]), 0.026, 0.030)
    return np.where(body < near, np.maximum(edge, 0.012), edge)


def gloved(p):
    """The hand with the glove's thickness on it."""
    over = covered(p)
    d = fist(p) - 0.0016 * step(-0.0007, 0.0007, over)
    # The hem's roll, and the strap round the wrist.
    d -= 0.0007 * np.exp(-(((over - 0.0022) / 0.0012) ** 2))
    d -= 0.0016 * step(0.0155, 0.013, np.abs(p[..., 2] - 0.084))
    # Creases over the knuckles as the glove stretches.
    d += 0.0005 * step(0, 0.004, over) * np.sin(p[..., 2] * 900 + np.sin(p[..., 1] * 260) * 1.6) * step(0.03, 0.07, p[..., 2])
    # The rod itself: nothing gets inside it.
    return np.maximum(d, 0.0135 - np.hypot(p[..., 0], p[..., 2]))


def surface(field, low, high, voxel):
    """The field's zero as a mesh: one point in each cell it crosses."""
    axes = [np.arange(a, b, voxel) for a, b in zip(low, high)]
    grid = np.stack(np.meshgrid(*axes, indexing="ij"), -1)
    f = np.concatenate([field(g) for g in np.array_split(grid, 24)])
    n = np.array(f.shape)
    total, weight = np.zeros(tuple(n - 1) + (3,)), np.zeros(tuple(n - 1))
    corners = np.array([[i, j, k] for i in (0, 1) for j in (0, 1) for k in (0, 1)])
    cut = lambda c: f[tuple(slice(o, o + s - 1) for o, s in zip(c, n))]
    for a in corners:
        for axis in range(3):
            if a[axis]:
                continue
            b = a.copy()
            b[axis] = 1
            fa, fb = cut(a), cut(b)
            hit = (fa < 0) != (fb < 0)
            t = np.where(hit, fa / np.where(hit, fa - fb, 1), 0)
            point = a + (b - a) * t[..., None]
            total += np.where(hit[..., None], point, 0)
            weight += hit
    used = weight > 0
    index = np.full(used.shape, -1)
    index[used] = np.arange(used.sum())
    cells = np.stack(np.nonzero(used), 1)
    verts = np.asarray(low) + voxel * (cells + total[used] / weight[used][:, None])
    quads = []
    for axis in range(3):
        o1, o2 = [e for e in range(3) if e != axis]
        a = np.take(f, np.arange(n[axis] - 1), axis) < 0
        b = np.take(f, np.arange(1, n[axis]), axis) < 0
        at = np.stack(np.nonzero(a != b), 1)
        at = at[(at[:, o1] > 0) & (at[:, o2] > 0) & (at[:, o1] < n[o1] - 1) & (at[:, o2] < n[o2] - 1)]
        inside = a[tuple(at.T)]
        ring = []
        for d1, d2 in ((0, 0), (1, 0), (1, 1), (0, 1)):
            c = at.copy()
            c[:, o1] -= d1
            c[:, o2] -= d2
            ring.append(index[tuple(c.T)])
        q = np.stack(ring, 1)
        turn = inside if axis != 1 else ~inside
        quads.append(np.where(turn[:, None], q, q[:, ::-1]))
    return verts, np.concatenate(quads)


def slope(field, p, e=4e-4):
    return unit(np.stack([field(p + d) - field(p - d) for d in np.eye(3) * e], -1))


def unwrap(pos, faces, gap=3 / SIDE):
    """A place in the picture for each corner of each face: the surface cut
    where it turns to face another axis, each piece laid flat, all to one
    scale, and packed in rows."""
    a, b, c = (pos[faces[:, k]] for k in range(3))
    normal = unit(np.cross(b - a, c - a))
    facing = np.concatenate([normal, -normal], 1)
    edges = {}
    for f, t in enumerate(faces):
        for k in range(3):
            edges.setdefault(frozenset((t[k], t[(k + 1) % 3])), []).append(f)
    pairs = np.array([p for p in edges.values() if len(p) == 2])
    # A face goes the way its neighbourhood does, so there are few scraps.
    for _ in range(12):
        total = facing.copy()
        np.add.at(total, pairs[:, 0], facing[pairs[:, 1]])
        np.add.at(total, pairs[:, 1], facing[pairs[:, 0]])
        facing = total / 4
    way = facing.argmax(1)
    piece = np.arange(len(faces))
    joined = pairs[way[pairs[:, 0]] == way[pairs[:, 1]]]
    while True:
        low = np.minimum(piece[joined[:, 0]], piece[joined[:, 1]])
        before = piece.copy()
        np.minimum.at(piece, joined[:, 0], low)
        np.minimum.at(piece, joined[:, 1], low)
        if (piece == before).all():
            break
    flat = np.zeros((len(faces), 3, 2))
    boxes = []
    for one in np.unique(piece):
        mine = piece == one
        axis = way[mine][0] % 3
        q = pos[faces[mine]][..., [e for e in range(3) if e != axis]]
        q = q - q.min((0, 1))
        size = q.max((0, 1))
        if size[0] < size[1]:
            q, size = q[..., ::-1], size[::-1]
        flat[mine] = q
        boxes.append((size[1], size[0], mine))
    boxes.sort(key=lambda box: -box[0])
    scale = 8.0
    while True:
        x, y, row, places = gap, gap, 0.0, []
        for high, wide, _ in boxes:
            if x + wide * scale + gap > 1:
                x, y, row = gap, y + row + gap, 0.0
            places.append((x, y))
            x, row = x + wide * scale + gap, max(row, high * scale)
        if y + row + gap <= 1:
            break
        scale *= 0.98
    for (_, _, mine), place in zip(boxes, places):
        flat[mine] = flat[mine] * scale + place
    print(f"hand: {len(boxes)} pieces at {1000 / scale / SIDE:.2f} mm a texel")
    return flat.reshape(-1, 2)


def hands():
    """The left hand and its mirror, and the picture they share."""
    verts, quads = surface(gloved, (-0.062, -0.052, -0.058), (0.052, 0.076, 0.122), 0.0014)
    mesh = bpy.data.meshes.new("hand")
    mesh.from_pydata(verts.tolist(), [], quads.tolist())
    hand = bpy.data.objects.new("hand", mesh)
    bpy.context.scene.collection.objects.link(hand)
    bpy.context.view_layer.objects.active = hand
    hand.select_set(True)
    count = len(quads) * 2
    fewer = hand.modifiers.new("fewer", "DECIMATE")
    fewer.ratio = 4600 / count
    bpy.ops.object.modifier_apply(modifier="fewer")
    mesh = hand.data
    mesh.calc_loop_triangles()
    pos = np.array([v.co for v in mesh.vertices])
    faces = np.array([t.vertices for t in mesh.loop_triangles])
    uvs = unwrap(pos, faces)
    vert, corner = faces.ravel(), np.arange(faces.size).reshape(-1, 3)
    normal = slope(gloved, pos)
    # One point for each use of a vertex at its own place in the picture.
    key = np.concatenate([vert[:, None], np.round(uvs * 65536).astype(int)], 1)
    _, first, back = np.unique(key, axis=0, return_index=True, return_inverse=True)
    back = back.reshape(-1)
    p, n, uv, tris = pos[vert[first]], normal[vert[first]], uvs[first], back[corner]
    face = np.cross(p[tris[:, 1]] - p[tris[:, 0]], p[tris[:, 2]] - p[tris[:, 0]])
    wrong = (face * n[tris].sum(1)).sum(1) < 0
    if wrong.mean() > 0.5:
        tris = tris[:, ::-1]
    picture = hand_picture(p, uv, tris)
    out = []
    for name, mirror, order in (("hand-l", 1, [0, 1, 2]), ("hand-r", -1, [0, 2, 1])):
        m = Model(name, 0.018)
        m.add(p * [mirror, 1, 1], n * [mirror, 1, 1], uv, tris[:, order], SKIN, PLAIN)
        out.append(m)
    return out, picture


def hand_picture(p, uv, tris):
    """Paints each texel by the place on the hand it covers."""
    where = np.full((SIDE, SIDE, 3), np.nan)
    for t in tris:
        a, b, c = uv[t] * SIDE - 0.5
        lo = np.maximum(np.floor(np.minimum(np.minimum(a, b), c)).astype(int) - 1, 0)
        hi = np.minimum(np.ceil(np.maximum(np.maximum(a, b), c)).astype(int) + 2, SIDE)
        x, y = np.meshgrid(np.arange(lo[0], hi[0]), np.arange(lo[1], hi[1]))
        area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        if abs(area) < 1e-9:
            continue
        w1 = ((x - a[0]) * (c[1] - a[1]) - (y - a[1]) * (c[0] - a[0])) / area
        w2 = ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])) / area
        w0 = 1 - w1 - w2
        inside = (w0 > -0.02) & (w1 > -0.02) & (w2 > -0.02)
        spot = w0[..., None] * p[t[0]] + w1[..., None] * p[t[1]] + w2[..., None] * p[t[2]]
        where[y[inside], x[inside]] = spot[inside]
    have = ~np.isnan(where[..., 0])
    q = where[have]
    over = covered(q)
    f = lambda s, k, o=3: fbm(q[:, 0] * k + q[:, 2] * k * 0.6, q[:, 1] * k + q[:, 2] * k * 0.5, 4, 4, s, o)
    # Skin, redder at the joints and tips, with creases across the joints.
    skin = mix([0.70, 0.475, 0.365], [0.80, 0.585, 0.455], f(500, 12))
    for mcp, pip, dip, tip, r in FINGERS:
        for joint, strong in ((pip, 0.55), (dip, 0.45), (tip, 0.4)):
            near = np.exp(-((np.linalg.norm(q - joint, axis=1) / 0.0105) ** 2))
            skin = mix(skin, [0.71, 0.375, 0.29], near * strong)
        axis = unit(tip - pip)
        gap = (q - dip) @ axis
        close = np.linalg.norm(q - dip, axis=1) < 0.014
        for o in (-0.0022, 0.0, 0.0021):
            skin *= (1 - 0.30 * close * np.exp(-(((gap - o) / 0.00045) ** 2)))[:, None]
        skin = nail(skin, q, dip, tip, r)
    skin = nail(skin, q, THUMB[2], THUMB[3], 0.0095)
    skin *= (0.90 + 0.18 * f(520, 70))[:, None]
    # Glove: grey-blue knit back, dark leather palm, pale stitching.
    back = step(0.0, -0.006, q[:, 0] + 0.013) * step(-0.030, -0.018, q[:, 2])
    knit = 0.5 + 0.5 * np.sin(q[:, 1] * 3900) * np.sin((q[:, 2] + q[:, 0]) * 3900)
    cloth = np.array([0.135, 0.195, 0.235]) * (0.72 + 0.35 * knit + 0.35 * f(540, 20))[:, None]
    hide = np.array([0.075, 0.072, 0.070]) * (0.7 + 0.9 * f(560, 45))[:, None]
    glove = mix(hide, cloth, back)
    seam = np.exp(-(((back - 0.5) / 0.16) ** 2))
    glove = mix(glove, [0.42, 0.40, 0.35], seam * step(0.1, 0.5, np.sin(q[:, 2] * 2600 + q[:, 1] * 1500)) * 0.75)
    strap = step(0.0145, 0.0135, np.abs(q[:, 2] - 0.084))
    glove = mix(glove, np.array([0.05, 0.053, 0.058]) * (0.8 + 0.5 * f(580, 60))[:, None], strap)
    glove = mix(glove, [0.33, 0.13, 0.065], strap * step(0.0022, 0.0014, np.abs(q[:, 2] - 0.092)))
    glove = mix(glove, [0.045, 0.045, 0.05], step(0.0044, 0.0036, over))
    colour = mix(skin, glove, step(-0.0003, 0.0003, over))
    colour *= (0.55 + 0.45 * step(0.0, 0.0022, np.abs(over)))[:, None] ** 0.5
    img = np.zeros((SIDE, SIDE, 3)) + [0.3, 0.25, 0.22]
    img[have] = colour
    # Bleed past the islands' edges, for the mips.
    for _ in range(14):
        total, weight = np.zeros_like(img), np.zeros((SIDE, SIDE))
        for ax, d in ((0, 1), (0, -1), (1, 1), (1, -1)):
            moved = np.roll(have, d, ax)
            total += np.roll(img, d, ax) * moved[..., None]
            weight += moved
        new = ~have & (weight > 0)
        img[new] = total[new] / weight[new][:, None]
        have |= new
    return img


def nail(skin, q, dip, tip, r):
    """A nail on the outside of a fingertip."""
    axis = unit(tip - dip)
    out = np.array([tip[0], 0, tip[2]])
    out = unit(out - (out @ axis) * axis)
    if abs(tip[1]) > 0.04:
        out = unit(np.array([0.75, 0.66, 0.0]) - (np.array([0.75, 0.66, 0.0]) @ axis) * axis)
    side = np.cross(axis, out)
    rel = q - (tip + axis * 0.0012)
    x, y, h = rel @ side, rel @ axis, rel @ out
    shape = np.maximum(np.abs(x) / (r * 0.62), np.abs(y) / 0.0058)
    shape = (np.abs(x / (r * 0.62)) ** 3 + np.abs(y / 0.0058) ** 3) ** (1 / 3)
    on = step(1.0, 0.9, shape) * (h > 0)
    rim = np.exp(-(((shape - 1.0) / 0.09) ** 2)) * (h > 0)
    skin = skin * (1 - 0.35 * rim)[:, None]
    skin = mix(skin, [0.80, 0.585, 0.50], on * 0.8)
    return mix(skin, [0.84, 0.74, 0.64], on * step(0.0040, 0.0047, y))


# --- the fish -----------------------------------------------------------
#
# `t` runs from the nose, 0, to the fork of the tail, 1. The upper
# three-fifths of a fish's picture is its flank unrolled, back at the top and
# belly at the bottom; under it are its fins, then a patch for the eye.

BODY = 0.62


def curve(points):
    points = np.array(points, float)
    xs, ys = points.T
    h = np.diff(xs)
    d = np.diff(ys) / h
    slopes = np.zeros(len(xs))
    slopes[0], slopes[-1] = d[0], d[-1]
    for i in range(1, len(xs) - 1):
        if d[i - 1] * d[i] > 0:
            w1, w2 = 2 * h[i] + h[i - 1], h[i] + 2 * h[i - 1]
            slopes[i] = (w1 + w2) / (w1 / d[i - 1] + w2 / d[i])

    def at(x):
        x = np.clip(np.asarray(x, float), xs[0], xs[-1])
        i = np.clip(np.searchsorted(xs, x) - 1, 0, len(h) - 1)
        s = (x - xs[i]) / h[i]
        return (
            ys[i] * (1 + 2 * s) * (1 - s) ** 2
            + h[i] * slopes[i] * s * (1 - s) ** 2
            + ys[i + 1] * s**2 * (3 - 2 * s)
            + h[i] * slopes[i + 1] * s**2 * (s - 1)
        )

    return at


class Fish:
    def __init__(self, name, layer, back, belly, width, eye, gill):
        self.m = Model(name, 0.12)
        self.layer = layer
        self.back, self.belly, self.width = curve(back), curve(belly), curve(width)
        self.eye, self.gill = eye, gill
        self.fins = []
        self.body()

    def point(self, t, a, out=0.0):
        """On the flank at `t`, `a` from 0 at the back to 1 at the belly."""
        top, low, w = self.back(t), self.belly(t), self.width(t)
        mid = (top + low) / 2 + 0.05 * (top - low)
        c, s = np.cos(np.asarray(a) * np.pi), np.sin(np.asarray(a) * np.pi)
        y = np.where(c > 0, mid + (top - mid) * c, mid + (mid - low) * c)
        x = w * np.abs(s) ** 0.88
        return np.stack([x + out * s, y + out * c, 0.5 - np.asarray(t) + 0 * x], -1)

    def body(self):
        t = np.concatenate([[0], 0.985 * np.linspace(0.05, 1, 46) ** 1.35])
        a = np.linspace(0, 1, 15)
        T, A = np.meshgrid(t, a, indexing="ij")
        for side in (1, -1):
            p = self.point(T, A) * [side, 1, 1]
            p[0] = [0, p[0, :, 1].mean(), 0.5]
            uv = np.stack([0.01 + 0.98 * T, 0.004 + (BODY - 0.012) * A], -1)
            self.m.grid(p, uv, self.layer, out=(side, 0, 0))
        # The two sides' normals meet along the back and the belly.
        n = self.m.normal
        one, two = (x.reshape(len(t), len(a), 3) for x in n[-2:])
        for j in (0, -1):
            both = unit(one[:, j] + two[:, j])
            one[:, j] = two[:, j] = both
        one[0] = two[0] = [0, 0, 1]
        # Eyes, domed.
        et, ea, er = self.eye
        for side in (1, -1):
            at = self.point(et, ea)
            e = 0.01
            du = self.point(et + e, ea) - self.point(et - e, ea)
            dv = self.point(et, ea + e) - self.point(et, ea - e)
            out = unit(np.cross(du, dv))
            out = out if out[0] > 0 else -out
            ahead = unit(-du)
            up = np.cross(ahead, out)
            up = up if up[1] > 0 else -up
            r, b = np.linspace(0, 1, 6), np.linspace(0, 2 * np.pi, 17)
            R, B = np.meshgrid(r, b, indexing="ij")
            dome = er * 0.42 * np.sqrt(np.maximum(1 - R**2, 0)) - er * 0.10
            p = at + ahead * (er * R * np.cos(B))[..., None] + up * (er * R * np.sin(B))[..., None] + out * dome[..., None]
            uv = np.stack([0.93 + 0.055 * R * np.cos(B), 0.93 - 0.055 * R * np.sin(B)], -1)
            self.m.grid(p * [side, 1, 1], uv, self.layer, METAL, out=out * [side, 1, 1])

    def fin(self, root, tips, patch, thick=0.004, sides=(0,), fine=(16, 5)):
        """A sheet from `root` to `tips`, each a curve of points. `patch` is
        its u range in the fins' part of the picture, rays along v."""
        n = fine[0]
        root, tips = smooth_path(root, n), smooth_path(tips, n)
        s = np.linspace(0, 1, fine[1])
        U = np.repeat(np.linspace(patch[0], patch[1], n)[:, None], len(s), 1)
        V = np.repeat((BODY + 0.02 + (0.98 - BODY - 0.02) * s)[None], n, 0)
        p = root[:, None] + (tips - root)[:, None] * s[None, :, None]
        for side in sides:
            for face in (1, -1):
                q = p.copy()
                edge = np.sin(np.linspace(0, np.pi, n)) ** 0.5
                q[..., 0] += face * thick / 2 * (1 - s)[None] * edge[:, None]
                if side:
                    q[..., 0] *= side
                self.m.grid(q, np.stack([U, V], -1), self.layer, PLAIN, out=(face * (side or 1), 0.0001, 0))


def yz(points):
    """(t, height) pairs as points down the fish's middle."""
    return np.array([[0.0, y, 0.5 - t] for t, y in points])


def pectoral(f, t, a, length, wide, drop, patch, spread=0.30):
    """The pair of fins behind the gills, folded back."""
    root = np.stack([f.point(t + d, a + e) for d, e in ((0.0, -0.05), (0.008, 0.0), (0.012, 0.06))])
    root[:, 0] -= 0.004
    back = np.array([spread * length, -drop * length, -length])
    tips = np.stack([root[0] + back, root[1] + back * 0.93 + [0, -wide * 0.35, 0], root[2] + back * 0.45 + [0, -wide, 0]])
    f.fin(root, tips, patch, 0.004, sides=(1, -1))


def flank(f):
    """The flank's part of the picture: `t`, `a`, and where it is drawn."""
    n = int(BODY * SIDE)
    u, v = np.meshgrid((np.arange(SIDE) + 0.5) / SIDE, (np.arange(n) + 0.5) / SIDE)
    return np.clip((u - 0.01) / 0.98, 0, 1), np.clip((v - 0.004) / (BODY - 0.012), 0, 1)


def painted(f, body, fins, iris, mouth, scale=(150, 46), scaly=0.12, lateral=None):
    """The whole picture: a flank coloured `body`, its scales, gill, mouth,
    then each fin's colour, then the eye."""
    t, a = flank(f)
    c = body
    nu, nv = scale
    row = np.floor(a * nv)
    x = (t * nu + 0.5 * (row % 2)) % 1 - 0.5
    y = a * nv % 1 - 0.5
    arc = np.hypot(x - 0.35, y * 0.9)
    edge = step(0.62, 0.80, arc)
    behind = step(f.gill - 0.01, f.gill + 0.03, t)
    c = c * (1 - scaly * behind * (edge - 0.35))[..., None]
    c = c * (0.93 + 0.14 * fbm(t, a, 24, 12, 700 + f.layer))[..., None]
    if lateral is not None:
        c = c * (1 - 0.30 * behind * np.exp(-(((a - lateral(t)) / 0.006) ** 2)))[..., None]
    # The gill cover's edge, curved, shaded behind; and the plate before it.
    bend = f.gill - 0.055 * ((a - 0.56) / 0.40) ** 2
    span = step(0.18, 0.36, a) * step(0.97, 0.72, a)
    gap = t - bend
    c = c * (1 - span * (0.42 * np.exp(-((gap / 0.0024) ** 2)) + 0.26 * step(0.022, 0, gap) * (gap > 0)))[..., None]
    c = c * (1 + 0.10 * span * np.exp(-(((gap + 0.012) / 0.008) ** 2)))[..., None]
    plate = f.gill * 0.70 - 0.04 * ((a - 0.6) / 0.4) ** 2
    c = c * (1 - 0.13 * step(0.3, 0.42, a) * step(0.95, 0.8, a) * np.exp(-(((t - plate) / 0.003) ** 2)))[..., None]
    # The mouth: a dark line back from the nose, a lip each side of it.
    long, at, droop = mouth
    line = at + droop * (t / long) ** 1.5
    on = step(long, long * 0.93, t)
    c = c * (1 - 0.85 * on * np.exp(-(((a - line) / 0.013) ** 2)))[..., None]
    c = c * (1 - 0.16 * on * np.exp(-(((a - line) / 0.05) ** 2)))[..., None]
    # The tail's root takes the tail fin's own colour.
    c = mix(c, np.array(fins[-1][3], float) * 0.9, step(0.915, 0.965, t))
    # The socket round the eye.
    et, ea, er = f.eye
    high = float(f.back(et) - f.belly(et)) * 1.45
    r = np.hypot(t - et, (a - ea) * high) / er
    c = c * (1 - 0.45 * np.exp(-(((r - 1.0) / 0.35) ** 2)))[..., None]
    img = np.zeros((SIDE, SIDE, 3))
    img[: len(c)] = c
    n = len(c)
    u, v = np.meshgrid((np.arange(SIDE) + 0.5) / SIDE, (np.arange(n, SIDE) + 0.5) / SIDE)
    s = np.clip((v - BODY - 0.02) / (0.96 - BODY), 0, 1)
    out = np.zeros(u.shape + (3,))
    for lo, hi, rays, root, tip, rim in fins:
        here = (u >= lo - 0.004) & (u < hi + 0.004)
        w = (u - lo) / (hi - lo)
        ray = 0.5 + 0.5 * np.cos(2 * np.pi * w * rays)
        col = mix(root, tip, step(0.0, 0.8, s))
        col = col * (0.62 + 0.45 * ray**0.7)[..., None] * (0.9 + 0.2 * fbm(u, v, 40, 20, 730))[..., None]
        if rim is not None:
            col = mix(col, rim, step(0.80, 0.97, s))
        out[here] = col[here]
    r = np.hypot(u - 0.93, v - 0.93) / 0.055
    pupil = step(0.62, 0.57, r)
    ring = np.asarray(iris, float) * (0.52 + 0.35 * noise(u, v, 90, 90, 740))[..., None]
    eye = mix(ring, [0.012, 0.014, 0.02], pupil)
    eye = mix(eye, [0.05, 0.05, 0.05], step(0.74, 0.92, r))
    eye = mix(eye, [0.95, 0.96, 0.97], step(0.10, 0.05, np.hypot(u - 0.943, v - 0.913) / 0.055))
    here = r < 1.15
    out[here] = eye[here]
    img[n:] = out
    return np.clip(img, 0, 1)


def finlets(f, first, last, count, long, patch):
    for k in range(count):
        t = first + (last - first) * k / (count - 1)
        for a in (0.0, 1.0):
            sign = 1 if a == 0 else -1
            y0, y1 = (float(f.point(t + d, a)[1]) for d in (0.0, long * 0.7))
            root = yz([(t, y0 - sign * 0.002), (t + long * 0.35, (y0 + y1) / 2 - sign * 0.002), (t + long * 0.7, y1 - sign * 0.002)])
            size = long * (1 - 0.35 * k / count)
            tips = yz([(t + long * 0.35, y0 + sign * size * 0.35), (t + long * 0.9, y0 + sign * size * 0.42), (t + long * 1.25, y1 + sign * size * 0.10)])
            f.fin(root, tips, patch, 0.003, fine=(5, 3))


def tail(f, start, spread, sweep, notch, patch, thick=0.010, low=1.0):
    """A forked tail, its fork at t = 1."""
    for sign, size in ((1, 1.0), (-1, low)):
        y = float(f.back(start) if sign > 0 else -f.belly(start)) * 0.92
        root = yz([(start - 0.012, sign * y), (start + 0.018, sign * y * 0.55), (start + 0.032, 0)])
        s = spread * size
        tips = yz([(1 + sweep, sign * s), (1 + sweep * 0.45, sign * s * 0.55), (1 + sweep * 0.14, sign * s * 0.24), (1 - notch, 0)])
        f.fin(root, tips, patch, thick)


def spiny(f, t0, t1, heights, patch, a=0.0, sweep=0.03, thick=0.004):
    """A fin along the back (or the belly, `a` = 1): its heights in order."""
    sign = 1 if a == 0 else -1
    t = np.linspace(t0, t1, len(heights))
    y = f.point(t, np.full(len(t), a))[:, 1]
    root = yz(zip(t, y - sign * 0.006))
    tips = yz(zip(t + sweep * np.asarray(heights) / max(heights), y + sign * np.asarray(heights)))
    f.fin(root, tips, patch, thick, fine=(max(16, 3 * len(heights)), 5))


def pelvic(f, t, long, patch):
    y = float(f.belly(t))
    root = np.array([[0.012, y + 0.006, 0.5 - t], [0.014, y + 0.004, 0.5 - t - 0.012], [0.012, y + 0.004, 0.5 - t - 0.024]])
    tips = root + np.array([[0.012, -long * 0.55, -long], [0.012, -long * 0.38, -long * 0.95], [0.006, -long * 0.1, -long * 0.7]])
    f.fin(root, tips, patch, 0.003, sides=(1, -1))


def shine(t, a, seed):
    """A faint play of pink, green and blue over silver."""
    h = fbm(t, a, 5, 4, seed) * 2.4 + a * 1.3
    return 1 + 0.045 * np.cos(2 * np.pi * (h[..., None] + np.array([0.0, 0.33, 0.66])))


def mackerel():
    f = Fish(
        "mackerel", MACKEREL,
        [(0, 0.004), (0.03, 0.022), (0.10, 0.047), (0.22, 0.075), (0.38, 0.088), (0.55, 0.076), (0.75, 0.040), (0.90, 0.015), (0.95, 0.013), (1, 0.013)],
        [(0, -0.006), (0.03, -0.022), (0.10, -0.045), (0.22, -0.072), (0.40, -0.088), (0.58, -0.072), (0.77, -0.036), (0.90, -0.014), (0.95, -0.012), (1, -0.012)],
        [(0, 0.004), (0.04, 0.020), (0.12, 0.040), (0.25, 0.058), (0.40, 0.064), (0.58, 0.052), (0.78, 0.024), (0.90, 0.011), (0.95, 0.008), (1, 0.003)],
        (0.088, 0.40, 0.0145), 0.225,
    )
    spiny(f, 0.30, 0.46, [0.05, 0.078, 0.070, 0.050, 0.028, 0.008], (0.01, 0.16))
    spiny(f, 0.60, 0.70, [0.030, 0.045, 0.025, 0.012], (0.18, 0.26))
    spiny(f, 0.62, 0.72, [0.030, 0.043, 0.024, 0.012], (0.18, 0.26), 1.0)
    finlets(f, 0.735, 0.89, 5, 0.026, (0.28, 0.32))
    pectoral(f, 0.235, 0.46, 0.095, 0.035, 0.10, (0.34, 0.46))
    pelvic(f, 0.29, 0.065, (0.48, 0.56))
    tail(f, 0.945, 0.125, 0.085, 0.004, (0.58, 0.84))
    t, a = flank(f)
    back = mix([0.035, 0.115, 0.135], [0.055, 0.27, 0.235], fbm(t, a, 9, 6, 800))
    silver = np.array([0.80, 0.82, 0.80]) * shine(t, a, 805)
    c = mix(back, mix([0.42, 0.56, 0.55], silver, step(0.42, 0.55, a)), step(0.34, 0.47, a))
    c = mix(c, [0.93, 0.93, 0.90], step(0.68, 0.9, a))
    # Its bars: dark, wavering down the back to the flank.
    wave = t * 27 + 0.55 * np.sin(a * 19 + t * 11) + 0.8 * (fbm(t, a, 14, 6, 810) - 0.5)
    bar = step(0.12, 0.38, np.cos(2 * np.pi * wave) * 0.5 + 0.12)
    reach = step(0.46, 0.40, a + 0.05 * np.sin(np.floor(wave + 0.5) * 2.1))
    c = mix(c, [0.012, 0.030, 0.040], bar * reach * step(0.17, 0.22, t) * 0.92)
    head = step(0.21, 0.17, t) * step(0.42, 0.33, a)
    c = mix(c, [0.03, 0.085, 0.10], head * 0.8)
    grey = [0.30, 0.36, 0.36]
    fins = [
        (0.01, 0.16, 11, [0.20, 0.26, 0.27], [0.42, 0.47, 0.47], None),
        (0.18, 0.26, 9, grey, [0.45, 0.50, 0.49], None),
        (0.28, 0.32, 3, grey, grey, None),
        (0.34, 0.46, 12, [0.16, 0.20, 0.22], [0.34, 0.38, 0.39], None),
        (0.48, 0.56, 6, [0.72, 0.72, 0.70], [0.80, 0.80, 0.78], None),
        (0.58, 0.84, 17, [0.12, 0.18, 0.20], [0.27, 0.32, 0.32], [0.10, 0.12, 0.13]),
    ]
    return f.m, painted(f, c, fins, [0.78, 0.74, 0.50], (0.075, 0.52, 0.04), (230, 80), 0.05, lambda t: 0.44 + 0.03 * np.sin(t * 9))


def bass():
    f = Fish(
        "bass", BASS,
        [(0, 0.004), (0.03, 0.024), (0.10, 0.058), (0.22, 0.105), (0.36, 0.130), (0.52, 0.112), (0.70, 0.066), (0.84, 0.040), (0.93, 0.040), (1, 0.043)],
        [(0, -0.012), (0.03, -0.034), (0.10, -0.066), (0.22, -0.100), (0.38, -0.118), (0.55, -0.102), (0.70, -0.064), (0.84, -0.038), (0.93, -0.039), (1, -0.043)],
        [(0, 0.006), (0.04, 0.026), (0.12, 0.052), (0.24, 0.072), (0.38, 0.078), (0.55, 0.062), (0.74, 0.032), (0.88, 0.015), (0.95, 0.009), (1, 0.003)],
        (0.115, 0.36, 0.0155), 0.285,
    )
    spiny(f, 0.335, 0.555, [0.042, 0.088, 0.100, 0.096, 0.082, 0.064, 0.044, 0.022], (0.01, 0.20), sweep=0.035)
    spiny(f, 0.585, 0.775, [0.068, 0.088, 0.080, 0.064, 0.048, 0.034], (0.21, 0.36), sweep=0.045)
    spiny(f, 0.635, 0.765, [0.036, 0.080, 0.070, 0.050, 0.032], (0.21, 0.36), 1.0, 0.045)
    pectoral(f, 0.300, 0.60, 0.125, 0.055, 0.22, (0.38, 0.50))
    pelvic(f, 0.33, 0.105, (0.52, 0.60))
    tail(f, 0.945, 0.135, 0.050, 0.0, (0.62, 0.86), 0.010)
    t, a = flank(f)
    c = mix([0.155, 0.195, 0.205], [0.50, 0.545, 0.545], step(0.05, 0.40, a))
    c = mix(c, np.array([0.76, 0.78, 0.765]) * shine(t, a, 905), step(0.36, 0.62, a))
    c = mix(c, [0.92, 0.915, 0.885], step(0.70, 0.93, a))
    c = mix(c, [0.40, 0.43, 0.36], step(0.27, 0.12, t) * step(0.6, 0.3, a) * 0.5)
    spot = np.hypot((t - 0.272) / 0.017, (a - 0.37) / 0.05)
    c = mix(c, [0.06, 0.07, 0.08], step(1.1, 0.5, spot) * 0.8)
    dark = [0.24, 0.27, 0.27]
    fins = [
        (0.01, 0.20, 9, dark, [0.45, 0.48, 0.47], [0.30, 0.32, 0.32]),
        (0.21, 0.36, 13, dark, [0.43, 0.46, 0.45], None),
        (0.38, 0.50, 14, [0.55, 0.55, 0.48], [0.62, 0.62, 0.56], None),
        (0.52, 0.60, 7, [0.75, 0.74, 0.70], [0.82, 0.81, 0.77], None),
        (0.62, 0.86, 18, [0.26, 0.30, 0.30], [0.36, 0.40, 0.39], [0.17, 0.19, 0.20]),
    ]
    return f.m, painted(f, c, fins, [0.80, 0.72, 0.42], (0.105, 0.55, 0.10), (92, 34), 0.24, lambda t: 0.36 + 0.10 * t)


def mahi():
    f = Fish(
        "mahi", MAHI,
        [(0, 0.022), (0.012, 0.062), (0.04, 0.098), (0.10, 0.121), (0.20, 0.122), (0.36, 0.106), (0.56, 0.076), (0.76, 0.043), (0.90, 0.022), (0.95, 0.021), (1, 0.021)],
        [(0, -0.040), (0.012, -0.060), (0.04, -0.074), (0.10, -0.087), (0.20, -0.094), (0.36, -0.086), (0.56, -0.062), (0.76, -0.036), (0.90, -0.019), (0.95, -0.018), (1, -0.018)],
        [(0, 0.012), (0.02, 0.026), (0.08, 0.040), (0.18, 0.047), (0.34, 0.044), (0.56, 0.032), (0.78, 0.018), (0.92, 0.010), (1, 0.003)],
        (0.082, 0.585, 0.0125), 0.195,
    )
    spiny(f, 0.075, 0.86, [0.030, 0.080, 0.098, 0.098, 0.092, 0.084, 0.076, 0.066, 0.058, 0.050, 0.044, 0.036, 0.020], (0.01, 0.42), sweep=0.05)
    spiny(f, 0.49, 0.86, [0.030, 0.046, 0.040, 0.036, 0.032, 0.028, 0.016], (0.43, 0.55), 1.0, 0.035)
    pectoral(f, 0.205, 0.60, 0.120, 0.035, 0.12, (0.56, 0.63))
    pelvic(f, 0.215, 0.125, (0.64, 0.69))
    tail(f, 0.945, 0.175, 0.170, 0.004, (0.70, 0.86), 0.009)
    t, a = flank(f)
    gold = mix([0.74, 0.62, 0.17], [0.84, 0.74, 0.32], fbm(t, a, 8, 5, 1000))
    c = mix([0.015, 0.20, 0.42], [0.04, 0.50, 0.42], step(0.06, 0.26, a + 0.10 * (fbm(t, a, 10, 4, 1005) - 0.5)))
    c = mix(c, [0.45, 0.68, 0.18], step(0.24, 0.42, a))
    c = mix(c, gold, step(0.38, 0.60, a + 0.12 * (fbm(t, a, 7, 5, 1010) - 0.5)))
    c = mix(c, [0.90, 0.88, 0.62], step(0.82, 0.98, a) * 0.8)
    c = mix(c, [0.07, 0.42, 0.40], step(0.15, 0.03, t) * step(0.68, 0.42, a) * 0.6)
    # Blue flecks, thick along the flank.
    cells = (72, 26)
    i, j = np.floor(t * cells[0]), np.floor(a * cells[1])
    pick = np.random.default_rng(11).random((cells[1] + 1, cells[0] + 1, 4))
    r = pick[j.astype(int), i.astype(int)]
    d = np.hypot((t * cells[0] - i - 0.3 - 0.4 * r[..., 0]) / 1.25, a * cells[1] - j - 0.3 - 0.4 * r[..., 1])
    fleck = step(0.34, 0.20, d / (0.55 + 0.6 * r[..., 2])) * (r[..., 3] < 0.42) * step(0.28, 0.4, a) * step(0.93, 0.8, a)
    c = mix(c, [0.03, 0.26, 0.55], fleck * 0.85)
    fins = [
        (0.01, 0.42, 48, [0.02, 0.20, 0.45], [0.06, 0.38, 0.62], [0.03, 0.14, 0.33]),
        (0.43, 0.55, 22, [0.65, 0.62, 0.20], [0.75, 0.78, 0.55], None),
        (0.56, 0.63, 9, [0.18, 0.46, 0.45], [0.35, 0.60, 0.62], None),
        (0.64, 0.69, 5, [0.70, 0.66, 0.25], [0.20, 0.42, 0.50], None),
        (0.70, 0.86, 14, [0.48, 0.56, 0.18], [0.80, 0.72, 0.18], None),
    ]
    return f.m, painted(f, c, fins, [0.86, 0.80, 0.55], (0.080, 0.70, 0.09), (190, 62), 0.07, lambda t: 0.40 + 0.09 * step(0.2, 0.4, t))


def tuna():
    f = Fish(
        "tuna", TUNA,
        [(0, 0.004), (0.03, 0.030), (0.10, 0.070), (0.22, 0.115), (0.36, 0.132), (0.52, 0.112), (0.70, 0.062), (0.85, 0.022), (0.92, 0.012), (0.96, 0.012), (1, 0.013)],
        [(0, -0.010), (0.03, -0.034), (0.10, -0.072), (0.22, -0.114), (0.38, -0.130), (0.54, -0.106), (0.70, -0.060), (0.85, -0.021), (0.92, -0.012), (0.96, -0.012), (1, -0.013)],
        [(0, 0.005), (0.04, 0.032), (0.12, 0.064), (0.24, 0.090), (0.38, 0.098), (0.55, 0.078), (0.73, 0.040), (0.86, 0.017), (0.92, 0.012), (0.96, 0.009), (1, 0.004)],
        (0.105, 0.47, 0.0135), 0.265,
    )
    spiny(f, 0.31, 0.51, [0.066, 0.086, 0.066, 0.048, 0.034, 0.022, 0.012], (0.01, 0.15), sweep=0.045)
    # The long sickles behind, over and under.
    for a, sign in ((0.0, 1), (1.0, -1)):
        y = [float(f.point(t, a)[1]) for t in (0.555, 0.585, 0.625)]
        root = yz([(0.555, y[0] - sign * 0.005), (0.585, y[1] - sign * 0.005), (0.625, y[2] - sign * 0.005)])
        tips = yz([(0.775, y[0] + sign * 0.175), (0.715, y[1] + sign * 0.085), (0.665, y[2] + sign * 0.022)])
        f.fin(root, tips, (0.17, 0.27), 0.007)
    finlets(f, 0.665, 0.895, 8, 0.028, (0.29, 0.34))
    pectoral(f, 0.275, 0.46, 0.260, 0.030, 0.10, (0.36, 0.45), 0.10)
    pelvic(f, 0.30, 0.085, (0.47, 0.54))
    tail(f, 0.955, 0.185, 0.105, -0.002, (0.56, 0.84), 0.012)
    # The keel each side of the tail's root.
    for side in (1, -1):
        t = np.linspace(0.88, 0.975, 9)
        w = f.width(t)
        path = np.stack([side * (w + 0.0005), np.zeros(9), 0.5 - t], 1)
        size = 0.007 * np.sin(np.linspace(0.05, np.pi - 0.05, 9))
        a = np.linspace(0, 2 * np.pi, 9)
        p = path[:, None] + np.stack([1.3 * np.cos(a), 0.45 * np.sin(a), 0 * a], -1)[None] * size[:, None, None]
        f.m.grid(p, np.stack([np.repeat(0.01 + 0.98 * t[:, None], 9, 1), np.full((9, 9), BODY * 0.1)], -1), f.layer, PLAIN, round=True)
    t, a = flank(f)
    c = mix([0.012, 0.030, 0.075], [0.045, 0.115, 0.235], step(0.05, 0.36, a))
    stripe = 0.40 + 0.03 * np.sin(t * 5)
    c = mix(c, [0.50, 0.56, 0.60], step(0.36, 0.50, a))
    c = mix(c, np.array([0.76, 0.785, 0.80]) * shine(t, a, 1105), step(0.46, 0.62, a))
    c = mix(c, [0.78, 0.62, 0.16], np.exp(-(((a - stripe) / 0.045) ** 2)) * step(0.10, 0.2, t) * step(0.99, 0.86, t) * 0.80)
    c = mix(c, [0.89, 0.89, 0.87], step(0.74, 0.94, a) * 0.7)
    # Pale broken lines slanting over the belly.
    lines = np.cos(2 * np.pi * (t * 24 + a * 3.0)) * step(0.35, 0.6, fbm(t, a, 60, 40, 1110))
    c = mix(c, [0.95, 0.95, 0.94], step(0.35, 0.8, lines) * step(0.6, 0.7, a) * step(0.35, 0.45, t) * 0.5)
    yellow, bright = [0.80, 0.60, 0.06], [0.93, 0.76, 0.12]
    fins = [
        (0.01, 0.15, 13, [0.17, 0.19, 0.22], [0.50, 0.46, 0.22], None),
        (0.17, 0.27, 8, yellow, bright, None),
        (0.29, 0.34, 3, yellow, bright, [0.10, 0.09, 0.05]),
        (0.36, 0.45, 9, [0.05, 0.08, 0.13], [0.13, 0.17, 0.22], None),
        (0.47, 0.54, 6, [0.50, 0.50, 0.45], [0.65, 0.62, 0.45], None),
        (0.56, 0.84, 20, [0.06, 0.09, 0.13], [0.20, 0.21, 0.18], [0.10, 0.10, 0.10]),
    ]
    return f.m, painted(f, c, fins, [0.70, 0.71, 0.66], (0.090, 0.56, 0.06), (260, 90), 0.05)


# --- the islands --------------------------------------------------------


def headland(x, z, seed, high):
    """Height at (x, z), each -1..1 across the island."""
    u, v = x * 0.25 + 0.5, z * 0.25 + 0.5
    warp = 0.30 * (fbm(u, v, 5, 5, seed) - 0.5)
    r = np.hypot(x * 1.0 + warp, z * 1.25 + 0.30 * (fbm(u, v, 5, 5, seed + 9) - 0.5))
    coast = 0.86 + 0.22 * (fbm(u, v, 9, 9, seed + 20) - 0.5)
    inside = np.clip((coast - r) / coast, 0, 1)
    cliff = step(0.0, 0.10, inside)
    peak = np.exp(-((np.hypot(x + 0.18, z) / 0.40) ** 2)) + 0.55 * np.exp(-((np.hypot(x - 0.38, z + 0.08) / 0.28) ** 2))
    ridge = 1 - np.abs(2 * fbm(u, v, 12, 12, seed + 40) - 1)
    body = 0.16 + 0.66 * peak + 0.30 * (ridge - 0.6) + 0.16 * (fbm(u, v, 30, 30, seed + 60) - 0.5)
    return high * (cliff * np.maximum(body, 0.07) * (0.5 + 0.5 * step(0, 0.5, inside)) - 0.05 * (1 - cliff))


def islands():
    out, img = [], np.zeros((SIDE, SIDE, 3))
    for k, (name, across, high, seed) in enumerate((("island-a", 400, 78, 1203), ("island-b", 250, 47, 1333))):
        grow = across / 2
        rings, spokes = 17, 48
        r = np.concatenate([[0], np.linspace(0.07, 1.0, rings) ** 0.8])
        a = np.linspace(0, 2 * np.pi, spokes + 1)
        x, z = r[:, None] * np.cos(a), r[:, None] * np.sin(a) * 0.8
        y = headland(x, z, seed, high)
        y[-1] = -4
        m = Model(name, across * 0.12)
        uv = np.stack([(x * 0.485 + 0.5) / 2 + k / 2, z * 0.6 * 0.5 + 0.5], -1)
        m.grid(np.stack([x * grow, y, z * grow], -1), uv, ISLAND, PLAIN, round=True, out=(0, 1, 0))
        out.append(m)
        n = SIDE // 2
        u, v = np.meshgrid((np.arange(n) + 0.5) / n, (np.arange(SIDE) + 0.5) / SIDE)
        x, z = (u - 0.5) / 0.485, (v - 0.5) / 0.3
        e = 0.006
        h = headland(x, z, seed, high)
        dx = (headland(x + e, z, seed, high) - h) / (e * grow)
        dz = (headland(x, z + e, seed, high) - h) / (e * grow)
        steep = np.hypot(dx, dz)
        rough = fbm(u, v, 40, 40, seed + 80, 2)
        rock = mix([0.30, 0.265, 0.225], [0.52, 0.465, 0.39], fbm(u, v, 24, 60, seed + 90, 2))
        scrub = mix([0.115, 0.15, 0.065], [0.27, 0.27, 0.125], fbm(u, v, 48, 48, seed + 99, 2))
        green = step(0.95, 0.45, steep + 0.9 * (rough - 0.5)) * step(4, 12, h + 8 * (rough - 0.5))
        c = mix(rock, scrub, green)
        c = mix(c, [0.17, 0.155, 0.135], step(3.0, 1.0, h) * 0.8)
        img[:, k * n : (k + 1) * n] = c * (0.85 + 0.3 * rough)[..., None]
    return out, img


def main(path):
    (left, right), skin = hands()
    fish = [mackerel(), bass(), mahi(), tuna()]
    land, rocks = islands()
    models = [boat(), rod_handle(), reel(), crank(), left, right] + [m for m, _ in fish] + land
    layers = [floor(), strips(), planks(), skin] + [img for _, img in fish] + [rocks]
    pictures = [png(img) for img in layers]
    out = [b"LSPR", struct.pack("<IHB", 1, SIDE, len(pictures))]
    for one in pictures:
        out += [struct.pack("<I", len(one)), one]
    out.append(bytes([len(models)]))
    out += [m.packed() for m in models]
    path.write_bytes(b"".join(out))
    print(f"pictures: {[len(p) for p in pictures]} bytes; {path.name}: {path.stat().st_size} bytes")


main(Path(sys.argv[sys.argv.index("--") + 1]))
