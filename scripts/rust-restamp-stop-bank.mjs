// A rebuilt map whose stop signs read the same keeps its stop bank: only the hashes of
// the lines the bank was drawn from change. This checks that every bus and tram sign's
// text is what the bank's pictures show, then writes the bank for the new lines beside
// the untouched pictures. A sign that reads differently needs a new bank instead
// (rust-prepare-stop-bank.mjs, rust-tram-sign-descriptors.mjs, rust-generate-stop-bank.mjs
// and rust-combine-stop-bank.mjs).
//
//   node scripts/rust-restamp-stop-bank.mjs BANK BUS_INPUT TRAM_INPUT NEW_OUTPUT
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

const sha = bytes => createHash('sha256').update(bytes).digest('hex');
assert.equal(process.argv.length, 6, 'BANK BUS_INPUT TRAM_INPUT NEW_OUTPUT');
const [bank, busPath, tramPath, out] = process.argv.slice(2).map(p => resolve(p));
const name = 'stop-bank-v2.json';
const m = JSON.parse(readFileSync(join(bank, name)));
const [bus, tram] = [busPath, tramPath].map(p => JSON.parse(readFileSync(p)));
assert(m.tram && tram.mode === 'tram' && bus.mode === undefined);
assert.equal(m.tram.first, bus.signs.length);
const signs = [...bus.signs, ...tram.signs];
assert.equal(m.signs.length, signs.length);
for (const [i, s] of signs.entries()) {
  assert.equal(sha(JSON.stringify(s.descriptor)), s.descriptor_sha256);
  assert.equal(m.signs[i].key, i);
  assert.equal(m.signs[i].descriptor_sha256, s.descriptor_sha256, `sign ${i} (${s.descriptor.name}) reads differently`);
}
m.catalog_sha256 = bus.catalog_sha256;
if (m.input_sha256) m.input_sha256 = sha(readFileSync(busPath));
m.tram.catalog_sha256 = tram.catalog_sha256;
m.tram.input_sha256 = sha(readFileSync(tramPath));
mkdirSync(out);
const raw = Buffer.from(JSON.stringify(m));
copyFileSync(join(bank, m.images_file), join(out, m.images_file));
writeFileSync(join(out, name), raw, { flag: 'wx' });
console.log({ signs: signs.length, bus: bus.signs.length, metadata: sha(raw) });
