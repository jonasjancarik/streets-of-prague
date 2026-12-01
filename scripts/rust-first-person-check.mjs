// Installed F11 actions on the route harness's confirmed owned child.
// CPU syntax checks do not qualify the actual camera, input or device path.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';

const key = 'firstPersonOptions';
const file = profile => join(profile, `kv-${Buffer.from(key).toString('hex')}.json`);
const freeze = s => ({elapsed:s.game.elapsed,clock:s.progress.clock,
  walker:[s.game.walker.x,s.game.walker.y,s.game.walker.h],car:s.game.car});
function prefs(s) {
  const p=s.first_person_settings;
  assert(p&&Number.isFinite(p.fov)&&Number.isFinite(p.sensitivity),'native camera settings status unavailable');
  return p;
}
export function retainedFirstPerson(s, receipt, profile) {
  const p=prefs(s);
  assert.equal(p.fov,receipt.fov,'camera FOV did not survive scene/context recreation');
  assert.equal(p.sensitivity,receipt.sensitivity,'look sensitivity did not survive scene/context recreation');
  assert.equal(p.profile_mode,'Ready');
  const raw=JSON.parse(readFileSync(file(profile),'utf8'));
  assert.deepEqual(raw,receipt.persisted,'canonical camera preference changed during game save/load');
  return p;
}
export async function checkFirstPerson({call,step,shot,mark,profile,deviceLoss=false}) {
  let state=await call({op:'status'});
  assert(!state.game.driving&&!state.game.boarding.play&&!state.game.paused,
    'F11 route check requires completed ordinary car exit');
  assert.equal(prefs(state).profile_mode,'Ready');
  async function view(view) {
    state=await call({op:'view',view});
    state=await step({},30);
    return state.camera.fov;
  }
  const thirdFov=await view('third'),topFov=await view('overhead');
  await view('eye');
  const initial=prefs(state);
  assert.equal(state.camera.fov,initial.fov,'on-foot Eye did not use canonical loaded FOV');
  const before=freeze(state);
  state=await call({op:'first_person_settings',action:'toggle'});
  assert(prefs(state).open&&state.game.paused,'F11 failed to own pause');
  assert(!state.audio_context.running,'camera panel did not hold source audio clock');
  state=await step({throttle:1},30);
  assert.deepEqual(freeze(state),before,'camera-settings pause advanced gameplay or clock');
  async function action(action) {
    state=await call({op:'first_person_settings',action});
    assert(prefs(state).open&&state.game.paused);
    assert.deepEqual(freeze(state),before,'camera control advanced simulation');
    return prefs(state);
  }
  async function select(index) {
    for(let i=0;i<2&&prefs(state).selection!==index;i++)await action('down');
    assert.equal(prefs(state).selection,index);
  }
  async function repeat(actionName,count) {
    assert(count<=41,'bounded range traversal');
    for(let i=0;i<count;i++)await action(actionName);
  }
  await select(0);
  await repeat('left',41);assert.equal(prefs(state).fov,45);
  await action('right');assert.equal(prefs(state).fov,46,'FOV one-degree step unavailable');
  await repeat('right',41);assert.equal(prefs(state).fov,80);
  await repeat('left',20);assert.equal(prefs(state).fov,60);
  assert.equal(state.camera.fov,60,'paused on-foot Eye did not apply actual camera FOV');
  await select(1);
  await repeat('left',41);assert.equal(prefs(state).sensitivity,25);
  await action('right');assert.equal(prefs(state).sensitivity,30,'sensitivity five-percent step unavailable');
  await repeat('right',41);assert.equal(prefs(state).sensitivity,200);
  await repeat('left',15);assert.equal(prefs(state).sensitivity,125);
  assert.equal(prefs(state).last,'Stored','actual camera edit was not persisted');
  const persisted=JSON.parse(readFileSync(file(profile),'utf8'));
  assert.equal(persisted.fov,60);assert.equal(persisted.sensitivity,125);
  assert(['device','gentle','steady'].includes(persisted.motion));
  assert.equal(typeof persisted.vrShortView,'boolean');
  const receipt={fov:60,sensitivity:125,persisted,third_fov:thirdFov,overhead_fov:topFov,
    os_mouse_injection_checked:false,gpu_recreated:false};
  const panelCapture=await shot('first-person-settings','eye');
  assert.equal(prefs(panelCapture).fov,60);
  assert.equal(panelCapture.camera.fov,60);
  mark('f11-real-controls-persisted',state);
  if(deviceLoss) {
    const generation=state.graphics.generation;
    await call({op:'gpu_destroy'});
    const until=Date.now()+30000;
    do {
      state=await call({op:'status'});
      if(state.graphics?.ready&&!state.graphics.initializing)break;
      await new Promise(resolve=>setTimeout(resolve,30));
    } while(Date.now()<until);
    assert(state.graphics?.ready&&!state.graphics.initializing,'F11 GPU recreation timed out');
    assert.equal(state.graphics.generation,generation+1);
    retainedFirstPerson(state,receipt,profile);
    assert(prefs(state).open&&state.game.paused);
    assert.deepEqual(freeze(state),before,'GPU recreation advanced paused gameplay');
    receipt.gpu_recreated=true;
    mark('f11-gpu-owner-retained',state);
  }
  state=await call({op:'first_person_settings',action:'close'});
  assert(!prefs(state).open&&!state.game.paused,'F11 close did not restore running game');
  const eye=await shot('first-person-eye','eye');
  assert.equal(eye.camera.fov,60);
  assert(!eye.game.driving);
  assert.equal(await view('third'),thirdFov,'on-foot camera preference changed Third lens');
  assert.equal(await view('overhead'),topFov,'on-foot camera preference changed overhead lens');
  await view('third');
  // Open from an already-held ordinary pause, then close only the nested panel.
  state=await call({op:'pause',value:true});
  const held=freeze(state);
  state=await call({op:'first_person_settings',action:'toggle'});
  state=await call({op:'first_person_settings',action:'close'});
  assert(state.game.paused&&!prefs(state).open,'camera panel stole prior pause ownership');
  assert.deepEqual(freeze(state),held);
  state=await call({op:'pause',value:false});
  retainedFirstPerson(state,receipt,profile);
  mark('f11-eye-only-and-prior-pause',state);
  return {state,receipt};
}
