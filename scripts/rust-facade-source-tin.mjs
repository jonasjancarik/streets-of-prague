// Offline actual-source TIN preparation. No substitute terrain or triangulator.
import assert from 'node:assert/strict';
import {gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
export const LIMITS=Object.freeze({encoded:16*1024*1024,decoded:16*1024*1024,points:65536,extraHeights:262144,lines:65536,indices:262144});
const sha=b=>createHash('sha256').update(b).digest('hex');
export function preflightTin(bytes,box){
  assert(Buffer.isBuffer(bytes)&&bytes.length>=44&&bytes.length<=LIMITS.decoded,'source TIN byte budget');
  assert(box?.length===4&&box.every(Number.isFinite)&&box[2]>box[0]&&box[3]>box[1],'source TIN tile bounds');
  assert.equal(bytes.toString('ascii',0,4),'TIN1','required source TIN magic');
  assert.equal(bytes.readUInt16LE(4),1,'required source TIN format');
  const flags=bytes.readUInt16LE(6);assert(flags<=1,'unsupported source TIN flags');
  for(let i=0;i<4;i++)assert(Math.abs(bytes.readFloatLE(8+i*4)-box[i])<.05,'source TIN bounds disagree with actual tile');
  assert(Number.isFinite(bytes.readFloatLE(24)),'nonfinite source TIN base');
  const [points,extraHeights,lines,indices]=[28,32,36,40].map(o=>bytes.readUInt32LE(o)),width=flags?4:2;
  assert(points>=3&&points<=LIMITS.points&&extraHeights<=LIMITS.extraHeights&&lines<=LIMITS.lines&&indices<=LIMITS.indices,'source TIN count budget');
  assert.equal(44+8*points+3*extraHeights+4*lines+width*indices,bytes.length,'source TIN exact layout length');
  let y=0,more=0;
  for(let i=0;i<points;i++){y+=bytes.readUInt16LE(44+2*points+i*2);assert(y<=65535,'source TIN y outside tile');more+=bytes[44+7*points+i];}
  assert.equal(more,extraHeights,'source TIN extra height identity');
  const lengths=44+8*points+3*extraHeights;let count=0;
  for(let i=0;i<lines;i++)count+=bytes.readUInt16LE(lengths+2*i);
  assert.equal(count,indices,'source TIN line index identity');
  const ids=lengths+4*lines;
  for(let i=0;i<indices;i++)assert(bytes.readUIntLE(ids+i*width,width)<points,'source TIN missing line vertex');
  return {format:1,points,extra_heights:extraHeights,lines,indices};
}
export function prepareSourceTin(encoded,box,api){
  assert(Buffer.isBuffer(encoded)&&encoded.length<=LIMITS.encoded,'source encoded TIN budget');
  assert(api?.TIN_FORMAT===1&&typeof api.decodeTin==='function'&&typeof api.buildTin==='function'&&typeof api.tinSampler==='function','actual source TIN decoder/build/sampler required');
  const raw=gunzipSync(encoded,{maxOutputLength:LIMITS.decoded}),counts=preflightTin(raw,box);
  const input=raw.buffer.slice(raw.byteOffset,raw.byteOffset+raw.byteLength);
  const mesh=api.buildTin(api.decodeTin(input,box));
  assert(mesh.coords.length===counts.points*2&&mesh.first.length===counts.points+1&&mesh.tri.length%3===0&&mesh.tri.length<=counts.points*6,'source TIN output identity/budget');
  assert(mesh.labels.length===mesh.tri.length/3&&mesh.side.length===mesh.height.length&&mesh.first.at(-1)===mesh.height.length,'source TIN output attributes');
  assert(mesh.coords.every(Number.isFinite)&&mesh.height.every(Number.isFinite)&&mesh.tri.every(i=>i<counts.points),'invalid source TIN output');
  const typedBytes=['coords','first','tri','labels','side','height','segs'].reduce((n,k)=>n+mesh[k].byteLength,0);
  return {mesh,report:{...counts,encoded_bytes:encoded.length,decoded_bytes:raw.length,decoded_sha256:sha(raw),mesh_triangles:mesh.tri.length/3,
    kept:mesh.kept,lost:mesh.lost,mesh_typed_bytes:typedBytes,implementation:'actual src/tin.ts decodeTin/buildTin/tinSampler',limits:LIMITS}};
}
