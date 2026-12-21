import type { Point2 } from './geo.ts';

// Round interior corners with tangent quadratic arcs. The two cuts on a
// segment can meet at its midpoint but never cross. Leave endpoints alone
// at switches, tile edges and deck joins. Mirrored in sop-world/tram_parts.
export function smoothTramTrack(pts: Point2[]): Point2[] {
  if (pts.length < 3) return pts;
  const out = [pts[0]];
  for (let i = 1; i + 1 < pts.length; i++) {
    const a = pts[i - 1], b = pts[i], c = pts[i + 1];
    const x = a[0] - b[0], y = a[1] - b[1], u = c[0] - b[0], v = c[1] - b[1];
    const d = Math.hypot(x, y), e = Math.hypot(u, v);
    if (Math.min(d, e) < 0.05 || x * u + y * v > -0.8 * d * e) {
      out.push(b);
      continue;
    }
    const bend = Math.hypot(x / d + u / e, y / d + v / e);
    // Midpoint displacement from b is cut * bend / 4. Cap it at 4 cm
    // on sparse maps. On surveyed curves it's usually a few millimetres.
    const cut = Math.min(d / 2, e / 2, 0.16 / bend);
    const n = Math.ceil(Math.sqrt(cut * bend / 0.004)); // <= 1 mm chord error
    if (n <= 1 || cut < bend) {
      out.push(b);
      continue;
    }
    for (let j = 0; j <= n; j++) {
      const t = j / n, l = cut * (1 - t) ** 2 / d, r = cut * t * t / e;
      const p: Point2 = [b[0] + x * l + u * r, b[1] + y * l + v * r];
      const last = out[out.length - 1];
      if (j || Math.hypot(p[0] - last[0], p[1] - last[1]) > 0.001) out.push(p);
    }
  }
  out.push(pts[pts.length - 1]);
  return out;
}
