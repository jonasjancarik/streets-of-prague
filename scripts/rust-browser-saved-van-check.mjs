// Existing browser route extension: actual Source ordinary save -> same shared
// Rapier body -> normal E return/cancel/re-entry; no pose or physics injection.
import assert from 'node:assert/strict';
import {join} from 'node:path';
import {deriveBrowserVan,deriveBrowserOrdinary,deriveBrowserBus,TAXI_PAINT,SOURCE_BUS_PAINT} from './rust-sedan-smoke.mjs';
import {sourceValidator} from './rust-cycle-mount-smoke.mjs';
const physics=s=>s.streaming.physics;
const owner=(s,kind='van')=>{const p=physics(s);assert(p.owned?.live&&p.r2.owned_four_wheel,'actual saved road owner/controller absent');assert.equal(p.r2.owned_four_wheel.class,kind);if(kind==='van')assert(p.r2.owned_van);assert.deepEqual(p.owned.id,p.r2.owned_four_wheel.id);assert.equal(p.r2.original_present,p.owned.original_present);return p.owned;};
const body=s=>physics(s).r2.owned_four_wheel.body_handle;
export async function beginSavedVan(page,out,record){return beginSavedRoad(page,out,record,'van');}
export async function beginSavedRoad(page,out,record,kind){
 assert(await page.evaluate(()=>__rust.interact()),'ordinary Original Hatch exit failed before saved road fixture');
 const foot=record('saved-'+kind+'-genuine-foot-seed',await page.evaluate(()=>__rust.step(180)));
 assert(!foot.game.driving&&!foot.game.boarding.play);
 const seed=JSON.parse(await page.evaluate(()=>__rust.exportSource(1700000000100)));
 assert.equal(seed.car,null);
 const bus=['bus','minibus'].includes(kind);
 const derived=kind==='van'?deriveBrowserVan(seed):bus?deriveBrowserBus(seed,kind):deriveBrowserOrdinary(seed,kind),validator=await sourceValidator();
 // Source ignores requested Taxi paint. Exercise the real lossless UTF16 path,
 // with generic descriptor matching still strict on every other family.
 if(kind==='taxi'||bus)derived.car.paint='\ud800';if(bus)derived.car.variant='Source ignores saved bus variant';assert(validator.upgrade(structuredClone(derived)),'Source rejects genuine saved road fixture');
 // Capture the exact published Source snapshot before requesting a real tick.
 // A ready backend may advance the following explicit step immediately.
 const saved=JSON.parse(await page.evaluate(async raw=>{await __rust.importSource(raw);return __rust.exportSource(1700000000101);},JSON.stringify(derived)));
 const restored=record('saved-'+kind+'-candidate-published',await page.evaluate(()=>__rust.step(1)));
 const o=owner(restored,kind);assert(restored.game.driving&&o.return_reserved&&o.controlled,'saved road body did not receive linear controlled/return ownership');
 assert((restored.saved_road_gpu_ready||restored.saved_van_gpu_ready)&&(restored.saved_road||restored.saved_van)?.catalogue===12,'actual complete near/far bank not ready');
 assert.equal(saved.car.type,kind);assert.equal(saved.car.variant,bus?null:derived.car.variant);assert.equal(saved.car.paint,bus?SOURCE_BUS_PAINT:kind==='taxi'?TAXI_PAINT:derived.car.paint);if(kind==='sedan')assert.equal(saved.car.ram,false);else assert(!Object.hasOwn(saved.car,'ram'));
 if(bus){
  const b=restored.saved_road.bus,r=restored.source_materials.bus;
  assert.equal(b.source_models,2);assert.equal(b.caption_records,1523);assert.equal(b.caption_routes,602);
  assert.equal(b.restored_line,null);assert.equal(b.restored_passengers,0);assert.equal(b.invented_driver,false);assert.equal(b.moving_wheel_shader,false);
  assert.equal(r.actors,1);assert(r.instances>0);assert.equal(r.resident_caption_sets,0);
  assert(owner(restored,kind).source_bus_picture,'actual Source bus body picture missing');
 }
 if(['sedan','coupe'].includes(kind)){
  assert.equal(restored.saved_road.formed?.class,kind);assert.equal(restored.saved_road.formed?.near_substitute,false);
  assert(restored.source_materials.formed?.[kind]?.ready,'genuine complete formed GPU family absent');
  assert(restored.source_materials.formed?.[kind]?.instances>0,'selected formed model did not draw');
 }
 for(const field of ['clock','money','health','heat','weather','street','jobs','rep'])assert.deepEqual(saved[field],derived[field]);
 // Native in-cab eye rule (NativeCockpit): Bus/Minibus by Source VR_CAB, Van/
 // Hatch/Sedan always, other ordinary bodies only with their Source variant.
 const cab=bus||['van','hatch','sedan'].includes(kind)||saved.car.variant!=null;
 const seat={};
 for(const v of ['third','eye','overhead']){
  // A step held for support draws no frame; wait for an actual camera frame
  // (bounded), never accepting a held/third-person camera as the seat.
  const drawn=(await page.evaluate(()=>__rust.status())).cockpit.frames;let s,steps=0;
  do{s=await page.evaluate(v=>{__rust.view(v);return __rust.step(1);},v);steps++;}while(v==='eye'&&cab&&s.cockpit.frames===drawn&&!s.cockpit.refusal&&steps<30);
  const c=s.cockpit,r=c.render;
  if(v==='eye'&&cab){
   // Settled on the first frame: the camera IS the shared seat frame on the
   // drawn body, and only this body's glass/SELF are hidden with it.
   assert.equal(c.profile,'NativeCockpit',`seated eye refused: ${c.refusal}`);assert.equal(c.refusal,null);
   assert.deepEqual(c.body,bus?{Bus:o.id}:{City:o.id});assert.deepEqual(s.camera.eye,c.eye);assert.equal(s.camera.fov,55);assert.equal(s.camera.near,0.055);
   assert(c.hide_self&&c.hide_own_glazing&&r.self_hidden&&!r.original_hatch,'in-cab eye without its own cockpit bits');
   if(bus)assert(r.bus!=null&&r.city===null);else assert.deepEqual(r.city,o.id);
   assert(Math.hypot(c.eye[0]-s.game.car.x,-c.eye[2]-s.game.car.y)<7&&c.local_eye[1]>0.8&&c.local_eye[1]<2.6,'eye is not at the actual seat');
   const again=await page.evaluate(()=>__rust.step(1));assert.deepEqual(again.camera.eye,again.cockpit.eye,'seated eye left the seat on the next frame');
   Object.assign(seat,{profile:c.profile,body:c.body,local_eye:c.local_eye,steps_to_first_cab_frame:steps});
  }else{
   // Chase/overhead (and a body native refuses): whole car, no cockpit bits.
   assert.equal(c.profile,null);assert(!r.self_hidden&&r.city===null&&r.bus===null&&!r.original_hatch,'cockpit bits without the in-cab eye');
   if(v==='eye')Object.assign(seat,{profile:null,refusal:c.refusal});
  }
  await page.screenshot({path:join(out,'saved-'+kind+'-seated-'+v+'.png')});
 }
 await page.evaluate(()=>__rust.view('third'));
 return {source_validator_sha256:validator.sha256,exact_source_snapshot_before_first_step:true,genuine_saved_road_class:kind,genuine_saved_base_van:kind==='van',all8catalogue_preserved:true,initial_full_id:o.id,initial_body:body(restored),seated_eye:seat,placement_source:'Actual ordinary Hatch exit Source capture; only canonical car descriptor and heading derived by existing native helper. Clock/geography/opaque fields preserved.',audio_scope:'Actual shared door recipes; impact/engine/world recordings remain required.',full_browser_parity:false};
}
export async function observeVanReturn(page,out,record){return observeRoadReturn(page,out,record,'van');}
export async function observeRoadReturn(page,out,record,kind){
 const parked=await page.evaluate(()=>__rust.status()),p=physics(parked),o=owner(parked,kind);
 assert(!parked.game.driving&&!parked.game.boarding.play&&o.parked&&!o.controlled&&!o.return_reserved,'normal saved road exit did not return the same linear lease');
 const id=o.id,handle=body(parked),epoch=p.epoch;
 // A door-side re-entry can start directly in its uninterruptible open phase.
 // Ordinary left strafe creates a genuine walking approach before cancel.
 // Keep inside Source's 1.8 m capsule selection reach: 45 steps put the real
 // 12 m Bus at gap 1.856 m after the streamed route, outside ordinary E reach.
 const apart=record('saved-'+kind+'-walked-away-for-approach',await page.evaluate(async ()=>{__rust.view('third');await __rust.step(36,{steer:1,strafe:true});return __rust.step(20);}));
 assert(!apart.game.driving&&!apart.game.boarding.play);
 assert(Math.hypot(apart.game.walker.x-parked.game.walker.x,apart.game.walker.y-parked.game.walker.y)>1,'ordinary strafe did not leave the real door');
 // A real E approach cancellation returns the exact same parked body/lease.
 assert(await page.evaluate(()=>__rust.interact()),'ordinary E did not select same parked road body');
 const entering=record('saved-'+kind+'-reentry-approach',await page.evaluate(()=>__rust.status()));owner(entering,kind);
 assert(!entering.game.driving&&entering.game.boarding.play?.phase==='walk','real cancellable road walking approach missing');
 assert(await page.evaluate(()=>__rust.interact()),'ordinary E did not cancel actual road approach');
 const canceled=record('saved-'+kind+'-canceled-approach',await page.evaluate(()=>__rust.step(2)));
 assert(!canceled.game.driving&&!canceled.game.boarding.play&&owner(canceled,kind).parked);
 assert.deepEqual(owner(canceled,kind).id,id);assert.deepEqual(body(canceled),handle);assert.equal(physics(canceled).epoch,epoch);
 assert(await page.evaluate(()=>__rust.interact()),'same parked road body no longer selectable after cancellation');
 const entered=record('saved-'+kind+'-same-body-reentered',await page.evaluate(()=>__rust.step(180)));
 assert(entered.game.driving&&!entered.game.boarding.play&&owner(entered,kind).return_reserved);
 assert.deepEqual(owner(entered,kind).id,id);assert.deepEqual(body(entered),handle);assert.equal(physics(entered).epoch,epoch);
 assert(await page.evaluate(()=>__rust.interact()),'second ordinary same-body road exit failed');
 const exited=record('saved-'+kind+'-same-body-returned',await page.evaluate(()=>__rust.step(180)));
 assert(!exited.game.driving&&!exited.game.boarding.play&&owner(exited,kind).parked);
 assert.deepEqual(owner(exited,kind).id,id);assert.deepEqual(body(exited),handle);assert.equal(physics(exited).epoch,epoch);
 const pictured=await page.evaluate(()=>{__rust.view('third');return __rust.step(1);});await page.screenshot({path:join(out,'saved-'+kind+'-parked-and-self-third.png')});
 // The picture is an actual step; subsequent Source-save assertions must use
 // that final state, rather than the pre-picture clock returned above.
 return {exited:pictured,receipt:{actual_canceled_entry_returned_same_lease:true,actual_parked_reentry_same_body:true,final_full_id:id,final_body:handle}};
}
