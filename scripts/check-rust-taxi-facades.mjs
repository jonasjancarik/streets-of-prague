// Actual offline bundle/provenance checks; no game/browser/GPU or new fixtures.
import assert from 'node:assert/strict';
import {readFileSync,statSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
import {authenticateInitialFacadeCache} from './rust-facade-cache-auth.mjs';
import {selectSites} from './rust-prepare-taxi-facades.mjs';
const root=resolve(import.meta.dirname,'..'),args=process.argv.slice(2),option=k=>args.find(a=>a.startsWith('--'+k+'='))?.slice(k.length+3);
assert(option('cache'),'--cache=DIR with an actual prepared bundle required');
const directory=resolve(root,option('cache')),data=resolve(root,option('data')??'public/data/praha_now'),sha=b=>createHash('sha256').update(b).digest('hex');
const read=(path,max)=>{assert(statSync(path).size<=max);return readFileSync(path);};
const manifest=JSON.parse(read(join(directory,'route-manifest.json'),1024*1024)),indexRaw=read(join(data,'index.json'),4*1024*1024),index=JSON.parse(indexRaw);
assert.equal(manifest.complete,true);assert(manifest.files.length>=2&&manifest.files.length<=4);assert.equal(manifest.index_sha256,sha(indexRaw));
const receiptRaw=read(join(manifest.receipt.directory,'result.json'),16*1024*1024),receipt=JSON.parse(receiptRaw);assert.equal(sha(receiptRaw),manifest.receipt.result_sha256);
assert.deepEqual(selectSites(receipt,index),manifest.sites);
for(const bad of [{...receipt,passed:false},{...receipt,taxi_offer_checkpoint:{...receipt.taxi_offer_checkpoint,full_fare_completed:false}}])assert.throws(()=>selectSites(bad,index));
assert.throws(()=>selectSites(receipt,{...index,area:'unrelated'}));
let total=0;const keys=new Set();
for(const file of manifest.files){
  assert(/^\d+_\d+$/.test(file.tile)&&!keys.has(file.tile));keys.add(file.tile);
  const meta=JSON.parse(read(join(data,`tiles/${file.tile}.json`),4*1024*1024)),point=[(meta.box[0]+meta.box[2])/2,(meta.box[1]+meta.box[3])/2];
  const proof=authenticateInitialFacadeCache({directory,data,indexRaw,point});
  for(const name of ['file','bytes','sha256','groups','ipr_triangles','tin'])assert.deepEqual(proof[name],file[name]);
  assert(file.bytes<=16*1024*1024&&file.groups>0);total+=file.bytes;
}
assert.equal(total,manifest.total_cache_bytes);assert(manifest.attempts.length<=6);
assert(manifest.files[0].preserved&&manifest.files[0].sha256==='2256fa50bbf449c14787353e5d3fa4fc3bf8889aa9b3eafde65f0c9bb8bed047','qualified start tile changed');
for(const probe of manifest.attempts)if(!probe.accepted)assert.equal(probe.groups,0,'only observed zero-selection neighbor probes may remain coarse');
console.log(JSON.stringify({passed:true,tiles:[...keys],bytes:total,zero_selection_probes:manifest.attempts.filter(p=>!p.accepted).map(p=>p.selection.tile),game_or_gpu_run:false}));
