// CPU-only ORIGINAL requestStreetForm/bodyGeometry assembly, no renderer/Canvas/IO bridge.
// node scripts/rust-generate-formed-coupe.mjs [OUTPUT]
import assert from 'node:assert/strict';
import {registerHooks} from 'node:module';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {dirname,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import ts from 'typescript';
const root=resolve(import.meta.dirname,'..'),read=n=>readFileSync(resolve(root,n)),hash=b=>createHash('sha256').update(b).digest('hex');
function jsonGlb(b){assert(b.length<=4*1024*1024&&b.readUInt32LE(0)===0x46546c67&&b.readUInt32LE(4)===2&&b.readUInt32LE(8)===b.length);const n=b.readUInt32LE(12);assert(n<=1024*1024&&b.readUInt32LE(16)===0x4e4f534a);const j=JSON.parse(b.subarray(20,20+n));assert(j.buffers.length>=1&&j.buffers.length<=2&&j.buffers.every(x=>!x.uri)&&!j.images?.length);assert(j.bufferViews.length<=4096);let bytes=0;for(const v of j.bufferViews){const m=v.extensions?.EXT_meshopt_compression,size=m?m.count*m.byteStride:v.byteLength;assert(Number.isSafeInteger(size)&&size>=0);bytes+=Math.ceil(size/4)*4;assert(bytes<=64*1024*1024);}return j;}
const cars=read('public/e0af0444/cars.glb'),formed=read('public/e0af0444/coupe-street.glb'),baseJson=jsonGlb(cars),formJson=jsonGlb(formed);
assert.deepEqual(formJson.extensionsRequired,['EXT_meshopt_compression']);
registerHooks({load(url,ctx,next){if(!url.endsWith('.ts'))return next(url,ctx);let source=readFileSync(new URL(url),'utf8').replaceAll('import.meta.env','({})');if(url.endsWith('/car.ts'))source+='\nexport {bodyGeometry,passengerMaterials};';return {format:'module',shortCircuit:true,source:ts.transpileModule(source,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText};}});
globalThis.location??={search:''};globalThis.self??=globalThis;globalThis.localStorage??={getItem:()=>null,setItem:()=>{}};
globalThis.ProgressEvent??=class extends Event{constructor(t,i){super(t);Object.assign(this,i);}};
const THREE=await import('three');const{GLTFLoader}=await import('three/examples/jsm/loaders/GLTFLoader.js');const{MeshoptDecoder}=await import('three/examples/jsm/libs/meshopt_decoder.module.js');
const{bodyGeometry,loadCars,passengerMaterials}=await import('../src/car.ts');
await loadCars('data:model/gltf-binary;base64,'+cars.toString('base64'));
const{scene,parser}=await new GLTFLoader().setMeshoptDecoder(MeshoptDecoder).parseAsync(formed.buffer.slice(formed.byteOffset,formed.byteOffset+formed.byteLength),'');scene.updateMatrixWorld(true);
const shell=scene.getObjectByName('coupe'),trim=scene.getObjectByName('coupe_street_trim');assert(shell&&trim);
const decodedHash=createHash('sha256');let decodedBytes=0;
for(let i=0;i<formJson.bufferViews.length;i++){const view=Buffer.from(await parser.getDependency('bufferView',i));assert.equal(view.length,formJson.bufferViews[i].byteLength);decodedHash.update(view);const pad=(4-view.length%4)%4;decodedHash.update(Buffer.alloc(pad));decodedBytes+=view.length+pad;}
const g=bodyGeometry('coupe',undefined,true,{shell,trim});g.computeBoundingBox();
const attrs=['position','normal','color','hinge','painted'].map(n=>g.getAttribute(n)),count=attrs[0].count;
assert(count>0&&count<=131072&&attrs.every(a=>a&&a.count===count));assert(g.index.count>0&&g.index.count<=524288&&g.index.count%3===0);
const vertices=Buffer.alloc(count*52),indices=Buffer.alloc(g.index.count*4),finishes=Array(9).fill(0),hinges=Array(14).fill(0),wheels=[0,0];
for(let i=0;i<count;i++){let p=i*52;for(const a of attrs)for(let k=0;k<a.itemSize;k++){const v=a.array[i*a.itemSize+k];assert(Number.isFinite(v));vertices.writeFloatLE(v,p);p+=4;}const v=attrs[4].getX(i),finish=Math.round((v-Math.floor(v))*16);assert(finish>=0&&finish<=8&&v-Math.floor(v)===finish/16);finishes[finish]++;const h=attrs[3].getZ(i);if(h>=0){assert(Number.isInteger(h)&&h<=13);hinges[h]++;}else wheels[h< -1?1:0]++;}
for(let i=0;i<g.index.count;i++){const n=g.index.getX(i);assert(n<count);indices.writeUInt32LE(n,i*4);}
const base=baseJson.nodes.find(n=>n.name==='coupe');assert(base?.extras);
const pivots=[1,2].map(n=>{const door=baseJson.nodes.find(x=>x.name===`coupe_door${n}`);assert(door);return door.translation;});
const sourceFiles=['src/car.ts','src/streetWheels.ts','src/passengerCabin.ts','src/registrationPlates.ts','src/sedanFinish.ts','src/webgpu/vehicles.ts','src/wear.ts','src/webgpu/wear.ts'];
const materials=passengerMaterials.map(m=>({model:m.type,shininess:m.shininess,specular:m.specular.toArray(),side:m.side,transparent:m.transparent,opacity:m.opacity,depth_write:m.depthWrite,key:m.customProgramCacheKey(),map:!!m.map,wear:{foot:m.userData.wear.foot,grime:m.userData.wear.grime,streaks:m.userData.wear.streaks,dust:m.userData.wear.dust,mottle:m.userData.wear.mottle,world:m.userData.wear.world,glass:m.userData.wear.glass,height_attr:m.userData.wear.heightAttr}}));
const payload=Buffer.concat([vertices,indices]);
const metadata={format:'sop-formed-coupe-v1',source_stage:'bodyGeometry-coupe-shell-trim-complete',three_revision:THREE.REVISION,cars_sha256:hash(cars),coupe_sha256:hash(formed),source_hashes:Object.fromEntries(sourceFiles.map(f=>[f,hash(read(f))])),generator_sha256:hash(readFileSync(fileURLToPath(import.meta.url))),payload_sha256:hash(payload),decoded_views_sha256:decodedHash.digest('hex'),groups:g.groups.map(x=>({start:x.start,count:x.count,material:x.materialIndex})),bounds:[g.boundingBox.min.toArray(),g.boundingBox.max.toArray()],wheel_mounts:base.extras.wheelMounts,cabin_layout:base.extras.cabinLayout,pivots,headlamp:trim.userData.headlamp,authored_materials_json:JSON.stringify(formJson.materials),materials,finish_counts:finishes,hinge_counts:hinges,wheel_marker_counts:wheels};
const json=Buffer.from(JSON.stringify(metadata));assert(json.length<=256*1024);
const header=Buffer.alloc(64);header.write('SOPCOUP1');header.writeUInt32LE(1,8);header.writeUInt32LE(json.length,12);header.writeUInt32LE(count,16);header.writeUInt32LE(g.index.count,20);header.writeUInt32LE(52,24);header.writeUInt32LE(payload.length,28);createHash('sha256').update(json).update(payload).digest().copy(header,32);
const cache=Buffer.concat([header,json,payload]);assert(cache.length<=16*1024*1024);
const output=resolve(root,process.argv[2]??'.codex-attachments/cache-e0af0444/formed-coupe-v1.bin');mkdirSync(dirname(output),{recursive:true});writeFileSync(output,cache);
console.log(JSON.stringify({output,bytes:cache.length,payload_bytes:payload.length,metadata_bytes:json.length,sha256:hash(cache),decoded_views_sha256:metadata.decoded_views_sha256,decoded_bytes:decodedBytes,vertices:count,indices:g.index.count,groups:metadata.groups,finish_counts:finishes,hinge_counts:hinges,wheel_marker_counts:wheels,materials,render_ready:false},null,2));g.dispose();
