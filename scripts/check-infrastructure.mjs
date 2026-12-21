// Check the profiles embedded in the exported GLBs against an assembled map.
// node scripts/check-infrastructure.mjs [public/data/praha_now]
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { gunzipSync } from 'node:zlib';
import { onPolygons } from '../src/map/geo.ts';
import { decodeLevels, heightSampler, withRamps } from '../src/terrain.ts';
import sites from '../assets/infrastructure/placements.json' with { type: 'json' };

const dir = process.argv[2] ?? 'public/data/praha_now';
const json = path => JSON.parse(readFileSync(join(dir, path), 'utf8'));
const index = json('index.json');
assert.deepEqual([index.origin, index.tile, index.bbox_wgs84], [sites.origin, sites.tile, sites.bbox],
  'Infrastructure profiles belong to a different grid');
const { n, step } = index.terrain;

for (const { name, file } of sites.models) {
  const { home, supports, polygons } = sites.placed.find(p => p.name === name);
  assert.deepEqual(polygons, [], name + ' must not replace valley buildings');
  const tile = json('tiles/' + home + '.json');
  const glb = readFileSync(join('public', file));
  const doc = JSON.parse(glb.toString('utf8', 20, 20 + glb.readUInt32LE(12)));
  const { level, rows } = doc.nodes[0].extras.deckProfile;
  const raw = readFileSync(join(dir, 'tiles', home + '.levels.bin' + (index.gzip ? '.gz' : '')));
  const data = index.gzip ? gunzipSync(raw) : raw;
  const levels = decodeLevels(data.buffer.slice(data.byteOffset, data.byteOffset + data.byteLength),
    n, tile.structures.length, 0);
  const i = tile.structures.findIndex(s => s.level === level);
  assert(i >= 0, name + ' missing level ' + level);
  const structure = tile.structures[i];
  const inside = onPolygons(structure.polys);
  const height = withRamps(heightSampler(levels[i], tile.box, n, step), structure.ramps, 0);
  let samples = 0, worst = 0;
  for (let k = 1; k < rows.length; k++) {
    const a = rows[k - 1], b = rows[k], count = Math.ceil(b[0] - a[0]);
    // Sample just inside each tile, including both sides of streaming seams.
    for (let j = 0; j < count; j++) {
      const [station, lx, ly, rx, ry, z] = a.map((v, d) => v + (b[d] - v) * (j + .5) / count);
      for (const f of [.025, .25, .5, .75, .975]) {
        const x = lx + f * (rx - lx), y = ly + f * (ry - ly);
        const delta = Math.abs(height(x, y) - z);
        assert(inside(x, y) && delta < .15, `${name} at ${station}, fraction ${f}: deck offset ${delta} m`);
        worst = Math.max(worst, delta);
        samples++;
      }
    }
  }
  const solid = onPolygons(supports);
  for (const edge of [...tile.drive, ...tile.walk]) {
    if (edge.level || edge.bridge || edge.tunnel) continue;
    for (let k = 1; k < edge.pts.length; k++) {
      const [x, y] = edge.pts[k - 1], [xx, yy] = edge.pts[k];
      const count = Math.max(1, Math.ceil(Math.hypot(xx - x, yy - y) * 4));
      for (let j = 0; j <= count; j++) {
        assert(!solid(x + (xx - x) * j / count, y + (yy - y) * j / count),
          `${name} blocks ${edge.name ?? edge.id} on the ground`);
      }
    }
  }
  console.log(`${name}: ${samples} deck samples, max offset ${worst.toFixed(3)} m, ground routes clear`);
}
