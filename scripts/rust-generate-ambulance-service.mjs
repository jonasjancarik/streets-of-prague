// Complete procedural Source ambulance pages and wheel provenance. Cold CPU
// asset preparation only: no game, actors, browser, renderer or simulation.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {createRequire,registerHooks} from 'node:module';
import {resolve,dirname} from 'node:path';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';

const root=resolve(import.meta.dirname,'..');
const nodeTools=createRequire(resolve(process.env.SOP_NODE_TOOLS??root,'package.json'));
const ts=nodeTools('typescript');
const hash=b=>createHash('sha256').update(b).digest('hex');
let resolving=false;
function replaceOnce(source,before,after){assert.equal(source.split(before).length,2,before);return source.replace(before,after);}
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
    if(url.endsWith('/car.ts')){
      source+='\nexport {ambulanceGeometry,TYPES,VR_CAB,doorsOf};';
    }
    if(url.endsWith('/commercialGeometry.ts')){
      // Tag parts at their actual Source emission, before merging. Positions,
      // topology, normals, paint, UVs and glass classification remain unchanged.
      source=replaceOnce(source,'    g.translate(x, y, z);\n    c.set(colour === paintColour',
        "    g.setAttribute('sourceWheel',new THREE.Float32BufferAttribute(new Float32Array(g.attributes.position.count).fill(globalThis.__sopAmbulanceWheel??-1),1));\n    g.translate(x, y, z);\n    c.set(colour === paintColour");
      source=replaceOnce(source,'    for (const z of [-1, 1]) {\n      const w = new THREE.CylinderGeometry',
        '    for (const z of [-1, 1]) {\n      globalThis.__sopAmbulanceWheel=(x>0?0:2)+(z<0?0:1);\n      const w = new THREE.CylinderGeometry');
      source=replaceOnce(source,'    for (const side of [-1, 1]) {\n      const face = side * (width / 2 - 0.035);',
        '    for (const side of [-1, 1]) {\n      globalThis.__sopAmbulanceWheel=(x>0?0:2)+(side<0?0:1);\n      const face = side * (width / 2 - 0.035);');
      source=replaceOnce(source,'  let driverSeat: number[] | undefined;',
        '  globalThis.__sopAmbulanceWheel=-1;\n  let driverSeat: number[] | undefined;');
    }
    if(url.endsWith('/ambulanceStreet.ts')){
      source=replaceOnce(source,'  for (const axle of [1.82, -1.78]) for (const side of [-1, 1]) {',
        '  for (const axle of [1.82, -1.78]) for (const side of [-1, 1]) {\n    globalThis.__sopAmbulanceWheel=(axle>0?0:2)+(side<0?0:1);');
      source=replaceOnce(source,'  // The lower vinyl follows the wheel arch.',
        '  globalThis.__sopAmbulanceWheel=-1;\n  // The lower vinyl follows the wheel arch.');
    }
    return{format:'module',shortCircuit:true,source:ts.transpileModule(source,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText};
  },
});
globalThis.location??={search:''};globalThis.self??=globalThis;
globalThis.localStorage??={getItem:()=>null,setItem:()=>{}};
globalThis.ProgressEvent??=class extends Event{constructor(t,i){super(t);Object.assign(this,i);}};
globalThis.__sopAmbulanceWheel=-1;
const {ambulanceGeometry,TYPES,VR_CAB,axlesOf,doorsOf}=await import('../src/car.ts');
const {drivingSpec}=await import('../src/driveTune.ts');
const spec=drivingSpec(TYPES.ambulance),axles=axlesOf({key:'ambulance',spec:TYPES.ambulance}),doors=doorsOf('ambulance');
assert.equal(spec.mass,3200);assert.equal(spec.drive,'rwd');assert.equal(spec.cabin,undefined);
const chunks=[],pages=[];let offset=0;
for(const street of [false,true]){
  globalThis.__sopAmbulanceWheel=-1;
  const source=ambulanceGeometry(TYPES.ambulance,street);
  // Preserve the Source index order for the native triangle-list draw.
  const geometry=source.index?source.toNonIndexed():source;
  if(source.index){
    assert.equal(geometry.attributes.position.count,source.index.count);
    geometry.userData=source.userData;
    source.dispose();
  }
  const names=['position','normal','color','hinge','painted','uv','sourceWheel'];
  const count=geometry.attributes.position.count,vertices=Buffer.alloc(count*64),wheelVertices=[0,0,0,0];
  assert(count>0&&count<=200000);
  for(let i=0;i<count;i++){
    let at=i*64;
    for(const name of names){
      const attr=geometry.attributes[name],size=name==='painted'||name==='sourceWheel'?1:name==='uv'?2:3;
      assert(attr||name==='uv');if(attr)assert.equal(attr.count,count);
      for(let j=0;j<size;j++,at+=4){const value=attr?attr.array[i*size+j]:0;assert(Number.isFinite(value));vertices.writeFloatLE(value,at);}
    }
    const slot=geometry.attributes.sourceWheel.getX(i);assert(slot===-1||Number.isInteger(slot)&&slot>=0&&slot<4);
    if(slot>=0)wheelVertices[slot]++;
    assert.equal(at,(i+1)*64);
  }
  geometry.computeBoundingBox();
  const page={street,vertex_offset:offset,vertices:count,groups:geometry.groups,bounds:[geometry.boundingBox.min.toArray(),geometry.boundingBox.max.toArray()],wheel_vertices:wheelVertices,driver_seat:geometry.userData.driverSeat??null};
  assert(wheelVertices.every(n=>n>0));assert.equal(page.driver_seat,null,'Source ambulance has no fabricated seated driver');
  pages.push(page);chunks.push(vertices);offset+=vertices.length;geometry.dispose();
}
const livery=readFileSync(resolve(root,'public/ambulance-livery.webp'));assert(livery.length<=2*1024*1024);
const texture={path:'ambulance-livery.webp',offset,bytes:livery.length,sha256:hash(livery)};
chunks.push(livery);const payload=Buffer.concat(chunks);assert(payload.length<=16*1024*1024);
const sourceFiles=['src/car.ts','src/commercialBodies.ts','src/commercialGeometry.ts','src/ambulanceStreet.ts','src/driveTune.ts','src/vehicleLettering.ts','src/ambulance.ts'];
const metadata=Buffer.from(JSON.stringify({format:'sop-ambulance-service-v1',vertex_stride:64,spec,axles,doors,vr_cab:VR_CAB.ambulance,
  visual_wheels:{overhead:{centres:[[1.82,.5,-(2.1/2-.22)],[1.82,.5,2.1/2-.22],[-1.78,.5,-(2.1/2-.22)],[-1.78,.5,2.1/2-.22]],radius:.5},street:{centres:[[1.82,.42,-.871],[1.82,.42,.871],[-1.78,.42,-.871],[-1.78,.42,.871]],radius:.42}},
  pages,texture,payload_sha256:hash(payload),source_hashes:Object.fromEntries(sourceFiles.map(p=>[p,hash(Buffer.from(readFileSync(resolve(root,p),'utf8').replaceAll('\r\n','\n')))]))}));
assert(metadata.length<=64*1024);
const header=Buffer.alloc(64);header.write('SOPAMB01');header.writeUInt32LE(1,8);header.writeUInt32LE(metadata.length,12);header.writeUInt32LE(payload.length,16);header.writeUInt32LE(2,20);createHash('sha256').update(metadata).update(payload).digest().copy(header,32);
const result=Buffer.concat([header,metadata,payload]);
const output=resolve(root,process.argv.slice(2).find(a=>!a.startsWith('--'))??'.codex-attachments/cache/ambulance-service-v1.bin');
mkdirSync(dirname(output),{recursive:true});writeFileSync(output,result);
console.log(JSON.stringify({output,bytes:result.length,sha256:hash(result),spec,axles,doors,vr_cab:VR_CAB.ambulance,pages,texture},null,2));
