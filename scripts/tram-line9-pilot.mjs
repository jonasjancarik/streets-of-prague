// Audit the outward route directly from the native line bank. Coordinates in
// local metres. Branches reproduce TrackNet's exact directed point matches.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';

const file=process.argv[2];
if(!file)throw Error('Usage: node scripts/tram-line9-pilot.mjs PATH/lines.json');
const bytes=readFileSync(file);
const {lines}=JSON.parse(bytes);
const line=lines.find(l=>l.ref==='9');
const names=['Anděl','Arbesovo náměstí','Švandovo divadlo','Újezd','Národní divadlo','Národní třída'];
const first=line.stops.findIndex(([,name])=>name===names[0]);
const stops=line.stops.slice(first,first+names.length);
assert.deepEqual(stops.map(s=>s[1]),names);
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
 if(s<stops[0][0]||s>stops.at(-1)[0])continue;
 const options=outgoing.get(pts[i-1].join());
 if(options?.size>1){
   assert(options.has(pts[i].join()));
   branches.push({station:s,point:[x,y],scheduled:pts[i],options:[...options.values()]});
 }
}
assert(Math.abs(distance.at(-1)-line.length)<1,'line length and polyline disagree');
function door(s){
 const i=distance.findIndex(d=>d>=s);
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
 return {station,name,platform,gap,doors};
});
const limits=line.speed.filter(([s],i,a)=>s<=stops.at(-1)[0]&&(a[i+1]?.[0]??Infinity)>stops[0][0]);
console.log(JSON.stringify({sha256:createHash('sha256').update(bytes).digest('hex'),
 line:line.ref,direction:line.to,platforms,branches,limits},null,2));
