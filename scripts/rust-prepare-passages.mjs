// Production source-asset preparation. Runs the actual authored passage code;
// observes f64 edits/lining before display conversion, never a game or renderer.
import {stationAt,isShed} from '../src/map/stationSheds.ts';
import * as THREE from 'three';
import * as polyclip from 'polyclip-ts';
import Delaunator from 'delaunator';
import Constrainautor from '@kninnug/constrainautor';
import proj4 from 'proj4';
import ts from 'typescript';
import {existsSync,readFileSync,writeFileSync,mkdirSync,statSync,statfsSync} from 'node:fs';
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
function source(path){const text=readFileSync(path,'utf8').replaceAll('\r\n','\n');sources[relative(root,path).replaceAll('\\','/')]=hash(Buffer.from(text));return text;}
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
const isolated=(file,name)=>{
 const ast=ts.createSourceFile(file,source(resolve(root,file)),ts.ScriptTarget.Latest,true);
 const code=ast.statements.find(n=>n.name?.getText(ast)===name).getText(ast).replace('export ','');
 return new Function(ts.transpileModule(code,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText+';return '+name)();
};
const groundDeps={withLandings:isolated('src/map/pathBridges.ts','withLandings'),withTramTips:isolated('src/ground.ts','withTramTips'),fittedHeight:load('src/terrain-banks.ts').fittedHeight,...terrain,...load('src/roadProfiles.ts'),...load('src/roadSurfaces.ts'),...load('src/kerbDrop.ts'),...load('src/map/bridgeWalk.ts'),...load('src/magistrala.ts'),tinSampler:tin.tinSampler};
const worker=source(resolve(root,'src/tileWorker.ts')),ast=ts.createSourceFile('tileWorker.ts',worker,ts.ScriptTarget.Latest,true),groundFunction=ast.statements.find(n=>n.name?.getText(ast)==='groundAt');
if(!groundFunction)throw Error('actual Source ground consumer absent');
const groundCode=ts.transpileModule(groundFunction.getText(ast),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const groundAt=new Function(...Object.keys(groundDeps),groundCode+';return groundAt;')(...Object.values(groundDeps));
// Source removes hidden IPR parents before opening walls. Keep an inverse
// index so the reader can still verify every cut against the original mesh.
const transpile=text=>ts.transpileModule(text,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const polygon=ast.statements.find(n=>n.name?.getText(ast)==='inPolygon');
const inPolygon=new Function(transpile(polygon.getText(ast))+';return inPolygon;')();
const stairs=source(resolve(root,'src/map/stationStairwells.ts'));
const pickStairs=stairs.slice(stairs.indexOf('const ways ='),stairs.indexOf('export const STAIRWELL_GLASS'));
const tilesSource=source(resolve(root,'src/tiles.ts'));
const hideSource=tilesSource.slice(tilesSource.indexOf('const hide = marks.flatMap'),tilesSource.indexOf('const givesWay ='));
if(!hideSource.includes('isStationStairwell')||!hideSource.includes('divadlo'))throw Error('Source landmark selection moved');
const hidden=new Function('marks','t','platforms','isShed',transpile(pickStairs.replace('export const','const')+hideSource)+';return hide;');
function visibleParents(raw,n,meta,hide){
 const result=[],material=((8+n*18+3)&~3)+3*n;
 for(let t=0;t<n;t++){
  const at=8+t*18,center=k=>(raw.readInt16LE(at+k)+raw.readInt16LE(at+k+6)+raw.readInt16LE(at+k+12))/300;
  const x=meta.box[0]+center(0),y=meta.box[1]+center(4);
  if(hide.some(rings=>inPolygon(x,y,rings)))continue;
  // Source openPassages stops at parts.extras, before windows and chimneys.
  const m=raw.length>=material+n?raw[material+t]&15:0;
  if(m!==10&&m!==11)result.push(t);
 }
 return result;
}
source(fileURLToPath(import.meta.url));source(resolve(root,'scripts/rust-facade-source-tin.mjs'));source(resolve(root,'scripts/rust-source-passage-kerbs.mjs'));source(resolve(root,'package-lock.json'));
const indexBytes=input('index.json'),index=JSON.parse(indexBytes),available=new Set(index.tiles.map(([i,j])=>`${i}_${j}`));
const customText=source(resolve(root,'src/customLandmark.ts'));
const placementText=customText.slice(customText.indexOf('function placement('),customText.indexOf('// Whether the map'));
const projectModel=new Function('proj4',transpile(placementText)+';return placement')(proj4);
const catalogue=JSON.parse(source(resolve(root,'rust/assets/landmark-sites-e0af0444.json')));
if(JSON.stringify(index.bbox_wgs84)!==JSON.stringify(catalogue.bbox)||JSON.stringify(index.origin)!==JSON.stringify(catalogue.origin)||index.tile!==catalogue.tile)throw Error('passage projection requires matching site catalogue');
const registered=new Map(catalogue.models.map(m=>[m.name,m]));
const floors=new Map();
for(const m of catalogue.models.filter(m=>m.floor)){
 let path='public/'+m.file;
 if(existsSync(resolve(root,'public/e0af0444/'+m.file)))path='public/e0af0444/'+m.file;
 const bytes=readFileSync(resolve(root,path));
 sources[path]=hash(bytes);
 const floor=JSON.parse(bytes.toString('utf8',20,20+bytes.readUInt32LE(12))).nodes[0].extras.walkingFloor;
 const {x,y,turn}=projectModel(m,index),c=Math.cos(turn),s=Math.sin(turn);
 floors.set(m.name,[...floor.pavement,...floor.walls].map(poly=>poly.map(line=>line.map(([u,v])=>[x+c*u-s*v,y+s*u+c*v]))));
}
const survey=JSON.parse(readFileSync(resolve(data,'landmarks.json')));
const marksFor=(key,t)=>[...survey,...catalogue.placed.filter(l=>!survey.some(s=>s.name===l.name))].filter(l=>l.tiles.includes(key)&&(!l.face||hasFace(t.stepLines,l.face)));
const faceText=customText.slice(customText.indexOf('const FACE_'),customText.indexOf('const frontGarden'));
const hasFace=new Function(transpile(faceText.replaceAll('export ',''))+';return hasFace')();
const keys=values('--tile');if(!keys.length&&!args.includes('--all'))throw Error('supply --tile I_J (repeatable) or --all');
const tiles=keys.length?keys:[...available];const ab=b=>b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength);
const kerbProducer=sourceKerbProducer(root,source);
const {buildBuildings}=load('src/map/buildings.ts'),{streetOf}=load('src/map/roofRules.ts');
const {stopLines,shelterOf}=load('src/map/stopShelters.ts'),{landingCanopy}=load('src/map/pathBridges.ts');
const {fitCycleBridge}=load('src/map/rokytkaBridge.ts');
// Only wall crossings are consumed here. Rust remaps the actual native
// geometry (including normals, UVs and facade attributes) during assembly.
function roofHits(meta,marks,hide,bases,sections,paths,height){
 const [x,y,X,Y]=meta.box,size=[X-x,Y-y],origin=[-x,-y],water=meta.areas?.water??[];
 const canopy=marks.some(l=>l.name==='obecni')?'way/482524693':null;
 const buildings=meta.buildings.filter(b=>{
  if(!b.own||meta.ipr&&!b.noIpr||b.id===canopy)return false;
  const r=b.rings[0],mean=i=>r.reduce((n,p)=>n+p[i],0)/r.length;
  return !hide.some(poly=>inPolygon(mean(0),mean(1),poly));
 });
 const stops=stopLines(meta),marked=buildings.some(b=>b.shelter),parts=[];
 let length=0;
 for(const b of buildings){
  if(shelterOf(b,stops,marked))continue;
  const ring=b.rings[0];
  const base=bases.has(b.id)?height(...bases.get(b.id)):Math.min(...ring.map(([u,v])=>height(u,v)));
  const {mesh}=buildBuildings({size,origin,buildings:[{...b,base,street:streetOf(ring,meta.drive??[])}],areas:{water}});
  const a=mesh.geometry.attributes,pos=a.position.array;
  for(let i=1;i<pos.length;i+=3)pos[i]+=base;
  length+=pos.length;
  if(length>9*262144)throw Error('passage roof production triangle bound');
  parts.push(a);
 }
 if(!length||!sections.length)return;
 const channels={};
 for(const k of ['position','normal','color']){
  const values=channels[k]=new Float32Array(length);
  let at=0;for(const a of parts){values.set(a[k].array,at);at+=a[k].array.length;}
 }
 return opening.openPassages({...channels,facade:new Float32Array(length/3*4)},paths,height).facades;
}
const bridges=load('src/map/pathBridges.ts');
const tramAst=ts.createSourceFile('ground.ts',source(resolve(root,'src/ground.ts')),ts.ScriptTarget.Latest,true);
const tramText=tramAst.statements.filter(n=>['along','splitByLevel','splitTrams','segCross','tramTips'].includes(n.name?.text)
 ||ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>d.name.getText(tramAst)==='DECK_FLOAT')).map(n=>n.getText(tramAst)).join('\n');
const {splitTrams,tramTips}=new Function('onPolygons','segDist',transpile(tramText.replaceAll('export ',''))+';return {splitTrams,tramTips}')(load('src/map/geo.ts').onPolygons,load('src/network.ts').segDist);
function deckSupport(k,m,g){
 const structures=m.structures??[];
 const tram=m.deckRails?.length&&structures.some(l=>l.deckSurface?.ballast?.length);
 if(!structures.length||!tram&&(!m.pathBridges?.length||g.underpass))return;
 const encoded=input('tiles/'+k+'.levels.bin'+(index.gzip?'.gz':''));
 const heights=terrain.decodeLevels(ab(index.gzip?gunzipSync(encoded):encoded),g.n,structures.length,g.ref);
 for(const [i,j,z] of m.nativeTerrain?.grids??[])heights[i][j]=z??NaN;
 const fitted=new Map(m.nativeTerrain?.decks??[]);
 const levels=structures.map((s,i)=>{
  const raw=terrain.heightSampler(heights[i],g.box,g.n,g.step);
  const join=g.underpass?.charlesJoin?.level===s.level?groundDeps.charlesDeckRamp(g.underpass,s.level,raw,g.ref):undefined;
  const profile=join??bridges.motolFootbridge(m.pathBridges,s.level);
  const ramps=fitted.get(i)??s.ramps;
  return {...s,height:terrain.withRamps(raw,profile?[...(ramps??[]),profile]:ramps,g.ref)};
 });
 if(m.pathBridges&&!g.underpass)g.landings=bridges.pathLandings(m.pathBridges,levels,m.terraces??[],groundAt(g),g.box,g.ref);
 if(tram){
  const tracks=m.rails.filter(r=>r.kind==='tram').map(r=>r.pts);
  const decks=m.deckRails.filter(r=>levels.some(l=>l.level===r.level));
  g.tramTips=tramTips(groundAt(g),levels,splitTrams(tracks,decks,levels));
 }
}
// Preserve the worker's f64 contact coordinates. Colour and UV become
// Float32Array in passageLining.ts. Only one finish is legal per triangle.
// Keep large pages out of the JSON parser and stream them in source order.
function pack(doc,key){
 const l=doc.lining,samples=doc.ground_samples.length;
 const faces=(l?.position.length??0)/9,portals=(l?.portalPosition.length??0)/9;
 if(faces+portals<=30000&&samples<=65536)return;
 if(!Number.isInteger(faces+portals)||faces+portals>1048576||samples>524288)throw Error('passage stream domain');
 const bytes=Buffer.allocUnsafe(samples*24+(faces+portals)*133);
 let offset=0,runs=0,last=-1,solid=0;
 function number(v,wide){
  if(!Number.isFinite(v)||Math.abs(v)>=1e6)throw Error('invalid passage coordinate');
  offset=wide?bytes.writeDoubleLE(v,offset):bytes.writeFloatLE(v,offset);
 }
 for(const p of doc.ground_samples)for(const v of p)number(v,true);
 function emit(n,pos,color,uv,finish){
  for(let i=0;i<n;i++){
   const k=i*3,code=finish?finish[k]:25;
   if(finish&&(!Number.isInteger(code)||code<0||code>24||code!==finish[k+1]||code!==finish[k+2]))throw Error('passage face finish');
   if(last!==code){runs++;last=code;}
   if(code!==2)solid++;
   bytes[offset++]=code;
   for(let j=0;j<9;j++)number(pos[i*9+j],true);
   for(let j=0;j<9;j++)number(color[i*9+j],false);
   for(let j=0;j<6;j++)number(uv?uv[i*6+j]:0,false);
  }
 }
 if(l){
  emit(faces,l.position,l.color,l.uv,l.finish);
  emit(portals,l.portalPosition,l.portalColor);
 }
 if(offset!==bytes.length)throw Error('passage stream length');
 const encoded=gzipSync(bytes,{level:6});
 if(encoded.length>40*1024*1024)throw Error('passage stream encoded credit '+encoded.length);
 doc.lining=null;doc.ground_samples=[];
 doc.packed={samples,faces,portals,runs,solid,digest:hash(encoded),bytes:encoded.length};
 mkdirSync(resolve(out,'tiles'),{recursive:true});
 writeFileSync(resolve(out,'tiles/'+key+'.passages.bin.gz'),encoded);
}
const hits=new Map();
async function prepare(key,crossingsOnly){

 if(!/^\d+_\d+$/.test(key)||!available.has(key))throw Error('unknown passage tile '+key);
 inputs={'index.json':hash(indexBytes)};edits=undefined;lining=undefined;
 const meta=JSON.parse(input(`tiles/${key}.json`));if(!meta.passages?.length){hits.set(key,null);return;}
 if(meta.passages.length>4096||meta.passages.reduce((n,p)=>n+p.pts.length,0)>131072)throw Error('passage path count bound');
 const samples=new Map(),kerbs=await kerbProducer.prepare(meta);let at;
 function height(x,y){
  if(![x,y].every(Number.isFinite))throw Error('nonfinite actual passage support');
  const k=key;
  if(!at){
   const m=meta,hb=gunzipSync(input(`tiles/${k}.height.bin.gz`)),g={hm:terrain.decodeHeights(ab(hb),index.terrain.n,index.iprRef??0,index.terrain.unit??.1),labels:terrain.pointLabels(ab(hb),index.terrain.n),box:m.box,n:index.terrain.n,step:index.terrain.step,unit:index.terrain.unit??.1,ref:index.iprRef??0,terraces:m.terraces,stepLines:m.stepLines,kerbs};
   if(index.tin?.tiles?.includes(k))g.tin=prepareSourceTin(input(`tiles/${k}.tin.bin.gz`,TIN_LIMITS.encoded),m.box,tin).mesh;
   if(g.tin&&m.nativeTerrain){g.tin.fit=m.nativeTerrain.fit;for(const [i,z] of m.nativeTerrain.repairs)g.tin.height[i]=z;}
   g.underpass=fitCycleBridge(m.structures,m.box)?.walk??(m.structures?.some(s=>s.kind==="bridge")?groundDeps.bridgeWalk(m.walk):undefined);
   g.magistrala=m.magistrala;
   g.roadSurfaces=marksFor(k,m).flatMap(l=>registered.get(l.name)?.grades??[]);
   if(!g.roadSurfaces.length)delete g.roadSurfaces;
   deckSupport(k,m,g);at=groundAt(g);
  }
  const h=at(x,y);if(!Number.isFinite(h))throw Error('actual passage support unavailable');samples.set(`${x}/${y}`,[x,y,h]);if(samples.size>524288)throw Error('passage support work bound');return h;
 }
 input('landmarks.json');
 const marks=marksFor(key,meta);
 if(marks.some(l=>l.name==='prg-terminal-1'))meta.buildings=meta.buildings.filter(b=>!['way/893795901','way/900798517'].includes(b.id));
 const bases=new Map();
 if(meta.pathBridges)meta.buildings=meta.buildings.map(b=>{
  if(b.kind!=='roof'||b.minh||b.h<3.3||b.shelter)return b;
  const at=landingCanopy(b.rings,meta.pathBridges,meta.walk??[]);
  if(!at)return b;
  bases.set(b.id,at);return {...b,minh:b.h-.3};
 });
 const houses=meta.buildings.filter(b=>!(b.minh>=3)&&b.h>=3.25);let paths,sections;
 const raw=meta.ipr?gunzipSync(input("tiles/"+key+".ipr.bin.gz")):null,n=raw?raw.readUInt32LE(0):0;if(n!==(meta.ipr?.triangles??0)||n>262144)throw Error('actual passage IPR count bound');
 const hide=hidden(marks,meta,stationAt(index.area,index.origin,index.tile,key).platforms,isShed);
 const liningMasks=hide.filter(rings=>!marks.some(l=>l.mapPassages&&l.polygons.includes(rings))).concat(marks.flatMap(l=>floors.get(l.name)??[]));
 const parents=raw?visibleParents(raw,n,meta,hide):[],count=parents.length;
 const position=new Float64Array(count*9),normal=new Float64Array(count*9),color=new Float32Array(count*9),facade=new Float32Array(count*12),colourAt=(8+n*18+3)&~3;
 for(const [slot,t] of parents.entries()){
  const points=[0,1,2].map(v=>{const p=8+t*18+v*6;return new THREE.Vector3(meta.box[0]+raw.readInt16LE(p)/100,raw.readInt16LE(p+2)/100,-meta.box[1]-raw.readInt16LE(p+4)/100);});
  const norm=points[1].clone().sub(points[0]).cross(points[2].clone().sub(points[0])).normalize();
  for(let v=0;v<3;v++){position.set(points[v].toArray(),slot*9+v*3);normal.set(norm.toArray(),slot*9+v*3);color.set([0,1,2].map(k=>raw[colourAt+t*3+k]/255),slot*9+v*3);}
 }
 paths=opening.reachPassages(meta.passages,houses,meta.box);sections=opening.passageSections(paths,height);if(sections.length>16384)throw Error('actual passage section bound');
   const opened=opening.openPassages({position,normal,color,facade},paths,height);
   if(!hits.has(key)){
    const saved=edits,roof=roofHits(meta,marks,hide,bases,sections,paths,(x,y)=>{if(!at)height(x,y);return at(x,y)});
    edits=saved;
    hits.set(key,{data:Float32Array.from([...(opened.facades??[]),...(roof??[])]),deps:{...inputs}});
   }
   if(crossingsOnly)return;
   const near=[];
   for(let i=meta.i-1;i<=meta.i+1;i++)for(let j=meta.j-1;j<=meta.j+1;j++){
    const f=hits.get(i+'_'+j);if(!f?.data.length)continue;
    for(const v of f.data)near.push(v);
    Object.assign(inputs,f.deps);
   }
   liner.passageLining(paths,houses,meta.box,height,liningMasks,Float32Array.from(near));
 const changes=[...(edits??[])].map(([slot,vertices])=>({parent:parents[slot],vertices}));
 const source_digest=hash(Buffer.from(JSON.stringify(Object.entries(sources).sort(([a],[b])=>a.localeCompare(b)))));
 if(args.includes('--write-descriptor')){mkdirSync(resolve(root,'rust/crates/sop-world/src/passages'),{recursive:true});writeFileSync(resolve(root,'rust/crates/sop-world/src/passages/streamed.rs'),'// Actual Source passage preparation functions/dependencies.\npub const UPSTREAM_DIGEST: &str = '+JSON.stringify(source_digest)+';\n');}
 const doc={source_digest,format:'source_passages_v5',tile:[meta.i,meta.j],box:meta.box,index_sha256:hash(indexBytes),source_hashes:sources,input_hashes:inputs,ipr_triangles:n,raw_passages:meta.passages,open_passages:paths,sections,edits:changes,ground_samples:[...samples.values()],lining:lining??null,profile:{ground:'actual Source TIN/labelled heights and exact Source kerb caller/CPU Canvas on the tile worker home grid; optional road-profile/road-surface absent and runtime verifies same support',parent_identity:'original IPR triangle; f64 point and barycentric weights before display conversion',geometry:'actual Source reachPassages/openPassages/passageLining',render_and_physics_atomic:true}};
 pack(doc,key);
 const encoded=Buffer.from(JSON.stringify(doc)),compressed=gzipSync(encoded,{level:9});if(encoded.length>16*1024*1024||compressed.length>4*1024*1024)throw Error('prepared passage bank byte bound: '+encoded.length+' bytes, '+compressed.length+' compressed, '+(lining?.position.length??0)/9+' triangles');
 mkdirSync(resolve(out,'tiles'),{recursive:true});const path=resolve(out,`tiles/${key}.passages.json.gz`);writeFileSync(path,compressed);
 console.log(JSON.stringify({tile:key,packed:doc.packed,paths:paths.length,sections:sections.length,parents:changes.length,cut_triangles:changes.reduce((n,e)=>n+e.vertices.length/3,0),lining_triangles:(lining?.position.length??0)/9,portal_triangles:(lining?.portalPosition.length??0)/9,support_samples:samples.size,worker_ground_tiles:at?1:0,encoded:compressed.length,decoded:encoded.length,sha256:hash(compressed),path}));
}

try{for(const key of tiles){
 const disk=statfsSync(data);if(disk.bavail*disk.bsize<26*1024**3)throw Error('passage production disk guard');
 try{
  if(!/^\d+_\d+$/.test(key)||!available.has(key))throw Error('unknown passage tile '+key);
  if(!JSON.parse(readFileSync(resolve(data,'tiles/'+key+'.json'))).passages?.length)continue;
  const [x,y]=key.split('_').map(Number);
  for(let i=x-1;i<=x+1;i++)for(let j=y-1;j<=y+1;j++){
   const k=i+'_'+j;
   if(k!==key&&available.has(k)&&!hits.has(k))await prepare(k,true);
  }
  await prepare(key,false);
 }catch(e){if(!args.includes('--all'))throw e;console.error(key,e.message);process.exitCode=1;}
}}finally{await kerbProducer.close();}
