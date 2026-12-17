// CPU only: execute the original Three builders. No browser, Canvas or GPU.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import './offline-city.mjs';
import {gzipSync} from 'node:zlib';

const root=new URL('../',import.meta.url),read=p=>readFileSync(new URL(p,root));
const hash=b=>createHash('sha256').update(b).digest('hex');

const THREE=await import('three');
const {furnitureModel}=await import('../src/furnitureModels.ts');
const {furnitureOverview}=await import('../src/furnitureOverview.ts');
const meshes=[furnitureModel(0),furnitureOverview()[0]],counts=[3252,324],strides=[44,36];
const buffers=meshes.map((g,n)=>{assert.equal(g.index,null);assert.equal(g.attributes.position.count,counts[n]);const names=n===0?['position','normal','color','uv']:['position','normal','color'];assert.deepEqual(Object.keys(g.attributes).sort(),[...names].sort());const out=Buffer.alloc(counts[n]*strides[n]);for(let i=0;i<counts[n];i++){let at=i*strides[n];for(const name of names){const a=g.attributes[name];assert.equal(a.count,counts[n]);for(let k=0;k<a.itemSize;k++){const v=a.array[i*a.itemSize+k];assert(Number.isFinite(v));out.writeFloatLE(v,at);at+=4;}}}return out;});
meshes[0].computeBoundingBox();const physical_box={minimum:meshes[0].boundingBox.min.toArray(),maximum:meshes[0].boundingBox.max.toArray()};
const payload=Buffer.concat(buffers),sourceFiles=['src/furnitureModels.ts','src/furnitureOverview.ts','src/furniture.ts','src/wear.ts','src/webgpu/wear.ts'];
const metadata={format:'sop-furniture-benches-v1',kind:0,three_revision:THREE.REVISION,counts,strides,physical_box,payload_bytes:payload.length,payload_sha256:hash(payload),source_hashes:Object.fromEntries(sourceFiles.map(p=>[p,hash(read(p))])),generator_sha256:hash(read('scripts/rust-generate-furniture-benches.mjs')),atlas:{file:'public/furniture-surfaces.webp',encoded_bytes:read('public/e0af0444/furniture-surfaces.webp').length,sha256:hash(read('public/e0af0444/furniture-surfaces.webp')),width:1024,height:1024,color_space:'srgb',flip_y:true,wrap_s:'clamp',wrap_t:'clamp',anisotropy:4,mipmaps:true}};
const json=Buffer.from(JSON.stringify(metadata)),header=Buffer.alloc(16);header.write('SOPBNCH1');header.writeUInt32LE(1,8);header.writeUInt32LE(json.length,12);const decoded=Buffer.concat([header,json,payload]);assert(decoded.length<256*1024);const encoded=gzipSync(decoded,{level:9});
writeFileSync(new URL('rust/assets/furniture-benches-v1.bin.gz',root),encoded);
writeFileSync(new URL('rust/assets/furniture-benches-v1.json',root),JSON.stringify({...metadata,decoded_bytes:decoded.length,decoded_sha256:hash(decoded),encoded_bytes:encoded.length},null,2)+'\n');
console.log(JSON.stringify({encoded_bytes:encoded.length,decoded_bytes:decoded.length,payload_bytes:payload.length,payload_sha256:hash(payload),decoded_sha256:hash(decoded)}));
