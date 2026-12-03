// Bounded Source data preflight/read-only acceptance for the shared observer.
import assert from 'node:assert/strict';
import {readFileSync,statSync} from 'node:fs';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
const hash=b=>createHash('sha256').update(b).digest('hex');
export function auditPassageNeighbors(root,requireBanks=true){
 const keys=['64_51','64_52'],paths=['index.json',...keys.flatMap(k=>['.json','.height.bin.gz','.tin.bin.gz','.ipr.bin.gz'].map(s=>'tiles/'+k+s))],files={};
 const read=(p,n=8*1024*1024)=>{const path=join(root,'public/data/praha_now',p);assert(statSync(path).size<=n,'bounded actual passage observer input');const b=readFileSync(path);files[p]={bytes:b.length,sha256:hash(b)};return b;};
 const index=JSON.parse(read(paths[0]));assert.equal(index.area,'praha');const tiles=keys.map(k=>JSON.parse(read('tiles/'+k+'.json')));
 for(const p of paths.filter(p=>p.endsWith('.gz')))read(p);
 if(requireBanks)for(const k of keys)read('tiles/'+k+'.passages.json.gz',2*1024*1024);
 const edge=tiles[0].walk.find(e=>e.id==='1573170620>8633567088>0'),cross=tiles[1].walk.find(e=>e.id==='3019121604>3019121605>0');
 assert(edge&&!edge.bridge&&!edge.tunnel&&!(edge.level??0)&&cross&&!cross.bridge&&!cross.tunnel&&!(cross.level??0),'actual ordinary level-zero Source edges');
 const start=edge.pts.reduce((a,b)=>Math.hypot(a[0]+1117.77,a[1]+82.33)<Math.hypot(b[0]+1117.77,b[1]+82.33)?a:b),goal=cross.pts.reduce((a,b)=>a[1]>b[1]?a:b);
 assert(Math.hypot(start[0]+1117.77,start[1]+82.33)<.01&&Math.hypot(goal[0]+1118.68,goal[1]+57.3)<.01,'actual cross-tile passage stance changed');
 assert(tiles.every(t=>t.passages?.length&&t.ipr?.triangles>0));assert(start[1]<tiles[0].box[3]&&goal[1]>tiles[0].box[3]);
 return{area:'praha',keys,start,goals:[{point:goal,edge:cross.id}],files,passage_neighbors:true,scope:'actual Source cross-tile passage; ordinary25m walk, same ground/raster/f64 IR/material ownership; no global or R2 rail qualification'};
}
export function passageReady(s,key){
 return s.passages?.material_ready&&!s.passages.material_error&&s.passages.tiles?.some(r=>r.ticket.tile.join('_')===key&&r.source_ground&&r.source.ready&&r.source.parents>0&&r.source.lining_triangles>0&&r.source.needed_ground_tiles.length===0&&['coarse','fine'].includes(r.readiness));
}
export function passageStatus(s,key){assert(passageReady(s,key),'complete same-owner passage unavailable: '+key);return s.passages.tiles.find(r=>r.ticket.tile.join('_')===key);}
