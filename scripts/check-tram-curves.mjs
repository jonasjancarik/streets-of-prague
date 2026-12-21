import assert from 'node:assert/strict';
import { smoothTramTrack } from '../src/map/tramCurve.ts';

for (const pts of [[], [[0, 0]], [[0, 0], [1, 0]], [[0, 0], [4, 0], [8, 0]],
  [[0, 0], [0, 0], [1, 1]], [[0, 0], [2, 0], [0, 0]]]) {
  assert.deepEqual(smoothTramTrack(pts), pts);
}

const track = [[0, 0], [4, 0], [8, 1]];
const curve = smoothTramTrack(track);
assert.equal(curve.length, 10);
assert.deepEqual(curve[0], track[0]);
assert.deepEqual(curve.at(-1), track.at(-1));
assert.ok(!curve.includes(track[1]));
assert.equal(curve[1][1], 0);
assert.ok(curve.every(([x, y], i) => !i || (x > curve[i - 1][0] && y >= curve[i - 1][1])));
const reversed = smoothTramTrack(track.toReversed()).reverse();
curve.forEach(([x, y], i) => assert.ok(Math.hypot(x - reversed[i][0], y - reversed[i][1]) < 1e-10));

// Adjacent arcs share a single cut when both consume half the same segment.
const joint = smoothTramTrack([[0, 0], [2, 0], [3, 0.1], [5, 0.1]]);
assert.ok(joint.every(([x], i) => !i || x > joint[i - 1][0]));
assert.equal(joint.filter(([x]) => x === 2.5).length, 1);
