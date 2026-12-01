// Focused actual-data CPU wrapper/guard checks; no game, browser or GPU.
import './offline-city.mjs';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {decodeTin,buildTin,tinSampler,TIN_FORMAT} from '../src/tin.ts';
import * as terrain from '../src/terrain.ts';
import {prepareSourceTin,preflightTin,LIMITS} from './rust-facade-source-tin.mjs';
const root=new URL('../',import.meta.url),file=p=>readFileSync(new URL(p,root));
const index=JSON.parse(file('public/data/praha_now/index.json')),meta=JSON.parse(file('public/data/praha_now/tiles/52_61.json'));
assert.equal(index.tin.format,TIN_FORMAT);assert(index.tin.tiles.includes('52_61'));
const encoded=file('public/data/praha_now/tiles/52_61.tin.bin.gz'),raw=gunzipSync(encoded),api={decodeTin,buildTin,tinSampler,TIN_FORMAT};
const {mesh,report}=prepareSourceTin(encoded,meta.box,api),ab=b=>b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength);
const direct=buildTin(decodeTin(ab(raw),meta.box));
for(const name of ['coords','tri','labels','first','side','height','segs'])assert.deepEqual(mesh[name],direct[name],`actual source ${name} altered`);
assert.equal(report.kept,direct.kept);assert.equal(report.lost,direct.lost);
const height=ab(gunzipSync(file('public/data/praha_now/tiles/52_61.height.bin.gz'))),ref=index.iprRef??180;
const base=terrain.heightSampler(terrain.decodeHeights(height,index.terrain.n,ref,index.terrain.unit??.1),meta.box,index.terrain.n,index.terrain.step,
  terrain.pointLabels(height,index.terrain.n),terrain.terraceAt(meta.terraces),terrain.flatTerraces(meta.terraces,ref),
  terrain.stepLineIndex(meta.stepLines,ref,terrain.lineReach(index.terrain.step),index.terrain.unit??.1));
let fallback=0;const actual=tinSampler(mesh,ref,(...p)=>{fallback++;return base(...p);});
const sample=actual.sample(-4191.708683118932,2248.0276864637276);assert(Number.isFinite(sample));assert.equal(fallback,0,'start must use actual TIN, not fallback terrain');
actual.sample(meta.box[0]-1,meta.box[1]-1);assert(fallback>0,'source off-mesh labelled fallback disappeared');
for(const mutate of [b=>b.writeUInt16LE(2,4),b=>b.writeUInt16LE(2,6),b=>b.writeUInt32LE(LIMITS.points+1,28),b=>b.writeUInt32LE(0,40)]){
  const bad=Buffer.from(raw);mutate(bad);assert.throws(()=>preflightTin(bad,meta.box));
}
assert.throws(()=>preflightTin(raw.subarray(0,43),meta.box));
assert.throws(()=>preflightTin(Buffer.concat([raw,Buffer.from([0])]),meta.box));
assert.throws(()=>preflightTin(raw,meta.box.map(v=>v+1)));
assert.throws(()=>prepareSourceTin(encoded,meta.box,{...api,TIN_FORMAT:2}));
console.log(JSON.stringify({passed:true,tile:'52_61',source_points:report.points,source_triangles:report.mesh_triangles,source_constraints:{kept:report.kept,lost:report.lost},start_height:sample,source_tin_bytes:report.decoded_bytes,game_or_gpu_run:false}));
