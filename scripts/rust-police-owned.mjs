// Ordinary Police.take after the existing genuine pursuit creates a vacancy.
import assert from 'node:assert/strict';
import {pursuit} from './rust-driving-controls.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';
const key=id=>`${id?.slot}:${id?.generation}`;
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
function local(car,along,left){return[car.x+Math.cos(car.h)*along-Math.sin(car.h)*left,car.y+Math.sin(car.h)*along+Math.cos(car.h)*left];}
function row(s,id){const c=s.police.runtime.cars.find(c=>key(c.id)===key(id));assert(c&&!c.crew&&!c.wrecked&&!c.held,'same genuinely vacant Police chase required');assert(c.entry_geometry?.doors?.length===4);return c;}
export function logicalPolice(s,id=null){
 const p=s.player_vehicle;assert(s.game.driving&&!s.game.boarding.play&&p?.phase==='Seated'&&p.kind==='police'&&p.controlled&&p.source_police_taken,'actual Source Police owner absent');
 if(id)assert.equal(key(p.id),key(id));assert.equal(s.game.car.class,'police');assert(s.game.car.variant==null);assert(['#c9ced2','#e9ebe7'].includes(p.paint));
 return p;
}
export function ownedPolice(s,id=null){
 const p=logicalPolice(s,id);
 for(const a of [...s.police.runtime.cars,...s.police.runtime.patrols,...(s.motion?.poses??[]),...(s.traffic?.poses??[])])assert.notEqual(key(a.id),key(p.id),'actual controlled Police is also moved/drawn by another provider');
 const body=s.physics?.r2?.owned_four_wheel;assert(body&&key(body.id)===key(p.id)&&body.class==='police'&&body.body?.wheel_count===4&&body.body_handle,'actual same-key four-wheel body absent');assert.equal(p.legacy_solver,false,'legacy mover retained on R2 Police');
 const plates=s.police.render.cars.plates.filter(i=>i&&key(i.id)===key(p.id));assert.equal(plates.length,1);assert(plates[0].external,'Police body draw omitted genuine wheel readback');return body;
}
export function originalDentsProof(s){
 assert(s.game.driving&&!s.player_vehicle.controlled&&s.game.car.class==='hatch','actual Original owner required');
 const rows=s.hatch_pose?.dents?.rows,blows=s.vehicle_damage?.blows??[];assert(rows?.length===8&&blows.length<=8);
 const expected=Array.from({length:8},(_,i)=>{const b=blows[i];return b?[[b.x,b.y,b.z,b.landed?-b.r:b.r],[b.dx,b.dy,b.dz,b.depth]]:[[0,0,0,0],[0,0,0,0]];});
 assert(rows.every((r,i)=>r.length===2&&r.every((v,j)=>v.length===4&&v.every((n,k)=>Number.isFinite(n)&&Math.fround(n)===Math.fround(expected[i][j][k])))),'Original GPU picture lost or borrowed another body Source blow rows');
 return{key:s.player_vehicle.key,blows:blows.length,rows};
}
// Extend this same actual pursuit with another genuinely existing parked car;
// no fixture insertion, pose write, vacancy override or new route machinery.
async function exchangeCityCars(c,s,id,policeHandle,entry){
 const {call,step,mark,recordWalkRoute}=c;
 const keys=new Set(['hatch','sedan','suv','van','coupe','estate','taxi','pickup']);
 const rows=(s.parking?.live?.nearby??[]).filter(p=>p.logical&&keys.has(p.class)&&p.burnt!==true&&Math.hypot(p.vx,p.vy)<.05&&p.distance<30);
 let selected;
 for(const p of rows){
  for(const d of p.entry_geometry?.doors??[]){
   if(d.n>2)continue;
   const goal=local(p,(d.front+d.back)/2-.25,d.side*(p.entry_geometry.width/2+.6));
   const q=await call({op:'surface',x:goal[0],y:goal[1],level:p.level??0});
   if(q.ready&&q.cell===0&&q.water!==true&&Number.isFinite(q.height)){selected={...p,goal};break;}
  }
  if(selected)break;
 }
 assert(selected,'no genuine supported second parked-car door in the existing local cohort');
 const other=selected.id,epoch=s.physics.epoch;
 s=await call({op:'interact'});for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)s=await step({},1);
 assert(!s.game.driving&&!s.game.boarding.play);
 const foot=s=>{assert.equal(s.physics.epoch,epoch);assert(!s.game.driving&&!s.police.arrest.active);};
 await walkSourceRoute(c,{goal:selected.goal,label:'actual-second-city-door',endpointGap:1.5,arrived:s=>Math.hypot(s.game.walker.x-selected.goal[0],s.game.walker.y-selected.goal[1])<.35,guard:foot,recordWalkRoute});
 s=await call({op:'status'});foot(s);
 const before=s.physics.r2.nearby_four_wheel.find(p=>key(p.id)===key(other));assert(before?.body_handle,'second actual car has not entered the finite roster');
 s=await call({op:'interact'});assert.equal(key(s.player_vehicle.id),key(other),'ordinary E selected another actual car');
 for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++)s=await step({},1);
 assert(s.game.driving&&!s.game.boarding.play&&s.player_vehicle.controlled);
 assert.equal(key(s.physics.r2.owned_four_wheel?.id),key(other));assert.deepEqual(s.physics.r2.owned_four_wheel.body_handle,before.body_handle);
 const old=s.physics.r2.nearby_four_wheel.find(p=>key(p.id)===key(id));assert(old);assert.deepEqual(old.body_handle,policeHandle);
 assert.equal(s.player_vehicle.legacy_solver,false);mark('actual-second-city-same-two-bodies',s);
 s=await call({op:'interact'});for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)s=await step({},1);
 const returned=s.player_vehicle.loose_cabins.find(p=>key(p.id)===key(id));assert(returned?.empty,'actual Police return lease disappeared');
 const d=entry.doors.find(d=>d.n===2),goal=local(returned.car,(d.front+d.back)/2-.25,d.side*(entry.width/2+.6));
 await walkSourceRoute(c,{goal,label:'actual-first-city-return-door',endpointGap:1.5,arrived:s=>Math.hypot(s.game.walker.x-goal[0],s.game.walker.y-goal[1])<.35,guard:foot,recordWalkRoute});
 s=await call({op:'interact'});assert.equal(key(s.player_vehicle.id),key(id));for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++)s=await step({},1);
 const body=ownedPolice(s,id);assert.deepEqual(body.body_handle,policeHandle);
 const peer=s.physics.r2.nearby_four_wheel.find(p=>key(p.id)===key(other));assert(peer);assert.deepEqual(peer.body_handle,before.body_handle);
 mark('actual-first-city-return-same-two-bodies',s);
 return{state:s,proof:{first:id,second:other,first_handle:policeHandle,second_handle:before.body_handle,epoch,second_class:selected.class}};
}
export async function observePoliceOwnership(c,s,officer){
 const {call,step,mark,shot,recordWalkRoute,recover}=c,id=officer.car;let car=row(s,id);assert(!s.police.arrest.active&&s.game.driving);
 const start=[s.game.car.x,s.game.car.y],money=s.progress.money;let driving=0;
 // Drive round the actual nose to its passenger side. These are local player
 // goals over the real Scene, not new road edges or a pose/AI command.
 for(const goal of [local(car,6,4),local(car,6,-4),local(car,0,-4)]){
  let best=Infinity,stalled=0;
  while(Math.hypot(s.game.car.x-goal[0],s.game.car.y-goal[1])>1.3){
   assert(driving<1800&&!s.police.arrest.active&&s.game.driving,'bounded genuine Police-side driving approach failed');
   assert(Math.hypot(s.game.car.x-start[0],s.game.car.y-start[1])<35,'ordinary approach left actual local vacancy');
   const d=Math.hypot(s.game.car.x-goal[0],s.game.car.y-goal[1]),ctl=pursuit(s,0,[s.game.car.x,s.game.car.y],[goal],{cruise:4,turnSpeed:1.8,arrival:1});
   s=await step(ctl.input,1);driving++;if(d<best-.05){best=d;stalled=0;}else stalled++;assert(stalled<360,'actual Police-side driving is obstructed');
  }
 }
 for(let n=0;speed(s)>.1&&n<360;n++)s=await step({handbrake:true},1);assert(speed(s)<.1);s=await call({op:'interact'});
 for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)s=await step({},1);assert(!s.game.driving&&!s.game.boarding.play&&!s.police.arrest.active);
 car=row(s,id);const door=car.entry_geometry.doors.find(d=>d.n===2),goal=local(car,(door.front+door.back)/2-.25,door.side*(car.entry_geometry.width/2+.6));
 await walkSourceRoute(c,{goal,label:'police-actual-vacant-door',endpointGap:1.5,arrived:s=>Math.hypot(s.game.walker.x-goal[0],s.game.walker.y-goal[1])<.35,guard:s=>assert(!s.game.driving&&!s.police.arrest.active),recordWalkRoute});
 s=await call({op:'status'});const old=s.physics.r2.nearby_four_wheel.find(b=>key(b.id)===key(id));assert(old&&old.body_handle);const mass=old.readback.mass,clock=s.progress.clock;
 s=await call({op:'interact'});assert.equal(key(s.player_vehicle.id),key(id));assert(s.player_vehicle.source_police_taken&&s.game.boarding.play?.phase==='walk');
 const notice=structuredClone(s.police.runtime.last_notice);assert.equal(notice.crime,'steal_cop');assert.equal(s.progress.clock,clock);
 // Source cancels the real walking approach; Police.take is not undone.
 s=await call({op:'interact'});assert(!s.game.driving&&!s.game.boarding.play&&s.player_vehicle.id===null);assert(s.player_vehicle.loose_cabins.some(v=>key(v.id)===key(id)&&v.empty));
 s=await call({op:'interact'});assert.equal(key(s.player_vehicle.id),key(id));assert.deepEqual(s.police.runtime.last_notice,notice,'remount repeated Police.take crime/RNG');
 for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++)s=await step({},1);const actual=ownedPolice(s,id);assert.deepEqual(actual.body_handle,old.body_handle,'ownership replaced the real finite body');assert.equal(actual.body.mass,mass,'theft cleared actual roadblock mass');
 for(const view of ['third','eye','overhead']){s=await shot('police-owned-'+view,view);ownedPolice(s,id);if(view==='eye'){assert.equal(s.cockpit.refusal,null);assert(s.cockpit.hide_self&&s.cockpit.hide_own_glazing&&s.cockpit.local_eye?.every(Number.isFinite));}}
 for(const expected of['siren','off','lights']){s=await call({op:'pad_step',connected:true,focused:true,axes:[0,0,0,0],buttons:1<<11,triggers:[0,0],count:1});s=await call({op:'pad_step',connected:true,focused:true,axes:[0,0,0,0],buttons:0,triggers:[0,0],count:1});assert.equal(s.police.owned.beacon,expected);mark('police-owned-X-'+expected,s);}
 const began=s.game.distance_driven;for(let n=0;n<720&&s.game.distance_driven-began<20;n++){s=await step({throttle:.45,steer:.1},1);ownedPolice(s,id);}assert(s.game.distance_driven-began>=20,'ordinary stolen Police drive did not progress');
 for(let n=0;speed(s)>.1&&n<360;n++)s=await step({handbrake:true},1);assert(speed(s)<.1);s=await recover(s);ownedPolice(s,id);assert.deepEqual(s.physics.r2.owned_four_wheel.body_handle,old.body_handle);
 const exchanged=await exchangeCityCars(c,s,id,old.body_handle,car.entry_geometry);s=exchanged.state;
 mark('police-take-cancel-remount-drive-same-body',s);assert.equal(s.progress.money,money);
 return{completed:true,owned_police:true,two_city_exchange:exchanged.proof,expected_money:money,police:id,paint:s.player_vehicle.paint,body_handle:old.body_handle,effective_mass:mass,steal_notice:notice,cancelled_entry:true,remount_no_second_theft:true,approach_ticks:driving,damage:s.game.car.damage,blows:structuredClone(s.vehicle_damage?.blows??[]),scope:'ordinary existing pursuit, real timed E, 20m drive, X, cab views and GPU recovery; Source save continuation follows',audio_output_checked:false};
}
