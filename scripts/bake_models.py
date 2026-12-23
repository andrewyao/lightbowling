"""Models and paints models.bin (lightrender's LSPR layout), all of it our own.

Run by scripts/bake-models.sh as

    blender -b -P bake_models.py -- models.bin

Metres, Y up. A pin stands on its origin. A ball's is its middle, its finger
holes on top, and the hand is modelled round one held ready to bowl: +Z down
the lane, the bowler's right -X.
"""

import struct
import sys
import zlib
from pathlib import Path

import bpy
import numpy as np
from mathutils.bvhtree import BVHTree

SIDE = 512
PLAIN = 0
PIN, HAND, BALLS = 0, 1, 2
BALL = 0.108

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


# --- the pin ------------------------------------------------------------

# Thickness at each height, as `game::lane::PIN` has it.
OUTLINE = [
    (0.0258, 0.0), (0.0290, 0.012), (0.0405, 0.045), (0.0540, 0.080), (0.0605, 0.114), (0.0565, 0.150), (0.0440, 0.190),
    (0.0300, 0.222), (0.0233, 0.254), (0.0262, 0.290), (0.0318, 0.330), (0.0300, 0.352), (0.0200, 0.373), (0.0, 0.381),
]


def smooth_path(points, n):
    """A Catmull-Rom curve through `points`."""
    p = np.asarray(points, float)
    p = np.concatenate([[2 * p[0] - p[1]], p, [2 * p[-1] - p[-2]]])
    t = np.linspace(0, len(p) - 3 - 1e-6, n)
    i = t.astype(int)
    f = (t - i)[:, None]
    a, b, c, d = p[i], p[i + 1], p[i + 2], p[i + 3]
    return 0.5 * (2 * b + (c - a) * f + (2 * a - 5 * b + 4 * c - d) * f**2 + (3 * b - a - 3 * c + d) * f**3)


def turned(profile, sides):
    """`profile`, points (radius, height), turned about Y, and its picture's u, v."""
    a = np.linspace(0, 2 * np.pi, sides + 1)
    r, y = np.maximum(profile[:, 0], 0), profile[:, 1]
    p = np.stack([r[:, None] * np.cos(a), np.repeat(y[:, None], sides + 1, 1), r[:, None] * np.sin(a)], -1)
    v = np.linspace(0, 1, len(profile))
    return p, np.stack(np.broadcast_arrays(np.linspace(0, 1, sides + 1)[None], (y[:, None] / max(y.max(), 1e-6))), -1), v


def pin():
    m = Model("pin", 0.12)
    shape = smooth_path(OUTLINE, 40)
    shape = np.concatenate([[[0.0, 0.0], [0.024, 0.0]], shape])
    p, uv, _ = turned(shape, 28)
    m.grid(p, 0.004 + uv * 0.992, PIN, PLAIN, round=True)
    u, v = square()
    c = np.ones(u.shape + (3,)) * [0.93, 0.925, 0.90]
    # Lane oil and knocks, most about the belly.
    belly = np.exp(-(((v - 0.30) / 0.12) ** 2))
    c = mix(c, [0.62, 0.61, 0.60], step(0.66, 0.8, fbm(u, v, 14, 10, 40)) * belly * 0.5)
    for low, high in ((0.605, 0.640), (0.675, 0.710)):
        c = mix(c, [0.78, 0.03, 0.06], step(low - 0.003, low + 0.003, v) * step(high + 0.003, high - 0.003, v))
    c = mix(c, [0.16, 0.16, 0.18], step(0.022, 0.016, v))
    return m, c


# --- the balls ----------------------------------------------------------


def ball(k, name, deep, bright, vein):
    m = Model(name, 0.03)
    up = np.linspace(-np.pi / 2, np.pi / 2, 33)
    p, uv, _ = turned(np.stack([np.cos(up) * BALL, np.sin(up) * BALL], 1), 48)
    uv[..., 1] = 0.004 + 0.992 * np.linspace(0, 1, 33)[:, None]
    m.grid(p, uv, BALLS + k, PLAIN, round=True)
    u, v = square()
    a, b = u * 2 * np.pi, (v - 0.5) * np.pi
    d = np.stack([np.cos(b) * np.cos(a), np.sin(b), np.cos(b) * np.sin(a)], -1)
    # Clouds poured through each other, laid over the ball itself, so there
    # is no seam: big enough that its turning shows from behind.
    on = lambda s, n: (fbm(d[..., 0] * 0.25 + 0.5, d[..., 1] * 0.25 + 0.5, n, n, s) + fbm(d[..., 2] * 0.25 + 0.5, d[..., 1] * 0.25 + 0.31, n, n, s + 7)) / 2
    warp = on(50 + k, 7) * 9 + d[..., 0] * 2.2 + d[..., 1] * 1.4
    swirl = 0.5 + 0.5 * np.sin(warp * 2.6)
    c = mix(deep, bright, step(0.30, 0.85, swirl))
    c = mix(c, vein, np.exp(-(((swirl - 0.52) / 0.07) ** 2)) * 0.9)
    for x, z, size in ((-0.13, 0.16, 0.115), (0.13, 0.16, 0.115), (0.0, -0.42, 0.135)):
        hole = unit(np.array([x, 1.0, z]))
        off = np.arccos(np.clip(d @ hole, -1, 1))
        c = mix(c, [0.86, 0.86, 0.86], step(size * 1.28, size * 1.2, off) * 0.55)
        c = mix(c, [0.015, 0.015, 0.02], step(size * 1.04, size * 0.96, off))
    return m, c


# --- the hand -----------------------------------------------------------


def over(x, y, z, off):
    """The point `off` above the ball's surface, that way from its middle."""
    return unit(np.array([x, y, z])) * (BALL + off)


# A right hand round the ball's side: its fingers forward and under, its
# thumb over the top.
FINGERS = []
for y0, y1, y2, r, far in ((0.10, 0.12, 0.10, 0.0093, 0.97), (-0.16, -0.16, -0.17, 0.0097, 1.0), (-0.41, -0.43, -0.44, 0.0092, 0.92), (-0.64, -0.69, -0.70, 0.0081, 0.70)):
    FINGERS.append((over(-1.0, y0, 0.10, r * 1.1), over(-0.86, y1, 0.52 * far, r), over(-0.62, y2, 0.80 * far, r * 0.95), over(-0.40, y2, 0.92 * far, r * 0.9), r))
WRIST = np.array([-0.122, -0.048, -0.112])
THUMB = [np.array([-0.118, 0.004, -0.078]), over(-0.84, 0.45, -0.42, 0.013), over(-0.62, 0.78, -0.22, 0.0112), over(-0.36, 0.95, -0.06, 0.0095)]
CUFF = np.array([-0.128, -0.074, -0.172])


def capsule(p, a, b, ra, rb):
    ab = b - a
    t = np.clip(((p - a) @ ab) / (ab @ ab), 0, 1)
    return np.linalg.norm(p - a - t[..., None] * ab, axis=-1) - (ra + (rb - ra) * t), t


def blend(a, b, k):
    h = np.clip(0.5 + 0.5 * (b - a) / k, 0, 1)
    return b * (1 - h) + a * h - k * h * (1 - h)


def hand(p):
    """Signed distance to the hand."""
    palm = np.full(p.shape[:-1], 9.0)
    for mcp, _, _, _, r in FINGERS:
        base = WRIST + (mcp - WRIST) * 0.2 + [0, (mcp[1] + 0.03) * 0.2, 0]
        d, _ = capsule(p, base, mcp, 0.0175, r * 1.2)
        palm = blend(palm, d, 0.012)
    heel, _ = capsule(p, THUMB[0], THUMB[1], 0.0185, 0.0140)
    palm = blend(palm, heel, 0.014)
    digits = np.full(p.shape[:-1], 9.0)
    for mcp, pip, dip, tip, r in FINGERS:
        one, _ = capsule(p, mcp, pip, r * 1.14, r * 1.02)
        two, _ = capsule(p, pip, dip, r * 1.0, r * 0.92)
        three, _ = capsule(p, dip, tip, r * 0.92, r * 0.80)
        digits = blend(digits, blend(blend(one, two, 0.0025), three, 0.0025), 0.0018)
    t1, _ = capsule(p, THUMB[1], THUMB[2], 0.0128, 0.0112)
    t2, _ = capsule(p, THUMB[2], THUMB[3], 0.0112, 0.0092)
    whole = blend(blend(palm, digits, 0.006), blend(t1, t2, 0.003), 0.004)
    wrist, _ = capsule(p, WRIST, CUFF, 0.0265, 0.0275)
    whole = blend(whole, wrist, 0.012)
    # The ball itself: nothing gets inside it.
    return np.maximum(whole, BALL + 0.0004 - np.linalg.norm(p, axis=-1))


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


def bowler():
    """The hand, and its picture."""
    verts, quads = surface(hand, (-0.175, -0.150, -0.215), (0.0, 0.140, 0.135), 0.0017)
    mesh = bpy.data.meshes.new("hand")
    mesh.from_pydata(verts.tolist(), [], quads.tolist())
    thing = bpy.data.objects.new("hand", mesh)
    bpy.context.scene.collection.objects.link(thing)
    bpy.context.view_layer.objects.active = thing
    thing.select_set(True)
    fewer = thing.modifiers.new("fewer", "DECIMATE")
    fewer.ratio = 4600 / (len(quads) * 2)
    bpy.ops.object.modifier_apply(modifier="fewer")
    mesh = thing.data
    mesh.calc_loop_triangles()
    pos = np.array([v.co for v in mesh.vertices])
    faces = np.array([t.vertices for t in mesh.loop_triangles])
    uvs = unwrap(pos, faces)
    vert, corner = faces.ravel(), np.arange(faces.size).reshape(-1, 3)
    normal = slope(hand, pos)
    # One point for each use of a vertex at its own place in the picture.
    key = np.concatenate([vert[:, None], np.round(uvs * 65536).astype(int)], 1)
    _, first, back = np.unique(key, axis=0, return_index=True, return_inverse=True)
    back = back.reshape(-1)
    p, n, uv, tris = pos[vert[first]], normal[vert[first]], uvs[first], back[corner]
    face = np.cross(p[tris[:, 1]] - p[tris[:, 0]], p[tris[:, 2]] - p[tris[:, 0]])
    if ((face * n[tris].sum(1)).sum(1) < 0).mean() > 0.5:
        tris = tris[:, ::-1]
    m = Model("hand", 0.018)
    m.add(p, n, uv, tris, HAND, PLAIN)
    return m, hand_picture(p, uv, tris)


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
    f = lambda s, k, o=3: fbm(q[:, 0] * k + q[:, 2] * k * 0.6, q[:, 1] * k + q[:, 2] * k * 0.5, 4, 4, s, o)
    # Skin, redder at the joints and tips, with creases across the joints.
    skin = mix([0.70, 0.475, 0.365], [0.80, 0.585, 0.455], f(500, 12))
    for mcp, pip, dip, tip, r in FINGERS:
        for joint, strong in ((mcp, 0.35), (pip, 0.5), (dip, 0.4), (tip, 0.4)):
            near = np.exp(-((np.linalg.norm(q - joint, axis=1) / 0.0115) ** 2))
            skin = mix(skin, [0.71, 0.375, 0.29], near * strong)
        for a, b in ((mcp, dip), (pip, tip)):
            joint = pip if a is mcp else dip
            gap = (q - joint) @ unit(b - a)
            close = np.linalg.norm(q - joint, axis=1) < 0.014
            for o in (-0.0022, 0.0, 0.0021):
                skin *= (1 - 0.28 * close * np.exp(-(((gap - o) / 0.00055) ** 2)))[:, None]
        skin = nail(skin, q, dip, tip, r)
    skin = nail(skin, q, THUMB[2], THUMB[3], 0.0098)
    skin *= (0.90 + 0.18 * f(520, 70))[:, None]
    img = np.zeros((SIDE, SIDE, 3)) + [0.6, 0.42, 0.33]
    img[have] = skin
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
    out = unit(tip - (tip @ axis) * axis)
    side = np.cross(axis, out)
    rel = q - (tip + axis * 0.0012)
    x, y, h = rel @ side, rel @ axis, rel @ out
    shape = (np.abs(x / (r * 0.62)) ** 3 + np.abs(y / 0.0058) ** 3) ** (1 / 3)
    rim = np.exp(-(((shape - 1.0) / 0.09) ** 2)) * (h > 0)
    skin = skin * (1 - 0.35 * rim)[:, None]
    return mix(skin, [0.84, 0.64, 0.56], step(1.0, 0.9, shape) * (h > 0) * 0.8)


def main(path):
    balls = [
        ball(0, "ball-pink", [0.30, 0.0, 0.13], [0.98, 0.10, 0.42], [1.0, 0.72, 0.86]),
        ball(1, "ball-blue", [0.0, 0.06, 0.30], [0.03, 0.50, 0.98], [0.66, 0.95, 1.0]),
        ball(2, "ball-gold", [0.34, 0.10, 0.0], [1.0, 0.62, 0.04], [1.0, 0.95, 0.66]),
    ]
    made = [pin(), bowler()] + balls
    pictures = [png(img) for _, img in made]
    out = [b"LSPR", struct.pack("<IHB", 1, SIDE, len(pictures))]
    for one in pictures:
        out += [struct.pack("<I", len(one)), one]
    out.append(bytes([len(made)]))
    out += [m.packed() for m, _ in made]
    path.write_bytes(b"".join(out))
    print(f"pictures: {[len(p) for p in pictures]} bytes; {path.name}: {path.stat().st_size} bytes")


main(Path(sys.argv[sys.argv.index("--") + 1]))
