// Ordinary fixed weather through the actual pause row, never field injection.
import assert from'node:assert/strict';
import{pathToFileURL}from'node:url';
import{setTimeout as sleep}from'node:timers/promises';
const frozen=s=>({game:s.game,progress:s.progress,time:s.weather_fx.time});
// precipitation.rs retains both seed arrays plus the frame uniform and
// the six vec4s in mist_sheets.rs (R960 and R1017 extended the old three).
const weatherBufferBytes=(13000+10000)*16+192+96;
const indices={auto:0,clear:1,cloudy:2,rain:3,storm:4,mist:5,snow:6};
export function weatherStatus(s,kind,{capture=false}={}){const w=s.weather_fx;assert(w?.ready&&(kind==='auto'?!w.fixed:w.fixed&&w.kind===kind),'actual weather owner unavailable');if(!capture){if(kind!=='auto')assert.equal(s.progress.weather.kind,kind);assert.equal(s.progress.weather.fixed,kind!=='auto');}assert(Number.isFinite(w.time)&&w.time>=0);assert.equal(w.gpu_buffer_bytes,weatherBufferBytes);assert.equal(w.gpu_texture_bytes,5184);return w;}
export function weatherCapture(s,kind,view){const w=weatherStatus(s,kind,{capture:true}),d=s.capture_draw;const rain=w.conditions.rain>.01,snow=w.conditions.snow>.01;if(view!=='overhead'&&(rain||snow)){assert(!w.pending&&w.cover[3]===1,'complete actual street exposure unavailable');}assert.equal(d.rain_instances,rain?(view==='overhead'?13000:3500):0);assert.equal(d.snow_instances,snow?(view==='overhead'?10000:2500):0);assert.equal(d.rain_draws,Number(rain));assert.equal(d.snow_draws,Number(snow));
 // ce295e034 weather.ts:510 hides thin sheets at street height only.
 const mist=w.weather_detail!==false&&w.conditions.mist>.01&&w.mist_source_view_ready&&(view==='overhead'||w.conditions.mist>=.4);
 assert.equal(d.mist_draws,Number(mist));assert.equal(d.mist_sheets,mist?Math.min(7,Math.max(3,Math.round(7*Math.min(1,w.conditions.mist/.4)))):0);return{weather:w,draw:d,camera:s.camera};}
export async function waitWeather({call},kind){const until=Date.now()+15000;while(Date.now()<until){const s=await call({op:'status'});const w=weatherStatus(s,kind);if((w.conditions.rain<=.01&&w.conditions.snow<=.01)||(!w.pending&&w.cover[3]===1))return s;await sleep(50);}assert.fail('complete actual precipitation exposure timed out');}
// The native capture is Rust JSON. Retain the sign of stationary velocities
// in the accompanying JS receipts so the same strict check can run offline.
export function weatherFrameJSON(status){
 const {game,graphics:{generation},physics:{scene:{epoch,steps}},progress,weather_fx:{time,conditions}}=status;
 return JSON.stringify({game,graphics:{generation},physics:{scene:{epoch,steps}},progress,weather_fx:{time,conditions}},
  (_,v)=>Object.is(v,-0)?JSON.rawJSON('-0'):v);
}
// Capture carries the actual draw and physics state, but no save progress.
// Only bind it to a Status pair from the same paused or scripted frame.
export function bindWeatherPicture(before,draw,after){
 assert(before.progress&&draw.capture_draw&&Number.isSafeInteger(draw.physics.scene.steps));
 assert(Number.isSafeInteger(before.graphics.generation));
 assert.equal(before.graphics.generation,after.graphics.generation);
 assert.deepEqual(before.progress,after.progress);
 if(Object.hasOwn(draw,'progress'))assert.deepEqual(draw.progress,before.progress);
 for(const status of [before,after]){
  assert.deepEqual(status.game,draw.game);
  assert.equal(status.physics.scene.epoch,draw.physics.scene.epoch);
  assert.equal(status.physics.scene.steps,draw.physics.scene.steps);
  assert.equal(status.weather_fx.time,draw.weather_fx.time);
  assert.deepEqual(status.weather_fx.conditions,draw.weather_fx.conditions);
 }
 return {...draw,progress:before.progress};
}
export async function selectWeather({call,step,shot},kind){
  let s=await call({op:'pause_menu',action:'toggle'});assert(s.pause_menu.state.open&&s.game.paused);const before=frozen(s);
  for(let i=0;i<6&&s.pause_menu.state.selected!==4;i++)s=await call({op:'pause_menu',action:'down'});assert.equal(s.pause_menu.state.selected,4);
  s=await call({op:'pause_menu',action:'activate'});assert(s.weather_fx.open&&s.game.paused);
  for(let i=0;i<7&&s.weather_fx.selection!==indices[kind];i++)s=await call({op:'weather_settings',action:'down'});assert.equal(s.weather_fx.selection,indices[kind]);
  s=await call({op:'weather_settings',action:'activate'});weatherStatus(s,kind);const picked=frozen(s);
  assert.deepEqual(picked.game,before.game);assert.equal(picked.progress.clock,before.progress.clock);
  s=await step({throttle:1},30);assert.deepEqual(frozen(s),picked,'weather menu advanced actual paused state');
  await shot('weather-selector-'+kind);await call({op:'weather_settings',action:'close'});s=await call({op:'pause_menu',action:'close'});assert(!s.game.paused&&!s.weather_fx.open);return s;
 }


export async function checkWeather({call,step,shot,mark,recreate}){
 let s=await call({op:'status'});assert(!s.game.driving&&!s.game.paused,'weather route requires actual ordinary exit');const initialHeading=s.game.walker.h;const pictures=[];
 const choose=async kind=>{s=await selectWeather({call,step,shot},kind);};
 await choose('rain');for(let i=0;i<60;i++)s=await step({},60);assert(s.progress.weather.conditions.rain>.9&&s.progress.weather.conditions.wet>.4);
 await call({op:'view',view:'eye'});await call({op:'orbit',yaw:0,pitch:-.12});s=await waitWeather({call},'rain');
 for(const view of['third','eye','overhead']){if(view==='eye')await waitWeather({call},'rain');const p=await shot('weather-rain-'+view,view);pictures.push(weatherCapture(p,'rain',view));}
 // Master mute gates audio, not the actual weather or its visual time.
 await call({op:'audio_settings',action:'toggle'});s=await call({op:'audio_settings',action:'mute'});const originalOn=!s.audio_preferences.on;assert.equal(s.audio_preferences.on,!originalOn);
 await call({op:'audio_settings',action:'close'});const time=s.weather_fx.time;s=await step({},30);assert(s.weather_fx.time>time);assert(!s.audio_on,'actual master mute failed');
 await call({op:'audio_settings',action:'toggle'});s=await call({op:'audio_settings',action:'mute'});assert.equal(s.audio_preferences.on,originalOn);for(let i=0;i<10&&s.audio_settings.selection!==0;i++)s=await call({op:'audio_settings',action:'up'});assert.equal(s.audio_settings.selection,0);for(let i=0;i<4;i++)s=await call({op:'audio_settings',action:'down'});
 const gainBefore=s.audio_preferences.volumes[6],direction=gainBefore<1.95?'right':'left';s=await call({op:'audio_settings',action:direction});const weatherGain=s.audio_preferences.volumes[6];assert.notEqual(weatherGain,gainBefore);assert.equal(s.audio_preferences.last.persistence,'Stored');for(let i=0;i<10&&s.audio_settings.selection!==0;i++)s=await call({op:'audio_settings',action:'up'});assert.equal(s.audio_settings.selection,0);s=await call({op:'audio_settings',action:'close'});
 await choose('snow');for(let i=0;i<100;i++)s=await step({},60);assert(s.progress.weather.conditions.snow>.9&&s.progress.weather.conditions.cover>.6);
 await call({op:'view',view:'eye'});s=await waitWeather({call},'snow');
 for(const view of['third','eye','overhead']){if(view==='eye')await waitWeather({call},'snow');const p=await shot('weather-snow-'+view,view);pictures.push(weatherCapture(p,'snow',view));}
 if(recreate){s=await call({op:'status'});const before=frozen(s),generation=s.graphics.generation;await call({op:'gpu_destroy'});s=await recreate();assert.equal(s.graphics.generation,generation+1);assert.deepEqual(frozen(s),before,'GPU recreation changed actual weather/game/time');const p=await shot('weather-snow-recreated','third');pictures.push(weatherCapture(p,'snow','third'));}
 await call({op:'view',view:'eye'});s=await call({op:'status'});const yaw=Math.atan2(Math.sin(initialHeading-s.game.walker.h),Math.cos(initialHeading-s.game.walker.h));await call({op:'orbit',yaw,pitch:0});await call({op:'view',view:'third'});s=await step({},12);assert(Math.abs(Math.atan2(Math.sin(s.game.walker.h-initialHeading),Math.cos(s.game.walker.h-initialHeading)))<1e-8);
 mark('actual-fixed-rain-snow',s);return{pictures,weather_gain_before:gainBefore,weather_gain_after:weatherGain,source_clock_mutated_by_controls:false,source_only_kind_fixed_persisted:true,source_load_settles_conditions:true,audio_output_measured:false,visual_review_required:true,precision_parity_claim:false,performance_qualified:false};
}

// Flash is the actual Source hemi-light event; Source has no bolt geometry.
export const flashState=s=>{const{view,paused,...game}=s.game;return{game,progress:s.progress,time:s.weather_fx.time,conditions:s.weather_fx.conditions,scene_steps:s.physics?.scene?.steps};};
function newFlash(s,baseline){const c=s.progress.weather.conditions;assert(Number.isSafeInteger(c.strikes)&&c.strikes>=baseline&&Number.isFinite(c.flash)&&c.flash>=0&&c.flash<=1,'actual finite Source lightning event');assert.deepEqual(s.weather_fx.conditions,c,'weather picture/event owner differs');return c.strikes>baseline&&c.flash>=.15;}
export async function observeLightning({call,step,shot,mark,recreate}){
 let s=await call({op:'status'});assert(!s.game.paused,'lightning observes the ordinary running storm');
 const baseline=s.progress.weather.conditions.strikes;let sampled=0;
 // A12-tick sample spans only.2s, shorter than Source's.7s flicker. This
 // finite120s storm window observes a genuine ambient strike, never injects one.
 while(!newFlash(s,baseline)&&sampled<7200){s=await step({},12);sampled+=12;}
 assert(newFlash(s,baseline),'no genuine Source flash in bounded storm window');
 const event={strikes:s.progress.weather.conditions.strikes,flash:s.progress.weather.conditions.flash,clock:s.progress.clock,elapsed:s.game.elapsed,sampled_steps:sampled};
 const held=structuredClone(flashState(s)),pictures=[];let paused=false;
 mark('actual-source-lightning-event',s);
 try{
  s=await call({op:'pause',value:true});paused=true;assert(s.game.paused);assert.deepEqual(flashState(s),held,'pausing changed the actual flash event');
  for(const view of ['third','eye','overhead']){
   const p=await shot('weather-storm-'+view,view);assert(p.game.paused);assert.deepEqual(flashState(p),held,'paused lightning picture advanced actors/weather/strikes');
   assert(p.weather_fx.conditions.flash>=.15);pictures.push(weatherCapture(p,'storm',view));
  }
  if(recreate){
   const generation=s.graphics.generation;await call({op:'gpu_destroy'});s=await recreate();assert.equal(s.graphics.generation,generation+1);assert(s.game.paused);assert.deepEqual(flashState(s),held,'recovery changed the actual paused flash');
   const p=await shot('weather-storm-recreated','third');assert.deepEqual(flashState(p),held);pictures.push(weatherCapture(p,'storm','third'));
  }
  mark('actual-source-lightning-paused-pictures',await call({op:'status'}));
 }finally{if(paused)await call({op:'pause',value:false});}
 let decay=0;s=await call({op:'status'});
 while(s.progress.weather.conditions.flash>0&&decay<720){s=await step({},12);decay+=12;}
 assert.equal(s.progress.weather.conditions.flash,0,'Source flash did not decay after ordinary resume');assert(s.progress.weather.conditions.strikes>=event.strikes);
 mark('actual-source-lightning-resumed-decay',s);
 return{pictures,event,paused_state_preserved:true,resumed_decay_steps:decay,lightning_picture_qualified:true,visual_review_required:true,thunder:{live_delivery:s.audio?.weather??null,audio_output_measured:false,scope:'Current practical is muted; existing Weather DSP source-fixture timing/mute/epoch proof is separate. No live audible-output claim.'}};
}

// Reuses the accepted ordinary selector/capture/lifecycle. Rain and Snow receipts
// remain separate; this adds only the previously unavailable modes.
export async function checkRemainingWeather({call,step,shot,mark,recreate,live=false,stopWhenSettled=false,flashOnly=false}){
 let liveReport=null;
 if(live){
  let selected=await call({op:"pause_menu",action:"toggle"});assert(selected.game.paused);
  for(let n=0;n<6&&selected.pause_menu.state.selected!==4;n++)selected=await call({op:"pause_menu",action:"down"});
  selected=await call({op:"pause_menu",action:"activate"});
  for(let n=0;n<8&&selected.weather_fx.selection!==7;n++)selected=await call({op:"weather_settings",action:"down"});
  assert.equal(selected.weather_fx.selection,7);
  const held={game:selected.game,clock:selected.progress.clock,time:selected.weather_fx.time};
  selected=await call({op:"weather_settings",action:"activate"});assert(selected.weather_fx.live&&!selected.weather_fx.fixed);
  const deadline=Date.now()+12000;
  while(selected.weather_fx.live_http.pending&&Date.now()<deadline){await sleep(50);selected=await call({op:"status"});}
  assert(!selected.weather_fx.live_http.pending,"live report worker did not finish within existing request limits");
  assert.deepEqual({game:selected.game,clock:selected.progress.clock,time:selected.weather_fx.time},held,"HTTP changed paused game/clock/picture");
  liveReport={...selected.weather_fx.live_http,kind:selected.weather_fx.kind,service_response_qualified:!selected.weather_fx.live_http.failed&&!!selected.weather_fx.live_http.provider};
  mark("actual-live-weather-request",selected);await shot("weather-live-selector");
  await call({op:"weather_settings",action:"close"});await call({op:"pause_menu",action:"close"});
 }
 let s=await call({op:'status'});assert(!s.game.driving&&!s.game.paused);const pictures=[];let mistDrift=null;
 if(!flashOnly){
 s=await selectWeather({call,step,shot},'mist');if(live){assert(!s.weather_fx.live&&!s.weather_fx.live_http.pending,'manual choice retained live request');}
 for(let n=0;n<75&&(!stopWhenSettled||s.progress.weather.conditions.mist<=.9);n++)s=await step({},60);assert(s.progress.weather.conditions.mist>.9);
 const mistStart={time:s.weather_fx.time,elapsed:s.game.elapsed,point:[s.game.walker.x,s.game.walker.y]};
 for(const view of ['third','eye','overhead']){const p=await shot('weather-mist-'+view,view);pictures.push(weatherCapture(p,'mist',view));if(stopWhenSettled&&view!=='overhead')assert(p.weather_fx.mist_source_view_ready&&p.capture_draw.mist_draws===1&&p.capture_draw.mist_sheets>=3,'actual paid street mist picture missing');}
 const mistEnd=await call({op:'status'});if(stopWhenSettled)assert(mistEnd.weather_fx.time>mistStart.time,'actual mist pictures did not advance Source weather');
 mistDrift={start:mistStart,end:{time:mistEnd.weather_fx.time,elapsed:mistEnd.game.elapsed,point:[mistEnd.game.walker.x,mistEnd.game.walker.y]},source_view_ready:mistEnd.weather_fx.mist_source_view_ready,actor_motion_qualified:false,visual_review_required:true};
 s=await selectWeather({call,step,shot},'auto');s=await step({},1);weatherStatus(s,'auto');
 assert.equal(s.progress.weather.kind,'cloudy','Source automatic mist becomes cloudy');mark('actual-automatic-weather',s);
 }
 s=await selectWeather({call,step,shot},'storm');
 for(let n=0;n<120&&(!stopWhenSettled||s.progress.weather.conditions.storm<=.9||s.progress.weather.conditions.rain<=.9);n++)s=await step({},60);assert(s.progress.weather.conditions.storm>.9&&s.progress.weather.conditions.rain>.9);
 const lightning=await observeLightning({call,step,shot,mark,recreate});pictures.push(...lightning.pictures);
 s=await call({op:'status'});mark('actual-storm-mist-automatic',s);
 return{pictures,mist_drift:mistDrift,live_report:liveReport,weather_gain_after:s.audio_preferences.volumes[6],source_only_kind_fixed_persisted:true,source_load_settles_conditions:true,storm_strikes_observed:s.progress.weather.conditions.strikes,lightning,lightning_picture_qualified:lightning.lightning_picture_qualified,audio_output_measured:false,visual_review_required:true,performance_qualified:false};
}

// CPU observer-port check only: no game, actor placement or weather RNG injection.
export async function selfTest(){
 const fixture=()=>{
  const conditions={storm:1,rain:1,snow:0,mist:0,flash:0,strikes:3};
  const s={game:{view:'eye',paused:false,elapsed:10,walker:{x:1,y:2}},progress:{clock:43200,weather:{kind:'storm',fixed:true,conditions}},physics:{scene:{steps:4}},graphics:{generation:1},audio:{weather:{last:null}},weather_fx:{ready:true,fixed:true,kind:'storm',time:10,conditions,gpu_buffer_bytes:368288,gpu_texture_bytes:5184,pending:false,cover:[0,0,0,1]}};
  let samples=0;const copy=()=>structuredClone(s),ports={};
  ports.call=async c=>{if(c.op==='pause')s.game.paused=c.value;else if(c.op==='gpu_destroy')s.graphics.ready=false;else assert.equal(c.op,'status');return copy();};
  ports.step=async(_,count)=>{if(!s.game.paused){samples++;s.game.elapsed+=count/60;s.progress.clock+=count/60;s.physics.scene.steps+=count;s.weather_fx.time+=count/60;if(samples===2){conditions.strikes++;conditions.flash=.85;}else if(samples>2)conditions.flash=0;}return copy();};
  ports.shot=async(_,view)=>{s.game.view=view;await ports.step({},24);return{...copy(),camera:{},capture_draw:{rain_draws:1,rain_instances:view==='overhead'?13000:3500,snow_draws:0,snow_instances:0,mist_draws:0,mist_sheets:0}};};
  ports.recreate=async()=>{s.graphics.generation++;s.graphics.ready=true;return copy();};ports.mark=()=>{};return{s,ports};
 };
 const oldBytes=fixture().s;oldBytes.weather_fx.gpu_buffer_bytes=368240;assert.throws(()=>weatherStatus(oldBytes,"storm"),assert.AssertionError);
 const {s,ports}=fixture();assert(!newFlash(s,3));
 const receipt=await observeLightning(ports);assert.equal(receipt.event.strikes,4);assert.equal(receipt.event.sampled_steps,24);assert.equal(receipt.resumed_decay_steps,12);assert.equal(receipt.pictures.length,4);assert(!s.game.paused);assert.equal(receipt.thunder.audio_output_measured,false);
 const a=fixture().s,b=structuredClone(a);b.game.view='overhead';b.game.paused=true;assert.deepEqual(flashState(a),flashState(b));b.game.walker.x+=.01;assert.notDeepEqual(flashState(a),flashState(b));
 const low=await fixture().ports.shot('lowest','eye');
 low.weather_fx.conditions.mist=.4;
 Object.assign(low.weather_fx,{weather_detail:false,mist_source_view_ready:true});
 weatherCapture(low,'storm','eye');
 low.weather_fx.weather_detail=true;
 assert.throws(()=>weatherCapture(low,'storm','eye'),assert.AssertionError);
 Object.assign(low.capture_draw,{mist_draws:1,mist_sheets:7});
 weatherCapture(low,'storm','eye');
 low.weather_fx.weather_detail=false;
 assert.throws(()=>weatherCapture(low,'storm','eye'),assert.AssertionError);
 // Keep strict three-sheet coverage for thin mist overhead, and the
 // full street draw exactly at THIN_MIST, including after device recreation.
 for(const view of ['third','eye','overhead']){
   for(const density of [.01,.12,.399,.4,1]){
     const pic=await fixture().ports.shot('thin',view);
     pic.weather_fx.conditions.mist=density;
     pic.weather_fx.mist_source_view_ready=true;
     const count=density>=.4?7:view==='overhead'&&density>.01?(density===.12?3:7):0;
     pic.capture_draw.mist_draws=Number(count>0);
     pic.capture_draw.mist_sheets=count;
     weatherCapture(pic,'storm',view);
     pic.capture_draw.mist_draws=Number(count===0);
     assert.throws(()=>weatherCapture(pic,'storm',view),assert.AssertionError);
   }
 }
 const snap=await fixture().ports.shot('lightning','eye');
 snap.game.walker.vy=-0;
 const {progress,...draw}=snap;
 const saved=JSON.parse(weatherFrameJSON(snap));
 assert(Object.is(saved.game.walker.vy,-0));
 assert.deepEqual(bindWeatherPicture(saved,draw,saved).progress,progress);
 for(const change of [s=>s.progress.clock++,s=>s.physics.scene.steps++,s=>s.graphics.generation++,s=>s.game.walker.x++]){
  const changed=structuredClone(snap);change(changed);
  assert.throws(()=>bindWeatherPicture(snap,draw,changed),assert.AssertionError);
 }
 const mismatch=fixture().s;mismatch.weather_fx.conditions={...mismatch.weather_fx.conditions,flash:1};assert.throws(()=>newFlash(mismatch,3),/owner differs/);
 const stale=fixture().s;stale.progress.weather.conditions.flash=.85;assert(!newFlash(stale,3),'old flash is not a new strike');
 const bad=fixture();const call=bad.ports.call;bad.ports.call=async c=>{const value=await call(c);if(c.op==='pause'&&c.value)value.game.walker.x+=1;return value;};await assert.rejects(observeLightning(bad.ports),/pausing changed/);
 console.log('PASS actual-flash observer freshness,12-tick sampling,pause/view-only invariants,recovery,decay and muted-audio scope; CPU port fixture only.');
}
if(process.argv[1]&&import.meta.url===pathToFileURL(process.argv[1]).href&&process.argv.includes('--self-test'))await selfTest();
