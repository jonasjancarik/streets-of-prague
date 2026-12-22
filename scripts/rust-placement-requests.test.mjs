import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const cli = fileURLToPath(new URL('./rust-placement-requests.mjs', import.meta.url));

function readTrace(t, trace) {
  const dir = mkdtempSync(join(tmpdir(), 'sop-placement-'));
  t.after(() => rmSync(dir, {recursive:true, force:true}));
  const path = join(dir, 'trace.json');
  writeFileSync(path, JSON.stringify(trace));
  return JSON.parse(execFileSync(process.execPath, [cli, path], {stdio:'pipe'}))[0];
}
function sample() {
  const frame = (at_ms, scene_epoch=2) => ({
    at_ms, scene_epoch, consumer_wait:'actual_source_crowd_place',
  });
  const request = (at_ms, owner, extra={}) => ({
    name:'placement_request', at_ms, value:{epoch:2, owner, ...extra},
  });
  return {
    dropped_frames:0,
    frames:[frame(0,1), frame(100), frame(120), frame(140), frame(160)],
    events:[
      request(104, 'people', {choice:{phase:'retry'},tiles:[{tile:[58,64]}]}),
      {name:'reserved_tile_result',at_ms:109,value:{ticket:{tile:[58,64],generation:83},
        accepted:true, counts:{failed:0}}},
      request(114, 'traffic'), request(136,null),
    ],
    startup:[
      {name:'tile_build_58_64',start_ms:101,duration_ms:6},
      {name:'tile_build_58_64',start_ms:114,duration_ms:20},
      {name:'tile_build_57_64',start_ms:104,duration_ms:6},
    ],
  };
}

test('split frame intervals once and join only the requested tile', t => {
  const r = readTrace(t, sample());
  assert.equal(r.total,60);
  assert.deepEqual(r.byPhase,{'people/retry':10,'traffic/other':22,unattributed:28});
  assert.equal(r.requests.length,2);
  const tile = r.requests[0].tiles[0];
  assert.equal(tile.jobs.length,1);
  assert.equal(tile.results[0].generation,83);
});

test('do not assign stale requests across scenes', t => {
  const trace = sample();
  trace.events[0].value.epoch=1;
  assert.deepEqual(readTrace(t,trace).byPhase,{'traffic/other':22,unattributed:38});
});

test('refuse incomplete histories', t => {
  const trace = sample();
  assert.throws(() => readTrace(t,{...trace,dropped_frames:1}),/dropped frames/);
  assert.throws(() => readTrace(t,{...trace,events:[]}),/requires placement/);
  assert.throws(() => readTrace(t,{...trace,events:Array(512).fill(trace.events[0])}),/truncated/);
});
