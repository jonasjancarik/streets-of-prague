// Actual Source helicopter body, moving rotor parts, close cockpit and canopy.
// CPU asset preparation only; no actor, flight controller, RNG or device is made.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {createRequire,registerHooks} from 'node:module';
import {resolve,dirname} from 'node:path';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
const root=resolve(import.meta.dirname,'..');
const nodeTools=createRequire(resolve(process.env.SOP_NODE_TOOLS??root,'package.json'));
const ts=nodeTools('typescript'),hash=b=>createHash('sha256').update(b).digest('hex');
let resolving=false;
registerHooks({
 resolve(name,context,next){
  if(resolving||name.startsWith('.')||name.startsWith('node:')||/^[a-zA-Z]+:/.test(name))return next(name,context);
  let file;try{resolving=true;file=nodeTools.resolve(name);}finally{resolving=false;}
  if(name==='three')file=file.replace(/three\.cjs$/,'three.module.js');
  return{url:pathToFileURL(file).href,shortCircuit:true};
 },
 load(url,context,next){
  if(!url.endsWith('.ts'))return next(url,context);
  let source=readFileSync(new URL(url),'utf8').replaceAll('\r\n','\n').replaceAll('import.meta.env','({})');
  if(url.endsWith('/helicopter.ts'))source+='\nexport {model,POLICE};\n';
  return{format:'module',source:ts.transpileModule(source,{compilerOptions:{module:ts.ModuleKind.ESNext,target:ts.ScriptTarget.ES2022}}).outputText,shortCircuit:true};
 }
});
globalThis.ProgressEvent??=class ProgressEvent extends Event{constructor(type,values={}){super(type);Object.assign(this,values);}};
const THREE=await import('three');
const {loadHelicopters,model,POLICE}=await import(pathToFileURL(resolve(root,'src/helicopter.ts')).href);
const glbPath=resolve(root,process.env.SOP_NATIVE_PUBLIC??'public','helicopters.glb');
const glb=readFileSync(glbPath);assert(glb.length<=1024*1024);
await loadHelicopters('data:model/gltf-binary;base64,'+glb.toString('base64'));
const police=[POLICE.body,POLICE.band,POLICE.stripe].map(c=>new THREE.Color(c));
const chunks=[],pages=[];let offset=0;
for(const street of [false,true]){
 const authored=model();authored.blurred(1);authored.cockpit(street?0:Infinity);authored.g.updateMatrixWorld(true);
 const vertices=[],groups=[];let rotor=0,tail=0,cabin=0;
 const bounds=[Array(3).fill(Infinity),Array(3).fill(-Infinity)];
 authored.g.traverse(mesh=>{
  if(!mesh.isMesh||!mesh.visible)return;
  let parent=mesh,part=0;while(parent){if(parent===authored.rotor){part=1;break;}if(parent===authored.tail){part=2;break;}parent=parent.parent;}
  const material=mesh.material;assert(!Array.isArray(material));
  const geometry=mesh.geometry.index?mesh.geometry.toNonIndexed():mesh.geometry.clone();
  const position=geometry.getAttribute('position'),normal=geometry.getAttribute('normal'),colour=geometry.getAttribute('color');
  assert(position&&normal&&position.count===normal.count&&position.count%3===0);
  const matrix=mesh.matrixWorld,normalMatrix=new THREE.Matrix3().getNormalMatrix(matrix);
  const painted=police.findIndex(c=>c.equals(material.color))+1;
  const start=vertices.length/12;
  for(let i=0;i<position.count;i++){
   const p=new THREE.Vector3().fromBufferAttribute(position,i).applyMatrix4(matrix);
   const n=new THREE.Vector3().fromBufferAttribute(normal,i).applyMatrix3(normalMatrix).normalize();
   const c=material.vertexColors&&colour?new THREE.Color().fromBufferAttribute(colour,i):material.color;
   const row=[p.x,p.y,p.z,n.x,n.y,n.z,c.r,c.g,c.b,material.opacity,part,painted];
   assert(row.every(Number.isFinite));vertices.push(...row);
   for(let axis=0;axis<3;axis++){bounds[0][axis]=Math.min(bounds[0][axis],p.getComponent(axis));bounds[1][axis]=Math.max(bounds[1][axis],p.getComponent(axis));}
  }
  if(part===1)rotor+=position.count;if(part===2)tail+=position.count;
  if(material.vertexColors)cabin+=position.count;
  groups.push({start,vertices:position.count,part,painted,wear:material.userData.wear??null,transparent:material.transparent,depth_write:material.depthWrite,double_side:material.side===THREE.DoubleSide,basic:material.isMeshBasicMaterial===true,phong:material.isMeshPhongMaterial===true,shininess:material.shininess??0,specular:material.specular?.toArray()??[0,0,0]});
  geometry.dispose();
 });
 const bytes=Buffer.alloc(vertices.length*4);vertices.forEach((value,i)=>bytes.writeFloatLE(value,i*4));chunks.push(bytes);
 pages.push({street,offset,vertices:vertices.length/12,groups,bounds,rotor_vertices:rotor,tail_vertices:tail,cockpit_vertices:cabin,rotor_hub:authored.rotor.position.toArray(),tail_hub:authored.tail.position.toArray()});offset+=bytes.length;
 assert(offset<=8*1024*1024);assert(street?cabin>0:cabin===0);
}
const payload=Buffer.concat(chunks);
const sources=['src/helicopter.ts','src/helicopterCabin.ts','src/vehicleFittings.ts','src/streetQuality.ts','src/wear.ts'];
const metadata=Buffer.from(JSON.stringify({format:'sop-police-air-v1',stride:48,pages,glb:{path:'helicopters.glb',bytes:glb.length,sha256:hash(glb)},payload_sha256:hash(payload),source_hashes:Object.fromEntries(sources.map(p=>[p,hash(Buffer.from(readFileSync(resolve(root,p),'utf8').replaceAll('\r\n','\n')))]))}));
assert(metadata.length<=64*1024);const header=Buffer.alloc(64);header.write('SOPAIR01');header.writeUInt32LE(1,8);header.writeUInt32LE(metadata.length,12);header.writeUInt32LE(payload.length,16);header.writeUInt32LE(2,20);createHash('sha256').update(metadata).update(payload).digest().copy(header,32);
const bytes=Buffer.concat([header,metadata,payload]);const output=resolve(root,process.argv[2]??'.codex-attachments/cache/police-air-v1.bin');mkdirSync(dirname(output),{recursive:true});writeFileSync(output,bytes);
console.log(JSON.stringify({output,bytes:bytes.length,sha256:hash(bytes),pages,glb_sha256:hash(glb)},null,2));
