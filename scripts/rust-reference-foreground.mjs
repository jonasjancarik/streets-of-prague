// Extracted source graph and target logs. Optional Chrome OfflineAudioContext
// renders CPU-only PCM: no server/network/game/device/playback or GPU work.
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/audio.ts',root),'utf8');
const ast=ts.createSourceFile('audio.ts',source,ts.ScriptTarget.Latest,true);
const names=['EVERYDAY','SPORTY','DIESEL','KONA','ELECTRIC_VOICE','ELECTRIC','V8_VOICE','PETROL','ENGINES','SURFACES','TYRE','AVAS_KMH','AVAS_RISE','AVAS_NOTES','AVAS_PULSE','BLIP','SMOOTH','gain','filter','loop'];
const vars=ast.statements.flatMap(s=>ts.isVariableStatement(s)?s.declarationList.declarations.filter(d=>names.includes(d.name.getText(ast))).map(d=>'const '+d.getText(ast)+';'):[]).join('\n');
const declarations=ast.statements.filter(s=>(ts.isClassDeclaration(s)&&['Drivetrain','Engine','Tyres'].includes(s.name?.text))||(ts.isFunctionDeclaration(s)&&['softClip','noiseBuffer'].includes(s.name?.text))).map(s=>s.getText(ast)).join('\n');
const program=ts.transpileModule(`const clamp=(n,a,b)=>Math.max(a,Math.min(b,n));${vars}\n${declarations}\nreturn {Engine,Tyres,PETROL,ENGINES,noiseBuffer};`,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText.replace(/^export\s+/gm,'');
const ref=new Function(program)();
const base={key:1,kind:'petrol',vmax:36,forward:0,speed:0,slip:0,two:false};
const frame=(time,car,throttle=0,surface='asphalt',wet=0,dt=.05)=>({time,car:car?{...base,...car}:null,throttle,surface,wet,dt});
const cases=[
 {name:'idle',seconds:4,steps:[frame(0,{})]},
 {name:'throttle',seconds:4,steps:[frame(0,{forward:14,speed:14},1)]},
 {name:'coast',seconds:4,steps:[frame(0,{forward:6,speed:6})]},
 {name:'squeal-asphalt',seconds:4,steps:[frame(0,{forward:6,speed:Math.hypot(6,5),slip:5},.4)]},
 {name:'squeal-setts',seconds:4,steps:[frame(0,{forward:6,speed:Math.hypot(6,5),slip:5},.4,'setts',1)]},
 {name:'transitions',seconds:3,steps:[frame(0,{}),frame(.4,{forward:12,speed:12},1),frame(.8,{forward:28,speed:28},1),frame(1,{forward:2,speed:2},-1),frame(1.2,null),frame(1.5,{key:2,forward:-3,speed:3},-1),frame(2,null)]},
 {name:'gears',seconds:10,steps:Array.from({length:100},(_,i)=>frame(i*.05,{forward:Math.min(i*.5,35),speed:Math.min(i*.5,35)},1)).concat(Array.from({length:100},(_,i)=>frame(5+i*.05,{forward:Math.max(0,35-i*.4),speed:Math.max(0,35-i*.4)},i<55?-1:0)))},
];
for(const kind of ['diesel','threecyl','van','flat6','v8','electric','moto']){
 for(const [state,forward,throttle]of [['idle',0,0],['throttle',14,1],['reverse',-3,-1]])cases.push({name:`${kind}-${state}`,seconds:4,steps:[frame(0,{kind,forward,speed:Math.abs(forward)},throttle)]});
 cases.push({name:`gears-${kind}`,seconds:10,steps:cases.find(c=>c.name==='gears').steps.map(s=>({...s,car:{...s.car,kind}}))});
}
for(const kmh of [0,19.999999,20,20.000001,29.999999,30,30.000001,-10])cases.push({name:`electric-avas-${kmh}`,seconds:4,steps:[frame(0,{kind:'electric',forward:kmh/3.6,speed:Math.abs(kmh/3.6)},.2)]});
cases.push({name:'voice-lifetime-vmax',seconds:4,steps:[frame(0,{kind:'diesel',forward:6,speed:6},.4),frame(.5,{kind:'electric',vmax:44,forward:8,speed:8},1),frame(1,{key:2,kind:'electric',forward:2,speed:2},.5),frame(2,null),frame(2.5,{key:3,kind:'v8',forward:9,speed:9},1),frame(3,null)]});
cases.push({name:'no-pcm-bike-engine-null',seconds:1,steps:[frame(0,{kind:'bike',two:true,vmax:9,forward:3,speed:3},1),frame(.5,{kind:'bike',two:true,vmax:9,forward:0,speed:0},0)]});
for(const kind of ['petrol','diesel','threecyl','van','flat6','v8','electric','moto'])cases.push({name:`${kind}-redline`,seconds:4,steps:[frame(0,{kind,forward:36,speed:36,two:kind==='moto'},1)]});
const sourceSpec=(api,kind)=>kind==='petrol'?api.PETROL:api.ENGINES[kind];
const param=(value=0)=>({value,targets:[],setTargetAtTime(value,time,tau){this.targets.push({value,time,tau})}});
function recording(){const nodes=[];const node=(kind)=>{const n={kind,connect(to){return to},disconnect(){},start(...x){this.started=x},stop(...x){this.stopped=x},gain:param(1),frequency:param(440),Q:param(1),playbackRate:param(1),setPeriodicWave(w){this.wave=w}};nodes.push(n);return n};return {nodes,currentTime:0,sampleRate:44100,createGain(){return node('gain')},createOscillator(){return node('osc')},createBufferSource(){return node('buffer')},createBiquadFilter(){return node('filter')},createWaveShaper(){return node('shaper')},createPeriodicWave(a,b){return {real:[...a],imag:[...b]}}};}
function carOf(input){return input?{key:input.key,kind:input.kind,forwardSpeed:input.forward,speed:input.speed,vx:input.slip,vy:0,h:Math.PI/2,two:input.two,spec:{vmax:input.vmax}}:null}
function graph(ctx,noise,dest){return {tyres:new ref.Tyres(ctx,noise,dest),engine:null,car:null};}
const logs=[];
for(const c of cases){const ctx=recording(),g=graph(ctx,{},{}),steps=[];for(const s of c.steps){ctx.currentTime=s.time;const car=carOf(s.car);if(g.car?.key!==car?.key){g.engine?.stop();g.engine=null;g.car=car;}else if(car){Object.assign(g.car,car);}if(g.car&&!g.engine&&sourceSpec(ref,g.car.kind))g.engine=new ref.Engine(ctx,{}, {},g.car,sourceSpec(ref,g.car.kind));g.engine?.update(s.dt,s.throttle);g.tyres.update(g.car,s.surface,s.wet);const e=g.engine,t=g.tyres,last=p=>p.targets.at(-1);steps.push({input:s,drive:e?{gear:e.gear,shift:e.shift,blip:e.blip,load:e.load,rpm:e.rpm}:null,engine:e?{hz:last(e.osc.frequency),depth:last(e.depth.gain),tone:last(e.tone.frequency),level:last(e.out.gain),roar_hz:last(e.roar.frequency),roar_gain:last(e.roarGain.gain),avas:e.humGain?{pitch:last(e.hum[0].frequency),pulse:last(e.pulse.frequency),gain:last(e.humGain.gain),notes:e.hum.map(o=>last(o.frequency)),swell:last(e.swell.gain),depth:last(e.pulseDepth.gain)}:null}:null,tyres:{hiss:last(t.hissGain.gain),rumble:last(t.rumbleGain.gain),squeal:last(t.squealGain.gain)}});}logs.push({name:c.name,seconds:c.seconds,steps});}
// Broader source tyres, including light tyres and every surface. These are math
// fixtures; native playable two-wheel vehicles are not thereby admitted.
const tyre_cases=[];for(const surface of ['asphalt','setts','pavers','pavement'])for(const slip of [0,2.5,3,7.5,20])for(const two of [false,true])for(const wet of [0,1]){const ctx=recording(),t=new ref.Tyres(ctx,{},{}),car=carOf({...base,slip,speed:10,two});t.update(car,surface,wet);tyre_cases.push({surface,slip,two,wet,squeal:t.squealGain.gain.targets.at(-1).value,hiss:t.hissGain.gain.targets.at(-1).value,rumble:t.rumbleGain.gain.targets.at(-1).value});}
writeFileSync(new URL('rust/tests/fixtures/foreground.json',root),JSON.stringify({source:'actual audio.ts Drivetrain/Engine/Tyres on recording parameter nodes; no playback',source_sha256:createHash('sha256').update(source).digest('hex'),logs,tyre_cases})+'\n');
console.log(`Exported ${logs.reduce((n,c)=>n+c.steps.length,0)} foreground steps and ${tyre_cases.length} tyre cases`);
if(process.argv.includes('--pcm-dir')){
 const dir=resolve(process.argv[process.argv.indexOf('--pcm-dir')+1]);mkdirSync(dir,{recursive:true});
 const {chromium}=await import('playwright');const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer','--mute-audio','--no-network-service','--disable-background-networking']});
 try{
  const page=await browser.newPage();await page.route('**/*',r=>r.abort());const selected=cases.filter(c=>!c.name.startsWith('gears')&&!c.name.startsWith('no-pcm'));
  const pcm=await page.evaluate(async({program,cases})=>{
   const api=new Function(program)(),out=[];
   for(const c of cases){
    const raw=new OfflineAudioContext(1,44100*c.seconds,44100);let time=0;
    const ctx=new Proxy(raw,{get(o,k){if(k==='currentTime')return time;const v=Reflect.get(o,k,o);return typeof v==='function'?v.bind(o):v;}});
    let seed=7;const rand=Math.random;Math.random=()=>((seed=seed*16807%2147483647)/2147483647);let noise;
    try{noise=api.noiseBuffer(ctx);}finally{Math.random=rand;}
    const tyres=new api.Tyres(ctx,noise,raw.destination);let engine=null,car=null;
    for(const s of c.steps){
     time=s.time;const next=s.car?{key:s.car.key,kind:s.car.kind,forwardSpeed:s.car.forward,speed:s.car.speed,vx:s.car.slip,vy:0,h:Math.PI/2,two:s.car.two,spec:{vmax:s.car.vmax}}:null;
     if(car?.key!==next?.key){engine?.stop();engine=null;car=next;}else if(car)Object.assign(car,next);
     if(car&&!engine){const spec=car.kind==='petrol'?api.PETROL:api.ENGINES[car.kind];if(spec)engine=new api.Engine(ctx,noise,raw.destination,car,spec);}
     engine?.update(s.dt,s.throttle);tyres.update(car,s.surface,s.wet);
    }
    const buf=await raw.startRendering(),bytes=new Uint8Array(buf.getChannelData(0).buffer);let str='';
    for(let i=0;i<bytes.length;i+=8192)str+=String.fromCharCode(...bytes.subarray(i,i+8192));out.push({name:c.name,pcm:btoa(str)});
   }return out;
  },{program,cases:selected});
  for(const p of pcm)writeFileSync(join(dir,`source-${p.name}.f32`),Buffer.from(p.pcm,'base64'));
  writeFileSync(join(dir,'source-metadata.json'),JSON.stringify({sample_rate:44100,channels:1,noise_seed:7,browser:await browser.version(),source_sha256:createHash('sha256').update(source).digest('hex'),cases:selected}));
  console.log(`Rendered ${pcm.length} direct-bus source graphs offline; no device`);
 }finally{await browser.close();}
}
