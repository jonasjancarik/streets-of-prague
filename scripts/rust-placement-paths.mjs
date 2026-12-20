// Reconstruct paths for offline comparison from rust-placement-requests.mjs output.
// node scripts/rust-placement-paths.mjs MAP_DIRECTORY REQUESTS.json [...]
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import assert from 'node:assert/strict';

const [map,...reports] = process.argv.slice(2);
assert(map && reports.length, 'pass a map directory and placement request reports');
const tiles = new Map(), paths = [];
for (const report of reports) {
  for (const {requests} of JSON.parse(readFileSync(report))) {
    for (const {tiles: homes, choice, sampledMs} of requests) {
      if (!(sampledMs > 0) || choice?.phase !== 'retry' || !choice.relocate) continue;
      assert(choice.owned && choice.live, 'cannot reconstruct a retired edge');
      let edge;
      for (const {tile} of homes) {
        assert.match(tile, /^-?\d+_-?\d+$/);
        if (!tiles.has(tile)) {
          const {walk} = JSON.parse(readFileSync(join(map,'tiles',tile+'.json')));
          tiles.set(tile, walk);
        }
        const found = tiles.get(tile).find(e => e.id === choice.edge);
        if (!found) continue;
        if (edge) {
          assert.deepEqual(found.pts, edge.pts, 'inconsistent edge copies');
          assert.equal(found.width, edge.width, 'inconsistent edge widths');
        }
        edge = found;
      }
      assert(edge, 'missing edge '+choice.edge);
      paths.push({id:edge.id, pts:edge.pts, width:edge.width, length:choice.length,
        station:choice.station, point:choice.point, missing:homes.filter(t=>!t.resident).map(t=>t.tile)});
    }
  }
}
assert(paths.length, 'no held relocation retries');
console.log(JSON.stringify(paths));
