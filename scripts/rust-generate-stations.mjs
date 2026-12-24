// Bake the TypeScript survey meshes into bounded per-tile packets for the native loader.
import './offline-city.mjs';
import {registerHooks} from 'node:module';
import ts from 'typescript';
import {readFileSync as read, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {gzipSync, gunzipSync} from 'node:zlib';
import {Color} from 'three';
import {stationAt, stationSheds, depotTurntables, bufferStops} from '../src/map/stationSheds.ts';
import {platformGrade} from '../src/map/railway.ts';
import {decodeHeights, heightSampler, pointLabels, terraceAt, flatTerraces, stepLineIndex, lineReach} from '../src/terrain.ts';
import {decodeTin, buildTin, tinSampler} from '../src/tin.ts';
registerHooks({load(url,ctx,next) {
  if (!url.endsWith('ground.ts?platforms')) return next(url,ctx);
  const source=read(new URL(url),'utf8').replaceAll('import.meta.env','({})');
  const bridge=`
    export function platformsForNative(data, sample, emit) {
      // Native triangles are expanded. Use the normal 8m terrain bound to fit
      // the per-tile worker envelope even at the twin vaults.
      groundHeight=sample; groundMax=8; flatMax=0;
      platformLayers(data, emit);
    }`;
  return {shortCircuit:true,format:'module',source:ts.transpileModule(source+bridge,
    {compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText};
}});
const {platformsForNative}=await import('../src/ground.ts?platforms');
// node scripts/rust-generate-stations.mjs MAP. Each edition has its own rail grades
// (scripts/check-rails.mjs --write-grades) and its own packets.
const EDITIONS={'2026-12-19T13:53:33Z':['dec19','../src/map/railGrades.json'],'2026-12-23T14:47:00Z':['dec23','../rust/assets/rail-grades-dec23.json']};
const folder=process.argv[2], index=JSON.parse(read(join(folder,'index.json')));
const edition=EDITIONS[index.built];
if(!edition||index.area!=='praha') throw Error('Unknown Prague edition '+index.built);
const rails=JSON.parse(read(new URL(edition[1],import.meta.url)));
if(rails.built!==index.built||rails.tile!==index.tile||rails.origin.some((v,i)=>v!==index.origin[i])) throw Error('Rail grades of another map');
const tin=new Set(index.tin.tiles), ref=index.iprRef, {n,step,unit}=index.terrain;
const packets=[], entries=[];
let total=0, maximum=0;
for(const [i,j] of index.tiles) {
  const key=i+'_'+j, {platforms,turntables,stops}=stationAt(index.area,index.origin,index.tile,key);
  const terminals=rails.stops[key];
  if(!platforms&&!turntables?.length&&!stops?.length&&!terminals?.length) continue;
  const path=join(folder,'tiles',key);
  const t=JSON.parse(read(path+'.json'));
  const bytes=kind=>new Uint8Array(gunzipSync(read(path+'.'+kind+'.bin.gz'))).buffer;
  const h=bytes('height');
  const grid=heightSampler(decodeHeights(h,n,ref,unit),t.box,n,step,pointLabels(h,n),
    terraceAt(t.terraces),flatTerraces(t.terraces,ref),stepLineIndex(t.stepLines,ref,lineReach(step),unit));
  const ground=tin.has(key)?tinSampler(buildTin(decodeTin(bytes('tin'),t.box)),ref,grid).sample:grid;
  const grade=platformGrade(ground,t.box), parts=[[],[],[]];
  function append(slot,p,n,c,idx) {
    const out=parts[slot];
    for(let k=0;k<(idx?.length??p.length/3);k++) {
      const a=3*(idx?.[k]??k), b=c.length===3?0:a;
      out.push(p[a],p[a+1],p[a+2],n[a],n[a+1],n[a+2],c[b],c[b+1],c[b+2]);
    }
  }
  if(platforms) platformsForNative(platforms,grade,(g,color)=>{
    if(g.index.length) append(0,g.position,g.normal,new Color(color).toArray(),g.index);
  });
  const fixtures=platforms?stationSheds(t.buildings.filter(b=>b.own),platforms,grade):[];
  if(turntables?.length) fixtures.push(...depotTurntables(turntables,(t.rails??[]).filter(r=>r.kind==='rail').map(r=>r.pts),ground));
  const ends=terminals?[...terminals,...(stops??[]).filter(([x,y])=>!terminals.some(([a,b])=>Math.hypot(x-a,y-b)<1))]:stops;
  if(ends) fixtures.push(...bufferStops(ends,ground,ref));
  for (const {geometry:g,material} of fixtures) {
    const {position,normal,color}=g.attributes;
    append(material.transparent?2:1,position.array,normal.array,color.array,g.index?.array);
  }
  if(parts.every(p=>!p.length)) continue;
  const sizes=parts.map(p=>p.length/9);
  if(parts.some(p=>p.length%27||!p.every(Number.isFinite))) throw Error('Station vertices '+key);
  const raw=Buffer.concat(parts.map(p=>Buffer.from(new Float32Array(p).buffer)));
  const gz=gzipSync(raw,{level:6});
  maximum=Math.max(maximum,raw.length);
  entries.push([i,j,total,gz.length,...sizes]); packets.push(gz); total+=gz.length;
}
const file=new URL('../rust/assets/stations-'+edition[0],import.meta.url);
writeFileSync(new URL(file.href+'.bin'),Buffer.concat(packets));
writeFileSync(new URL(file.href+'.json'),JSON.stringify(entries)+'\n');
console.log({tiles:entries.length,total,maximum});

