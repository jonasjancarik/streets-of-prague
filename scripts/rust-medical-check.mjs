// A real hurt person is supplied by the existing ordinary rider encounter.
// This observer changes only controls, view, pause, E/X and normal save/menu UI.
import assert from 'node:assert/strict';
import {serviceDents} from './rust-service-dents-check.mjs';
import {readFileSync,statSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {join} from 'node:path';
import {checkLocalR2} from './rust-rapier-r2-local.mjs';
import {pursuit} from './rust-driving-controls.mjs';
import {usableWay} from './rust-taxi-route-check.mjs';
import {riderReceipt,riderRouteCandidate} from './rust-rapier-r2-riders.mjs';
import {actorKey,cyclePoses,validateCycles} from './rust-smoke-cycles.mjs';
const same=(a,b)=>a?.slot===b?.slot&&a?.generation===b?.generation;
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
export function medical(s,{ready=false}={}){
 checkLocalR2(s,{ready:ready&&s.physics?.scene?.steps>0});const m=s.medical;assert(m?.requested,'actual ambulance profile absent');
 assert(!m.error&&!m.gpu_error&&!m.runtime?.fault,'actual medical owner/model fault');
 if(m.render?.body?.buffers>0&&s.car_environment?.renderer?.staged)assert(s.car_environment.renderer.medical_consumer,'Medical material lost the actual shared environment owner');
 const p=s.police;assert(!p?.error&&!p?.gpu_error&&!p?.runtime?.fault&&!p?.arrest?.fault,
  'required clinical police owner/model fault: '+(p?.error??p?.gpu_error??p?.runtime?.fault??p?.arrest?.fault));
 if(m.runtime){assert.equal(m.runtime.profile,'source_ambulance');assert(m.runtime.rigs.length<=4&&m.runtime.crew.length<=1024);const ids=m.runtime.crew.map(p=>p.id.slot);assert.equal(new Set(ids).size,ids.length,'medical full-ID slot duplicated');}
 return m;
}
export function clinicalReady(s){
 const m=medical(s,{ready:true}),p=s.police;
 assert(m.initialized&&m.assets_ready&&!m.loading&&m.runtime,'actual clinical owner/assets unavailable');
 assert(m.render?.body?.buffers>0&&m.render.body.textures>0&&m.render.crew?.buffers>0
  &&m.render.crew.textures>0&&m.render.crew.ids?.length===2,'actual clinical body/two-role render resources unavailable');
 assert(p?.requested&&p.initialized&&p.assets_ready&&p.gpu_ready&&p.runtime,'required clinical police resources unavailable');
 return m;
}
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
// Feasibility of ordinary interception, never a collision prediction. Unlike
// the standalone ejection demo, clinical care needs Source's >9m/s injury.
export function medicalApproach(car,p){
 const dx=p.x-car.x,dy=p.y-car.y,distance=Math.hypot(dx,dy);
 if(!p.rider||p.level!==0||!Number.isFinite(distance)||distance<4||distance>220)return null;
 const radial=(p.vx*dx+p.vy*dy)/distance;
 if(!Number.isFinite(radial)||radial>=-1)return null; // Do not chase a departing old position.
 const time=Math.min(12,distance/(14-radial));
 return{distance,radial,time,goal:[p.x+p.vx*time,p.y+p.vy*time]};
}
export async function observeMedicalPatient({call,step,mark,parkingTurn}){
 let s=await call({op:'status'});clinicalReady(s);validateCycles(s);
 assert(s.game.driving&&!s.game.boarding.play,'clinical setup requires ordinary occupied Hatch');
 const start=[s.game.car.x,s.game.car.y],routes=[];let ticks=0,queries=0,target=null,way=null,segment=1,
  accepted=null,nextPlan=0,turned=false,lastControl=null;
 const until=Date.now()+120000,patientFound=new Error('actual injured patient found during ordinary route alignment');
 async function advance(input={},n=1){
  assert(ticks+n<=5400&&Date.now()<until,'bounded ordinary clinical interception exhausted');
  const before=new Map(cyclePoses(s).filter(p=>p.rider).map(p=>[actorKey(p),structuredClone(p)]));
  lastControl={input,point:[s.game.car.x,s.game.car.y],target:target?.id};
  s=await step(input,n);ticks+=n;medical(s,{ready:true});validateCycles(s);
  for(const event of s.cycles.contacts.events){
   if(!event.external)continue;
   const old=before.get(actorKey({id:event.car}));assert(old,'actual patient contact lost its pre-step full ID');
   const person=s.crowd.state.poses.find(p=>same(p.id,event.person));
   if(person?.hurt===null||person?.hurt===undefined)continue;
   assert(!accepted,'clinical setup produced a second injured ejection');
   accepted=riderReceipt(s,old,event,{foregroundOnly:false});
   assert(accepted.solved.closing_speed>9&&accepted.person.state==='down','real rider ejection did not cross Source injury threshold');
  }
  return s;
 }
 try{
  while(!accepted){
   const live=target&&(s.traffic.cycle_poses??[]).find(p=>same(p.id,target.id)&&p.rider);
   if(target&&!live){target=null;way=null;}
   if(ticks>=nextPlan){
    // Replan from actual current poses. A far route to an old rider point is
    // never followed to completion while that rider leaves on another road.
    const candidates=(s.traffic.cycle_poses??[]).map(p=>({p,a:medicalApproach(s.game.car,p)}))
     .filter(c=>c.a).sort((a,b)=>a.a.time-b.a.time);
    target=null;way=null;
    for(const {p,a}of candidates){
     assert(++queries<=48,'bounded clinical actual-route queries exhausted');
     const q=await call({op:'drive_route',x:a.goal[0],y:a.goal[1]});medical(q,{ready:true});
     const checked=riderRouteCandidate(q,a.goal),w=checked.way;
     const eta=w?w.length/7.5+2:null;
     const miss=w?Math.hypot(p.x+p.vx*eta-w.points.at(-1)[0],p.y+p.vy*eta-w.points.at(-1)[1]):null;
     const rejection=checked.rejection??(w.length>220?'route_too_long':!w.levels.every(l=>l===0)?'layered_route':miss>35?'moving_target_unreachable':null);
     routes.push({id:p.id,point:[p.x,p.y],velocity:[p.vx,p.vy],approach:a,route:checked.summary,eta,miss,rejection});
     if(rejection)continue;
     target=p;way=w;segment=1;break;
    }
    nextPlan=ticks+120;
    if(!target){await advance({handbrake:true},1);continue;}
    const a=way.points[0],b=way.points[1],angle=wrap(Math.atan2(b[1]-a[1],b[0]-a[0])-s.game.car.h);
    if(Math.abs(angle)>Math.PI*.75&&!turned){
     turned=true;
     try{s=await parkingTurn(s,async(input,count=1)=>{for(let n=0;n<count;n++){await advance(input);if(accepted)throw patientFound;}return s;});}
     catch(error){if(error!==patientFound)throw error;}
     if(accepted)break;
     target=null;way=null;nextPlan=ticks;continue;
    }
   }
   if(!target){await advance({handbrake:true},1);continue;}
   const p=(s.traffic.cycle_poses??[]).find(p=>same(p.id,target.id)&&p.rider);
   if(!p){target=null;continue;}
   const c=s.game.car,d=Math.hypot(p.x-c.x,p.y-c.y),angle=wrap(Math.atan2(p.y-c.y,p.x-c.x)-c.h);
   let control;
   if(d<40&&Math.abs(angle)<Math.PI/3){
    const radial=((p.x-c.x)*p.vx+(p.y-c.y)*p.vy)/Math.max(d,.01),lead=Math.min(2,d/Math.max(4,14-radial));
    control=pursuit(s,0,[c.x,c.y],[[p.x+p.vx*lead,p.y+p.vy*lead]],{
     wheelbase:c.axles.front-c.axles.rear,radius:c.physical_spec.radius,cruise:14,turnSpeed:4,arrival:.05});
    nextPlan=Math.max(nextPlan,ticks+30);
   }else{
    control=pursuit(s,segment,[c.x,c.y],way.points,{wheelbase:c.axles.front-c.axles.rear,
     radius:c.physical_spec.radius,cruise:10,turnSpeed:2,arrival:2,earlyCornerBrake:true});
    if(control.reached){segment++;if(segment===way.points.length){target=null;nextPlan=ticks;}continue;}
   }
   await advance(control.input);
  }
  mark('medical-real-injured-rider',s);
  for(let n=0;n<360&&speed(s)>.1;n++)s=await step({handbrake:true},1);
  assert(speed(s)<.1,'ordinary clinical brakes did not stop');
  s=await call({op:'interact'});assert.equal(s.game.boarding.play?.kind,'out');
  for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)s=await step({handbrake:true},1);
  clinicalReady(s);assert(!s.game.driving&&!s.game.boarding.play);
  const person=s.crowd.state.poses.find(p=>same(p.id,accepted.event.person));
  assert(person?.hurt!==null&&person?.hurt!==undefined&&person.state==='down','same real injured patient disappeared before clinical care');
  return{patient:person.id,receipt:{start,accepted,routes,steps:ticks,forced_encounter:false}};
 }catch(error){
  const detail='\nMedical patient setup '+JSON.stringify({start,ticks,queries,target:target?.id,routes,lastControl,
   riders:(s.traffic.cycle_poses??[]).filter(p=>p.rider).map(p=>({id:p.id,point:[p.x,p.y],velocity:[p.vx,p.vy],approach:medicalApproach(s.game.car,p)})),accepted});
  error.stack=(error.stack??error.message)+detail;throw error;
 }
}
function owned(s,id){medical(s,{ready:true});assert(same(s.player_vehicle.id,id)&&s.game.car.class==='ambulance');assert(!s.medical.runtime.rigs.some(r=>same(r.id,id)),'service retained a second body authority');assert(s.game.car.physical==null);const v=s.physics.r2.owned_four_wheel;assert(same(v?.id,id)&&v.class==='ambulance');const w=v.readback?.motion;assert(w?.owner===s.physics.epoch&&w.sequence===s.physics.scene.steps&&w.wheel_count===4);assert.equal(s.game.car.physical_spec.mass,3200);assert(w.wheel_rotation.length===4&&w.wheel_rotation.every(Number.isFinite));return s;}
export function medicalDriveTargets(data,index,s){
 const c=s.game.car,ij=[c.x,c.y].map((v,i)=>Math.floor((v+index.origin[i])/index.tile));
 const file=join(data,`tiles/${ij[0]}_${ij[1]}.json`);assert(statSync(file).size<=2*1024*1024,'bounded actual clinical road tile');
 const raw=readFileSync(file),edges=JSON.parse(raw).drive;assert(Array.isArray(edges)&&edges.length<=8192);
 const targets=new Map();for(const e of edges){assert(e.pts?.length>=2);for(const point of[e.pts[0],e.pts.at(-1)]){
  assert(point.length===2&&point.every(Number.isFinite));const dx=point[0]-c.x,dy=point[1]-c.y,d=Math.hypot(dx,dy),forward=(dx*Math.cos(c.h)+dy*Math.sin(c.h))/Math.max(d,1);
  if(d<20||d>150||forward<.2||e.bridge||e.tunnel)continue;
  const key=point.join(',');if(!targets.has(key))targets.set(key,{point,edge:e.id,score:d+40*(1-forward)});
 }}
 return{tile:ij,sha256:createHash('sha256').update(raw).digest('hex'),targets:[...targets.values()].sort((a,b)=>a.score-b.score||a.edge.localeCompare(b.edge)).slice(0,6)};
}
export async function observeMedical(context,patient,validator){
 const{call,step,shot,mark,walkTo,profile,data:mapData,index}=context;let s=await call({op:'status'});medical(s);assert(!s.game.driving&&!s.game.boarding.play,'clinical continuation uses the real exited player');
 let rig=null,ticks=0;const patientPoint=()=>s.crowd.state.poses.find(p=>same(p.id,patient));
 clinicalReady(s);assert(patientPoint()?.hurt!==null&&patientPoint()?.hurt!==undefined&&patientPoint()?.state==='down','same real fallen patient is not injured');
 const before=structuredClone(s.medical.runtime.totals);
 while(!rig||rig.phase!=='work'||rig.speed>.2){assert(ticks<7200,'genuine ambulance did not arrive');s=await step({},6);ticks+=6;medical(s);assert(!s.police?.arrest?.active,'real police arrested player before clinical observation');rig=s.medical.runtime.rigs.find(r=>same(r.patient,patient));}
 assert(rig.entry_points.length===2&&rig.entry_points.flat().every(Number.isFinite));const id=structuredClone(rig.id);
 // Stand at a genuine reachable logical door while the real medics work; this
 // avoids racing a vehicle that has already departed after treating someone.
 const point=rig.entry_points.toSorted((a,b)=>Math.hypot(a[0]-s.game.walker.x,a[1]-s.game.walker.y)-Math.hypot(b[0]-s.game.walker.x,b[1]-s.game.walker.y))[0];
 s=await walkTo(point,'medical-real-door');rig=s.medical.runtime.rigs.find(r=>same(r.id,id));assert(rig,'actual ambulance departed before ordinary door approach');
 const crew=s.medical.runtime.crew.filter(m=>same(m.car,id));assert.equal(crew.length,2,'actual two-person crew absent');const crewIds=crew.map(m=>structuredClone(m.id));
 await call({op:'pause',value:true});for(const view of['third','eye','overhead']){const p=await shot('medical-attending-'+view,view);medical(p,{ready:true});assert(p.capture_draw.ambulance_instances>0&&p.capture_draw.medical_person_instances>=2,'complete actual body/uniform draws absent');for(const m of crew){const key=m.id.generation*2**32+m.id.slot+3;assert(p.medical.render.crew.ids[m.member]?.includes(key),'Source member was not drawn with its actual male10/female05 role bank');}}await call({op:'pause',value:false});
 let outcome=null;
 for(let n=0;n<3600&&!outcome;n++){s=await step({},1);ticks++;medical(s);const p=patientPoint();const totals=s.medical.runtime.totals;if(p&&p.hurt===null&&totals.revived>before.revived)outcome='revived';else if(!p&&totals.loaded>before.loaded)outcome='carried';}
 assert(outcome,'same patient clinical callback did not complete');mark('medical-same-patient-'+outcome,s);
 // E invokes Source take before the normal entry action. No actor is moved or
 // replaced by the observer; an unavailable real door remains a real failure.
 s=await call({op:'interact'});assert(same(s.player_vehicle.id,id),'ordinary E selected another actual body');
 for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++)s=await step({handbrake:true},1);
 owned(s,id);assert(crewIds.every(id=>s.medical.runtime.crew.some(m=>same(m.id,id)&&m.chase>0)),'same crew did not begin genuine theft chase');
 for(const expected of['siren','off','lights']){s=await call({op:'pad_step',connected:true,focused:true,axes:[0,0,0,0],buttons:1<<11,triggers:[0,0],count:1});s=await call({op:'pad_step',connected:true,focused:true,axes:[0,0,0,0],buttons:0,triggers:[0,0],count:1});owned(s,id);assert.equal(s.medical.owned.beacon,expected,'ordinary pad X beacon cycle changed');}
 await shot('medical-owned-third','third');s=await shot('medical-owned-eye','eye');serviceDents(s,s.medical.owned.draw_dents);await shot('medical-owned-overhead','overhead');
 const continuation=await observeMedicalOwned(context,validator);
 return{...continuation,clinical:outcome,patient,crew:crewIds,source_timers:'one shared Source prefix'};
}
// Continue a genuine Source-owned ambulance snapshot without repeating random injury setup.
export async function observeMedicalOwned(context,validator){
 const{call,step,mark,profile,data:mapData,index}=context;let s=await call({op:'status'});
 const id=structuredClone(s.player_vehicle.id);assert(id,'actual owned ambulance absent');owned(s,id);
 // The attending rig can face across a street. Pick real authored road nodes,
 // then require actual current directions instead of aiming into a building.
 const drivePreflight=medicalDriveTargets(mapData,index,s);drivePreflight.queries=[];let way;
 for(const {point:goal,edge}of drivePreflight.targets){
  let q;for(let n=0;n<120;n++){q=await call({op:'drive_route',x:goal[0],y:goal[1]});if(['ready','no_route'].includes(q.drive_route.state))break;s=await step({handbrake:true},1);owned(s,id);}
  const r=q.drive_route;drivePreflight.queries.push({goal,edge,state:r.state,reached:r.reached,gap:r.gap,length:r.length});
  if(r.state==='ready'&&r.reached&&r.gap<=3&&r.length>=20&&r.length<=300){way=usableWay(q,goal,3);drivePreflight.selected={goal,edge};break;}
 }
 assert(way,'actual medical drive directions unavailable: '+JSON.stringify(drivePreflight));const start=[s.game.car.x,s.game.car.y];let segment=1,driven=0;
 while(segment<way.points.length&&driven<3600){const c=pursuit(s,segment,start,way.points,{wheelbase:3.6,radius:s.game.car.physical_spec.radius,cruise:4,turnSpeed:1.2,arrival:2.5,earlyCornerBrake:true});if(c.reached){segment++;continue;}s=await step(c.input,1);driven++;owned(s,id);}
 assert(segment===way.points.length&&Math.hypot(s.game.car.x-start[0],s.game.car.y-start[1])>10,'ordinary ambulance R2 drive did not complete');
 for(let n=0;n<300&&speed(s)>.1;n++)s=await step({handbrake:true},1);owned(s,id);
 const slot='hand:2';const count=s.save.completed;s=await call({op:'save',slot});const until=Date.now()+15000;while(s.save.busy||s.save.completed===count){assert(Date.now()<until,'owned Source save did not finish');await new Promise(r=>setTimeout(r,20));s=await call({op:'status'});}
 const raw=readFileSync(join(profile,'kv-'+Buffer.from('save:'+slot).toString('hex')+'.json'));const data=validator.upgrade(JSON.parse(raw));assert(data&&data.car?.type==='ambulance'&&data.car.paint==='#e6dc24');assert.equal(data.car.damage,s.game.car.damage);assert(!('beacon'in data.car)&&!('crew'in data.car)&&!('id'in data.car),'runtime state leaked into Source save');mark('medical-owned-source-save',s);
 s=await call({op:'interact'});for(let n=0;n<420&&(s.player_vehicle.id||s.game.boarding.play);n++)s=await step({},1);assert(!s.game.driving&&!s.player_vehicle.id);assert(s.player_vehicle.loose_cabins.some(c=>same(c.id,id)&&c.empty&&c.car.class==='ambulance'),'same vacant ambulance was not returned');
 await context.saved('hand:1');await context.menuReload('medical-foot-menu-reload');
 return{vehicle:id,source_owned_slot:slot,driven_steps:driven,drive_preflight:drivePreflight,all_map_qualification:false,audio_output_qualified:false,visual_review_required:true};
}
