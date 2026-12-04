// Existing browser route extension: actual Source BASE Van save -> same shared
// Rapier body -> normal E return/cancel/re-entry; no pose or physics injection.
import assert from 'node:assert/strict';
import {join} from 'node:path';
import {deriveBrowserVan} from './rust-sedan-smoke.mjs';
import {sourceValidator} from './rust-cycle-mount-smoke.mjs';
const physics=s=>s.streaming.physics;
const owner=s=>{const p=physics(s);assert(p.owned?.live&&p.r2.owned_van&&p.r2.owned_four_wheel,'actual saved Van owner/controller absent');assert.deepEqual(p.owned.id,p.r2.owned_four_wheel.id);assert.equal(p.r2.original_present,p.owned.original_present);return p.owned;};
const body=s=>physics(s).r2.owned_four_wheel.body_handle;
export async function beginSavedVan(page,out,record){
 assert(await page.evaluate(()=>__rust.interact()),'ordinary Original Hatch exit failed before Van Source fixture');
 const foot=record('saved-van-genuine-foot-seed',await page.evaluate(()=>__rust.step(180)));
 assert(!foot.game.driving&&!foot.game.boarding.play);
 const seed=JSON.parse(await page.evaluate(()=>__rust.exportSource(1700000000100)));
 assert.equal(seed.car,null);
 const derived=deriveBrowserVan(seed),validator=await sourceValidator();assert(validator.upgrade(structuredClone(derived)),'Source rejects genuine BASE Van fixture');
 await page.evaluate(raw=>__rust.importSource(raw),JSON.stringify(derived));
 const restored=record('saved-van-candidate-published',await page.evaluate(()=>__rust.step(1)));
 const o=owner(restored);assert(restored.game.driving&&o.return_reserved&&o.controlled,'saved Van did not receive linear controlled/return ownership');
 assert(restored.saved_van_gpu_ready&&restored.saved_van?.catalogue===8,'actual complete near/far bank not ready');
 const saved=JSON.parse(await page.evaluate(()=>__rust.exportSource(1700000000101)));
 assert.equal(saved.car.type,'van');assert.equal(saved.car.variant,null);assert.equal(saved.car.paint,derived.car.paint);assert(!Object.hasOwn(saved.car,'ram'));
 for(const field of ['clock','money','health','heat','weather','street','jobs','rep'])assert.deepEqual(saved[field],derived[field]);
 for(const v of ['third','eye','overhead']){await page.evaluate(v=>{__rust.view(v);__rust.step(1);},v);await page.screenshot({path:join(out,'saved-van-seated-'+v+'.png')});}
 await page.evaluate(()=>__rust.view('third'));
 return {source_validator_sha256:validator.sha256,genuine_saved_base_van:true,all8catalogue_preserved:true,initial_full_id:o.id,initial_body:body(restored),placement_source:'Actual ordinary Hatch exit Source capture; only canonical car descriptor and heading derived by existing native helper. Clock/geography/opaque fields preserved.',audio_scope:'Actual shared door recipes; impact/engine/world recordings remain required.',full_browser_parity:false};
}
export async function observeVanReturn(page,out,record){
 const parked=await page.evaluate(()=>__rust.status()),p=physics(parked),o=owner(parked);
 assert(!parked.game.driving&&!parked.game.boarding.play&&o.parked&&!o.controlled&&!o.return_reserved,'normal Van exit did not return the same linear lease');
 const id=o.id,handle=body(parked),epoch=p.epoch;
 // A real E approach cancellation returns the exact same parked body/lease.
 assert(await page.evaluate(()=>__rust.interact()),'ordinary E did not select same parked Van');
 const entering=record('saved-van-reentry-approach',await page.evaluate(()=>__rust.step(1)));owner(entering);
 assert(!entering.game.driving&&entering.game.boarding.play,'real Van get-in approach missing');
 assert(await page.evaluate(()=>__rust.interact()),'ordinary E did not cancel actual Van approach');
 const canceled=record('saved-van-canceled-approach',await page.evaluate(()=>__rust.step(2)));
 assert(!canceled.game.driving&&!canceled.game.boarding.play&&owner(canceled).parked);
 assert.deepEqual(owner(canceled).id,id);assert.deepEqual(body(canceled),handle);assert.equal(physics(canceled).epoch,epoch);
 assert(await page.evaluate(()=>__rust.interact()),'same parked Van no longer selectable after cancellation');
 const entered=record('saved-van-same-body-reentered',await page.evaluate(()=>__rust.step(180)));
 assert(entered.game.driving&&!entered.game.boarding.play&&owner(entered).return_reserved);
 assert.deepEqual(owner(entered).id,id);assert.deepEqual(body(entered),handle);assert.equal(physics(entered).epoch,epoch);
 assert(await page.evaluate(()=>__rust.interact()),'second ordinary same-body Van exit failed');
 const exited=record('saved-van-same-body-returned',await page.evaluate(()=>__rust.step(180)));
 assert(!exited.game.driving&&!exited.game.boarding.play&&owner(exited).parked);
 assert.deepEqual(owner(exited).id,id);assert.deepEqual(body(exited),handle);assert.equal(physics(exited).epoch,epoch);
 await page.evaluate(()=>{__rust.view('third');__rust.step(1);});await page.screenshot({path:join(out,'saved-van-parked-and-self-third.png')});
 return {exited,receipt:{actual_canceled_entry_returned_same_lease:true,actual_parked_reentry_same_body:true,final_full_id:id,final_body:handle}};
}
