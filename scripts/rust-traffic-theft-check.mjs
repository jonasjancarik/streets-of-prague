// Ordinary controls over the existing Praha runner and real Source Traffic.
import assert from 'node:assert/strict';
import {acceptedRenderSamples} from './rust-first-person-check.mjs';
import {readFileSync,statSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gunzipSync} from 'node:zlib';
import {join} from 'node:path';
import {walkSourceRoute,usableWalk} from './rust-courier-walk.mjs';
import {sourceRoadProfile,roadState} from './rust-rapier-r2-sedans.mjs';
import {medicalDriveTargets} from './rust-medical-check.mjs';
import {usableWay} from './rust-taxi-route-check.mjs';
import {pursuit,cruiseStepCount} from './rust-driving-controls.mjs';
import {checkLocalR2} from './rust-rapier-r2-local.mjs';
import {frontDoorPoint} from './rust-courier-smoke.mjs';
import {busServiceIdentity} from './rust-package-windows.mjs';
import {heavyProfile} from './rust-heavy-road-check.mjs';
export const CONTROLLED_RESET_REFUSAL='exit the controlled city vehicle before replacing the scene';
// rust-control.command rejects native {error}; this precise guard is expected.
export async function expectControlledResetRefusal(call){
 await assert.rejects(()=>call({op:'reset'}),{message:CONTROLLED_RESET_REFUSAL},'controlled-city reset must refuse before mutation');
}
// picture() may run while the game/Scene is held. Only its successful-packet
// diagnostic count is presentation bookkeeping; keep all other ownership data.
export function ownershipSnapshot(s){
 const result=structuredClone({game:s.game,progress:s.progress,owner:s.player_vehicle,
  body:s.physics.r2.owned_four_wheel,epoch:s.physics.epoch,scene:s.physics.scene,
  traffic_take:s.traffic_take,notice:s.police.runtime?.last_notice,outcomes:s.player_outcomes});
 if(result.owner.presentation)delete result.owner.presentation.prepares;
 return result;
}
const key=id=>`${id?.slot}:${id?.generation}`;
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
const same=(a,b)=>a&&b&&key(a)===key(b);
export function check(s){
 checkLocalR2(s);
 assert(!s.traffic?.state?.fault&&!s.motion?.fault&&!s.crowd?.state?.fault,'actual vehicle/person owner fault');
 assert(!s.police?.error&&!s.police?.gpu_error&&!s.police?.runtime?.fault,'actual Police prerequisite fault');
 return s.physics;
}
function descriptor(s,id){return s.traffic.state.profiles.find(p=>same(p.id,id));}
function pose(s,id){return s.traffic.poses.find(p=>same(p.id,id));}
function beside(p,g){const d=g.doors.find(d=>d.n===1);assert(d,'actual driver door absent');const a=(d.front+d.back)/2-.25,b=d.side*(g.width/2+.55);return[p.x+Math.cos(p.h)*a-Math.sin(p.h)*b,p.y+Math.sin(p.h)*a+Math.cos(p.h)*b];}
export function candidates(s){
 const w=s.game.walker;
 return s.traffic.poses.flatMap(p=>{
  const d=descriptor(s,p.id),profile=d&&sourceRoadProfile(d),node=s.physics.r2.nearby_four_wheel.find(b=>same(b.id,p.id));
  if(!profile||!node||Math.hypot(p.vx,p.vy)>.2||p.level!==s.game.walker_support.level||!d.entry_geometry)return[];
  const goal=beside(p,d.entry_geometry),distance=Math.hypot(goal[0]-w.x,goal[1]-w.y);
  return distance<=35?[{id:p.id,profile,goal,distance,node:roadState(s,node,profile),position:[p.x,p.y]}]:[];
 }).sort((a,b)=>a.distance-b.distance||key(a.id).localeCompare(key(b.id))).slice(0,4);
}
// Observer-only conservative corridor bounds from actual Source body dimensions.
// This is setup feasibility, not a second collision solver or clearance promise.
const bodyCatalogue=JSON.parse(readFileSync(new URL('../rust/tests/fixtures/vehicles.json',import.meta.url))).profiles;
let sourceBodyRadius=Math.max(...bodyCatalogue.map(p=>Math.hypot(p.geometry.length,p.geometry.width)/2));
const sourceBodyClasses=new Set(bodyCatalogue.map(p=>p.class)),busGeometry=new Map();
// Only dimensions are consumed from this existing Source export. They come
// from TYPES in car.ts, whose exact input must still match; ride/tuning traces
// in the same artifact are not used to certify a clearance.
const cycleDimensions=(()=>{
 const fixture=JSON.parse(gunzipSync(readFileSync(new URL('../rust/tests/fixtures/two-wheel.json.gz',import.meta.url)),{maxOutputLength:64*1024*1024}));
 assert.equal(createHash('sha256').update(readFileSync(new URL('../src/car.ts',import.meta.url))).digest('hex'),fixture.hashes['src/car.ts'],'actual Source cycle dimensions changed');
 return new Map(fixture.profiles.map(p=>{const {length,width,height}=p.spec;assert(['bike','moto'].includes(p.kind)&&[length,width,height].every(v=>Number.isFinite(v)&&v>0));return[p.kind,{length,width,height}];}));
})();
function looseCycleGeometry(s,row){
 const spec=cycleDimensions.get(row.kind),state=s.motion?.body_states?.find(b=>same(b.id,row.id)),t=row.transform;
 if(!spec||row.loose!==true||!s.motion?.cycle_poses?.includes(row)||!state||state.held!==false||state.hold_reason!==null
   ||s.motion.fault||s.physics.held_source_prefix||!t?.origin?.every(Number.isFinite)||t.origin[0]!==row.x||t.origin[1]!==row.y
   ||t.axes?.length!==3||!t.axes.every(a=>a.length===3&&a.every(Number.isFinite)))return null;
 for(let i=0;i<3;i++)for(let j=i;j<3;j++)if(Math.abs(t.axes[i].reduce((v,x,k)=>v+x*t.axes[j][k],0)-(i===j?1:0))>1e-8)return null;
 // A sphere around the actual Source pivot contains the complete dimension
 // box at every lean, including the full height above a ground-level pivot.
 // Its square projection is intentionally conservative for this preview.
 const diameter=2*Math.hypot(spec.length/2,spec.width/2,spec.height);
 if(diameter/2>sourceBodyRadius)return null;
 return{length:diameter,width:diameter};
}
export function bindBusCorridorGeometry(file,{data,assets}){
 const bytes=readFileSync(file),index=JSON.parse(readFileSync(join(data,'index.json')));
 const identity=busServiceIdentity(bytes,index,readFileSync(join(data,'buses.json')),readFileSync(join(assets,'car-drivers.glb')),name=>readFileSync(join(data,name)));
 const metadata=JSON.parse(bytes.subarray(64,64+bytes.readUInt32LE(12)));
 for(const body of metadata.bodies){
  assert(['bus','minibus'].includes(body.type)&&!busGeometry.has(body.type),'one canonical service geometry per class');
  const {L:length,W:width,H:height,mass}=body.spec;
  assert([length,width,height,mass].every(v=>Number.isFinite(v)&&v>0),'actual complete Source service dimensions');
  const profile={class:body.type,geometry:{length,width},spec:{height,mass}};
  busGeometry.set(body.type,profile);bodyCatalogue.push(profile);sourceBodyClasses.add(body.type);
 }
 assert.equal(busGeometry.size,2);sourceBodyRadius=Math.max(...bodyCatalogue.map(p=>Math.hypot(p.geometry.length,p.geometry.width)/2));
 for(const kind of ['truck','artic','garbage']){
  const p=heavyProfile(kind),profile={class:kind,geometry:{length:p.length,width:p.width},spec:{height:p.spec.H,mass:p.spec.mass}};
  assert([profile.geometry.length,profile.geometry.width,profile.spec.height,profile.spec.mass].every(v=>Number.isFinite(v)&&v>0),'canonical embedded heavy corridor dimensions');
  bodyCatalogue.push(profile);sourceBodyClasses.add(kind);
 }
 sourceBodyRadius=Math.max(...bodyCatalogue.map(p=>Math.hypot(p.geometry.length,p.geometry.width)/2));
 return identity;
}
function parkingBodyRows(s,target){
 const rows=new Map(),add=(id,car,geometry)=>{if(!car)return;const k=id?key(id):'original';if(k===(target.id?key(target.id):'controlled'))return;const x=car.x??car.transform?.origin?.[0],y=car.y??car.transform?.origin?.[1];assert([x,y,car.h].every(Number.isFinite),'actual corridor body pose unavailable');rows.set(k,{id,x,y,h:car.h,geometry:geometry??car.interaction_geometry});};
 for(const row of s.parking.live.nearby)add(row.id,row,row.entry_geometry);
 for(const row of s.player_vehicle.loose_cabins??[])add(row.id,row.car);
 for(const row of s.traffic.poses??[])add(row.id,row,s.traffic.state.profiles.find(p=>same(p.id,row.id))?.entry_geometry);
 add(s.player_vehicle.id,s.game.car);add(null,s.player_vehicle.parked?.car);
 for(const row of [...(s.police?.runtime?.cars??[]),...(s.police?.runtime?.patrols??[])])add(row.id,row,row.entry_geometry);
 for(const row of s.buses?.runtime?.actors??[]){
  const profile=busGeometry.get(row.kind),body=s.physics.r2.nearby_four_wheel?.find(b=>same(b.id,row.id)),m=body?.readback,p=m?.model?.[3];
  const heading=m?.model&&Math.atan2(-m.model[0][2],m.model[0][0]);let geometry=null;
  if(profile&&body?.class===row.kind&&m.kind===row.kind&&body.body_handle
    &&m.owner===s.physics.epoch&&m.sequence===s.physics.scene.steps&&m.wheel_count===4&&m.mass===profile.spec.mass
    &&row.external_motion?.owner===m.owner&&row.external_motion.sequence===m.sequence
    &&p?.every(Number.isFinite)&&p[0]===row.x&&-p[2]===row.y
    &&Number.isFinite(heading)&&Math.abs(Math.atan2(Math.sin(heading-row.h),Math.cos(heading-row.h)))<1e-8
    &&!s.physics.r2.proxies.some(v=>same(v.key?.Car,row.id)))geometry=profile.geometry;
  add(row.id,row,geometry);
 }
 for(const row of [...(s.traffic.cycle_poses??[]),...(s.motion?.cycle_poses??[])]){
  // The actual two-wheel owner already publishes its Source dimensions. Keep
  // unknown/refusal for any missing, stale or mismatched physical witness.
  const body=s.physics.r2.ridden_bikes?.find(b=>same(b.id,row.id)),spec=body?.state?.spec;
  let geometry=null;
  if(body&&body.state.kind===row.kind&&['bike','moto'].includes(row.kind)&&spec){
   const matrix=body.readback?.model,p=matrix?.[3],heading=matrix&&Math.atan2(-matrix[0][2],matrix[0][0]);
   if(body.readback?.owner===s.physics.epoch&&body.readback.sequence===s.physics.scene.steps
     &&p?.every(Number.isFinite)&&p[0]===row.x&&-p[2]===row.y
     &&Number.isFinite(heading)&&Math.abs(Math.atan2(Math.sin(heading-row.h),Math.cos(heading-row.h)))<1e-8
     &&[spec.length,spec.width].every(v=>Number.isFinite(v)&&v>0))geometry={length:spec.length,width:spec.width};
  }
  if(!body)geometry=looseCycleGeometry(s,row);
  add(row.id,row,geometry);
 }
 return rows;
}
// Test-driver preview only. All poses use the real car dimensions and current
// Source/R2 owners; it never installs a trajectory or changes a body.
export function parkedManeuverClearance(s,target,poses){
 const g=target.interaction_geometry??target.entry_geometry,rows=parkingBodyRows(s,target),margin=.25;
 const owned=s.physics.r2.owned_four_wheel,motion=owned?.readback?.motion;
 assert(same(owned?.id,target.id)&&motion?.owner===s.physics.epoch&&motion.sequence===s.physics.scene.steps&&motion.wheel_count===4&&motion.wheel_contact?.length===4&&motion.wheel_contact.every(Boolean),'actual maneuver current fullID/Scene/wheel support unavailable');
 assert(g&&poses.length>0&&poses.length<=256&&poses.every(p=>[p.x,p.y,p.h].every(Number.isFinite)),'bounded real parking maneuver');
 const radius=Math.hypot(g.length,g.width)/2,extent=Math.max(...poses.map(p=>Math.hypot(p.x-target.x,p.y-target.y)))+radius+sourceBodyRadius+margin;
 const near=s.parking.live.nearby,w=s.game.walker,unknown=[];
 if(near.length>=16&&near.at(-1).distance<=Math.hypot(w.x-target.x,w.y-target.y)+extent)unknown.push('incomplete maneuver neighborhood');
 for(const b of s.physics.r2.nearby_four_wheel??[]){
  if(same(b.id,target.id))continue;const p=b.readback?.model?.[3];
  if(!p?.every(Number.isFinite)||b.readback.owner!==s.physics.epoch||b.readback.sequence!==s.physics.scene.steps){unknown.push(b.id);continue;}
  if(Math.hypot(p[0]-target.x,-p[2]-target.y)<=extent&&!rows.get(key(b.id))?.geometry)unknown.push(b.id);
 }
 const officers=(s.police?.runtime?.officers??[]).map(p=>({id:p.id,x:p.point[0]??p.point.x,y:p.point[1]??p.point.y}));
 for(const [role,o]of Object.entries(s.physics.r2_external_people??{}))if(role!=='officers'&&o?.ids?.some(id=>id!==null))unknown.push(role);
 const people=[...(s.crowd?.state?.poses??[]),...officers];
 for(let n=0;n<poses.length;n++){
  const p=poses[n];for(const row of rows.values()){
   if(Math.hypot(row.x-p.x,row.y-p.y)>radius+sourceBodyRadius+margin)continue;
   const b=row.geometry;if(!b){unknown.push(row.id??'original');continue;}
   const overlap=[p.h,p.h+Math.PI/2,row.h,row.h+Math.PI/2].every(h=>{
    const extent=(b,a)=>(Math.abs(Math.cos(a-h))*b.length+Math.abs(Math.sin(a-h))*b.width)/2;
    return Math.abs((row.x-p.x)*Math.cos(h)+(row.y-p.y)*Math.sin(h))<=extent(g,p.h)+extent(b,row.h)+margin;
   });if(overlap)return{ready:false,unknown,hit:{pose:n,id:row.id??'original'}};
  }
  const person=people.find(v=>Math.hypot(v.x-p.x,v.y-p.y)<=radius+.6);if(person)return{ready:false,unknown,person:person.id};
 }
 return{ready:unknown.length===0,unknown,poses:poses.length,extent};
}
export function parkedEgress(s,target,street=null){
 const g=target.entry_geometry??target.interaction_geometry;
 assert(g&&[target.x,target.y,target.h,g.length,g.width].every(Number.isFinite)&&g.length>0&&g.width>0,'actual parked egress Source geometry absent');
 const rows=parkingBodyRows(s,target);
 const co=Math.cos(target.h),si=Math.sin(target.h),margin=.25,extent=Math.hypot(4+g.length/2,g.width/2+margin)+sourceBodyRadius+margin;
 const unknown=[];
 for(const body of s.physics.r2.nearby_four_wheel??[]){
  if(same(body.id,target.id))continue;
  assert(body.readback?.owner===s.physics.epoch&&body.readback.sequence===s.physics.scene.steps,'stale actual egress body owner/step');
  if(!sourceBodyClasses.has(body.class)){unknown.push(body.id);continue;}
  const p=body.readback?.model?.[3];assert(p?.every(Number.isFinite),'actual finite nearby body matrix absent');
  if(Math.hypot(p[0]-target.x,-p[2]-target.y)<=extent){assert(body.readback.owner===s.physics.epoch&&body.readback.sequence===s.physics.scene.steps,'stale actual egress body owner/step');if(!rows.get(key(body.id))?.geometry)unknown.push(body.id);}
 }
 const near=s.parking.live.nearby,w=s.game.walker;
 const logicalComplete=near.length<16||near.at(-1).distance>Math.hypot(w.x-target.x,w.y-target.y)+extent;
 let front=Infinity,rear=Infinity,frontId=null,rearId=null;
 for(const row of rows.values()){
  const dx=row.x-target.x,dy=row.y-target.y;
  if(Math.hypot(dx,dy)>extent)continue;
  const b=row.geometry;if(!b){unknown.push(row.id??'original');continue;}
  assert([row.x,row.y,row.h,b.length,b.width].every(Number.isFinite),'actual egress obstacle geometry invalid');
  const x=dx*co+dy*si,y=-dx*si+dy*co,a=row.h-target.h;
  const hx=(Math.abs(Math.cos(a))*b.length+Math.abs(Math.sin(a))*b.width)/2,hy=(Math.abs(Math.sin(a))*b.length+Math.abs(Math.cos(a))*b.width)/2;
  if(Math.abs(y)>g.width/2+hy+margin)continue;
  const gap=Math.abs(x)-hx-g.length/2;
  if(x>=0&&gap<front){front=gap;frontId=row.id??'original';}
  if(x<0&&gap<rear){rear=gap;rearId=row.id??'original';}
 }
 const officers=(s.police?.runtime?.officers??[]).map(p=>{const q=p.point;assert(q&&Number.isFinite(q[0]??q.x)&&Number.isFinite(q[1]??q.y),'actual officer corridor position unavailable');return{id:p.id,x:q[0]??q.x,y:q[1]??q.y};});
 const unknownExternal=Object.entries(s.physics.r2_external_people??{}).filter(([role,owner])=>role!=='officers'&&owner?.ids?.some(id=>id!==null));if(unknownExternal.length)unknown.push(...unknownExternal.map(([role])=>'unlocated actual '+role));
 const people=[...(s.crowd?.state?.poses??[]),...officers].filter(p=>{const dx=p.x-target.x,dy=p.y-target.y,x=dx*co+dy*si,y=-dx*si+dy*co;return x>=-4-g.length/2-.6&&x<=g.length/2+.6&&Math.abs(y)<g.width/2+.6;}).map(p=>p.id);
 const proof={street,front:Number.isFinite(front)?front:null,rear:Number.isFinite(rear)?rear:null,frontId,rearId,logical_complete:logicalComplete,unknown,people};
 if(!logicalComplete||unknown.length)return{...proof,ready:false,reason:'incomplete actual corridor shapes'};
 if(people.length)return{...proof,ready:false,reason:'actual person in parking corridor'};
 if(street?.forward<-.2){if(rear>=4.5)return{...proof,ready:true,reverse:4};return{...proof,ready:false,reason:'mapped street is behind but actual reverse corridor is blocked'};}
 if(front>=4.5)return{...proof,ready:true,reverse:0};
 if(rear>=4.5)return{...proof,ready:true,reverse:4};
 return{...proof,ready:false,reason:'actual bodies box in both bounded parking corridors'};
}
// A hint from the actual mapped street, never an invented drive route. The
// real road Way is requested after the ordinary maneuver, from its actual pose.
export function parkedStreet(data,index,row){
 const ij=[row.x,row.y].map((v,i)=>Math.floor((v+index.origin[i])/index.tile)),file=join(data,`tiles/${ij[0]}_${ij[1]}.json`);
 assert(statSync(file).size<=512*1024,'actual bounded parked Source tile');const bytes=readFileSync(file);assert(bytes.length<=512*1024,'actual bounded parked Source read');const tile=JSON.parse(bytes);let nearest=null;
 assert(tile.i===ij[0]&&tile.j===ij[1]&&Array.isArray(tile.drive),'actual parked Source tile identity');
 for(const e of tile.drive){if(e.bridge||e.tunnel)continue;for(let n=1;n<e.pts.length;n++){
  const a=e.pts[n-1],b=e.pts[n],dx=b[0]-a[0],dy=b[1]-a[1],nn=dx*dx+dy*dy;if(nn===0)continue;
  const t=Math.max(0,Math.min(1,((row.x-a[0])*dx+(row.y-a[1])*dy)/nn)),point=[a[0]+t*dx,a[1]+t*dy],distance=Math.hypot(point[0]-row.x,point[1]-row.y);
  if(!nearest||distance<nearest.distance)nearest={edge:e.id,point,distance,width:e.width,forward:((point[0]-row.x)*Math.cos(row.h)+(point[1]-row.y)*Math.sin(row.h))/Math.max(distance,1)};
 }}
 assert(nearest,'actual nearby mapped street unavailable');return{tile:ij,sha256:createHash('sha256').update(bytes).digest('hex'),...nearest};
}
function actualOwnedContacts(s,id){return(s.physics.r2.contacts??[]).filter(c=>same(c.source,id)||same(c.key?.Car,id));}
// Low-speed observer reverse, rechecked against actual CURRENT owners each step.
export function parkedReverseClearance(s,target,initial,clear,left){
 const b=s.physics?.r2?.owned_four_wheel,m=b?.readback?.motion;
 assert(same(b?.id,target.id)&&m?.owner===s.physics.epoch&&m.sequence===s.physics.scene.steps&&m.wheel_count===4&&m.wheel_contact?.length===4&&m.wheel_contact.every(v=>typeof v==='boolean'),'actual reverse current fullID/body/epoch/readback unavailable');
 const support=m.wheel_contact.every(Boolean);
 const frontFloor=initial.front===null?-.25:Math.min(-.25,initial.front-.25);
 if(!support||!clear.logical_complete||clear.unknown.length||clear.people.length||clear.rear!==null&&clear.rear<=left+.25||clear.front!==null&&clear.front<frontFloor){
  const detail={id:target.id,epoch:s.physics.epoch,step:s.physics.scene.steps,left,initial_front:initial.front,clearance:clear,wheel_contact:m?.wheel_contact};
  const e=new Error('ordinary reverse corridor/front-corner or wheel support became obstructed: '+JSON.stringify(detail));e.classification='observer-traffic-or-control';e.obstruction=detail;throw e;
 }
 return clear;
}
export function parkedCruiseSteps(s,id,point,input,limit=6){return actualOwnedContacts(s,id).length?1:cruiseStepCount(s,point,input,Math.min(6,limit));}
// Native diagnostic relocation keeps the actual lease synchronously. The next
// Source loose-life round may retire that unlinked car beyond600m (main3079).
export function takenResetProof(s,id){
 assert(s.motion.body_states.some(p=>same(p.id,id))&&s.player_vehicle.loose_cabins.some(p=>same(p.id,id)&&p.empty),'taken car owner absent before diagnostic relocation');
 const pose=s.motion.poses.find(p=>same(p.id,id));assert(pose,'actual returned taken pose absent before diagnostic relocation');
 return{id:structuredClone(id),point:[pose.x??pose.transform.origin[0],pose.y??pose.transform.origin[1]],epoch:s.physics.epoch,life:s.motion.loose_life.sequence,witness:null};
}
export function sampleTakenReset(s,proof){
 if(s.physics?.epoch!==proof.epoch+1)return;
 if((s.traffic?.state?.retired_source_ids??[]).some(id=>same(id,proof.id))){
  const life=s.motion?.loose_life?.sequence;assert(Number.isSafeInteger(life)&&life>proof.life,'taken retirement lacks a genuine new Source life receipt');
  proof.witness??={epoch:s.physics.epoch,life,id:structuredClone(proof.id)};
 }
}
export function verifyTakenReset(s,proof){
 assert.equal(s.physics.epoch,proof.epoch+1);
 assert(!s.parking.live.nearby.some(p=>same(p.id,proof.id)),'R returned a genuinely taken car to its tile');
 if(s.motion.body_states.some(p=>same(p.id,proof.id))){assert(!proof.witness,'retired same-ID still has a Motion body owner');return{kind:'same_id_retained',id:proof.id};}
 const distance=Math.hypot(proof.point[0]-s.game.walker.x,proof.point[1]-s.game.walker.y);
 assert(distance>600&&proof.witness,'R lost the taken owner without the exact Source far-retirement witness');
 assert(!s.player_vehicle.loose_cabins.some(p=>same(p.id,proof.id)),'Source retired car retained its live loose cabin');
 return{kind:'source_far_retired',id:proof.id,distance,witness:proof.witness};
}
export function sourceVehicleInspection(value,id,epoch){
 assert.equal(value.profile,'native_actual_source_vehicle');assert.equal(value.epoch,epoch);assert.equal(value.namespace_valid,true);assert.equal(typeof value.map,'string');assert(same(value.query,id),'Source inspection request changed fullID');
 for(const row of[value.parking,value.motion,value.retired&&{id:value.retired}])if(row)assert(same(row.id,id),'Source inspection returned a different fullID');
 return value;
}
export function verifyUntakenReset(s,proof,inspection){
 sourceVehicleInspection(inspection,proof.id,proof.epoch+1);
 if(inspection.parking){assert(inspection.parking.linked,'untaken Source association absent');assert.equal(inspection.parking.damage,proof.damage);return{kind:'same_id_linked',id:proof.id,logical:inspection.parking.logical};}
 const slot=inspection.allocator_slot;
 const released=Array.isArray(slot)&&slot.length===2&&Number.isSafeInteger(slot[0])&&slot[0]>proof.id.generation&&typeof slot[1]==='boolean';
 const witness=proof.witness??(same(inspection.retired,proof.id)?{epoch:inspection.epoch,id:proof.id}:null);
 const distance=Math.hypot(proof.point[0]-s.game.walker.x,proof.point[1]-s.game.walker.y);
 const oldHome=s.parking.live.source_tiles.some(row=>row.ticket.tile.every((n,i)=>n===proof.ticket.tile[i]));
 assert(distance>600&&released&&!oldHome,'untaken Source identity vanished without its exact far home-drop/allocator witness');
 assert(!inspection.motion,'dropped untaken Source actor retained a Motion owner');
 return{kind:'source_home_dropped',id:proof.id,distance,ticket:proof.ticket,allocator_slot:slot,witness};
}
// These are genuine registry e.pavement rows, not inferred nearby parked bays.
// A station proof is only a Source run/heading precondition; actual clearance
// and the one session-RNG choice remain exclusively in the live scheduler.
export function pavementStations(s){
 const observation=s.parking?.live?.pavement_observation;
 assert(observation&&Number.isInteger(observation.live_pavement)&&Number.isInteger(observation.station_ready)&&Array.isArray(observation.candidates)&&observation.candidates.length<=4,'actual bounded pavement membership/preconditions unavailable');
 const rows=observation.candidates.filter(Boolean),w=s.game.walker;
 for(const row of rows){
  assert(row.id&&Number.isInteger(row.id.slot)&&Number.isInteger(row.id.generation)&&row.ticket?.generation>0&&row.edge,'actual pavement identity/source proof absent');
  assert([row.x,row.y,row.h,row.station,row.min_run,row.max_run,row.heading_cos,row.distance].every(Number.isFinite)&&row.min_run<=row.max_run&&row.max_run>=6&&row.heading_cos>=.9,'invalid Source pavement run/heading proof');
 }
 return rows.filter(row=>row.level===s.game.walker_support.level).flatMap(row=>{
  const co=Math.cos(row.h),si=Math.sin(row.h);
  // Ordinary public walking queries choose access. Staying behind the real
  // car keeps the observer out of its future forward pavement run.
  return [[-25,0],[-25,8],[-25,-8]].map(([along,side])=>({row,goal:[row.x+co*along-si*side,row.y+si*along+co*side]}));
 }).sort((a,b)=>Math.hypot(a.goal[0]-w.x,a.goal[1]-w.y)-Math.hypot(b.goal[0]-w.x,b.goal[1]-w.y)||key(a.row.id).localeCompare(key(b.row.id)));
}
function pavementDeparture(s,before){
 const d=s.parking.live.departures;
 assert(d.departed===before||d.departed===before+1,'more than one natural pavement departure during bounded approach/observation');
 if(d.departed===before)return null;
 assert(d.last&&Number.isInteger(d.last.slot)&&Number.isInteger(d.last.generation),'actual natural departure full identity absent');
 return {kind:'actual-natural-pavement-departure',id:structuredClone(d.last),departed:d.departed};
}
// Two bounded observations from actual successful drive replies. The existing
// owned-drive projection retains settings; no extra command or input is needed.
export function parkedAutoSample(s,previous=null){
 const g=s.settings?.graphics;
 if(g?.stored?.choice!=='auto'||s.game.paused||!s.game.driving||speed(s)<=.1)return null;
 const epoch=s.physics.epoch,steps=s.physics.scene.steps,elapsed=s.game.elapsed;
 const point=[s.game.car.x,s.game.car.y];
 assert(Number.isSafeInteger(epoch)&&Number.isSafeInteger(steps)&&steps>=0&&Number.isFinite(elapsed)&&point.every(Number.isFinite),'actual moving Auto Source state');
 if(previous&&(epoch!==previous.physics_epoch||steps<previous.scene_steps+60||elapsed<=previous.elapsed||Math.hypot(point[0]-previous.point[0],point[1]-previous.point[1])<=.1))return null;
 const automatic=g.automatic??null,timing=g.auto_frame_timing??null;
 if(automatic){assert.equal(automatic.accepted,g.source_inputs.tier,'accepted Auto session differs from drawn Source inputs');assert.equal(automatic.accepted,g.view.auto_tier);}
 if(timing){
  assert(Number.isSafeInteger(timing.pending_callbacks)&&timing.pending_callbacks>=0&&timing.pending_callbacks<=timing.callback_limit&&timing.callback_limit===120,'actual bounded Auto callback ownership');
  if(timing.active){assert.equal(timing.hold_ms,0);assert(timing.latest&&['interval_ms','cpu_to_submit_ms','submit_to_ack_ms','work_ms'].every(k=>Number.isFinite(timing.latest[k])&&timing.latest[k]>=0),'active Auto timing has no completed finite sample');}
 }
 const sample=structuredClone({elapsed,paused:s.game.paused,driving:s.game.driving,point,speed:speed(s),physics_epoch:epoch,scene_steps:steps,
  frames:s.frames??null,graphics_generation:s.graphics?.generation??null,automatic,timing,source_inputs:g.source_inputs??null,drawn_tier:g.view?.auto_tier??null,
  last_error:g.last_error??null,refused:g.refused??null,source_input_error:g.source_input_error??null,
  physical_samples:g.antialiasing?.physical_samples??null,current_shadow_quality:g.current_shadow_quality??null,filtering_scale:g.texture_filtering?.scale??null,
  resolution:g.resolution??null,texture_resolution:g.texture_resolution??null});
 assert(Buffer.byteLength(JSON.stringify(sample))<=8192,'bounded two-sample Auto receipt');
 return sample;
}
// Optional live-Auto proof uses full real Status only at two completed moving
// callback points. Inactive/warmup/held facts never become an admitted sample.
// Brief drive replies retain these actual admission inputs. Check them before
// spending a full Status read; stationary/transition callbacks are not samples.
export function movingAutoCandidate(s,previous=null){
 const g=s.settings?.graphics,t=g?.auto_frame_timing,a=g?.automatic;
 if(!a?.enabled||a.pending||a.retiring_old_frames||!t?.active||!t.latest||t.sample_count<=0||!Number.isSafeInteger(t.completed)||t.completed<=0||!Number.isSafeInteger(t.current_capture_frame)||t.current_capture_frame<=0)return null;
 if(previous&&(t.completed<=previous.timing.completed||t.current_capture_frame<=previous.timing.current_capture_frame))return null;
 return parkedAutoSample(s,previous);
}
export function movingAutoSample(s,previous=null){
 const sample=movingAutoCandidate(s,previous);if(!sample)return null;
 const g=s.settings.graphics,t=g.auto_frame_timing;
 assert.equal(g.last_error,null,'live Auto has a real resource/consumer refusal');
 assert.equal(g.source_input_error,null);
 assert(Number.isSafeInteger(s.frames)&&s.frames>0&&s.player_vehicle?.id,'moving Auto full Source frame/vehicle absent');
 assert(Number.isSafeInteger(t.completed)&&t.completed>0&&Number.isSafeInteger(t.current_capture_frame)&&t.current_capture_frame>0,'no actual completed Auto submission');
 if(previous&&(t.completed<=previous.timing.completed||t.current_capture_frame<=previous.timing.current_capture_frame||s.frames<=previous.frames))return null;
 const physical=acceptedRenderSamples(s);
 if(previous){assert.equal(s.graphics.generation,previous.graphics_generation,'moving Auto sample crossed a device recovery');assert(same(s.player_vehicle.id,previous.vehicle),'moving Auto full vehicle identity changed');}
 return{...sample,accepted_render_samples:physical,hdr:{samples:s.shared_lighting.hdr_samples,extent:s.shared_lighting.hdr_extent,bytes:s.shared_lighting.hdr_target_bytes},vehicle:structuredClone(s.player_vehicle.id)};
}
export async function selfTest(){
 // Protocol-only observations: retain real fields without filtering an
 // inactive/pending policy into a fictional ready result, or issuing a call.
 const autoProtocol={game:{paused:false,driving:true,elapsed:12,car:{x:1,y:2,vx:1,vy:0}},physics:{epoch:2,scene:{steps:720}},settings:{graphics:{stored:{choice:'auto'},source_inputs:{tier:'high',aniso:1,lamp_map:2048},view:{auto_tier:'high'},automatic:{enabled:true,accepted:'high',pending:false,retiring_old_frames:false},auto_frame_timing:{active:true,hold_ms:0,pending_callbacks:1,callback_limit:120,current_capture_frame:80,latest:{interval_ms:16,cpu_to_submit_ms:4,submit_to_ack_ms:5,work_ms:5}}}}};
 const firstAuto=parkedAutoSample(autoProtocol);assert(firstAuto);assert.equal(firstAuto.automatic.enabled,true);assert.equal(firstAuto.timing.current_capture_frame,80);
 const advancedAuto=structuredClone(autoProtocol);advancedAuto.game.elapsed=13;advancedAuto.game.car.x=2;advancedAuto.physics.scene.steps=780;advancedAuto.settings.graphics.auto_frame_timing.current_capture_frame=140;
 const secondAuto=parkedAutoSample(advancedAuto,firstAuto);assert(secondAuto&&secondAuto.elapsed>firstAuto.elapsed&&secondAuto.scene_steps>firstAuto.scene_steps);
 assert.equal(parkedAutoSample(autoProtocol,firstAuto),null);advancedAuto.physics.scene.steps=779;assert.equal(parkedAutoSample(advancedAuto,firstAuto),null);advancedAuto.physics.scene.steps=780;
 for(const change of [s=>s.game.paused=true,s=>s.game.driving=false,s=>s.settings.graphics.stored.choice='high',s=>s.game.car.vx=0]){const other=structuredClone(advancedAuto);change(other);assert.equal(parkedAutoSample(other),null);}
 const inactiveAuto=structuredClone(advancedAuto);inactiveAuto.settings.graphics.automatic.enabled=false;inactiveAuto.settings.graphics.automatic.pending=true;inactiveAuto.settings.graphics.auto_frame_timing.active=false;inactiveAuto.settings.graphics.auto_frame_timing.latest=null;
 assert.equal(parkedAutoSample(inactiveAuto).automatic.enabled,false,'pending/inactive facts must stay honest');
 const foreignAuto=structuredClone(advancedAuto);foreignAuto.settings.graphics.automatic.accepted='low';assert.throws(()=>parkedAutoSample(foreignAuto),/accepted Auto session/);
 const excessAuto=structuredClone(advancedAuto);excessAuto.settings.graphics.auto_frame_timing.pending_callbacks=121;assert.throws(()=>parkedAutoSample(excessAuto),/callback ownership/);
 assert.equal(firstAuto.point[0],1,'retained first sample must not alias later reply mutation');
 // Protocol-only current-owner authentication; values here are deliberately
 // small CPU fixtures, never claimed as device measurements.
 const live=structuredClone(advancedAuto);live.frames=140;live.graphics={generation:2};live.player_vehicle={id:{slot:3488,generation:1}};
 const lg=live.settings.graphics;lg.last_error=null;lg.source_input_error=null;lg.source_inputs.samples=4;lg.view.choice='auto';
 lg.antialiasing={source_samples:4,physical_samples:4};lg.resolution={viewport_matches_window:true,render_extent:[960,640],target_owned_gpu_bytes:1000,current_credit:[16,1000]};
 lg.auto_frame_timing.sample_count=4;lg.auto_frame_timing.completed=4;
 live.shared_lighting={active:true,ready:true,hdr_samples:4,hdr_extent:[960,640],hdr_target_bytes:500};
 const activeFirst=movingAutoSample(live);assert.equal(activeFirst.accepted_render_samples,4);
 const brief=structuredClone(live);delete brief.frames;delete brief.graphics;delete brief.shared_lighting;
 assert(movingAutoCandidate(brief),'real brief drive fields suffice to preflight a full read');
 for(const change of[s=>s.game.car.vx=0,s=>s.settings.graphics.automatic.pending=true,s=>s.settings.graphics.automatic.retiring_old_frames=true,s=>s.settings.graphics.auto_frame_timing.latest=null,s=>s.settings.graphics.auto_frame_timing.sample_count=0,s=>s.settings.graphics.auto_frame_timing.completed=0]){const bad=structuredClone(brief);change(bad);assert.equal(movingAutoCandidate(bad),null,'unqualified callback must not consume a full Status attempt');}
 assert.equal(movingAutoCandidate(brief,activeFirst),null,'unchanged callback must not spend another full Status read');
 const later=structuredClone(live);later.frames++;later.game.elapsed++;later.game.car.x++;later.physics.scene.steps+=60;later.settings.graphics.auto_frame_timing.completed++;later.settings.graphics.auto_frame_timing.current_capture_frame++;
 assert(movingAutoSample(later,activeFirst));assert.equal(movingAutoSample(live,activeFirst),null);
 for(const change of[s=>s.game.paused=true,s=>s.settings.graphics.automatic.enabled=false,s=>s.settings.graphics.automatic.pending=true,s=>s.settings.graphics.auto_frame_timing.active=false]){const bad=structuredClone(later);change(bad);assert.equal(movingAutoSample(bad),null);}
 for(const change of[s=>s.shared_lighting.hdr_samples=1,s=>s.settings.graphics.resolution.current_credit[1]++,s=>s.settings.graphics.automatic.accepted='lowest',s=>s.graphics.generation++,s=>s.player_vehicle.id.generation++]){const bad=structuredClone(later);change(bad);assert.throws(()=>movingAutoSample(bad,activeFirst));}

 const long={walkLength:61.219,id:'forward'},short={walkLength:25,id:'reverse'},tie={walkLength:25,id:'later'};
 assert.equal(shortestParkedApproach([long,short,tie]),short);assert.equal(shortestParkedApproach([]),undefined);assert.throws(()=>shortestParkedApproach(Array(5).fill(long)));
 // Protocol assertions only: an absent projection is never a retirement proof.
 const taken={slot:3488,generation:1},resetBefore={physics:{epoch:2},motion:{body_states:[{id:taken}],poses:[{id:taken,x:-4194.040971348778,y:2213.1760152542256}],loose_life:{sequence:2108}},player_vehicle:{loose_cabins:[{id:taken,empty:true}]}};
 const proof=takenResetProof(resetBefore,taken),resetAfter={physics:{epoch:3},game:{walker:{x:2.7,y:-184}},motion:{body_states:[],loose_life:{sequence:2109}},traffic:{state:{retired_source_ids:[]}},parking:{live:{nearby:[]}},player_vehicle:{loose_cabins:[]}};
 assert.throws(()=>verifyTakenReset(resetAfter,proof),/exact Source far-retirement witness/);
 sampleTakenReset({...resetAfter,traffic:{state:{retired_source_ids:[{...taken,generation:2}]}}},proof);assert.equal(proof.witness,null,'numeric slot reuse is not the taken fullID');
 sampleTakenReset({...resetAfter,traffic:{state:{retired_source_ids:[taken]}}},proof);assert.equal(verifyTakenReset(resetAfter,proof).kind,'source_far_retired');
 const nearProof={...proof,point:[2.7+600,-184]};assert.throws(()=>verifyTakenReset(resetAfter,nearProof),/exact Source far-retirement witness/,'Source600m boundary remains strict');
 const retained=structuredClone(resetAfter);retained.motion.body_states=[{id:taken}];assert.equal(verifyTakenReset(retained,{...proof,witness:null}).kind,'same_id_retained');assert.throws(()=>verifyTakenReset(retained,proof),/retired same-ID/);
 const lost=structuredClone(resetBefore);lost.motion.body_states=[];assert.throws(()=>takenResetProof(lost,taken),/owner absent/);
 const probeProof={id:taken,epoch:2,point:proof.point,ticket:{tile:[52,61],generation:1},damage:0,witness:null},inspection={profile:'native_actual_source_vehicle',epoch:3,map:'praha',namespace_valid:true,query:taken,parking:{id:taken,linked:true,logical:true,damage:0},motion:null,retired:null};
 assert.equal(verifyUntakenReset(resetAfter,probeProof,inspection).kind,'same_id_linked','far retained logical owner need not be among nearest16');
 assert.throws(()=>verifyUntakenReset(resetAfter,probeProof,{...inspection,parking:{...inspection.parking,damage:1}}));
 const dropped={...inspection,parking:null,retired:taken,allocator_slot:[2,false]};resetAfter.parking.live.source_tiles=[];assert.equal(verifyUntakenReset(resetAfter,probeProof,dropped).kind,'source_home_dropped');
 resetAfter.parking.live.source_tiles=[{ticket:probeProof.ticket}];assert.throws(()=>verifyUntakenReset(resetAfter,probeProof,dropped),/exact far home-drop/);resetAfter.parking.live.source_tiles=[{ticket:{...probeProof.ticket,generation:2}}];assert.throws(()=>verifyUntakenReset(resetAfter,probeProof,dropped),/exact far home-drop/,'a replaced live home is not an onDrop');resetAfter.parking.live.source_tiles=[];
 assert.throws(()=>verifyUntakenReset(resetAfter,probeProof,{...dropped,retired:{...taken,generation:2}}),/different fullID/);
 assert.throws(()=>verifyUntakenReset(resetAfter,probeProof,{...dropped,allocator_slot:[1,true]}),/exact far home-drop/);assert.equal(verifyUntakenReset(resetAfter,probeProof,{...dropped,allocator_slot:[2,true]}).kind,'source_home_dropped','actual slot reuse must not alias the retired probe');

 const profile=JSON.parse(readFileSync(new URL('../rust/tests/fixtures/vehicles.json',import.meta.url))).profiles.find(p=>p.class==='sedan'&&p.variant?.id==='diesel');
 const id={slot:4,generation:1},m={kind:profile.class,owner:7,sequence:9,wheel_count:4,mass:profile.spec.mass,linear_velocity:[0,0,0],angular_velocity:[0,0,0],wheel_rotation:[1,2,3,4],wheel_steering:[0,0,0,0],suspension_length:[.2,.2,.2,.2],wheel_contact:[true,true,true,true],model:[[1,0,0,0],[0,1,0,0],[0,0,1,0],[0,0,0,1]]};
 const s={game:{walker:{x:0,y:3},walker_support:{level:0}},physics:{epoch:7,scene:{steps:9},r2:{nearby_four_wheel:[{id,body_handle:[4,1],readback:m}],proxies:[]}},traffic:{state:{profiles:[{id,class:profile.class,variant:profile.variant,entry_geometry:profile.geometry}]},poses:[{id,class:profile.class,x:0,y:0,h:0,vx:0,vy:0,level:0,wheel_picture:{physical:false,external:m}}]}};
 const result=candidates(s);assert.equal(result.length,1);assert.deepEqual(result[0].id,id);
 const foot={game:{driving:false,car:{vx:40,vy:0},boarding:{play:null},walker:{flight:null}}};let footCommands=0;
 assert.equal(await parkedFootState(foot,async()=>{footCommands++;},async()=>{footCommands++;}),foot);assert.equal(footCommands,0,'on-foot setup must not brake or interact with Original');
 const realDoors=parkedFrontDoors({...s.traffic.poses[0],entry_geometry:profile.geometry},{x:0,y:-3});assert.equal(realDoors[0].door,2);assert.equal(realDoors.length,2);
 assert.equal(parkedCancelBackoff({x:1,y:0,h:0},[0,0]),null);assert.deepEqual(parkedCancelBackoff({x:.01,y:0,h:0},[0,0]),[.65,0]);assert.deepEqual(parkedCancelBackoff({x:0,y:0,h:Math.PI/2},[0,0]),[Math.cos(Math.PI/2)*.65,.65]);
 const door=profile.geometry.doors[0];assert.deepEqual(result[0].goal,[(door.front+door.back)/2-.25,door.side*(profile.geometry.width/2+.55)]);
 const moving=structuredClone(s);moving.traffic.poses[0].vx=.3;assert.equal(candidates(moving).length,0);
 const stale=structuredClone(s);stale.physics.r2.nearby_four_wheel[0].id={...id,generation:2};assert.equal(candidates(stale).length,0);
 const foreign=structuredClone(s);foreign.physics.r2.nearby_four_wheel[0].readback.owner++;assert.throws(()=>candidates(foreign));
 const unknown=structuredClone(s);unknown.traffic.state.profiles[0].variant={id:'invented',name:'invented'};assert.equal(candidates(unknown).length,0);
 const held={game:{driving:true},progress:{money:10000},player_vehicle:{id:{slot:4,generation:1},presentation:{prepares:517,handoffs:1,registration:442909}},physics:{epoch:2,scene:{epoch:2,steps:720},r2:{owned_four_wheel:{body_handle:[4,1]}}},traffic_take:{evictions:0},police:{runtime:{last_notice:null}}};
 const prepared=structuredClone(held);prepared.player_vehicle.presentation.prepares=522;
 assert.deepEqual(ownershipSnapshot(prepared),ownershipSnapshot(held));assert.equal(held.player_vehicle.presentation.prepares,517);
 for(const change of [s=>s.game.driving=false,s=>s.progress.money--,s=>s.player_vehicle.id.generation++,s=>s.player_vehicle.presentation.handoffs++,s=>s.player_vehicle.presentation.registration++,s=>s.physics.epoch++,s=>s.physics.scene.steps++,s=>s.physics.r2.owned_four_wheel.body_handle[1]++,s=>s.traffic_take.evictions++,s=>s.police.runtime.last_notice='changed']){
  const changed=structuredClone(held);change(changed);assert.notDeepEqual(ownershipSnapshot(changed),ownershipSnapshot(held));
 }
 const pavement={...s,parking:{live:{pavement_observation:{live_pavement:1,station_ready:1,candidates:[{id,ticket:{tile:[52,61],generation:1},x:50,y:0,h:0,level:0,distance:50,edge:'actual-source-edge',station:10,min_run:10,max_run:30,heading_cos:1}]}}}};
 const stations=pavementStations(pavement);assert.equal(stations.length,3);assert.deepEqual(stations[0].goal,[25,0]);assert.deepEqual(stations[0].row.id,id);
 const empty=structuredClone(pavement);empty.parking.live.pavement_observation.candidates=[null,null,null,null];assert.deepEqual(pavementStations(empty),[]);
 assert.throws(()=>pavementStations(s),/actual bounded pavement membership/);
 for(const field of['max_run','heading_cos','station']){const bad=structuredClone(pavement);bad.parking.live.pavement_observation.candidates[0][field]=field==='max_run'?5:field==='heading_cos'?.8:NaN;assert.throws(()=>pavementStations(bad),/Source pavement run/);}
 const walking={game:{driving:false,paused:false,boarding:{play:null},walker:{x:0,y:0,h:0,flight:null}},gameclock:0,game_hud:{},progress:{clock:1},navigation:{revision:1},parking:{live:{departures:{departed:0,last:null}}}};
 const way={state:'ready',profile:'native_known_foot',revision:1,from:{x:0,y:0,level:0},goal:{x:50,y:0,level:null},start_access:true,start_gap:0,reached:true,nearest_path:false,gap:0,length:50,points:[[0,0],[50,0]],stations:[0,50]};
 walking.game.walker_support={level:0};let steps=0,event=null;
 const context={call:async command=>command.op==='walk_route'?{...walking,walk_route:way}:walking,step:async()=>{steps++;return{...walking,parking:{live:{departures:{departed:1,last:id}}}};},mark:()=>{},recordWalkRoute:()=>({bytes:100,sha256:'cpu-callback-proof'}),onStep:(_before,after)=>{event=pavementDeparture(after,0);}};
 const approach=await walkSourceRoute(context,{goal:[50,0],label:'pavement-cpu-approach-race',endpointGap:1.5,arrived:()=>false,guard:()=>{},interrupted:s=>pavementDeparture(s,0)});
 assert.equal(steps,1);assert.equal(approach.interrupted.kind,'actual-natural-pavement-departure');assert.deepEqual(approach.interrupted.id,id);assert.deepEqual(event.id,id);
 assert.throws(()=>pavementDeparture({parking:{live:{departures:{departed:2,last:id}}}},0),/more than one/);
 const ego={id,x:0,y:0,h:0,vx:0,vy:0,entry_geometry:profile.geometry},front={id:{slot:5,generation:1},x:6,y:0,h:0,entry_geometry:profile.geometry,distance:6};
 const parking={...s,game:{...s.game,car:ego,driving:true,paused:false,boarding:{play:null}},player_vehicle:{id,loose_cabins:[],parked:{car:{x:-6,y:0,h:0,interaction_geometry:profile.geometry}}},parking:{live:{nearby:[front]}},crowd:{state:{poses:[]}}};
 assert.equal(parkedEgress(parking,ego).ready,false,'the genuine Original must block an unavailable reverse');
 const rearClear=structuredClone(parking);rearClear.player_vehicle.parked.car.x=-20;assert.equal(parkedEgress(rearClear,ego).reverse,4);
 const cycle=structuredClone(rearClear),bikeId={slot:0,generation:1};
 cycle.motion={cycle_poses:[{id:bikeId,kind:'bike',x:-6,y:0,h:0}]};
 cycle.physics.r2.ridden_bikes=[{id:{...bikeId},state:{kind:'bike',spec:{length:2.3,width:.8}},readback:{owner:7,sequence:9,model:[[1,0,0,0],[0,1,0,0],[0,0,1,0],[-6,0,0,1]]}}];
 const cycleBlocked=parkedEgress(cycle,ego,{forward:-1});assert.equal(cycleBlocked.ready,false);assert.equal(cycleBlocked.unknown.length,0);assert.deepEqual(cycleBlocked.rearId,bikeId);
 for(const change of [s=>s.physics.r2.ridden_bikes[0].id.generation++,s=>s.physics.r2.ridden_bikes[0].state.kind='moto',s=>s.physics.r2.ridden_bikes[0].readback.sequence--,s=>s.physics.r2.ridden_bikes[0].readback.owner++,s=>s.motion.cycle_poses[0].x--,s=>s.motion.cycle_poses[0].h=1,s=>s.physics.r2.ridden_bikes[0].state.spec.width=0]){
  const bad=structuredClone(cycle);change(bad);assert.deepEqual(parkedEgress(bad,ego).unknown,[bikeId],'unverified cycle must remain an unknown corridor body');
 }
 const loose=structuredClone(cycle);loose.physics.r2.ridden_bikes=[];
 Object.assign(loose.motion.cycle_poses[0],{loose:true,transform:{origin:[-6,0,0],axes:[[1,0,0],[0,1,0],[0,0,1]]}});
 loose.motion.body_states=[{id:{...bikeId},held:false,hold_reason:null}];
 const looseBlocked=parkedEgress(loose,ego,{forward:-1});assert.equal(looseBlocked.ready,false);assert.equal(looseBlocked.unknown.length,0);assert.deepEqual(looseBlocked.rearId,bikeId,'actual loose bicycle still blocks the preview');
 for(const change of [s=>s.motion.body_states[0].id.generation++,s=>s.motion.body_states[0].held=true,s=>s.motion.body_states[0].hold_reason='support',s=>s.motion.cycle_poses[0].transform.origin[0]--,s=>s.motion.cycle_poses[0].transform.axes[0][0]=2,s=>s.motion.cycle_poses[0].loose=false,s=>s.physics.held_source_prefix=true]){
  const bad=structuredClone(loose);change(bad);assert.deepEqual(parkedEgress(bad,ego).unknown,[bikeId],'unverified loose cycle must remain an unknown corridor body');
 }
 const unknownBody=structuredClone(rearClear);unknownBody.physics.r2.nearby_four_wheel.push({id:{slot:9,generation:1},readback:{owner:7,sequence:9,model:[[1,0,0,0],[0,1,0,0],[0,0,1,0],[-4,0,0,1]]}});assert.equal(parkedEgress(unknownBody,ego).ready,false);
 const shortCensus=structuredClone(rearClear);shortCensus.parking.live.nearby=Array.from({length:16},(_,n)=>({...front,id:{slot:5+n,generation:1},distance:.1}));assert.equal(parkedEgress(shortCensus,ego).logical_complete,false);
 assert.equal(parkedCruiseSteps(parking,id,[50,0],{throttle:.5,steer:0}),6);assert.equal(parkedCruiseSteps(parking,id,[50,0],{throttle:.5,steer:.3}),1);assert.equal(parkedCruiseSteps(parking,id,[2,0],{throttle:.5,steer:0}),1);
 parking.physics.r2.contacts=[{source:id}];assert.equal(parkedCruiseSteps(parking,id,[50,0],{throttle:.5,steer:0}),1);
 const reverse=pursuit(parking,1,[0,0],[[0,0],[-4,0]],{reverse:true,cruise:.8,turnSpeed:.8,arrival:.2,lookahead:3});assert(reverse.input.throttle<0);assert(Math.abs(reverse.input.steer)<1e-12,'straight ordinary reverse unexpectedly turns');
 console.log('Source geometry/profile, exact ownership, pavement race, all-body parked corridor/unknown refusal and guarded cruise checks passed; no game/device.');
}
export function owned(s,id,body){
 check(s);assert(s.game.driving&&!s.game.boarding.play&&s.player_vehicle.controlled&&s.player_vehicle.phase==='Seated');
 assert(same(s.player_vehicle.id,id));const v=s.physics.r2.owned_four_wheel;
 assert(v&&same(v.id,id)&&v.body_handle,'actual owned finite body absent');assert.deepEqual(v.body_handle,body,'theft replaced the same finite body');
 for(const p of[...s.traffic.poses,...s.motion.poses])assert(!same(p.id,id),'second car movement/draw owner survived transfer');
 assert.equal(s.player_vehicle.legacy_solver,false);return s;
}
export async function observe(c,validator){
 const{call,step,mark,shot,ready,profile}=c;let s=await call({op:'status'});check(s);
 assert(s.police?.initialized&&s.police.gpu_ready&&s.police.runtime,'actual Police report owner/assets not ready');
 for(let n=0;speed(s)>.1&&n<360;n++)s=await step({handbrake:true},1);assert(speed(s)<.1);
 s=await call({op:'interact'});for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)s=await step({},1);
 assert(!s.game.driving&&!s.game.boarding.play);const money=s.progress.money,seen=new Set(),queries=[];let selected;
 // Only current stopped, finite, reachable actual cars qualify. A moving or
 // retired candidate is abandoned before E, with no actor/clock intervention.
 for(let attempt=0;attempt<2&&!selected;attempt++){
  let choice;for(const candidate of candidates(s).filter(v=>!seen.has(key(v.id)))){
   seen.add(key(candidate.id));const q=await call({op:'walk_route',x:candidate.goal[0],y:candidate.goal[1]});
   queries.push({id:candidate.id,goal:candidate.goal,state:q.walk_route?.state,length:q.walk_route?.length,gap:q.walk_route?.gap});
   if(q.walk_route?.state==='ready'&&q.walk_route.gap<=1.5&&q.walk_route.length<=65){usableWalk(q,candidate.goal,1.5);choice=candidate;break;}
  }
  assert(choice,'no actual local stopped ordinary Traffic car has a ready walking route: '+JSON.stringify(queries));
  let interrupted=false;
  await walkSourceRoute(c,{goal:choice.goal,label:'ordinary-occupied-traffic-door',endpointGap:1.5,
   arrived:s=>Math.hypot(s.game.walker.x-choice.goal[0],s.game.walker.y-choice.goal[1])<.3,
   guard:check,interrupted:s=>{const p=pose(s,choice.id);if(!p||Math.hypot(p.vx,p.vy)>.5||Math.hypot(p.x-choice.position[0],p.y-choice.position[1])>.5){interrupted=true;return'actual chosen Traffic owner moved';}return null;}});
  s=await call({op:'status'});if(!interrupted)selected=choice;
 }
 assert(selected,'both bounded actual Traffic approaches moved; no synthetic parked target');
 const{id,profile:sourceProfile}=selected,p=pose(s,id),d=descriptor(s,id),node=s.physics.r2.nearby_four_wheel.find(b=>same(b.id,id));
 assert(p&&d&&node);roadState(s,node,sourceProfile);const body=structuredClone(node.body_handle),counts=structuredClone(s.traffic_take);
 const anchor=[p.x,p.y],clock=s.progress.clock;s=await call({op:'interact'});
 assert(same(s.traffic_take.pending?.car,id)&&same(s.player_vehicle.id,id)&&s.game.boarding.play?.phase==='walk');
 assert(!s.traffic.state.profiles.some(p=>same(p.id,id)),'Traffic retained detached driver authority');assert.equal(s.progress.clock,clock);
 // Cancel the real walking phase: Source still evicts this actual driver once.
 s=await call({op:'interact'});
 for(let n=0;n<600&&s.traffic_take.pending;n++)s=await step({},1);
 assert(!s.traffic_take.pending&&!s.player_vehicle.id&&!s.game.boarding.play&&!s.game.driving);
 assert.equal(s.traffic_take.evictions,counts.evictions+1);assert.equal(s.traffic_take.cancellations,counts.cancellations+1);
 const person=s.traffic_take.last_driver;assert(person,'actual Source driver birth absent');
 assert(s.player_vehicle.loose_cabins.some(v=>same(v.id,id)&&v.empty));
 const notice=structuredClone(s.police.runtime.last_notice);mark('traffic-carjack-cancel-same-lease-driver',s);
 s=await call({op:'interact'});assert(same(s.player_vehicle.id,id));assert.equal(s.traffic_take.evictions,counts.evictions+1);
 assert.deepEqual(s.police.runtime.last_notice,notice,'vacant remount repeated carjack report');
 for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++)s=await step({},1);owned(s,id,body);
 const routes=medicalDriveTargets(c.data,c.index,s);let way;for(const target of routes.targets){
  let q;for(let n=0;n<120;n++){q=await call({op:'drive_route',x:target.point[0],y:target.point[1]});if(['ready','no_route'].includes(q.drive_route.state))break;s=await step({handbrake:true},1);}
  if(q.drive_route.state==='ready'&&q.drive_route.reached&&q.drive_route.gap<=3&&q.drive_route.length>=20&&q.drive_route.length<=180){way=usableWay(q,target.point,3);routes.selected=target;break;}
 }assert(way,'no real local Source road route for stolen car');let segment=1,driven=0;const start=[s.game.car.x,s.game.car.y];
 while(segment<way.points.length&&driven<3600){const control=pursuit(s,segment,start,way.points,{wheelbase:sourceProfile.axles.front-sourceProfile.axles.rear,radius:sourceProfile.spec.radius,cruise:4,turnSpeed:1.2,arrival:2.5,earlyCornerBrake:true});if(control.reached){segment++;continue;}s=await step(control.input,1);owned(s,id,body);driven++;}
 assert(segment===way.points.length&&Math.hypot(s.game.car.x-anchor[0],s.game.car.y-anchor[1])>10,'ordinary stolen-car route did not progress');
 for(let n=0;speed(s)>.1&&n<360;n++)s=await step({handbrake:true},1);assert(speed(s)<.1);
 for(const view of['third','eye','overhead']){s=await shot('traffic-owned-'+view,view);owned(s,id,body);if(view==='eye')assert.equal(s.cockpit.refusal,null);}
 await call({op:'pause',value:true});s=await call({op:'status'});const held=ownershipSnapshot(s);
 await call({op:'gpu_destroy'});s=await ready('traffic-theft-device-recovery');assert.deepEqual(ownershipSnapshot(s),held);await call({op:'pause',value:false});
 const slot='hand:2',completed=s.save.completed;s=await call({op:'save',slot});const until=Date.now()+15000;
 while(s.save.busy||s.save.completed===completed){assert(Date.now()<until,'actual owned Source save did not finish');await new Promise(r=>setTimeout(r,20));s=await call({op:'status'});}
 const data=validator.upgrade(JSON.parse(readFileSync(join(profile,'kv-'+Buffer.from('save:'+slot).toString('hex')+'.json'))));
 assert(data&&data.car?.type===sourceProfile.class);assert.equal(data.car.damage,s.game.car.damage);assert.equal(data.car.paint,s.player_vehicle.paint);
 assert(!('id'in data.car)&&!('driver'in data.car)&&!('cabin'in data.car),'runtime capability leaked into Source record');mark('traffic-owned-source-save',s);
 s=await call({op:'interact'});for(let n=0;n<420&&(s.player_vehicle.id||s.game.boarding.play);n++)s=await step({},1);
 assert(!s.game.driving&&!s.player_vehicle.id&&s.player_vehicle.loose_cabins.some(v=>same(v.id,id)&&v.empty));
 assert.equal(s.traffic_take.evictions,counts.evictions+1);assert.equal(s.progress.money,money);
 await c.saved('hand:1');await c.menuReload('traffic-theft-foot-menu-reload');
 return{completed:true,vehicle:id,driver:person,body_handle:body,source_owned_slot:slot,queries,routes,driven_steps:driven,cancelled_entry:true,remount_no_second_driver:true,source_notice:notice,scope:'actual local Traffic, ordinary E/cancel/remount/road drive/cab/recovery/owned Source save/Foot menu and fresh restore; all-map and owned-slot fresh restore remain separate',audio_output_measured:false,performance_qualified:false};
}
// The empty Source tile-car branch is deliberately separate from occupied theft.
// Every target is a real accepted car; E uses the ordinary shared nearest selector.
export function shortestParkedApproach(routes){
 assert(routes.length<=4&&routes.every(r=>Number.isFinite(r.walkLength)&&r.walkLength>=0),'actual local parked candidate bound');
 // The caller already qualified each genuine WalkingWay and egress. Stable
 // ties preserve the established forward/reverse/Source ID ordering.
 return routes.reduce((best,row)=>!best||row.walkLength<best.walkLength?row:best,undefined);
}
export function parkedFrontDoors(row,walker){
 const g=row.entry_geometry;assert(g?.doors?.length<=256,'bounded real Source doors');
 return g.doors.filter(d=>d.real&&[1,2].includes(d.n)).map(d=>({door:d.n,goal:frontDoorPoint({...row,interaction_geometry:{...g,doors:[d]}},walker)})).sort((a,b)=>Math.hypot(a.goal[0]-walker.x,a.goal[1]-walker.y)-Math.hypot(b.goal[0]-walker.x,b.goal[1]-walker.y));
}
export function parkedCancelBackoff(walker,goal){
 const dx=walker.x-goal[0],dy=walker.y-goal[1],d=Math.hypot(dx,dy);assert(Number.isFinite(d));
 // Source Walk becomes Open inside .08 m. Keep a real ordinary foot approach
 // for the cancellation assertion; never alter a native boarding phase.
 return d>=.3?null:[goal[0]+(d?dx/d:Math.cos(walker.h))*.65,goal[1]+(d?dy/d:Math.sin(walker.h))*.65];
}
export async function parkedFootState(s,call,step){
 if(s.game.driving){
  for(let n=0;speed(s)>.1&&n<360;n++)s=await step({handbrake:true},1);
  assert(speed(s)<.1,'actual controlled car did not stop');s=await call({op:'interact'});
  for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)s=await step({},1);
 }
 assert(!s.game.driving&&!s.game.boarding.play&&s.game.walker.flight==null,'ordinary on-foot parked setup required');return s;
}
// Finite observer preflight for an already adjacent real front door. Source E
// still owns the nearest-car/door choice and the complete native Walk animation.
export function adjacentParkedEntry(s,row,goal){
 const w=s.game.walker,from=[w.x,w.y],d=Math.hypot(goal[0]-w.x,goal[1]-w.y);
 const fail=reason=>({ready:false,reason,distance:d});
 if(!(Number.isFinite(d)&&d<=1&&w.down<=0&&w.flight==null))return fail('not a settled adjacent foot actor');
 if(s.physics.scene.detached!==0)return fail('detached prop clearance is not captured');
 const egress=parkedEgress(s,row);if(!egress.logical_complete||egress.unknown.length)return fail('incomplete actual body census');
 const source=sourceRoadProfile(row),node=s.physics.r2.nearby_four_wheel.find(b=>same(b.id,row.id));
 if(!source||!node)return fail('adjacent car has no admitted finite body');roadState(s,node,source);
 const m=node.readback.model,g=row.entry_geometry,co=Math.cos(row.h),si=Math.sin(row.h),bounds=[Infinity,Infinity,-Infinity,-Infinity];
 const local=p=>{const x=p[0]-m[3][0],y=p[1]+m[3][2];return[x*co+y*si,-x*si+y*co];};
 for(const x of[-g.length/2,g.length/2])for(const y of[0,source.spec.height])for(const z of[-g.width/2,g.width/2]){
  const p=local([m[3][0]+m[0][0]*x+m[1][0]*y+m[2][0]*z,-m[3][2]-m[0][2]*x-m[1][2]*y-m[2][2]*z]);
  bounds[0]=Math.min(bounds[0],p[0]);bounds[1]=Math.min(bounds[1],p[1]);bounds[2]=Math.max(bounds[2],p[0]);bounds[3]=Math.max(bounds[3],p[1]);
 }
 let minimum=Infinity;const pad=.3+d/16;
 for(let i=0;i<=8;i++){const p=local([from[0]+(goal[0]-from[0])*i/8,from[1]+(goal[1]-from[1])*i/8]);minimum=Math.min(minimum,Math.hypot(Math.max(bounds[0]-p[0],0,p[0]-bounds[2]),Math.max(bounds[1]-p[1],0,p[1]-bounds[3])));}
 if(minimum<=pad)return fail('actual target body crosses the local foot corridor');
 const gap=(x,y)=>{const dx=goal[0]-from[0],dy=goal[1]-from[1],t=d?Math.max(0,Math.min(1,((x-from[0])*dx+(y-from[1])*dy)/(d*d))):0;return Math.hypot(x-from[0]-t*dx,y-from[1]-t*dy);};
 const bodyRadius=Math.max(...bodyCatalogue.map(p=>Math.hypot(p.geometry.length/2,p.geometry.width/2,p.spec.height)));
 const envelope=Math.hypot(4+g.length/2,g.width/2+.25)+sourceBodyRadius+.25;
 if(Math.hypot(w.x-row.x,w.y-row.y)+d+bodyRadius+.3>=envelope)return fail('local foot path exceeds independently checked body envelope');
 let checked=0;for(const body of parkingBodyRows(s,row).values()){
  assert(++checked<=4096,'bounded actual body census');const g=body.geometry;if(!g){if(Math.hypot(body.x-row.x,body.y-row.y)>envelope)continue;return fail('unlocated actual body geometry');}
  const profiles=bodyCatalogue.filter(p=>p.geometry.length===g.length&&p.geometry.width===g.width);
  const radius=profiles.length?Math.max(...profiles.map(p=>Math.hypot(g.length/2,g.width/2,p.spec.height))):bodyRadius;
  if(gap(body.x,body.y)<=radius+.3)return fail('another actual body crosses the local foot corridor');
 }
 const people=[...(s.crowd?.state?.poses??[]),...(s.police?.runtime?.officers??[]).map(p=>({x:p.point[0]??p.point.x,y:p.point[1]??p.point.y}))];
 if(people.some(p=>!Number.isFinite(p.x)||!Number.isFinite(p.y)||gap(p.x,p.y)<1))return fail('actual person or unknown pose in local foot corridor');
 return{ready:true,distance:d,samples:9,target_minimum:minimum,required_clearance:pad,checked_bodies:checked,scope:'same accepted finite pose and complete local body census; ordinary E owns admission'};
}
async function adjacentSurface(call,s,from,to){
 const level=s.game.walker_support.level,n=Math.max(1,Math.ceil(Math.hypot(to[0]-from[0],to[1]-from[1])/.25));assert(n<=4,'adjacent surface query bound');let queries=0;
 for(let i=0;i<=n;i++)for(const[dx,dy]of[[0,0],[.3,0],[-.3,0],[0,.3],[0,-.3]]){
  const q=await call({op:'surface',x:from[0]+(to[0]-from[0])*i/n+dx,y:from[1]+(to[1]-from[1])*i/n+dy,level});queries++;
  if(!(q.ready&&q.level===level&&q.cell===0&&Number.isFinite(q.height)))return{ready:false,queries};
 }return{ready:true,queries};
}
export async function observeParked(c,validator){
 const{call,step,mark,shot,ready,profile}=c;let s=await call({op:'status'});check(s);
 const driveStep=c.ownedDriveStep??step;
 const liveAuto=c.movingAutoCheck?{events:[],samples:[],attempts:[],full_status_reads:0,last_attempt_completed:null,last_key:null}:null;
 function autoEvent(state){
  if(!liveAuto)return;
  assert(!state.game.paused&&state.game.driving,'Auto must not pause ordinary moving controls');
  const g=state.settings.graphics,a=g.automatic;
  assert.equal(g.stored.choice,'auto','ordinary moving route lost canonical Auto selection');
  assert.equal(g.last_error,null,'live Auto resource/consumer refusal');
  const key=JSON.stringify([a.enabled,a.accepted,a.requested,a.pending,a.retiring_old_frames]);
  if(key!==liveAuto.last_key){assert(liveAuto.events.length<16,'bounded natural Auto event receipt');liveAuto.events.push({elapsed:state.game.elapsed,steps:state.physics.scene.steps,frames:state.frames,enabled:a.enabled,accepted:a.accepted,requested:a.requested,pending:a.pending,retiring:a.retiring_old_frames});liveAuto.last_key=key;}
 }
 async function sampleAuto(state){
  if(!liveAuto)return state;autoEvent(state);
  const t=state.settings.graphics.auto_frame_timing,previous=liveAuto.samples.at(-1);
  if(liveAuto.samples.length>=2||t?.completed===liveAuto.last_attempt_completed||!movingAutoCandidate(state,previous))return state;
  assert(liveAuto.full_status_reads<8,'bounded full moving-Auto samples did not admit two completed callbacks: '+JSON.stringify(liveAuto));
  liveAuto.full_status_reads++;liveAuto.last_attempt_completed=t.completed;
  const full=await call({op:'status'});owned(full,id,body);autoEvent(full);
  const sample=movingAutoSample(full,previous);liveAuto.attempts.push({steps:full.physics.scene.steps,elapsed:full.game.elapsed,speed:speed(full),completed:full.settings.graphics.auto_frame_timing?.completed??null,pending:full.settings.graphics.automatic.pending,retiring:full.settings.graphics.automatic.retiring_old_frames,active:full.settings.graphics.auto_frame_timing?.active??false,samples:full.settings.graphics.auto_frame_timing?.sample_count??0,latest:full.settings.graphics.auto_frame_timing?.latest?.frame??null,admitted:!!sample});if(sample)liveAuto.samples.push(sample);
  return full;
 }
 assert(s.parking?.live?.accepted>0&&!s.parking.error,'actual accepted Source parked cohort absent');
 const census=structuredClone(s.parking.live);mark('source-parked-accepted-census',s);
 s=await parkedFootState(s,call,step);const queries=[],approaches=[];
 const choices=(s.parking.live.nearby??[]).slice(0,4).flatMap(row=>{
  const source=sourceRoadProfile(row);if(!source||row.stopped_import||!row.entry_geometry||row.level!==s.game.walker_support.level||Math.hypot(row.vx,row.vy)>.1)return[];
  const egress=parkedEgress(s,row,parkedStreet(c.data,c.index,row));if(!egress.ready){queries.push({id:row.id,egress});return[];}
  return[{row,source,egress,doors:parkedFrontDoors(row,s.game.walker)}];
 }).sort((a,b)=>a.egress.reverse-b.egress.reverse||a.row.distance-b.row.distance||key(a.row.id).localeCompare(key(b.row.id)));
 for(const candidate of choices)for(const {door,goal}of candidate.doors){
  const {row}=candidate,local=adjacentParkedEntry(s,row,goal);
  if(local.ready){const surface=await adjacentSurface(call,s,[s.game.walker.x,s.game.walker.y],goal);queries.push({id:row.id,door,goal,egress:candidate.egress,local,surface});if(surface.ready){approaches.push({...candidate,door,goal,local,walkLength:local.distance});break;}continue;}
  const q=await call({op:'walk_route',x:goal[0],y:goal[1]});
  queries.push({id:row.id,door,goal,egress:candidate.egress,state:q.walk_route?.state,length:q.walk_route?.length,gap:q.walk_route?.gap});
  if(q.walk_route?.state==='ready'&&q.walk_route.gap<=1.5&&q.walk_route.length+q.walk_route.start_gap<=20){usableWalk(q,goal,1.5);approaches.push({...candidate,door,goal,walkLength:q.walk_route.length});break;}
 }
 const selected=shortestParkedApproach(approaches);
 assert(selected,'no real local accepted parked car has a finite body and ordinary walking route: '+JSON.stringify(queries));
 const{id}=selected.row;mark('source-parked-approach-selected',{...s,parked_approach:{id,goal:selected.goal,walk_length:selected.walkLength,egress:selected.egress,queries}});if(!selected.local)await walkSourceRoute(c,{goal:selected.goal,label:'ordinary-empty-source-tile-car',endpointGap:1.5,arrived:s=>Math.hypot(s.game.walker.x-selected.goal[0],s.game.walker.y-selected.goal[1])<.3,guard:check});
 s=await call({op:'status'});
 const current=s.parking.live.nearby.find(p=>same(p.id,id));assert(current,'actual selected parked car retired before approach');
 // Rapier may have settled/contact-moved the same parked body during the
 // ordinary foot approach. Cancellation belongs to its current real door.
 selected.goal=parkedFrontDoors(current,s.game.walker).find(p=>p.door===selected.door).goal;
 const backoff=parkedCancelBackoff(s.game.walker,selected.goal);
 if(backoff){
  const local=adjacentParkedEntry(s,current,backoff),surface=local.ready&&await adjacentSurface(call,s,[s.game.walker.x,s.game.walker.y],backoff);
  assert(local.ready&&surface.ready,'ordinary cancellation backoff has no proven finite body/support corridor');
  await c.walkTo(backoff,'source-parked-cancel-backoff');s=await call({op:'status'});assert(!parkedCancelBackoff(s.game.walker,selected.goal),'ordinary backoff did not retain a real Walk approach');
  mark('source-parked-cancel-backoff',{...s,parked_approach:{id,goal:selected.goal,backoff,local,surface}});
 }
 const node=s.physics.r2.nearby_four_wheel.find(b=>same(b.id,id));assert(node,'actual chosen parked body disappeared');
 roadState(s,node,selected.source);const body=structuredClone(node.body_handle),evictions=s.traffic_take.evictions,notice=structuredClone(s.police.runtime?.last_notice),money=s.progress.money;
 s=await call({op:'interact'});assert(same(s.player_vehicle.id,id)&&s.game.boarding.play?.phase==='walk','ordinary nearest E did not select the actual empty parked car');
 s=await call({op:'interact'});for(let n=0;n<600&&s.game.boarding.play;n++)s=await step({},1);
 assert(!s.game.driving&&!s.player_vehicle.id&&!s.game.boarding.play);assert.equal(s.traffic_take.evictions,evictions);assert.deepEqual(s.police.runtime?.last_notice,notice);
 assert(s.parking.live.nearby.some(p=>same(p.id,id)&&!p.logical),'cancelled approach lost actual tile association');
 s=await call({op:'interact'});assert(same(s.player_vehicle.id,id));for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++)s=await step({},1);owned(s,id,body);
 assert(!s.parking.live.nearby.some(p=>same(p.id,id)),'actual takeSeat retained tile-owned car');assert.equal(s.traffic_take.evictions,evictions);assert.deepEqual(s.police.runtime?.last_notice,notice);
 const beforeReset=ownershipSnapshot(s);await expectControlledResetRefusal(call);s=await call({op:'status'});assert.deepEqual(ownershipSnapshot(s),beforeReset);
 const egressStart=[s.game.car.x,s.game.car.y],egressDamage=s.game.car.damage;
 let egress=parkedEgress(s,{...s.game.car,id},parkedStreet(c.data,c.index,s.game.car));assert(egress.ready,'actual selected parked car lost its bounded egress: '+JSON.stringify(egress));
 const egressControls=[];let egressSteps=0;
 if(egress.reverse){
  const goal=[s.game.car.x-Math.cos(s.game.car.h)*egress.reverse,s.game.car.y-Math.sin(s.game.car.h)*egress.reverse];
  const egressProof={start:egressStart,goal,proof:egress,controls:egressControls,last:null};mark('source-parked-reverse-egress-start',{...s,parked_egress:egressProof});
  let best=0,lastProgress=0;
  while(Math.hypot(s.game.car.x-goal[0],s.game.car.y-goal[1])>.2){
   owned(s,id,body);assert.equal(s.game.car.damage,egressDamage,'ordinary reverse egress damaged the actual car');
   const clear=parkedEgress(s,{...s.game.car,id}),left=Math.hypot(s.game.car.x-goal[0],s.game.car.y-goal[1]);
   parkedReverseClearance(s,{...s.game.car,id},egress,clear,left);
   assert(egressSteps<720&&egressSteps-lastProgress<180,'ordinary reverse egress made no bounded physical progress');
   const control=pursuit(s,1,egressStart,[egressStart,goal],{wheelbase:selected.source.axles.front-selected.source.axles.rear,radius:selected.source.spec.radius,cruise:.8,turnSpeed:.8,arrival:.2,lookahead:3,reverse:true});
   assert(!control.reached,'reverse pursuit ended outside actual goal');
   egressProof.last={steps:egressSteps,input:control.input,point:[s.game.car.x,s.game.car.y],remaining:left,clearance:clear};
   if(egressControls.length<8&&egressSteps%60===0)egressControls.push({steps:egressSteps,input:control.input,point:[s.game.car.x,s.game.car.y],remaining:left});
   s=await driveStep(control.input,1);owned(s,id,body);egressSteps++;
   const progress=Math.hypot(s.game.car.x-egressStart[0],s.game.car.y-egressStart[1]);assert(progress<=4.75,'ordinary reverse egress exceeded its bounded stop distance');
   if(progress>best+.1){best=progress;lastProgress=egressSteps;}
  }
  for(let n=0;speed(s)>.1&&n<180;n++){s=await step({handbrake:true},1);owned(s,id,body);assert.equal(s.game.car.damage,egressDamage);}
  assert(speed(s)<.1,'ordinary reverse egress failed to stop');assert(Math.hypot(s.game.car.x-egressStart[0],s.game.car.y-egressStart[1])<=4.75,'reverse braking exceeded bounded egress distance');
  if(s.brief_owned_drive)s=await call({op:'status'});
  mark('source-parked-reverse-egress-complete',{...s,parked_egress:{start:egressStart,goal,steps:egressSteps,controls:egressControls,point:[s.game.car.x,s.game.car.y]}});
 }
 const routes=medicalDriveTargets(c.data,c.index,s);let way;for(const target of routes.targets){let q;for(let n=0;n<120;n++){q=await call({op:'drive_route',x:target.point[0],y:target.point[1]});if(['ready','no_route'].includes(q.drive_route.state))break;s=await step({handbrake:true},1);}if(q.drive_route.state==='ready'&&q.drive_route.reached&&q.drive_route.gap<=3&&q.drive_route.length>=20&&q.drive_route.length<=180){way=usableWay(q,target.point,3);routes.selected=target;routes.record=c.recordRoute?.(q.drive_route);break;}}
 assert(way,'no actual local Source road for empty parked car');let segment=1,driven=0;const anchor=[s.game.car.x,s.game.car.y],driveControls=[];let lastProgress=0,best=Infinity;const driveProof={anchor,routes,points:way.points.length,first:way.points.slice(0,4),controls:driveControls,last:null,initial_device_generation:s.graphics?.generation??null,auto_samples:[]};
 mark('source-parked-actual-road-plan',{...s,parked_drive:driveProof});
 while(segment<way.points.length&&driven<3600){const control=pursuit(s,segment,anchor,way.points,{wheelbase:selected.source.axles.front-selected.source.axles.rear,radius:selected.source.spec.radius,cruise:4,turnSpeed:1.2,arrival:2.5,earlyCornerBrake:true});if(control.reached){segment++;best=Infinity;lastProgress=driven;continue;}const count=parkedCruiseSteps(s,id,way.points[segment],control.input,Math.min(6,3600-driven));if(driveControls.length<8&&driven%60<count)driveControls.push({steps:driven,count,input:control.input,point:[s.game.car.x,s.game.car.y],target:way.points[segment]});s=await driveStep(control.input,count);owned(s,id,body);if(liveAuto)s=await sampleAuto(s);if(driveProof.auto_samples.length<2){const sample=parkedAutoSample(s,driveProof.auto_samples.at(-1));if(sample)driveProof.auto_samples.push(sample);}driven+=count;assert(Number.isFinite(s.game.car.damage),'actual driven car damage invalid');const remaining=Math.hypot(s.game.car.x-way.points[segment][0],s.game.car.y-way.points[segment][1]);driveProof.last={steps:driven,count,input:control.input,point:[s.game.car.x,s.game.car.y],segment,remaining};if(remaining<best-.25){best=remaining;lastProgress=driven;}assert(driven-lastProgress<300,'ordinary parked road drive is physically obstructed: '+JSON.stringify({id,segment,point:[s.game.car.x,s.game.car.y],target:way.points[segment],egress:parkedEgress(s,{...s.game.car,id})}));}
 assert(segment===way.points.length&&Math.hypot(s.game.car.x-anchor[0],s.game.car.y-anchor[1])>10);for(let n=0;speed(s)>.1&&n<360;n++)s=await step({handbrake:true},1);assert(speed(s)<.1);
 // Reuse the proven ordinary departure before the optional long journey; the
 // default cab/save/menu/fresh lifecycle continues after returning this car.
 let district=null;if(c.districtJourney){s=await call({op:'status'});owned(s,id,body);district=await c.districtJourney({...c,districtDeparture:{id:structuredClone(id),body:structuredClone(body),epoch:s.physics.epoch,sequence:s.physics.scene.steps,point:[s.game.car.x,s.game.car.y],anchor,steps:driven,route:routes.record}});assert(district.complete,'actual taken-car district journey incomplete');s=await call({op:'status'});owned(s,id,body);}
 for(const view of['third','eye','overhead']){s=await shot('source-parked-owned-'+view,view);owned(s,id,body);if(view==='eye')assert.equal(s.cockpit.refusal,null);}
 if(liveAuto){
  assert.equal(liveAuto.samples.length,2,'two admitted moving Source Auto callback/resource samples were not observed: '+JSON.stringify(liveAuto));
  const publications=liveAuto.events.filter((e,i)=>i>0&&e.accepted!==liveAuto.events[i-1].accepted);
  s=await call({op:'status'});owned(s,id,body);acceptedRenderSamples(s);
  mark('source-live-auto-complete',{...s,parked_drive:{...driveProof,live_auto:liveAuto}});
  return{completed:true,branch:'live_unpaused_auto',census,vehicle:id,body_handle:body,cancelled_entry:true,egress:{steps:egressSteps,start:egressStart,proof:egress,controls:egressControls},routes,driven_steps:driven,drive_controls:driveControls,live_auto:liveAuto,natural_publications:publications,selection_and_live_samples_qualified:true,async_transition_qualified:liveAuto.samples[0].automatic.accepted!==liveAuto.samples[1].automatic.accepted,auto_cancellation_qualified:false,final_auto:structuredClone(s.settings.graphics.automatic),final_source:{epoch:s.physics.epoch,steps:s.physics.scene.steps,elapsed:s.game.elapsed,paused:s.game.paused,driving:s.game.driving},performance_qualified:false,scope:'same authentic E/cancel/remount, reverse and guarded Source-road drive; actual unpaused Auto callbacks/current resources. Natural transitions only if observed; accepted full manual/save/recovery lifecycle reused, not repeated.'};
 }
 await call({op:'pause',value:true});s=await call({op:'status'});const held=ownershipSnapshot(s);await call({op:'gpu_destroy'});s=await ready('source-parked-device-recovery');assert.deepEqual(ownershipSnapshot(s),held);await call({op:'pause',value:false});
 const slot='hand:2',completed=s.save.completed;s=await call({op:'save',slot});const until=Date.now()+15000;while(s.save.busy||s.save.completed===completed){assert(Date.now()<until,'actual parked Source save did not finish');await new Promise(r=>setTimeout(r,20));s=await call({op:'status'});}
 const data=validator.upgrade(JSON.parse(readFileSync(join(profile,'kv-'+Buffer.from('save:'+slot).toString('hex')+'.json'))));assert(data&&data.car?.type===selected.source.class);assert.equal(data.car.damage,s.game.car.damage);assert.equal(data.car.paint,s.player_vehicle.paint);for(const field of['id','driver','cabin','external_stop','stopped_import'])assert(!(field in data.car),'runtime authority leaked into Source record');
 s=await call({op:'interact'});for(let n=0;n<420&&(s.player_vehicle.id||s.game.boarding.play);n++)s=await step({},1);assert(!s.game.driving&&!s.player_vehicle.id&&s.player_vehicle.loose_cabins.some(v=>same(v.id,id)&&v.empty));
 const resetEpoch=s.physics.epoch,resetProof=takenResetProof(s,id),probe=s.parking.live.nearby.find(p=>!p.logical&&!p.stopped_import),probeId=probe?.id;
 const inspect=async(query,epoch)=>sourceVehicleInspection(await call({op:'source_vehicle',slot:query.slot,generation:query.generation}),query,epoch);
 const takenBefore=await inspect(id,resetEpoch);assert(takenBefore.motion&&!takenBefore.parking,'genuinely taken owner must be unlinked before R');
 const probeBefore=probeId?await inspect(probeId,resetEpoch):null;let probeProof=null;
 if(probeBefore){assert(probeBefore.parking?.linked,'untaken probe lost its actual Source association before R');assert.equal(probeBefore.parking.damage,probe.damage);probeProof={id:probeId,point:probeBefore.parking.point,ticket:probeBefore.parking.ticket,damage:probe.damage,epoch:resetEpoch,witness:null};}
 s=await call({op:'reset'});assert(!s.error,'diagnostic relocation refused a safe owner boundary');
 const takenAtReset=await inspect(id,s.physics.epoch);assert(takenAtReset.motion&&!takenAtReset.parking,'diagnostic relocation must first preserve the actual unlinked taken owner');
 if(probeId){const actual=await inspect(probeId,s.physics.epoch);assert(actual.parking?.linked,'diagnostic relocation must first preserve the actual untaken Source owner');assert.equal(actual.parking.damage,probe.damage);}
 assert(s.motion.body_states.some(p=>same(p.id,id)),'diagnostic relocation synchronously lost the taken same-ID owner');sampleTakenReset(s,resetProof);
 for(let n=0;n<1800&&(s.stopped_scene?.pending_reset||s.stopped_scene?.picture||s.physics.epoch!==resetEpoch+1||!s.physics.r2_ready);n++)s=await step({handbrake:true},1,{onReply:reply=>{sampleTakenReset(reply,resetProof);if(probeProof&&reply.physics?.epoch===resetEpoch+1&&(reply.traffic?.state?.retired_source_ids??[]).some(id=>same(id,probeId)))probeProof.witness??={epoch:reply.physics.epoch,id:probeId};}});
 check(s);assert.equal(s.physics.epoch,resetEpoch+1);assert(!s.stopped_scene?.pending_reset&&!s.stopped_scene?.picture&&s.physics.r2_ready);const takenAfter=await inspect(id,resetEpoch+1);assert(!takenAfter.parking,'diagnostic relocation returned the genuinely taken car to a Source home');assert.equal(Boolean(takenAfter.motion),s.motion.body_states.some(p=>same(p.id,id)),'taken actual-owner query differs from complete Motion body-state diagnostic');
 if(takenAfter.retired)sampleTakenReset({...s,traffic:{state:{retired_source_ids:[takenAfter.retired]}}},resetProof);
 const resetIdentity=verifyTakenReset(s,resetProof);
 const resetUntaken=probeProof?verifyUntakenReset(s,probeProof,await inspect(probeId,resetEpoch+1)):null;
 assert.equal(s.traffic_take.evictions,evictions);assert.equal(s.progress.money,money);mark('source-parked-diagnostic-reset-and-save',s);
 await c.saved('hand:1');await c.menuReload('source-parked-foot-menu-reload');
 return{completed:true,branch:'ordinary_empty_source_tile_car',...(district?{district}:{}),census,vehicle:id,body_handle:body,source_owned_slot:slot,queries,routes,driven_steps:driven,egress:{steps:egressSteps,start:egressStart,proof:egress,controls:egressControls},drive_controls:driveControls,moving_auto_samples:driveProof.auto_samples,cancelled_entry:true,empty_car_no_crime:true,scene_reset:resetEpoch+1,diagnostic_relocation:true,reset_identity:resetIdentity,reset_untaken:resetUntaken,untaken_reset_probe:probeId??null,scope:'actual accepted parked four-wheel E/cancel/remount/road/cab/GPU/Source-save/Native diagnostic relocation/Source menu/fresh; occupied theft remains separate; natural pavement departures and parked Moto device interaction remain pending',performance_qualified:false};
}
// Optional ordinary extension of the same city runner. It observes actual Source
// cadence and current actors; no placement, timer edit, heat or NPC controls.
export async function observePavement(c){
 const{call,step,mark,shot}=c;let s=await call({op:'status'});check(s);
 assert(s.parking?.live?.departures,'actual pavement scheduler absent');
 s=await parkedFootState(s,call,step);
 const before=s.parking.live.departures.departed,started=s.game.elapsed;
 const preflight=[];let station,departure=null;
 const note=state=>{const actual=pavementDeparture(state,before);if(actual&&!departure){departure=actual;mark('source-pavement-actual-departure',state);}return actual;};
 for(const candidate of pavementStations(s)){
  let q=await call({op:'walk_route',x:candidate.goal[0],y:candidate.goal[1],level:candidate.row.level});
  for(let n=0;n<120&&['missing','unready'].includes(q.walk_route?.state);n++){s=await step({},1);check(s);if(note(s))break;q=await call({op:'walk_route',x:candidate.goal[0],y:candidate.goal[1],level:candidate.row.level});}
  if(departure)break;
  preflight.push({id:candidate.row.id,edge:candidate.row.edge,goal:candidate.goal,state:q.walk_route?.state,length:q.walk_route?.length,gap:q.walk_route?.gap});
  if(q.walk_route?.state==='ready'&&q.walk_route.gap<=1.5&&q.walk_route.length<=180){usableWalk(q,candidate.goal,1.5,candidate.row.level);station=candidate;break;}
 }
 assert(departure||station,'pavement fixture has no reachable actual Source candidate station; no cadence wait attempted: '+JSON.stringify({observation:s.parking.live.pavement_observation,preflight}));
 if(!departure){
  const approach={...c,onStep:(before,after,count)=>{c.onStep?.(before,after,count);note(after);}};
  await walkSourceRoute(approach,{goal:station.goal,label:'actual-pavement-observation-station',goalLevel:station.row.level,endpointGap:1.5,arrived:s=>Math.hypot(s.game.walker.x-station.goal[0],s.game.walker.y-station.goal[1])<.3,guard:check,interrupted:note});
 }
 s=await call({op:'status'});check(s);note(s);
 const actual=s.parking.live.pavement_observation.candidates.filter(Boolean).find(row=>row.distance>15&&row.distance<80);
 assert(departure||actual,'actual pavement candidate changed or left Source annulus during ordinary approach: '+JSON.stringify({station,actual,departures:s.parking.live.departures}));
 mark('source-pavement-wait',s);
 for(let n=0;n<180&&s.parking.live.departures.departed===before;n++){s=await step({},30);check(s);}
 assert(s.parking.live.departures.departed===before+1,'no genuine eligible pavement car departed during bounded ordinary observation: '+JSON.stringify({elapsed:s.game.elapsed-started,pavement:s.parking.live.pavement,scheduler:s.parking.live.departures,wait:s.parking.live.wait}));
 const id=structuredClone(s.parking.live.departures.last),profile=s.traffic.state.profiles.find(p=>same(p.id,id));assert(profile?.pavement_driver&&profile.on_pavement,'same parked ID did not become the real occupied pavement Traffic owner');assert(!s.parking.live.nearby.some(p=>same(p.id,id)),'departed car retained a logical parked picture');
 let row=pose(s,id);assert(row,'actual departing Traffic picture absent');const start=[row.x,row.y];let handle;
 for(let n=0;n<600;n++){s=await step({},1);check(s);const p=pose(s,id);assert(p,'departure lost its actual Traffic owner');const body=s.physics.r2.nearby_four_wheel.find(b=>same(b.id,id));assert(body?.body_handle,'natural departure must use finite Rapier authority');if(handle)assert.deepEqual(body.body_handle,handle,'departure replaced its finite chassis');else handle=structuredClone(body.body_handle);row=p;}
 const distance=Math.hypot(row.x-start[0],row.y-start[1]);assert(distance>1,'Source departure did not progress under its real finite controller');assert.equal(s.parking.live.departures.departed,before+1,'one cadence produced more than one departure');mark('source-pavement-same-body-progress',s);for(const view of['third','eye','overhead'])await shot('source-pavement-'+view,view);
 return{completed:true,vehicle:id,body_handle:handle,distance,station:station?{id:station.row.id,edge:station.row.edge,goal:station.goal,preflight}:null,departure_during_approach:departure,ordinary_elapsed:s.game.elapsed-started,scope:'actual Source pavement cadence and same-ID finite Traffic movement; no forced actor, pose, timer, heat or control',performance_qualified:false};
}
