// Preserve Source fork edits as one map recipe. Native owns subdivision,
// terrain sampling, masks, the final held paint and the GPU page.
import {registerHooks} from 'node:module';
import {readFileSync} from 'node:fs';
import ts from 'typescript';
import {intersection} from 'polyclip-ts';
import {onPolygons} from '../src/map/geo.ts';
import {deckForks} from '../src/map/deckFork.ts';

registerHooks({load(url,ctx,next){
 if(!url.endsWith('ground.ts?deck-paint'))return next(url,ctx);
 const source=readFileSync(new URL(url),'utf8').replaceAll('import.meta.env','({})');
 return {shortCircuit:true,format:'module',source:ts.transpileModule(source+'\nexport {offsetBy,offOtherRoads,mostlyOn,onMask};',
  {compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText};
}});
import {segDist} from '../src/network.ts';
const {offsetBy,offOtherRoads,deckSides,roadPaint,splitTrams,mostlyOn,levelMask,onMask,DECK_RES,splitByLevel}=await import('../src/ground.ts?deck-paint');
let browser,page;
export async function closeDeckMasks(){if(browser)await browser.close();page=browser=undefined;}
// Only unassigned tracks/roads and overlapping approaches consult Canvas.
// Reuse the same CPU canvas producer across all levels in the assembly.
async function levelMasks(levels,box){
 if(!page){
  const {chromium}=await import('playwright');
  browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer']});
  page=await browser.newPage();
  await page.route('**/*',r=>r.abort());
 }
 const packed=await page.evaluate(({layers,box,code,res})=>{
  const draw=new Function('DECK_RES','return ('+code+')')(res);
  return layers.map(({polys,level})=>{
   const {cells,...mask}=draw(box,polys,level);
   let text='';
   for(let i=0;i<cells.length;i+=16384)text+=String.fromCharCode(...cells.subarray(i,i+16384));
   return {...mask,cells:btoa(text)};
  });
 },{layers:levels.map(({polys,level})=>({polys,level})),box,code:levelMask.toString(),res:DECK_RES});
 return packed.map(m=>({...m,cells:Buffer.from(m.cells,'base64')}));
}
export async function deckPaint(tile,edges,fit){
 const levels=tile.structures;
 if(!levels?.length)return [];
 const spans=new Map(levels.map(l=>[l.level,[]]));
 const elevated=e=>!e.tunnel&&(e.level===undefined?e.bridge:e.level>0);
 const approaches=edges.filter(e=>!e.tunnel&&!elevated(e));
 const need=(!tile.deckRails&&tile.trams.length)||edges.some(e=>elevated(e)&&!spans.has(e.level))||fit?.deckJoints?.length||fit?.landings?.some(l=>l.continuation);
 const masks=need?await levelMasks(levels,tile.box):[];
 for(const e of edges){
  if(e.tunnel||!(e.level===undefined?e.bridge:e.level>0))continue;
  if(spans.has(e.level))spans.get(e.level).push(e);
  else{
   const k=mostlyOn(e.pts,(x,y)=>levels.flatMap((l,i)=>l.kind==='bridge'&&onMask(masks[i],x,y)?[i]:[]));
   if(k>=0)spans.get(levels[k].level).push(e);
  }
 }
 const junction=fit?.flyover;
 if(junction){
  const {stub,join,from,to}=junction;
  const near=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1])<.3;
  const moved=spans.get(from).filter(e=>e.pts.some(p=>near(p,stub))&&e.pts.some(p=>near(p,join)));
  spans.set(from,spans.get(from).filter(e=>!moved.includes(e)));
  const len=Math.hypot(stub[0]-join[0],stub[1]-join[1]);
  const back=stub.map((p,i)=>p+(p-join[i])*14/len);
  for(const e of moved.slice(0,1))spans.get(to).push({...e,pts:[back,stub,join],deck:[[...back,junction.radius,e.width],[...join,e.width/2,e.width/2]]});
 }
 const tracks=tile.deckRails?.filter(r=>spans.has(r.level));
 const inferred=!tracks&&splitByLevel(tile.trams,(x,y)=>{
  let best=-1;
  levels.forEach((l,i)=>{if(l.kind==='bridge'&&onMask(masks[i],x,y)&&(best<0||l.level<levels[best].level))best=i});
  return best;
 });
 const parts=tracks&&splitTrams(tile.trams,tracks,levels);
 const result=[];
 for(const [k,l] of levels.entries()){
  if(l.kind!=='bridge')continue;
  const level=l.level, surveyed=l.deckSurface;
  const first=junction?.from===level;
  const polys=first?l.polys.filter((_,i)=>i!==junction.overlap):l.polys;
  const inside=onPolygons(polys);
  const trams=inferred?inferred.get(k)??[]:surveyed?.ballast?.length?parts?.get(level)??[]:tracks?.filter(t=>t.level===level).map(t=>t.pts)??[];
  let ways=[...spans.get(level)];
  for(const joint of fit?.deckJoints??[])if(joint.stub===level){
   const street=approaches.find(e=>e.oneway&&e.pts.length>1&&segDist(joint.x,joint.y,e.pts.at(-2),e.pts.at(-1))<.15);
   if(street)ways.push({...street,pts:street.pts.slice(-2)});
  }
  const extensions=[];
  if(!surveyed&&ways.length&&fit?.deckJoints?.length)for(const e of approaches){
   if(e.pts.length<2||!e.oneway)continue;
   for(const reverse of [false,true]){
    const line=reverse?[...e.pts].reverse():e.pts;
    const [[x,y],[a,b]]=line;
    if(!ways.some(w=>w.hw===e.hw&&w.pts.some(([u,v])=>Math.hypot(x-u,y-v)<.15)))continue;
    const len=Math.hypot(a-x,b-y);
    if(!len||!onMask(masks[k],x+(a-x)/len,y+(b-y)/len))continue;
    const pts=line.slice(0,2);
    extensions.push({...e,pts:reverse?pts.reverse():pts});
   }
  }
  ways.push(...extensions);

  const ends=fit?.landings?.filter(p=>p.span?.level===level);
  if(ends?.length)ways=ways.map(e=>({...e,pts:e.pts.map(([x,y])=>{
   const end=ends.find(p=>Math.hypot(x-p.x,y-p.y)<.3);
   return end?[x+end.dx,y+end.dy]:[x,y];
  })}));
  for(const p of fit?.landings??[])if(p.continuation===level){
   for(const e of approaches){
    if(!e.oneway||e.pts.length<2)continue;
    const distance=([x,y])=>(x-p.x)*p.dx+(y-p.y)*p.dy;
    const line=distance(e.pts[0])<distance(e.pts.at(-1))?e.pts:[...e.pts].reverse();
    const [[x,y],[u,v]]=line;
    if(distance(line[0])< -4||distance(line[0])>p.length||Math.abs((x-p.x)*p.dy-(y-p.y)*p.dx)>2*p.half||
      (u-x)*p.dx+(v-y)*p.dy<.9*Math.hypot(u-x,v-y))continue;
    const pts=[[x-p.dx,y-p.dy]];
    for(const q of line.slice(1)){
     pts.push(q);
     if(distance(q)>=p.length||!onMask(masks[k],...q))break;
    }
    ways.push({...e,pts:line===e.pts?pts:pts.reverse()});
   }
  }
  if(!ways.length)continue;
  if(first)ways=ways.map(e=>({...e,pts:e.pts.map(([x,y])=>Math.hypot(x-junction.upper[0],y-junction.upper[1])<.3?[x-junction.limit[0]*4,y-junction.limit[1]*4]:[x,y])}));
  const fork=!surveyed&&!trams.length&&ways.some(e=>e.hw.endsWith('_link'))?deckForks(ways,inside):undefined;
  const streets=(fork?.edges??ways).filter(e=>e.pts.length>1);
  if(!streets.length)continue;
  const divided=streets.some(e=>e.divided);
  const road=[],kerbs=[];
  if(!divided)for(const e of streets){
   const sides=deckSides(e,trams,inside);
   const right=offsetBy(e.pts,sides.map(s=>s[0])),left=offsetBy(e.pts,sides.map(s=>-s[1]));
   if(!fork?.changed.has(e))for(const line of [right,left])kerbs.push(...offOtherRoads(line,e,streets));
   if(!surveyed&&e.pts.length===2){
    const [[x,y],[u,v]]=e.pts,len=Math.hypot(u-x,v-y)||1;
    const pair=[right,left].map(line=>line.map(([a,b],i)=>[a+(u-x)*(i?.7:-.7)/len,b+(v-y)*(i?.7:-.7)/len]));
    const pieces=intersection(polys,[[...pair[0],...pair[1].reverse()]]);
    road.push({cut:pieces.map(p=>p.map(r=>r.slice(0,-1)))});
   }else road.push({pts:e.pts,sides});
  }
  const {dashed,solid}=roadPaint(streets.map(e=>e.divided?{...e,level}:e),trams);
  result.push({level,divided,road,kerbs,wedges:fork?.asphalt??[],bars:fork?.bars??[],dashed,solid});
 }
 return result;
}
