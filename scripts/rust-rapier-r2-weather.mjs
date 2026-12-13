// Same existing R2 route/controller; ordinary fixed-weather menu inputs only.
import assert from 'node:assert/strict';
const finite4=v=>Array.isArray(v)&&v.length===4&&v.every(x=>Number.isFinite(x)&&x>=0);
const near=(a,b)=>Math.abs(a-b)<1e-12;
export function checkTires(s,expected=null){
 const t=s.physics?.r2?.tires,a=t?.applied;
 assert(s.physics?.r2_weather_supported&&t.profile==='source_road_multiplier_rapier_grip_limit'&&a,'actual R2 weather tire consumer absent');
 for(const field of['friction_slip','side_friction_stiffness'])assert(finite4(a[field])&&finite4(t['baseline_'+field]),'finite four-wheel target/baseline required');
 const c=a.conditions,w=s.game.car.physical_spec.weather;
 assert([c.wet,c.snow,c.street_snow,w].every(v=>Number.isFinite(v)&&v>=0&&v<=1)&&typeof c.driven==='boolean');
 const multiplier=1-(c.driven?w*Math.max(.25*c.wet,.45*c.snow*c.street_snow,.25*c.snow):0);
 assert(near(a.multiplier,multiplier),'actual Source road multiplier differs');
 for(let i=0;i<4;i++){
  assert(near(a.friction_slip[i],t.baseline_friction_slip[i]*multiplier),'compounded/stale friction target');
  assert.equal(a.side_friction_stiffness[i],t.baseline_side_friction_stiffness[i],'lateral stiffness baseline changed');
 }
 if(expected)assert.deepEqual(c,expected,'tires did not consume exact pre-Weather-update road conditions/role');
 return structuredClone(a);
}
function roadBefore(s){const c=s.progress.weather.conditions;return{wet:c.wet,snow:c.cover,street_snow:1-c.cleared,driven:true};}
// Derived installed-kit witness on the existing weather pictures. Old frozen
// binaries stay usable and explicitly produce no witness for this new consumer.
export function coachSkyCapture(s,installed=s){
 // Capture receipts have the draw cohort; the already-read current status has
 // the installed owner. No additional IPC/status assembly for this witness.
 const e=installed.shared_lighting?.car_environment?.renderer;
 if(!e||!Object.hasOwn(e,'sedan_sky_reflection'))return null;
 const applicable=installed.shared_lighting.atmosphere?.ready;
 assert.equal(typeof applicable,'boolean','actual atmosphere profile readiness absent');
 const d=s.capture_draw,sedan=d?.formed_sedan_draws>0,coupe=d?.formed_coupe_draws>0;
 if(applicable&&sedan)assert.equal(e.sedan_sky_reflection,true,'drawn detailed Sedan lacks authentic moving sky consumer');
 if(applicable&&coupe)assert.equal(e.coupe_sky_reflection,true,'drawn detailed Coupe lacks authentic coach-glass sky consumer');
 return{applicable,sedan_drawn:sedan,coupe_drawn:coupe,sedan_consumer:e.sedan_sky_reflection,coupe_consumer:e.coupe_sky_reflection,visual_review_required:true};
}
export async function observeWeather({call,step,shot,mark,guard,drive,source,ready,sprayCheck=false}){
 // Shared ordinary menu helper belongs to the complete precipitation slice.
 const {selectWeather,waitWeather,weatherCapture}=await import('./rust-weather-check.mjs');
 let s=await call({op:'status'});assert(s.game.driving&&!s.game.boarding.play&&!s.game.paused);
 const body=structuredClone(s.physics.r2.body_handle),start=s.physics.scene.steps,receipts=[];
 const a=source.approach_points[sprayCheck?2:1],b=source.approach_points[sprayCheck?3:2];
 assert(Math.hypot(b[0]-a[0],b[1]-a[1])>=8,'bounded already-traversed Source street segment missing');
 const spray=[];let sprayObserved=false;
 const midpoint=a.map((v,i)=>v+(b[i]-v)*.5);
 const sameOwner=v=>{guard(v);assert.deepEqual(v.physics.r2.body_handle,body);assert(v.game.driving&&!v.game.boarding.play);};
 async function sample(){
  s=await call({op:'status'});sameOwner(s);const conditions=roadBefore(s),seq=s.physics.scene.steps;
  s=await step({handbrake:true},1);sameOwner(s);assert.equal(s.physics.scene.steps,seq+1);
  return checkTires(s,conditions);
 }
 for(const kind of['rain','snow']){
  s=await selectWeather({call,step,shot:(name)=>shot('r2-'+name,'third')},kind);sameOwner(s);
  let waited=0;const until=Date.now()+90000;
  const accumulated=v=>{const c=v.progress.weather.conditions;return kind==='rain'?c.rain>.9&&c.wet>.4:c.snow>.9&&c.cover>.6;};
  while(!accumulated(s)&&waited<9000&&Date.now()<until){s=await step({handbrake:true},60);sameOwner(s);waited+=60;}
  assert(accumulated(s),`${kind}: actual Source weather accumulation bounds exhausted`);
  const before=await sample();assert(before.multiplier<1,'genuine wet/cover did not reduce driven grip');
  const position=[s.game.car.x,s.game.car.y],motion=s.physics.r2.readback.motion;
  // Both endpoints are on the actual already-traversed mapped segment.
  // The interpolation is a review target, not a new graph/access certificate.
  const inspectSpray=async current=>{
   if(!sprayCheck||kind!=='rain'||sprayObserved||Math.hypot(current.game.car.vx,current.game.car.vy)<4||!current.weather_fx?.spray?.live)return;
   sprayObserved=true;s=await call({op:'pause',value:true});assert(s.game.paused);sameOwner(s);
   const checkSpray=v=>{sameOwner(v);const p=v.weather_fx.spray,g=v.weather_fx.spray_gpu;assert(p?.current_owner&&!p.error&&p.live>0&&p.emitted>0&&p.time===v.weather_fx.time,'actual wet moving Source ring absent');assert(g?.current_owner&&g.sequence===p.sequence&&g.flushed===g.token,'spray actual current GPU owner/flush absent');return{time:p.time,rows:p.rows_hash,sequence:p.sequence,emitted:p.emitted,next:p.next};};
   let held;const generation=s.graphics.generation,pictures=[];
   for(const view of ['third','eye','overhead']){const raw=await shot('r2-spray-live-paused-'+view,view);const observed=checkSpray(raw);if(!held)held=observed;else assert.deepEqual(observed,held);assert.equal(raw.capture_draw.spray_draws,1);assert.equal(raw.capture_draw.spray_drops,4096);pictures.push({view,source:held,draw:raw.capture_draw.spray_drops});}
   s=await call({op:'status'});const game=structuredClone(s.game),progress=structuredClone(s.progress);
   await call({op:'gpu_destroy'});s=await ready('r2-spray-same-retained-ring-recovery');assert.equal(s.graphics.generation,generation+1);assert.deepEqual(s.game,game);assert.deepEqual(s.progress,progress);
   const raw=await shot('r2-spray-paused-recovered-third','third');assert.deepEqual(checkSpray(raw),held);assert.equal(raw.capture_draw.spray_draws,1);spray.push({source:held,pictures,recovery_generation:s.graphics.generation,actual_speed:Math.hypot(s.game.car.vx,s.game.car.vy),source_audio:'none',appearance_qualified:false});mark('r2-spray-retained-current-ring',s);s=await call({op:'pause',value:false});
  };
  if(sprayCheck){
   // Genuine Source review segment, ~60m rather than the old ~5m half-leg:
   // Source emits only above4m/s; the previous3.5m/s cruise cannot exercise it.
   await drive([b],1,'r2-'+kind+'-wet-source-east-street',inspectSpray,5.5);
   await drive([a],-1,'r2-'+kind+'-wet-source-return',inspectSpray,5.5);
   if(kind==='rain')assert(sprayObserved,'ordinary wet-driving did not exercise Source tyre spray');
  }else{
   await drive([midpoint],-1,'r2-'+kind+'-reverse-on-same-source-segment');
   await drive([b],1,'r2-'+kind+'-forward-on-same-source-segment');
  }
  s=await call({op:'status'});sameOwner(s);const applied=await sample();
  assert(s.physics.r2.readback.motion.wheel_rotation.some((v,i)=>Math.abs(v-motion.wheel_rotation[i])>.1),'wet/snow ordinary drive did not rotate actual wheels');
  const pictures=[];
  for(const view of['third','overhead']){
   if(view!=='overhead')await waitWeather({call},kind);
   const captured=await shot('r2-'+kind+'-'+view,view);sameOwner(captured);checkTires(captured);
   pictures.push({...weatherCapture(captured,kind,view),coach_sky:coachSkyCapture(captured,s)});
  }
  receipts.push({kind,waited_steps:waited,pre_drive:before,post_drive:applied,start:position,source_segment:[a,b],reverse_fraction:sprayCheck?1:.5,reverse_target:sprayCheck?a:midpoint,pictures});
  s=await call({op:'status'});mark('r2-'+kind+'-actual-tire-inputs',s);
 }
 return{status:s,receipt:{spray,steps:s.physics.scene.steps-start,phases:receipts,conditions_timing:'exact pre-Weather-update input; current Progress may be one frame newer',source_accumulation_unchanged:true,ordinary_controls:true,clear_dry_restore_claim:false,handling_parity_claim:false,performance_qualified:false,visual_review_required:true}};
}
export function selfTest(){
 const sky={shared_lighting:{atmosphere:{ready:true},car_environment:{renderer:{sedan_sky_reflection:true,coupe_sky_reflection:true}}},capture_draw:{formed_sedan_draws:2,formed_coupe_draws:0}};
 assert.equal(coachSkyCapture(sky).sedan_drawn,true);assert.equal(coachSkyCapture({}),null);
 const absent=structuredClone(sky);absent.shared_lighting.car_environment.renderer.sedan_sky_reflection=false;assert.throws(()=>coachSkyCapture(absent));
 const base=structuredClone(absent);base.shared_lighting.atmosphere.ready=false;assert.equal(coachSkyCapture(base).applicable,false);
 const state={game:{car:{physical_spec:{weather:1}}},physics:{r2_weather_supported:true,r2:{tires:{profile:'source_road_multiplier_rapier_grip_limit',baseline_friction_slip:[1,2,3,4],baseline_side_friction_stiffness:[1,1,1,1],applied:{conditions:{wet:1,snow:0,street_snow:1,driven:true},multiplier:.75,friction_slip:[.75,1.5,2.25,3],side_friction_stiffness:[1,1,1,1]}}}}};
 checkTires(state,state.physics.r2.tires.applied.conditions);
 for(const mutate of[s=>s.physics.r2.tires.applied.friction_slip[3]*=.75,s=>s.physics.r2.tires.applied.side_friction_stiffness[3]=NaN,s=>s.physics.r2_weather_supported=false]){
  const bad=structuredClone(state);mutate(bad);assert.throws(()=>checkTires(bad));
 }
 assert.throws(()=>checkTires(state,{wet:0,snow:0,street_snow:1,driven:true}));
 const parked=structuredClone(state);parked.physics.r2.tires.applied={conditions:{wet:1,snow:1,street_snow:1,driven:false},multiplier:1,friction_slip:[1,2,3,4],side_friction_stiffness:[1,1,1,1]};checkTires(parked);
}
// Match only launches by the estate, using src/car.ts and src/spray.ts.
function checkEstateSpray(frames, shot, detail) {
  const {spray_sample: sample, weather_fx: weather, physics, game} = shot;
  assert(game.driving && weather.spray.current_owner && !weather.spray.error);
  assert.equal(game.car.class, 'estate');
  assert.equal(weather.weather_detail, detail);
  assert.equal(weather.conditions.wet, 1);
  assert.equal(weather.conditions.rain, 1);
  assert.equal(sample.sequence, weather.spray.sequence);
  assert(sample.rows.length < 64, 'nearby launch sample could be truncated');
  const last = frames.at(-1);
  assert.equal(physics.scene.steps, last.tick);
  assert.equal(weather.spray.epoch, physics.epoch);
  assert.equal(Math.fround(sample.time), Math.fround(last.tick / 60));
  for (const key of ['x','y','vx','vy','h']) assert.equal(last[key], game.car[key]);
  assert(Math.hypot(frames[0].vx, frames[0].vy) < .08);
  const observed = [], expected = [], alternate = [];
  let owed = 0, other = 0;
  for (const [i, a] of frames.entries()) {
    assert.equal(a.tick, frames[0].tick + i);
    assert([a.x,a.y,a.h,a.vx,a.vy].every(Number.isFinite));
    const speed = Math.hypot(a.vx, a.vy), fx = Math.cos(a.h), fy = Math.sin(a.h);
    if (speed >= 4) {
      assert(speed <= 8 && a.vx * fx + a.vy * fy > 0);
      assert((last.tick - a.tick + 1) / 60 < .7, 'launch may already have expired');
      const credit = speed / 60 * 5 * Math.min(1, speed / 12);
      owed += credit * (detail ? 1 : .5);
      other += credit * (detail ? .5 : 1);
      while (owed >= 1) { expected.push(a.tick); owed--; }
      while (other >= 1) { alternate.push(a.tick); other--; }
    }
    // Step replies can precede picture refresh. The captured bank uses the
    // completed 60 Hz simulation time, with birth jitter inside each step.
    for (const [, [x,,z], born] of sample.rows) {
      if (born < Math.fround((a.tick - 1) / 60) || born > Math.fround(a.tick / 60)) continue;
      if ([-1, 1].some(side =>
        Math.fround(a.x - fx * 1.75 - fy * side * .66) === x &&
        Math.fround(-(a.y - fy * 1.75 + fx * side * .66)) === z)) observed.push(a.tick);
    }
  }
  assert(expected.length > 0);
  assert.notDeepEqual(expected, alternate);
  assert.deepEqual(observed, expected);
  return {detail, steps: frames.length, expected, observed, alternate};
}

// Replay the wet estate route from the observer's one-step poses and native
// capture sidecars. This checks emission timing and the initial Clear transition,
// not elapsed wall time, all traffic emissions or a complete road dry-out.
export function checkWetEstateTransition(frames, read) {
  const prior = read('wet-moving-third');
  const launches = checkEstateSpray(frames, prior, false);
  for (const label of ['wet-moving-eye','wet-moving-top','wet-before-centre','wet-recovered-third','wet-look-restored']) {
    const shot = read(label);
    assert(shot.weather_fx.spray.current_owner && !shot.weather_fx.spray.error);
    assert.equal(shot.physics.epoch, prior.physics.epoch);
    assert.deepEqual(shot.spray_sample, prior.spray_sample);
    assert.equal(shot.weather_fx.spray.rows_hash, prior.weather_fx.spray.rows_hash);
    assert.equal(shot.weather_fx.weather_detail, label === 'wet-look-restored');
    assert.equal(shot.physics.scene.steps, prior.physics.scene.steps);
  }
  const transition = [];
  for (const label of ['weather-selector-clear','walk-third','walk-eye','walk-overhead']) {
    const shot = read(label), w = shot.weather_fx, d = shot.capture_draw;
    const steps = shot.physics.scene.steps - prior.physics.scene.steps;
    assert.equal(w.kind, 'clear');
    assert(w.fixed && w.weather_detail && w.mist_source_view_ready);
    assert(transition.length ? steps > transition.at(-1).steps : steps === 0);
    // src/weather.ts uses 1/25 per simulated second, scaled by .6 for mist.
    const rain = 1 - steps / 1500, mist = Math.max(0, .12 - steps * .6 / 1500);
    assert(rain > .3 && near(w.conditions.rain, rain) && near(w.conditions.mist, mist));
    assert.equal(w.conditions.wet, 1);
    assert.equal(d.rain_instances, shot.game.view === 'overhead' ? 13000 : 3500);
    assert.equal(d.mist_sheets, mist > .01 ? 3 : 0);
    transition.push({steps, rain, mist, sheets: d.mist_sheets});
  }
  assert.equal(transition.at(-1).mist, 0);
  const fresh = read('r1-fresh-third');
  assert(fresh.weather_fx.fixed && fresh.weather_fx.kind === 'clear');
  for (const key of ['rain','mist','wet']) assert.equal(fresh.weather_fx.conditions[key], 0);
  assert.equal(fresh.weather_fx.spray.live, 0);
  assert.equal(fresh.capture_draw.spray_draws, 0);
  return {launches, transition};
}
