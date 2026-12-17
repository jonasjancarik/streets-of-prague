// Actual Source fire tender, both pages and authored responder gear. Cold CPU
// asset extraction only: this constructs no actor, device or gameplay authority.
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
function once(s,a,b){assert.equal(s.split(a).length,2,a);return s.replace(a,b);}
registerHooks({
 resolve(name,context,next){
  if(resolving||name.startsWith('.')||name.startsWith('node:')||/^[a-zA-Z]+:/.test(name))return next(name,context);
  let file;try{resolving=true;file=nodeTools.resolve(name);}finally{resolving=false;}
  if(name==='three')file=file.replace(/three\.cjs$/,'three.module.js');
  return{url:pathToFileURL(file).href,shortCircuit:true};
 },
 load(url,context,next){
  if(!url.endsWith('.ts'))return next(url,context);
  let s=readFileSync(new URL(url),'utf8').replaceAll('\r\n','\n').replaceAll('import.meta.env','({})');
  if(url.endsWith('/car.ts')){
   s+='\nexport {fireGeometry,TYPES,VR_CAB,doorsOf};';
   s+="\nexport {boxBuilder} from './commercialGeometry.ts';";
  }
  if(url.endsWith('/commercialGeometry.ts')){
   // Identity tags at genuine Source emissions; no position/normal/index edit.
   s=once(s,'    g.translate(x, y, z);\n    c.set(colour === paintColour',
    "    g.setAttribute('sourceWheel',new THREE.Float32BufferAttribute(new Float32Array(g.attributes.position.count).fill(globalThis.__sopFireWheel??-1),1));\n    g.translate(x, y, z);\n    c.set(colour === paintColour");
   s=once(s,'    for (const z of [-1, 1]) {\n      const w = new THREE.CylinderGeometry',
    '    for (const z of [-1, 1]) {\n      globalThis.__sopFireWheel=(x>0?0:2)+(z<0?0:1);\n      const w = new THREE.CylinderGeometry');
   s=once(s,'  let driverSeat: number[] | undefined;',
    '  globalThis.__sopFireWheel=-1;\n  let driverSeat: number[] | undefined;');
  }
  if(url.endsWith('/fireEngineStreet.ts')){
   s=once(s,'  for (const axle of [2.76, -1.72]) for (const side of [-1, 1]) {',
    '  for (const axle of [2.76, -1.72]) for (const side of [-1, 1]) {\n    globalThis.__sopFireWheel=(axle>0?0:2)+(side<0?0:1);');
   s=once(s,'  rounded(red, -4.22, 1.03, 1.10, 2.94, 2.46, .09, .04);',
    '  globalThis.__sopFireWheel=-1;\n  rounded(red, -4.22, 1.03, 1.10, 2.94, 2.46, .09, .04);');
  }
  return{format:'module',shortCircuit:true,source:ts.transpileModule(s,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText};
 },
});
globalThis.location??={search:''};globalThis.self??=globalThis;
globalThis.localStorage??={getItem:()=>null,setItem:()=>{}};
globalThis.ProgressEvent??=class extends Event{constructor(t,i){super(t);Object.assign(this,i);}};
globalThis.__sopFireWheel=-1;
const {fireGeometry,boxBuilder,TYPES,VR_CAB,axlesOf,doorsOf}=await import('../src/car.ts');
const {fireEngineStreet}=await import('../src/fireEngineStreet.ts');
const {fireGear}=await import('../src/responderGear.ts');
const {drivingSpec}=await import('../src/driveTune.ts');
const spec=drivingSpec(TYPES.fire),axles=axlesOf({key:'fire',spec:TYPES.fire}),doors=doorsOf('fire');
assert.equal(spec.mass,14000);assert.equal(spec.drive,'rwd');assert.equal(spec.cabin,undefined);
const chunks=[],pages=[],gear=[];let offset=0;
function capture(g,body){
 const count=g.attributes.position.count,stride=body?64:36,vertices=Buffer.alloc(count*stride),wheelVertices=[0,0,0,0];
 assert(count>0&&count<=300000);
 for(let i=0;i<count;i++){
  let at=i*stride;
  for(const name of body?['position','normal','color','hinge','painted','uv','sourceWheel']:['position','normal','color']){
   const attr=g.attributes[name],size=name==='painted'||name==='sourceWheel'?1:name==='uv'?2:3;
   assert(attr||name==='uv');if(attr)assert.equal(attr.count,count);
   for(let j=0;j<size;j++,at+=4){const v=attr?attr.array[i*size+j]:0;assert(Number.isFinite(v));vertices.writeFloatLE(v,at);}
  }
  if(body){const slot=g.attributes.sourceWheel.getX(i);assert(slot===-1||Number.isInteger(slot)&&slot>=0&&slot<4);if(slot>=0)wheelVertices[slot]++;}
  assert.equal(at,(i+1)*stride);
 }
 const indices=Buffer.alloc((g.index?.count??count)*4);
 for(let i=0;i<indices.length/4;i++){const n=g.index?.getX(i)??i;assert(Number.isInteger(n)&&n>=0&&n<count);indices.writeUInt32LE(n,i*4);}
 const vertex_offset=offset;chunks.push(vertices);offset+=vertices.length;
 const index_offset=offset;chunks.push(indices);offset+=indices.length;
 g.computeBoundingBox();
 return{vertex_offset,vertices:count,vertex_stride:stride,index_offset,indices:indices.length/4,
  groups:g.groups.length?g.groups:[{start:0,count:indices.length/4,materialIndex:0}],
  bounds:[g.boundingBox.min.toArray(),g.boundingBox.max.toArray()],wheel_vertices:wheelVertices,
  driver_seat:g.userData.driverSeat??null};
}
for(const street of [false,true]){
 globalThis.__sopFireWheel=-1;
 let g;
 if(street){const b=boxBuilder(TYPES.fire.color,'fire');fireEngineStreet(b);g=b.done();}
 else g=fireGeometry(TYPES.fire);
 const page={street,...capture(g,true)};
 assert(page.wheel_vertices.every(n=>n>0));assert.equal(page.driver_seat,null,'Source tender has no fabricated driver');
 pages.push(page);g.dispose();
}
const authored=fireGear();
for(const name of ['helmet','nozzle']){
 const mesh=authored[name];gear.push({name,...capture(mesh.geometry,false)});mesh.geometry.dispose();
}
const image=readFileSync(resolve(root,'public/fire-appliance.webp'));assert(image.length<=2*1024*1024);
const texture={path:'fire-appliance.webp',offset,bytes:image.length,sha256:hash(image)};
chunks.push(image);const payload=Buffer.concat(chunks);assert(payload.length<=16*1024*1024);
const sourceFiles=['src/car.ts','src/commercialBodies.ts','src/commercialGeometry.ts','src/fireEngineStreet.ts','src/responderGear.ts','src/driveTune.ts','src/vehicleLettering.ts','src/brigade.ts','src/fire.ts','src/cannon.ts','src/rocketbox.ts'];
const metadata=Buffer.from(JSON.stringify({format:'sop-fire-service-v1',spec,axles,doors,vr_cab:VR_CAB.fire,pages,gear,texture,
 visual_wheels:{overhead:{centres:[[2.8,.5,-1.03],[2.8,.5,1.03],[-1.7,.5,-1.03],[-1.7,.5,1.03]],radius:.5},
  street:{centres:[[2.76,.515,-1.075],[2.76,.515,1.075],[-1.72,.515,-1.075],[-1.72,.515,1.075]],radius:.515}},
 payload_sha256:hash(payload),source_hashes:Object.fromEntries(sourceFiles.map(p=>[p,hash(Buffer.from(readFileSync(resolve(root,p),'utf8').replaceAll('\r\n','\n')))]))}));
assert(metadata.length<=64*1024);
const header=Buffer.alloc(64);header.write('SOPFIR01');header.writeUInt32LE(1,8);header.writeUInt32LE(metadata.length,12);header.writeUInt32LE(payload.length,16);header.writeUInt32LE(2,20);createHash('sha256').update(metadata).update(payload).digest().copy(header,32);
const result=Buffer.concat([header,metadata,payload]);
const output=resolve(root,process.argv.slice(2).find(a=>!a.startsWith('--'))??'.codex-attachments/cache/fire-service-v1.bin');
mkdirSync(dirname(output),{recursive:true});writeFileSync(output,result);
console.log(JSON.stringify({output,bytes:result.length,sha256:hash(result),spec,axles,doors,vr_cab:VR_CAB.fire,pages,gear,texture},null,2));
