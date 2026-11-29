// Recreate the compact real-data fixture using the pinned TypeScript reader.
// Node 24 strips TypeScript types; no built copy of the game is involved.
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { gunzipSync } from 'node:zlib';
import { resolve } from 'node:path';
import { decodeHeights } from '../../src/terrain.ts';
import { validateTileBinary } from '../../src/tileBinary.ts';
const root = resolve(import.meta.dirname, '../../public/data/ujezd_now');
const out = resolve(import.meta.dirname, 'fixtures/ujezd');
mkdirSync(out, { recursive: true });
const index = JSON.parse(readFileSync(`${root}/index.json`));
const tile = JSON.parse(readFileSync(`${root}/tiles/2_1.json`));
const hashes = {};
for (const name of ['2_1.height.bin.gz', '2_1.ipr.bin.gz']) {
  const bytes = readFileSync(`${root}/tiles/${name}`);
  writeFileSync(`${out}/${name}`, bytes);
  hashes[name] = createHash('sha256').update(bytes).digest('hex');
}
const minimalIndex = Object.fromEntries(['format','area','built','size','origin','tile','cols','rows','terrain','iprRef','gzip'].map(k => [k,index[k]]));
minimalIndex.tiles = [index.tiles.find(t => t[0] === 2 && t[1] === 1)];
writeFileSync(`${out}/index.json`, JSON.stringify(minimalIndex, null, 2)+'\n');
writeFileSync(`${out}/tile.json`, JSON.stringify(Object.fromEntries(['i','j','box','ipr'].map(k => [k,tile[k]])), null, 2)+'\n');
const asArrayBuffer = b => b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength);
const heights = asArrayBuffer(gunzipSync(readFileSync(`${out}/2_1.height.bin.gz`)));
const ipr = asArrayBuffer(gunzipSync(readFileSync(`${out}/2_1.ipr.bin.gz`)));
validateTileBinary('height', heights, { key:'2_1',url:'fixture',n:index.terrain.n,tile });
validateTileBinary('ipr', ipr, { key:'2_1',url:'fixture',tile });
const hm = decodeHeights(heights,index.terrain.n,index.iprRef,index.terrain.unit);
const p16 = new Int16Array(ipr,8,9);
const vertices = [0,1,2].map(v => [tile.box[0]+p16[v*3]/100,p16[v*3+1]/100,-(tile.box[1]+p16[v*3+2]/100)]);
writeFileSync(`${out}/golden.json`,JSON.stringify({ reference:'aeab7ce9d6e1c944ebba6c4ee4b166ca2809d2cf',built:index.built,hashes,heights:[0,62,63*31+31,63*63-1].map(i=>[i,hm[i]]),first_ipr_triangle:vertices },null,2)+'\n');
console.log(`Extracted ${out}`);
