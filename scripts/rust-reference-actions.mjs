// Actual figures.ts CPU baking and Anim.rows/write. No browser or GPU launches.
import './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
import * as THREE from 'three';
const {loadKit,Anim}=await import('../src/figures.ts');
const root=new URL('../',import.meta.url),asset=readFileSync(new URL('public/figures.glb',root)),kit=await loadKit('data:model/gltf-binary;base64,'+asset.toString('base64'));
const width=kit.N,rows=kit.pos.image.height,header=Buffer.alloc(16);header.write('ACT1');header.writeUInt32LE(width,4);header.writeUInt32LE(rows,8);header.writeUInt32LE(Object.keys(kit.clips).length,12);
const data=g=>Buffer.from(g.image.data.buffer,g.image.data.byteOffset,g.image.data.byteLength);
writeFileSync(new URL('rust/tests/fixtures/action-atlas.bin.gz',root),gzipSync(Buffer.concat([header,data(kit.pos),data(kit.nrm)])));
const samples=[];
function add(clip,time,from=null,from_time=0,weight=0){
 const anim=new Anim(kit,clip,time);Object.assign(anim,{from,ft:from_time,w:weight});
 const A=new THREE.InstancedBufferAttribute(new Float32Array(4),4),B=new THREE.InstancedBufferAttribute(new Float32Array(4),4);anim.write(A,B,0,1);
 const [a0,a1,af,w]=A.array,[b0,b1,bf]=B.array;
 const at=(table,row,id)=>new THREE.Vector3().fromArray(table.image.data,(row*width+id)*4);
 const vat=(table,id)=>at(table,a0,id).lerp(at(table,a1,id),af).lerp(at(table,b0,id).lerp(at(table,b1,id),bf),w);
 samples.push({clip,time,from,from_time,weight,rows:[a0,a1,b0,b1],mix:[af,bf,w,1],vertices:Array.from({length:width},(_,i)=>[...vat(kit.pos,i).toArray(),...vat(kit.nrm,i).normalize().toArray()])});
}
for(const clip of ['idle','walk','jog','run','jump','fall','getup']){
 const d=kit.clips[clip].duration;for(const time of [-Number.MIN_VALUE,-.1,0,.123,d-.001,d,d+.2,100000.125])add(clip,time);
}
for(const [clip,time,from,ft] of [['jump',.13,'run',.8],['fall',.9,'jump',.7],['getup',.6,'fall',1.2],['jog',.3,'run',.3],['run',.5,'jog',.5],['walk',.01,'idle',2.8],['getin',.3,'walk',.8],['cuffed',2,'cuffedwalk',.4],['pinned',1,'tackled',.8]])for(const w of [.2,.5,1])add(clip,time,from,ft,w);
const hash=b=>createHash('sha256').update(b).digest('hex'),threeRoot=new URL('../',import.meta.resolve('three'));
const files=['src/figures.ts','node_modules/three/examples/jsm/loaders/GLTFLoader.js','node_modules/three/src/animation/AnimationMixer.js'];
const hashes=Object.fromEntries(files.map(f=>[f,hash(readFileSync(f.startsWith('node_modules/three/')?new URL(f.slice('node_modules/three/'.length),threeRoot):new URL(f,root)))]));
writeFileSync(new URL('rust/tests/fixtures/actions.json.gz',root),gzipSync(JSON.stringify({source:'actual figures.ts loadKit/Anim.write; GLSL vat equivalent on recorded Float32 rows using Three Vector3.lerp/normalize',hashes,asset_hash:hash(asset),width,rows,clips:kit.clips,indices:[...kit.geometry.index.array],samples})));
console.log(`Exported ${Object.keys(kit.clips).length} clips, ${rows} x ${width} source rows, ${samples.length} action samples`);
