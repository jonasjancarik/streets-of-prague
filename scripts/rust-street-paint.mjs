// Static map assembly only. The Source paths and polygons retain map coordinates.
// The runtime drapes them on the actual native terrain and resolves material owners.
import { loweredKerbs } from '../src/loweredKerbs.ts';
import { turnArrows } from '../src/laneArrows.ts';
import {deckPaint} from './rust-deck-paint.mjs';
import { alignDividedPaint, roadPaint, zebras } from '../src/ground.ts';
import { medianGuides, finishLines, cutOut, bayTapers, cyclePaint } from '../src/streetPaint.ts';
import { byLevel } from '../src/roadLevels.ts';
import { clipLine } from '../src/map/geo.ts';
import { tramIslandNoses } from '../src/tramIslands.ts';
import { tramHalts, tramStopPaint } from '../src/tramStopPaint.ts';

export function streetPrinter(tags,signals,lines,paint,index,inCore){
 const turns=new Map();
 for(const row of tags.turns??[]){
  if(!Array.isArray(row)||typeof row[2]!=='string') continue;
  const key=String(row[0]),list=turns.get(key)??[];
  list.push([Number(row[1])*Math.PI/180,row[2],row[5]===1]);turns.set(key,list);
 }
 const stops=new Map(Object.entries(signals.edges??{}).map(([id,[stop]])=>[id,stop]));
 const boxes=new Map(Object.entries(signals.boxes??{}));
 const halts=tramHalts(lines.lines??[]);
 return async (tile,around,edges,fit)=>{
  const {box,roads,trams,pavements,crossings,parking,beds,asphalt}=tile;
  const [x0,y0,x1,y1]=box;
  const near=halts.filter(h=>h.x>x0-60&&h.y>y0-60&&h.x<x1+60&&h.y<y1+60);
  const islands=trams.length||near.length?tramIslandNoses(pavements,roads,trams,crossings,box):[];
  let stop={area:[],paint:[],lanes:[]};
  if(near.length){
   const xs=near.map(h=>h.x),ys=near.map(h=>h.y);
   const xl=Math.min(...xs)-75,xh=Math.max(...xs)+75,yl=Math.min(...ys)-75,yh=Math.max(...ys)+75;
   const by=(key,polys=true)=>tile[key].concat(around.flatMap(t=>t[key]).filter(a=>(polys?a[0]:a).some(([x,y])=>x>xl&&x<xh&&y>yl&&y<yh)));
   stop=tramStopPaint(near,by('pavements'),by('roads'),by('trams',false),by('crossings',false),box,by('parking'));
  }
  const cuts=islands.flatMap(n=>n.area).concat(stop.area),red=[];
  const arrows=turnArrows(edges,turns,box,{road:roads.concat(beds),bays:parking,crossings,stops,boxes,tramBed:beds,cuts,red})
    .concat(islands.flatMap(n=>n.hatch),stop.paint);
  let clipped=edges.flatMap(e=>byLevel(e).flatMap(part=>{

   return clipLine(part.pts,box).map((pts,n)=>({
    pts,u:e.u,v:e.v,hw:e.hw,lanes:e.lanes,split:e.split,oneway:e.oneway,width:e.width,surface:e.surface,
    bridge:e.bridge,tunnel:e.tunnel,maxspeed:e.maxspeed,named:!!e.name,name:e.bridge?e.name:undefined,level:part.level,
    kerb:e.kerb,park:e.park,deck:e.deck,tags:paint(e.u,e.v),turnLane:turns.has(e.u)||turns.has(e.v),
    ...(e.carriageway?.pts?{carriageway:{width:e.carriageway.width,middle:0},centre:n?[]:clipLine(e.carriageway.pts,box)}:{})
   }));
  }));
  const info=crossings.length?index?.within(box,10):undefined;
  const lowered=loweredKerbs(box,[...roads,...(tile.rawParking??parking),...beds],crossings,info,clipped,roads);
  if(fit?.deckJoints?.length)clipped=alignDividedPaint(clipped,fit.deckJoints);
  const decks=await deckPaint(tile,clipped,fit);
  const markings=clipped.filter(e=>!e.tunnel&&!(e.level===undefined?e.bridge:e.level>0));
  const ends=[],bars=zebras(crossings,markings,roads,box,ends,info);
  const tactile=ends.map(e=>({at:e.at,skip:e.tactile===0,stone:inCore?.(...e.at)??false}));
  const {dashed,solid,hatching}=roadPaint(markings,trams,asphalt,box,bars,beds);
  const split=medianGuides(markings,dashed,asphalt,box,bars,trams,parking,arrows,solid);
  const keep=l=>!split.replace.has(l);
  const lines=cutOut([...finishLines(dashed.filter(keep),solid.filter(keep),bars,trams),...split.guides],cuts);
  const bays=bayTapers(asphalt,parking,bars,trams,arrows,lines,box);
  const cycles=cyclePaint(markings,asphalt,parking,bars,trams,arrows,lines,bays.areas,box);
  const lanes=new Map(stop.lanes.map(l=>[[Math.round(l.x),Math.round(l.y),Math.round(l.ang*10)].join(),l]));
  return {...(lowered.length?{lowered}:{}),...(tactile.length?{tactile}:{}),decks,islands:islands.map(n=>[n.x,n.y,n.ang]),stops:[...lanes.values()],hatching,bars:bays.bars,lines:[...lines,...bays.borders,...cycles.dividers],symbols:cycles.symbols,red,arrows};
 };
}
