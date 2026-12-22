// Reconstruct paths for offline comparison from rust-placement-requests.mjs output.
// node scripts/rust-placement-paths.mjs MAP_DIRECTORY REQUESTS.json [...]
// node scripts/rust-placement-paths.mjs --transfer MAP_DIRECTORY TRACE.json [...]
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import assert from 'node:assert/strict';

// The scripted train transfer parks the simulation clock. Its regular
// gameplay frame wait field is empty. Use the actual cursor intervals
// on the trace clock, including indoor and newly added pedestrians.
function transferRequests(trace) {
  assert.equal(trace.dropped_frames, 0);
  const changes = trace.events.filter(e => e.name === 'placement_request');
  assert(changes.length < 512 && trace.events.length < 4096, 'truncated transfer');
  const requests = [];
  let retired = 0;
  for (const [i, {value, at_ms}] of changes.entries()) {
    if (value.owner !== 'people' || !value.choice) continue;
    const end = changes[i+1]?.at_ms;
    assert(end >= at_ms, 'missing end of held interval');
    if (!value.choice.live || !value.choice.owned) {
      retired++;
      continue;
    }
    requests.push({choice:value.choice, tiles:value.tiles.map(t=>({...t,tile:t.tile.join('_')}))});
  }
  console.error('transfer paths', requests.length, 'excluded retired or unowned', retired);
  return [{requests}];
}
const transfer = process.argv[2] === '--transfer';
const [map,...reports] = process.argv.slice(transfer ? 3 : 2);
assert(map && reports.length, 'pass a map directory and placement request reports');
const tiles = new Map(), paths = [];
for (const report of reports) {
  const data = JSON.parse(readFileSync(report));
  for (const {requests} of transfer ? transferRequests(data) : data) {
    for (const {tiles: homes, choice, sampledMs} of requests) {
      if (!transfer && (!(sampledMs > 0) || choice?.phase !== 'retry' || !choice.relocate)) continue;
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
