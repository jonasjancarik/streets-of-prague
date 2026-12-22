// Run with SOP_NATIVE_DATA pointing to the December Prague package or its survey.
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {existsSync, readFileSync} from 'node:fs';
import {join, resolve} from 'node:path';
import {createHash} from 'node:crypto';
import {inflateSync} from 'node:zlib';

const root = resolve(import.meta.dirname, '..');
const data = process.env.SOP_NATIVE_DATA ?? join(root, 'public/data/praha_now');
const digest = bytes => createHash('sha256').update(bytes).digest('hex');

function verifyBank() {
  const blob = readFileSync(join(root, 'rust/assets/rail-markers-dec19.bin'));
  const payload = 12 + blob.readUInt32LE(8);
  const meta = JSON.parse(blob.subarray(12, payload));
  assert.equal(digest(blob.subarray(0, -32)), blob.subarray(-32).toString('hex'));
  const descriptor = readFileSync(join(root, 'rust/crates/sop-world/src/models/rail_dec19_descriptor.rs'), 'utf8');
  for (const [name, hex] of [['CACHE', digest(blob)], ['PRINT', meta.print_sha256]]) {
    assert.ok(descriptor.includes(name + '_SHA256:[u8;32]=[' + [...Buffer.from(hex, 'hex')].join(',') + ']'));
  }
  for (const t of meta.textures) {
    const start = payload + t.offset;
    const rgba = inflateSync(blob.subarray(start, start + t.bytes), {maxOutputLength: 256 * 656 * 4});
    assert.equal(rgba.length, t.width * t.height * 4);
    assert.equal(digest(rgba), t.sha256);
  }
  return meta;
}

test('December rail print bank and decoded textures match their descriptors', () => {
  verifyBank();
});

test('December metro and train routes match the native station prints in order', {
  skip: !process.env.SOP_NATIVE_DATA && !existsSync(join(data, 'trains.json')) && 'set SOP_NATIVE_DATA to the staged city',
}, () => {
  const meta = verifyBank();
  const lines = ['metro', 'trains'].flatMap(name =>
    JSON.parse(readFileSync(join(data, name + '.json'))).lines);
  const stations = new Map();
  const semantic = createHash('sha256').update('METROPRINT1');
  const count = n => { const b = Buffer.alloc(4); b.writeUInt32LE(n); semantic.update(b); };
  const text = s => { count(Buffer.byteLength(s)); semantic.update(s); };
  count(lines.length);
  for (const line of lines) {
    text(line.ref);
    text(line.colour || '#687a69');
    count(line.stations.length);
    for (const {name} of line.stations) {
      text(name);
      if (!stations.has(name)) stations.set(name, []);
      stations.get(name).push(line.ref);
    }
  }
  assert.equal(semantic.digest('hex'), meta.print_sha256, 'Rebuild with rust-generate-metro-markers.mjs --dec19');
  assert.equal(meta.detail.length, stations.size);
  assert.deepEqual(meta.detail.map(d => meta.generic[d.generic].key),
    Array.from(stations.values(), refs => refs.join('/')));
});
