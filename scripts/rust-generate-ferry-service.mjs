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
const {Ferries}=await import('../src/ferries.ts');
const {parseRiver}=await import('../src/river.ts');
const raw=readFileSync(resolve(root,process.argv.find(a=>a.startsWith('--data='))?.slice(7)??'public/data/praha_now/river.json'));
const data=parseRiver(JSON.parse(raw));
assert(data.ferries.length>0&&data.ferries.length<=64);
const owner=new Ferries(data.ferries,new THREE.Scene(),{clock:{t:43200},day:()=>180,water:()=>null,ground:()=>null});
const wear=owner.list[0].mesh.material.userData.wear;assert(wear&&wear.glass);
const chunks=[],models=[],lines=[];let offset=0,glazing=null;
function page(g,name,wake=false){
 const names=['position','normal','color','glow'];assert(names.every(n=>g.attributes[n]||wake&&['color','glow'].includes(n)),`${name} complete Source attributes`);
 const count=g.attributes.position.count;assert(count>0&&count<=400000);
 const vertices=Buffer.alloc(count*48),indices=Buffer.alloc((g.index?.count??count)*4);
 for(let i=0;i<count;i++){let p=i*48;for(const name of names){const a=g.attributes[name];if(a)assert.equal(a.count,count);const size=name==='glow'?1:3;if(a)assert(a.itemSize>=size);for(let c=0;c<size;c++,p+=4){const x=a?a.array[i*a.itemSize+c]:(name==='color'?[.9,.93,.94][c]:0);assert(Number.isFinite(x));vertices.writeFloatLE(x,p);}}const uv=g.attributes.uv;for(let c=0;c<2;c++,p+=4){const x=uv?uv.array[i*uv.itemSize+c]:0;assert(Number.isFinite(x));vertices.writeFloatLE(x,p);}assert.equal(p,(i+1)*48);}
 for(let i=0;i<indices.length/4;i++){const index=g.index?g.index.getX(i):i;assert(index<count);indices.writeUInt32LE(index,i*4);}
 g.computeBoundingBox();const record={name,vertex_offset:offset,vertices:count,index_offset:offset+vertices.length,indices:indices.length/4,groups:g.groups,bounds:[g.boundingBox.min.toArray(),g.boundingBox.max.toArray()]};
 chunks.push(vertices,indices);offset+=vertices.length+indices.length;models.push(record);return models.length-1;
}
for(const [id,f]of owner.list.entries()){
 const far=page(f.mesh.geometry,`${f.line.ref}/overhead`);f.mesh.showDetail(true);
 const street=page(f.mesh.geometry,`${f.line.ref}/street`);
 const glass=f.mesh.material[1];assert(glass?.isMeshPhongMaterial);glazing??={colour_linear:glass.color.toArray(),opacity:glass.opacity,specular_linear:glass.specular.toArray(),shininess:glass.shininess,depth_write:glass.depthWrite,double_side:glass.side===THREE.DoubleSide};
 const piers=f.piers.map((p,i)=>page(p.geometry,`${f.line.ref}/pier/${i}`));
 const deck=1.1,standing=[0,deck,0],head=deck+1.72;
 // Exact authored open deck and awning, as emitted by boats.ts's ferry branch.
 assert(head<2.98&&models[street].bounds[1][1]>=3.8);
 assert(f.wake);const wake=page(f.wake.geometry,`${f.line.ref}/wake`,true);
 lines.push({ref:f.line.ref,far,street,piers,wake,deck,standing,standing_ceiling:2.98});
}
const payload=Buffer.concat(chunks);assert(payload.length<=16*1024*1024);
const files=['src/ferries.ts','src/boats.ts','src/boatFittings.ts','src/vehicleFittings.ts','src/riverHull.ts','src/swanBoat.ts','src/cruiseCabin.ts','src/river.ts','src/wear.ts','src/lamps.ts','src/webgpu/wake.ts','src/webgpu/common.ts'];
const meta=Buffer.from(JSON.stringify({format:'sop-ferry-service-v1',producer_sha256:hash(Buffer.from(readFileSync(new URL(import.meta.url),'utf8').replaceAll('\r\n','\n'))),three:THREE.REVISION,river_sha256:hash(raw),payload_sha256:hash(payload),source_hashes:Object.fromEntries(files.map(p=>[p,hash(Buffer.from(readFileSync(resolve(root,p),'utf8').replaceAll('\r\n','\n')))])),models,lines,source_material:{glass:glazing,wear}}));
assert(meta.length<=1024*1024);const header=Buffer.alloc(64);header.write('SOPFER01');header.writeUInt32LE(1,8);header.writeUInt32LE(meta.length,12);header.writeUInt32LE(payload.length,16);header.writeUInt32LE(models.length,20);createHash('sha256').update(meta).update(payload).digest().copy(header,32);
const output=resolve(root,process.argv.slice(2).find(a=>!a.startsWith('--'))??'.codex-attachments/cache/ferry-service-v1.bin');mkdirSync(dirname(output),{recursive:true});const result=Buffer.concat([header,meta,payload]);writeFileSync(output,result);
if(process.argv.includes('--write-descriptor')){const array=b=>'['+[...b].join(',')+']';writeFileSync(resolve(root,'rust/crates/sop-world/src/models/ferry_descriptor.rs'),'// Generated by rust-generate-ferry-service.mjs from all actual Source ferries.\npub const BANK_SHA:[u8;32]='+array(createHash('sha256').update(result).digest())+';\npub const RIVER_SHA:[u8;32]='+array(createHash('sha256').update(raw).digest())+';\n');}
console.log(JSON.stringify({output,bytes:result.length,sha256:hash(result),lines:lines.map(l=>({ref:l.ref,far_vertices:models[l.far].vertices,street_vertices:models[l.street].vertices,piers:l.piers.length})),models:models.length},null,2));
