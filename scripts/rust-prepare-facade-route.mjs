// Offline source-data pipeline. No browser/game/native runtime bridge.
import * as THREE from 'three';
import Delaunator from 'delaunator';
import Constrainautor from '@kninnug/constrainautor';
import proj4 from 'proj4';
import ts from 'typescript';
import {readFileSync,writeFileSync,mkdirSync,statSync} from 'node:fs';
import {resolve,dirname,extname,relative} from 'node:path';
import {fileURLToPath} from 'node:url';
import {gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {prepareSourceTin,LIMITS as TIN_LIMITS} from './rust-facade-source-tin.mjs';
const root=fileURLToPath(new URL('../',import.meta.url)),args=process.argv.slice(2);
const values=k=>args.flatMap((x,i)=>x===k?[args[i+1]]:x.startsWith(k+'=')?[x.slice(k.length+1)]:[]),one=(k,d)=>values(k)[0]??d;
const data=resolve(one('--data',resolve(root,'public/data/ujezd_now'))),out=resolve(one('--out',resolve(root,'.codex-attachments/cache/facade-route')));
const points=values('--point').map(s=>s.split(',').map(Number));if(!points.length)points.push([1,-181.12]);
const reach=Number(one('--reach','84'));if(!(reach>0&&reach<=250)||points.some(p=>p.length!==2||!p.every(Number.isFinite)))throw Error('invalid route points/reach');
const hash=b=>createHash('sha256').update(b).digest('hex'),sources={};let inputs={};
function source(p){const b=readFileSync(resolve(root,p));sources[relative(root,resolve(root,p)).replaceAll('\\','/')]=hash(b);return b.toString('utf8');}
function input(p,limit=Infinity){const path=resolve(data,p);if(statSync(path).size>limit)throw Error('source input byte budget: '+p);const b=readFileSync(path);if(b.length>limit)throw Error('source input byte budget: '+p);inputs[p]=hash(b);return b;}
const modules=new Map(),external={'three':THREE,'proj4':proj4,'delaunator':Delaunator,'@kninnug/constrainautor':Constrainautor};
function load(path){
 const full=resolve(root,path);if(modules.has(full))return modules.get(full).exports;
 const module={exports:{}};modules.set(full,module);
 if(extname(full)==='.json'){module.exports=JSON.parse(source(full));return module.exports;}
 const code=ts.transpileModule(source(full).replaceAll('import.meta.env.BASE_URL',"''"),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.CommonJS,esModuleInterop:true}}).outputText;
 new Function('require','module','exports',code)(p=>{if(p in external)return external[p];if(!p.startsWith('.'))throw Error('unapproved source dependency '+p);return load(resolve(dirname(full),p));},module,module.exports);
 return module.exports;
}
const fac=load('src/facades.ts'),terrain=load('src/terrain.ts'),walls=load('src/map/streetFacade.ts'),sky=load('src/map/skyView.ts');
const deps={THREE,...fac,...terrain,...load('src/map/roofDetails.ts'),...load('src/map/iprRoofs.ts'),...load('src/map/roofClutter.ts'),...load('src/map/roofEdges.ts'),...load('src/map/crownRoofs.ts'),packStreetWalls:walls.packStreetWalls};
sources['scripts/rust-prepare-facade-route.mjs']=hash(readFileSync(fileURLToPath(import.meta.url)));
const worker=source('src/tileWorker.ts'),ast=ts.createSourceFile('tileWorker.ts',worker,ts.ScriptTarget.Latest,true);
const select=new Set(['styles','styleAt','detailArrays','joinDetails','appendTo','groundAt','inPolygon','MEASURED_WALL','ROOF_WINDOW','CHIMNEY','METAL','insertAt','ROOF_TILES','PINK_FLAT','ipr']);
let selected=ast.statements.filter(n=>select.has(n.name?.getText(ast))||(ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>select.has(d.name.getText(ast))))).map(n=>n.getText(ast)).join('\n');
// Observation only: retain the source's original triangle identity after splitting.
const needle='  paintWalls(pos, col, facade, base,';if(selected.split(needle).length!==2)throw Error('source parent observer anchor changed');
selected=selected.replace(needle,'  observeParents(kept, own);\n'+needle);
// Actual source ground wrappers, including the same prepared TIN worker input.
Object.assign(deps,load('src/roadProfiles.ts'),load('src/roadSurfaces.ts'),load('src/kerbDrop.ts'),load('src/map/bridgeWalk.ts'),load('src/magistrala.ts'));
const tin=load('src/tin.ts');deps.tinSampler=tin.tinSampler;
source('scripts/rust-facade-source-tin.mjs');source('package-lock.json');
const dependencies={three:THREE.REVISION};
for(const name of ['delaunator','@kninnug/constrainautor']){
 const path=fileURLToPath(import.meta.resolve(name)),bytes=readFileSync(path);sources[`npm/${name}`]=hash(bytes);
 let dir=dirname(path),pkg;for(let i=0;i<3;i++,dir=dirname(dir)){try{const p=JSON.parse(readFileSync(resolve(dir,'package.json')));if(p.name===name){pkg=p;break;}}catch{}}
 if(!pkg)throw Error('source TIN dependency provenance missing: '+name);dependencies[name]={version:pkg.version,sha256:hash(bytes)};
}
let parents;
deps.observeParents=(p,own)=>{parents=Uint32Array.from(p.slice(0,own));};
const code=ts.transpileModule(selected,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const ipr=new Function(...Object.keys(deps),code+';return ipr;')(...Object.values(deps));
const indexBytes=input('index.json'),index=JSON.parse(indexBytes),tiles=values('--tile').length?values('--tile'):['2_1'];
const budget=Number(one('--budget-mib','16'))*1024*1024,groupCap=Number(one('--groups','24'));
if(!Number.isSafeInteger(budget)||budget<1024||budget>60*1024*1024||!Number.isSafeInteger(groupCap)||groupCap<1||groupCap>4096)throw Error('cache budget/group limit');
const fields=['position','normal','color','facade','sky','detail','footShade','steps','plateMounts','plaqueMounts','doorPlates','boards'];
for(const key of tiles){
 if(!/^\d+_\d+$/.test(key))throw Error('invalid tile key');inputs={'index.json':hash(indexBytes)};
 const meta=JSON.parse(input(`tiles/${key}.json`)),raw=gunzipSync(input(`tiles/${key}.ipr.bin.gz`)),height=gunzipSync(input(`tiles/${key}.height.bin.gz`));
 const ab=b=>b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),ground={hm:terrain.decodeHeights(ab(height),index.terrain.n,index.iprRef??0,index.terrain.unit??.1),labels:terrain.pointLabels(ab(height),index.terrain.n),box:meta.box,n:index.terrain.n,step:index.terrain.step,unit:index.terrain.unit??.1,ref:index.iprRef??0,terraces:meta.terraces,stepLines:meta.stepLines};
 let tinReport=null;
 if(index.tin?.tiles?.includes(key)){
  if(index.tin.format!==tin.TIN_FORMAT)throw Error('required source TIN manifest format is unsupported');
  const prepared=prepareSourceTin(input(`tiles/${key}.tin.bin.gz`,TIN_LIMITS.encoded),meta.box,tin);ground.tin=prepared.mesh;tinReport=prepared.report;
 }
 const shapes=[];
 for(const [i,j]of index.tiles){if(Math.abs(i-meta.i)>1||Math.abs(j-meta.j)>1)continue;const m=i===meta.i&&j===meta.j?meta:JSON.parse(input(`tiles/${i}_${j}.json`));for(const b of m.buildings)if((b.minh??0)<3)shapes.push({rings:b.rings,h:b.h});}
 const footprints=meta.buildings.filter(b=>(b.minh??0)<3&&!b.part).map(b=>({rings:b.rings,h:b.h}));
 const built=ipr({buffer:ab(raw),box:meta.box,absolute:index.iprRef!=null,ground,bbox:index.bbox_wgs84,hide:[],clutter:false,footprints});
 const skyValues=sky.skyView({box:meta.box,ground,shapes,meshes:[built]}).walls[0];
 const groups=[];for(let k=0;k<built.streetWalls.length;){const n=built.streetWalls[k++],tris=built.streetWalls.slice(k,k+n);k+=n;const pp=Array.from(new Set(Array.from(tris,t=>parents[t]))).sort((a,b)=>a-b);if(pp.some(x=>x===undefined))throw Error('source parent mapping');
  let x0=Infinity,y0=Infinity,x1=-Infinity,y1=-Infinity;for(const t of tris)for(let v=0;v<3;v++){const p=(t*3+v)*3,x=built.position[p],y=-built.position[p+2];x0=Math.min(x0,x);x1=Math.max(x1,x);y0=Math.min(y0,y);y1=Math.max(y1,y);}
  const distance=Math.min(...points.map(([x,y])=>Math.hypot(Math.max(x0-x,0,x-x1),Math.max(y0-y,0,y-y1))));
  groups.push({parents:pp,distance,tris,near:distance<=reach});
 }
 // A split triangle can also have a blank/unpacked piece. Such a parent must
 // remain wholly coarse, even if another piece belongs to a detailed group.
 const expected=new Map(),covered=new Map(),seenTriangles=new Set();
 for(const p of parents)expected.set(p,(expected.get(p)??0)+1);
 for(const g of groups)for(const t of g.tris){if(seenTriangles.has(t))throw Error('duplicate source wall triangle');seenTriangles.add(t);const p=parents[t];covered.set(p,(covered.get(p)??0)+1);}
 for(const g of groups)if(g.parents.some(p=>expected.get(p)!==covered.get(p)))g.near=false;
 // Connected components share original triangles: never replace only half a split parent.
 const sets=groups.map((_,i)=>i),find=i=>sets[i]===i?i:(sets[i]=find(sets[i])),owner=new Map();
 groups.forEach((g,i)=>g.parents.forEach(p=>{if(owner.has(p))sets[find(i)]=find(owner.get(p));else owner.set(p,i);}));
 const clusters=new Map();groups.forEach((g,i)=>{const k=find(i);if(!clusters.has(k))clusters.set(k,[]);clusters.get(k).push(g);});
 const chunks=[];let payloadBytes=0,selectedGroups=0;
 for(const cluster of [...clusters.values()].sort((a,b)=>Math.min(...a.map(g=>g.distance))-Math.min(...b.map(g=>g.distance)))){
  if(cluster.some(g=>!g.near)||selectedGroups+cluster.length>groupCap)continue;
  for(const g of cluster)g.geometry=walls.buildStreetWall(built,skyValues,g.tris);
  if(cluster.some(g=>!g.geometry))continue;
  const pp=Uint32Array.from([...new Set(cluster.flatMap(g=>g.parents))].sort((a,b)=>a-b));
  const arrays=fields.map(f=>{const a=new Float32Array(cluster.reduce((n,g)=>n+g.geometry[f].length,0));let o=0,vertices=0;for(const g of cluster){a.set(g.geometry[f],o);if(f==='boards'){for(let b=o;b<o+g.geometry[f].length;){const n=a[b+3];for(let r=0;r<n;r++)a[b+4+r*2]+=vertices;b+=4+n*2;}}o+=g.geometry[f].length;vertices+=g.geometry.position.length/3;}return a;});
  const bytes=64+pp.byteLength+arrays.reduce((n,a)=>n+a.byteLength,0);if(payloadBytes+bytes>budget||selectedGroups+cluster.length>groupCap)continue;
  const header=Buffer.alloc(64);header.writeUInt32LE(pp.length,0);arrays.forEach((a,i)=>header.writeUInt32LE(a.length,4+i*4));
  chunks.push(header,Buffer.from(pp.buffer),...arrays.map(a=>Buffer.from(a.buffer)));payloadBytes+=bytes;selectedGroups+=cluster.length;
 }
 const provenance={version:1,area:index.area,built:index.built,size:index.size,origin:index.origin,bbox:index.bbox_wgs84,reference:index.iprRef??180,tile:[meta.i,meta.j],box:meta.box,ipr_sha256:hash(raw),ipr_triangles:raw.readUInt32LE(0),source_hashes:sources,input_hashes:inputs,node:process.versions,profile:{route_points:points,reach,budget,group_cap:groupCap,clutter:false,hide:[],mapped_frontages:false,ground:tinReport?'actual source TIN over labelled height/terraces/steps; optional road/ramp/kerb layers absent from input':'actual source labelled height/terraces/steps; optional road/ramp/kerb layers absent from input; no TIN',tin:tinReport,dependencies,sky:'actual skyView lattice terrain plus 3x3 neighboring source building outlines'},groups:chunks.length/14,selected_source_groups:selectedGroups};
 provenance.groups=chunks.length/14;
 const metadata=Buffer.from(JSON.stringify(provenance));if(metadata.length>65536)throw Error('metadata cap');
 const prefix=Buffer.alloc(64);prefix.write('SOPFACA1');prefix.writeUInt32LE(1,8);prefix.writeUInt32LE(metadata.length,12);prefix.writeUInt32LE(provenance.groups,16);prefix.writeUInt32LE(provenance.ipr_triangles,20);
 const body=Buffer.concat([metadata,Buffer.alloc((4-metadata.length%4)%4),...chunks]);prefix.writeUInt32LE(body.length,24);Buffer.from(hash(body),'hex').copy(prefix,32);
 mkdirSync(resolve(out,'tiles'),{recursive:true});writeFileSync(resolve(out,`tiles/${key}.facades.bin`),Buffer.concat([prefix,body]));
 console.log(JSON.stringify({tile:key,groups:provenance.groups,source_groups:selectedGroups,bytes:64+body.length,ipr_triangles:provenance.ipr_triangles,path:resolve(out,`tiles/${key}.facades.bin`)}));
}
