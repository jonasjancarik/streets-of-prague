// A passage's ceiling follows the ground under it, so a wide one on finely cut
// ground comes out in far more faces than it needs: Chodov's shopping centre
// has 850,000. This keeps the ceiling's outline and moves nothing by more than
// 3 cm. Walls, floors and openings stay as they are.
//   node scripts/rust-thin-passages.mjs --data DIR --tile 76_39 --out rust/assets/passages-e0af0444
// sop-world/src/passages.rs puts the result in place of the original bank.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { createHash } from 'node:crypto';
import { gunzipSync, gzipSync } from 'node:zlib';
import { MeshoptSimplifier as simplifier } from 'meshoptimizer';

const CEILING = 3, FACE = 133, SAMPLE = 24, ERROR = 0.03, KEEP_SAMPLES = 40;
const arg = k => process.argv[process.argv.indexOf(k) + 1];
if (!['--data', '--tile', '--out'].every(k => process.argv.includes(k))) { console.error('needs --data, --tile and --out'); process.exit(2); }
const name = `tiles/${arg('--tile')}.passages`, data = resolve(arg('--data')), out = resolve(arg('--out'));
const hash = b => createHash('sha256').update(b).digest('hex');
await simplifier.ready;

const encoded = readFileSync(resolve(data, `${name}.json.gz`)), bank = JSON.parse(gunzipSync(encoded)), packed = bank.packed;
const compressed = readFileSync(resolve(data, `${name}.bin.gz`));
if (hash(compressed) !== packed.digest) throw Error('passage stream identity');
const raw = gunzipSync(compressed), first = packed.samples * SAMPLE;
if (raw.length !== first + (packed.faces + packed.portals) * FACE) throw Error('passage stream extent');

const ids = new Map(), points = [], colours = [], uvs = [], index = [], others = [], portals = [];
for (let i = 0; i < packed.faces + packed.portals; i++) {
  const at = first + i * FACE;
  if (i >= packed.faces) { portals.push(raw.subarray(at, at + FACE)); continue; }
  if (raw[at] !== CEILING) { others.push(raw.subarray(at, at + FACE)); continue; }
  for (let v = 0; v < 3; v++) {
    const p = [0, 1, 2].map(k => raw.readDoubleLE(at + 1 + 24 * v + 8 * k));
    const c = [0, 1, 2].map(k => raw.readFloatLE(at + 73 + 12 * v + 4 * k));
    const uv = [0, 1].map(k => raw.readFloatLE(at + 109 + 8 * v + 4 * k));
    // Corners that meet in one place but look different stay apart.
    const key = [...p.map(n => Math.round(n * 1e4)), ...c.map(n => Math.round(n * 100)), ...uv.map(n => Math.round(n * 100))].join();
    let id = ids.get(key);
    if (id === undefined) { ids.set(key, id = points.length); points.push(p); colours.push(c); uvs.push(uv); }
    index.push(id);
  }
}
const low = [0, 1, 2].map(k => points.reduce((n, p) => Math.min(n, p[k]), Infinity));
const [kept, error] = simplifier.simplifyWithAttributes(new Uint32Array(index), Float32Array.from(points.flatMap(p => p.map((n, k) => n - low[k]))), 3,
  Float32Array.from(colours.flat()), 3, [0.1, 0.1, 0.1], null, 3, ERROR, ['LockBorder', 'ErrorAbsolute']);
const ceiling = [];
for (let i = 0; i < kept.length; i += 3) {
  const b = Buffer.alloc(FACE); b[0] = CEILING;
  for (let v = 0; v < 3; v++) {
    const id = kept[i + v];
    points[id].forEach((n, k) => b.writeDoubleLE(n, 1 + 24 * v + 8 * k));
    colours[id].forEach((n, k) => b.writeFloatLE(n, 73 + 12 * v + 4 * k));
    uvs[id].forEach((n, k) => b.writeFloatLE(n, 109 + 8 * v + 4 * k));
  }
  ceiling.push(b);
}
// The samples only check that the ground is still the one the bank was cut for.
const samples = [];
for (let i = 0; i < packed.samples; i += KEEP_SAMPLES) samples.push(raw.subarray(i * SAMPLE, (i + 1) * SAMPLE));
const faces = [...ceiling, ...others], all = [...faces, ...portals];
const bin = gzipSync(Buffer.concat([...samples, ...all]), { level: 9 });
bank.packed = { ...packed, samples: samples.length, faces: faces.length, runs: all.filter((f, i) => !i || all[i - 1][0] !== f[0]).length,
  solid: all.filter(f => f[0] !== 2).length, bytes: bin.length, digest: hash(bin) };
mkdirSync(resolve(out, 'tiles'), { recursive: true });
const json = gzipSync(JSON.stringify(bank), { level: 9 });
writeFileSync(resolve(out, `${name}.json.gz`), json); writeFileSync(resolve(out, `${name}.bin.gz`), bin);
console.log(JSON.stringify({ original: hash(encoded), ceiling: [index.length / 3, ceiling.length], error, bytes: [json.length, bin.length] }));
