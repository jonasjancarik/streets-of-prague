// Actual ordinary shared-Core route, not a second movement implementation.
import assert from 'node:assert/strict';
import {join} from 'node:path';
import {pursuit} from './rust-driving-controls.mjs';
export async function observeSourceWorld(page,out,record){
 const first=await page.evaluate(()=>__rust.status());
 assert.equal(first.streaming?.profile,'source_ground_streaming');
 assert(first.game.driving,'Source boundary route starts after genuine E boarding');
 const until=Date.now()+90000;
 let state=first,calls=0;
 const start=[first.game.car.x,first.game.car.y],points=[[start[0],-35]];
 while(state.game.car.y<=-45){
  const bounded=Date.now()<until&&calls++<240&&state.fixed_steps-first.fixed_steps<2400;
  if(!bounded)record('source-north-route-bound',state);
  assert(bounded,'bounded ordinary Source north route did not cross the real tile boundary');
  const driven=pursuit(state,0,start,points,{cruise:5,turnSpeed:3});
  assert(!driven.reached,'north target completed before the real boundary');
  state=await page.evaluate(input=>__rust.step(30,input),driven.input);
  assert.equal(state.streaming.counts.failed,0,JSON.stringify(state.streaming));
  await page.waitForTimeout(1); // Actual fetch/build completions can publish.
 }
 record('source-2_1-to-2_2-ordinary-drive',state);
 if(first.streaming.physics?.requested){
  const a=first.streaming.physics,b=state.streaming.physics;
  assert(!b.r2.pending_contacts,'real Source road readback not acknowledged');
  const owned=a.owned;assert.equal(!!b.owned,!!owned);if(owned){assert(b.r2.owned_four_wheel&&b.owned.live);assert.equal(b.r2.owned_four_wheel.class,a.r2.owned_four_wheel.class);assert.deepEqual(b.owned.id,owned.id);assert.equal(b.r2.original_present,b.owned.original_present);}else{assert(b.r2.original_present);}
  assert.equal(b.epoch,a.epoch,'tile streaming replaced the CPU Scene');
  assert.deepEqual(owned?b.r2.owned_four_wheel.body_handle:b.r2.body_handle,owned?a.r2.owned_four_wheel.body_handle:a.r2.body_handle,'tile crossing duplicated/replaced actual body');
  assert.equal(b.scene.steps-a.scene.steps,state.fixed_steps-first.fixed_steps,'multiple/no Scene steps per shared Game step');
  assert(b.scene.chunks>=1&&b.scene.props===0,'bounded Original road profile created foreign props');
 }

 if(state.source_materials.requested){
  assert(state.source_materials.ready,'Source HDR target not current');
  assert(state.source_materials.draws.world_draws>0,'actual Source world not drawn through HDR');
  if(state.source_materials.actor_contract==='detailed'){assert(state.source_materials.detailed_gpu_ready&&state.source_materials.detailed.pose_ready,'actual detailed Source actor bank not ready');assert(state.source_materials.detailed.registration>=100000&&state.source_materials.detailed.registration<=999999,'formed Source registration lost');}
  assert(state.streaming.material_gpu_charge>0&&state.streaming.material_cpu_bytes>0,'Source material owner missing its prepaid invoice');
 }
 assert(state.game.distance_driven>first.game.distance_driven+90);
 assert(state.streaming.resident_tickets.some(r=>r.ticket.tile[0]===2&&r.ticket.tile[1]===2&&['coarse','fine'].includes(r.readiness)),'actual destination page never became playable');
 // Full Source adapters keep authoritative pose/clock fields through an actual
 // asynchronous indexed-support preparation. No new save schema is introduced.
 const raw=await page.evaluate(()=>__rust.exportSource(1700000000008));
 await page.evaluate(async raw=>{await __rust.importSource(raw);},raw);
 const restored=await page.evaluate(()=>__rust.status());
 assert(restored.game.driving);
 if(state.streaming.physics?.requested){assert.equal(restored.streaming.physics.epoch,state.streaming.physics.epoch+1,'Source reload did not publish new candidate Scene');assert.equal(restored.streaming.physics.scene.steps,0,'reload advanced candidate before ordinary input');assert(restored.streaming.physics.owned?restored.streaming.physics.r2.owned_four_wheel:restored.streaming.physics.r2.original_present);}
 assert(Math.hypot(restored.game.car.x-state.game.car.x,restored.game.car.y-state.game.car.y)<.003,'Source geographic save roundtrip exceeded the existing 3mm placement allowance');
 const after=JSON.parse(await page.evaluate(()=>__rust.exportSource(1700000000008))),before=JSON.parse(raw);
 for(const field of ['at','area','v','clock','money','health','heat','car','jobs','rep','weather','street'])assert.deepEqual(after[field],before[field],'Source streamed save changed '+field);
 await page.evaluate(()=>__rust.view('third'));await page.evaluate(()=>__rust.step(1));
 await page.screenshot({path:join(out,'source-north-boundary-third.png')});
 return {source_ground_route:true,ordinary_boundary:'2_1 -> 2_2',fixed_steps:state.fixed_steps-first.fixed_steps,retained:state.streaming,full_native_parity:false,device_appearance_review_required:true};
}
