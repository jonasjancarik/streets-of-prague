// CPU-only oracle: authored GLTF nodes plus the actual source hinge block and GLSL swing.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
import ts from 'typescript';
import * as THREE from 'three';
import {GLTFLoader} from 'three/examples/jsm/loaders/GLTFLoader.js';
globalThis.ProgressEvent??=class extends Event {constructor(type,init){super(type);Object.assign(this,init);}};
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/car.ts',root),'utf8'),asset=readFileSync(new URL('public/cars.glb',root));
const gltf=await new GLTFLoader().parseAsync(asset.buffer.slice(asset.byteOffset,asset.byteOffset+asset.byteLength),'');
gltf.scene.updateMatrixWorld(true);
const json=JSON.parse(asset.subarray(20,20+asset.readUInt32LE(12)).toString());
const hingeSource=source.slice(source.indexOf('    let hung: THREE.Object3D'),source.indexOf("    g.setAttribute('hinge'"));
if(!hingeSource.includes('const pivot =')||!hingeSource.includes('doors.push'))throw Error('source hinge block moved');
const tag=new Function('THREE','o','node','g',ts.transpileModule(`const doors: any[] = [], at = new THREE.Vector3(), replacement = undefined, base = node, type = 'hatch';\n${hingeSource}\nreturn hinge;`,{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText);
const swingSource=source.match(/vec2 swing\(vec2 p\) \{([\s\S]*?)\n\}/)?.[1];
if(!swingSource)throw Error('source swing moved');
const swing=new Function('p','hinge','doors',swingSource.replaceAll(/\bfloat\b/g,'let').replaceAll(/\bvec2\(([^;]+)\)/g,'[$1]').replaceAll('return p;','return [p.x,p.y];').replaceAll('cos(','Math.cos(').replaceAll('sin(','Math.sin('));
const omitSource=source.split('\n').find(line=>line.includes("if (closeCar && (name.startsWith('SimpleMirror')"));
if(!omitSource)throw Error('source street mirror omission moved');
// Other street body/material preparation remains outside this narrow door slice.
const omitted=new Function('name','closeCar',omitSource.replace('return;','return true;')+'return false;');
const vertices=[],materials=[],hinges=[],counts={};
const parents=new Map();json.nodes.forEach((n,i)=>n.children?.forEach(c=>parents.set(c,i)));
for(const [i,meta]of json.nodes.entries()){
 let at=i,selected=false;while(at!==undefined){if(['hatch','hatch_street_trim'].includes(json.nodes[at].name)){selected=true;break;}at=parents.get(at);}
 if(!selected||meta.mesh===undefined)continue;
 const node=await gltf.parser.getDependency('node',i),body=gltf.scene.getObjectByName(at===undefined?'':json.nodes[at].name);
 const meshes=node.isMesh?[node]:node.children.filter(o=>o.isMesh);
 for(const o of meshes){
  const material=o.material.name;if(omitted(material,true)&&material!=='SimpleWiper')continue;
  const g=o.geometry.clone().applyMatrix4(o.matrixWorld),h=tag(THREE,o,body,g),p=g.attributes.position,n=g.attributes.normal;
  counts[material]=(counts[material]??0)+p.count;
  for(let v=0;v<p.count;v++){vertices.push([...new THREE.Vector3().fromBufferAttribute(p,v).toArray(),...new THREE.Vector3().fromBufferAttribute(n,v).toArray()]);hinges.push([...h.slice(v*3,v*3+3)]);materials.push(material);}
 }
}
const samples=[];
for(const angles of [[0,0,0,0],[1.1,0,0,0],[0,1.1,0,0],[0,0,1.1,0],[0,0,0,1.1],[1.1,1.1,1.1,1.1],[.17,.73,.42,.98],[0,0,0,0]]){
 const doors=Object.fromEntries(['x','y','z','w'].map((k,i)=>[k,angles[i]]));
 samples.push({angles,vertices:vertices.map(([x,y,z,nx,ny,nz],i)=>{
  const [hx,hz,hn]=hinges[i],hinge={x:hx,y:hz,z:hn};
  const p=swing({x:x-hx,y:z-hz},hinge,doors),n=swing({x:nx,y:nz},hinge,doors);
  return [p[0]+hx,y,p[1]+hz,n[0],ny,n[1]];
 })});
}
const hash=b=>createHash('sha256').update(b).digest('hex');
writeFileSync(new URL('rust/tests/fixtures/doors.json.gz',root),gzipSync(JSON.stringify({source:'actual car.ts bodyGeometry hinge block and GLSL swing; Three GLTFLoader world geometry',source_hash:hash(source),asset_hash:hash(asset),counts,hinges,materials,samples})));
console.log(`Exported ${vertices.length} vertices, ${samples.length} door samples, ${counts.DoorMirror} moving mirror vertices`);
