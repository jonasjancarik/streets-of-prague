// Actual Three GLTFLoader/MeshoptDecoder views and accessors; CPU-only.
import{readFileSync,writeFileSync}from'node:fs';
import{createHash}from'node:crypto';
import{gzipSync}from'node:zlib';
import{GLTFLoader}from'three/examples/jsm/loaders/GLTFLoader.js';
import{MeshoptDecoder}from'three/examples/jsm/libs/meshopt_decoder.module.js';
globalThis.ProgressEvent??=class extends Event{constructor(t,i){super(t);Object.assign(this,i)}};
const root=new URL('../',import.meta.url),asset=readFileSync(new URL('public/hatch-street.glb',root));
const json=JSON.parse(asset.subarray(20,20+asset.readUInt32LE(12)).toString());
const gltf=await new GLTFLoader().setMeshoptDecoder(MeshoptDecoder).parseAsync(asset.buffer.slice(asset.byteOffset,asset.byteOffset+asset.byteLength),'');
const header=Buffer.alloc(8);header.write('MOP1');header.writeUInt32LE(json.bufferViews.length,4);
const chunks=[header],lengths=[];
for(let i=0;i<json.bufferViews.length;i++){
 const view=Buffer.from(await gltf.parser.getDependency('bufferView',i)),size=Buffer.alloc(4);size.writeUInt32LE(view.length);chunks.push(size,view);lengths.push(view.length);
}
const accessors=[];
for(let i=0;i<json.accessors.length;i++){
 const a=await gltf.parser.getDependency('accessor',i);
 accessors.push({type:json.accessors[i].type,component_type:json.accessors[i].componentType,count:a.count,values:[...a.array]});
}
const hash=b=>createHash('sha256').update(b).digest('hex'),three=new URL('../',import.meta.resolve('three'));
writeFileSync(new URL('rust/tests/fixtures/meshopt-views.bin.gz',root),gzipSync(Buffer.concat(chunks)));
writeFileSync(new URL('rust/tests/fixtures/meshopt-accessors.json.gz',root),gzipSync(JSON.stringify({asset_hash:hash(asset),source_hashes:Object.fromEntries(['examples/jsm/loaders/GLTFLoader.js','examples/jsm/libs/meshopt_decoder.module.js'].map(f=>[f,hash(readFileSync(new URL(f,three)))])),lengths,accessors})));
console.log(`Exported ${lengths.length} actual decoded views/${accessors.length} accessors, ${lengths.reduce((a,b)=>a+b,0)} view bytes`);
