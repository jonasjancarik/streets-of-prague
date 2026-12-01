// Pre-launch data consistency proof, not GPU readiness or a signed asset claim.
import assert from 'node:assert/strict';
import {readFileSync,statSync} from 'node:fs';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
import {gunzipSync} from 'node:zlib';
const MAX_CACHE=64*1024*1024,MAX_INPUT=64*1024*1024,MAX_INPUT_TOTAL=128*1024*1024;
const sha=b=>createHash('sha256').update(b).digest('hex');
const validHash=s=>typeof s==='string'&&/^[0-9a-f]{64}$/.test(s);
function read(path,max){const s=statSync(path);assert(s.isFile()&&s.size<=max,`facade authentication input absent/too large: ${path}`);const b=readFileSync(path);assert(b.length<=max);return b;}
export function authenticateFacadeBytes(bytes,indexRaw,point,readInput){
  assert(Buffer.isBuffer(bytes)&&bytes.length>=64&&bytes.length<=MAX_CACHE,'facade cache byte bound');
  assert.equal(bytes.toString('ascii',0,8),'SOPFACA1');assert.equal(bytes.readUInt32LE(8),1,'facade version');
  assert.equal(bytes.readUInt32LE(24),bytes.length-64,'facade payload length');assert.equal(bytes.readUInt32LE(28),0,'facade reserved header');
  assert.equal(sha(bytes.subarray(64)),bytes.subarray(32,64).toString('hex'),'facade payload SHA256');
  const length=bytes.readUInt32LE(12),end=64+Math.ceil(length/4)*4;
  assert(length>0&&length<=65536&&end<=bytes.length,'facade metadata bound');
  assert(bytes.subarray(64+length,end).every(v=>v===0),'facade metadata padding');
  const m=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(bytes.subarray(64,64+length))),index=JSON.parse(indexRaw);
  assert(point?.length===2&&point.every(Number.isFinite)&&Number.isFinite(index.tile)&&index.tile>0);
  const tile=point.map((v,i)=>Math.floor((v+index.origin[i])/index.tile)),key=tile.join('_');
  assert(index.tiles.some(t=>t[0]===tile[0]&&t[1]===tile[1]),'initial facade tile outside selected map');
  for(const [name,value]of Object.entries({version:1,area:index.area,built:index.built,size:index.size,origin:index.origin,bbox:index.bbox_wgs84,reference:index.iprRef??180,tile}))assert.deepEqual(m[name],value,`facade ${name} does not match selected map/initial tile`);
  assert(Number.isInteger(m.groups)&&m.groups>0&&m.groups<=4096&&m.groups===bytes.readUInt32LE(16),'nonempty facade group identity');
  assert(Number.isInteger(m.ipr_triangles)&&m.ipr_triangles>0&&m.ipr_triangles<=1000000&&m.ipr_triangles===bytes.readUInt32LE(20),'facade IPR count identity');
  assert(Object.values(m.source_hashes??{}).length>0&&Object.values(m.source_hashes).every(validHash),'facade source provenance');
  const hashes=m.input_hashes,paths=Object.keys(hashes??{});
  assert(paths.length>0&&paths.length<=32&&Object.values(hashes).every(validHash),'facade input manifest bound');
  const suffix=index.gzip?'.gz':'',prefix=`tiles/${key}`,required=['index.json',prefix+'.json',prefix+'.height.bin'+suffix,prefix+'.ipr.bin'+suffix];
  const tin=index.tin?.tiles?.includes(key)??false;
  if(tin){assert.equal(index.tin.format,1,'selected TIN format');assert.equal(m.profile?.tin?.format,1,'actual TIN preparation receipt required');required.push(prefix+'.tin.bin.gz');}
  for(const path of required)assert(Object.hasOwn(hashes,path),`required facade input hash absent: ${path}`);
  const owned=new Map();let total=0;
  for(const path of paths){
    assert(path==='index.json'||/^tiles\/\d+_\d+\.(?:json|(?:height|ipr)\.bin(?:\.gz)?|tin\.bin\.gz)$/.test(path),'unsupported facade input path');
    const b=readInput(path);assert(Buffer.isBuffer(b)&&b.length<=MAX_INPUT,'facade input byte bound');total+=b.length;assert(total<=MAX_INPUT_TOTAL,'facade aggregate input bound');
    assert.equal(sha(b),hashes[path],`actual facade input hash mismatch: ${path}`);
    if(required.includes(path))owned.set(path,b);
  }
  assert.equal(sha(indexRaw),hashes['index.json'],'facade index is not the selected index snapshot');
  const meta=JSON.parse(owned.get(prefix+'.json'));assert.deepEqual([meta.i,meta.j],tile);assert.deepEqual(m.box,meta.box,'facade source box');
  assert.equal(meta.ipr?.triangles,m.ipr_triangles,'actual source IPR metadata');
  const encoded=owned.get(prefix+'.ipr.bin'+suffix),ipr=index.gzip?gunzipSync(encoded,{maxOutputLength:MAX_INPUT}):encoded;
  assert(ipr.length>=8&&ipr.readUInt32LE(0)===m.ipr_triangles,'actual decoded IPR identity');
  assert.equal(sha(ipr),m.ipr_sha256,'actual decoded IPR SHA256');
  return {version:1,tile:key,area:m.area,built:m.built,bytes:bytes.length,sha256:sha(bytes),groups:m.groups,ipr_triangles:m.ipr_triangles,tin,input_bytes:total,input_hashes:hashes,index_sha256:hashes['index.json'],native_geometry_and_gpu_ready:false};
}
export function authenticateInitialFacadeCache({directory,data,indexRaw,point}){
  const index=JSON.parse(indexRaw),tile=point.map((v,i)=>Math.floor((v+index.origin[i])/index.tile)),file=`tiles/${tile.join('_')}.facades.bin`;
  const bytes=read(join(directory,file),MAX_CACHE);
  return {directory,file,...authenticateFacadeBytes(bytes,indexRaw,point,path=>read(join(data,path),MAX_INPUT))};
}
