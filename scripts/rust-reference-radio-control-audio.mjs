// Synchronous actual Radio/preference traces. No browser, network or playback.
import{writeFileSync,mkdirSync}from'node:fs';
import{resolve,join}from'node:path';
import{createHash}from'node:crypto';
import assert from'node:assert/strict';
import{sourceRadioProgram}from'./rust-source-radio-audio.mjs';
const source=sourceRadioProgram();
const call=(method,...args)=>({method,args});
const cases=[
 {name:'constructor-off',saved:{radio:'off'},actions:[call('set',false),call('set',true),call('set',true),call('set',false)]},
 {name:'owner-linger-warm-streaming',actions:[call('pick',0),call('update',true,0),call('update',false),call('warm',true,0,true),call('setStreaming',false),call('warm',true,1,true),call('pick',2),call('update',true,0),call('setStreaming',true),call('warm',false,61),call('update',false),call('warm',false,61)]},
 {name:'thresholds-noop-and-owner-stations',owners:{1:-1,2:3},actions:[call('pick',0),call('update',true,0),call('update',true,0),call('update',false),call('warm',true,0,true),call('warm',false,20,true),call('warm',false,0,true),call('warm',false,1e-9,true),call('warm',false,60,false),call('warm',false,1e-9,false),call('update',true,1),call('update',true,2),call('pick',-1),call('warm',true,1)]},
 {name:'closed-generation-events',actions:[call('pick',0),call('update',true,0),call('pick',1),call('pick',0),call('emit',1,'playing'),call('emit',1,'error'),call('emit',3,'playing'),call('emit',3,'error'),call('setStreaming',false),call('emit',3,'error'),call('emit',3,'playing')]},
 {name:'blocked-utf16-order-audience-and-intent',saved:{'radio-preferences':'{"blocked":["wave",42,"bogus","wave","\\ud800","bogus"],"distribution":"audience","ignored":{"x":1}}'},owners:{1:0},actions:[call('next'),call('prev'),call('pick',0),call('update',true,1),...['wave','beat','hit80','hit90','oldies','kiss','evropa2','casrock','vltava','paradise'].map(id=>call('allow',id,false)),call('set',true),call('set',true),call('distribution','random'),call('allow','kiss',true),call('set',true),call('update',false),call('distribution','audience'),call('allow','bogus',true)]},
 {name:'source-storage-faults-not-rollback',saved:{radio:'on'},readFault:['radio-preferences'],writeFault:['radio','radio-preferences'],actions:[call('pick',0),call('update',true,0),call('set',false),call('set',true),call('allow','wave',false),call('distribution','audience')]},
 {name:'all-blocked-constructor-draw',saved:{'radio-preferences':JSON.stringify({blocked:['wave','beat','hit80','hit90','oldies','kiss','evropa2','casrock','vltava','paradise'],distribution:'random'})},actions:[call('set',true),call('allow','wave',true)]},
 {name:'malformed-pref-source-catch',saved:{'radio-preferences':'{"blocked": ["wave"',radio:'off'},actions:[call('next'),call('distribution','audience')]},
];
function run(spec){
 const trace=[],saved=new Map(Object.entries(spec.saved??{})),media=[],nodes=[],cars=new Map(),readFault=new Set(spec.readFault??[]),writeFault=new Set(spec.writeFault??[]);
 const event=(kind,data={})=>trace.push({kind,...data});let seed=17,clock=0,reads=0,staticSources=0;
 const math=Object.create(Math);math.random=()=>{seed=seed*16807%2147483647;const value=seed/2147483647;event('random',{value});return value;};
 const storage={getItem(key){event('get',{key});if(readFault.has(key)){event('get_failed',{key});throw Error('injected read');}return saved.get(key)??null;},setItem(key,value){event('store',{key,value});if(writeFault.has(key)){event('store_failed',{key});throw Error('injected write');}saved.set(key,value);}};
 const param=(id,name,initial)=>{let value=initial;return{get value(){event('parameter_read',{id,name,value});return value;},set value(v){value=Math.fround(v);event('parameter_value',{id,name,value:v});},cancelScheduledValues(time){event('cancel',{id,name,time});},setTargetAtTime(v,time,tau){event('target',{id,name,value:v,time,tau});value=Math.fround(v);},setValueAtTime(v,time){event('set',{id,name,value:v,time});value=Math.fround(v);},linearRampToValueAtTime(v,time){event('ramp',{id,name,value:v,time});value=Math.fround(v);}};};
 function node(kind){const id=nodes.length+1,n={id,kind,connect(to){event('connect',{id,to:to.id??'dest'});return to;},disconnect(){event('disconnect',{id});},start(time){event('start',{id,time});},stop(time){event('stop',{id,time});}};n.gain=param(id,'gain',kind==='Filter'?0:1);n.frequency=param(id,'frequency',350);n.Q=param(id,'Q',1);nodes.push(n);event('node',{id,type:kind});return n;}
 const ctx={get currentTime(){const value=(clock+reads++*128)/44100;event('clock',{value});return value;},createGain(){return node('Gain');},createBiquadFilter(){return node('Filter');},createMediaElementSource(el){event('media_source',{stream:el.id});return node('MediaSource');},createBufferSource(){staticSources++;return node('BufferSource');}};
 class Media {
  constructor(){this.id=media.length+1;this._paused=true;this._src='';this.listeners=new Map();media.push(this);event('media_new',{stream:this.id});}
  set crossOrigin(value){event('media_cors',{stream:this.id,value});}
  get src(){return this._src;}set src(value){this._src=value;event('media_src',{stream:this.id,value});}
  get paused(){event('media_paused',{stream:this.id,value:this._paused});return this._paused;}
  addEventListener(type,listener){this.listeners.set(type,listener);event('media_listener',{stream:this.id,type});}
  play(){this._paused=false;event('media_play',{stream:this.id});return{catch(){}};}
  pause(){this._paused=true;event('media_pause',{stream:this.id});}
  removeAttribute(name){event('media_remove',{stream:this.id,name});if(name==='src')this._src='';}
  load(){event('media_load',{stream:this.id});}
  emit(type){event('media_emit',{stream:this.id,type});this.listeners.get(type)?.();}
 }
 const api=new Function('env',source.program)({localStorage:storage,Audio:Media,Math:math,listener:id=>event('listener',{id})});
 api.onRadioPreferencesChange(()=>event('listener',{id:0}));
 const owner=(key)=>{if(!cars.has(key)){let radio=spec.owners?.[key];const car={key,get radio(){return radio;},set radio(value){radio=value;event('owner_write',{key,value});}};cars.set(key,car);}return cars.get(key);};
 const radio=new api.Radio(ctx,{}, {id:'dest'});radio.onFail=station=>event('fail',{id:station.id});
 const snapshot=()=>({tuned:radio.tuned,station:radio.station?.id??null,want:radio.want,streaming:radio.streaming,away:radio.away,warm:radio.warmOn,owner:radio.owner?.key??null,linger:radio.linger?{owner:radio.linger.car.key,index:radio.linger.idx,away:radio.linger.away}:null,output:radio.outputLevel,static:radio.stopStatic!==null,static_sources:staticSources,streams:[...radio.streams].map(([index,s])=>({index,generation:s.el.id,paused:s.el._paused})),owners:[...cars].map(([key,c])=>({key,defined:c.radio!==undefined,radio:c.radio??null})),saved:Object.fromEntries(saved),distribution:api.stationDistribution(),allowed:api.STATIONS.map(s=>api.stationAllowed(s.id))});
 const constructor={trace:trace.slice(),state:snapshot()};const steps=[];
 spec.actions.forEach((input,i)=>{trace.length=0;clock=(i+1)*4410;reads=0;const a=input.args;
  if(input.method==='update')radio.update(a[0],a.length>1?owner(a[1]):null);
  else if(input.method==='emit'){const el=media[a[0]-1];assert.ok(el,'fixture generation exists');el.emit(a[1]);}
  else if(input.method==='allow')api.setStationAllowed(...a);
  else if(input.method==='distribution')api.setStationDistribution(...a);
  else radio[input.method](...a);
  steps.push({input,frame:clock,trace:trace.slice(),state:snapshot()});
 });
 // Collapse only actual low-level graph internals into controller effect calls;
 // raw traces remain alongside, so this is not a replacement reference model.
 const roles=new Map([[4,{kind:'output'}]]),sources=new Map(),stations=new Map();let pendingStream=null,pendingStatic=null,staticGeneration=0,lastClock=0;
 const logical=raw=>{const out=[];for(const e of raw){
  if(e.kind==='media_new')pendingStream=e.stream;
  else if(e.kind==='media_src')stations.set(e.stream,api.STATIONS.findIndex(s=>s.url===e.value));
  else if(e.kind==='node'){
   if(e.type==='BufferSource'){sources.set(e.id,++staticGeneration);pendingStatic=staticGeneration;}
   else if(e.type==='Gain'&&pendingStream!==null){roles.set(e.id,{kind:'stream',generation:pendingStream});pendingStream=null;}
   else if(e.type==='Gain'&&pendingStatic!==null){roles.set(e.id,{kind:'static',generation:pendingStatic});pendingStatic=null;}
  }
  if(e.kind==='clock'){lastClock=Math.round(e.value*44100);out.push(['clock',lastClock]);}
  else if(e.kind==='random')out.push(['random',e.value]);
  else if(e.kind==='get'&&e.key==='radio')out.push(['intent']);
  else if(e.kind==='get'&&e.key==='radio-preferences')out.push(['load_policy']);
  else if(e.kind==='store')out.push(e.key==='radio'?['save',e.value==='on']:['policy_store',e.value]);
  else if(e.kind==='store_failed')out.push(['store_failed',e.key]);
  else if(e.kind==='owner_write')out.push(['owner',e.key,e.value]);
  else if(e.kind==='listener')out.push(['listener',e.id]);
  else if(e.kind==='media_source')out.push(['open',stations.get(e.stream),e.stream]);
  else if(e.kind==='media_pause')out.push(['close',e.stream]);
  else if(e.kind==='media_play')out.push(['play',e.stream]);
  else if(e.kind==='media_paused')out.push(['paused',e.stream,e.value]);
  else if(e.kind==='target'&&roles.get(e.id)?.kind==='output')out.push(['output',Math.round(e.time*44100),e.value]);
  else if(e.kind==='target'&&roles.get(e.id)?.kind==='stream')out.push(['stream_gain',roles.get(e.id).generation,Math.round(e.time*44100),e.value]);
  else if(e.kind==='start'&&sources.has(e.id))out.push(['static_start',sources.get(e.id),Math.round(e.time*44100)]);
  else if(e.kind==='stop'&&sources.has(e.id))out.push(['static_stop',sources.get(e.id),lastClock]);
  else if(e.kind==='fail')out.push(['fail',api.STATIONS.findIndex(s=>s.id===e.id)]);
 }return out;};
 constructor.logical=logical(constructor.trace);for(const step of steps)step.logical=logical(step.trace);
 return{name:spec.name,saved:spec.saved??{},readFault:spec.readFault??[],writeFault:spec.writeFault??[],owners:spec.owners??{},constructor,steps};
}
const logs=cases.map(run);
const preferenceLoads=['null','42','true','[]','{}','{"blocked":null}','{"blocked":["wave",7,"wave","\\ud800","\\udc00",{},null,false,"x\\u0000y"],"distribution":"audience"}','{"blocked":["\\u0077ave"],"distribution":"audience","distribution":"random"}','{"\\u0062locked":["kiss"],"distribution":"audience"}','{"blocked":["wave"],"blocked":["beat"],"distribution":"audience"}','{"blocked":[],"distribution":"AUDIENCE"}','{"blocked": ["wave"','1e999','{"blocked":[1e999,"wave"]}'].map(raw=>{let normalized;const api=new Function('env',source.program)({localStorage:{getItem:()=>raw,setItem:(_,v)=>{normalized=v;}},Audio:class{},Math});api.setStationDistribution(api.stationDistribution());return{raw,allowed:api.STATIONS.map(s=>api.stationAllowed(s.id)),distribution:api.stationDistribution(),blocked:JSON.parse(normalized).blocked.map(s=>Array.from({length:s.length},(_,i)=>s.charCodeAt(i))),normalized};});
const preferenceEdits=[{raw:'{"blocked":["\\ud800","x","x"]}',units:[0xd800],allowed:true},{raw:'{"blocked":["x","x"]}',units:[0xd800],allowed:false},{raw:'{"blocked":["\\ud83d\\ude00","x"]}',units:[0xd83d,0xde00],allowed:false},{raw:'{}',units:[34,92,8,9,10,12,13,0,0xd800,0xdc00,0xdfff],allowed:false}].map(c=>{let normalized;const api=new Function('env',source.program)({localStorage:{getItem:()=>c.raw,setItem:(_,v)=>{normalized=v;}},Audio:class{},Math});api.setStationAllowed(String.fromCharCode(...c.units),c.allowed);return{...c,normalized,blocked:JSON.parse(normalized).blocked.map(s=>Array.from({length:s.length},(_,i)=>s.charCodeAt(i)))};});
// Real pure source selector boundaries, including independent audience repeats.
function selections(distribution){const saved=new Map([['radio-preferences',JSON.stringify({distribution})]]);const api=new Function('env',source.program)({localStorage:{getItem:k=>saved.get(k)??null},Audio:class{},Math});const total=distribution==='audience'?1715:10;return{distribution,rows:Array.from({length:total},(_,i)=>{const random=(i+.5)/total;return{random,not:6,index:api.selectStation(6,()=>random)};})};}
const hash=s=>createHash('sha256').update(s).digest('hex');
const stations=new Function('env',source.program)({localStorage:{getItem:()=>null},Audio:class{},Math}).STATIONS;
const report={source:'Actual src/radio.ts and radio-preferences.ts on instrumented synchronous storage/media/AudioParam nodes; NO network/media decode/browser/device/DSP claim',source_sha256:hash(source.source),preferences_sha256:hash(source.preferences),stations,clock:'Each actual source currentTime read advances128 frames; action bases advance4410 frames',parameter_observation:'Mock current scalar is immediate f32; actual cancellation/curve/AudioParam observation needs separate DSP qualification',logs,preference_loads:preferenceLoads,preference_edits:preferenceEdits,selections:[selections('random'),selections('audience')]};
const dir=resolve(process.argv[2]??'.codex-attachments/audio-radio-control');mkdirSync(dir,{recursive:true});writeFileSync(join(dir,'metadata.json'),JSON.stringify(report));writeFileSync(new URL('rust/tests/fixtures/radio-audio-control.json',source.root),JSON.stringify(report)+'\n');
assert.equal(logs[0].constructor.trace.filter(e=>e.kind==='random').length,0);
assert.equal(logs[6].constructor.trace.filter(e=>e.kind==='random').length,1);
const count=Array(10).fill(0);for(const r of report.selections[1].rows)count[r.index]++;assert.deepEqual(count,[38,277,38,38,38,500,668,38,42,38]);
console.log(`Exported ${logs.reduce((n,c)=>n+c.steps.length,0)} actual Radio actions,${logs.length} constructors and ${report.selections.reduce((n,c)=>n+c.rows.length,0)} selection decisions without network/playback`);
