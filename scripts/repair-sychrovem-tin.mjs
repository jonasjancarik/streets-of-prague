// Pod Sychrovem II, Prague survey of 19 December 2026 and the map rebuilt on 23 December.
// Usage: node scripts/repair-sychrovem-tin.mjs <original 69_52.tin.bin.gz> <new file>
// Install the result in tiles/ in a separate map copy. Both clients read TIN1.
import { readFileSync, writeFileSync } from 'node:fs';
import { gunzipSync, gzipSync } from 'node:zlib';
import { createHash } from 'node:crypto';

const [input, output] = process.argv.slice(2);
const raw = readFileSync(input);
// The side labels, origin and TIN1 offsets below apply only to these meshes, each with
// the number of heights the repair changes in it.
// A future map must be inspected again before applying a correction.
const expected = {
  '1374ac2f18bd0e98590637a26689cec8ddfd291169f8584446f337d048d33b15': 110,
  'c5420948ac9cb7f4fba3505863671cc9c3110a4eae3b95576011caf9fffa56db': 120,
}[createHash('sha256').update(raw).digest('hex')];
if (expected === undefined) throw Error('Expected an original December Prague tile 69_52');

const b = gunzipSync(raw);
const n = b.readUInt32LE(28), m = b.readUInt32LE(32), base = b.readFloatLE(24);
const clamp = x => Math.min(1, Math.max(0, x));
let changed = 0, yq = 0, k = 0;
for (let i = 0; i < n; i++) {
  // Decode the original quantized vertex without changing its XY or adjacency.
  const x = b.readUInt16LE(44 + 2 * i) * 250 / 65535 - 63.84 - 0.3;
  yq += b.readUInt16LE(44 + 2 * n + 2 * i);
  const y = yq * 250 / 65535 - 69.33 + 14.8;
  // Metres along the wall and uphill, from the end of the upper terrace.
  const u = x * 0.9083 + y * 0.4183, v = -x * 0.4183 + y * 0.9083;
  function fix(side, offset) {
    if (u < -5 || u > 10 || v < -1.6 || v > 6) return;
    if (![0, 4, 5, 7].includes(side)) throw Error('Unexpected terrace');
    const weight = clamp((u + 5) / 3) * clamp((10 - u) / 4) *
      clamp((v + 1.6) / 0.7) * clamp((6 - v) / 2);
    // Fit the two grades to the intact runs of the road and lawn. Keep the
    // wall foot (4,5) low, its crown (7) high, and ease the intervening bank
    // (0) into the undamaged ground. Heights in metres above sea level.
    const low = 270.31 - 0.017 * u, high = 272.94 - 0.055 * Math.max(u, 0);
    const t = clamp((v + 0.7) / 4.3);
    const slope = t + 0.08 * Math.sin(2 * Math.PI * t);
    const target = side === 7 ? high : side === 0 ? low + (high - low) * slope : low;
    const old = b.readUInt16LE(offset);
    const next = Math.round(old + ((target - base) * 100 - old) * weight);
    if (old !== next) {
      b.writeUInt16LE(next, offset);
      changed++;
    }
  }
  fix(b[44 + 6 * n + i], 44 + 4 * n + 2 * i);
  for (let j = 0; j < b[44 + 7 * n + i]; j++, k++) {
    fix(b[44 + 8 * n + 2 * m + k], 44 + 8 * n + 2 * k);
  }
}
if (k !== m || changed !== expected) throw Error('Unexpected wall sample count ' + changed);
writeFileSync(output, gzipSync(b), { flag: 'wx' });
