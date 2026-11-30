// Source Rocketbox selected civilian, actual Three geometry/skin/material path.
// CPU only. The KTX texture wrapper is a metadata stub; pixels have a separate
// canonical Basis transcoder oracle and must never be inferred from this stub.
import{readFileSync,writeFileSync}from'node:fs';
import{createHash}from'node:crypto';
import{gzipSync}from'node:zlib';
import*as THREE from'three';
import{GLTFLoader}from'three/examples/jsm/loaders/GLTFLoader.js';
import{MeshoptDecoder}from'three/examples/jsm/libs/meshopt_decoder.module.js';
globalThis.ProgressEvent??=class extends Event{constructor(t,i){super(t);Object.assign(this,i)}};
globalThis.self??=globalThis;
const root=new URL('../',import.meta.url),asset=readFileSync(new URL('public/rocketbox/female-adult-01.glb',root));
const json=JSON.parse(asset.subarray(20,20+asset.readUInt32LE(12)).toString());
const stub={load(url,onLoad){const texture=new THREE.Texture();queueMicrotask(()=>onLoad(texture));return texture;}};
const gltf=await new GLTFLoader().setMeshoptDecoder(MeshoptDecoder).setKTX2Loader(stub).parseAsync(asset.buffer.slice(asset.byteOffset,asset.byteOffset+asset.byteLength),'');
gltf.scene.updateMatrixWorld(true);
const header=Buffer.alloc(8);header.write('AVV1');header.writeUInt32LE(json.bufferViews.length,4);const chunks=[header];
for(let i=0;i<json.bufferViews.length;i++){const view=Buffer.from(await gltf.parser.getDependency('bufferView',i)),size=Buffer.alloc(4);size.writeUInt32LE(view.length);chunks.push(size,view);}
const parts=[];
gltf.scene.traverse(mesh=>{
 if(!mesh.isSkinnedMesh)return;
 mesh.geometry.morphAttributes={};mesh.morphTargetInfluences=undefined;mesh.morphTargetDictionary=undefined;
 const g=mesh.geometry,attributes={};
 for(const name of ['position','normal','color','uv','skinIndex','skinWeight']){const a=g.attributes[name];attributes[name]={size:a.itemSize,values:Array.from({length:a.count},(_,i)=>Array.from({length:a.itemSize},(_,k)=>a.getComponent(i,k))).flat()};}
 const m=mesh.material;
 parts.push({name:mesh.name,attributes,indices:[...g.index.array],bind:mesh.bindMatrix.toArray(),inverse_bind:mesh.bindMatrixInverse.toArray(),world:mesh.matrixWorld.toArray(),joints:mesh.skeleton.bones.map(b=>b.name),bone_inverse:mesh.skeleton.boneInverses.map(m=>m.toArray()),material:{name:m.name,side:m.side,transparent:m.transparent,alpha_test:m.alphaTest,depth_write:m.depthWrite,roughness:m.roughness,metalness:m.metalness,color:m.color.toArray(),normal_scale:m.normalScale.toArray(),vertex_colors:m.vertexColors,map:{name:m.map.name,flip_y:m.map.flipY,color_space:m.map.colorSpace},normal_map:m.normalMap?{name:m.normalMap.name,flip_y:m.normalMap.flipY,color_space:m.normalMap.colorSpace}:null}});
});
const hash=b=>createHash('sha256').update(b).digest('hex'),three=new URL('../',import.meta.resolve('three'));
const nodes=[];gltf.scene.traverse(n=>nodes.push({name:n.name,position:n.position.toArray(),rotation:n.quaternion.toArray(),scale:n.scale.toArray(),world:n.matrixWorld.toArray(),parent:n.parent?.name}));
writeFileSync(new URL('rust/tests/fixtures/avatar-views.bin.gz',root),gzipSync(Buffer.concat(chunks)));
writeFileSync(new URL('rust/tests/fixtures/avatar-source.json.gz',root),gzipSync(JSON.stringify({identity:'female-adult-01',catalogue_index:0,asset_hash:hash(asset),source_hashes:Object.fromEntries(['examples/jsm/loaders/GLTFLoader.js','examples/jsm/libs/meshopt_decoder.module.js','src/objects/SkinnedMesh.js'].map(f=>[f,hash(readFileSync(new URL(f,three)))])),parts,nodes,qualification:'Actual Three GLTFLoader/MeshoptDecoder geometry, normalized skin weights, bind matrices and material metadata; texture wrapper stub only, no pixel/shader/GPU result'})));
console.log(`Exported ${json.bufferViews.length} avatar views, ${parts.length} actual Three skinned primitives, ${parts[0].joints.length} bones`);
