// Ordinary Source damage/exit, real brigade response, theft, cannon and save.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {checkLocalR2} from './rust-rapier-r2-local.mjs';
import {observePolice} from './rust-police-check.mjs';
import {medicalDriveTargets} from './rust-medical-check.mjs';
import {pursuit} from './rust-driving-controls.mjs';
import {usableWay} from './rust-taxi-route-check.mjs';
const same=(a,b)=>a?.slot===b?.slot&&a?.generation===b?.generation;
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
export function fire(s,{ready=false}={}){
 checkLocalR2(s,{ready:ready&&s.physics?.scene?.steps>0});const f=s.fire;
 assert(f?.requested,'actual Source Fire profile absent');
 assert(!f.error&&!f.gpu_error&&!f.runtime?.fault,'actual Fire owner/assets fault: '+(f.error??f.gpu_error??f.runtime?.fault));
 assert(!s.police?.error&&!s.police?.gpu_error&&!s.police?.runtime?.fault&&!s.police?.arrest?.fault,'required Fire police dependency fault');
 if(f.runtime){assert.equal(f.runtime.profile,'source_fire_brigade');assert(f.runtime.engines.length<=4&&f.runtime.crew.length<=1024);}
 return f;
}
function resources(s){const f=fire(s);assert(f.initialized&&f.assets_ready&&!f.loading&&f.runtime,'actual Fire owner/model preparation incomplete');
 assert(f.render?.body?.buffers>0&&f.render.body.textures>0&&f.render.crew?.buffers>0&&f.render.crew.ids?.length===2,'actual tender/two-role resources absent');return f;}
function owned(s,id){const f=resources(s);assert(same(s.player_vehicle.id,id)&&s.game.car.class==='fire');
 assert(!f.runtime.engines.some(c=>same(c.id,id)),'stolen engine retained a second service authority');
 const body=s.physics.r2.owned_four_wheel;assert(same(body?.id,id)&&body.class==='fire');
 const w=body.readback?.motion;assert(w?.owner===s.physics.epoch&&w.sequence===s.physics.scene.steps&&w.wheel_count===4);
 assert.equal(s.game.car.physical_spec.mass,14000);assert.equal(s.game.car.physical,null);return f;}
async function sourceIgnition(c){
 let s=await c.call({op:'status'});resources(s);const baseline=s.fire.fires.ignitions;
 // Reuse the already maintained ordinary moving-patrol/PIT route. The Fire
 // checkpoint stops at actual Source ignition; it makes no police-pass claim.
 // No car/person, damage, fuse, clock, lease, RNG or save data is assigned.
 for(let n=0;n<600&&speed(s)>.1;n++)s=await c.step({handbrake:true},1);
 s=await c.call({op:'interact'});for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)s=await c.step({},1);
 assert(!s.game.driving&&!s.game.boarding.play,'ordinary pre-approach exit failed');
 const stop=new Error('actual ordinary Source fire checkpoint'),receipt={};
 try{await observePolice({...c,recordRoute:way=>structuredClone(way),recover:async()=>{assert.fail('player arrested before real Fire setup completed');},
  step:async(input,count)=>{const p=await c.step(input,count);fire(p);
   const blaze=p.fire.fires.blazes.find(b=>b.key==='Original'&&b.blaze.fuse>=0);
   if(blaze&&p.fire.fires.ignitions>baseline){assert(p.game.car.damage>=90&&p.game.collisions>0,'Source ignition lacks genuine accumulated collision damage');
    Object.assign(receipt,{epoch:p.physics.epoch,step:p.physics.scene.steps,point:[p.game.car.x,p.game.car.y],damage:p.game.car.damage,collisions:p.game.collisions,fuse:blaze.blaze.fuse});throw stop;}return p;
  },mark:(label,p)=>c.mark('fire-setup-'+label,p)},{twoStars:true,trafficBackoff:true});
 }catch(error){if(error!==stop)throw error;}
 assert(receipt.step,'ordinary route did not produce Source ignition');c.mark('fire-real-source-ignition',await c.call({op:'status'}));return receipt;
}
export async function observeFire(c,validator){
 const{call,step,shot,mark,walkTo,profile,data:mapData,index}=c;const ignition=await sourceIgnition(c);let s=await call({op:'status'});
 s=await call({op:'interact'});for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)s=await step({},1);
 assert(!s.game.driving&&!s.game.boarding.play,'genuine burning-car exit failed');
 const h=s.game.car.h,exit=[s.game.walker.x,s.game.walker.y];
 s=await walkTo([exit[0]-Math.cos(h)*18,exit[1]-Math.sin(h)*18],'fire-real-blast-clearance');
 let engine=null,ticks=0;
 while(!engine||engine.crew){assert(ticks<10800,'genuine brigade did not reach actual damaged car');s=await step({},6);ticks+=6;resources(s);
  assert(!s.police.arrest.active,'actual police arrested player before Fire observation');
  engine=s.fire.runtime.engines.find(e=>e.target==='Original'&&!e.wrecked&&e.speed<.25);
 }
 const id=structuredClone(engine.id),crew=s.fire.runtime.crew.filter(p=>same(p.car,id));assert.equal(crew.length,3,'actual three-person Fire crew absent');
 assert.deepEqual(crew.map(p=>p.member).sort(),[0,1,2]);const crewIds=crew.map(p=>structuredClone(p.id));
 const door=engine.entry_points.toSorted((a,b)=>Math.hypot(a[0]-s.game.walker.x,a[1]-s.game.walker.y)-Math.hypot(b[0]-s.game.walker.x,b[1]-s.game.walker.y))[0];
 s=await walkTo(door,'fire-real-engine-door');
 for(let n=0;n<3600&&!s.fire.runtime.crew.some(p=>same(p.car,id)&&p.spraying);n++)s=await step({},1);
 assert(s.fire.runtime.crew.some(p=>same(p.car,id)&&p.spraying),'genuine firefighters did not hose the real target');
 await call({op:'pause',value:true});
 for(const view of['third','eye','overhead']){const p=await shot('fire-working-'+view,view);resources(p);
  assert(p.capture_draw.fire_engine_instances>0&&p.capture_draw.fire_person_instances>=3,'actual tender/crew draws missing');
  for(const person of crew){const key=person.id.generation*2**32+person.id.slot+3;assert(p.fire.render.crew.ids[person.member===1?1:0]?.includes(key),'Source member-selected male10/male17 role absent');}}
 const before=await call({op:'status'}),generation=before.graphics.generation;await call({op:'gpu_destroy'});await c.ready('fire-retained-brigade',generation);
 s=await call({op:'status'});resources(s);assert.deepEqual(s.fire.runtime.engines,before.fire.runtime.engines);assert.deepEqual(s.fire.runtime.crew,before.fire.runtime.crew);assert.deepEqual(s.fire.fires,before.fire.fires);
 await call({op:'pause',value:false});mark('fire-real-crew-and-recovery',s);
 s=await call({op:'interact'});assert(same(s.player_vehicle.id,id),'ordinary E selected another actual vehicle');
 for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++)s=await step({handbrake:true},1);owned(s,id);
 assert(crewIds.every(id=>s.fire.runtime.crew.some(p=>same(p.id,id)&&p.chase>0)),'same crew did not react to actual theft');
 const pad=async buttons=>call({op:'pad_step',connected:true,focused:true,axes:[0,0,0,0],buttons,triggers:[0,0],count:1});
 for(const expected of['siren','off','lights']){s=await pad(1<<11);s=await pad(0);assert.equal(owned(s,id).owned.beacon,expected);}
 const tank=s.fire.cannon.tank;for(let n=0;n<30;n++){s=await pad(1<<5);owned(s,id);}s=await pad(0);
 assert(s.fire.cannon.tank<tank&&s.fire.cannon.jet===null,'ordinary held F did not consume and stop real water');
 await shot('fire-owned-third','third');await shot('fire-owned-eye','eye');await shot('fire-owned-overhead','overhead');
 const drivePreflight=medicalDriveTargets(mapData,index,s);drivePreflight.queries=[];let way;
 for(const {point:goal,edge}of drivePreflight.targets){
  let q;for(let n=0;n<120;n++){q=await call({op:'drive_route',x:goal[0],y:goal[1]});if(['ready','no_route'].includes(q.drive_route.state))break;s=await step({handbrake:true},1);owned(s,id);}
  const r=q.drive_route;drivePreflight.queries.push({goal,edge,state:r.state,reached:r.reached,gap:r.gap,length:r.length});
  if(r.state==='ready'&&r.reached&&r.gap<=3&&r.length>=20&&r.length<=300){way=usableWay(q,goal,3);drivePreflight.selected={goal,edge};break;}
 }
 assert(way,'actual heavy drive directions unavailable: '+JSON.stringify(drivePreflight));const start=[s.game.car.x,s.game.car.y];let segment=1,driven=0;
 while(segment<way.points.length&&driven<3600){const input=pursuit(s,segment,start,way.points,{wheelbase:s.game.car.axles.front-s.game.car.axles.rear,radius:s.game.car.physical_spec.radius,cruise:3.5,turnSpeed:1.2,arrival:2.5,earlyCornerBrake:true});if(input.reached){segment++;continue;}s=await step(input.input,1);driven++;owned(s,id);}
 assert(segment===way.points.length&&Math.hypot(s.game.car.x-start[0],s.game.car.y-start[1])>10,'ordinary heavy R2 drive incomplete');
 for(let n=0;n<300&&speed(s)>.1;n++)s=await step({handbrake:true},1);
 const slot='hand:2',count=s.save.completed;s=await call({op:'save',slot});const until=Date.now()+15000;
 while(s.save.busy||s.save.completed===count){assert(Date.now()<until,'owned Source fire save did not finish');await new Promise(r=>setTimeout(r,20));s=await call({op:'status'});}
 const data=validator.upgrade(JSON.parse(readFileSync(join(profile,'kv-'+Buffer.from('save:'+slot).toString('hex')+'.json'))));
 assert(data?.car?.type==='fire'&&data.car.paint==='#c4161c');assert.equal(data.car.damage,s.game.car.damage);assert(!('crew'in data.car)&&!('id'in data.car)&&!('beacon'in data.car));
 mark('fire-owned-source-save',s);
 // The ordinary saved-games dialog performs the genuine Source-owned restore,
 // including a new lease/Scene epoch. Runtime crew/beacons are not save fields.
 s=await call({op:'pause_menu',action:'toggle'});
 for(let n=0;n<5&&s.pause_menu.state.selected!==2;n++)s=await call({op:'pause_menu',action:'down'});
 assert.equal(s.pause_menu.state.selected,2);await call({op:'pause_menu',action:'activate'});
 const listed=Date.now()+15000;do{s=await call({op:'status'});if(s.saved_games?.state.open&&s.saved_games.operation==='Idle')break;await new Promise(r=>setTimeout(r,20));}while(Date.now()<listed);
 assert(s.saved_games.state.open&&s.saved_games.operation==='Idle');
 for(let n=0;n<s.saved_games.state.entries&&s.saved_games.state.selected_slot!==slot;n++)s=await call({op:'saved_games',action:'down'});
 assert.equal(s.saved_games.state.selected_slot,slot);const epoch=s.pause_menu.scene_epoch;
 await call({op:'saved_games',action:'activate'});await call({op:'saved_games',action:'activate'});s=await c.ready('fire-owned-source-reload');
 assert.equal(s.pause_menu.scene_epoch,epoch+1);const restored=structuredClone(s.player_vehicle.id);assert(restored);
 s=await step({handbrake:true},1);owned(s,restored);assert.equal(s.game.car.damage,data.car.damage);assert.equal(s.fire.owned.beacon,'lights');
 await shot('fire-source-restored-third','third');mark('fire-owned-source-reload',s);
 s=await call({op:'interact'});for(let n=0;n<420&&(s.player_vehicle.id||s.game.boarding.play);n++)s=await step({},1);
 assert(!s.game.driving&&!s.player_vehicle.id);assert(s.player_vehicle.loose_cabins.some(v=>same(v.id,restored)&&v.empty&&v.car.class==='fire'));
 await c.saved('hand:1');await c.menuReload('fire-foot-menu-reload');
 return{ignition,engine:id,crew:crewIds,driven_steps:driven,source_owned_slot:slot,drive_preflight:drivePreflight,forced_encounter:false,all_map_qualified:false,audio_output_qualified:false,visual_review_required:true};
}
