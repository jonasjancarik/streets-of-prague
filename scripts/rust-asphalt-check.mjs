// Real Source asphalt roads; reusable owned-route observer, no independent game.
import assert from 'node:assert/strict';
import {readFileSync,statSync} from 'node:fs';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
const sha=b=>createHash('sha256').update(b).digest('hex'),wrap=n=>Math.atan2(Math.sin(n),Math.cos(n));
function inside(r,p){let c=false;for(let i=0,j=r.length-1;i<r.length;j=i++){const a=r[i],b=r[j];if((a[1]>p[1])!==(b[1]>p[1])&&p[0]<(b[0]-a[0])*(p[1]-a[1])/(b[1]-a[1])+a[0])c=!c;}return c;}
export function auditAsphalt(root){
 const file=join(root,'public/data/ujezd_now/tiles/2_1.json');assert(statSync(file).size<=16*1024*1024);const raw=readFileSync(file),tile=JSON.parse(raw);assert.equal(tile.i,2);assert.equal(tile.j,1);assert.equal(tile.roads.road.length,3);
 const point=[2.7,-180];assert(tile.roads.road.some(p=>inside(p[0],point)&&!p.slice(1).some(r=>inside(r,point))));
 const scan=readFileSync(join(root,'public/street-asphalt.webp'));assert.equal(scan.length,479190);assert.equal(sha(scan),'caf2dbabd105ca20946ea8eb4d0a420c81da8bed70b69d3d100ce1e93ac1ef30');
 const grit=readFileSync(join(root,'rust/assets/ground-grit-v1.bin'));assert.equal(sha(grit),'93695114fab9d5aa2ffd5d877901ff68183bcdcbbf54d0ab1939d6105fb3730e');
 return{tile:[2,1],point,road_polygons:tile.roads.road.length,data_sha256:sha(raw),scan_sha256:sha(scan),grit_sha256:sha(grit),shader_source_sha256:sha(readFileSync(join(root,'src/webgpu.ts'))),relief:auditRelief(root,'ujezd_now',[2,1]),scope:'Source pattern1 on actual roads.road with the tile relief/sky view; geometry/support unchanged; scene-lamp mirrors remain open'};
}
// What the Source bake of this tile must report, read independently from the
// actual map: tiles.ts relief vs tinRelief, relief's loaded edge neighbours
// (`around`), and shadowersFor's grounded non-stairwell outlines of the 3x3.
const STAIRWELLS=new Set(['way/839316634','way/839316635','way/839316636','way/839316637']);
export function auditRelief(root,area,[i,j]){
 const dir=join(root,'public/data',area),index=JSON.parse(readFileSync(join(dir,'index.json'))),has=(a,b)=>index.tiles.some(t=>t[0]===a&&t[1]===b);
 assert(has(i,j));const tin=!!index.tin?.tiles?.includes(`${i}_${j}`),n=index.terrain.n;let shadowers=0;
 for(const [a,b] of index.tiles)if(Math.abs(a-i)<=1&&Math.abs(b-j)<=1)shadowers+=JSON.parse(readFileSync(join(dir,`tiles/${a}_${b}.json`))).buildings.filter(x=>!((x.minh??0)>=3)&&!STAIRWELLS.has(x.id)).length;
 const own=JSON.parse(readFileSync(join(dir,`tiles/${i}_${j}.json`))),edges=tin?0:[[-1,0],[1,0],[0,-1],[0,1]].filter(([a,b])=>has(i+a,j+b)).length;
 return{area,tile:[i,j],kind:tin?'tin':'lattice',extent:tin?Math.round(own.box[2]-own.box[0])+1:n,neighbor_edges:edges,shadowers,sky_extent:Math.ceil(Math.max(own.box[2]-own.box[0],own.box[3]-own.box[1]))};
}
// The tile's published relief/sky view, in the renderer's atlas.
export function checkRelief(a,relief){
 assert.equal(a.relief_skyview_ready,true,'Source relief/sky-view atlas not prepared');const g=a.ground_relief;assert(g?.enabled&&g.capacity===51&&g.extent===251,'actual relief atlas');
 assert(g.published.length>0&&g.committed>=g.published.length&&g.counters.uploads>=g.published.length,'no tile shows its relief');assert.equal(g.counters.unrelieved,0,'a page became visible without its relief/sky view');
 if(!relief)return g;const t=g.published.find(p=>p.tile[0]===relief.tile[0]&&p.tile[1]===relief.tile[1]);assert(t,'route tile relief not published');const st=t.stats;
 assert.equal(t.kind,relief.kind);assert.equal(st.shadowers,relief.shadowers,'sky view shadowers differ from the map');assert.equal(st.neighbor_edges,relief.neighbor_edges,'relief edge neighbours');
 assert(st.relief_min>=0.51&&st.relief_max<=1.45&&st.relief_max>st.relief_min,'hill shade x broad range');assert(st.sky_mean>0.3&&st.sky_mean<1,'sky view of an actual street tile');
 return g;
}
export function checkAsphaltStatus(s,source){const a=s.asphalt_material;assert(a?.requested&&a.ready&&!a.error&&a.input_ready,'actual asphalt kit/input unavailable');assert(a.chunks>0&&a.gpu_bytes===8388654);checkRelief(a,source?.relief);assert.equal(a.scene_lamp_mirrors_ready,false);return a;}
export function checkAsphaltCapture(s,source){checkAsphaltStatus(s,source);assert(s.capture_draw?.world_asphalt_draws>0,'ready asphalt has no actual draw');assert.equal(s.capture_draw.world_asphalt_fallback_draws,0);}
export function checkAsphaltEye(s){
 assert.equal(s.game.view,'eye');assert(!s.game.driving&&!s.game.boarding.play,'not ordinary on-foot Eye view');
 const base=s.game.walker_support?.gz,z=s.game.walker?.z,eye=s.camera?.eye?.[1];
 assert([base,z,eye].every(Number.isFinite),'captured support/walker/camera height unavailable');
 const height=eye-base-z;assert(height>.8&&height<2.4,'not ordinary pedestrian eye height');return height;
}
export async function checkAsphalt({call,step,shot,mark,source}){
 let s=await call({op:'status'});checkAsphaltStatus(s,source);assert(!s.game.driving&&!s.game.paused&&!s.game.boarding.play);const actor=[s.game.walker.x,s.game.walker.y],heading=s.game.walker.h;assert(Math.hypot(actor[0]-2.7,actor[1]+184)<.1,'asphalt observer needs actual unchanged default on-foot route start');
 async function aim(view){await call({op:'view',view});await step({},24);for(let n=0;n<2;n++){s=await call({op:'status'});const w=s.game.walker,e=s.camera.eye;await call({op:'orbit',yaw:wrap(Math.atan2(source.point[1]-w.y,source.point[0]-w.x)-w.h),pitch:Math.atan2(s.ground-e[1],Math.hypot(source.point[0]-e[0],source.point[1]+e[2]))});await step({},12);}}
 async function picture(name,view){const m=await shot(name,view);checkAsphaltCapture(m,source);return m;}
 await aim('third');await picture('asphalt-third','third');await aim('eye');s=await picture('asphalt-eye','eye');checkAsphaltEye(s);s=await picture('asphalt-top','overhead');assert(Math.abs(s.camera.eye[1]-s.camera.target[1]-100)<1e-4);
 await call({op:'view',view:'eye'});await step({},24);s=await call({op:'status'});await call({op:'orbit',yaw:wrap(heading-s.game.walker.h),pitch:0});await step({},12);await call({op:'view',view:'third'});await call({op:'orbit',yaw:0,pitch:0});await step({},24);s=await call({op:'status'});assert(Math.abs(wrap(s.game.walker.h-heading))<1e-8);assert(Math.hypot(s.game.walker.x-actor[0],s.game.walker.y-actor[1])<.001);
 mark('source-asphalt-inspected');return{source,views:['third','eye','overhead'],actual_status:s.asphalt_material,relief:s.asphalt_material.ground_relief,heading_before:heading,heading_after:s.game.walker.h,visual_review_required:true,precision_parity_claim:false,performance_qualified:false};
}
