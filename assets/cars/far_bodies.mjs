// The cars seen from above and further down the street, cut down from the close street
// bodies, so that a parked car keeps its shape, lamps and wheels when it changes model.
//
//   node assets/cars/far_bodies.mjs
//
// Run after the packets in rust/assets (street-road, street-extra, street-old, formed-sedan,
// formed-coupe) or the kit (kit.py) change. For each class: glass becomes opaque dark panes, every triangle
// that no camera above the road can see goes (drawn from many directions into an id
// buffer), the rest turns its front to those cameras and is simplified with
// meshoptimizer, wheels and body apart. sop-world's models/traffic/far.rs reads the result.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { gunzipSync, gzipSync } from 'node:zlib';
import { MeshoptSimplifier } from 'meshoptimizer';

const root = new URL('../../', import.meta.url);
const CLASSES = ['hatch', 'sedan', 'suv', 'van', 'coupe', 'estate', 'taxi', 'pickup', 'mini', 'mpv', 'smallvan', 'classic', 'hatch_old', 'estate_old'];
const INPUTS = ['street-road', 'street-extra', 'formed-sedan', 'formed-coupe', 'street-old'];
const WHEEL = 120, BODY = 1750; // triangles for one wheel and for all the rest
// Rebuilt bodies (estate.py) keep their wheels, lamps, grille and mirrors out here as well.
const FULLER = { estate: [420, 6400], hatch: [420, 6400], suv: [420, 6400, 1330], van: [420, 6400, 1330] }; // wheel, body and, where the lamps and black parts need the room, a leaner small body
// Every class again, for cars about seventy pixels long and less.
const SMALL = 1000, SMALL_FULLER = 1400;
const WINDOW = [0.0129, 0.0212, 0.0296]; // #1e2830, linear
const PLATE = [0.62, 0.64, 0.61], LENS = [0.20, 0.23, 0.25], RED = [0.22, 0.012, 0.014];
// Part, triangles and error: bars, box or ladder, wheel trims, steel wheels, both liveries.
const FITTED = [[1, 60, .03], [2, 130, .03], [3, 120, .04], [4, 120, .04], [14, 380, .012], [15, 240, .01]];
const JOIN = .011; // metres between paint panels to close
const SIZE = 640;

await MeshoptSimplifier.ready;
MeshoptSimplifier.useExperimentalFeatures = true;

function bodies() {
  const all = new Map();
  for (const name of INPUTS) {
    const raw = gunzipSync(readFileSync(new URL(`rust/assets/${name}-v1.bin.gz`, root)));
    const json = raw.readUInt32LE(12), meta = JSON.parse(raw.subarray(64, 64 + json));
    const list = meta.bodies ?? [{ ...meta, class: name.slice(7), vertex_offset: 0, vertex_count: raw.readUInt32LE(16),
      index_offset: raw.readUInt32LE(16) * 52, index_count: raw.readUInt32LE(20) }];
    for (const b of list) {
      const at = 64 + json;
      const v = new Float32Array(raw.buffer.slice(raw.byteOffset + at + b.vertex_offset, raw.byteOffset + at + b.vertex_offset + b.vertex_count * 52));
      const i = new Uint32Array(raw.buffer.slice(raw.byteOffset + at + b.index_offset, raw.byteOffset + at + b.index_offset + b.index_count * 4));
      all.set(b.class + (name === 'street-old' ? '_old' : ''), { v, i, glass: b.groups[0].count, lamp: b.headlamp });
    }
  }
  return all;
}

// How much of each triangle shows, counted in pixels: positive from its front, negative
// from its back. Directions run from just above the road to straight overhead.
function seen(v, idx) {
  const n = idx.length / 3, front = new Float64Array(n), back = new Float64Array(n);
  const depth = new Float32Array(SIZE * SIZE), id = new Int32Array(SIZE * SIZE), scale = SIZE / 7;
  const views = [[0, 90]];
  for (const [up, count] of [[3, 24], [16, 20], [35, 12], [60, 8]]) for (let k = 0; k < count; k++) views.push([360 * (k + .5) / count, up]);
  for (const [turn, up] of views) {
    const a = turn * Math.PI / 180, e = up * Math.PI / 180;
    const d = [Math.cos(a) * Math.cos(e), Math.sin(e), Math.sin(a) * Math.cos(e)]; // towards the eye
    const r = [-Math.sin(a), 0, Math.cos(a)];
    const u = [d[1] * r[2] - d[2] * r[1], d[2] * r[0] - d[0] * r[2], d[0] * r[1] - d[1] * r[0]].map((x) => -x);
    depth.fill(-Infinity); id.fill(-1);
    const px = new Float32Array(v.length / 13 * 3);
    for (let i = 0, j = 0; i < v.length; i += 13, j += 3) {
      const x = v[i], y = v[i + 1] - .8, z = v[i + 2];
      px[j] = (x * r[0] + z * r[2]) * scale + SIZE / 2;
      px[j + 1] = (x * u[0] + y * u[1] + z * u[2]) * scale + SIZE / 2;
      px[j + 2] = x * d[0] + y * d[1] + z * d[2];
    }
    for (let t = 0; t < n; t++) {
      const [A, B, C] = [idx[t * 3] * 3, idx[t * 3 + 1] * 3, idx[t * 3 + 2] * 3];
      const area = (px[B] - px[A]) * (px[C + 1] - px[A + 1]) - (px[C] - px[A]) * (px[B + 1] - px[A + 1]);
      if (Math.abs(area) < 1e-9) continue;
      const x0 = Math.max(0, Math.ceil(Math.min(px[A], px[B], px[C]) - .5)), x1 = Math.min(SIZE - 1, Math.floor(Math.max(px[A], px[B], px[C]) - .5));
      const y0 = Math.max(0, Math.ceil(Math.min(px[A + 1], px[B + 1], px[C + 1]) - .5)), y1 = Math.min(SIZE - 1, Math.floor(Math.max(px[A + 1], px[B + 1], px[C + 1]) - .5));
      for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) {
        const X = x + .5, Y = y + .5;
        const wa = ((px[B] - X) * (px[C + 1] - Y) - (px[C] - X) * (px[B + 1] - Y)) / area;
        const wb = ((px[C] - X) * (px[A + 1] - Y) - (px[A] - X) * (px[C + 1] - Y)) / area;
        if (wa < 0 || wb < 0 || wa + wb > 1) continue;
        const z = wa * px[A + 2] + wb * px[B + 2] + (1 - wa - wb) * px[C + 2], at = y * SIZE + x;
        if (z > depth[at]) { depth[at] = z; id[at] = t; }
      }
    }
    const face = new Int8Array(n);
    for (let t = 0; t < n; t++) {
      const [A, B, C] = [idx[t * 3] * 13, idx[t * 3 + 1] * 13, idx[t * 3 + 2] * 13];
      const e1 = [0, 1, 2].map((k) => v[B + k] - v[A + k]), e2 = [0, 1, 2].map((k) => v[C + k] - v[A + k]);
      const g = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
      face[t] = Math.sign(g[0] * d[0] + g[1] * d[1] + g[2] * d[2]);
    }
    for (const t of id) if (t >= 0) (face[t] >= 0 ? front : back)[t]++;
  }
  return { front, back };
}

function simplify(triangles, target, error, join, care = 1) {
  // One vertex per place, colour and tag, with the mean normal of the panels that meet there.
  const map = new Map(), rows = [], index = new Uint32Array(triangles.length);
  // Panels stop a few millimetres short of one another. Closed up, their open edges move
  // together instead of parting into black gaps.
  if (join) {
    const place = (r) => r.slice(0, 3).map((x) => Math.round(x * 2000)).join(), edges = new Map(), rims = new Map();
    triangles.forEach((r, i) => {
      if (r[9] !== 1 && (join === true || r[6] !== WINDOW[0])) return;
      const n = triangles[i - i % 3 + (i + 1) % 3], key = [place(r), place(n)].sort().join(' ');
      edges.set(key, edges.has(key) ? null : [r, n]);
    });
    for (const pair of edges.values()) if (pair) for (const [r, n] of [pair, [pair[1], pair[0]]]) {
      const key = place(r);
      if (!rims.has(key)) rims.set(key, { at: r.slice(0, 3), beside: new Set() });
      rims.get(key).beside.add(place(n));
    }
    const list = [...rims.entries()], moved = new Map(), taken = new Set();
    const pairs = [];
    for (let i = 0; i < list.length; i++) for (let j = i + 1; j < list.length; j++) {
      const [p, q] = [list[i][1].at, list[j][1].at], d = Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2]);
      if (d < (join === true ? JOIN : join) && !list[i][1].beside.has(list[j][0])) pairs.push([d, i, j]);
    }
    for (const [, i, j] of pairs.sort((x, y) => x[0] - y[0])) {
      if (taken.has(i) || taken.has(j)) continue;
      taken.add(i); taken.add(j);
      const mid = [0, 1, 2].map((c) => (list[i][1].at[c] + list[j][1].at[c]) / 2);
      moved.set(list[i][0], mid); moved.set(list[j][0], mid);
    }
    triangles = triangles.map((r) => (moved.has(place(r)) ? [...moved.get(place(r)), ...r.slice(3)] : r));
  }
  triangles.forEach((r, i) => {
    const key = [...r.slice(0, 3).map((x) => Math.round(x * 2000)), ...r.slice(6, 9).map((c) => Math.round(Math.sqrt(c) * 7)), r[9]].join();
    let k = map.get(key);
    if (k === undefined) { map.set(key, k = rows.length); rows.push([...r]); }
    else for (let c = 3; c < 6; c++) rows[k][c] += r[c];
    index[i] = k;
  });
  for (const r of rows) { const l = Math.hypot(r[3], r[4], r[5]) || 1; for (let c = 3; c < 6; c++) r[c] /= l; }
  const pos = new Float32Array(rows.flatMap((r) => r.slice(0, 3)));
  const attr = new Float32Array(rows.flatMap((r) => [...r.slice(3, 6), ...r.slice(6, 9).map((c) => Math.sqrt(c)), r[9]]));
  let kept = index;
  // Small loose fittings go first, then edges collapse until the budget or the error ends it.
  const [out, reached] = MeshoptSimplifier.simplifyWithAttributes(kept, pos, 3, attr, 7, [.35, .35, .35, 1.6, 1.6, 1.6, 2].map((w) => w * care), null, Math.min(target * 3, kept.length), error, ['Prune', 'Permissive', 'ErrorAbsolute']);
  kept = out;
  return { rows, index: kept, reached };
}

// A lamp is a few thin strips behind a cover, and the first thing to collapse. Stand one
// flat light in for each (tags 2, 4 ahead and 6, 8 behind), no larger than twice its glow,
// so that a car's lights still show down the street and from above.
function lamps(lit) {
  const rows = [], index = [];
  for (const tag of [2, 4, 6, 8]) {
    const list = lit.filter((r) => r[9] === tag);
    assert(list.length, 'lamp ' + tag);
    const n = [0, 0, 0], mid = [0, 0, 0], tint = [0, 0, 0];
    let area = 0;
    for (let t = 0; t < list.length; t += 3) {
      const [a, b, c] = list.slice(t, t + 3), e = [0, 1, 2].map((k) => b[k] - a[k]), f = [0, 1, 2].map((k) => c[k] - a[k]);
      const w = Math.hypot(e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]) / 2;
      area += w;
      for (let k = 0; k < 3; k++) { n[k] += w * (a[3 + k] + b[3 + k] + c[3 + k]) / 3; mid[k] += w * (a[k] + b[k] + c[k]) / 3; tint[k] += w * a[6 + k]; }
    }
    n[1] *= .3; if (n[0] * (tag <= 4 ? 1 : -1) < 0) n[0] *= -1;
    const l = Math.hypot(...n), out = n.map((x) => x / l), flat = Math.hypot(out[0], out[2]);
    const along = [-out[2] / flat, 0, out[0] / flat];
    const up = [out[1] * along[2] - out[2] * along[1], out[2] * along[0] - out[0] * along[2], out[0] * along[1] - out[1] * along[0]];
    if (up[1] < 0) for (let k = 0; k < 3; k++) { up[k] *= -1; along[k] *= -1; }
    const at = mid.map((x) => x / area), dot = (r, d) => d[0] * (r[0] - at[0]) + d[1] * (r[1] - at[1]) + d[2] * (r[2] - at[2]);
    const span = (d) => { const x = list.map((r) => dot(r, d)); return [Math.min(...x), Math.max(...x)]; };
    const [x0, x1] = span(along), [y0, y1] = span(up), top = Math.max(...list.map((r) => dot(r, out)));
    const tall = Math.min(y1 - y0, Math.max(.035, 2 * area / (x1 - x0))), y = Math.max(y0, Math.min(y1 - tall, -tall / 2));
    const first = rows.length;
    for (const [u, h] of [[x0, y], [x1, y], [x1, y + tall], [x0, y + tall]])
      rows.push([0, 1, 2].map((k) => at[k] + along[k] * u + up[k] * h + out[k] * (top + .004)).concat(out, tint.map((x) => x / area), tag));
    const [a, b, , d] = rows.slice(first), e = [0, 1, 2].map((k) => b[k] - a[k]), f = [0, 1, 2].map((k) => d[k] - a[k]);
    const front = (e[1] * f[2] - e[2] * f[1]) * out[0] + (e[0] * f[1] - e[1] * f[0]) * out[2] > 0;
    index.push(...(front ? [0, 1, 2, 0, 2, 3] : [0, 2, 1, 0, 3, 2]).map((k) => first + k));
  }
  return { rows, index };
}

// On a rebuilt body the cover is opaque out here, and the lit guides behind it are pressed
// on to its face, so the lamp keeps its own outline round the corner of the car.
function guides(lit, cover) {
  const faces = [];
  for (let t = 0; t < cover.length; t += 3) {
    const [a, b, c] = cover.slice(t, t + 3), n = [3, 4, 5].map((k) => (a[k] + b[k] + c[k]) / 3), l = Math.hypot(...n);
    faces.push({ at: [0, 1, 2].map((k) => (a[k] + b[k] + c[k]) / 3), n: n.map((x) => x / l) });
  }
  const moved = lit.map((r) => {
    let best = null, least = Infinity;
    for (const f of faces) {
      const d = [0, 1, 2].map((k) => r[k] - f.at[k]), up = d[0] * f.n[0] + d[1] * f.n[1] + d[2] * f.n[2];
      const side = d[0] ** 2 + d[1] ** 2 + d[2] ** 2 - .9 * up * up;
      if (side < least) { least = side; best = [f, up]; }
    }
    return [...[0, 1, 2].map((k) => r[k] + best[0].n[k] * (.006 - best[1])), ...best[0].n, ...r.slice(6)];
  });
  // Pressed flat, the sides of a guide have no width left.
  const kept = [];
  for (let t = 0; t < moved.length; t += 3) {
    const [a, b, c] = moved.slice(t, t + 3), e = [0, 1, 2].map((k) => b[k] - a[k]), f = [0, 1, 2].map((k) => c[k] - a[k]);
    const g = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
    if (Math.hypot(...g) < 4e-6) continue;
    kept.push(...(g[0] * a[3] + g[1] * a[4] + g[2] * a[5] > 0 ? [a, b, c] : [a, c, b]));
  }
  return simplify(kept, 220, .004);
}

bodies.cache = bodies();
// The parts of the kit that still show from above and down the street, tagged 16, 32 …
const kits = (() => {
  const raw = gunzipSync(readFileSync(new URL('rust/assets/street-kit-v1.bin.gz', root))), out = new Map();
  let at = 8;
  for (const kind of CLASSES) {
    const n = raw.readUInt32LE(at), m = raw.readUInt32LE(at + 4); at += 8;
    const v = new Float32Array(raw.buffer.slice(raw.byteOffset + at, raw.byteOffset + at + n * 52)); at += n * 52;
    const i = new Uint32Array(raw.buffer.slice(raw.byteOffset + at, raw.byteOffset + at + m * 4)); at += m * 4;
    out.set(kind, FITTED.map(([part, target, error], k) => {
      const list = [];
      for (let t = 0; t < m; t += 3) if (Math.floor(v[i[t] * 13 + 12] / 16) === part)
        for (let c = 0; c < 3; c++) { const q = i[t + c] * 13; const lift = part > 13 ? .016 : 0; list.push([v[q], v[q + 1], v[q + 2] + lift * Math.sign(v[q + 5]) * +(Math.abs(v[q + 5]) > .5), ...v.subarray(q + 3, q + 9), 16 * (k + 1)]); }
      return list.length ? simplify(list, target, error) : null;
    }).filter(Boolean));
  }
  return out;
})();
const packed = [], small = [], report = {};
for (const kind of CLASSES) {
  const { v, i, glass, lamp } = bodies.cache.get(kind);
  const code = (k) => Math.round((v[k * 13 + 12] % 1) * 16), keep = [];
  for (let t = 0; t < i.length; t += 3) {
    const a = i[t] * 13;
    if (t >= glass && code(i[t]) === 8 && !FULLER[kind]) continue; // the clear cover over a lamp
    if (v[a + 11] === 13) continue; // the cabin, behind panes that are now opaque
    keep.push(i[t], i[t + 1], i[t + 2]);
  }
  // Shut lines and weather strips are thinner than a pixel out here; simplified, they
  // only leave black splinters on the paint.
  const hair = (t) => {
    const p = [0, 1, 2].map((k) => keep[t + k] * 13);
    if (v[p[0] + 11] < 0 || Math.floor(v[p[0] + 12]) % 16 || v[p[0] + 6] + v[p[0] + 7] + v[p[0] + 8] > .3) return false;
    const e = [0, 1, 2].map((k) => [0, 1, 2].map((c) => v[p[(k + 1) % 3] + c] - v[p[k] + c]));
    const cross = Math.hypot(e[0][1] * e[1][2] - e[0][2] * e[1][1], e[0][2] * e[1][0] - e[0][0] * e[1][2], e[0][0] * e[1][1] - e[0][1] * e[1][0]);
    return cross / Math.max(...e.map((x) => Math.hypot(...x))) < .0065;
  };
  const panes = new Set(Array.from(i.subarray(glass)));
  const { front, back } = seen(v, keep);
  const wheels = [[], [], [], []], shell = [], lit = [];
  const axles = [1, -1].map((side) => {
    let lo = Infinity, hi = -Infinity;
    for (const k of keep) if (v[k * 13 + 11] < 0 && v[k * 13] * side > 0) { lo = Math.min(lo, v[k * 13]); hi = Math.max(hi, v[k * 13]); }
    return (lo + hi) / 2;
  });
  for (let t = 0; t < keep.length; t += 3) {
    const f = front[t / 3], b = back[t / 3];
    const glows = v[keep[t] * 13 + 11] >= 0 && [2, 4, 6, 8].includes(Math.floor(v[keep[t] * 13 + 12]) % 16);
    if (!glows && (f + b < 3 || hair(t))) continue;
    const flip = b > f, order = flip ? [2, 1, 0] : [0, 1, 2];
    const a = keep[t] * 13, wheel = v[a + 11] < 0;
    const list = wheel ? wheels[(v[a] > 0 ? 0 : 2) + (v[a + 2] > 0 ? 1 : 0)] : glows ? lit : shell;
    // Turn the normals of a flipped sheet unless they already agree with its new front.
    const p = order.map((k) => keep[t + k] * 13);
    const e1 = [0, 1, 2].map((k) => v[p[1] + k] - v[p[0] + k]), e2 = [0, 1, 2].map((k) => v[p[2] + k] - v[p[0] + k]);
    const g = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
    for (const q of p) {
      const own = Math.floor(v[q + 12]) % 16, cover = panes.has(q / 13) && code(q / 13) === 8, plate = v[q + 11] >= 5 && v[q + 11] <= 11;
      const s = g[0] * v[q + 3] + g[1] * v[q + 4] + g[2] * v[q + 5] < 0 ? -1 : 1;
      let tint = cover ? (v[q] > 0 ? LENS : RED) : panes.has(q / 13) ? WINDOW : plate ? PLATE : [v[q + 6], v[q + 7], v[q + 8]];
      // Without its clear cover a headlamp is a dark hole. Put the shine of the cover back.
      if (own !== 1 && !FULLER[kind] && Math.hypot(v[q] - lamp[0], (v[q + 1] - lamp[2]) * 1.6, Math.abs(v[q + 2]) - lamp[1]) < .2) tint = tint.map((c, k) => c * .5 + [.30, .34, .36][k] * .5);
      // The lining of a wheel arch ends on the same edge as the wing. Set it back so that it
      // can't show through once both have fewer corners.
      const well = !wheel && own === 0 && v[q + 1] < 1 && axles.some((x) => Math.hypot(v[q] - x, v[q + 1] - .33) < .47) && Math.abs(v[q + 2]) > .5;
      list.push([v[q], v[q + 1], v[q + 2] - (well ? .035 * Math.sign(v[q + 2]) : 0), s * v[q + 3], s * v[q + 4], s * v[q + 5], ...tint, own]);
    }
  }
  const [tyre, body] = FULLER[kind] ?? [WHEEL, BODY];
  const cover = FULLER[kind] && shell.filter((r) => r[6] === LENS[0] || r[6] === RED[0]);
  const full = [simplify(shell, body, body > BODY ? .02 : .06, true), ...wheels.map((w) => simplify(w, tyre, body > BODY ? .02 : .05))];
  const lights = cover ? guides(lit, cover) : lamps(lit);
  // Lamps and grille of a rebuilt body thin out by themselves, or the paint swallows them.
  const { rest: flat, solids } = fittings(shell.map(plain), kind === 'taxi'), [face, skin] = [[], []];
  for (let t = 0; t < flat.length; t += 3) {
    const r = flat[t], hue = cover && r[9] !== 1 && r[6] !== WINDOW[0] && (r[0] > 1.6 || r[0] < -1.7) && r[1] > .25;
    (hue ? face : skin).push(...flat.slice(t, t + 3));
  }
  const least = [coarse(skin, cover ? FULLER[kind][2] ?? SMALL_FULLER : SMALL), ...solids, ...(face.length ? [simplify(face, 200, .03, false, .5)] : []), ...wheels.map(disc)];
  report[kind] = { full: write(packed, [...full, lights, ...kits.get(kind)]), small: write(small, [...least, cover ? thin(lights) : lights, ...kits.get(kind).map(thin)]),
    seen: (shell.length + wheels.flat().length) / 3, parts: [full, least].map((all) => all.map((p) => p.index.length / 3)), error: +full[0].reached.toFixed(4) };
  console.log(kind, JSON.stringify(report[kind]));
}

// Glass, its black frames and its seals are one dark band from sixty metres.
function plain(r) {
  if (r[9] === 1 || r[6] * .3 + r[7] * .59 + r[8] * .11 > .06) return r;
  return [...r.slice(0, 6), ...(r[1] > .82 ? WINDOW : [.012, .013, .014]), r[9]];
}

// Each pass welds what the last one brought together, and so gets further.
// The weights of colour and normal stay high, or windows and highlights smear.
function coarse(list, target) {
  let part = simplify(list, 2 * target, .05, .016, .9);
  for (const error of [.08, .11, .14]) if (part.index.length / 3 > target) part = simplify(Array.from(part.index, (k) => part.rows[k]), target, error, .02, .9);
  return part;
}

// Door mirrors and a taxi's sign stand clear of the body and are the first things a
// simplifier drops, often on one side only. Take them out and put a plain solid in for each.
function fittings(list, taxi) {
  const top = Math.max(...list.map((r) => r[1])), rest = [], out = { 1: [], [-1]: [], sign: [] };
  // The tip of a mirror is the widest place of the car. The body's own width is measured
  // away from it, shoulders included.
  const near = (p, tip) => Math.abs(p[0] - tip[0]) < .24 && Math.abs(p[1] - tip[1]) < .17;
  const tips = {}, walls = {};
  for (const side of [1, -1]) {
    const mine = list.filter((r) => r[2] * side > 0);
    tips[side] = mine.filter((r) => r[1] > .78 && r[0] > 0).reduce((a, r) => (r[2] * side > a[2] * side ? r : a));
    walls[side] = Math.max(...mine.filter((r) => !near(r, tips[side])).map((r) => Math.abs(r[2])));
    assert(Math.abs(tips[side][2]) > walls[side] + .04, 'door mirror stands out');
  }
  for (let t = 0; t < list.length; t += 3) {
    const p = list.slice(t, t + 3), mid = [0, 1, 2].map((k) => (p[0][k] + p[1][k] + p[2][k]) / 3), side = mid[2] > 0 ? 1 : -1;
    const sign = taxi && mid[1] > top - .125 && Math.abs(mid[2]) < .35;
    (sign ? out.sign : near(mid, tips[side]) && Math.abs(mid[2]) > walls[side] - .005 ? out[side] : rest).push(...p);
  }
  const solids = [1, -1].map((side) => {
    const p = out[side];
    assert(p.length > 9, 'door mirror');
    const paint = p.filter((r) => r[9] === 1).length * 3 > p.length;
    return solid(p, { inner: walls[side] - .07, side, tint: paint ? [1, 1, 1] : [.014, .015, .016], tag: +paint, back: WINDOW, nose: .62 });
  });
  if (taxi) solids.push(solid(out.sign, { tint: [.80, .78, .70], tag: 0, nose: .9 }));
  return { rest, solids };
}

// A box round some triangles, narrowed towards its front by `nose`.
function solid(list, { inner, side, tint, tag, back, nose }) {
  const lo = [0, 1, 2].map((k) => Math.min(...list.map((r) => r[k]))), hi = [0, 1, 2].map((k) => Math.max(...list.map((r) => r[k])));
  if (side > 0) lo[2] = inner; else if (side) hi[2] = -inner;
  const mid = [0, 1, 2].map((k) => (lo[k] + hi[k]) / 2), rows = [], index = [];
  const at = (x, y, z) => [x ? hi[0] : lo[0], ...[[y, 1], [z, 2]].map(([h, k]) => mid[k] + ((h ? hi : lo)[k] - mid[k]) * (x ? nose : 1))];
  for (const [n, corners] of [[[-1, 0, 0], [[0, 0, 0], [0, 1, 0], [0, 1, 1], [0, 0, 1]]], [[1, 0, 0], [[1, 0, 0], [1, 0, 1], [1, 1, 1], [1, 1, 0]]],
    [[0, 1, 0], [[0, 1, 0], [1, 1, 0], [1, 1, 1], [0, 1, 1]]], [[0, -1, 0], [[0, 0, 0], [0, 0, 1], [1, 0, 1], [1, 0, 0]]],
    [[0, 0, 1], [[0, 0, 1], [0, 1, 1], [1, 1, 1], [1, 0, 1]]], [[0, 0, -1], [[0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0]]]]) {
    if (side && n[2] === -side) continue;
    const first = rows.length, pane = back && n[0] < 0;
    for (const c of corners) rows.push([...at(...c), ...n, ...(pane ? back : tint), pane ? 0 : tag]);
    index.push(...frontwards(rows, first, n));
  }
  return { rows, index };
}

// Two triangles of a quad, turned so that their front faces along n.
function frontwards(rows, k, n) {
  const e = [0, 1, 2].map((c) => rows[k + 1][c] - rows[k][c]), f = [0, 1, 2].map((c) => rows[k + 2][c] - rows[k][c]);
  const up = (e[1] * f[2] - e[2] * f[1]) * n[0] + (e[2] * f[0] - e[0] * f[2]) * n[1] + (e[0] * f[1] - e[1] * f[0]) * n[2] > 0;
  return up ? [k, k + 1, k + 2, k, k + 2, k + 3] : [k, k + 2, k + 1, k, k + 3, k + 2];
}

// A tyre and a rim, plain and round. Its segments are by turns lighter and darker than the
// real rim, as spokes and the gaps between them.
function disc(list) {
  const lo = [0, 1, 2].map((k) => Math.min(...list.map((r) => r[k]))), hi = [0, 1, 2].map((k) => Math.max(...list.map((r) => r[k])));
  const side = Math.sign(lo[2] + hi[2]), radius = (hi[1] - lo[1]) / 2, x = (lo[0] + hi[0]) / 2, y = (lo[1] + hi[1]) / 2;
  const out = side > 0 ? hi[2] : lo[2], inside = side > 0 ? lo[2] : hi[2], n = 14, rows = [], index = [];
  const tone = [0, 0, 0];
  let area = 1e-9;
  for (let t = 0; t < list.length; t += 3) {
    const [a, b, c] = list.slice(t, t + 3), w = Math.abs((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]));
    if (Math.hypot((a[0] + b[0] + c[0]) / 3 - x, (a[1] + b[1] + c[1]) / 3 - y) > .68 * radius) continue;
    area += w;
    for (let k = 0; k < 3; k++) tone[k] += w * a[6 + k];
  }
  const ring = (k, z, normal, tint) => { for (let i = 0; i < n; i++) {
    const a = 2 * Math.PI * i / n, c = Math.cos(a), s = Math.sin(a);
    rows.push([x + c * radius * k, y + s * radius * k, z, ...normal(c, s), ...tint, 0]);
  } };
  const RUBBER = [.012, .012, .013], face = () => [0, 0, side];
  ring(1, inside, (c, s) => [c, s, 0], RUBBER); ring(1, out - side * .015, (c, s) => [c, s, 0], RUBBER);
  ring(.98, out, face, RUBBER); ring(.72, out, face, RUBBER);
  const quad = (a, b, c, d) => index.push(...(side > 0 ? [a, b, c, a, c, d] : [a, c, b, a, d, c]));
  for (const [p, q] of [[0, 1], [2, 3]]) for (let i = 0; i < n; i++) {
    const j = (i + 1) % n;
    quad(p * n + i, p * n + j, q * n + j, q * n + i);
  }
  for (let i = 0; i < n; i++) {
    const first = rows.length, tint = tone.map((c) => Math.min(1, c / area * (i % 2 ? .28 : 1.35)));
    for (const [k, turn] of [[.72, i], [.72, i + 1], [.03, i + 1], [.03, i]]) {
      const a = 2 * Math.PI * turn / n;
      rows.push([x + Math.cos(a) * radius * k, y + Math.sin(a) * radius * k, out - side * (k > .5 ? .004 : .03), 0, 0, side, ...tint, 0]);
    }
    index.push(...frontwards(rows, first, [0, 0, side]));
  }
  return { rows, index };
}

function thin({ rows, index }) {
  return simplify(Array.from(index, (k) => rows[k]), Math.min(60, index.length / 3), .12, false, .3);
}

function write(into, parts) {
  const map = new Map(), rows = [], index = [];
  for (const { rows: r, index: ix } of parts) for (const j of ix) {
    const key = r[j];
    if (!map.has(key)) { map.set(key, rows.length); rows.push(key); }
    index.push(map.get(key));
  }
  assert(rows.length < 65536 && index.length);
  const vertices = Buffer.alloc(rows.length * 14);
  rows.forEach((r, k) => {
    const o = k * 14, l = Math.hypot(r[3], r[4], r[5]) || 1;
    for (let c = 0; c < 3; c++) vertices.writeInt16LE(Math.round(r[c] * 4096), o + c * 2);
    for (let c = 0; c < 3; c++) vertices.writeInt8(Math.round(r[3 + c] / l * 127), o + 6 + c);
    for (let c = 0; c < 3; c++) vertices.writeUInt8(Math.round(Math.sqrt(r[6 + c]) * 255), o + 9 + c);
    vertices.writeUInt8(r[9], o + 12);
  });
  const indices = Buffer.from(Uint16Array.from(index).buffer), head = Buffer.alloc(8);
  head.writeUInt32LE(rows.length, 0); head.writeUInt32LE(index.length, 4);
  into.push(head, vertices, indices);
  return { triangles: index.length / 3, vertices: rows.length };
}
const raw = Buffer.concat([Buffer.from('SOPFAR02'), ...packed, ...small]);
writeFileSync(new URL('rust/assets/traffic-far-v1.bin.gz', root), gzipSync(raw, { level: 9 }));
const sha = (b) => createHash('sha256').update(b).digest('hex');
writeFileSync(new URL('rust/assets/traffic-far-v1.json', root), JSON.stringify({ bytes: raw.length, sha256: sha(raw),
  inputs: Object.fromEntries(INPUTS.map((n) => [n, sha(gunzipSync(readFileSync(new URL(`rust/assets/${n}-v1.bin.gz`, root))))])), bodies: report }, null, 2) + '\n');
console.log(raw.length, sha(raw));
