import assert from 'node:assert/strict';
import {readFileSync,statSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {join,resolve} from 'node:path';
import {nearestFrontDoor,originalCarGap} from './rust-courier-smoke.mjs';
import {waitWeather} from './rust-weather-check.mjs';
const root=resolve(import.meta.dirname,'..');
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
export function auditHeadlights(){
 const paths=['src/lamps.ts','src/car.ts','public/cars.glb','public/hatch-street.glb','public/data/ujezd_now/tiles/2_1.json'];
 const files=paths.map(p=>{const f=join(root,p);assert(statSync(f).size<=8*1024*1024);return readFileSync(f);});
 const tile=JSON.parse(files[4]),edge=tile.drive.find(e=>e.id==='25674673>25674684>0');
 assert(edge&&edge.name==='Zborovská'&&!edge.bridge&&!edge.tunnel&&!edge.level&&edge.oneway);
 const glb=files[2];assert.equal(glb.subarray(0,4).toString(),'glTF');assert.equal(glb.readUInt32LE(8),glb.length);
 const doc=JSON.parse(glb.subarray(20,20+glb.readUInt32LE(12)).toString().trim());
 const mount=doc.nodes.find(n=>n.name==='hatch_street_trim')?.extras?.headlamp;
 assert(mount?.length===3&&mount.every(Number.isFinite),'actual Source Hatch headlamp metadata');
 return{scope:'Source automatic CoreCar head/tail pools and markers on actual original fitted Hatch; ordinary E, short Physical motion/braking/parked, night TPV/cockpit/top and common pause/recovery/manual-save/fresh lifecycle. No glints/air beams, headlight shadows, tram lamps, audio or performance qualification',edge,base_mount:mount,files:Object.fromEntries(paths.map((p,i)=>[p,{bytes:files[i].length,sha256:createHash('sha256').update(files[i]).digest('hex')}]))};
}
export function vehiclePicture(s,{occupied=true,street=false,braking=false}={}){
 const l=s.street_lamps,v=l?.vehicles,r=l?.render,restored=s.source_hatch?.id,c=restored?s.source_hatch.car:s.game.car;
 assert(c,"actual headlight body is not retained");
 assert(l?.dynamic_headlights===true&&v&&r,'actual CoreCar-light capability absent');
 assert.equal(c.class,'hatch');
 if(restored){assert.deepEqual(s.source_hatch.picture_id,restored,'restored Hatch actual draw identity');assert.deepEqual(s.player_vehicle.id,occupied?restored:null,'same restored lease/current SELF');}
 else assert.equal(s.player_vehicle.id,null,'original Hatch substituted by city actor');
 assert.equal(s.game.driving,occupied);assert(!s.game.boarding.play);
 const sample=l.vehicle_samples?.find(p=>restored?JSON.stringify(p?.key?.City)===JSON.stringify(restored):p?.key==='Original');assert(sample&&!sample.two&&sample.fitted&&sample.mount,'actual original fitted model/support receipt');
 assert.equal(sample.loose,!occupied);assert.equal(sample.broken,0,'pristine ordinary scenario unexpectedly damaged');
 assert(sample.point.every(Number.isFinite)&&Number.isFinite(sample.ground));
 assert(Math.hypot(sample.point[0]-c.x,sample.point[1]-c.y)<1e-6,'light sample is not same current Car');
 assert(v.cpu_bytes>0&&v.cpu_bytes<=2*1024*1024&&v.clipped_pools===0&&v.clipped_glows===0);
 assert.equal(v.pools,occupied?3:0);assert.equal(v.glows,occupied&&!street?4:0);
 assert.equal(r.vehicle_pools,v.pools);assert.equal(r.vehicle_glows,v.glows);
 assert(r.pools>=v.pools&&r.pools<=6000&&r.glows>=v.glows&&r.glows<=8000);
 if(braking){assert(c.braking&&sample.braking,'actual braking input did not reach same body/light frame');}
 if(!occupied){assert(speed(s)<.5&&v.parked>=1,'Source stationary loose light suppression absent');}
 return{sample,frame:v.frame,vehicle_pools:v.pools,vehicle_glows:v.glows,combined_pools:r.pools,combined_glows:r.glows,upload_bytes:r.uploads};
}
export function headlightStock(s,source,seed=null){
 assert(!s.game.driving&&!s.game.boarding.play,'headlight setup must approach the real loose Original');
 const selected=s.startup_stock?.selected;
 assert(selected?.edge===source.edge.id,'short drive requires genuine audited Source stock edge');
 const p=s.physics,c=s.game.car;
 assert(p?.r2_requested&&p.ready&&p.r2_ready&&p.r2?.active&&p.r2.original_present&&!p.error&&!p.r2.pending_contacts&&p.scene?.epoch===p.epoch&&!p.scene.fault,'current Original R2 body/readback');
 assert(s.player_vehicle.original_present&&!s.player_vehicle.controlled&&s.player_vehicle.id===null&&!s.source_hatch?.id,'Original cannot be substituted by a city/restored owner');
 assert(Number.isSafeInteger(s.player_vehicle.key)&&Array.isArray(p.r2.body_handle)&&p.r2.body_handle.length===2&&p.r2.body_handle.every(Number.isSafeInteger),'actual Original full key/body generation');
 assert.deepEqual(p.r2.readback?.position,[c.x,c.y],'current physical Original position');
 assert.equal(p.r2.readback.heading,c.h,'current physical Original heading');
 const light=vehiclePicture(s,{occupied:false});
 if(seed){
  assert.equal(s.player_vehicle.key,seed.key,'same pre-weather Original key');
  assert.equal(p.epoch,seed.epoch,'same pre-weather Original Scene');
  assert.deepEqual(p.r2.body_handle,seed.body,'same pre-weather Original body generation');
  assert.deepEqual(selected,seed.selected,'immutable audited Source stock selection');
 }else{
  // Authenticate the Source placement once, before ordinary weather steps.
  // A loose physical body may subsequently move/rotate without changing owner.
  assert(Math.abs(Math.atan2(Math.sin(c.h-selected.pose[2]),Math.cos(c.h-selected.pose[2])))<.02,'cold Source stock placement heading');
 }
 return{key:s.player_vehicle.key,epoch:p.epoch,body:[...p.r2.body_handle],position:[c.x,c.y],heading:c.h,selected:structuredClone(selected),light};
}

// Step replies authenticate the live physical owner. Retained lights may still
// describe the preceding draw; vehiclePicture stays strict at capture below.
export function wetMotionOwner(s,previous=null){
 const id=s.source_hatch?.id,p=s.physics,b=p?.r2?.owned_four_wheel,m=b?.readback?.motion,c=s.game.car;
 assert(id&&s.player_vehicle.kind==='hatch'&&c.class==='hatch'&&JSON.stringify(id)===JSON.stringify(s.player_vehicle.id)&&JSON.stringify(id)===JSON.stringify(b?.id),'actual restored Hatch full identity/body required');
 assert(p.r2_requested&&p.r2.active&&p.ready&&p.r2_ready&&!p.error&&!p.scene.fault&&p.scene.epoch===p.epoch&&!p.r2.pending_contacts,'current healthy Source R2 required');
 assert(m?.owner===p.epoch&&m.sequence===p.scene.steps&&m.wheel_count===4&&m.wheel_contact?.length===4&&m.wheel_contact.every(Boolean),'actual current four-wheel support');
 assert.deepEqual(b.readback.position,[c.x,c.y]);assert.equal(b.readback.heading,c.h);
 const same=x=>x?.slot===id.slot&&x?.generation===id.generation;
 assert(!(p.r2.contacts??[]).some(t=>same(t.source)||same(t.key?.Car)),'ordinary positive drive reached a real contact');
 const owner={id:structuredClone(id),key:s.player_vehicle.key,paint:s.player_vehicle.paint,body:b.body_handle??b.body,epoch:p.epoch,variant:c.variant,damage:c.damage,collisions:s.game.collisions,money:s.progress.money,health:s.progress.health};
 assert(Array.isArray(owner.body)&&owner.body.length===2&&owner.body.every(Number.isSafeInteger),'actual body handle/generation missing');
 assert.equal(owner.damage,0);assert.equal(owner.collisions,0);
 if(previous)assert.deepEqual(owner,previous,'positive drive changed body identity/damage/money/health');return owner;
}

// Reuses the accepted wet-night save/constructor. No rain/E/recovery lifecycle,
// actor mutation or new road planner is needed for this short positive sample.
// Camera changes and captures may not invent motion or advance the fixed clock.
export function sameMovingCapture(before, after, view, expectedBlur){
 assert.equal(after.game.view,view);
 assert.equal(after.physics.epoch,before.physics.epoch);
 assert.equal(after.physics.scene.steps,before.physics.scene.steps);
 assert.equal(after.game.elapsed,before.game.elapsed);
 assert.equal(after.progress.clock,before.progress.clock);
 for(const field of ['x','y','h','vx','vy'])assert.equal(after.game.car[field],before.game.car[field],`camera capture changed ${field}`);
 assert.equal(after.capture_draw?.post_motion_blur,expectedBlur,`${view} actual captured blur gate`);
 return {view,speed:speed(after),steps:after.physics.scene.steps,blur:after.capture_draw.post_motion_blur};
}
export function selfTestMotionViews(){
 const car={x:1,y:2,h:0,vx:7,vy:0};
 const before={game:{view:'third',car,elapsed:4},physics:{epoch:1,scene:{steps:240}},progress:{clock:100},capture_draw:{post_motion_blur:1}};
 const eye={...before,game:{...before.game,view:'eye'}};
 assert.equal(sameMovingCapture(before,eye,'eye',1).speed,7);
 assert.throws(()=>sameMovingCapture(before,{...eye,game:{...eye.game,car:{...car,x:2}}},'eye',1));
 assert.throws(()=>sameMovingCapture(before,{...eye,capture_draw:{post_motion_blur:0}},'eye',1));
 const top={...before,game:{...before.game,view:'overhead'},capture_draw:{post_motion_blur:0}};
 sameMovingCapture(before,top,'overhead',0);
 assert.throws(()=>sameMovingCapture(before,{...top,physics:{epoch:1,scene:{steps:241}}},'overhead',0));
}
export async function observeWetMotion({call,step,shot,mark,save,positivePicture,motionViews=false},source){
 await call({op:'view',view:'third'});await call({op:'orbit',yaw:0,pitch:.1});let s=await step({handbrake:true},24);
 const owner=wetMotionOwner(s),c=s.game.car,start=[c.x,c.y],heading=c.h,geometry=c.interaction_geometry;
 assert(geometry&&Number.isFinite(geometry.length)&&Number.isFinite(geometry.width)&&geometry.length>0&&geometry.width>0);
 assert.equal(s.game.car_support.level??0,0,'genuine same level0 road required');
 const road=source.edge.pts,dir=[road[1][0]-road[0][0],road[1][1]-road[0][1]],length=Math.hypot(...dir);
 assert((Math.cos(heading)*dir[0]+Math.sin(heading)*dir[1])/length>.95,'restored car must face the genuine straight Source road');
 const corridor=[];
 for(const along of [-geometry.length/2,0,3,6,9,12+geometry.length/2])for(const side of [-geometry.width/2,0,geometry.width/2]){
  const x=start[0]+Math.cos(heading)*along-Math.sin(heading)*side,y=start[1]+Math.sin(heading)*along+Math.cos(heading)*side,q=await call({op:'surface',x,y,level:0});
  assert(q.ready&&q.level===0&&q.cell===0&&Number.isFinite(q.height),'actual Source swept footprint is unknown or blocked');corridor.push({x,y,height:q.height,cell:q.cell});
 }
 mark('actual-wet-motion-source-corridor',await call({op:'status'}));
 const elapsed=s.game.elapsed,clock=s.progress.clock,sceneSteps=s.physics.scene.steps,controls=[];let advanced=0,best=0,stalled=0;
 const bound=q=>{wetMotionOwner(q,owner);const dx=q.game.car.x-start[0],dy=q.game.car.y-start[1],distance=Math.hypot(dx,dy);assert(distance<=12&&Math.abs(-Math.sin(heading)*dx+Math.cos(heading)*dy)<.8&&speed(q)<=8,'bounded actual wet-road drive');return distance;};
 while(speed(s)<6.7){
  assert(advanced<180,'ordinary wet-road car did not reach positive speed within3s');const input={throttle:1};s=await step(input,1);advanced++;const distance=bound(s);if(distance>best+.01){best=distance;stalled=0;}else stalled++;assert(stalled<45,'ordinary wet-road car has no bounded physical progress');if(controls.length<8&&advanced%15===0)controls.push({steps:advanced,input,point:[s.game.car.x,s.game.car.y],speed:speed(s)});
 }
 await waitWeather({call},'rain');const picture=await shot('vehicle-night-positive-blur-spray-third','third');bound(picture);const light=vehiclePicture(picture,{street:true});const positive=positivePicture(picture,'vehicle-night-positive-blur-spray-third');
 assert(Math.abs(picture.game.elapsed-elapsed-advanced/60)<1e-7&&Math.abs(picture.progress.clock-clock-advanced/60)<1e-5,'positive sample did not follow actual60Hz game/clock');
 const sample={speed:speed(picture),distance:bound(picture),elapsed:picture.game.elapsed,scene_steps:picture.physics.scene.steps,light,positive};
 let views=null;
 if(motionViews){
  views=[];
  for(const [view,label,expected] of [['eye','vehicle-night-positive-blur-eye',1],['overhead','vehicle-night-moving-overhead-no-blur',0]]){
   await call({op:'view',view});
   const current=await shot(label,view);bound(current);
   views.push(sameMovingCapture(picture,current,view,expected));
  }
  s=await call({op:'view',view:'third'});bound(s);
 }
 let braking=0;while(speed(s)>.03){assert(braking<180,'ordinary positive-drive braking failed');s=await step({handbrake:true},1);braking++;bound(s);}
 assert(speed(s)<.05);const saved=await save('hand:3');assert(saved.game.driving&&saved.source.car?.type==='hatch');assert.equal(saved.source.car.paint,owner.paint);assert.equal(saved.source.car.variant,owner.variant.name);assert.equal(saved.source.car.damage,0);assert.equal(saved.source.money,owner.money);assert.equal(saved.source.health,owner.health);
 mark('actual-positive-blur-spray-braked-saved',s);
 return{scope:motionViews?'Genuine resumed wet-night Hatch, ordinary real-speed first-person and third-person post blur, overhead suppression at the same physical state, braking and Source save; visual review required, no audio/FPS/all-weather claim':'Genuine resumed R210 wet-night Hatch, ordinary full-throttle short straight Source corridor, real speed-gated positive post blur and live tyre spray, bounded brake and normal Source save; prior E/rain/recovery lifecycle reused, no audio/FPS/all-weather claim',owner,source_edge:source.edge.id,corridor,start,heading,scene_start:sceneSteps,controls,accelerating_steps:advanced,braking_steps:braking,sample,views,saved:{slot:'hand:3',sha256:saved.sha256,clock:saved.clock}};
}
export async function observeHeadlights({call,step,shot,mark,walk,ready,save,stop,launch,moving=null},source,seed){
 let s=await call({op:'status'});assert(seed,'actual pre-weather Original provenance required');
 const stock=headlightStock(s,source,seed);stock.pre_weather=seed;
 // The authored footway can approach the opposite real door from the one
 // closest at the route start. Stop at Source's actual interaction capsule;
 // ordinary E still selects/admit-checks the real door and timed entry.
 await walk(nearestFrontDoor(s),'ordinary-night-original-Hatch-door',{arrived:s=>originalCarGap(s)<=1.8});
 await call({op:'view',view:'third'});await call({op:'orbit',yaw:0,pitch:.1});
 s=await call({op:'interact'});assert.equal(s.game.boarding.play?.kind,'in','ordinary E must begin real timed entry');
 for(let n=0;n<360&&(!s.game.driving||s.game.boarding.play);n++)s=await step({handbrake:true});
 assert(s.game.driving&&!s.game.boarding.play,'ordinary timed original Hatch entry failed');
 await step({handbrake:true},30);
 s=await shot('vehicle-night-third','third');const third=vehiclePicture(s,{street:true});
 await call({op:'view',view:'eye'});await call({op:'orbit',yaw:0,pitch:0});await step({handbrake:true},24);
 s=await shot('vehicle-night-cockpit','eye');const eye=vehiclePicture(s,{street:true});
 await call({op:'view',view:'overhead'});await step({handbrake:true},24);
 s=await shot('vehicle-night-top','overhead');const top=vehiclePicture(s);
 await call({op:'view',view:'third'});await call({op:'orbit',yaw:0,pitch:.1});
 const start=[s.game.car.x,s.game.car.y],heading=s.game.car.h;
 for(let n=0;n<90;n++){s=await step({throttle:.25});assert(s.game.driving&&!s.game.boarding.play);const c=s.game.car,dx=c.x-start[0],dy=c.y-start[1];assert(Math.hypot(dx,dy)<12&&Math.abs(-Math.sin(heading)*dx+Math.cos(heading)*dy)<.8&&speed(s)<8,'bounded ordinary straight stock-lane drive');}
 const distance=Math.hypot(s.game.car.x-start[0],s.game.car.y-start[1]);assert(distance>.15&&speed(s)>.3,'actual Physical drive did not move');
 // Optional observer of the moving street-view picture (no extra simulation step).
 if(moving)await moving(s);
 await step({handbrake:true});await call({op:'view',view:'overhead'});
 s=await shot('vehicle-night-braking-top','overhead');const braking=vehiclePicture(s,{braking:true});
 for(let n=0;n<240&&speed(s)>.03;n++)s=await step({handbrake:true});
 assert(speed(s)<.05,'bounded actual brake did not stop');await step({handbrake:true},24);
 await call({op:'view',view:'third'});await call({op:'orbit',yaw:0,pitch:.1});
 await call({op:'pause',value:true});const held=await call({op:'status'});await step({throttle:1},12);s=await call({op:'status'});
 assert.deepEqual(s.game,held.game);assert.equal(s.progress.clock,held.progress.clock);
 const generation=s.graphics.generation;await call({op:'gpu_destroy'});s=await ready('vehicle-night-GPU-recreated');
 assert(s.graphics.generation>generation&&s.progress.clock===held.progress.clock);await call({op:'pause',value:false});
 s=await shot('vehicle-night-recreated-third','third');const recreated=vehiclePicture(s,{street:true});
 const saved=await save('hand:2');assert(saved.game.driving,'real saved night car missing');
 const savedProfile={variant:s.game.car.variant,paint:saved.source.car.paint};
 assert.equal(saved.source.car.variant,savedProfile.variant.name,"Source save must retain actual named Hatch model");
 await stop();s=await launch('hand:2');
 assert(s.source_hatch?.id&&s.player_vehicle.controlled,'saved Source Hatch must own a genuine City lease');
 assert.deepEqual(s.game.car.variant,savedProfile.variant,'Source named Hatch identity changed on restore');
 assert.equal(s.player_vehicle.paint,savedProfile.paint,'Source Hatch paint changed on restore');
 assert(s.game.driving&&!s.game.boarding.play,'Source fresh restore must quick-seat');
 assert(Math.abs(s.progress.clock-saved.clock)<2&&Math.hypot(s.game.car.x-saved.game.car.x,s.game.car.y-saved.game.car.y)<.02);
 await call({op:'view',view:'eye'});await call({op:'orbit',yaw:0,pitch:0});await step({handbrake:true},24);
 s=await shot('vehicle-night-fresh-cockpit','eye');const fresh=vehiclePicture(s,{street:true});
 await call({op:'view',view:'third'});s=await call({op:'interact'});assert(s.game.driving&&s.game.boarding.play?.kind==='out','ordinary E exit must retain Source timing');
 for(let n=0;n<360&&(s.game.driving||s.game.boarding.play);n++)s=await step({handbrake:true});
 assert(!s.game.driving&&!s.game.boarding.play);await step({},30);await call({op:'view',view:'overhead'});await step({},24);
 s=await shot('vehicle-night-parked-top','overhead');const parked=vehiclePicture(s,{occupied:false});mark('ordinary-night-headlight-lifecycle-complete',s);await stop();
 return{stock,ordinary_drive_metres:distance,third,eye,top,braking,recreated,fresh,parked,source_edge:source.edge.id,scope:source.scope};
}

export function selfTest(){const source=auditHeadlights();assert(source.edge.pts.length>=2);const s={game:{driving:true,boarding:{play:null},car:{class:'hatch',x:1,y:2,vx:0,vy:0,braking:false}},player_vehicle:{id:null},street_lamps:{dynamic_headlights:true,vehicle_samples:[{key:'Original',point:[1,2],ground:4,two:false,fitted:true,mount:{},loose:false,broken:0}],vehicles:{frame:1,cpu_bytes:100,pools:3,glows:0,clipped_pools:0,clipped_glows:0},render:{vehicle_pools:3,vehicle_glows:0,pools:40,glows:100,uploads:144}}};vehiclePicture(s,{street:true});assert.throws(()=>vehiclePicture({...s,game:{...s.game,car:{...s.game.car,x:2}}},{street:true}));assert.throws(()=>vehiclePicture({...s,street_lamps:{...s.street_lamps,dynamic_headlights:false}},{street:true}));selfTestMotionViews();return source;}
