// Bake Source street measurements from each tile's survey halo. This is map
// assembly only. Runtime ownership, topology, claims and traffic remain in Rust.
import './offline-city.mjs';
import {nearbyTrams} from './rust-tram-neighbours.mjs';
import { readFileSync, existsSync } from 'node:fs';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
const { DriveGraph } = await import('../src/network.ts');
const { measureStreets, bedStreets } = await import('../src/laneMiddle.ts');
const { tramStreets } = await import('../src/tramLanes.ts');
const { paintIndex } = await import('../src/map/signs.ts');
const { Zones, technicalParking } = await import('../src/parking.ts');
const dir = process.argv[2];
const json=name=>existsSync(join(dir,name))?JSON.parse(readFileSync(join(dir,name),'utf8')):{};
const {terrainPrinter}=await import('./rust-terrain-fit.mjs');
const {gardenPrinter}=await import('./rust-invalidovna.mjs');
const garden=gardenPrinter(json('index.json'),json);
const terrain=terrainPrinter(dir,json('index.json'));
const tags=json('traffic-signs.json'), paint=paintIndex(tags.paint??[]);
const {streetPrinter}=await import('./rust-street-paint.mjs');
const {indexCrossings}=await import('../src/crossingInfo.ts');
const {historicCore}=await import('../src/facades.ts');
const print=streetPrinter(tags,json('signals.json'),json('lines.json'),paint,
  indexCrossings(json('crossings.json').ends??[]),historicCore(json('index.json').bbox_wgs84).inCore);
const cache = new Map();
function read(i,j) {
  const key = i + '_' + j;
  const path = join(dir, 'tiles',key + '.json');
  if (cache.has(key)) return cache.get(key);
  if (!existsSync(path)) return;
  const {roads, sections, rails, structures, deckRails, box, areas, crossings, lots, technicalLots} = JSON.parse(readFileSync(path,'utf8'));
  const zone={sections,lots,areas:{parking:areas?.parking??[]}};
  // Tiles.tramPaint fetches raw neighbours, but its own tile has already
  // passed through technicalParking, as have arrows and ground markings.
  const projected=sections?.some(s=>'bays' in s)
    ? technicalLots ?? technicalParking(zone,new Zones(zone)).lots : undefined;
  const part = {box,structures,deckRails,asphalt:roads?.road??[],pavements:[...(roads?.pavement??[]),...(roads?.pavement_asphalt??[])],
    crossings:crossings??[],rawParking:areas?.parking??[],parking:zone.areas.parking,projected,roads:[...(roads?.road ?? []), ...(roads?.sett ?? [])],
    beds:roads?.trambed ?? [], bays:(sections ?? []).flatMap(s=>s.bays??[]),
    trams:(rails??[]).filter(r=>r.kind==='tram').map(r=>r.pts)};
  if (cache.size >= 24) cache.delete(cache.keys().next().value);
  cache.set(key,part);
  return part;
}
async function lanes(i,j,drive) {
  const tiles=[];
  for(let di=-1;di<=1;di++) for(let dj=-1;dj<=1;dj++){
    const t=read(i+di,j+dj);
    if(t) tiles.push(t);
  }
  if(!tiles.length) throw Error('missing survey tile');
  const survey={roads:tiles.flatMap(t=>t.roads), beds:tiles.flatMap(t=>t.beds),
    bays:tiles.flatMap(t=>t.bays), trams:tiles.flatMap(t=>t.trams),
    box:[0,1,2,3].map(k=>(k<2?Math.min:Math.max)(...tiles.map(t=>t.box[k])))};
  for(const e of drive){
    const split=paint(e.u,e.v)?.split;
    if(!e.oneway && e.split===undefined) e.split=split??null;
    else if(e.oneway && !e.lanes && split?.[0]) e.lanes=split[0];
  }
  const measured=new Map(), beds=new Map(), trams=new Map();
  measureStreets(drive,survey,measured);
  bedStreets(drive,survey,measured,beds);
  tramStreets(drive,survey.trams,measured,trams);
  const edges=new DriveGraph().add(drive,measured,beds,trams);
  const own=read(i,j);
  const nativeTerrain=terrain(i+'_'+j);
  const ground=own.projected?{...own,parking:own.projected.map(l=>l.rings)}:own;
  const nativePaint=await print(ground,tiles.filter(t=>t!==own),edges,nativeTerrain?.fit);
  const rows=edges.map(e=>{
    const c=e.carriageway;
    if(!c && !beds.get(e.id)) return {split:e.split,lanes:e.lanes};
    return {split:e.split,lanes:e.lanes,sourceLane:{path:e.path.pts,rel:e.rels,
      middle:e.middle,offset:e.laneOffset,width:c?.width,kerbs:c?.kerbs,stretches:e.stretches,
      center:c?.pts,speed:e.speed,levels:e.laneLevels}};
  });
  return {rows,nativePaint,nativeTerrain,nativeNearbyTrams:nearbyTrams(own,tiles),nativeCourt:garden(i+'_'+j)};
}
const {closeDeckMasks}=await import('./rust-deck-paint.mjs');
try{
if(process.argv[3]==='--stage'){
  const {stage}=await import('./rust-stage-city-survey.mjs');
  // MAP --stage OUT [--part N/OF], N from 1
  const part=process.argv[5]==='--part'?process.argv[6].split('/').map(Number):undefined;
  if(part&&!(part[0]>=1&&part[0]<=part[1]))throw Error('--part N/OF');
  await stage(dir,process.argv[4],lanes,part);
}else for await(const line of createInterface({input:process.stdin,crlfDelay:Infinity})) {
  const {i,j,drive}=JSON.parse(line);
  process.stdout.write(JSON.stringify(await lanes(i,j,drive))+'\n');
}
}finally{await closeDeckMasks()}
