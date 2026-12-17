// Recreate fixtures/tram-wires.json from the actual source src/wires.ts on real
// local tiles (Node 24 strips TypeScript types; no built game is involved).
// Inputs follow src/tiles.ts exactly: tram rails, the `outlines` building rings
// (grounded, IPR solid, solid landmarks), road+sett+dirt for onRoad and the tile
// box for ownership. Heights are fixed analytic functions shared with the Rust
// test, so the comparison covers the wire builder, not the terrain samplers.
import '../../scripts/offline-city.mjs';
import { readFileSync, writeFileSync, existsSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { gunzipSync } from 'node:zlib';
import { resolve } from 'node:path';
import * as THREE from 'three';
const { overheadWires } = await import('../../src/wires.ts');
import { GALVANISED } from '../../src/wear.ts';

// Verbatim src/parking.ts inRing/inPoly (its module imports code that Node's
// type stripping cannot load).
function inRing(x, y, ring) {
  let inside = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [xi, yi] = ring[i], [xj, yj] = ring[j];
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}
const inPoly = (x, y, rings) => inRing(x, y, rings[0]) && !rings.slice(1).some((h) => inRing(x, y, h));

const data = resolve(import.meta.dirname, '../../public/data');
const out = resolve(import.meta.dirname, 'fixtures/tram-wires.json');
const RAISED = 3; // src/tiles.ts
const terrain = (x, y) => 190 + 0.013 * x - 0.007 * y;
const ground = (x, y) => terrain(x, y) + 1.5 + 0.004 * x;

const fnv = (bytes) => {
  let h = 0xcbf29ce484222325n;
  for (const b of bytes) h = BigInt.asUintN(64, (h ^ BigInt(b)) * 0x100000001b3n);
  return h.toString(16).padStart(16, '0');
};
const f32 = (a) => new Uint8Array(a.buffer, a.byteOffset, a.byteLength);

const cases = [
  ...['1_0', '1_1', '1_2', '1_3', '1_4', '2_2', '3_2', '4_0', '4_1', '4_2', '4_3', '4_4'].map((k) => ['ujezd_now', k, true]),
  ['praha_now', '22_64', true],
  ['praha_now', '22_64', false],
  ['praha_now', '51_42', true],
  ['praha_now', '44_63', true],
];
const tiles = [];
for (const [area, k, withIpr] of cases) {
  const raw = readFileSync(`${data}/${area}/tiles/${k}.json`);
  const t = JSON.parse(raw[0] === 0x1f ? gunzipSync(raw) : raw);
  const landmarks = existsSync(`${data}/${area}/landmarks.json`) ? JSON.parse(readFileSync(`${data}/${area}/landmarks.json`)) : [];
  const marks = landmarks.filter((l) => l.tiles.includes(k));
  const grounded = (b) => !((b.minh ?? 0) >= RAISED);
  const iprSolid = withIpr && t.solid ? t.solid : null;
  const outlines = [...t.buildings.filter((b) => grounded(b) && (!iprSolid || b.noIpr)).map((b) => ({ rings: b.rings })),
    ...(iprSolid ?? []).map((rings) => ({ rings })), ...marks.filter((l) => l.solid).flatMap((l) => l.polygons.map((rings) => ({ rings })))];
  const roads = [...(t.roads.road || []), ...(t.roads.sett || []), ...(t.roads.dirt || [])];
  const [x0, y0, x1, y1] = t.box;
  const { meshes, posts } = overheadWires(t.rails.filter((r) => r.kind === 'tram').map((r) => r.pts), outlines.map((b) => b.rings[0]), ground, terrain,
    (x, y) => roads.some((rings) => inPoly(x, y, rings)), (x, y) => x >= x0 && x < x1 && y >= y0 && y < y1);
  const wire = meshes.find((m) => !m.geometry.attributes.wearH)?.geometry.attributes;
  const pole = meshes.find((m) => m.geometry.attributes.wearH)?.geometry.attributes;
  const poleBytes = [];
  for (let i = 0; pole && i < pole.position.count; i++) {
    poleBytes.push(...f32(new Float32Array([pole.position.getX(i), pole.position.getY(i), pole.position.getZ(i),
      pole.normal.getX(i), pole.normal.getY(i), pole.normal.getZ(i), pole.wearH.getX(i)])));
  }
  // Each pole's vertex range and its span wire's are private to wires.ts. Its own
  // knocked() collapses exactly those ranges onto their first vertex and, with the
  // meshes not in a scene, stops there; the changed vertices give the ranges back.
  const ranges = (attr, before) => {
    let lo = Infinity, hi = -Infinity;
    for (let v = 0; v < attr.count; v++) {
      if ([0, 1, 2].some((c) => attr.array[v * 3 + c] !== before[v * 3 + c])) { lo = Math.min(lo, v); hi = Math.max(hi, v); }
    }
    attr.array.set(before);
    return Number.isFinite(lo) ? [lo - 1, hi + 1] : [0, 0];
  };
  const spans = posts.map((p) => {
    const w = wire ? wire.position.array.slice() : null, q = pole.position.array.slice();
    p.knocked({}, 0);
    return [...ranges(pole.position, q), ...(w ? ranges(wire.position, w) : [0, 0])];
  });
  tiles.push({
    area, tile: k, with_ipr: withIpr, input_fnv: fnv(raw), input_sha256: createHash('sha256').update(raw).digest('hex'),
    landmarks: marks.filter((l) => l.solid).length,
    wire_vertices: wire ? wire.position.count : 0, wire_fnv: wire ? fnv(f32(wire.position.array)) : null,
    pole_vertices: pole ? pole.position.count : 0, pole_fnv: pole ? fnv(new Uint8Array(poleBytes)) : null,
    // [x, y, z, pole vertices from, to, span wire vertices from, to]
    posts: posts.map((p, i) => [p.x, p.y, p.z, ...spans[i]]),
  });
}
// The materials' linear colours as the GPU receives them (Float32).
const linear = (hex) => { const c = new THREE.Color(hex); return [...new Float32Array([c.r, c.g, c.b])]; };
writeFileSync(out, JSON.stringify({
  source: 'src/wires.ts', heights: 'terrain=190+0.013x-0.007y; track=terrain+1.5+0.004x',
  colors: { wire: linear('#202223'), pole: linear(GALVANISED) }, tiles,
}, null, 1) + '\n');
console.log(`Wrote ${out}: ${tiles.map((t) => `${t.area}/${t.tile}${t.with_ipr ? '' : ' osm'} ${t.wire_vertices}/${t.pole_vertices}/${t.posts.length}`).join(', ')}`);
