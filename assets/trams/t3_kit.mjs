// Mesh helpers for the native game's Tatra T3R.P (t3.mjs). Metres; x forward, y up from the
// rail head, z to the tram's right (the door side). Every vertex keeps the bank's 60 byte
// layout: position, normal, linear colour, door movement, glow, then material and shade in uv.

// Read by fs_tram in rust/crates/sop-render/src/tram_service.wgsl; 0 is every older model.
export const MAT = { paint: 1, roof: 2, rubber: 3, steel: 4, iron: 5, satin: 6, yellow: 7, trim: 8,
  inside: 9, lens: 10, glaze: 11, carbon: 12 };

const linear = c => c < .04045 ? c / 12.92 : ((c + .055) / 1.055) ** 2.4;
export const rgb = hex => [1, 3, 5].map(i => linear(parseInt(hex.slice(i, i + 2), 16) / 255));
export const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const plus = (a, b, k = 1) => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k];
export const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const unit = a => { const l = Math.hypot(...a) || 1; return [a[0] / l, a[1] / l, a[2] / l]; };
export const mix = (a, b, t) => a + (b - a) * t;
export const steps = (a, b, n) => Array.from({ length: n + 1 }, (_, i) => a + (b - a) * i / n);

export class Mesh {
  constructor() { this.rows = []; this.move = null; this.style('paint', '#ffffff'); }
  style(mat, colour, glow = 0) { this.mat = MAT[mat]; this.colour = rgb(colour); this.glow = glow; return this; }
  vertex(p, n) {
    const o = this.move ? sub(this.move(p), p) : [0, 0, 0];
    this.rows.push([...p, ...n, ...this.colour, ...o, this.glow, this.mat, 1]);
  }
  tri(a, b, c, na, nb, nc) {
    const f = cross(sub(b, a), sub(c, a));
    if (Math.hypot(...f) < 1e-9) return;
    const n = na ? null : unit(f);
    this.vertex(a, na ?? n); this.vertex(b, nb ?? n); this.vertex(c, nc ?? n);
  }
  quad(a, b, c, d, n) { this.tri(a, b, c, ...(n ? [n[0], n[1], n[2]] : [])); this.tri(a, c, d, ...(n ? [n[0], n[2], n[3]] : [])); }
  // Rows of points; the outside is on the left of i cross j. Normals are averaged over the
  // grid unless given. `closed` joins the last column to the first.
  grid(at, cols, rows, { normal, closed = false } = {}) {
    const P = Array.from({ length: rows + 1 }, (_, j) => Array.from({ length: cols + 1 }, (_, i) => at(i, j)));
    let N;
    if (normal) N = P.map((r, j) => r.map((_, i) => normal(i, j)));
    else {
      N = P.map(r => r.map(() => [0, 0, 0]));
      for (let j = 0; j < rows; j++) for (let i = 0; i < cols; i++) {
        const f = cross(sub(P[j][i + 1], P[j][i]), sub(P[j + 1][i + 1], P[j][i]));
        const g = cross(sub(P[j + 1][i + 1], P[j][i]), sub(P[j + 1][i], P[j][i]));
        for (const [y, x] of [[j, i], [j, i + 1], [j + 1, i + 1]]) N[y][x] = plus(N[y][x], f);
        for (const [y, x] of [[j, i], [j + 1, i + 1], [j + 1, i]]) N[y][x] = plus(N[y][x], g);
      }
      if (closed) for (const r of N) r[0] = r[cols] = plus(r[0], r[cols]);
      N = N.map(r => r.map(unit));
    }
    for (let j = 0; j < rows; j++) for (let i = 0; i < cols; i++)
      this.quad(P[j][i], P[j][i + 1], P[j + 1][i + 1], P[j + 1][i], [N[j][i], N[j][i + 1], N[j + 1][i + 1], N[j + 1][i]]);
  }
  // A box with rounded edges: the flats keep their own normal and the edges blend.
  box([x, y, z], [a, b, c], r = .012, turn = null) {
    const h = [a / 2, b / 2, c / 2], e = Math.min(r, ...h.map(v => v * .8));
    const place = p => plus([x, y, z], turn ? turn(p) : p), face = n => turn ? unit(turn(n)) : n;
    const corner = (s, k) => place(s.map((v, i) => v * (h[i] - (i === k ? 0 : e))));
    const axis = (k, s) => { const n = [0, 0, 0]; n[k] = s; return n; };
    for (let k = 0; k < 3; k++) for (const s of [-1, 1]) {
      const [i, j] = s > 0 ? [(k + 1) % 3, (k + 2) % 3] : [(k + 2) % 3, (k + 1) % 3];
      const at = (p, q) => { const v = [0, 0, 0]; v[k] = s; v[i] = p; v[j] = q; return corner(v, k); };
      const n = face(axis(k, s));
      this.quad(at(-1, -1), at(1, -1), at(1, 1), at(-1, 1), [n, n, n, n]);
    }
    if (e < .003) return;
    for (let k = 0; k < 3; k++) for (const p of [-1, 1]) for (const q of [-1, 1]) {
      const i = (k + 1) % 3, j = (k + 2) % 3;
      const v = s => { const w = [0, 0, 0]; w[k] = s; w[i] = p; w[j] = q; return w; };
      const A = corner(v(-1), i), B = corner(v(1), i), C = corner(v(1), j), D = corner(v(-1), j);
      const ni = face(axis(i, p)), nj = face(axis(j, q));
      if (p * q > 0) this.quad(D, C, B, A, [nj, nj, ni, ni]); else this.quad(A, B, C, D, [ni, ni, nj, nj]);
    }
    for (const p of [-1, 1]) for (const q of [-1, 1]) for (const s of [-1, 1]) {
      const v = [p, q, s], P = [0, 1, 2].map(k => corner(v, k)), N = [0, 1, 2].map(k => face(axis(k, v[k])));
      if (p * q * s > 0) this.tri(P[0], P[1], P[2], ...N); else this.tri(P[0], P[2], P[1], N[0], N[2], N[1]);
    }
  }
  // Turned round an axis from `o` along `d`: pairs of distance and radius.
  lathe(o, d, profile, sides = 12, sharp = false) {
    const w = unit(d), u = unit(cross(w, Math.abs(w[1]) > .9 ? [1, 0, 0] : [0, 1, 0])), v = cross(w, u);
    const at = (i, [h, r]) => { const a = i * 2 * Math.PI / sides; return plus(plus(plus(o, w, h), u, r * Math.cos(a)), v, r * Math.sin(a)); };
    if (!sharp) return this.grid((i, j) => at(i, profile[j]), sides, profile.length - 1, { closed: true });
    for (let j = 1; j < profile.length; j++) this.grid((i, k) => at(i, profile[j - 1 + k]), sides, 1, { closed: true });
  }
  rod(a, b, r, sides = 8, end = r, caps = true) {
    const d = sub(b, a), l = Math.hypot(...d);
    this.lathe(a, d, [[0, r], [l, end]], sides);
    if (caps) { this.lathe(a, d, [[0, .0001], [0, r]], sides); this.lathe(a, d, [[l, end], [l, .0001]], sides); }
  }
  // A cable or bent bar through points, with one ring at each.
  tube(points, r, sides = 6) {
    const dirs = points.map((p, i) => unit(sub(points[Math.min(i + 1, points.length - 1)], points[Math.max(i - 1, 0)])));
    let u = unit(cross(dirs[0], Math.abs(dirs[0][1]) > .9 ? [1, 0, 0] : [0, 1, 0]));
    const rings = points.map((p, i) => {
      u = unit(plus(u, dirs[i], -dot(u, dirs[i]))); const v = cross(dirs[i], u);
      return Array.from({ length: sides + 1 }, (_, k) => { const a = k * 2 * Math.PI / sides; return plus(plus(p, u, r * Math.cos(a)), v, r * Math.sin(a)); });
    });
    this.grid((i, j) => rings[j][i], sides, points.length - 1, { closed: true });
  }
}

// ---- Panels on a curved wall: at(u, y, out), u to the viewer's right, seen from outside. ----
export function rounded(a, b, lo, hi, r, corner = 4, along = 1, up = 1) {
  const out = [], cs = [[b - r, hi - r, 0], [a + r, hi - r, 1], [a + r, lo + r, 2], [b - r, lo + r, 3]];
  for (let k = 0; k < 4; k++) {
    const [x, y, q] = cs[k];
    for (let i = 0; i <= corner; i++) {
      const t = (q + i / corner) * Math.PI / 2; out.push([x + r * Math.cos(t), y + r * Math.sin(t), Math.cos(t), Math.sin(t)]);
    }
    const n = k % 2 ? up : along, p = out.at(-1), [X, Y, Q] = cs[(k + 1) % 4], t = Q * Math.PI / 2;
    const q2 = [X + r * Math.cos(t), Y + r * Math.sin(t)];
    for (let i = 1; i < n; i++) out.push([mix(p[0], q2[0], i / n), mix(p[1], q2[1], i / n), p[2], p[3]]);
  }
  return out;
}
// Strip along a loop; the profile is distance out from the opening and height off the wall.
export function sweep(m, at, loop, profile) {
  const n = loop.length;
  m.grid((i, j) => { const [u, y, a, b] = loop[i % n], [t, d] = profile[j]; return at(u + a * t, y + b * t, d); }, n, profile.length - 1, { closed: true });
}
// The panel round a rounded opening, out to the straight edges of its cell.
export function surround(m, at, [a, b, lo, hi], loop, normal) {
  const n = loop.length;
  const edge = ([u, y, du, dy]) => {
    // Out along the corner's own direction to the first edge of the cell.
    let t = Infinity;
    if (du > .001) t = Math.min(t, (b - u) / du); if (du < -.001) t = Math.min(t, (a - u) / du);
    if (dy > .001) t = Math.min(t, (hi - y) / dy); if (dy < -.001) t = Math.min(t, (lo - y) / dy);
    return [u + du * t, y + dy * t];
  };
  const outer = loop.map(edge), near = (p, q) => Math.abs(p - q) < 1e-6;
  const P = (p, d = 0) => at(p[0], p[1], d), N = p => normal(p[0], p[1]);
  for (let i = 0; i < n; i++) {
    const j = (i + 1) % n, A = loop[i], B = loop[j], C = outer[j], D = outer[i];
    m.quad(P(A), P(D), P(C), P(B), [N(A), N(D), N(C), N(B)]);
    const on = p => [near(p[0], a) || near(p[0], b), near(p[1], lo) || near(p[1], hi)];
    const c = on(C), d = on(D);
    if (c[0] !== d[0] && !(c[0] && c[1]) && !(d[0] && d[1])) { // the cell's own corner
      const K = [c[0] ? C[0] : D[0], c[1] ? C[1] : D[1]];
      m.tri(P(D), P(K), P(C), N(D), N(K), N(C));
    }
  }
}

// How much sky each vertex sees, from rays through a 4 cm picture of the solid parts.
export function shade(meshes, { ground = 0, cell = .045, rays = 40, reach = 1.3 } = {}) {
  const lo = [-7.7, -.1, -1.75], size = [15.4, 5.9, 3.5].map(v => Math.ceil(v / cell)), solid = new Uint8Array(size[0] * size[1] * size[2]);
  const index = p => { const q = p.map((v, i) => Math.floor((v - lo[i]) / cell)); return q.some((v, i) => v < 0 || v >= size[i]) ? -1 : (q[0] * size[1] + q[1]) * size[2] + q[2]; };
  for (const m of meshes) for (let k = 0; k < m.rows.length; k += 3) {
    const [a, b, c] = [0, 1, 2].map(i => m.rows[k + i].slice(0, 3)), ab = sub(b, a), ac = sub(c, a);
    const n = Math.max(1, Math.ceil(Math.max(Math.hypot(...ab), Math.hypot(...ac), Math.hypot(...sub(c, b))) / (cell * .7)));
    for (let i = 0; i <= n; i++) for (let j = 0; j <= n - i; j++) { const q = index(plus(plus(a, ab, i / n), ac, j / n)); if (q >= 0) solid[q] = 1; }
  }
  const dirs = Array.from({ length: rays }, (_, i) => { const y = 1 - 2 * (i + .5) / rays, a = i * 2.399963, r = Math.sqrt(1 - y * y); return [r * Math.cos(a), y, r * Math.sin(a)]; });
  const known = new Map();
  for (const m of meshes) for (const row of m.rows) {
    const p = row.slice(0, 3), n = row.slice(3, 6), key = [...p, ...n].map(v => Math.round(v * 200)).join();
    let light = known.get(key);
    if (light === undefined) {
      let open = 0, all = 0; const from = plus(p, n, cell * 1.5);
      for (const d of dirs) {
        const w = dot(d, n); if (w <= .05) continue; all += w; let clear = 1;
        for (let t = cell; t < reach; t += cell * .8) {
          const q = plus(from, d, t); if (q[1] < ground) { clear = .35; break; }
          const i = index(q); if (i >= 0 && solid[i]) { clear = Math.min(1, t / reach) ** 1.5 * .7; break; }
        }
        open += w * clear;
      }
      known.set(key, light = all ? open / all : 1);
    }
    row[14] = light;
  }
}
