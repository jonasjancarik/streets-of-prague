// Audit a section or either full working directly from the native line bank. Coordinates in
// local metres. Branches reproduce TrackNet's exact directed point matches.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {dirname,join} from 'node:path';
import {schedule} from './rust-tram-line9.mjs';

const file=process.argv[2];
if(!file)throw Error('Usage: node scripts/tram-line9-pilot.mjs PATH/lines.json [out|back]');
const direction=process.argv[3];
assert([undefined,'out','back'].includes(direction));
const bytes=readFileSync(file);
const {lines}=JSON.parse(bytes);
const line=lines.find(l=>l.ref==='9');
const names=['Anděl','Arbesovo náměstí','Švandovo divadlo','Újezd','Národní divadlo','Národní třída'];
const partial=line.stops.findIndex(([,name])=>name===names[0]);
const {first,stops}=direction?schedule(line,direction):{first:partial,stops:line.stops.slice(partial,partial+names.length)};
if(!direction)assert.deepEqual(stops.map(s=>s[1]),names);
const outgoing=new Map();
for(const {pts} of lines){
 for(let i=1;i<pts.length;i++){
   const from=pts[i-1].join(),to=pts[i].join();
   if(from===to)continue;
   if(!outgoing.has(from))outgoing.set(from,new Map());
   outgoing.get(from).set(to,pts[i]);
 }
}
const {pts}=line;
const distance=[0],branches=[];
for(let i=1;i<pts.length;i++){
 const [x,y]=pts[i-1],s=distance[i-1];
 distance.push(s+Math.hypot(pts[i][0]-x,pts[i][1]-y));
 if(s<stops[0][0]||s>stops.at(-1)[0]||distance.at(-1)===s)continue;
 const options=outgoing.get(pts[i-1].join());
 if(options?.size>1){
   assert(options.has(pts[i].join()));
   branches.push({station:s,point:[x,y],scheduled:pts[i],options:[...options.values()]});
 }
}
assert(Math.abs(distance.at(-1)-line.length)<1,'line length and polyline disagree');
function door(s){
 // At stop zero all of the portals are still on the inbound loop.
 if(s<0)s+=distance.at(-1);
 const i=distance.findIndex(d=>d>s);
 assert(i>0);
 const [x,y]=pts[i-1],len=distance[i]-distance[i-1];
 const dx=(pts[i][0]-x)/len,dy=(pts[i][1]-y)/len;
 const along=s-distance[i-1];
 return [x+dx*along+dy*1.6,y+dy*along-dx*1.6];
}
// Source HALF = STEP + SECTION/2. Portal offsets match native_tram_passengers.
const portals=[13.175,7.375,1.55,-1.95,-7.475,-13.275];
const platforms=stops.map(([station,name,platform],i)=>{
 const gap=i?station-stops[i-1][0]:0;
 assert(i===0||gap>31.4);
 const doors=portals.map(p=>door(station-15.55+p));
 assert(doors.flat().every(Number.isFinite));
 return {...(direction?{halt:first+i}:{}),station,name,platform,gap,doors};
});
const limits=line.speed.filter(([s],i,a)=>s<=stops.at(-1)[0]&&(a[i+1]?.[0]??Infinity)>stops[0][0]);
// Record nearby road and pedestrian signal sites as places to inspect.
// Neither a pole nor its road phase gives a tram a movement authority.
function roadside(){
 const {edges,walk}=JSON.parse(readFileSync(join(dirname(file),'signals.json')));
 const sites=new Map();
 function mark(junction,type,x,y){
   let best=16,station;
   for(let i=1;i<pts.length;i++){
     if(distance[i]<stops[0][0]||distance[i-1]>stops.at(-1)[0])continue;
     const [a,b]=pts[i-1],len=distance[i]-distance[i-1];
     if(len===0)continue;
     const dx=(pts[i][0]-a)/len,dy=(pts[i][1]-b)/len;
     const u=Math.min(len,Math.max(0,(x-a)*dx+(y-b)*dy));
     const d=Math.hypot(x-a-u*dx,y-b-u*dy);
     if(d<best){best=d;station=distance[i-1]+u;}
   }
   if(station===undefined)return;
   const site=sites.get(junction)??{junction,station,nearest_m:best,road:0,walk:0};
   site[type]++;
   if(best<site.nearest_m){site.station=station;site.nearest_m=best;}
   sites.set(junction,site);
 }
 for(const a of Object.values(edges))for(let i=3;i<a.length;i+=2)mark(a[1],'road',a[i],a[i+1]);
 for(const a of Object.values(walk))for(let i=0;i<a.length;i+=5)mark(a[i],'walk',a[i+2],a[i+3]);
 return [...sites.values()].sort((a,b)=>a.station-b.station);
}
console.log(JSON.stringify({sha256:createHash('sha256').update(bytes).digest('hex'),
 line:line.ref,direction:direction?stops.at(-1)[1]:line.to,platforms,branches,limits,
 ...(direction?{nearby_signal_sites:roadside()}:{})},null,2));
