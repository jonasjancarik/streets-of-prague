// Extend a verified bus bank without changing its keys or touching either input.
// Usage: node scripts/rust-combine-stop-bank.mjs BUS TRAM NEW_OUTPUT
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync, openSync, closeSync, readSync, writeSync, fstatSync, mkdirSync, statfsSync } from 'node:fs';
import { resolve, join, dirname } from 'node:path';
import { createHash } from 'node:crypto';
import { gunzipSync } from 'node:zlib';

const sha = bytes => createHash('sha256').update(bytes).digest('hex');
assert.equal(process.argv.length, 5);
const [bus, tram, out] = process.argv.slice(2).map(p=>resolve(p));
function metadata(dir, hash) {
  const raw = readFileSync(join(dir,'stop-bank-v2.json'));
  assert.equal(sha(raw), hash);
  return JSON.parse(raw);
}
const current = sha(readFileSync(join(bus,'stop-bank-v2.json'))) === 'ef1568747a62ffaad94584b1d1d441588c8084cc4e41209041daec566f46e85e';
const b = metadata(bus,current?'ef1568747a62ffaad94584b1d1d441588c8084cc4e41209041daec566f46e85e':'7ad11ceaef6cf4ca139bc53e5c10f8575cb7e9375a8ef85356c2dab3cbd7fbcf');
const t = metadata(tram,current?'c216cf91a6e694d855b334da428ab536bd0ea529c599e07bd058ef95894f0946':'b9257e889a476ecea708806c8d521524c0106bd6458f1f3859701d7bd594ed2b');
assert.equal(t.mode,'tram');
for (const k of ['sources','geometry_sha256','map','version','three','images_file']) assert.deepEqual(t[k], b[k]);
const {bavail,bsize} = statfsSync(dirname(out));
assert(bavail*bsize > 25*2**30 + b.images_bytes+t.images_bytes+8*2**20);
mkdirSync(out);
const fd = openSync(join(out,b.images_file),'wx');
try {
  for (const [dir, bank] of [[bus,b],[tram,t]]) {
    const file = openSync(join(dir,bank.images_file),'r');
    try {
      assert.equal(fstatSync(file).size, bank.images_bytes);
      let offset=0;
      for (const image of bank.images) {
        assert.equal(image.offset,offset);
        const data = Buffer.alloc(image.bytes);
        assert.equal(readSync(file,data),data.length);
        assert.equal(sha(data),image.compressed_sha256);
        if (bank===t) {
          const raw=gunzipSync(data,{maxOutputLength:image.decoded_bytes});
          assert.equal(raw.length,image.decoded_bytes);
          assert.equal(sha(raw),image.sha256);
        }
        assert.equal(writeSync(fd,data),data.length);
        offset+=data.length;
      }
      assert.equal(offset,bank.images_bytes);
    } finally { closeSync(file); }
  }
} finally { closeSync(fd); }
const first=b.signs.length, base=b.images.length;
b.tram = {first, catalog_sha256:t.catalog_sha256, input_sha256:t.input_sha256, generator_sha256:t.generator_sha256,
  icon:base+t.icon, distant:base+t.distant, browser:t.browser};
b.signs.push(...t.signs.map(s=>({...s,key:s.key+first,label:s.label+base,print:s.print+base})));
b.images.push(...t.images.map(i=>({...i,offset:i.offset+b.images_bytes})));
b.images_bytes+=t.images_bytes;
b.raw_unique_bytes+=t.raw_unique_bytes;
b.qualification='Source bus and tram Canvas images. No runtime, physical or release acceptance.';
const raw = Buffer.from(JSON.stringify(b));
assert(raw.length<=8*2**20 && b.images_bytes<=256*2**20);
writeFileSync(join(out,'stop-bank-v2.json'),raw,{flag:'wx'});
console.log({bus:first,tram:t.signs.length,images:b.images.length,bytes:b.images_bytes,metadata:sha(raw)});
