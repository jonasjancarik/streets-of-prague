// Publish the e0af0444 print set alongside an older Prague catalogue.
// Run rust-generate-shop-fronts.mjs on the new shops.json first.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {dirname,join,resolve} from 'node:path';
import {existsSync,readFileSync,statfsSync,writeFileSync,mkdirSync} from 'node:fs';
import {inflateSync} from 'node:zlib';

const root=resolve(import.meta.dirname,'..');
const [file,map,...extra]=process.argv.slice(2);
assert(file && map && !extra.length,'supply NEW_SHOPS_JSON EXISTING_PRAGUE_DATA');
const sha=b=>createHash('sha256').update(b).digest('hex');
const original=readFileSync(join(map,'shops.json')),next=readFileSync(file);
assert.equal(sha(original),'ae7579c553e4c1e91faf1ddfe4efed6407996ac25de3b3097486925f3544ac27');
assert.equal(sha(next),'e18f60927df0a70fc106978c5ee71f17d1b53544e945f59e3d49282137c00afe');
const before=JSON.parse(original),{shops,names,trades}=JSON.parse(next);
assert.deepEqual(shops.map(r=>r.slice(0,4)),before.shops.map(r=>r.slice(0,4)));
const table=JSON.parse(readFileSync(join(root,'rust/assets/close-facade-data-v1.json'))).trades;
const dest=join(map,'native-frontage-art'),keys=new Set(),pending=[];
const disk=statfsSync(map);
let total=0;
function add(name,bytes){
 const path=join(dest,name);
 if(existsSync(path))assert(readFileSync(path).equals(bytes),'different existing print '+path);
 else {pending.push([path,bytes]);total+=bytes.length+4096;}
}
for(const [i,row] of shops.entries()){
 const label=names[row[5]]?.replace(/\s+/gu,' ').trim();
 if(!label)continue;
 const key=JSON.stringify([label,table[trades[row[4]]]?.[1]??-1,row[6]]);
 if(keys.has(key))continue;
 keys.add(key);
 const name=(i+1)+'.bin';
 const b=readFileSync(join(dirname(file),'native-frontage-art',name));
 assert(b.length>32&&b.length<=524288);
 const {buffer,engine}=inflateSync(b.subarray(32),{info:true,maxOutputLength:349504});
 assert.equal(buffer.length,349504);
 assert.equal(engine.bytesWritten,b.length-32);
 assert.equal(sha(buffer),b.subarray(0,32).toString('hex'));
 add(name,b);
}
// Publish the catalogue last. A partial set cannot enable named rays.
add('shops-e0af0444.json',next);
assert(disk.bsize*disk.bavail-total>25*2**30);
mkdirSync(dest,{recursive:true});
for(const [path,b] of pending){
 writeFileSync(path,b,{flag:'wx'});
}
console.log({shops:shops.length,prints:keys.size,added:pending.length,sha256:sha(next)});
