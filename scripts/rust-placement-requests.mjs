// Join sampled population holds to the active placement request on the same clock.
// A coincident request is evidence of demand, not proof it was the only consumer.
import assert from 'node:assert/strict';
import fs from 'node:fs';

function placementReport(path) {
  const {events, frames, startup, dropped_frames} = JSON.parse(fs.readFileSync(path));
  assert.equal(dropped_frames, 0, 'dropped frames prevent complete attribution');
  const changes = events.filter(e => e.name === 'placement_request');
  assert(changes.length, 'requires placement diagnostics');
  assert(changes.length < 512 && events.length < 4096, 'possibly truncated placement history');
  const last = frames.at(-1).at_ms;
  const results = events.filter(e => e.name === 'reserved_tile_result');
  const windows = changes.map(({value:v, at_ms:start}, i) => {
    const end = changes[i+1]?.at_ms ?? last;
    const tiles = v.tiles?.map(t => {
      const tile = t.tile.join('_');
      const matches = results.filter(e => e.value.ticket.tile.join('_') === tile &&
        e.at_ms >= start && e.at_ms <= end);
      const jobs = startup.filter(j => j.name === 'tile_build_'+tile &&
        j.start_ms + j.duration_ms > start && j.start_ms < end);
      return {...t, tile, results:matches.map(e => ({at:e.at_ms, ...e.value.ticket,
        accepted:e.value.accepted, failures:e.value.counts.failed})), jobs};
    });
    return {...v, start, end, tiles, sampledMs:0};
  });
  const byPhase = {};
  const add = (name, ms) => { if (ms > 0) byPhase[name] = (byPhase[name] ?? 0) + ms; };
  let total = 0;
  for (let i=1; i<frames.length; ++i) {
    const f = frames[i], p = frames[i-1];
    if (f.scene_epoch !== p.scene_epoch || f.consumer_wait !== 'actual_source_crowd_place') continue;
    const elapsed = f.at_ms - p.at_ms;
    assert(elapsed >= 0);
    total += elapsed;
    let remaining = elapsed;
    for (const w of windows) {
      if (!w.owner || w.epoch !== f.scene_epoch) continue;
      const duration = Math.min(f.at_ms,w.end) - Math.max(p.at_ms,w.start);
      if (duration <= 0) continue;
      add(w.owner + '/' + (w.choice?.phase ?? 'other'), duration);
      w.sampledMs += duration;
      remaining -= duration;
    }
    assert(remaining >= -1e-6);
    add('unattributed',remaining);
  }
  return {path,total,byPhase,requests:windows.filter(w=>w.owner)};
}

assert(process.argv.length > 2, 'pass one or more trace.json paths');
console.log(JSON.stringify(process.argv.slice(2).map(placementReport), null, 2));
