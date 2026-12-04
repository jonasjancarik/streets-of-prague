// Actual Source ferry bodies and pontoons; cold CPU preparation, no renderer.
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
  const source=readFileSync(new URL(url),'utf8').replaceAll('\r\n','\n').replaceAll('import.meta.env','({})');
  return{format:'module',shortCircuit:true,source:ts.transpileModule(source,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText};
 },
});
globalThis.location??={search:''};globalThis.self??=globalThis;
globalThis.localStorage??={getItem:()=>null,setItem:()=>{}};
globalThis.ProgressEvent??=class extends Event{constructor(t,i){super(t);Object.assign(this,i);}};
const THREE=await import('three');
await import('../src/webgpu/wake.ts');
const {Boats}=await import('../src/boats.ts');
const {parseRiver}=await import('../src/river.ts');
const {GLTFLoader}=await import('three/examples/jsm/loaders/GLTFLoader.js');
const {MeshoptDecoder}=await import('three/examples/jsm/libs/meshopt_decoder.module.js');
const proj4=(await import('proj4')).default;
const dataDir=resolve(root,process.argv.find(a=>a.startsWith('--data='))?.slice(7)??'public/data/praha_now');
const raw=readFileSync(resolve(dataDir,'river.json')),indexRaw=readFileSync(resolve(dataDir,'index.json')),index=JSON.parse(indexRaw),data=parseRiver(JSON.parse(raw));
const [w,south,e,n]=index.bbox_wgs84,geo=[14.4135,50.0787],projection=`+proj=tmerc +lat_0=${(south+n)/2} +lon_0=${(w+e)/2} +k=1 +x_0=0 +y_0=0 +ellps=WGS84 +units=m`;
const islands=geo[0]>w&&geo[0]<e&&geo[1]>south&&geo[1]<n?proj4('EPSG:4326',projection,geo):null;
const owner=new Boats(new THREE.Scene(),{waterAt:()=>null,terrainAt:()=>NaN,cellAt:()=>255},islands,undefined,data.fairway);
const wear=owner.list[0].mesh.material.userData.wear;assert(wear&&wear.glass);
const chunks=[],models=[],boats=[],dedupe=new Map();let offset=0,glazing=null;
function page(g,name,wake=false){
 const names=['position','normal','color','glow'];assert(names.every(n=>g.attributes[n]||wake&&['color','glow'].includes(n)),`${name} complete Source attributes`);
 const count=g.attributes.position.count;assert(count>0&&count<=400000);
 const vertices=Buffer.alloc(count*48),indices=Buffer.alloc((g.index?.count??count)*4);
 for(let i=0;i<count;i++){let p=i*48;for(const name of names){const a=g.attributes[name];if(a)assert.equal(a.count,count);const size=name==='glow'?1:3;if(a)assert(a.itemSize>=size);for(let c=0;c<size;c++,p+=4){const x=a?(c===0?a.getX(i):c===1?a.getY(i):c===2?a.getZ(i):a.getW(i)):(name==='color'?[.9,.93,.94][c]:0);assert(Number.isFinite(x));vertices.writeFloatLE(x,p);}}const uv=g.attributes.uv;for(let c=0;c<2;c++,p+=4){const x=uv?(c===0?uv.getX(i):uv.getY(i)):0;assert(Number.isFinite(x));vertices.writeFloatLE(x,p);}assert.equal(p,(i+1)*48);}
 for(let i=0;i<indices.length/4;i++){const index=g.index?g.index.getX(i):i;assert(index<count);indices.writeUInt32LE(index,i*4);}
 g.computeBoundingBox();const record={name,vertex_offset:offset,vertices:count,index_offset:offset+vertices.length,indices:indices.length/4,groups:g.groups,bounds:[g.boundingBox.min.toArray(),g.boundingBox.max.toArray()]};
 const identity=hash(Buffer.concat([vertices,indices,Buffer.from(JSON.stringify(g.groups))]));if(dedupe.has(identity))return dedupe.get(identity);chunks.push(vertices,indices);offset+=vertices.length+indices.length;models.push(record);dedupe.set(identity,models.length-1);return models.length-1;
}
for(const[id,b]of owner.list.entries()){const far=page(b.mesh.geometry,b.kind+'/overhead/'+id);b.mesh.showDetail(true);const street=page(b.mesh.geometry,b.kind+'/street/'+id);const glass=Array.isArray(b.mesh.material)?b.mesh.material.find(m=>m.isMeshPhongMaterial):null;if(glass)glazing??={colour_linear:glass.color.toArray(),opacity:glass.opacity,specular_linear:glass.specular.toArray(),shininess:glass.shininess,depth_write:glass.depthWrite,double_side:glass.side===THREE.DoubleSide};const wake=b.wake?page(b.wake.geometry,b.kind+'/wake/'+id,true):null;boats.push({id,kind:b.kind,moored:b.moored,phase:b.phase,spec:b.s,far,street,wake});}
const occupantsRaw=readFileSync(resolve(root,process.argv.find(a=>a.startsWith('--occupants='))?.slice(12)??'public/cruiser-occupants.glb'));
const gltf=await new GLTFLoader().setMeshoptDecoder(MeshoptDecoder).parseAsync(occupantsRaw.buffer.slice(occupantsRaw.byteOffset,occupantsRaw.byteOffset+occupantsRaw.byteLength),'');const cabin=gltf.scene.getObjectByProperty('isMesh',true);assert(cabin?.geometry.hasAttribute('color'));cabin.updateWorldMatrix(true,false);const people=cabin.geometry.clone();for(const name of ['position','normal','color']){const a=people.getAttribute(name);assert(a);const values=new Float32Array(a.count*a.itemSize);for(let i=0;i<a.count;i++)for(let c=0;c<a.itemSize;c++)values[i*a.itemSize+c]=c===0?a.getX(i):c===1?a.getY(i):c===2?a.getZ(i):a.getW(i);people.setAttribute(name,new THREE.Float32BufferAttribute(values,a.itemSize));}people.applyMatrix4(cabin.matrixWorld);people.setAttribute('glow',new THREE.Float32BufferAttribute(new Float32Array(people.attributes.position.count),1));const occupants=page(people,'actual cruiser occupants');
const sourceFiles=['src/boats.ts','src/boatFittings.ts','src/vehicleFittings.ts','src/riverHull.ts','src/swanBoat.ts','src/cruiseCabin.ts','src/river.ts','src/wear.ts','src/lamps.ts','src/webgpu/wake.ts','src/webgpu/common.ts','src/fences.ts'];
const source_hashes=Object.fromEntries(sourceFiles.map(p=>[p,hash(readFileSync(resolve(root,p),'utf8').replaceAll('\r\n','\n'))]));
assert(glazing,'actual cruise glass material');const payload=Buffer.concat(chunks),metadata={format:'SourceRiverBoatsV1',three:THREE.REVISION,producer_sha256:hash(readFileSync(import.meta.filename,'utf8').replaceAll('\r\n','\n')),river_sha256:hash(raw),index_sha256:hash(indexRaw),occupants_sha256:hash(occupantsRaw),map:{area:index.area,bbox_wgs84:index.bbox_wgs84,origin:index.origin,size:index.size,tile:index.tile,cols:index.cols,rows:index.rows},islands,models,boats,occupants,source_hashes,source_material:{glass:glazing,wear}};
const meta=Buffer.from(JSON.stringify(metadata)),header=Buffer.alloc(64);header.write('SOPBOAT1');header.writeUInt32LE(1,8);header.writeUInt32LE(meta.length,12);header.writeUInt32LE(payload.length,16);header.writeUInt32LE(models.length,20);createHash('sha256').update(meta).update(payload).digest().copy(header,32);
const output=resolve(root,process.argv.slice(2).find(a=>!a.startsWith('--'))??'.codex-attachments/cache/river-boats-v1.bin');mkdirSync(dirname(output),{recursive:true});const result=Buffer.concat([header,meta,payload]);writeFileSync(output,result);
if(process.argv.includes('--write-descriptor')){const array=b=>'['+[...b].join(',')+']';writeFileSync(resolve(root,'rust/crates/sop-world/src/models/boats_descriptor.rs'),'// Generated from actual Source Boats and cruiser occupants.\npub const BANK_SHA:[u8;32]='+array(createHash('sha256').update(result).digest())+';\npub const RIVER_SHA:[u8;32]='+array(createHash('sha256').update(raw).digest())+';\npub const INDEX_SHA:[u8;32]='+array(createHash('sha256').update(indexRaw).digest())+';\n');}
console.log(JSON.stringify({output,bytes:result.length,sha256:hash(result),islands,logical_boats:boats.length,moored:boats.filter(b=>b.moored).map(b=>({id:b.id,kind:b.kind})),models:models.map((m,id)=>({id,name:m.name,vertices:m.vertices,indices:m.indices,bounds:m.bounds})),occupants},null,2));
