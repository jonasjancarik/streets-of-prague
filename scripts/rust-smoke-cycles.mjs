// Practical cycle encounter through the owned native harness. No placement,
// spawn, velocity, seed, damage or effect commands. Missing natural encounters
// are bounded failures; the harness retains last status, trace and screenshots.
import assert from 'node:assert/strict';

export const actorKey = p => `${p.id.slot}:${p.id.generation}`;
export const cyclePoses = s => [...(s.traffic?.cycle_poses ?? []), ...(s.motion?.cycle_poses ?? [])];
export const allVehicles = s => [...(s.traffic?.poses ?? []), ...(s.motion?.poses ?? []), ...cyclePoses(s)];
const clamp = (n, lo = -1, hi = 1) => Math.max(lo, Math.min(hi, n));
const wrap = n => Math.atan2(Math.sin(n), Math.cos(n));
const speed = c => Math.hypot(c.vx, c.vy);

export function validateCycles(s) {
  const c = s.cycles;
  assert(c?.requested, '--cycles must expose the actual installed cycle path');
  assert.equal(c.contacts?.fault, null, 'cycle contact/bag owner faulted');
  if(c.ready&&s.car_environment?.renderer?.staged)assert(c.environment_ready,'cycle body lost the same prepared car-environment owner');
  const poses = cyclePoses(s);
  assert(poses.length <= 1024 && poses.filter(p => p.rider).length <= 7, 'cycle riders exceeded the genuine ejection reserve');
  for (const p of poses) {
    assert(['bike', 'moto'].includes(p.kind), `invented cycle kind ${p.kind}`);
    assert([p.x, p.y, p.h, p.height, p.vx, p.vy, ...p.paint].every(Number.isFinite));
    assert(p.paint.length === 4 && p.paint[3] === 1 && p.paint.slice(0, 3).every(n => n >= 0 && n <= 1));
    assert(p.id.slot >= 0 && p.id.slot < 1024 && p.id.generation > 0);
  }
  assert((s.crowd?.state?.active ?? 0) <= 8, 'actual ejected crowd exceeded its reserved capacity');
  const ids = [...allVehicles(s), ...(s.crowd?.state?.poses ?? [])].map(actorKey);
  assert.equal(new Set(ids).size, ids.length, 'cycle/car/person ownership aliases');
  return s;
}

// Snapshot simulation-owned state, excluding render clocks/claims/counters.
// Camera captures and GPU rebuild may publish new packets while paused.
export function cycleOwnership(s) {
  return {
    poses: cyclePoses(s).map(({id,kind,courier,paint,x,y,h,height,level,vx,vy,angular_velocity,loose,braking,rider}) =>
      ({id,kind,courier,paint,x,y,h,height,level,vx,vy,angular_velocity,loose,braking,rider})),
    contacts: s.cycles.contacts,
    people: s.crowd.state.poses,
  };
}

export async function checkCycles({call, step, mark, shot, onReceipt = () => {}}) {
  let s = validateCycles(await call({op: 'status'}));
  assert(!s.game.driving && !s.game.boarding.play, 'cycle route starts beside the real parked hatch');
  const receipt = {observed_kinds: [], captured_kinds: [], missing_visual_kinds: ['bike','moto'],
    full_all_kind_visual_qualification: false, observations: [], ejection: null,
    route: 'ordinary Zborovska northbound encounter', forced_encounter: false};
  onReceipt(receipt); // Preserve partial coverage in the harness's failure evidence too.
  const seen = new Set();
  function observe() {
    validateCycles(s);
    for (const p of cyclePoses(s)) if (!seen.has(p.kind)) {
      seen.add(p.kind);
      receipt.observed_kinds.push(p.kind);
      receipt.observations.push({kind: p.kind, id: p.id, x: p.x, y: p.y, rider: p.rider, courier: p.courier});
    }
  }
  // Enter early while the first naturally opposing rider is still ahead.
  // Waiting for a stationary close capture before boarding lets it pass behind.
  // Keep TPV active; overhead is an inspection view, never the idle view.
  observe();
  await call({op: 'view', view: 'third'});
  s = await call({op: 'status'});
  const walked = s.game.distance_walked;
  // The actual default walker starts outside source interaction reach. Restore
  // the same north-facing ordinary approach used by the existing car smoke;
  // the harness initial civilian inspections changed the camera orbit.
  await call({op: 'orbit', yaw: Math.PI / 2 - s.game.walker.h, pitch: 0});
  s = await step({throttle: 1}, 45);
  assert(s.game.distance_walked - walked > 1, 'ordinary hatch approach did not walk');
  mark('cycle-hatch-approach', s);
  s = await call({op: 'interact'});
  assert(s.game.boarding.play, 'cycle encounter must use ordinary timed hatch entry');
  for (let i = 0; i < 360 && (!s.game.driving || s.game.boarding.play); i++) { s = await step(); observe(); }
  assert(s.game.driving && !s.game.boarding.play, 'ordinary Physical hatch entry failed');
  const start = {...s.game.car};
  mark('cycle-hatch-occupied', s);
  async function inspectNear(p) {
    const distance = Math.hypot(p.x-s.camera.eye[0],p.height-s.camera.eye[1],p.y+s.camera.eye[2]);
    s = await call({op:'pause',value:true});
    mark(`cycle-${p.kind}-near-paused`,s);
    let drawn = 0, riders = 0;
    for (const view of ['third','eye','overhead']) {
      s = await call({op:'status'});
      const current = cyclePoses(s).find(q => actorKey(q) === actorKey(p));
      assert(current?.rider,'paused close rider changed ownership');
      const c = s.game.car;
      const meta = await shot(`cycle-${p.kind}-${view}`,view,Math.atan2(current.y-c.y,current.x-c.x)-c.h);
      // Actual renderer key order: kind*8 + courier*2 + fitted.
      drawn += meta.cycles.render.key_counts.slice(p.kind==='bike'?0:8,p.kind==='bike'?8:16).reduce((a,b)=>a+b,0);
      riders += meta.cycles.view.simple_riders+meta.cycles.view.detailed_riders;
    }
    await call({op:'view',view:'third'});
    await call({op:'orbit',yaw:0,pitch:0});
    s = await call({op:'pause',value:false});
    assert(drawn>0,`natural near ${p.kind} submitted no frame from the inspected views`);
    assert(riders>0,`natural near ${p.kind} submitted no actual rider`);
    const observation=receipt.observations.find(o=>o.kind===p.kind);
    observation.captured=true;
    observation.close_capture={id:p.id,x:p.x,y:p.y,camera_distance_m:distance};
    receipt.captured_kinds.push(p.kind);
    receipt.missing_visual_kinds=['bike','moto'].filter(kind=>!receipt.captured_kinds.includes(kind));
    mark('cycle-near-inspected-resumed',s);
  }
  // Same actual road corridor as the ordinary car-impact smoke. The target is
  // a naturally opposing rider inside it; never chase one across a pavement or
  // beyond the northern junction into the surveyed pedestrian stairs.
  let target = null;
  for (let i = 0; i < 3600 && !receipt.ejection;) {
    observe();
    const c = s.game.car;
    const candidates = (s.traffic.cycle_poses ?? []).filter(p => p.rider && p.vy < -.25
      && p.y > c.y - 2 && p.y < c.y + 90 && p.x >= -5 && p.x <= -1);
    target = candidates.find(p => target && actorKey(p) === actorKey(target))
      ?? candidates.sort((a, b) => a.y - b.y)[0] ?? null;
    if(target&&receipt.captured_kinds.length===0&&
      Math.hypot(target.x-s.camera.eye[0],target.height-s.camera.eye[1],target.y+s.camera.eye[2])<=25) {
      await inspectNear(target); observe();
    }
    const before = new Map((s.traffic.cycle_poses ?? []).map(p => [actorKey(p), structuredClone(p)]));
    const available = !!target && c.y < start.y + 100;
    const aim = [target ? clamp(target.x, -5, -1) : -3, c.y + 8];
    const dx = aim[0] - c.x, dy = aim[1] - c.y, d = Math.hypot(dx, dy), v = speed(c);
    const curve = 2 * Math.sin(wrap(Math.atan2(dy, dx) - c.h)) / Math.max(d, 3);
    const range = Math.min(Math.atan(2.42 / 5.28), .065 + Math.atan(2.42 * 12 / (v * v + 1)));
    // A just-passed rider can still contact this frame. Its real ejection and
    // body events are per-step, so batching must consider ALL true cycles,
    // including loose ones, rather than only the current forward target.
    const nearCycle=cyclePoses(s).some(p=>Math.hypot(p.x-c.x,p.y-c.y)<=40);
    const count=available||nearCycle?1:Math.min(30,3600-i);
    s = await step(available ? {throttle: clamp((6 - v) * .8), steer: clamp((Math.atan(2.42 * curve) + .0027 * v * v * curve) / range)} : {handbrake: true},count);
    i+=count;
    validateCycles(s);
    assert(s.game.driving, 'real cycle contact unexpectedly removed the occupied player');
    assert(Math.hypot(s.game.car.x - start.x, s.game.car.y - start.y) < 115, 'bounded ordinary encounter left its qualified road corridor');
    for (const event of s.cycles.contacts.events) {
      const old = before.get(actorKey({id: event.car}));
      if (!old) continue;
      const impact = s.motion.events.find(e => e.detached && actorKey({id:e.detached}) === actorKey(old)
        && (e.a === 'Foreground' || e.b === 'Foreground'));
      if (!impact) continue; // An unrelated genuine NPC accident is not this Physical encounter.
      const loose = s.motion.cycle_poses.find(p => actorKey(p) === actorKey(old));
      const person = s.crowd.state.poses.find(p => actorKey(p) === actorKey({id: event.person}));
      assert(loose && !s.traffic.cycle_poses.some(p => actorKey(p) === actorKey(old)), 'cycle shunt duplicated or lost the original car lease');
      assert(!loose.rider && person?.state === 'down', 'real rider was not transferred to an actual Down person');
      assert.equal(person.rider_seed, old.rider.seed, 'ejection replaced the genuine claimed rider seed');
      if (event.bag != null) assert(s.cycles.contacts.bags.some(b => b.bag_id === event.bag), 'courier ejection lost its real bag');
      receipt.ejection = {event, impact, cycle_before: old, cycle_after: structuredClone(loose), person: structuredClone(person)};
      mark('cycle-same-id-ejected', s);
      break;
    }
    if (i % 600 === 0) mark(`cycle-approach-${i / 60}s`, s);
  }
  assert(receipt.ejection, 'bounded ordinary controls produced no real cycle shunt/ejection; inspect retained route/status evidence before revising');
  assert(receipt.captured_kinds.length>0,'real encounter omitted its close mounted-rider inspection');
  s = await step({handbrake: true}, 30);
  mark('cycle-ejected-coast', s);
  // Driving Eye intentionally remains a chase camera. Stop and use source
  // timed exit so this inspection is from a real pedestrian's eye height.
  for(let i=0;i<360&&speed(s.game.car)>.15;i++)s=await step({handbrake:true});
  assert(speed(s.game.car)<=.15,'ordinary brakes did not stop the occupied hatch');
  s=await call({op:'interact'});
  assert(s.game.boarding.play,'pedestrian inspection must use timed hatch exit');
  for(let i=0;i<360&&(s.game.driving||s.game.boarding.play);i++)s=await step();
  assert(!s.game.driving&&!s.game.boarding.play,'ordinary timed exit did not complete');
  await call({op:'view',view:'eye'});
  s=await step({},30); // Settle actual source eyeH after leaving the cabin.
  const fallenKey=actorKey({id:receipt.ejection.event.person});
  const fallen=()=>s.crowd.state.poses.find(p=>actorKey(p)===fallenKey);
  assert(fallen(),'actual ejected person disappeared before pedestrian inspection');
  s=await call({op:'pause',value:true});
  const eyeEvidence=[];
  for(const view of ['third','eye','overhead']){
    s=await call({op:'status'});
    const p=fallen(),w=s.game.walker;
    assert(p,'paused ejected person changed ownership');
    const distance=Math.hypot(p.x-w.x,p.y-w.y);
    assert(distance<=36,'actual ejected person is outside the pedestrian inspection reach');
    const yaw=wrap(Math.atan2(p.y-w.y,p.x-w.x)-w.h);
    const pitch=view==='eye'?clamp(Math.atan2(p.height+(p.state==='down'?.4:1)-s.camera.eye[1],Math.max(distance,.1)),-.6,.1):0;
    const meta=await shot(`cycle-ejected-${view}`,view,yaw,pitch);
    if(view==='eye'){
      assert(!meta.game.driving&&!meta.game.boarding.play,'Eye capture remained inside the car');
      const eye=meta.camera.eye;
      const support=await call({op:'surface',x:eye[0],y:-eye[2],level:meta.game.walker_support.level??0});
      assert(support.ready&&Number.isFinite(support.height),'pedestrian eye has no actual ready support');
      const height=eye[1]-support.height;
      // Source standing eyeH is1.75m; allow ordinary slope/head easing around
      // normal human eye height, and reject the previous elevated chase view.
      assert(height>=1.45&&height<=1.95,`pedestrian Eye height ${height}m is not human scale`);
      const actual=meta.crowd.state.poses.find(p=>actorKey(p)===fallenKey);
      assert(actual,'pedestrian capture lost the actual ejected person');
      if(meta.cycles.view.first_rider&&actorKey({id:meta.cycles.view.first_rider})===actorKey({id:receipt.ejection.event.car})){
        assert(meta.cycles.view.detailed_actor&&actorKey({id:meta.cycles.view.detailed_actor})===fallenKey,'actual M013 handoff was not submitted at pedestrian Eye height');
      }
      if(receipt.ejection.event.bag!=null){
        assert(meta.cycles.contacts.bags.some(b=>b.bag_id===receipt.ejection.event.bag),'pedestrian inspection lost the genuine courier bag');
        assert(meta.capture_draw.ground_bag_instances>0,'genuine courier bag was not submitted at pedestrian Eye height');
      }
      eyeEvidence.push({view,eye,support,height_m:height,person:actual,view_state:meta.cycles.view});
    }
  }
  receipt.pedestrian_eye=eyeEvidence;
  s=await call({op:'pause',value:false});
  mark('cycle-pedestrian-inspected',s);
  await call({op:'view',view:'third'});
  await call({op:'orbit',yaw:0,pitch:0});
  s=await call({op:'interact'});
  assert(s.game.boarding.play,'post-inspection return must use timed hatch entry');
  for(let i=0;i<360&&(!s.game.driving||s.game.boarding.play);i++)s=await step();
  assert(s.game.driving&&!s.game.boarding.play,'ordinary timed reentry did not complete');
  mark('cycle-hatch-reoccupied',s);
  s = await call({op: 'status'});
  const id = actorKey({id: receipt.ejection.event.car});
  assert(s.motion.cycle_poses.some(p => actorKey(p) === id), 'ejected car lost its retained loose owner');
  if (s.cycles.view.first_rider && actorKey({id:s.cycles.view.first_rider}) === id) {
    assert(s.cycles.view.ejected_person, 'first actual rider controller omitted the ejection handoff');
    assert.equal(actorKey({id:s.cycles.view.ejected_person}), actorKey({id:receipt.ejection.event.person}),
      'first real rider controller did not transfer to its actual new person lifetime');
  }
  return {state: s, receipt};
}
