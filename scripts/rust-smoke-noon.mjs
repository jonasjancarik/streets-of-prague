// Controlled scene input via a real owned native save, never a user profile or
// an invented whole SaveData. Caller owns both native child lifetimes and logs.
import {readFileSync,writeFileSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
const hash=bytes=>createHash('sha256').update(bytes).digest('hex');
export async function seedNoonSave({out,profile,call,stop}) {
  assert.equal(resolve(profile),resolve(out,'profile'),'noon may patch only this fresh evidence profile');
  const slot='hand:1';
  await call({op:'save',slot});
  const until=Date.now()+15000;let state;
  while(Date.now()<until){
    state=await call({op:'status'});
    if(!state.save.busy){assert.equal(state.save.last_slot,slot,'native manual source save failed');break;}
    await new Promise(r=>setTimeout(r,30));
  }
  assert(state&&!state.save.busy,'native noon seed save timed out');
  assert(!state.game.driving&&!state.game.boarding.play,'noon seed must be an actual cold on-foot save');
  await stop(); // All native background writes must retire before editing hand:1.
  const file=join(profile,`kv-${Buffer.from(`save:${slot}`).toString('hex')}.json`);
  const raw=readFileSync(file,'utf8'),data=JSON.parse(raw),original=structuredClone(data);
  assert.equal(data.v,2);assert.equal(data.car,null);assert(Number.isFinite(data.clock));
  assert(data.clock>=0&&data.clock<7*86400,'invalid source save clock');
  data.clock=43200;
  const next=JSON.stringify(data),checked=JSON.parse(next);
  const rest=structuredClone(checked);delete rest.clock;delete original.clock;
  assert.deepEqual(rest,original,'noon seed modified fields other than clock');
  assert.equal(checked.clock,43200);
  writeFileSync(file,next);
  const evidence={scope:'native cold manual hand:1 save; only clock changed; fresh child resumes the same isolated profile',
    slot,patched_fields:['clock'],original_clock:JSON.parse(raw).clock,clock:43200,
    actor_position:[state.game.walker.x,state.game.walker.y],source_geography:{lat:data.lat,lon:data.lon,heading:data.heading},
    before_sha256:hash(raw),after_sha256:hash(next),admitted_city_actors_before:state.traffic?.state?.active??0,
    city_state_saved:false,fresh_population_after_resume:true};
  writeFileSync(join(out,'noon-source-save-seed.json'),JSON.stringify(evidence,null,2));
  return evidence;
}
export function assertNoonResume(state,seed) {
  assert.equal(state.progress.clock,43200,'native resume did not install noon source clock');
  assert(!state.restoring&&!state.game.driving&&!state.game.boarding.play);
  assert(Math.hypot(state.game.walker.x-seed.actor_position[0],state.game.walker.y-seed.actor_position[1])<.001,'noon resume changed actual starting position');
  // Source restores a saved heading only for a car. An on-foot teleport
  // retains the actual spawn heading; the scene observer turns ordinarily.
  assert(Number.isFinite(state.game.walker.h),'source on-foot spawn heading is invalid');
}
