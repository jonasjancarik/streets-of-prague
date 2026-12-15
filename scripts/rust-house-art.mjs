// Produce pinned generator requests from the same cp/co fields read by
// building_close/labels.rs. A superset of resolved plates avoids a cold World
// build per tile. Street captions still need frontage_label_preflight.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {closeSync, existsSync, fstatSync, openSync, readSync, writeFileSync} from 'node:fs';
import {join, resolve} from 'node:path';

const hash = data => createHash('sha256').update(data).digest('hex');
function bytes(path, limit) {
  const fd = openSync(path, 'r');
  try {
    const size = fstatSync(fd).size;
    assert(size > 0 && size <= limit, path);
    const out = Buffer.alloc(size);
    for (let at = 0; at < size;) {
      const n = readSync(fd, out, at, size - at, null);
      assert(n, path);
      at += n;
    }
    return out;
  } finally { closeSync(fd); }
}

export function inventory(data) {
  const manifest = bytes(join(data, 'addresses.json'), 64 * 1024);
  const {cell, cells} = JSON.parse(manifest);
  assert(Number.isFinite(cell) && cell >= 100 && Array.isArray(cells));
  assert(cells.length > 0 && cells.length <= 4096 && new Set(cells).size === cells.length);
  const digest = createHash('sha256').update(manifest);
  const labels = new Set();
  let addresses = 0;
  for (const id of cells) {
    assert(typeof id === 'string' && /^-?\d{1,10}_-?\d{1,10}$/.test(id));
    const input = bytes(join(data, 'addresses', id + '.json'), 512 * 1024);
    digest.update(input);
    const rows = JSON.parse(input);
    assert(Array.isArray(rows) && rows.length <= 32768);
    for (const row of rows) {
      assert(Array.isArray(row) && row.length === 6 && row.slice(0, 4).every(Number.isFinite));
      for (const text of [row[4], row[5]]) {
        assert(typeof text === 'string' && text.length <= 160);
        if (text) labels.add(text);
        assert(labels.size <= 8192);
      }
    }
    addresses += rows.length;
  }
  const bank = join(data, 'native-frontage-art');
  const index = join(bank, 'index.json');
  const installed = new Set();
  if (existsSync(index)) {
    const entries = JSON.parse(bytes(index, 16 * 1024 * 1024)).artworks;
    assert(Array.isArray(entries) && entries.length <= 8192);
    const pins = JSON.parse(bytes(join(import.meta.dirname, '../rust/assets/frontage-art-profile-v1.json'), 65536));
    for (const entry of entries) {
      const {key, role, text, sha256} = entry;
      assert(role === 'street' || role === 'house');
      assert(!installed.has(key) && hash(role + '\0' + text) === key);
      const raw = bytes(join(bank, key + '.json'), 512 * 1024);
      assert.equal(hash(raw), sha256);
      const art = JSON.parse(raw);
      assert(art.version === 1 && art.role === role && art.text === text && art.em === 64);
      assert.equal(art.fontSha256, pins[role].fontSha256);
      assert.equal(art.sourceSha256, pins[role].sourceSha256);
      installed.add(key);
    }
  }
  const requests = [...labels].sort().filter(t => !installed.has(hash('house\0' + t)))
    .map(text => ({role: 'house', text}));
  assert(installed.size + requests.length <= 8192, 'artwork union bound');
  return {version: 2, source_index_sha256: hash(bytes(join(data, 'index.json'), 32 * 1024 * 1024)),
    address_inputs_sha256: digest.digest('hex'), cells: cells.length, addresses,
    distinct_house_texts: labels.size, installed_artworks: installed.size, requests};
}

if (process.argv[1] && resolve(process.argv[1]) === import.meta.filename) {
  const [, , data, output] = process.argv;
  assert(data && process.argv.length <= 4, 'DATA [new generator requests.json]');
  const report = inventory(data);
  const {requests, ...stats} = report;
  console.log(JSON.stringify({...stats, missing_house_texts: requests.length}));
  if (output) {
    const json = JSON.stringify(report);
    assert(Buffer.byteLength(json) <= 2 * 1024 * 1024);
    writeFileSync(output, json, {flag: 'wx'});
  } else if (requests.length) process.exitCode = 1;
}
