// Join native parking transitions to the profiler by scene and frame.
// Placement events use the profiler clock. Split intervals at each event
// and report overlaps separately. An overlap doesn't establish causality.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

export function breakdown(trace, transitions, epoch) {
  assert.equal(trace.dropped_frames, 0);
  assert(trace.events.length < 4096, 'possibly truncated placement history');
  const frames = trace.frames.filter(f => f.scene_epoch === epoch && f.phase === 'interactive');
  const parking = transitions.filter(t => t.epoch === epoch);
  assert(frames.length && parking.length, 'need interactive frames and parking tracing');
  let state = 'None', frame = -1;
  for (const [i,t] of parking.entries()) {
    assert(!t.capped && t.ordinal === i+1 && t.before === state, 'incomplete parking history');
    assert(Number.isSafeInteger(t.frame) && t.frame >= frame && t.frame < frames.length);
    state = t.after;
    frame = t.frame;
  }
  const requests = trace.events.filter(e => e.name === 'placement_request' && e.value.epoch === epoch);
  assert(requests.every((e,i) => Number.isFinite(e.at_ms) && (!i || e.at_ms >= requests[i-1].at_ms)));
  const totals = { people:0, credit:0, worker:0, parkingOther:0, both:0, other:0 };
  const waits = [];
  let p = 0, q = 0, people = false;
  state = 'None';
  for (const [i,f] of frames.entries()) {
    assert.equal(f.frame, i, 'missing interactive frame');
    while (parking[p]?.frame === i) state = parking[p++].after;
    if (!f.fixed_step_held) continue;
    assert(Number.isFinite(f.interval_ms) && f.interval_ms >= 0 && Number.isFinite(f.at_ms));
    let cursor = f.at_ms - f.interval_ms;
    const gate = state === 'None' ? null :
      state.includes('"actual parking cold worker credit"') ? 'credit' :
      state.includes('"live.worker"') ? 'worker' : 'parkingOther';
    let w = waits.at(-1);
    if (!w || w.last+1 !== i || w.step !== f.physics_step) {
      w = {step:f.physics_step, first:i, ms:0, parts:{}};
      waits.push(w);
    }
    w.last = i;
    w.ms += f.interval_ms;
    function add(end) {
      if (end <= cursor) return;
      const key = people ? (gate ? 'both' : 'people') : gate ?? 'other';
      totals[key] += end - cursor;
      w.parts[key] = (w.parts[key] ?? 0) + end - cursor;
      cursor = end;
    }
    while (q < requests.length && requests[q].at_ms <= f.at_ms) {
      add(requests[q].at_ms);
      people = requests[q++].value.owner === 'people';
    }
    add(f.at_ms);
  }
  const held = waits.reduce((sum,w) => sum + w.ms, 0);
  assert(Math.abs(held - Object.values(totals).reduce((a,b) => a+b, 0)) < 1e-4);
  // A new consumer may take the same step after a few redraws without
  // a hold flag. Report a conservative observed interval, separate from
  // charged hold time. Do not bridge a step change or a scene change.
  const stalledSteps = [];
  for (let i = 0; i < frames.length;) {
    const start = frames[i], step = start.physics_step;
    let heldFrames = 0, spans = 0, previous = false;
    do {
      const current = Boolean(frames[i].fixed_step_held);
      if (current) {
        heldFrames++;
        if (!previous) spans++;
      }
      previous = current;
      i++;
    } while (i < frames.length && frames[i].physics_step === step);
    if (!heldFrames || !Number.isSafeInteger(step)) continue;
    const end = frames[i-1];
    const observedMs = end.at_ms - start.at_ms;
    assert(Number.isFinite(observedMs) && observedMs >= 0);
    stalledSteps.push({step, first:start.frame, last:end.frame, observedMs, heldFrames, spans});
  }
  stalledSteps.sort((a,b) => b.observedMs-a.observedMs);
  return {held, totals, stalledSteps, waits: waits.sort((a,b) => b.ms-a.ms)};
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  for (const dir of process.argv.slice(2)) {
    const trace = JSON.parse(readFileSync(join(dir,'trace.json')));
    const transitions = readFileSync(join(dir,'run.log'),'utf8').split(/\r?\n/)
      .filter(s => s.includes('r2_parking_transition')).map(s => JSON.parse(s).fields)
      .filter(t => t.message === 'r2_parking_transition');
    const epoch = trace.frames.at(-1).scene_epoch;
    const {held, totals, waits, stalledSteps} = breakdown(trace, transitions, epoch);
    console.log(JSON.stringify({dir, held, totals, worst: waits.slice(0,3), longestUnchanged: stalledSteps.slice(0,3)}, (_,v) =>
      typeof v === 'number' ? Math.round(v) : v));
  }
}
