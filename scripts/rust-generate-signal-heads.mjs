// Actual Source signal geometry/materials/typed-array optics. CPU only: no DOM,
// browser, renderer, placement/height provider, fetch or phase simulation.
import assert from 'node:assert/strict';
import {registerHooks} from 'node:module';
import {readFileSync,writeFileSync,existsSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {dirname,resolve} from 'node:path';
import {fileURLToPath,pathToFileURL} from 'node:url';
import ts from 'typescript';
import {gzipSync} from 'node:zlib';
import * as THREE from 'three';
import {mergeGeometries} from 'three/examples/jsm/utils/BufferGeometryUtils.js';
const root=resolve(import.meta.dirname,'..'),sha=b=>createHash('sha256').update(b).digest('hex');
const textHash=p=>sha(readFileSync(p,'utf8').replaceAll('\r\n','\n'));
registerHooks({load(url,context,next){
  if(!url.endsWith('/signalOptics.ts')&&!url.endsWith('/wear.ts'))return next(url,context);
  return{format:'module',shortCircuit:true,source:ts.transpileModule(readFileSync(new URL(url),'utf8'),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText};
}});
const {signalOptics}=await import('../src/signalOptics.ts');
const {worn,POLE_WEAR,GALVANISED}=await import('../src/wear.ts');
export const PARTS=['Pole','OverviewCarHead','OverviewCarLens','OverviewPedHead','OverviewPedLens','StreetCarHead','StreetCarLens','StreetPedHead','StreetPedLens'];
function overview(){
  const source=readFileSync(resolve(root,'src/signals.ts'),'utf8'),ast=ts.createSourceFile('signals.ts',source,ts.ScriptTarget.Latest,true);
  const ctor=ast.statements.find(s=>ts.isClassDeclaration(s)&&s.name?.text==='Signals').members.find(ts.isConstructorDeclaration);
  const variables=new Set(['lit','pole','box','lamp','walkBox']),statements=[];
  for(const s of ctor.body.statements){
    if(ts.isVariableStatement(s)&&s.declarationList.declarations.some(d=>variables.has(d.name.getText(ast))))statements.push(s.getText(ast));
    else if(ts.isExpressionStatement(s)&&/^this\.(?:poles|boxes|lamps|walkBoxes|walkLamps)(?:\.instanceColor)?\s*=/.test(s.getText(ast)))statements.push(s.getText(ast));
    if(s.getText(ast).startsWith('this.walkLamps.instanceColor ='))break;
  }
  assert.equal(statements.length,12,'Source constructor changed; review extraction instead of fabricating geometry');
  const globals=ast.statements.filter(ts.isVariableStatement).flatMap(s=>s.declarationList.declarations)
    .filter(d=>['MAX_HEADS','COLOURS','OFF'].includes(d.name.getText(ast))).map(d=>'const '+d.getText(ast)+';');
  assert.equal(globals.length,3);
  const body=ts.transpileModule(globals.join('\n')+statements.join('\n'),{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText;
  // Source lampLit is installed as a shader hook, never executed by this CPU
  // constructor prefix. Calling it here would be an unsupported GPU operation.
  return new Function('THREE','mergeGeometries','worn','POLE_WEAR','GALVANISED','lampLit',
    body+'; return {pole:this.poles,head:this.boxes,lens:this.lamps,walk:this.walkBoxes,ped:this.walkLamps,on:COLOURS.map(c=>c.toArray()),off:OFF.map(c=>c.toArray())};')
    .call({},THREE,mergeGeometries,worn,POLE_WEAR,GALVANISED,()=>{throw Error('CPU generator cannot compile lampLit');});
}
function material(m,role,atlas=null,hook=null){
  assert(m.isMeshLambertMaterial||m.isMeshBasicMaterial);
  return{role,model:m.isMeshLambertMaterial?'Lambert':'Basic',color:m.color.toArray(),opacity:m.opacity,transparent:m.transparent,
    side:m.side,depth_test:m.depthTest,depth_write:m.depthWrite,tone_mapped:m.toneMapped,wear:m.userData.wear??null,atlas,hook};
}
export function generate(){
  assert.equal(THREE.REVISION,'187','review changed Three geometry implementation');
  const far=overview(),close=signalOptics();
  const geometries=[far.pole.geometry,far.head.geometry,far.lens.geometry,far.walk.geometry,far.ped.geometry,close.head,close.lens,close.walk,close.pedestrian];
  const bindings=[0,1,2,1,3,1,4,1,5],parts=[],vertexBuffers=[],indexBuffers=[];
  let vertices=0,indices=0;
  for(let n=0;n<geometries.length;n++){
    const g=geometries[n],attrs=['position','normal','uv'].map(a=>g.getAttribute(a));
    assert(g.index&&attrs.every(a=>a&&a.count===attrs[0].count));
    assert.deepEqual(attrs.map(a=>a.itemSize),[3,3,2]);
    const vb=Buffer.alloc(attrs[0].count*32),ib=Buffer.alloc(g.index.count*4);
    for(let i=0;i<attrs[0].count;i++){let k=i*32;for(const a of attrs)for(let c=0;c<a.itemSize;c++,k+=4){const value=a.array[i*a.itemSize+c];assert(Number.isFinite(value));vb.writeFloatLE(value,k);}}
    for(let i=0;i<g.index.count;i++){const index=g.index.getX(i);assert(index>=0&&index<attrs[0].count);ib.writeUInt32LE(vertices+index,i*4);}
    g.computeBoundingBox();
    parts.push({name:PARTS[n],vertex_offset:vertices,vertex_count:attrs[0].count,index_offset:indices,index_count:g.index.count,material:bindings[n],
      bounds:[g.boundingBox.min.toArray(),g.boundingBox.max.toArray()],groups:g.groups.map(g=>({start:g.start,count:g.count,material_index:g.materialIndex}))});
    vertices+=attrs[0].count;indices+=g.index.count;vertexBuffers.push(vb);indexBuffers.push(ib);
  }
  assert(vertices<=16384&&indices<=65536);
  const textures=[close.lit.map,close.pedestrians.map];let offset=0;
  const atlases=textures.map((map,n)=>{const a={name:n?'Pedestrian':'Car',offset,width:map.image.width,height:map.image.height,bytes:map.image.data.length,
    color_space:map.colorSpace,mag_filter:map.magFilter,min_filter:map.minFilter,generate_mipmaps:map.generateMipmaps,flip_y:map.flipY,
    wrap_s:map.wrapS,wrap_t:map.wrapT,format:map.format,data_type:map.type,unpack_alignment:map.unpackAlignment,premultiply_alpha:map.premultiplyAlpha};offset+=a.bytes;return a;});
  assert.equal(offset,196608);
  const payload=Buffer.concat([...vertexBuffers,...indexBuffers,...textures.map(m=>Buffer.from(m.image.data))]);
  const paths=['src/signals.ts','src/signalOptics.ts','src/wear.ts','src/lamps.ts'];
  const metadata={format:'sop-signal-heads-v1',three_revision:THREE.REVISION,
    source_hashes:Object.fromEntries(paths.map(p=>[p,textHash(resolve(root,p))])),
    generator_sha256:textHash(fileURLToPath(import.meta.url)),
    three_utils_sha256:textHash(fileURLToPath(import.meta.resolve('three/examples/jsm/utils/BufferGeometryUtils.js'))),
    palette_on:far.on,palette_off:far.off,parts,materials:[material(far.pole.material,'PoleLambert',null,'LampLit'),material(far.head.material,'HeadLambert',null,'LampLit'),
      material(far.lens.material,'CarBasic'),material(far.ped.material,'PedestrianBasic'),material(close.lit,'CarBasic','Car'),material(close.pedestrians,'PedestrianBasic','Pedestrian','PedestrianColumns')],atlases};
  const json=Buffer.from(JSON.stringify(metadata)),header=Buffer.alloc(64);
  assert(json.length<=65536);header.write('SOPSIG01');header.writeUInt32LE(1,8);header.writeUInt32LE(json.length,12);
  header.writeUInt32LE(vertices,16);header.writeUInt32LE(indices,20);header.writeUInt32LE(offset,24);
  createHash('sha256').update(json).update(payload).digest().copy(header,32);
  const bytes=Buffer.concat([header,json,payload]);assert(bytes.length<=2*1024*1024);
  return{bytes,metadata,vertices,indices,sha256:sha(bytes)};
}
if(process.argv[1]&&pathToFileURL(resolve(process.argv[1])).href===import.meta.url){
  assert(process.argv.length===4&&process.argv[2]==='--out','Usage: node scripts/rust-generate-signal-heads.mjs --out NEW_FILE');
  const out=resolve(process.argv[3]),bank=generate();
  const encoded=out.endsWith('.gz')?gzipSync(bank.bytes,{level:9,mtime:0}):bank.bytes;
  const descriptor=out.replace(/\.bin(?:\.gz)?$/,'.json');
  assert(descriptor!==out,'output must end in .bin or .bin.gz');
  assert(!existsSync(out)&&!existsSync(descriptor),'fresh output and descriptor required');
  // Parent must exist; never replace any previous artifact or shared asset.
  writeFileSync(out,encoded,{flag:'wx'});
  writeFileSync(descriptor,JSON.stringify({decoded_bytes:bank.bytes.length,decoded_sha256:bank.sha256,encoded_bytes:encoded.length,encoded_sha256:sha(encoded),...bank.metadata},null,2)+'\n',{flag:'wx'});
  console.log(JSON.stringify({output:out,bytes:bank.bytes.length,encoded_bytes:encoded.length,vertices:bank.vertices,indices:bank.indices,sha256:bank.sha256,parts:bank.metadata.parts,atlases:bank.metadata.atlases},null,2));
}
