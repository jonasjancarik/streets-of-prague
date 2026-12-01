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
 return{tile:[2,1],point,road_polygons:tile.roads.road.length,data_sha256:sha(raw),scan_sha256:sha(scan),grit_sha256:sha(grit),shader_source_sha256:sha(readFileSync(join(root,'src/webgpu.ts'))),scope:'Source pattern1 on actual roads.road; geometry/support unchanged; relief/sky-view/scene-lamp mirrors remain open'};
}
export function checkAsphaltStatus(s){const a=s.asphalt_material;assert(a?.requested&&a.ready&&!a.error&&a.input_ready,'actual asphalt kit/input unavailable');assert(a.chunks>0&&a.gpu_bytes===8388654);assert.equal(a.relief_skyview_ready,false);assert.equal(a.scene_lamp_mirrors_ready,false);return a;}
export function checkAsphaltCapture(s){checkAsphaltStatus(s);assert(s.capture_draw?.world_asphalt_draws>0,'ready asphalt has no actual draw');assert.equal(s.capture_draw.world_asphalt_fallback_draws,0);}
export function checkAsphaltEye(s){
 assert.equal(s.game.view,'eye');assert(!s.game.driving&&!s.game.boarding.play,'not ordinary on-foot Eye view');
 const base=s.game.walker_support?.gz,z=s.game.walker?.z,eye=s.camera?.eye?.[1];
 assert([base,z,eye].every(Number.isFinite),'captured support/walker/camera height unavailable');
 const height=eye-base-z;assert(height>.8&&height<2.4,'not ordinary pedestrian eye height');return height;
}
export async function checkAsphalt({call,step,shot,mark,source}){
 let s=await call({op:'status'});checkAsphaltStatus(s);assert(!s.game.driving&&!s.game.paused&&!s.game.boarding.play);const actor=[s.game.walker.x,s.game.walker.y],heading=s.game.walker.h;assert(Math.hypot(actor[0]-2.7,actor[1]+184)<.1,'asphalt observer needs actual unchanged default on-foot route start');
 async function aim(view){await call({op:'view',view});await step({},24);for(let n=0;n<2;n++){s=await call({op:'status'});const w=s.game.walker,e=s.camera.eye;await call({op:'orbit',yaw:wrap(Math.atan2(source.point[1]-w.y,source.point[0]-w.x)-w.h),pitch:Math.atan2(s.ground-e[1],Math.hypot(source.point[0]-e[0],source.point[1]+e[2]))});await step({},12);}}
 async function picture(name,view){const m=await shot(name,view);checkAsphaltCapture(m);return m;}
 await aim('third');await picture('asphalt-third','third');await aim('eye');s=await picture('asphalt-eye','eye');checkAsphaltEye(s);s=await picture('asphalt-top','overhead');assert(Math.abs(s.camera.eye[1]-s.camera.target[1]-100)<1e-4);
 await call({op:'view',view:'eye'});await step({},24);s=await call({op:'status'});await call({op:'orbit',yaw:wrap(heading-s.game.walker.h),pitch:0});await step({},12);await call({op:'view',view:'third'});await call({op:'orbit',yaw:0,pitch:0});await step({},24);s=await call({op:'status'});assert(Math.abs(wrap(s.game.walker.h-heading))<1e-8);assert(Math.hypot(s.game.walker.x-actor[0],s.game.walker.y-actor[1])<.001);
 mark('source-asphalt-inspected');return{source,views:['third','eye','overhead'],actual_status:s.asphalt_material,heading_before:heading,heading_after:s.game.walker.h,visual_review_required:true,precision_parity_claim:false,performance_qualified:false};
}
