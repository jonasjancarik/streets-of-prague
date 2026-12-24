"""Bakes the fair-weather clouds of the native game's sky into public/e0af0444/cloud-bank.webp.

The picture holds one volume, 2400 m square and repeating, over the very pattern whose
shadows drift over the ground (rust/crates/sop-render/assets/cloud-r8.bin). Every texel is
the distance in metres to the nearest cloud surface, negative inside, so a ray can take long
steps through clear air (rust/shaders/sky_samples.wgsl reads it). Eight tiles, four across
and two down, hold four heights each in red, green, blue and alpha; a tile's last height is
the next tile's first.
Run: uv run --with numpy --with scipy --with pillow python assets/sky/cloud_volume.py [OUT]
"""
import sys
from pathlib import Path
import numpy as np
from PIL import Image
from scipy import ndimage as nd

ROOT = Path(__file__).resolve().parents[2]
SPAN, BOTTOM, DEPTH, LEVELS = 2400., 930., 360., 25
WIDTH, HEIGHT, ACROSS, DOWN, BORDER = 2760, 1610, 4, 2, 3
KNEE, REACH = 45., 260.                     # metres: how a distance is packed into a byte
N, NZ, BELOW = 512, 86, 5                  # working grid; layers under the base
CELL, STEP = SPAN / N, DEPTH / (NZ - BELOW - 5)
rng = np.random.default_rng(5)

def pack(d):
    x = np.clip(d, -REACH, REACH)
    return .5 + .5 * np.arcsinh(x / KNEE) / np.arcsinh(REACH / KNEE)

def noise(cells, seed):
    """Smooth 3D noise in -1..1 that repeats over the span; its cells are cubes."""
    layers = max(4, int(np.ceil(NZ * STEP / (SPAN / cells))) + 3)
    a = np.random.default_rng(seed).uniform(-1, 1, (layers, cells, cells)).astype('f4')
    z = np.arange(NZ) * STEP / (SPAN / cells) + 1
    x = np.arange(N) * cells / N
    out = np.empty((NZ, N, N), 'f4')
    j, i = np.meshgrid(x, x, indexing='ij')
    for k in range(NZ):
        k0 = int(z[k]); t = z[k] - k0; t = t * t * (3 - 2 * t)
        plane = a[k0] * (1 - t) + a[k0 + 1] * t
        out[k] = nd.map_coordinates(plane, [j, i], order=3, mode='grid-wrap')
    return out

rank = np.frombuffer((ROOT / 'rust/crates/sop-render/assets/cloud-r8.bin').read_bytes(), 'uint8').reshape(256, 256) / 255.
texel = (np.arange(N) + .5) / N * 256 - .5
rank = nd.map_coordinates(nd.gaussian_filter(rank, 1.2, mode='wrap'), np.meshgrid(texel, texel, indexing='ij'), order=3, mode='grid-wrap')
def edge(mask):
    return nd.distance_transform_edt(np.pad(mask, N // 2, mode='wrap'))[N // 2:-(N // 2), N // 2:-(N // 2)] * CELL
FROM = .71
depth_in = edge(rank > FROM)                # metres inside the shaded patch

# A cumulus is a heap of turrets: large domes on the patch, smaller ones budding from their
# flanks and tops, and smaller again from those.
body = np.full((NZ, N, N), 1e3, 'f4')
zs = (np.arange(NZ) - BELOW) * STEP          # metres above the base
def add(x, y, z, r, squash=1.):
    pad = r + 16
    i0, i1 = int((x - pad) / CELL), int((x + pad) / CELL) + 2
    j0, j1 = int((y - pad) / CELL), int((y + pad) / CELL) + 2
    k0, k1 = max(0, int((z - pad) / STEP) + BELOW), min(NZ, int((z + pad) / STEP) + BELOW + 2)
    if k1 <= k0: return
    X = np.arange(i0, i1) * CELL - x; Y = np.arange(j0, j1) * CELL - y; Z = (zs[k0:k1] - z) * squash
    d = np.sqrt(X[None, None]**2 + Y[None, :, None]**2 + Z[:, None, None]**2).astype('f4') - r
    ix = np.ix_(np.arange(k0, k1), np.arange(j0, j1) % N, np.arange(i0, i1) % N)
    body[ix] = np.minimum(body[ix], d)

taken = []
order = np.argwhere(depth_in > 9)
rng.shuffle(order)
for want in (110, 80, 55, 38, 26, 17):
    for j, i in order:
        e = depth_in[j, i]
        if e < want * .72: continue
        r = want * rng.uniform(.85, 1.15); x, y = i * CELL, j * CELL
        ok = True
        for (a, b, q) in taken:
            dx, dy = (a - x + SPAN / 2) % SPAN - SPAN / 2, (b - y + SPAN / 2) % SPAN - SPAN / 2
            if dx * dx + dy * dy < (.62 * (q + r))**2: ok = False; break
        if not ok: continue
        taken.append((x, y, r))
        lift = rng.uniform(.10, .55) * r * min(1.5, e / want)
        add(x, y, lift, r, 1.08)
        if want > 60 and rng.random() < .6:       # some grow a tower
            r2 = r * rng.uniform(.6, .8); lift2 = lift + r * rng.uniform(.75, 1.25)
            add(x + rng.uniform(-.3, .3) * r, y + rng.uniform(-.3, .3) * r, min(lift2, 300 - r2), r2)
        for _ in range(9 if want > 30 else 5):
            up = rng.uniform(-.15, 1.); turn = rng.uniform(0, 2 * np.pi); flat = np.sqrt(max(0, 1 - up * up))
            q = r * rng.uniform(.28, .55)
            a, b, h = x + np.cos(turn) * flat * r * .86, y + np.sin(turn) * flat * r * .86, lift + up * r * .92
            add(a, b, h, q)
            if q < 13: continue
            for _ in range(6):
                u2 = rng.uniform(-.2, 1.); t2 = rng.uniform(0, 2 * np.pi); f2 = np.sqrt(max(0, 1 - u2 * u2)); s = q * rng.uniform(.28, .5)
                add(a + np.cos(t2) * f2 * q * .88, b + np.sin(t2) * f2 * q * .88, h + u2 * q * .92, s)
print('turrets', len(taken))

# Distances away from the domes, then the condensation level and the torn edges.
inside = body < 0
wrapped = np.pad(inside, ((0, 0), (N // 4, N // 4), (N // 4, N // 4)), mode='wrap')
cut = (slice(None), slice(N // 4, -(N // 4)), slice(N // 4, -(N // 4)))
out = nd.distance_transform_edt(~wrapped, sampling=(STEP, CELL, CELL))[cut] - CELL / 2
inn = nd.distance_transform_edt(wrapped, sampling=(STEP, CELL, CELL))[cut] - CELL / 2
d = np.where(inside, -inn, out).astype('f4')
near = body < 14
d[near] = np.where(inside[near], np.maximum(d[near], body[near]), body[near])
soft = noise(20, 1); mid = noise(48, 2); small = noise(110, 3); fine = noise(230, 4)
h = zs[:, None, None]
torn = 13 * soft + 10 * mid + 7.5 * np.abs(small) - 3 + 4.5 * fine
low = np.clip(1 - h / 90, 0, 1)              # the lower edges fray, the tops keep their curls
d = d + torn * (.75 + .7 * low)
floor = 7 * soft + 4 * mid - h + 8
d = np.maximum(d, floor)                     # flat, slightly uneven base
d = nd.gaussian_filter(d, (.6, .6, .6), mode=('nearest', 'wrap', 'wrap'))
print('plan cover', (d.min(0) < 0).mean().round(3), 'top', [round(float((d[k] < 0).mean()), 3) for k in range(0, NZ, 10)])

iw, ih = WIDTH // ACROSS - 2 * BORDER, HEIGHT // DOWN - 2 * BORDER
gx = (np.arange(-BORDER, iw + BORDER) + .5) / iw * N; gy = (np.arange(-BORDER, ih + BORDER) + .5) / ih * N
jj, ii = np.meshgrid(gy, gx, indexing='ij')
planes = []
for l in range(LEVELS):
    z = l / (LEVELS - 1) * DEPTH / STEP + 1.     # one layer under the base is the first height
    k = int(z); t = z - k
    p = d[min(k, NZ - 1)] * (1 - t) + d[min(k + 1, NZ - 1)] * t
    planes.append(nd.map_coordinates(p, [jj, ii], order=3, mode='grid-wrap'))
atlas = np.empty((HEIGHT, WIDTH, 4), 'uint8')
th, tw = HEIGHT // DOWN, WIDTH // ACROSS
for tile in range(8):
    y, x = tile // ACROSS * th, tile % ACROSS * tw
    for ch in range(4):
        atlas[y:y + th, x:x + tw, ch] = np.uint8(np.clip(pack(planes[tile * 3 + ch]), 0, 1) * 255 + .5)
out = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'public/e0af0444/cloud-bank.webp'
pending = out.with_suffix('.tmp')
Image.fromarray(atlas).save(pending, format='WEBP', quality=90, method=5, exact=True, alpha_quality=100)
pending.replace(out)
got = np.asarray(Image.open(out).convert('RGBA')).astype(int)
print(out, out.stat().st_size, 'worst step', np.abs(got - atlas).max(axis=(0, 1)), 'mean', np.abs(got - atlas).mean(axis=(0, 1)).round(2))
