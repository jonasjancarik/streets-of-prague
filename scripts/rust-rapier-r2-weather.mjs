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
