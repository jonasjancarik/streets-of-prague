// Offline analysis of a marked, uninterrupted native R2 trace window.
// The first frame is the anchor. Only intervals ending after it count.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const [path, begin, end, sequence] = process.argv.slice(2);
const first = Number(begin), last = Number(end);
assert(path && process.argv.length <= 6 && Number.isSafeInteger(first) &&
  Number.isSafeInteger(last) && first >= 0 && last > first,
  'Usage: node native-window.mjs trace.json FIRST LAST [INPUT_SEQUENCE]');
const trace = JSON.parse(readFileSync(path, 'utf8'));
assert(!trace.metadata?.failure && trace.dropped_frames === 0, 'Failed or incomplete frame trace');
const frames = trace.frames.filter(f => f.frame >= first && f.frame <= last);
assert.equal(frames.length, last - first + 1, 'Missing or repeated frames');
const anchor = frames[0];
assert(Number.isSafeInteger(anchor.scene_epoch), 'Missing scene epoch');
const gaps = [];
for (const [i, f] of frames.entries()) {
  assert(f.frame === first + i && f.phase === 'interactive' && f.scene_epoch === anchor.scene_epoch,
    'Select one contiguous interactive scene');
  assert(Number.isFinite(f.at_ms) && Number.isSafeInteger(f.physics_step) &&
    Number.isSafeInteger(f.completed_world_steps), 'Need native R2 frame timestamps and both counters');
  if (i) {
    const gap = f.at_ms - frames[i - 1].at_ms;
    assert(gap > 0, 'Non-increasing frame time');
    gaps.push(gap);
  }
}

const ms = x => Math.round(x * 100) / 100;
function progress(key) {
  let peak = 0, start = anchor, longest = 0, range = null;
  for (let i = 1; i < frames.length; ++i) {
    const f = frames[i], delta = f[key] - frames[i - 1][key];
    assert(delta >= 0, key + ' reset within window');
    peak = Math.max(peak, delta);
    if (delta) start = f;
    const duration = f.at_ms - start.at_ms;
    if (duration > longest) {
      longest = duration;
      range = [start.frame, f.frame];
    }
  }
  return { steps: frames.at(-1)[key] - anchor[key], peakStepsPerFrame: peak,
    longestUnchangedMs: ms(longest), unchangedFrames: range };
}

const slow = gaps.filter(gap => gap > 100).length;
gaps.sort((a, b) => a - b);
const report = {
  first, last, scene: anchor.scene_epoch, durationMs: ms(frames.at(-1).at_ms - anchor.at_ms),
  gapsOver100Ms: slow, maxGapMs: ms(gaps.at(-1)),
  p95GapMs: ms(gaps[Math.ceil(.95 * gaps.length) - 1]),
  physics: progress('physics_step'), world: progress('completed_world_steps'),
};
if (sequence !== undefined) {
  assert.equal(trace.dropped_inputs, 0, 'Incomplete input trace');
  const matches = trace.inputs.filter(e => e.sequence === Number(sequence));
  assert.equal(matches.length, 1, 'Expected one recorded input with that sequence');
  const [event] = matches, index = event.frame - first;
  assert(Number.isInteger(index) && index > 0 && index < frames.length &&
    Number.isFinite(event.received_ms) && frames[index - 1].at_ms <= event.received_ms &&
    event.received_ms <= frames[index].at_ms, 'Include the frame before the input and check timestamps');
  const delay = key => {
    const next = frames.find(f => f.frame >= event.frame && f[key] > frames[index - 1][key]);
    return next ? ms(next.at_ms - event.received_ms) : null;
  };
  report.input = { sequence: event.sequence, frame: event.frame, source: event.source,
    receiptToPhysicsMs: delay('physics_step'), receiptToWorldMs: delay('completed_world_steps') };
}
console.log(JSON.stringify(report, null, 2));
