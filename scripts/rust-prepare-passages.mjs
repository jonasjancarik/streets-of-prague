// Production source-asset preparation. Runs the actual authored passage code;
// observes f64 edits/lining before display conversion, never a game or renderer.
import * as THREE from 'three';
import * as polyclip from 'polyclip-ts';
import Delaunator from 'delaunator';
import Constrainautor from '@kninnug/constrainautor';
import proj4 from 'proj4';
import ts from 'typescript';
import {readFileSync,writeFileSync,mkdirSync,statSync} from 'node:fs';
import {resolve,dirname,extname,relative} from 'node:path';
import {fileURLToPath} from 'node:url';
import {gzipSync,gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {prepareSourceTin,LIMITS as TIN_LIMITS} from './rust-facade-source-tin.mjs';
import {sourceKerbProducer} from './rust-source-passage-kerbs.mjs';
const root=fileURLToPath(new URL('../',import.meta.url)),args=process.argv.slice(2);
const values=k=>args.flatMap((x,i)=>x===k?[args[i+1]]:x.startsWith(k+'=')?[x.slice(k.length+1)]:[]),one=(k,d)=>values(k)[0]??d;
const data=resolve(one('--data',resolve(root,'public/data/praha_now'))),out=resolve(one('--out',resolve(root,'.codex-attachments/cache/passages')));
const hash=b=>createHash('sha256').update(b).digest('hex'),sources={},modules=new Map();let inputs={};
function source(path){const b=readFileSync(path);sources[relative(root,path).replaceAll('\\','/')]=hash(b);return b.toString('utf8');}
function input(path,limit=64*1024*1024){const p=resolve(data,path);if(statSync(p).size>limit)throw Error('passage input byte bound: '+path);const b=readFileSync(p);inputs[path]=hash(b);return b;}
let edits,lining;
function load(path){
 const full=resolve(root,path);if(modules.has(full))return modules.get(full).exports;
 const module={exports:{}};modules.set(full,module);
 if(extname(full)==='.json'){module.exports=JSON.parse(source(full));return module.exports;}
 let src=source(full).replaceAll('\r\n','\n').replaceAll('import.meta.env.BASE_URL',"''");
 if(full.endsWith('passageOpenings.ts')){const anchor='  const offsets = new Uint32Array(count + 1);';if(src.split(anchor).length!==2)throw Error('Source passage edit observer anchor');src=src.replace(anchor,'  observePassageEdits(edits);\n'+anchor);}
 if(full.endsWith('passageLining.ts')){const anchor='  return {\n    position: Float32Array.from(pos),';if(src.split(anchor).length!==2)throw Error('Source lining observer anchor');src=src.replace(anchor,'  observePassageLining({position:pos,color:colors,uv,finish,portalPosition,portalColor});\n'+anchor);}
 const code=ts.transpileModule(src,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.CommonJS,esModuleInterop:true}}).outputText;
 const externals={'three':THREE,'polyclip-ts':polyclip,'delaunator':Delaunator,'@kninnug/constrainautor':Constrainautor,'proj4':proj4};
 new Function('require','module','exports','observePassageEdits','observePassageLining',code)(p=>{if(p in externals)return externals[p];if(!p.startsWith('.'))throw Error('unsupported passage source dependency '+p);return load(resolve(dirname(full),p));},module,module.exports,e=>{edits=e;},l=>{lining=l;});
 return module.exports;
}
const terrain=load('src/terrain.ts'),tin=load('src/tin.ts'),opening=load('src/map/passageOpenings.ts'),liner=load('src/map/passageLining.ts');
const groundDeps={...terrain,...load('src/roadProfiles.ts'),...load('src/roadSurfaces.ts'),...load('src/kerbDrop.ts'),...load('src/map/bridgeWalk.ts'),...load('src/magistrala.ts'),tinSampler:tin.tinSampler};
const worker=source(resolve(root,'src/tileWorker.ts')),ast=ts.createSourceFile('tileWorker.ts',worker,ts.ScriptTarget.Latest,true),groundFunction=ast.statements.find(n=>n.name?.getText(ast)==='groundAt');
if(!groundFunction)throw Error('actual Source ground consumer absent');
const groundCode=ts.transpileModule(groundFunction.getText(ast),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const groundAt=new Function(...Object.keys(groundDeps),groundCode+';return groundAt;')(...Object.values(groundDeps));
sources['scripts/rust-prepare-passages.mjs']=hash(readFileSync(fileURLToPath(import.meta.url)));source(resolve(root,'scripts/rust-facade-source-tin.mjs'));source(resolve(root,'scripts/rust-source-passage-kerbs.mjs'));source(resolve(root,'package-lock.json'));
const indexBytes=input('index.json'),index=JSON.parse(indexBytes),available=new Set(index.tiles.map(([i,j])=>`${i}_${j}`));
const keys=values('--tile');if(!keys.length&&!args.includes('--all'))throw Error('supply --tile I_J (repeatable) or --all');
const tiles=keys.length?keys:[...available];const ab=b=>b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength);
const kerbProducer=sourceKerbProducer(root,source);
try{for(const key of tiles){
 if(!/^\d+_\d+$/.test(key)||!available.has(key))throw Error('unknown passage tile '+key);
 inputs={'index.json':hash(indexBytes)};edits=undefined;lining=undefined;
 const meta=JSON.parse(input(`tiles/${key}.json`));if(!meta.passages?.length)continue;
 if(meta.passages.length>4096||meta.passages.reduce((n,p)=>n+p.pts.length,0)>131072)throw Error('passage path count bound');
 const groundCache=new Map(),samples=new Map(),kerbs=new Map(),metas=new Map([[key,meta]]);
 function height(x,y){
  if(![x,y].every(Number.isFinite))throw Error('nonfinite actual passage support');
  const i=Math.floor((x+index.origin[0])/index.tile),j=Math.floor((y+index.origin[1])/index.tile),k=`${i}_${j}`;
  if(!available.has(k))throw Error('required neighboring passage ground unavailable: '+k);
  if(Math.abs(i-meta.i)>1||Math.abs(j-meta.j)>1)throw Error('passage support beyond actual 3x3 bound');
  let at=groundCache.get(k);if(!at){
   if(!kerbs.has(k)){const e=new Error("actual neighboring kerb preparation required");e.kerbKey=k;throw e;}
   const m=metas.get(k),hb=gunzipSync(input(`tiles/${k}.height.bin.gz`)),g={hm:terrain.decodeHeights(ab(hb),index.terrain.n,index.iprRef??0,index.terrain.unit??.1),labels:terrain.pointLabels(ab(hb),index.terrain.n),box:m.box,n:index.terrain.n,step:index.terrain.step,unit:index.terrain.unit??.1,ref:index.iprRef??0,terraces:m.terraces,stepLines:m.stepLines,kerbs:kerbs.get(k)};
   if(index.tin?.tiles?.includes(k))g.tin=prepareSourceTin(input(`tiles/${k}.tin.bin.gz`,TIN_LIMITS.encoded),m.box,tin).mesh;
   at=groundAt(g);groundCache.set(k,at);
  }
  const h=at(x,y);if(!Number.isFinite(h))throw Error('actual passage support unavailable');samples.set(`${x}/${y}`,[x,y,h]);if(samples.size>65536)throw Error('passage support work bound');return h;
 }
 const houses=meta.buildings.filter(b=>!(b.minh>=3)&&b.h>=3.25);let paths,sections;
 if(!meta.ipr)throw Error('Source OSM-only passage geometry requires its own prepared producer');
 const raw=gunzipSync(input(`tiles/${key}.ipr.bin.gz`)),n=raw.readUInt32LE(0);if(n!==meta.ipr.triangles||n>262144)throw Error('actual passage IPR count bound');
 const position=new Float64Array(n*9),normal=new Float64Array(n*9),color=new Float32Array(n*9),facade=new Float32Array(n*12),colourAt=(8+n*18+3)&~3;
 for(let t=0;t<n;t++){
  const points=[0,1,2].map(v=>{const p=8+t*18+v*6;return new THREE.Vector3(meta.box[0]+raw.readInt16LE(p)/100,raw.readInt16LE(p+2)/100,-meta.box[1]-raw.readInt16LE(p+4)/100);});
  const norm=points[1].clone().sub(points[0]).cross(points[2].clone().sub(points[0])).normalize();
  for(let v=0;v<3;v++){position.set(points[v].toArray(),t*9+v*3);normal.set(norm.toArray(),t*9+v*3);color.set([0,1,2].map(k=>raw[colourAt+t*3+k]/255),t*9+v*3);}
 }
 let completed=false;for(let attempt=0;attempt<=9;attempt++){
  try{edits=lining=undefined;paths=opening.reachPassages(meta.passages,houses,meta.box);sections=opening.passageSections(paths,height);if(sections.length>16384)throw Error('actual passage section bound');
   const opened=opening.openPassages({position,normal,color,facade},paths,height);liner.passageLining(paths,houses,meta.box,height,[],opened.facades);completed=true;break;
  }catch(e){if(!e.kerbKey||kerbs.size===9)throw e;const k=e.kerbKey;if(!metas.has(k))metas.set(k,JSON.parse(input('tiles/'+k+'.json')));kerbs.set(k,await kerbProducer.prepare(metas.get(k)));}
 }if(!completed)throw Error('actual passage dependency preparation did not settle');
 const changes=[...(edits??[])].map(([parent,vertices])=>({parent,vertices}));
 const source_digest=hash(Buffer.from(JSON.stringify(Object.entries(sources).sort(([a],[b])=>a.localeCompare(b)))));
 if(args.includes('--write-descriptor')){mkdirSync(resolve(root,'rust/crates/sop-world/src/passages'),{recursive:true});writeFileSync(resolve(root,'rust/crates/sop-world/src/passages/descriptor.rs'),'// Actual Source passage preparation functions/dependencies.\npub const SOURCE_DIGEST: &str = '+JSON.stringify(source_digest)+';\n');}
 const doc={source_digest,format:'source_passages_v1',tile:[meta.i,meta.j],box:meta.box,index_sha256:hash(indexBytes),source_hashes:sources,input_hashes:inputs,ipr_triangles:n,raw_passages:meta.passages,open_passages:paths,sections,edits:changes,ground_samples:[...samples.values()],lining:lining??null,profile:{ground:'actual Source TIN/labelled heights and exact Source kerb caller/CPU Canvas per required home/neighbor; optional road-profile/road-surface absent and runtime verifies same support',parent_identity:'original IPR triangle; f64 point and barycentric weights before display conversion',geometry:'actual Source reachPassages/openPassages/passageLining',render_and_physics_atomic:true}};
 const encoded=Buffer.from(JSON.stringify(doc)),compressed=gzipSync(encoded,{level:9});if(encoded.length>32*1024*1024||compressed.length>4*1024*1024)throw Error('prepared passage bank byte bound');
 mkdirSync(resolve(out,'tiles'),{recursive:true});const path=resolve(out,`tiles/${key}.passages.json.gz`);writeFileSync(path,compressed);
 console.log(JSON.stringify({tile:key,paths:paths.length,sections:sections.length,parents:changes.length,cut_triangles:changes.reduce((n,e)=>n+e.vertices.length/3,0),lining_triangles:(lining?.position.length??0)/9,portal_triangles:(lining?.portalPosition.length??0)/9,support_samples:samples.size,neighbor_ground_tiles:groundCache.size,encoded:compressed.length,decoded:encoded.length,sha256:hash(compressed),path}));
}

}finally{await kerbProducer.close();}
