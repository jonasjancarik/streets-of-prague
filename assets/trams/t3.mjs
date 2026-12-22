// The Tatra T3R.P of the native game, near and far, for rust/assets/tram-t3-v1.bin.gz.
//   node assets/trams/t3.mjs                 writes the packed model
//   node assets/trams/t3.mjs --preview DIR   writes DIR/t3.glb and DIR/t3-far.glb to look at
// It takes the place of the T3 in the shared tram bank (models/tram_service/t3.rs). Doors,
// footprint, bogie spacing on the track and the boards' roles stay as they were.
// Drawn from photographs of 8561, 8224 and 8486 and a view down on two T3 roofs; see
// assets/SOURCES.md. No operator marks.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { MAT, Mesh, cross, mix, plus, rgb, rounded, shade, steps, sub, surround, sweep, unit } from './t3_kit.mjs';

const CREAM = '#e8dcbd', RED = '#c2181d', ROOF = '#484b4d', YELLOW = '#d8a01f', RUBBER = '#1b1c1c', STEEL = '#8b8d8a',
  IRON = '#3d3632', DARK = '#26282a', TRIM = '#b9bcb8', LINING = '#c9c2ac', FLOOR = '#5d605c', RAIL = '#d3a033';
const DOORS = [[4.3, 5.6], [-.65, .65], [-5.9, -4.6]], TOP = 2.5, BOTTOM = .43, FLOOR_Y = .86;
const BOGIES = [3.4, -3.4], WIRE = 5.6;
const RIGHT = [[-4.44, -3.337], [-3.177, -2.073], [-1.913, -.81], [.81, 2.395], [2.555, 4.14]];
const LEFT = Array.from({ length: 8 }, (_, j) => [-5.88 + j * 1.49, -4.54 + j * 1.49]);

// ---- Shape: half-width and reach past x = 6 at each height, joined smoothly. ----
const SECTIONS = [[.36, 1.122, .78], [.45, 1.166, .843], [.69, 1.218, .951], [.87, 1.241, .983], [1.32, 1.25, 1], [1.58, 1.248, .989],
  [1.66, 1.247, .975], [2.52, 1.194, .805], [2.60, 1.183, .777], [2.76, 1.150, .70], [2.83, 1.118, .655], [2.91, 1.045, .585], [2.99, .885, .46], [3.05, .609, .287]];
function smooth(k) {
  const x = SECTIONS.map(s => s[0]), y = SECTIONS.map(s => s[k]), n = x.length, h = [], d = [], m = Array(n).fill(0);
  for (let i = 0; i < n - 1; i++) { h.push(x[i + 1] - x[i]); d.push((y[i + 1] - y[i]) / h[i]); }
  m[0] = d[0]; m[n - 1] = d[n - 2];
  for (let i = 1; i < n - 1; i++) if (d[i - 1] * d[i] > 0) { const a = 2 * h[i] + h[i - 1], b = h[i] + 2 * h[i - 1]; m[i] = (a + b) / (a / d[i - 1] + b / d[i]); }
  return q => {
    let i = 0; while (i < n - 2 && q > x[i + 1]) i++;
    const t = (q - x[i]) / h[i];
    if (t < 0) return y[0] + m[0] * (q - x[0]);
    return y[i] * (1 + 2 * t) * (1 - t) ** 2 + h[i] * m[i] * t * (1 - t) ** 2 + y[i + 1] * t * t * (3 - 2 * t) + h[i] * m[i + 1] * t * t * (t - 1);
  };
}
const W = smooth(1), R = smooth(2), E = 2.45;
const power = v => Math.sign(v) * Math.abs(v) ** (2 / E);
// The nose is flatter than a half circle, with a tighter turn into the sides. u runs in
// metres round it at the belt.
const TABLE = (() => { const out = [[0, 0]]; let l = 0, p = [1, 0]; const n = 4000; for (let i = 1; i <= n; i++) { const a = i / n * Math.PI / 2, q = [power(Math.cos(a)), 1.25 * power(Math.sin(a))]; l += Math.hypot(q[0] - p[0], q[1] - p[1]); p = q; out.push([l, a]); } return out; })();
const ARC = TABLE.at(-1)[0];
function angle(u) { const v = Math.min(Math.abs(u), ARC); let lo = 0, hi = TABLE.length - 1; while (hi - lo > 1) { const m = lo + hi >> 1; if (TABLE[m][0] <= v) lo = m; else hi = m; } const [a, b] = [TABLE[lo], TABLE[hi]]; return Math.sign(u) * mix(a[1], b[1], (v - a[0]) / (b[0] - a[0] || 1)); }
const endX = (y, z) => 6 + R(y) * Math.max(0, 1 - Math.abs(z / W(y)) ** E) ** (1 / E);
function uAt(z) { let lo = 0, hi = ARC; for (let i = 0; i < 40; i++) { const m = (lo + hi) / 2; if (1.25 * power(Math.sin(angle(m))) < z) lo = m; else hi = m; } return lo; }

const slope = (f, y) => (f(y + .003) - f(y - .003)) / .006;
function side(sz) {
  const normal = (u, y) => unit([0, -slope(W, y), sz]);
  const at = (u, y, d = 0) => plus([u * sz, y, sz * W(y)], normal(u, y), d);
  return { at, normal };
}
function end(s) {
  const base = (u, y) => { const a = angle(u); return [s * (6 + R(y) * power(Math.max(0, Math.cos(a)))), y, -s * W(y) * power(Math.sin(a))]; };
  const normal = (u, y) => {
    if (Math.abs(u) > ARC - .002) return unit([0, -slope(W, y), -s * Math.sign(u)]);
    return unit(cross(sub(base(Math.min(ARC, u + .01), y), base(Math.max(-ARC, u - .01), y)), sub(base(u, y + .004), base(u, y - .004))));
  };
  return { at: (u, y, d = 0) => plus(base(u, y), normal(u, y), d), normal };
}
// The same wall seen from the saloon.
const within = ({ at, normal }) => ({ at: (u, y, d = 0) => at(-u, y, d), normal: (u, y) => normal(-u, y).map(v => -v) });

function panel(m, f, us, ys, d = 0) { m.grid((i, j) => f.at(us[i], ys[j], d), us.length - 1, ys.length - 1, { normal: (i, j) => f.normal(us[i], ys[j]) }); }
function ribbon(m, f, us, profile) { m.grid((i, j) => f.at(us[i], ...profile[j]), us.length - 1, profile.length - 1); }
function seam(m, f, u, ys, w = .005) { m.grid((i, j) => f.at(u + (i - 1) * w, ys[j], i === 1 ? -.009 : 0), 2, ys.length - 1); }

const GASKET = [[.031, .001], [.028, .010], [.020, .015], [.010, .013], [-.001, .005], [-.004, -.012]];
function opening(m, glass, f, cell, hole, r, paint, { corner = 5, along = 1, divide, back = true, gasket = GASKET, post } = {}) {
  const loop = rounded(...hole, r, corner, along);
  if (paint) { m.style('paint', paint); surround(m, f.at, cell, loop, f.normal); }
  m.style('rubber', RUBBER); sweep(m, f.at, loop, gasket);
  m.style('rubber', '#2b2c2b'); sweep(m, f.at, loop, [[-.004, -.012], [-.004, -.052]]);
  const us = steps(hole[0] - .01, hole[1] + .01, along), ys = steps(hole[2] - .01, hole[3] + .01, 2);
  glass.style('paint', '#43545b'); panel(glass, f, us, ys, -.017);
  if (divide) {
    // The sliding top light and its aluminium rail.
    m.style('trim', TRIM); ribbon(m, f, steps(hole[0], hole[1], along), [[divide - .017, -.016], [divide - .014, -.003], [divide + .013, -.003], [divide + .017, -.016]]);
    m.style('rubber', RUBBER); const c = (hole[0] + hole[1]) / 2;
    m.grid((i, j) => f.at(c + [-.013, -.010, .010, .013][i], [divide + .017, hole[3]][j], [-.016, -.006, -.006, -.016][i]), 3, 1);
  }
  if (back) {
    const g = within(f), inner = [-hole[1], -hole[0], hole[2], hole[3]];
    m.style('inside', LINING, .30); surround(m, (u, y, d) => g.at(u, y, d - .052), [-cell[1], -cell[0], cell[2], cell[3]], rounded(...inner, r, 2, Math.ceil(along / 2)), g.normal);
  }
}

// ---- One wall between two doors, or a whole side. ----
const SKIRT = [.36, .50, .62, .775], BELT = [.775, .95, 1.25, 1.565], SILL = [1.565, 1.66], HEAD = [2.52, 2.60, 2.68, 2.76];
const clearance = x => { const d = Math.min(...BOGIES.map(b => Math.abs(x - b))); const t = Math.min(1, Math.max(0, (1.33 - d) / .16)); return .36 + .275 * t * t * (3 - 2 * t); };
function wall(m, glass, f, sz, a, b, windows) {
  const X = u => u * sz;
  const cuts = new Set([a, b]);
  for (const c of BOGIES) for (const s of [-1, 1]) for (const d of [1.17, 1.21, 1.25, 1.29, 1.33]) { const u = X(c + s * d); if (u > a && u < b) cuts.add(u); }
  const us = [...cuts].sort((p, q) => p - q);
  m.style('paint', CREAM);
  m.grid((i, j) => f.at(us[i], mix(clearance(X(us[i])), .775, j / 3)), us.length - 1, 3, { normal: (i, j) => f.normal(us[i], mix(clearance(X(us[i])), .775, j / 3)) });
  m.style('satin', '#4a463d'); // folded lower lip
  m.grid((i, j) => f.at(us[i], clearance(X(us[i])) + .002 * j, -.05 * (1 - j)), us.length - 1, 1);
  const seams = []; const n = Math.round((b - a) / 1.36); for (let k = 1; k < n; k++) seams.push(mix(a, b, k / n) + .03 * (k % 2 ? 1 : -1));
  let from = a;
  for (const to of [...seams, b]) {
    const lo = from === a ? a : from + .005, hi = to === b ? b : to - .005;
    m.style('paint', RED); panel(m, f, [lo, hi], BELT); m.style('paint', CREAM); panel(m, f, [lo, hi], SILL);
    if (to !== b) { m.style('paint', '#8e1316'); seam(m, f, to, BELT); m.style('paint', '#b6ab90'); seam(m, f, to, SILL); }
    from = to;
  }
  let cursor = a;
  for (const [i, [p, q]] of windows.entries()) {
    const right = i + 1 < windows.length ? (q + windows[i + 1][0]) / 2 : b;
    opening(m, glass, f, [cursor, right, 1.66, 2.52], [p + .02, q - .02, 1.685, 2.495], .085, CREAM, { divide: 2.235 });
    cursor = right;
  }
  if (!windows.length) { // the plain post between an end door and the nose
    m.style('paint', CREAM); panel(m, f, [a, b], [1.66, 1.95, 2.24, 2.52]); m.style('inside', LINING, .33); panel(m, within(f), [-b, -a], [1.66, 2.1, 2.52], -.052);
  }
  m.style('paint', CREAM); panel(m, f, [a, b], HEAD);
  ribbon(m, f, [a, b], [[1.553, 0], [1.557, .008], [1.571, .010], [1.577, .006], [1.579, 0]]);
  ribbon(m, f, [a, b], [[.764, 0], [.768, .009], [.786, .010], [.791, 0]]);
  // Saloon side: sill, cladding, heater duct.
  const g = within(f); m.style('inside', LINING, .33); panel(m, g, [-b, -a], [FLOOR_Y, 1.25, 1.66], -.052); panel(m, g, [-b, -a], [2.52, 2.74], -.052);
  m.style('inside', '#8b8c84', .3); m.grid((i, j) => g.at([-b, -a][i], ...[[FLOOR_Y, -.16], [1.00, -.16], [1.04, -.13], [1.04, -.052]][j]), 1, 3);
}
function grille(m, f, u, w, y, n) {
  m.style('satin', '#1c1212'); panel(m, f, [u, u + w], [y - .012, y + n * .036 + .004], .0015);
  m.style('paint', '#9d1519');
  for (let k = 0; k < n; k++) m.grid((i, j) => f.at(u + [0, .012, w - .012, w][i], y + k * .036 + [0, .004, .025][j], j === 1 ? (i % 3 ? .017 : .003) : .002), 3, 2);
  sweep(m, f.at, rounded(u - .004, u + w + .004, y - .014, y + n * .036 + .006, .01, 1), [[.012, .0005], [.009, .006], [0, .006], [0, .001]]);
}

// ---- Folding doors: four leaves, hinged at the posts, meeting in the middle. ----
function doorway(m, glass, f, [a, b]) {
  const outer = y => W(y) + .016, pw = (b - a) / 4;
  m.style('paint', CREAM); panel(m, f, [a, b], HEAD);
  m.style('rubber', RUBBER); m.grid((i, j) => f.at([a, b][i], ...[[2.493, -.09], [2.493, .004], [2.52, .006], [2.523, 0]][j]), 1, 3);
  for (const [u, s] of [[a, 1], [b, -1]]) {
    const ys = [.36, .775, 1.2, 1.58, 2.1, 2.52];
    m.style('paint', '#cfc3a4'); m.grid((i, j) => f.at(u, s > 0 ? ys[i] : ys[5 - i], [-.10, 0][j]), 5, 1);
    m.style('rubber', RUBBER); m.grid((i, j) => f.at(u + s * [-.004, .004, .014, .014][s > 0 ? i : 3 - i] * 1, ys[j], [.001, .007, .004, -.03][s > 0 ? i : 3 - i]), 3, 5);
  }
  // Steps, nosings and the door posts inside.
  const w = W(.8);
  for (let j = 0; j < 2; j++) {
    const y = BOTTOM + (j + 1) * .215 - .02, z = w - .13 - j * .19;
    m.style('inside', '#4d4b46', .26); m.box([(a + b) / 2, y - .1, z - .12], [b - a - .03, .2, .27], .008);
    m.style('yellow', '#d6b13b', .3); m.box([(a + b) / 2, y - .004, z + .012], [b - a - .05, .018, .032], .006);
  }
  m.style('steel', STEEL); m.box([(a + b) / 2, BOTTOM - .025, W(.42) - .075], [b - a - .01, .028, .13], .006);
  m.style('yellow', RAIL, .42); for (const x of [a + .03, b - .03]) m.rod([x, FLOOR_Y, w - .36], [x, 2.62, w - .36], .017, 8, .017, false);
  for (let j = 0; j < 4; j++) {
    const cx = a + pw * (j + .5), hinge = j < 2 ? a : b, turn = (j % 2 ? -1 : 1) * 1.27, sin = Math.sin(turn), cos = Math.cos(turn);
    m.move = glass.move = ([x, y, z]) => [hinge + (x - hinge) * cos + (z - outer(y)) * sin, y, outer(y) - pw * .5 * Math.abs(sin) - (x - cx) * sin + (z - outer(y)) * cos];
    const lo = cx - pw / 2 + .004, hi = cx + pw / 2 - .004, cell = [lo, hi, BOTTOM, 2.488], hole = [lo + .052, hi - .052, 1.03, 2.375];
    const leaf = { at: (u, y, d = 0) => f.at(u, y, d - .012), normal: f.normal };
    const loop = rounded(...hole, .06, 4, 1, 3);
    m.style('paint', CREAM); surround(m, leaf.at, cell, loop, f.normal);
    const g = within(leaf); m.style('inside', '#cfc4a7', .25);
    surround(m, (u, y, d) => g.at(u, y, d - .036), [-hi, -lo, BOTTOM, 2.488], rounded(-hole[1], -hole[0], hole[2], hole[3], .06, 2, 1, 2), g.normal);
    m.style('paint', '#c9bd9e'); sweep(m, leaf.at, rounded(...cell, .006, 1, 1, 4), [[0, -.036], [0, 0]]);
    m.style('rubber', RUBBER); sweep(m, leaf.at, loop, [[.020, .001], [.017, .008], [.007, .008], [.001, 0], [0, -.036]]);
    glass.style('paint', '#43545b'); panel(glass, leaf, [hole[0] - .008, hole[1] + .008], [1.02, 1.6, 2.385], -.012);
    // Pressed lower panel, kick strip, the rubber where leaves fold and meet.
    m.style('paint', CREAM); sweep(m, leaf.at, rounded(lo + .05, hi - .05, .56, .945, .03, 2), [[.014, 0], [.009, .006], [.003, .006], [0, 0]]);
    m.style('rubber', '#232423'); m.grid((i, k) => leaf.at([lo, hi][i], ...[[BOTTOM, .001], [BOTTOM + .004, .007], [.505, .007], [.51, .001]][k]), 1, 3);
    const e = j % 2 ? hi : lo, inner = j === 1 || j === 2, edge = j === 1 ? hi : j === 2 ? lo : j === 0 ? hi : lo;
    m.style('rubber', RUBBER); m.grid((i, k) => leaf.at(edge + [-.011, -.008, .006, .008][i], [BOTTOM, .9, 1.6, 2.488][k], [.0, inner ? .011 : .006, inner ? .011 : .006, -.02][i]), 3, 3);
    if (!inner) { m.style('steel', '#777871'); for (const y of [.72, 1.55, 2.30]) m.rod(leaf.at(e, y - .045, .014), leaf.at(e, y + .045, .014), .011, 6); }
    if (inner) { m.style('yellow', RAIL, .3); m.rod(leaf.at(cx, 1.12, -.075), leaf.at(cx, 1.75, -.075), .012, 6); }
  }
  m.move = glass.move = null;
}

// ---- Nose and tail. ----
const POST = uAt(.80), CUT = uAt(.76);
function nose(m, glass, s) {
  const f = end(s), front = s > 0, all = steps(-ARC, ARC, 24);
  m.style('paint', CREAM);
  for (const q of [-1, 1]) {
    const us = steps(q < 0 ? -ARC : CUT, q < 0 ? -CUT : ARC, 9); panel(m, f, us, SKIRT);
    // The skirt turns back into the coupler bay.
    m.grid((i, j) => f.at(q * CUT, SKIRT[q > 0 ? 3 - i : i], [-.16, 0][j]), 3, 1);
    m.style('satin', '#4a463d'); m.grid((i, j) => f.at(us[i], .36 + .002 * j, -.05 * (1 - j)), 9, 1); m.style('paint', CREAM);
  }
  m.style('paint', RED); panel(m, f, all, BELT);
  m.style('paint', CREAM); panel(m, f, all, [1.565, 1.60]);
  ribbon(m, f, all, [[1.553, 0], [1.557, .008], [1.571, .010], [1.577, .006], [1.579, 0]]);
  const g = front ? .022 : .055, holes = [[-ARC, -POST, -ARC + .075, -POST - g], [-POST, POST, -POST + g, POST - g], [POST, ARC, POST + g, ARC - .075]];
  for (const [a, b, p, q] of holes) opening(m, glass, f, [a, b, 1.60, 2.575], [p, q, 1.635, 2.545], .11, CREAM, { corner: 6, along: b - a > 1 ? 10 : 6, back: false });
  // Saloon side of the posts and the rail over the glass.
  const inner = within(f); m.style('inside', '#6d6b62', .2);
  for (const u of [-POST, POST]) panel(m, inner, [-u - g, -u + g], [1.6, 2.1, 2.575], -.053);
  panel(m, inner, steps(-ARC, ARC, 14), [2.54, 2.74], -.053); panel(m, inner, steps(-ARC, ARC, 14), [FLOOR_Y, 1.3, 1.64], -.053);
  if (front) { m.style('rubber', RUBBER); for (const u of [-POST, POST]) m.grid((i, j) => f.at(u + [-.012, 0, .012][i], [1.62, 2.1, 2.56][j], [.012, .016, .012][i]), 2, 2); }
  m.style('paint', CREAM); panel(m, f, all, [2.575, 2.63, 2.69, 2.76]);
  // Destination box: a dark rounded housing let into the forehead.
  const box = rounded(-.80, .80, 2.592, 2.858, .055, 4, 14);
  m.style('satin', '#141516'); m.grid((i, j) => f.at(steps(-.80, .80, 14)[i], steps(2.592, 2.858, 4)[j], .010), 14, 4);
  m.style('rubber', RUBBER); sweep(m, f.at, box, [[.026, -.004], [.022, .018], [.012, .024], [0, .024], [-.004, .014]]);
  for (const q of [-1, 1]) { const us = q > 0 ? steps(.83, ARC, 13) : steps(-ARC, -.83, 13); m.style('paint', CREAM); m.grid((i, j) => f.at(us[i], GUTTER[j][0], GUTTER[j][1] * Math.min(1, .03 + (Math.abs(us[i]) - .83) / .16)), us.length - 1, GUTTER.length - 1); }
  // Rubber bumper on its steel bar, right round the front.
  const B = uAt(1.17), bu = [-B, -B + .015, -B + .04, -B + .08, ...steps(-B + .14, B - .14, 20), B - .08, B - .04, B - .015, B], face = [[.716, 0], [.722, .055], [.742, .082], [.775, .090], [.792, .078], [.812, .090], [.842, .084], [.862, .058], [.868, 0]];
  m.style('rubber', '#2a201e'); m.grid((i, j) => { const t = Math.min(1, (B - Math.abs(bu[i])) / .08); return f.at(bu[i], face[j][0], face[j][1] * Math.sqrt(Math.max(0, t))); }, bu.length - 1, face.length - 1);
  coupler(m, s, f);
  lamps(m, s, f);
  if (front) {
    m.style('satin', '#17181a');
    for (const [p, q, y] of [[-.60, -.12, 2.18], [.12, .62, 2.20]]) {
      const pivot = f.at(p, 1.60, .035), tip = f.at(mix(p, q, .62), y - .20, .045);
      m.lathe(f.at(p, 1.60, .0), f.normal(p, 1.6), [[0, .024], [.03, .024], [.045, .014], [.046, .001]], 8);
      m.tube([pivot, f.at(mix(p, q, .3), 1.80, .055), tip], .0075, 5);
      m.style('rubber', RUBBER); m.tube([-.30, -.1, .1, .30].map(k => f.at(mix(p, q, .62) + k * .55, y - .20 + k * .75, .022)), .009, 4); m.style('satin', '#17181a');
    }
  }
}
const GUTTER = [[2.742, 0], [2.746, .017], [2.756, .024], [2.772, .024], [2.778, .016], [2.774, .006]];
function coupler(m, s, f) {
  m.style('satin', '#191a1a'); m.box([s * 6.42, .57, 0], [.10, .44, 1.62], .01);
  m.box([s * 6.55, .74, 0], [.42, .05, 1.52], .01);
  m.style('iron', IRON);
  m.box([s * 6.63, .505, 0], [.42, .17, .22], .02);
  m.rod([s * 6.80, .505, 0], [s * 7.27, .505, 0], .062, 12);
  m.lathe([s * 6.88, .505, 0], [s, 0, 0], [[0, .064], [.005, .098], [.055, .10], [.06, .064]], 12);
  m.box([s * 7.33, .505, 0], [.20, .19, .21], .028); m.lathe([s * 7.40, .505, 0], [s, 0, 0], [[0, .08], [.03, .148], [.10, .152], [.105, .13], [.085, .06], [.084, .001]], 14);
  m.style('steel', STEEL); m.rod([s * 7.36, .36, 0], [s * 7.36, .665, 0], .026, 8); m.box([s * 7.36, .672, .02], [.045, .02, .11], .006);
  m.style('satin', '#222325'); m.box([s * 7.30, .665, 0], [.17, .10, .17], .015);
  m.style('rubber', RUBBER);
  for (const z of [-.30, -.24, .27]) m.tube(steps(0, 1, 7).map(t => [s * mix(6.66, 7.24, t), .60 - .17 * Math.sin(Math.PI * t) + .06 * t, mix(z * 1.5, z * .35, t)]), .017, 6);
  // Lifeguard before the first wheels, and towing eyes.
  m.style('iron', '#4b4540'); m.box([s * 5.72, .165, 0], [.03, .10, 1.62], .008); for (const z of [-.72, .72]) m.box([s * 5.68, .36, z], [.05, .36, .06], .008);
  for (const z of [-.50, .50]) m.lathe([s * 6.76, .60, z - .015], [0, 0, 1], [[0, .026], [0, .055], [.03, .055], [.03, .026], [0, .026]], 10);
}
function lamps(m, s, f) {
  const bowl = (y, u, r, tint, glow, rim = TRIM) => {
    const o = f.at(u, y, .012), n = f.normal(u, y), d = unit([n[0], n[1] * .35, n[2] * (r > .09 ? .25 : .7)]);
    m.style('paint', RED); m.lathe(o, d, [[-.05, r * 1.60], [.004, r * 1.36], [.040, r * 1.18]], 20);
    m.style('trim', rim); m.lathe(o, d, [[.034, r * 1.20], [.060, r * 1.16], [.068, r * 1.06], [.058, r * .98], [.045, r * .96]], 20);
    m.style('lens', tint, glow * .35); m.lathe(o, d, [[.046, r * .97], [.024, r * .72], [.014, r * .42]], 16);
    m.style('lens', tint, glow); m.lathe(o, d, [[.014, r * .43], [.030, r * .26], [.036, .001]], 12);
    if (r > .09) m.style('lens', '#cdd3d2', glow * .18);
    if (r > .09) for (const k of [-.45, 0, .45]) { const h = Math.sqrt(1 - k * k) * r * .9, c = plus(o, d, .052), t = unit(cross([0, 1, 0], d)); m.rod(plus(plus(c, t, k * r), [0, 1, 0], -h), plus(plus(c, t, k * r), [0, 1, 0], h), .0022, 4, .0022, false); }
  };
  const block = (u, y, w, h, tint, glow) => { m.style('rubber', RUBBER); sweep(m, f.at, rounded(u - w / 2, u + w / 2, y - h / 2, y + h / 2, .012, 2, 2), [[.012, 0], [.009, .012], [0, .014], [0, .004]]); m.style('lens', tint, glow); m.grid((i, j) => f.at(u + w * (i / 4 - .5), y + h * (j / 4 - .5), .006 + .016 * Math.sin(Math.PI * i / 4) * Math.sin(Math.PI * j / 4)), 4, 4); };
  for (const q of [-1, 1]) {
    const u = q * uAt(.72);
    if (s > 0) { bowl(1.20, u, .102, '#e9e6da', 2.65, '#d3d6d4'); block(q * uAt(1.10), 1.27, .085, .10, '#d57d25', .25); block(q * uAt(1.10), 1.15, .085, .10, '#d8d5c6', .3); }
    else { bowl(1.33, u, .072, '#a81e1a', 2.2); bowl(1.15, u, .072, '#a81e1a', .8); block(q * uAt(1.02), 1.33, .07, .15, '#d57d25', .25); block(q * uAt(1.02), 1.14, .07, .12, '#c9c6b8', .2); block(q * uAt(.40), .955, .11, .055, '#8f1512', .1); }
  }
}

// ---- Roof. ----
const paintEdge = (u, s) => 2.945 + .098 * Math.max(0, 1 - Math.abs(u) / (ARC * .98)) ** .32;
function roof(m, walls) {
  for (const sz of [-1, 1]) {
    const f = side(sz), us = [-6, -3, 0, 3, 6];
    m.style('paint', CREAM); panel(m, f, us, [2.76, 2.80, 2.84, 2.88, 2.915, 2.945]); ribbon(m, f, [-6, 6], GUTTER);
    m.style('roof', ROOF); panel(m, f, us, [2.945, 2.97, 2.99, 3.01, 3.03, 3.05]);
    m.style('rubber', '#33342f'); ribbon(m, f, [-6, 6], [[2.940, 0], [2.942, .004], [2.950, .004], [2.953, 0]]);
    m.style('roof', ROOF);
    m.grid((i, j) => [sz * us[i], 3.05 + .036 * (1 - (1 - j / 3) ** 2), sz * .609 * (1 - j / 3)], 4, 3);
  }
  for (const s of [-1, 1]) {
    const f = end(s), us = steps(-ARC, ARC, 28), y = (i, j) => mix(2.76, paintEdge(us[i], s), j / 6), z = (i, j) => mix(paintEdge(us[i], s), 3.05, j / 4);
    m.style('paint', CREAM); m.grid((i, j) => f.at(us[i], y(i, j)), 28, 6, { normal: (i, j) => f.normal(us[i], y(i, j)) });
    m.style('roof', ROOF); m.grid((i, j) => f.at(us[i], z(i, j)), 28, 4, { normal: (i, j) => f.normal(us[i], Math.min(3.047, z(i, j))) });
    m.grid((i, j) => { const e = f.at(us[i], 3.05), t = 1 - j / 3; return [mix(s * 6, e[0], t), 3.05 + .036 * (1 - t * t), e[2] * t]; }, 28, 3);
    m.style('rubber', '#33342f'); m.grid((i, j) => f.at(us[i], paintEdge(us[i], s) + [-.004, -.002, .004, .006][j] * .7, [0, .004, .004, 0][j]), 28, 3);
  }
}
const top = z => { const a = Math.abs(z); if (a < .609) return 3.05 + .036 * (1 - (a / .609) ** 2); let lo = 2.8, hi = 3.05; for (let i = 0; i < 24; i++) { const q = (lo + hi) / 2; if (W(q) > a) lo = q; else hi = q; } return lo; };
function hatch(m, x, tilt) {
  const y = top(0) + .005, turn = p => [p[0] * Math.cos(tilt) - p[1] * Math.sin(tilt), p[0] * Math.sin(tilt) + p[1] * Math.cos(tilt), p[2]];
  m.style('roof', '#5b5e5f'); m.box([x, y, 0], [.74, .07, 1.02], .012);
  m.style('rubber', RUBBER); m.box([x, y + .045, 0], [.70, .03, .98], .01);
  m.style('roof', '#56595a'); const lift = Math.sin(Math.abs(tilt)) * .38;
  m.box([x, y + .078 + lift, 0], [.80, .034, 1.08], .015, turn);
  for (const z of [-.28, 0, .28]) m.box([x, y + .098 + lift, z], [.62, .012, .05], 0, turn);
  m.style('steel', STEEL); for (const z of [-.36, .36]) m.rod([x - .37, y + .05, z - .05], [x - .37, y + .05, z + .05], .016, 6);
}
function insulator(m, o, h = .13, r = .045) {
  m.style('steel', '#6b6c69'); m.lathe(o, [0, 1, 0], [[0, r * 1.25], [.012, r * 1.25], [.014, r * .5]], 10);
  m.style('glaze', '#6e3524'); const p = [[.012, r * .55]]; for (let k = 0; k < 3; k++) { const b = .02 + k * (h - .035) / 3, d = (h - .035) / 3; p.push([b, r * .6], [b + d * .35, r], [b + d * .6, r * .95], [b + d * .9, r * .58]); }
  m.lathe(o, [0, 1, 0], p, 12); m.style('steel', '#777976'); m.lathe(o, [0, 1, 0], [[h - .02, r * .6], [h - .018, r * .8], [h, r * .8], [h, .001]], 10);
}
function pantograph(m, x) {
  const base = 3.26, strip = WIRE - .008, X = .44, zl = .52, zk = .44, zh = .17, knee = 4.30, kx = 1.10;
  for (const dx of [-X, X]) for (const z of [-.50, .50]) insulator(m, [x + dx, top(z) - .006, z], base - top(z) - .02);
  m.style('yellow', YELLOW);
  for (const z of [-.50, .50]) m.box([x, base, z], [1.42, .05, .055], .008); // frame of channels
  for (const dx of [-.62, 0, .62]) m.box([x + dx, base, 0], [.055, .05, .95], .008);
  for (const s of [-1, 1]) {
    m.style('yellow', YELLOW);
    m.rod([x + s * X, base + .055, -zl - .04], [x + s * X, base + .055, zl + .04], .032, 10); // main shaft
    for (const q of [-1, 1]) {
      m.style('steel', '#6d6f6d'); m.box([x + s * X, base + .045, q * zl * .86], [.10, .085, .05], .012);
      m.style('yellow', YELLOW);
      m.rod([x + s * X, base + .055, q * zl], [x + s * kx, knee, q * zk], .027, 9, .020, false);
      m.rod([x + s * kx, knee, q * zk], [x + s * .13, strip - .10, q * zh * 1.6], .0165, 8, .013, false);
      m.style('steel', STEEL); m.lathe([x + s * kx, knee, q * zk - .035], [0, 0, 1], [[0, .001], [0, .03], [.07, .03], [.07, .001]], 10);
    }
    m.style('yellow', YELLOW); m.rod([x + s * kx, knee, -zk], [x + s * kx, knee, zk], .013, 7, .013, false);
    // Diagonal bracing wires of the upper frame.
    m.style('steel', '#565856'); for (const q of [-1, 1]) m.rod([x + s * kx, knee, q * zk], [x + s * .16, strip - .13, -q * zh * 1.5], .005, 4, .005, false);
    // Raising springs, coiled between the shafts and the frame.
    m.style('steel', '#4c4d4c'); for (const z of [-.20, .20]) { const a = [x + s * .10, base + .02, z], b = [x + s * (X - .03), base + .10, z]; m.tube(steps(0, 1, 40).map(t => { const c = plus(a, sub(b, a), t), w = t * 8 * Math.PI * 2; return [c[0], c[1] + .024 * Math.cos(w), c[2] + .024 * Math.sin(w)]; }), .006, 3); }
  }
  m.style('steel', '#5a5c5b'); m.rod([x - .13, strip - .10, -zh * 1.6], [x - .13, strip - .10, zh * 1.6], .012, 6); m.rod([x + .13, strip - .10, -zh * 1.6], [x + .13, strip - .10, zh * 1.6], .012, 6);
  for (const z of [-zh * 1.6, zh * 1.6]) { m.box([x, strip - .085, z], [.34, .022, .03], .006); for (const s of [-1, 1]) m.box([x + s * .15, strip - .052, z], [.026, .055, .026], 0); }
  // Twin bows: a steel shoe with a carbon strip, ends turned down.
  for (const s of [-1, 1]) {
    const at = z => { const a = Math.max(0, Math.abs(z) - .55); return strip - .018 - .62 * a * a - .12 * a ** 4; };
    const zs = [-.96, -.88, -.79, -.70, -.62, -.55, .55, .62, .70, .79, .88, .96];
    m.style('satin', '#2c2d2d'); m.grid((i, j) => { const k = [[-1, -1], [1, -1], [1, 1], [-1, 1], [-1, -1]][i], z = zs[j]; return [x + s * .15 - k[0] * .019, at(z) + k[1] * .010 - .006, z]; }, 4, zs.length - 1, { closed: false });
    m.style('carbon', '#1e1e1f'); m.box([x + s * .15, strip - .006, 0], [.034, .018, 1.10], 0);
  }
  // Lead to the arrester and the roof entry.
  m.style('rubber', '#202121'); m.tube([[x - .70, base, .40], [x - .86, base + .03, .43], [x - .98, 3.20, .47], [x - 1.12, 3.10, .47], [x - 1.45, 3.09, .47], [x - 1.62, 3.05, .47]], .015, 6);
  insulator(m, [x - 1.02, top(.30) - .004, .30], .24, .052); m.tube([[x - .70, base, .30], [x - .85, 3.36, .30], [x - 1.02, 3.32, .30]], .008, 5);
  m.style('satin', '#393c3d'); m.box([x - 1.64, 3.07, .47], [.18, .08, .15], .02);
}
function furniture(m) {
  pantograph(m, 3.15);
  hatch(m, .15, .085); hatch(m, -3.95, .0);
  // Timber walkways either side of the pantograph.
  for (const sz of [-1, 1]) { m.style('inside', '#5c5346'); for (const z of [.70, .775, .85]) m.box([3.0, 3.045 + (z < .8 ? .02 : -.005), sz * z], [2.5, .022, .062], 0); m.style('steel', '#5f615f'); for (const x of [1.9, 2.6, 3.3, 4.1]) m.box([x, 3.022, sz * .775], [.04, .045, .23], 0); }
  // Braking resistor: a ventilated steel case on feet.
  const x = -1.85, y = 3.23;
  m.style('satin', '#6f7473'); m.box([x, y + .13, 0], [1.56, .03, .98], .012);
  m.style('satin', '#1a1b1b'); m.box([x, y, 0], [1.42, .19, .84], .01);
  m.style('satin', '#7b807e'); for (const s of [-1, 1]) { for (let k = 0; k < 4; k++) m.box([x, y - .085 + k * .052, s * .45], [1.46, .012, .055], 0, p => [p[0], p[1] - s * p[2] * .5, p[2]]); for (const q of [-1, 0, 1]) m.box([x + q * .74, y, s * .45], [.04, .24, .05], .006); }
  for (const s of [-1, 1]) for (let k = 0; k < 6; k++) m.box([x + s * .74, y, -.32 + k * .128], [.03, .20, .055], 0);
  m.style('steel', '#5c5e5c'); for (const dx of [-.6, .6]) for (const z of [-.40, .40]) m.box([x + dx, 3.10, z], [.10, .08, .10], .01);
  m.style('rubber', '#1f2020'); for (const z of [.30, .38]) m.tube([[-1.05, 3.19, z], [-.90, 3.14, z], [-.75, 3.09, z], [-.40, 3.085, z + .06], [.55, 3.08, .47 + (z - .34) * .4], [1.45, 3.08, .47 + (z - .34) * .4]], .014, 6);
  m.style('steel', '#5a5c5a'); for (const q of [-.45, .3, 1.0]) m.box([q, 3.085, .455], [.03, .035, .16], 0);
  // Cab cooler over the driver, red base and white hood.
  m.style('paint', RED); m.box([5.22, 3.115, 0], [1.24, .10, 1.10], .03);
  m.style('paint', '#dedfda'); m.box([5.20, 3.215, 0], [1.14, .125, 1.0], .045);
  m.style('satin', '#232525'); for (const z of [-.24, .24]) { m.box([5.24, 3.277, z], [.50, .012, .36], 0); m.style('satin', '#8d918f'); for (let k = 0; k < 7; k++) m.box([5.03 + k * .07, 3.286, z], [.014, .010, .35], 0); m.style('satin', '#232525'); }
  m.box([5.775, 3.21, 0], [.012, .07, .78], 0); m.style('satin', '#a9adaa'); for (let k = 0; k < 9; k++) m.box([5.783, 3.21, -.36 + k * .09], [.012, .07, .012], 0);
  // Radio mast and lifting eyes.
  m.style('satin', '#17181a'); m.lathe([4.35, top(0) - .003, 0], [0, 1, 0], [[0, .045], [.02, .04], [.035, .012], [.26, .004], [.262, .001]], 8);
  m.style('steel', '#66686a'); for (const q of [-5.2, 4.75]) for (const z of [-.66, .66]) m.box([q, top(z) + .02, z], [.09, .05, .02], .008);
}

// ---- Below the floor. ----
function bogie(m, x) {
  m.style('iron', IRON);
  for (const dx of [-.95, .95]) {
    m.rod([x + dx, .35, -.70], [x + dx, .35, .70], .075, 10, .075, false); m.box([x + dx * .82, .36, 0], [.42, .34, .52], .05);
    for (const s of [-1, 1]) {
      const o = [x + dx, .35, s * .675], d = [0, 0, s];
      m.style('steel', '#9a9b97'); m.lathe(o, d, [[.0, .30], [.0, .372], [.022, .370], [.034, .352], [.125, .347]], 28);
      m.style('iron', '#57504a'); m.lathe(o, d, [[.125, .347], [.135, .340], [.135, .292], [.118, .282], [.104, .185], [.112, .160]], 28);
      m.style('satin', '#3f3b38'); m.lathe(o, d, [[.112, .162], [.150, .150], [.156, .085], [.175, .078], [.178, .001]], 14);
      m.style('steel', '#74736e'); for (let k = 0; k < 6; k++) { const a = k * Math.PI / 3; m.lathe(plus(o, [.118 * Math.cos(a), .118 * Math.sin(a), s * .15]), d, [[0, .012], [.016, .012], [.017, .001]], 6); }
      m.style('iron', IRON);
      m.box([x + dx * .52, .40, s * .705], [.055, .24, .09], .012); // brake hanger and block
      m.box([x + dx * .605, .355, s * .725], [.05, .20, .085], .015);
    }
  }
  for (const s of [-1, 1]) {
    m.style('iron', '#38322e'); m.box([x, .50, s * .60], [2.05, .13, .10], .02);
    // Magnetic rail brake between the wheels, on its springs.
    m.style('iron', '#5b4a3c'); m.box([x, .115, s * .745], [.98, .085, .085], .012); m.style('steel', '#898882'); m.box([x, .066, s * .745], [.94, .016, .06], 0);
    m.style('satin', '#6b2a22'); m.box([x, .195, s * .745], [.62, .08, .12], .015);
    m.style('steel', '#696a67'); for (const dx of [-.36, .36]) m.rod([x + dx, .23, s * .745], [x + dx, .46, s * .68], .022, 8);
    // Sand pipe before the leading wheel.
    m.style('rubber', RUBBER); m.tube([[x + 1.36, .58, s * .72], [x + 1.40, .36, s * .74], [x + 1.34, .13, s * .747]], .016, 6);
  }
}
function underneath(m) {
  m.style('satin', '#1d1e1e'); m.box([0, .72, 0], [12.5, .12, 2.24], .02);
  for (const [x, l, z, c] of [[1.2, .95, .78, '#34383a'], [-.35, .85, .80, '#2d3032'], [-1.35, .7, .76, '#3a3d3b'], [1.1, 1.2, -.78, '#303335'], [-.5, 1.3, -.79, '#373a3a'], [-5.55, .6, -.7, '#303335']]) {
    m.style('satin', c); m.box([x, .47, z], [l, .33, .52], .02); m.style('steel', '#6b6c67'); m.box([x + l * .3, .47, z + Math.sign(z) * .264], [.06, .025, .012], 0);
  }
  m.style('rubber', RUBBER); m.tube([[-1.9, .62, .55], [-.6, .59, .5], [.6, .61, .5], [1.9, .62, .55]], .03, 6);
}

// ---- Saloon and cab. ----
function saloon(m, glass) {
  m.style('inside', FLOOR, .27);
  const xs = [-6.3, -6, -3, 0, 3, 6, 6.3]; m.grid((i, j) => [xs[i], FLOOR_Y, [.81, -1.19][j]], 6, 1);
  for (const [a, b] of [[-6.2, -5.9], [-4.6, -.65], [.65, 4.3], [5.6, 6.2]]) m.grid((i, j) => [[a, b][i], FLOOR_Y + .002, [1.20, .60][j]], 1, 1);
  // The ceiling narrows with the noses.
  const cap = (w, y, colour, glow, n) => {
    const x = [-6.55, -6.45, -6.3, -6.1, -5.9, 0, 5.9, 6.1, 6.3, 6.45, 6.55], wide = x.map(v => w * Math.max(0, 1 - (Math.max(0, Math.abs(v) - 5.9) / .70) ** E) ** (1 / E));
    m.style('inside', colour, glow); m.grid((i, j) => [x[i], y + .05 * (1 - (j / n * 2 - 1) ** 2), mix(-wide[i], wide[i], j / n)], 10, n);
  };
  cap(1.10, 2.70, '#d6d1c0', .43, 6);
  for (const s of [-1, 1]) {
    m.style('lens', '#f4e3bd', 1.2); m.box([0, 2.715, s * .50], [11.6, .03, .11], .012); m.style('trim', '#8d8f88', .2); m.box([0, 2.728, s * .50], [11.7, .018, .15], 0);
    m.style('yellow', RAIL, .48); m.rod([-6.1, 2.52, s * .62], [5.0, 2.52, s * .62], .017, 8);
    for (let x = -5.6; x < 5; x += 1.75) m.rod([x, 2.52, s * .62], [x, 2.72, s * .62], .012, 6, .012, false);
  }
  const profile = [[.21, .065], [.205, .10], [.12, .093], [-.08, .078], [-.16, .115], [-.195, .28], [-.235, .47], [-.262, .60], [-.285, .60], [-.262, .45], [-.225, .25], [-.20, .07], [.10, .045], [.21, .065]];
  const chair = (x, z, y0 = FLOOR_Y + .34, tint = '#8e2f2a', d = 1) => {
    m.style('inside', tint, .5); const w = j => .205 - (j > 5 && j < 9 ? .03 : 0);
    m.grid((i, j) => { const u = i / 4 * 2 - 1, [px, py] = profile[j]; return [x + d * (px + .03 * u * u * (j < 9 ? 1 : 0)), y0 + py - (j > 6 && j < 9 ? .06 * u ** 4 : 0), z + d * u * w(j)]; }, 4, profile.length - 1);
    m.style('steel', '#77787a', .2); m.box([x - .02 * d, (FLOOR_Y + y0 + .05) / 2, z], [.09, y0 + .05 - FLOOR_Y, .09], .01);
  };
  for (let j = 0; j < 14; j++) { const x = -5.75 + j * .78; if (x < 4.4) chair(x, -.93); if (!DOORS.some(([a, b]) => x > a - .4 && x < b + .4)) chair(x, .93); }
  m.style('yellow', RAIL, .46); for (const x of [-3.9, -2.4, 1.5, 3.2]) m.rod([x, FLOOR_Y, .60], [x, 2.52, .62], .016, 8, .016, false);
  // Dashboard, controller, ticket machine; the driver's screen behind the seat.
  const f = end(1), us = steps(-1.45, 1.45, 14);
  m.style('inside', '#33383a', .16); m.grid((i, j) => { const e = f.at(us[i], 1.60, -.06); return [[5.62, 5.72, 6.0, 0][j] || e[0], [1.38, 1.57, 1.60, 1.612][j], e[2] * [.80, .84, .90, 1][j]]; }, 14, 3);
  m.box([5.68, 1.12, 0], [.14, .56, 2.0], .02); m.box([5.70, 1.62, -.34], [.20, .10, .62], .025); m.style('lens', '#6f8f86', .5); m.box([5.60, 1.635, -.34], [.012, .055, .26], 0);
  m.style('satin', '#121314'); m.rod([5.60, 1.58, -.05], [5.55, 1.72, -.05], .012, 6); m.lathe([5.55, 1.72, -.05], [0, 1, 0], [[-.02, .001], [-.015, .02], [.01, .024], [.03, .001]], 8);
  m.style('inside', '#8c9391', .2); m.box([5.05, FLOOR_Y + .44, -.42], [.04, .88, 1.42], .01); m.style('trim', '#6c6f6a', .2); m.box([5.05, 2.50, -.42], [.045, .05, 1.42], .008); m.box([5.05, 1.76, -.42], [.045, .05, 1.42], .008);
  for (const z of [-1.10, .27]) m.box([5.05, 2.12, z], [.045, .76, .05], .008);
  glass.style('paint', '#43545b'); glass.grid((i, j) => [5.05, [1.78, 2.48][j], [.25, -1.08][i]], 1, 1);
  chair(5.42, -.34, FLOOR_Y + .43, '#2c3234');
  m.style('inside', '#b9bab2', .3); m.box([4.05, 1.30, .72], [.16, .30, .16], .02); m.style('satin', '#c77d1e'); m.box([4.05, 1.32, .805], [.11, .12, .01], 0);
}
function mirrors(m) {
  for (const s of [-1, 1]) {
    const root = [6.22, 2.36, s * 1.13], z = s * 1.40;
    m.style('satin', '#141516'); m.tube([root, [6.38, 2.42, s * 1.26], [6.44, 2.40, z], [6.44, 1.98, z]], .013, 6); m.lathe(root, [.3, 0, s], [[-.03, .034], [.02, .03], [.03, .014]], 8);
    m.box([6.45, 2.14, z], [.085, .36, .20], .035); m.style('trim', '#c6cccc'); m.box([6.404, 2.14, z], [.006, .31, .165], .002);
  }
}

function near() {
  const mark = n => { if (process.env.TALLY) console.log(n, body.rows.length / 3 - (mark.at ?? 0)); mark.at = body.rows.length / 3; };
  const body = new Mesh(), glass = new Mesh(), right = side(1), left = side(-1);
  const openings = [...DOORS].reverse(); let from = -6;
  for (const [a, b] of [...openings, [6, 6]]) { if (a - from > .01) wall(body, glass, right, 1, from, a, RIGHT.filter(w => w[0] > from && w[1] < a)); from = b; }
  wall(body, glass, left, -1, -6, 6, LEFT.map(([a, b]) => [-b, -a]).reverse());
  mark('walls'); for (const d of DOORS) doorway(body, glass, right, d); mark('doors');
  grille(body, right, -4.10, .50, 1.10, 6); grille(body, right, 1.02, .50, 1.10, 6); grille(body, left, -2.2, .50, 1.10, 6); grille(body, left, 2.6, .50, 1.10, 6);
  for (const s of [-1, 1]) nose(body, glass, s); mark('noses');
  roof(body); mark('roof'); furniture(body); mark('furniture'); for (const x of BOGIES) bogie(body, x); mark('bogies'); underneath(body); mark('underneath'); saloon(body, glass); mark('saloon'); mirrors(body);
  // Reflectors and the housing of the side board, hung inside the glass.
  for (const f of [right, left]) for (const u of [-4.35, -.95, 3.95]) { body.style('lens', '#c96f1c', .05); body.grid((i, j) => f.at(u + [0, .09][i], [.69, .725][j], .006), 1, 1); }
  body.style('satin', '#17191a'); body.box([3.35, 2.315, W(2.3) - .13], [1.16, .25, .10], .012);
  return { body, glass };
}

// ---- The small model for the overhead view and the end of the street. ----
function far() {
  const m = new Mesh(), GLASS = '#1e2830';
  const zone = (f, us, ys, d = 0) => panel(m, f, us, ys, d);
  const pane = (f, a, b, lo, hi, n = 1) => { const mat = m.mat, c = m.colour; m.style('paint', GLASS); m.mat = 0; zone(f, steps(a, b, n), [lo, hi]); m.mat = mat; m.colour = c; };
  for (const sz of [-1, 1]) {
    const f = side(sz), doors = sz > 0 ? [...DOORS].reverse() : [], windows = sz > 0 ? RIGHT : LEFT.map(([a, b]) => [-b, -a]).reverse();
    let from = -6;
    for (const [a, b] of [...doors, [6, 6]]) {
      const us = [from, a];
      if (a - from > .01) {
        m.style('paint', CREAM);
        const cuts = [...new Set([from, a, ...BOGIES.flatMap(c => [-1.33, -1.17, 1.17, 1.33].map(d => (c + d) * sz)).filter(u => u > from && u < a)])].sort((p, q) => p - q);
        m.grid((i, j) => f.at(cuts[i], j ? .775 : clearance(cuts[i] * sz)), cuts.length - 1, 1);
        m.style('paint', RED); zone(f, us, [.775, 1.32, 1.57]); m.style('paint', CREAM); zone(f, us, [1.57, 1.66]);
        let c = from; for (const [p, q] of windows) if (p > from && q < a) { m.style('paint', CREAM); zone(f, [c, p], [1.66, 2.52]); pane(f, p, q, 1.66, 2.52); c = q; } m.style('paint', CREAM); zone(f, [c, a], [1.66, 2.52]);
      }
      if (b > a) for (let j = 0; j < 4; j++) { const p = mix(a, b, j / 4), w = (b - a) / 4; m.style('paint', CREAM); zone(f, [p, p + w], [BOTTOM, 1.03], -.01); zone(f, [p, p + .055], [1.03, 2.5], -.01); pane(f, p + .055, p + w - .055, 1.03, 2.5); m.style('paint', CREAM); zone(f, [p + w - .055, p + w], [1.03, 2.5], -.01); }
      from = b;
    }
    m.style('paint', CREAM); zone(f, [-6, 6], [2.52, 2.76, 2.88, 2.945]); m.style('roof', ROOF); zone(f, [-6, 6], [2.945, 2.99, 3.05]);
    m.grid((i, j) => [sz * [-6, 6][i], 3.05 + .036 * j, sz * .609 * (1 - j)], 1, 1);
  }
  for (const s of [-1, 1]) {
    const f = end(s), us = steps(-ARC, ARC, 14);
    m.style('paint', CREAM); zone(f, steps(-ARC, -CUT, 3), [.36, .775]); zone(f, steps(CUT, ARC, 3), [.36, .775]);
    m.style('paint', RED); zone(f, us, [.775, 1.32, 1.6]); m.style('rubber', '#2a201e'); zone(f, us, [.72, .865], .07);
    for (const [a, b] of [[-ARC + .07, -POST - .03], [-POST + .03, POST - .03], [POST + .03, ARC - .07]]) pane(f, a, b, 1.6, 2.56, 5);
    m.style('rubber', RUBBER); for (const u of [-POST, POST]) zone(f, [u - .03, u + .03], [1.6, 2.56]); m.style('paint', CREAM); for (const [a, b] of [[-ARC, -ARC + .07], [ARC - .07, ARC]]) zone(f, [a, b], [1.6, 2.56]);
    zone(f, us, [2.56, 2.76]); m.grid((i, j) => f.at(us[i], mix(2.76, paintEdge(us[i], s), j / 3)), 14, 3); m.style('satin', '#141516'); zone(f, steps(-.8, .8, 6), [2.60, 2.85], .016);
    m.style('roof', ROOF); m.grid((i, j) => f.at(us[i], mix(paintEdge(us[i], s), 3.05, j / 2)), 14, 2); m.grid((i, j) => { const e = f.at(us[i], 3.05); return [mix(e[0], s * 6, j), 3.05 + .036 * j, e[2] * (1 - j)]; }, 14, 1);
    for (const q of [-1, 1]) { m.style('lens', s > 0 ? '#fff6d8' : '#b3161b'); const o = f.at(q * uAt(.72), 1.2, .0); m.lathe(o, [s, 0, 0], [[0, .10], [.035, .09], [.04, .001]], 8); }
    m.style('satin', '#191a1a'); m.box([s * 6.42, .57, 0], [.1, .4, 1.6], 0); m.style('iron', IRON); m.box([s * 7.05, .505, 0], [.88, .13, .16], 0);
  }
  m.style('satin', '#1d1e1e'); m.box([0, .70, 0], [12.5, .12, 2.24], 0); m.box([0, .47, 0], [2.8, .33, 2.0], 0);
  for (const x of BOGIES) { m.style('iron', IRON); m.box([x, .42, 0], [2.0, .2, 1.3], 0); for (const dx of [-.95, .95]) for (const s of [-1, 1]) m.lathe([x + dx, .35, s * .675], [0, 0, s], [[0, .35], [.13, .345], [.13, .001]], 10); }
  for (const s of [-1, 1]) { m.style('satin', '#141516'); m.box([6.45, 2.14, s * 1.40], [.085, .36, .20], 0); }
  // Roof: the same things in the same places.
  for (const x of [.15, -3.95]) { m.style('roof', '#5b5e5f'); m.box([x, 3.11, 0], [.74, .06, 1.02], 0); m.style('roof', '#56595a'); m.box([x, 3.17, 0], [.8, .035, 1.08], 0); }
  m.style('satin', '#6f7473'); m.box([-1.85, 3.36, 0], [1.56, .03, .98], 0); m.style('satin', '#3a3d3c'); m.box([-1.85, 3.22, 0], [1.48, .22, .92], 0);
  m.style('paint', RED); m.box([5.22, 3.115, 0], [1.24, .10, 1.10], 0); m.style('paint', '#dedfda'); m.box([5.20, 3.215, 0], [1.14, .125, 1.0], .045); m.style('satin', '#232525'); for (const z of [-.24, .24]) m.box([5.24, 3.28, z], [.5, .02, .36], 0);
  for (const sz of [-1, 1]) { m.style('inside', '#5c5346'); m.box([3.0, 3.05, sz * .775], [2.5, .025, .21], 0); }
  m.style('rubber', '#1f2020'); m.box([.4, 3.09, .47], [2.2, .03, .07], 0);
  const x = 3.15; m.style('yellow', YELLOW); for (const z of [-.5, .5]) m.box([x, 3.26, z], [1.42, .05, .055], 0); for (const dx of [-.62, .62]) m.box([x + dx, 3.26, 0], [.055, .05, .95], 0);
  m.style('glaze', '#6e3524'); for (const dx of [-.44, .44]) for (const z of [-.5, .5]) m.box([x + dx, 3.15, z], [.08, .17, .08], 0);
  m.style('yellow', YELLOW);
  for (const s of [-1, 1]) { m.rod([x + s * .44, 3.315, -.56], [x + s * .44, 3.315, .56], .032, 5); for (const q of [-1, 1]) { m.rod([x + s * .44, 3.315, q * .52], [x + s * 1.1, 4.3, q * .44], .028, 5, .022, false); m.rod([x + s * 1.1, 4.3, q * .44], [x + s * .13, 5.49, q * .27], .018, 4, .014, false); } m.rod([x + s * 1.1, 4.3, -.44], [x + s * 1.1, 4.3, .44], .015, 4, .015, false); }
  for (const s of [-1, 1]) { m.style('satin', '#2c2d2d'); const zs = [-.96, -.76, -.55, .55, .76, .96]; m.tube(zs.map(z => [x + s * .15, 5.575 - .62 * Math.max(0, Math.abs(z) - .55) ** 2, z]), .02, 4); }
  return m;
}

// ---- Boards and fleet numbers: the bank's own pictures, new places. ----
function sheet(rows, at, n, colour, slot = 0, tall = 1) {
  const c = rgb(colour), P = (i, j) => ({ p: at(i / n, j / tall), uv: [i / n, j / tall] });
  for (let i = 0; i < n; i++) for (let j = 0; j < tall; j++) for (const t of [[P(i, j), P(i + 1, j), P(i + 1, j + 1)], [P(i, j), P(i + 1, j + 1), P(i, j + 1)]]) {
    const f = unit(cross(sub(t[1].p, t[0].p), sub(t[2].p, t[0].p))); for (const v of t) rows.push([...v.p, ...f, ...c, 0, 0, 0, slot, ...v.uv]);
  }
}
function boards() {
  const make = s => { const f = end(s), rows = []; sheet(rows, (u, v) => f.at((u - .5) * 1.46, 2.725 + (v - .5) * .228, .0205), 14, '#ffffff', 0, 4); return rows; };
  const f = side(1), sideways = []; sheet(sideways, (u, v) => [3.35 + (u - .5) * 1.08, 2.315 + (v - .5) * .19, W(2.3) - .075], 1, '#ffffff');
  const numbers = [], n = end(1), l = side(-1), GOLD = '#eab63c';
  for (let k = 0; k < 4; k++) {
    sheet(numbers, (u, v) => n.at((k + u - 2) * .118, 1.20 + (v - .5) * .185, .005), 2, GOLD, k, 2);
    sheet(numbers, (u, v) => f.at(3.72 + (k + u) * .072, 1.42 + (v - .5) * .113, .003), 1, GOLD, k);
    sheet(numbers, (u, v) => l.at(-5.45 + (k + u) * .072, 1.42 + (v - .5) * .113, .003), 1, GOLD, k);
  }
  return { front: make(1), back: make(-1), sideways, numbers };
}

const { body, glass } = near(), compact = far(), b = boards();
// Hands, shoes and spray leave the door leaves duller than the wall beside them.
for (const row of body.rows) if (row[13] === MAT.paint && Math.hypot(row[9], row[10], row[11]) > 0) {
  const t = Math.max(0, Math.min(1, (row[1] - .34) / 1.15)); [.60, .54, .46].forEach((q, k) => { row[6 + k] *= mix(q, .93, t); });
}
shade([body]); shade([compact], { cell: .07, rays: 32 });
// The forehead curves inside one cell of that grid and would darken itself in blots.
for (const m of [body, compact]) for (const row of m.rows) if (row[13] === MAT.paint && row[1] > 2.55) row[14] = Math.max(row[14], .8);
for (const r of glass.rows) r[14] = 1;
const lamp = end(1).at(-uAt(.72), 1.20, .03);
const draws = { compact: compact.rows, body: body.rows, glass: glass.rows, front: b.front, side: b.sideways, numbers: b.numbers, back: b.back };
for (const [name, rows] of Object.entries(draws)) for (const r of rows) {
  assert(r.length === 15 && r.every(Number.isFinite), name);
  assert(Math.abs(Math.hypot(r[3], r[4], r[5]) - 1) < .02, name + ' normal ' + r.slice(0, 6));
  assert(Math.abs(r[0]) < 7.56 && r[1] > -.03 && r[1] < WIRE + .001 && Math.abs(r[2]) < 1.56, name + ' outside ' + r.slice(0, 3));
}
console.log(Object.entries(draws).map(([k, v]) => k + ' ' + v.length / 3).join(', '), 'triangles; headlamp', lamp.map(v => v.toFixed(3)).join(' '));

const preview = process.argv.indexOf('--preview');
if (preview > 0) {
  const { BufferGeometry, Float32BufferAttribute, Group, Mesh: Solid, MeshStandardMaterial, DoubleSide } = await import('three');
  const { encode } = await import('../encode_glb.mjs');
  const rough = [[.4, 0], [.32, 0], [.78, 0], [.85, 0], [.42, 1], [.85, .3], [.55, 0], [.45, 0], [.28, .9], [.7, 0], [.15, 0], [.2, 0], [.6, 0]];
  const dir = process.argv[preview + 1]; mkdirSync(dir, { recursive: true });
  for (const [file, parts] of [['t3', ['body', 'glass', 'front', 'side', 'numbers']], ['t3-far', ['compact']]]) {
    const root = new Group(); root.name = file;
    for (const part of parts) for (const k of new Set(draws[part].map(r => ['body', 'compact'].includes(part) ? r[13] : -1))) {
      const rows = draws[part].filter(r => k < 0 || r[13] === k), g = new BufferGeometry();
      g.setAttribute('position', new Float32BufferAttribute(rows.flatMap(r => r.slice(0, 3)), 3)); g.setAttribute('normal', new Float32BufferAttribute(rows.flatMap(r => r.slice(3, 6)), 3));
      if (k >= 0) g.setAttribute('color', new Float32BufferAttribute(rows.flatMap(r => r.slice(6, 9).map(c => c * (.25 + .75 * r[14]))), 3));
      const mat = k >= 0 ? new MeshStandardMaterial({ name: part + k, vertexColors: true, roughness: rough[k][0], metalness: rough[k][1] })
        : part === 'glass' ? new MeshStandardMaterial({ name: 'Glass', color: '#43545b', transparent: true, opacity: .31, side: DoubleSide, roughness: .08 }) : new MeshStandardMaterial({ name: part, color: part === 'numbers' ? '#eab63c' : '#29371c', roughness: .5 });
      const solid = new Solid(g, mat); solid.name = part + k; root.add(solid);
    }
    writeFileSync(`${dir}/${file}.glb`, await encode(root));
  }
} else {
  const order = ['compact', 'body', 'glass', 'front', 'side', 'numbers', 'back'], total = order.reduce((n, k) => n + draws[k].length, 0);
  const head = Buffer.alloc(64); head.write('SOPT3RP1'); order.forEach((k, i) => head.writeUInt32LE(draws[k].length, 8 + 4 * i)); lamp.forEach((v, i) => head.writeFloatLE(v, 36 + 4 * i));
  const raw = Buffer.alloc(64 + total * 60); head.copy(raw); let o = 64;
  for (const k of order) for (const r of draws[k]) for (const v of r) { raw.writeFloatLE(v, o); o += 4; }
  const out = new URL('../../rust/assets/tram-t3-v1.bin.gz', import.meta.url); writeFileSync(out, gzipSync(raw, { level: 9 }));
  // The loader names the exact model it takes.
  const loader = new URL('../../rust/crates/sop-world/src/models/tram_service/t3.rs', import.meta.url), sha = createHash('sha256').update(raw).digest('hex');
  writeFileSync(loader, readFileSync(loader, 'utf8').replace(/(const SHA: &str = ").*?"/, `$1${sha}"`).replace(/(pub const VERTICES: usize = )[^;]+;/, `$1${total};`));
  console.log('vertices', total, 'bytes', raw.length, 'sha256', sha);
}
