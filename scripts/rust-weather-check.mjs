// Ordinary fixed weather through the actual pause row, never field injection.
import assert from'node:assert/strict';
import{setTimeout as sleep}from'node:timers/promises';
const frozen=s=>({game:s.game,progress:s.progress,time:s.weather_fx.time});
const indices={auto:0,clear:1,cloudy:2,rain:3,storm:4,mist:5,snow:6};
export function weatherStatus(s,kind,{capture=false}={}){const w=s.weather_fx;assert(w?.ready&&(kind==='auto'?!w.fixed:w.fixed&&w.kind===kind),'actual weather owner unavailable');if(!capture){if(kind!=='auto')assert.equal(s.progress.weather.kind,kind);assert.equal(s.progress.weather.fixed,kind!=='auto');}assert(Number.isFinite(w.time)&&w.time>=0);assert.equal(w.gpu_buffer_bytes,368240);assert.equal(w.gpu_texture_bytes,5184);return w;}
export function weatherCapture(s,kind,view){const w=weatherStatus(s,kind,{capture:true}),d=s.capture_draw;const rain=w.conditions.rain>.01,snow=w.conditions.snow>.01;if(view!=='overhead'&&(rain||snow)){assert(!w.pending&&w.cover[3]===1,'complete actual street exposure unavailable');}assert.equal(d.rain_instances,rain?(view==='overhead'?13000:3500):0);assert.equal(d.snow_instances,snow?(view==='overhead'?10000:2500):0);assert.equal(d.rain_draws,Number(rain));assert.equal(d.snow_draws,Number(snow));const mist=w.conditions.mist>.01&&w.mist_source_view_ready;assert.equal(d.mist_draws,Number(mist));assert.equal(d.mist_sheets,mist?Math.min(7,Math.max(3,Math.round(7*Math.min(1,w.conditions.mist/.4)))):0);return{weather:w,draw:d,camera:s.camera};}
export async function waitWeather({call},kind){const until=Date.now()+15000;while(Date.now()<until){const s=await call({op:'status'});const w=weatherStatus(s,kind);if((w.conditions.rain<=.01&&w.conditions.snow<=.01)||(!w.pending&&w.cover[3]===1))return s;await sleep(50);}assert.fail('complete actual precipitation exposure timed out');}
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

// Reuses the accepted ordinary selector/capture/lifecycle. Rain and Snow receipts
// remain separate; this adds only the previously unavailable modes.
export async function checkRemainingWeather({call,step,shot,mark,recreate,live=false}){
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
 let s=await call({op:'status'});assert(!s.game.driving&&!s.game.paused);const pictures=[];
 s=await selectWeather({call,step,shot},'mist');if(live){assert(!s.weather_fx.live&&!s.weather_fx.live_http.pending,'manual choice retained live request');}
 for(let n=0;n<75;n++)s=await step({},60);assert(s.progress.weather.conditions.mist>.9);
 for(const view of ['third','eye','overhead']){const p=await shot('weather-mist-'+view,view);pictures.push(weatherCapture(p,'mist',view));}
 s=await selectWeather({call,step,shot},'auto');s=await step({},1);weatherStatus(s,'auto');
 assert.equal(s.progress.weather.kind,'cloudy','Source automatic mist becomes cloudy');mark('actual-automatic-weather',s);
 s=await selectWeather({call,step,shot},'storm');
 for(let n=0;n<120;n++)s=await step({},60);assert(s.progress.weather.conditions.storm>.9&&s.progress.weather.conditions.rain>.9);
 const strikes=s.progress.weather.conditions.strikes;
 await call({op:'view',view:'eye'});await waitWeather({call},'storm');
 for(const view of ['third','eye','overhead']){const p=await shot('weather-storm-'+view,view);pictures.push(weatherCapture(p,'storm',view));}
 if(recreate){s=await call({op:'status'});const held=frozen(s),generation=s.graphics.generation;await call({op:'gpu_destroy'});s=await recreate();assert.equal(s.graphics.generation,generation+1);assert.deepEqual(frozen(s),held,'recovery changed actual weather');pictures.push(weatherCapture(await shot('weather-storm-recreated','third'),'storm','third'));}
 s=await call({op:'status'});mark('actual-storm-mist-automatic',s);
 return{pictures,live_report:liveReport,weather_gain_after:s.audio_preferences.volumes[6],source_only_kind_fixed_persisted:true,source_load_settles_conditions:true,storm_strikes_observed:strikes,lightning_picture_qualified:false,audio_output_measured:false,visual_review_required:true,performance_qualified:false};
}
