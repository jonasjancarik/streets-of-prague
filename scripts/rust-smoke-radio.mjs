// Installed radio controls on the route harness's confirmed owned native child.
// Invoke after ordinary timed car entry, with real output and an isolated profile.
// The caller owns process/port/lock/evidence cleanup and save/load wrapping.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {validateNewFoot} from './rust-startup-stock-check.mjs';
import {originalHatch} from './rust-courier-route.mjs';
import {nearestFrontDoor,originalCarGap} from './rust-courier-smoke.mjs';
import {fixedStepper} from './rust-fixed-steps.mjs';

const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
const RADIO_BUS = 7;

export function trafficRadioFlags(cache){
  assert(typeof cache==='string'&&cache.length>0);
  return ['--traffic','--near-traffic-cache',cache];
}
export function trafficRadioCommand(command){
  if(command.op!=='step')return command;
  assert.equal(command.dt,1/60);assert(command.count===undefined||command.count===1,'live radio accepts only one Native step');
  return{...command,count:1};
}
export function trafficRadioReply(reply){
  const b=reply.batch;
  assert(b&&b.requested===1&&Number.isInteger(b.completed)&&b.completed>=0&&b.completed<=1,
    'explicit single-step requires the current Native structured receipt; legacy no-count reply refused');
  assert.equal(b.dt,1/60);assert(Number.isFinite(b.simulation_seconds)&&b.simulation_seconds>=0);
  if(b.completed===0)assert.equal(b.simulation_seconds,0,'held request accepted simulated time');
  return reply;
}

export async function selfTestRadioReceipts(captured=null){
  const base=captured??{game:{elapsed:0,paused:false},progress:{clock:100},physics:{error:null,scene:{fault:false}},presentation_error:null};
  const input={handbrake:true},calls=[];let sequence=0;
  const fixed=fixedStepper({fast:false,call:async request=>{
    const command=trafficRadioCommand(request);
    calls.push(command);assert.equal(command.op,'step');assert.equal(command.dt,1/60);assert.equal(command.count,1);assert.deepEqual(command.input,input);
    const n=sequence++,s=structuredClone(base);
    // The captured R225 partial Source head advanced its Clock while Scene0
    // and Game.elapsed0 remained. Only the completed continuation counts.
    s.progress.clock=base.progress.clock-(n===0?1/60:0);
    s.game.elapsed=n>=2?base.game.elapsed+1/60:base.game.elapsed;
    s.game.paused=n===3;s.ground_ready=n!==0;
    s.batch={requested:1,completed:n<2?0:1,reason:n===0?'ground':n===1?'preparing':'complete',dt:1/60,simulation_seconds:n===2?1/60:0};
    return trafficRadioReply(s);
  },validate:s=>{assert(s.ground_ready);return s;}});
  const complete=await fixed.step(input,1);
  assert.equal(calls.length,3);assert.equal(fixed.stats.completed,1);assert.equal(fixed.stats.readiness_yields,2);
  assert.equal(complete.progress.clock,base.progress.clock,'completed continuation repeated the partial Source clock head');assert.equal(fixed.stats.simulated_seconds,1/60);
  await fixed.step(input,1);assert.equal(fixed.stats.simulated_seconds,1/60,'pause added simulated time');
  assert.equal(calls.length,4);
  return{native_count_per_rpc:1,requests:4,readiness_yields:2,completed_requests:2,simulated_seconds:fixed.stats.simulated_seconds,
    production_fixed_stepper:true,native_execution:false};
}

export function radioSourceStart(s,plan){
  const constructor=validateNewFoot(s,plan),key=originalHatch(s,{occupied:false});
  assert(s.player_vehicle.original_present,'authentic Source Original must remain present');
  const door=nearestFrontDoor(s);
  assert(door.length===2&&door.every(Number.isFinite));
  return{constructor,key,door,foot_gap:originalCarGap(s)};
}

// Audio qualification needs ordinary entry, not the generic route's material
// and camera inspection prefix. The caller retains its full readiness guard.
export async function enterTrafficRadio({state,plan,call,step,walkTo,mark,validate}){
  validate(state);
  const start=radioSourceStart(state,plan),money=state.progress.money,clock=state.progress.clock,elapsed=state.game.elapsed;
  mark('actual-source-radio-foot-start',state);
  // The actual cold constructor can precede Traffic's first accepted snapshot.
  // Pump its ordinary fixed steps, rather than borrowing time from screenshots.
  for(let n=0;n<360&&(!state.traffic?.state?.initialized||state.traffic.state.active===0);n++)state=await step({handbrake:true},1);
  trafficRadioState(state);
  state=await walkTo(start.door,'walked-to-actual-source-hatch-door');
  validate(state);
  assert.equal(originalHatch(state,{occupied:false}),start.key);
  assert(originalCarGap(state)<1.8,'actual Source Original remains outside ordinary E reach');
  state=await call({op:'interact'});
  assert(state.game.boarding.play?.kind==='in','ordinary interaction skipped timed boarding');
  for(let n=0;n<360&&(!state.game.driving||state.game.boarding.play);n++)state=await step({handbrake:true},1);
  validate(state);
  assert.equal(originalHatch(state),start.key,'ordinary E selected another Source body');
  assert.equal(state.progress.money,money,'ordinary radio entry changed money');
  assert(state.progress.clock>=clock&&state.game.elapsed>=elapsed,'radio entry reversed the actual Source clock');
  mark('occupied-physical-hatch',state);
  return{state,start};
}

export function validateLiveRadioArguments(argv) {
  if(!argv.includes('--radio-check')&&!argv.includes('--radio-traffic-check'))return;
  assert(!argv.some(a=>/^--test-step-budget-ms(?:=|$)/.test(a)),
    'live radio cannot use --test-step-budget-ms: Native requires --mute; keep the ordinary audio-enabled constructor');
  assert(!argv.some(a=>/^--test-render-hz(?:=|$)/.test(a)),
    'live radio cannot use --test-render-hz: Native runtime requires --mute; use explicit count1 receipts');
  assert(!argv.includes('--fast')&&!argv.includes('--mute'),
    'live radio requires the ordinary audio-enabled constructor, without --fast or --mute');
  if(argv.includes('--radio-traffic-check'))assert(!argv.some(a=>/^--seed-profile(?:=|$)/.test(a)),
    'focused traffic radio authenticates the ordinary fresh Source start, not a restored Foot fixture');
}

export async function zeroRadioGain(call) {
  let state=await call({op:'audio_settings',action:'toggle'});
  assert(state.audio_settings.open&&state.game.paused,'ordinary F10 must own its actual pause');
  for(let n=0;n<10&&state.audio_settings.selection!==9;n++)state=await call({op:'audio_settings',action:'down'});
  assert.equal(state.audio_settings.selection,9);
  for(let n=0;n<21&&state.audio_preferences.volumes[RADIO_BUS]>0;n++)state=await call({op:'audio_settings',action:'left'});
  assert.equal(state.audio_preferences.volumes[RADIO_BUS],0,'ordinary Radio volume0 required');
  state=await call({op:'audio_settings',action:'close'});
  assert(!state.audio_settings.open&&!state.game.paused,'F10 did not restore the running game');
  return state;
}

export function trafficRadioState(s) {
  const r=s.audio_preferences?.radio;
  assert(s.traffic?.requested&&s.traffic.state?.initialized&&s.traffic.state.active>0,
    'full Source traffic must be live, not the single-car MVP');
  assert.equal(s.traffic.state.fault,null,'actual Traffic owner failed');
  assert(s.audio_preferences.radio_available&&r&&s.audio.device&&s.audio_context.present,
    'traffic radio requires the ordinary audio-enabled constructor, without --mute');
  assert.equal(s.audio_preferences.radio_error,null);
  assert.equal(r.native_gate,null);assert.equal(r.failed_station,null);
  assert(typeof r.warm==='boolean'&&Number.isFinite(r.warm_away)&&r.warm_away>=0,
    'actual controller Warm status missing');
  for(const key of [r.owner_key,r.linger_key])assert(key===null||Number.isSafeInteger(key)&&key>0,'actual full radio ID missing');
  assert(r.linger_key===null?r.linger_away===null:Number.isFinite(r.linger_away)&&r.linger_away>=0);
  return r;
}

// Focused ownership/geometry adapter qualification. Real audio construction is
// retained, with ordinary F10 Radio gain0; no HTTP/PCM/loudness requalification.
export async function checkTrafficRadio({call,step,shot,mark,walkTo,retirement=false,validate=s=>s}) {
  let state=await call({op:'status'});trafficRadioState(state);
  validate(state);
  const money=state.progress.money,clock=state.progress.clock,elapsed=state.game.elapsed;
  assert(state.game.driving&&!state.game.boarding.play&&!state.game.paused);
  const key=state.player_vehicle?.key;
  assert(Number.isSafeInteger(key)&&key>0,'current actual player radio key unavailable');
  const station=state.audio_preferences.radio_car_station,context=trafficRadioState(state).context;
  assert(Number.isInteger(station)&&station>=0,'real selected Source car station required');
  const records=[];
  const record=label=>{validate(state);assert.equal(state.progress.money,money,'radio ownership query changed money');
    assert(state.progress.clock>=clock&&state.game.elapsed>=elapsed,'radio query reversed the actual Source clock');
    assert.equal(state.player_vehicle.key,key,'radio query changed the actual foreground body');
    assert(records.length<12);records.push({label,radio:trafficRadioState(state),
    player_key:state.player_vehicle.key,point:[state.game.walker.x,state.game.walker.y],
    clock:state.progress.clock,elapsed:state.game.elapsed});mark(label,state);};
  assert.equal(state.audio_preferences.volumes[RADIO_BUS],0,'ordinary F10 zero gain must precede scripted frames');
  state=await step({handbrake:true},1);
  assert(state.audio_context.running&&state.audio_on);
  assert(!trafficRadioState(state).streaming&&!trafficRadioState(state).loading_static);
  assert.equal(trafficRadioState(state).owner_key,key,'radio owner differs from current full player ID');
  record('traffic-radio-real-owner-zero-gain');
  state=await call({op:'interact'});
  for(let n=0;n<360&&(state.game.driving||state.game.boarding.play);n+=6)state=await step({handbrake:true},6);
  assert(!state.game.driving&&!state.game.boarding.play,'ordinary timed exit failed');
  state=await step({handbrake:true},1);
  let r=trafficRadioState(state);
  assert(!r.want&&r.owner_key===null&&r.warm&&r.warm_away===0,'actual near-car query did not Warm on foot');
  assert.equal(r.linger_key,key,'exit lost the same full radio owner');
  assert.equal(r.linger_station,station);assert.equal(r.linger_away,0,'near-linger query did not reset its actual timer');
  const returnPoint=[state.game.walker.x,state.game.walker.y];
  record('traffic-radio-near-same-owner');
  if(retirement){
  // Existing real Zborovska/Petrinska route point, beyond30m of the unchanged
  // parked Original. Only ordinary current-body controls may reach it.
  state=await walkTo([.34,-217.46],'traffic-radio-walk-away',{run:true});
  state=await step({handbrake:true},1);r=trafficRadioState(state);
  assert.equal(r.linger_key,key);assert(r.linger_away>0,'same Source car has not actually left30m');
  assert(r.warm_away>0,'observer setup: another genuine Source car prevents the warm-away interval');
  record('traffic-radio-away-live-queries');
  }
  state=await call({op:'pause',value:true});
  const held={game:state.game,progress:state.progress,warm:r.warm,warm_away:r.warm_away,
    linger_key:r.linger_key,linger_away:r.linger_away};
  state=await step({handbrake:true},1);await sleep(250);state=await call({op:'status'});r=trafficRadioState(state);
  assert.deepEqual({game:state.game,progress:state.progress,warm:r.warm,warm_away:r.warm_away,
    linger_key:r.linger_key,linger_away:r.linger_away},held,'pause advanced gameplay or controller retirement');
  record('traffic-radio-paused-retirement');
  state=await call({op:'pause',value:false});
  let warmRetired=null,lingerRetired=null;
  if(retirement){
  warmRetired=false;lingerRetired=false;
  for(let n=0;n<62;n++){
    state=await step({handbrake:true},60);r=trafficRadioState(state);
    if(r.warm_away>20){assert(!r.warm,'actual20s warm-away controller failed');warmRetired=true;}
    if(r.linger_key===null){lingerRetired=true;break;}
    assert.equal(r.linger_key,key,'unrelated car replaced the lingering fullID');
  }
  assert(lingerRetired,'same Source owner did not retire after60s of actual completed away time');
  assert(warmRetired,'observer setup: genuine nearby traffic prevented an uninterrupted20s warm-away interval');
  assert.equal(r.context,context);assert(!r.streaming&&!r.loading_static);
  record('traffic-radio-retired-real-away-time');
  state=await walkTo(returnPoint,'traffic-radio-return-same-door',{run:true});
  state=await call({op:'interact'});
  for(let n=0;n<360&&(!state.game.driving||state.game.boarding.play);n+=6)state=await step({handbrake:true},6);
  state=await step({handbrake:true},1);r=trafficRadioState(state);
  assert(state.game.driving&&!state.game.boarding.play,'ordinary same-body reentry failed');
  assert.equal(state.player_vehicle.key,key);assert.equal(r.owner_key,key);assert.equal(r.linger_key,null);
  assert.equal(state.audio_preferences.radio_car_station,station);assert.equal(r.context,context);
  await shot('traffic-radio-same-owner-reentered','eye');record('traffic-radio-same-owner-reentered');
  }else{
    r=trafficRadioState(state);
    assert.equal(r.linger_key,key);assert.equal(r.linger_station,station);
    assert.equal(state.audio_preferences.radio_car_station,station);assert.equal(r.context,context);
    record('traffic-radio-near-owner-query-complete');
  }
  return {state,receipt:{full_traffic:true,radio_gain:0,owner_key:key,station,context,records,
    retirement_tail:retirement,warm_retired:warmRetired,linger_retired:lingerRetired,audible_output_qualified:false,
    reused_stream_evidence:'docs/evidence/rust-playable-route/1796069041802-23180'}};
}

export function selfTestTrafficRadio() {
  assert.deepEqual(trafficRadioFlags('actual.bin'),['--traffic','--near-traffic-cache','actual.bin']);
  assert.throws(()=>trafficRadioCommand({op:'step',dt:1/60,count:2}));
  assert.throws(()=>trafficRadioReply({game:{elapsed:0}}));
  assert.throws(()=>trafficRadioReply({batch:{requested:1,completed:0,dt:1/60,simulation_seconds:1/60}}));
  validateLiveRadioArguments(['--radio-traffic-check','--near-traffic-cache=actual.bin']);
  validateLiveRadioArguments(['--radio-check']);
  for(const flag of ['--test-step-budget-ms=250','--test-step-budget-ms','--test-render-hz=60','--test-render-hz','--fast','--mute'])
    assert.throws(()=>validateLiveRadioArguments(['--radio-traffic-check',flag]));
  assert.throws(()=>validateLiveRadioArguments(['--radio-traffic-check','--seed-profile=somewhere']));
  const s={traffic:{requested:true,state:{initialized:true,active:3,fault:null}},audio:{device:true},
    audio_context:{present:true},audio_preferences:{radio_available:true,radio_error:null,radio:{
      native_gate:null,failed_station:null,warm:true,warm_away:0,owner_key:4294967298,
      linger_key:4294967301,linger_away:0}}};
  trafficRadioState(s);
  for(const change of [s=>s.traffic.requested=false,s=>s.traffic.state.active=0,s=>s.traffic.state.fault='ownership',
    s=>s.audio.device=false,s=>delete s.audio_preferences.radio.warm,s=>s.audio_preferences.radio.warm_away=NaN,
    s=>s.audio_preferences.radio.linger_key=1.5,s=>s.audio_preferences.radio.linger_away=null,
    s=>s.audio_preferences.radio.native_gate='NativeResource',s=>s.audio_preferences.radio_error='query failed']){
    const bad=structuredClone(s);change(bad);assert.throws(()=>trafficRadioState(bad));
  }
  console.log('Native full-traffic radio status/owner/fault checks passed; no device or station launched.');
}

export async function checkRadio({call, step, shot, mark, profile}) {
  const receipts = [];
  const file = key => join(profile, `kv-${Buffer.from(key).toString('hex')}.json`);
  let state = await call({op: 'status'});
  function radio(s = state) {
    assert(s.audio_preferences?.radio_available && s.audio_preferences.radio,
      `real radio owner unavailable: ${s.audio_preferences?.radio_error}`);
    assert.equal(s.audio_preferences.radio_error, null, 'radio host command failed');
    return s.audio_preferences.radio;
  }
  function healthy(s = state) {
    const r = radio(s);
    assert.equal(r.native_gate, null, `native radio availability failure: ${JSON.stringify(r)}`);
    assert.equal(r.failed_station, null, `source station failed: ${JSON.stringify(r)}`);
    return r;
  }
  function record(label) {
    assert(receipts.length < 20, 'bounded radio milestone trace exhausted');
    const receipt = {label, radio: radio(), context: state.audio_context,
      station_index: state.audio_preferences.radio_station_index,
      remembered_station: state.audio_preferences.radio_car_station,
      volumes: state.audio_preferences.volumes, driving: state.game.driving};
    receipts.push(receipt);
    mark(label, state);
  }
  // One ordinary step per real ~16ms; fast simulated steps do not prove that a
  // network decoder or the actual output callback has made wall-time progress.
  async function frame() {
    const before = Date.now();
    state = await step({handbrake: true}, 1);
    await sleep(Math.max(0, 16 - (Date.now() - before)));
    return state;
  }
  async function pump(ms) {
    const until = Date.now() + ms;
    do { await frame(); } while (Date.now() < until);
    state = await call({op: 'status'});
    return state;
  }
  async function playing(label) {
    const before = radio().consumed_frames;
    const until = Date.now() + 30000;
    do {
      await frame();
      const r = healthy();
      if (r.on && r.want && r.streaming && !r.loading_static && r.playing_events > 0
        && r.consumed_frames > before + 4410) {
        record(label);
        return;
      }
    } while (Date.now() < until);
    assert.fail(`${label}: no real decoded output/Playing/static-stop within 30s: ${JSON.stringify(radio())}`);
  }
  async function panel(index) {
    state = await call({op: 'audio_settings', action: 'toggle'});
    assert(state.audio_settings.open && state.game.paused, 'F10 did not own pause');
    for (let i = 0; i < 10 && state.audio_settings.selection !== index; i++) {
      state = await call({op: 'audio_settings', action: 'down'});
    }
    assert.equal(state.audio_settings.selection, index, 'working radio F10 row missing');
  }
  async function closePanel() {
    state = await call({op: 'audio_settings', action: 'close'});
    assert(!state.audio_settings.open && !state.game.paused && state.audio_context.running,
      'F10 close failed to restore the prior running context');
  }
  assert(state.game.driving && !state.game.boarding.play && !state.game.paused,
    'radio smoke requires completed ordinary car entry');
  assert(state.audio.device && state.audio_on && state.audio_context.running,
    'radio smoke requires the actual running unmuted output');
  healthy();
  const context = radio().context;
  const initialStation = state.audio_preferences.radio_station_index;
  assert(Number.isInteger(initialStation) && initialStation >= 0,
    'fresh isolated radio profile must begin with a real selected source station');
  await playing('radio-first-real-pcm');
  await shot('radio-playing', 'third');

  // These are the installed R / Shift+R actions. Source next includes an off
  // position after the last station; previous then restores the original.
  state = await call({op: 'audio_station', previous: false});
  await frame();
  assert.notEqual(state.audio_preferences.radio_station_index, initialStation, 'R did not tune');
  record('radio-next');
  state = await call({op: 'audio_station', previous: true});
  await frame();
  assert.equal(state.audio_preferences.radio_station_index, initialStation, 'Shift+R did not restore station');
  await playing('radio-previous-real-pcm');

  await panel(8);
  state = await call({op: 'audio_settings', action: 'activate'});
  assert(!radio().on && !radio().loading_static, 'Car radio off did not stop its source static');
  assert.equal(readFileSync(file('radio'), 'utf8'), 'off', 'radio off intent was not stored');
  await shot('radio-settings-off', 'third');
  record('radio-f10-off');
  state = await call({op: 'audio_settings', action: 'activate'});
  assert(radio().on, 'Car radio on did not select a source station');
  assert.equal(readFileSync(file('radio'), 'utf8'), 'on', 'radio on intent was not stored');
  await closePanel();
  // Off/on intentionally selects a source random station. Do not retry failed
  // stations or substitute one just to obtain a successful smoke result.
  await playing('radio-f10-on-real-pcm');

  const volume = state.audio_preferences.volumes[RADIO_BUS];
  assert(volume > 0, 'isolated profile radio volume is already zero');
  await panel(9);
  for (let i = 0; i < 21 && state.audio_preferences.volumes[RADIO_BUS] > 0; i++) {
    state = await call({op: 'audio_settings', action: 'left'});
  }
  assert.equal(state.audio_preferences.volumes[RADIO_BUS], 0);
  assert.equal(JSON.parse(readFileSync(file('mix'), 'utf8')).radio, 0, 'zero radio volume was not stored');
  await shot('radio-settings-zero', 'third');
  await closePanel();
  await pump(250);
  assert(!radio().streaming && !radio().loading_static, 'zero volume retained radio download/static');
  assert(state.audio_context.running, 'zero radio volume held the whole sound context');
  record('radio-f10-zero');
  await panel(9);
  for (let i = 0; i < 21 && state.audio_preferences.volumes[RADIO_BUS] < volume - 1e-12; i++) {
    state = await call({op: 'audio_settings', action: 'right'});
  }
  assert(Math.abs(state.audio_preferences.volumes[RADIO_BUS] - volume) < 1e-12,
    'F10 did not restore the real radio gain');
  await closePanel();
  await playing('radio-f10-volume-restored');

  state = await call({op: 'pause', value: true});
  await pump(100); // Let the already-started callback reach its polling boundary.
  const heldClock = state.audio_context.clock_frames;
  const frozen = {game: state.game, progress: state.progress};
  await pump(250);
  assert(!state.audio_context.running && !radio().streaming);
  assert.equal(state.audio_context.clock_frames, heldClock, 'pause advanced actual output clock');
  assert.deepEqual({game: state.game, progress: state.progress}, frozen, 'paused radio steps advanced gameplay');
  record('radio-pause-frozen');
  state = await call({op: 'pause', value: false});
  await playing('radio-resumed-real-pcm');

  state = await call({op: 'audio', on: false});
  const mutedClock = state.audio_context.clock_frames;
  await pump(250);
  assert(!state.audio_on && state.audio_context.running && !radio().streaming && !radio().loading_static,
    'mute did not close radio download while retaining context time');
  assert(state.audio_context.clock_frames > mutedClock, 'master mute froze the actual output clock');
  record('radio-master-muted');
  state = await call({op: 'audio', on: true});
  await playing('radio-unmuted-real-pcm');

  const remembered = state.audio_preferences.radio_car_station;
  state = await call({op: 'interact'});
  for (let i = 0; i < 360 && (state.game.driving || state.game.boarding.play); i++) await frame();
  assert(!state.game.driving && !state.game.boarding.play, 'ordinary radio car exit did not finish');
  await frame();
  assert(!radio().want, 'on-foot listener still requests in-car radio');
  record('radio-car-exit');
  state = await call({op: 'interact'});
  for (let i = 0; i < 360 && (!state.game.driving || state.game.boarding.play); i++) await frame();
  assert(state.game.driving && !state.game.boarding.play, 'ordinary radio car reentry did not finish');
  await playing('radio-reentered-real-pcm');
  assert.equal(state.audio_preferences.radio_car_station, remembered, 'same car lost its actual station');
  assert.equal(radio().context, context, 'ordinary controls recreated the shared radio context');
  assert.equal(state.audio_preferences.radio_station_index, remembered);
  await shot('radio-reentered', 'eye');
  return {state, receipt: {context, initial_station: initialStation,
    remembered_station: remembered, station_id: radio().station_id,
    radio_volume: volume, milestones: receipts}};
}
