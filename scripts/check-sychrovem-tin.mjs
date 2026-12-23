// Regression probe for the December Pod Sychrovem II repair. Node 24.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { buildTin, decodeTin, tinSampler } from '../src/tin.ts';

const [original, repaired] = process.argv.slice(2);
function decode(path) {
  const b = gunzipSync(readFileSync(path));
  return decodeTin(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength),
    [-63.84, -69.33, 186.16, 180.67]);
}
const a = decode(original), b = decode(repaired);
assert.deepEqual(a.xy, b.xy);
assert.deepEqual(a.segs, b.segs);
let changes = 0;
for (let i = 0; i < a.h.length; i++) {
  assert.deepEqual(a.h[i].map(h => h[0]), b.h[i].map(h => h[0]));
  for (let j = 0; j < a.h[i].length; j++) {
    if (a.h[i][j][1] === b.h[i][j][1]) continue;
    const [x, y] = a.xy[i];
    assert.ok(x > 55 && x < 76 && y > 45 && y < 66, 'outside the local repair');
    changes++;
  }
}
assert.ok(changes === 110 || changes === 120, 'changes ' + changes); // (19 and 23 December)
function profile(file) {
  const { sample } = tinSampler(buildTin(file), 0, () => NaN);
  // Four lines along the road and verge, 121 reads each at 10 cm intervals.
  return [-3, -1.25, -1, -0.8].map(v => {
    let worst = 0, last;
    for (let k = 0; k <= 120; k++) {
      const u = k / 10 - 4;
      const h = sample(0.3 + u * 0.9083 - v * 0.4183, -14.8 + u * 0.4183 + v * 0.9083);
      assert.ok(Number.isFinite(h));
      if (last !== undefined) worst = Math.max(worst, Math.abs(last - h));
      last = h;
    }
    return worst;
  });
}
const before = profile(a), after = profile(b);
assert.ok(Math.max(...before) > 0.7, 'expected the original defect');
assert.ok(Math.max(...after) < 0.06, 'road edge still has a discontinuity');
console.log({ changes, before, after });
