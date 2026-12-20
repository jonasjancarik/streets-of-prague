#!/usr/bin/env node
// Check mergeLane (src/lanePieces.ts): the lane ahead of a car, in 4 m pieces, merged
// where it runs straight, kept where it bends or jumps, distances along kept.
import assert from 'node:assert/strict';
import { mergeLane } from '../src/lanePieces.ts';

// Pieces between the points given, five numbers a piece (start, end, distance along).
function lane(points) {
  const out = []; let d = 0;
  for (let i = 1; i < points.length; i++) {
    const [ax, ay] = points[i - 1], [bx, by] = points[i];
    out.push(ax, ay, bx, by, d); d += Math.hypot(bx - ax, by - ay);
  }
  return out;
}
const pieces = (l, n) => Array.from({ length: n }, (_, i) => l.slice(i * 5, i * 5 + 5).map((v) => +v.toFixed(3)));

// A straight street, slightly wavy (1 cm): one piece.
{
  const l = lane(Array.from({ length: 11 }, (_, i) => [i * 4, i % 2 ? 0.01 : 0]));
  const n = mergeLane(l, 10, 0.03);
  assert.equal(n, 1);
  assert.deepEqual(pieces(l, n), [[0, 0, 40, 0, 0]]);
}
// A right-angled turn after 20 m: two pieces, the second starting 20 m along.
{
  const pts = [...Array.from({ length: 6 }, (_, i) => [i * 4, 0]), ...Array.from({ length: 5 }, (_, i) => [20, (i + 1) * 4])];
  const l = lane(pts), n = mergeLane(l, 10, 0.03);
  assert.equal(n, 2);
  assert.deepEqual(pieces(l, n), [[0, 0, 20, 0, 0], [20, 0, 20, 20, 20]]);
}
// A gentle curve (radius 600 m): every point where pieces met stays within 3 cm.
{
  const pts = Array.from({ length: 16 }, (_, i) => [600 * Math.sin(i * 4 / 600), 600 - 600 * Math.cos(i * 4 / 600)]);
  const l = lane(pts), orig = l.slice(), n = mergeLane(l, 15, 0.03);
  assert.ok(n > 1 && n < 15, `curve merged into ${n}`);
  for (let j = 0; j < 15; j++) {
    const px = orig[j * 5 + 2], py = orig[j * 5 + 3];
    const d = Math.min(...Array.from({ length: n }, (_, k) => {
      const [ax, ay, bx, by] = l.slice(k * 5, k * 5 + 4), ux = bx - ax, uy = by - ay, len = Math.hypot(ux, uy);
      const u = Math.max(0, Math.min(len, ((px - ax) * ux + (py - ay) * uy) / len));
      return Math.hypot(px - ax - ux * u / len, py - ay - uy * u / len);
    }));
    assert.ok(d <= 0.03 + 1e-9, `point ${j} is ${d} m off`);
  }
}
// Pieces that don't join (a leg ending where the next doesn't start) aren't merged.
{
  const l = [0, 0, 4, 0, 0, 4, 0.5, 8, 0.5, 4, 8, 0.5, 12, 0.5, 8];
  assert.equal(mergeLane(l, 3, 0.03), 2);
}
console.log('lane pieces: ok');
