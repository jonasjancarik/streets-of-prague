// Original car.ts requestStreetForm for Source near road and patrol replacements.
// Run with node scripts/rust-generate-street-forms.mjs from the repository.
// Add --extra to build only the four later civilian shells, leaving the
// separately pinned road, foreground hatch and patrol inputs untouched. Add --old for
// the second bodies some hatches and estates wear (vima_old.py, avanta_old.py).
import assert from 'node:assert/strict';
import {registerHooks} from 'node:module';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
import ts from 'typescript';
import {sourcePath} from './source-public.mjs';
import {fileURLToPath} from 'node:url';

const root=new URL('../',import.meta.url),read=n=>readFileSync(new URL(n,root));
const hash=b=>createHash('sha256').update(b).digest('hex');
registerHooks({load(url,ctx,next){
  if(!url.endsWith('.ts'))return next(url,ctx);
  let source=readFileSync(new URL(url),'utf8').replaceAll('import.meta.env','({})');
  if(url.endsWith('/car.ts'))source+='\nexport {bodyGeometry};';
  return {format:'module',shortCircuit:true,source:ts.transpileModule(source,{
    compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}
  }).outputText};
}});
globalThis.location??={search:''};
globalThis.self??=globalThis;
globalThis.localStorage??={getItem:()=>null,setItem:()=>{}};
globalThis.ProgressEvent??=class extends Event{constructor(t,i){super(t);Object.assign(this,i);}};
const THREE=await import('three');
const {GLTFLoader}=await import('three/examples/jsm/loaders/GLTFLoader.js');
const {MeshoptDecoder}=await import('three/examples/jsm/libs/meshopt_decoder.module.js');
const {bodyGeometry,loadCars}=await import('../src/car.ts');
const cars=read('public/e0af0444/cars.glb');
await loadCars('data:model/gltf-binary;base64,'+cars.toString('base64'));
const loader=new GLTFLoader().setMeshoptDecoder(MeshoptDecoder);
async function scene(bytes){
  const {scene}=await loader.parseAsync(bytes.buffer.slice(bytes.byteOffset,bytes.byteOffset+bytes.byteLength),'');
  scene.updateMatrixWorld(true);
  return scene;
}
const base=await scene(cars);
const files=['src/car.ts','src/streetWheels.ts','src/passengerCabin.ts','src/registrationPlates.ts','src/sedanFinish.ts'];
const report={};
const extra=process.argv.includes('--extra'),old=process.argv.includes('--old');
const catalogues=old ? [['old',['hatch','estate']]] : extra ? [['extra',['mini','mpv','smallvan','classic']]]
  : [['road',['hatch','suv','van','estate','taxi','pickup']],['patrol',['police','police_city']],['distant',['police','police_city']]];
if(extra)files.push('src/cabinGeometry.ts');
for(const [id,types] of catalogues){
  const payloads=[],bodies=[],inputs=[...files],far=id==='distant',patrol=far||id==='patrol';
  let offset=0;
  for(const type of types){
    const path='public/'+sourcePath(fileURLToPath(new URL('public/',root)),type+(old?'_old':'')+'-street.glb'),form=far?base:await scene(read(path));
    if(!far)inputs.push(path);
    const shell=form.getObjectByName(type),trim=form.getObjectByName(type+'_street_trim');
    assert(shell&&trim);
    const lens=far?undefined:trim.userData.headlamp;
    if(!far)assert(lens.length===3&&lens.every(Number.isFinite));
    const node=base.getObjectByName(type);
    for(const box of patrol?[undefined,'ram']:[undefined]){
      const g=far?bodyGeometry(type,box):bodyGeometry(type,box,true,{shell,trim});
      const attrs=['position','normal','color','hinge','painted'].map(n=>g.getAttribute(n));
      const n=attrs[0].count;
      assert(n<=131072&&g.index.count<=524288&&attrs.every(a=>a.count===n));
      const vertices=Buffer.alloc(n*52),indices=Buffer.alloc(g.index.count*4);
      let k=0;
      for(let i=0;i<n;i++)for(const a of attrs)for(let c=0;c<a.itemSize;c++){
        const x=a.array[i*a.itemSize+c];
        assert(Number.isFinite(x));
        vertices.writeFloatLE(x,k);k+=4;
      }
      assert.equal(k,vertices.length);
      for(let i=0;i<g.index.count;i++){
        const j=g.index.getX(i);assert(j<n);indices.writeUInt32LE(j,i*4);
      }
      g.computeBoundingBox();
      const groups=g.groups.map(({start,count,materialIndex:material})=>({start,count,material}));
      if(far){assert(!groups.length);groups.push({start:0,count:g.index.count,material:0});}
      console.log(id,type,box,n,groups.map(g=>g.count));
      bodies.push({class:patrol?'police':type,key:patrol?type+(box?'_ram':''):undefined,
        vertex_offset:offset,vertex_count:n,index_offset:offset+vertices.length,index_count:g.index.count,
        groups,headlamp:lens,wheel_mounts:node.userData.wheelMounts,cabin_layout:node.userData.cabinLayout,
        bounds:[g.boundingBox.min.toArray(),g.boundingBox.max.toArray()]});
      payloads.push(vertices,indices);offset+=vertices.length+indices.length;
      g.dispose();
    }
  }
  const payload=Buffer.concat(payloads);
  const metadata={format:'sop-street-forms-v1',source_stage:far?'carGeometry-distant':'requestStreetForm-'+id,three_revision:THREE.REVISION,
    cars_sha256:hash(cars),source_hashes:Object.fromEntries(inputs.map(f=>[f,hash(f.endsWith(".ts")?read(f).toString().replaceAll("\r\n","\n"):read(f))])),
    generator_sha256:hash(readFileSync(new URL(import.meta.url),'utf8').replaceAll('\r\n','\n')),payload_sha256:hash(payload),bodies};
  const json=Buffer.from(JSON.stringify(metadata)),header=Buffer.alloc(64);
  header.write('SOPFORM1');header.writeUInt32LE(1,8);header.writeUInt32LE(json.length,12);
  header.writeUInt32LE(payload.length,16);header.writeUInt32LE(bodies.length,20);
  createHash('sha256').update(json).update(payload).digest().copy(header,32);
  const raw=Buffer.concat([header,json,payload]);
  assert(raw.length<=16*1024*1024&&json.length<=256*1024);
  report[id]={bytes:raw.length,sha256:hash(raw),sources:metadata.source_hashes};
  writeFileSync(new URL('rust/assets/street-'+id+'-v1.bin.gz',root),gzipSync(raw,{level:9}));
}
const reportName=old?'street-old-v1.json':extra?'street-extra-v1.json':'street-forms-v1.json';
writeFileSync(new URL('rust/assets/'+reportName,root),JSON.stringify(report,null,2)+'\n');
