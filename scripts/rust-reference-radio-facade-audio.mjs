// Actual Radio graph with explicit controlled decoded-PCM boundary. No station
// request, network, real media decode, playback, native scene or GPU.
import{mkdirSync,writeFileSync}from'node:fs';
import ts from 'typescript';
import{resolve,join}from'node:path';
import{createHash}from'node:crypto';
import{chromium}from'playwright';
import{sourceRadioProgram}from'./rust-source-radio-audio.mjs';
import{sourceRotorProgram}from'./rust-source-rotor-audio.mjs';
const radio=sourceRadioProgram(),mixer=sourceRotorProgram(),call=(time,method,...args)=>({time,method,args});
const enter=[call(0,'pick',0),call(0,'update',true,0)];
const base=[
 {name:'static-waiting-loop',seconds:3,media:'none',events:enter},
 {name:'static-playing-same-time',seconds:1,media:'none',events:[...enter,call(0,'emit',1,'playing')]},
 {name:'static-playing-later',seconds:2,media:'none',events:[...enter,call(.1,'emit',1,'playing')]},
 {name:'static-future-start-at-quantum-stop',seconds:1,media:'none',clock_initial:256,events:[...enter,call(256/44100,'emit',1,'playing')]},
 {name:'static-future-start-inside-quantum-stop',seconds:1,media:'none',clock_initial:192,events:[...enter,call(256/44100,'emit',1,'playing')]},
 {name:'static-retune-same-time',seconds:2,media:'none',events:[...enter,call(0,'pick',1)]},
 {name:'static-retune-later',seconds:2,media:'none',events:[...enter,call(.1,'pick',1),call(.2,'emit',2,'playing')]},
 {name:'speaker-stereo-warmed',seconds:3,media:'stereo',events:[call(0,'pick',0),call(0,'warm',true,0),call(.1,'update',true,0),call(1.5,'set',false)]},
 {name:'speaker-mono-warmed',seconds:3,media:'mono',events:[call(0,'pick',0),call(0,'warm',true,0),call(.1,'update',true,0),call(1.5,'set',false)]},
 {name:'speaker-stereo-mono-and-close',seconds:3,media:'mixed',events:[...enter,call(.05,'emit',1,'playing'),call(.3,'pick',1),call(.4,'emit',2,'playing'),call(.8,'pick',-1),call(1.2,'pick',0),call(1.3,'emit',3,'playing')]},
 {name:'two-stream-linger-warm-car-return',seconds:4,media:'mixed',events:[call(0,'pick',0),call(0,'warm',true,0),call(.1,'update',true,0),call(.5,'update',false),call(.9,'update',true,0),call(1.4,'update',false),call(1.8,'warm',false,61),call(2.2,'warm',true,0),call(2.5,'update',true,1),call(3,'set',false)]},
 {name:'context-hold-mute-and-epochs',seconds:4,media:'stereo',events:[...enter,call(.1,'emit',1,'playing'),call(.5,'setStreaming',false),call(.5,'update',false),call(.5,'toggle'),call(.6,'hold',4097),call(.8,'epoch'),call(1,'toggle'),call(1,'setStreaming',true),call(1,'update',true,0),call(1.1,'emit',2,'playing'),call(2,'set',false)]},
 {name:'eight-tail-stop-warm-reuse',seconds:2,media:'none',events:[...enter,...Array.from({length:7},(_,i)=>call((i+1)*.01,'pick',i+1)),call(.08,'warm',true,0),call(.09,'setStreaming',false),call(.1,'set',false),call(.45,'setStreaming',true),call(.45,'pick',8),call(.45,'emit',9,'playing')]},
 {name:'closed-generation-cannot-end-replacement-static',seconds:2,media:'none',events:[...enter,call(.2,'pick',1),call(.3,'pick',0),call(.4,'emit',1,'playing'),call(.5,'emit',1,'error'),call(.7,'emit',3,'playing'),call(.8,'emit',3,'error')]},
];
const picked=['static-playing-same-time','static-retune-later','speaker-stereo-warmed','speaker-mono-warmed','speaker-stereo-mono-and-close','two-stream-linger-warm-car-return','context-hold-mute-and-epochs','closed-generation-cannot-end-replacement-static'];
const cases=base.filter(c=>picked.includes(c.name)).map(c=>({...c,mixed:true,saved:true}));
cases.push({...cases[0],name:'saved-off',saved:false});
cases.push({...cases[0],name:'all-blocked',blocked:true,events:[]});
cases.push({...cases[0],name:'initial-hidden',hidden:true,events:[]});
cases.push({...cases[0],name:'initial-sound-off',on:false,events:[]});
const ast=ts.createSourceFile('audio.ts',mixer.source,ts.ScriptTarget.Latest,true),clack=ast.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name?.text==='clackBuffer');
const clackProgram=ts.transpileModule(clack.getText(ast)+';return clackBuffer(ctx);',{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText;

const dir=resolve(process.argv[2]??'.codex-attachments/audio-radio-facade');mkdirSync(dir,{recursive:true});
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer','--mute-audio','--disable-background-networking']});
try{const page=await browser.newPage();await page.route('**/*',r=>r.abort());const result=await page.evaluate(async({radioProgram,mixerProgram,clackProgram,cases})=>{
 const {Mix,noiseBuffer,Tyres,WeatherCalls,SirenCalls,PassingCalls,RotorCalls}=new Function(mixerProgram)(),SR=44100,out=[];
 for(const c of cases){let seed=17n,draws=0;const old=Math.random;Math.random=()=>{draws++;seed=BigInt.asUintN(64,seed+0x9e3779b97f4a7c15n);let z=seed;z=BigInt.asUintN(64,(z^(z>>30n))*0xbf58476d1ce4e5b9n);z=BigInt.asUintN(64,(z^(z>>27n))*0x94d049bb133111ebn);return Number((z^(z>>31n))>>11n)/2**53;};
 try{const raw=new OfflineAudioContext(2,SR*c.seconds,SR),media=[],owners=new Map(),events=[],reads=[];let paramId=0,clockOverride=c.clock_initial??null;const native=new WeakMap();
  const unwrap=v=>native.get(v)??v;
  const wrapNode=node=>{const id=++paramId,params=new Map(),proxy=new Proxy(node,{get(o,k){const v=Reflect.get(o,k,o);if(v instanceof AudioParam){if(!params.has(k))params.set(k,new Proxy(v,{get(p,f){if(f==='value'){reads.push({id,parameter:String(k),frame:Math.round(raw.currentTime*SR),value:p.value});return p.value;}const fn=Reflect.get(p,f,p);return typeof fn==='function'?fn.bind(p):fn;},set(p,f,v){return Reflect.set(p,f,v,p);}}));native.set(params.get(k),v);return params.get(k);}if(typeof v==='function')return(...args)=>{const result=v.apply(o,args.map(unwrap));return k==='connect'?args[0]:result;};return v;},set(o,k,v){return Reflect.set(o,k,v,o);}});native.set(proxy,node);return proxy;};
  let api;
  class Media {
   constructor(){this.id=media.length+1;this.paused=true;this.listeners={};media.push(this);}addEventListener(k,f){this.listeners[k]=f;}
   play(){if(!this.started){this.started=true;this.node.start(raw.currentTime);}this.paused=false;return Promise.resolve();}
   pause(){this.paused=true;if(this.started&&!this.stopped){this.stopped=true;this.node.stop(raw.currentTime);}}
   removeAttribute(){}load(){}emit(k){this.listeners[k]?.();}
  }
  const ctx=new Proxy(raw,{get(o,k){if(k==='currentTime'&&clockOverride!==null)return clockOverride/SR;if(k==='createMediaElementSource')return el=>{
    const index=api.STATIONS.findIndex(s=>s.url===el.src),channels=c.media==='stereo'||(c.media==='mixed'&&index===0)?2:1,buffer=raw.createBuffer(channels,SR*2,SR);
    for(let ch=0;ch<channels;ch++){const data=buffer.getChannelData(ch);if(c.media==='none')continue;for(let i=0;i<data.length;i++){const t=i/SR;data[i]=ch===0?.06*Math.sin(2*Math.PI*110*t)+.035*Math.sin(2*Math.PI*1400*t)+.03*Math.sin(2*Math.PI*9000*t):.03*Math.sin(2*Math.PI*260*t)+.06*Math.sin(2*Math.PI*2100*t)+.015*Math.sin(2*Math.PI*9000*t);}}
    const node=raw.createBufferSource();node.buffer=buffer;node.loop=true;el.node=node;return wrapNode(node);
   };const v=Reflect.get(o,k,o);return typeof v==='function'?(...args)=>{const r=v.apply(o,args.map(unwrap));return r instanceof AudioNode?wrapNode(r):r;}:v;}});
  const readsStore=[];api=new Function('env',radioProgram)({localStorage:{getItem:k=>{readsStore.push({key:k,draws});return k==='radio'?(c.saved?'on':'off'):k==='radio-preferences'&&c.blocked?JSON.stringify({blocked:['wave','beat','hit80','hit90','oldies','kiss','evropa2','casrock','vltava','paradise']}):null;},setItem(){}},Audio:Media,Math});const mix=new Mix(ctx,{on:c.on??true}),noise=noiseBuffer(raw);new Function('ctx','Math',clackProgram)(raw,Math);new Tyres(ctx,noise,mix.buses.tyres);new WeatherCalls(ctx,noise,mix.buses.weather);const sound=new api.Radio(ctx,noise,mix.buses.radio);sound.setStreaming((c.on??true)&&!c.hidden);sound.onFail=()=>{};new SirenCalls(ctx,mix.buses.horns);new PassingCalls(ctx,noise,mix.buses.traffic);new RotorCalls(ctx,noise,mix.buses.engine,mix.buses.traffic);const constructed={draws,state:String(seed),station:sound.tuned,store_reads:readsStore.slice(),noise_samples:[0,1,127,128,6614,88199].map(i=>({i,value:noise.getChannelData(0)[i]}))};
  const act=e=>{const a=e.args;switch(e.method){case'update':{let owner=null;if(a.length>1){if(!owners.has(a[1]))owners.set(a[1],{});owner=owners.get(a[1]);}sound.update(a[0],owner);break;}case'emit':media[a[0]-1].emit(a[1]);break;case'hold':case'epoch':break;case'toggle':if(mix)mix.toggle();break;case'volume':mix.setVolume('radio',a[0]);break;case'anc':mix.setAnc(a[0]);break;case'duck':mix.duckAt(a[0]);break;case'quiet':mix.quietAt(a[0]);break;default:sound[e.method](...a);}events.push({...e,frame:Math.round(raw.currentTime*SR),clock:clockOverride??Math.round(raw.currentTime*SR),tuned:sound.tuned});};
  const groups=new Map();for(const e of c.events){if(e.time===0)act(e);else{const block=Math.ceil(e.time*SR/128);if(!groups.has(block))groups.set(block,[]);groups.get(block).push(e);}}
  clockOverride=null;
  for(const group of groups.values())raw.suspend(group[0].time).then(()=>{for(const e of group)act(e);return raw.resume();});
  const b=await raw.startRendering(),pcm=new Float32Array(b.length*2);for(let i=0;i<b.length;i++)for(let ch=0;ch<2;ch++)pcm[i*2+ch]=b.getChannelData(ch)[i];const bytes=new Uint8Array(pcm.buffer);let str='';for(let i=0;i<bytes.length;i+=8192)str+=String.fromCharCode(...bytes.subarray(i,i+8192));const frames=[0,1,127,128,129,263,264,265,...Array.from({length:600},(_,i)=>Math.floor(i*b.length/600)),...events.flatMap(e=>[e.frame,e.frame+1,e.frame+127,e.frame+128,e.frame+11025,e.frame+13230]),b.length-1].filter(i=>i>=0&&i<b.length);
  out.push({...c,constructed,events,reads,length:b.length,seed_after:String(seed),samples:[...new Set(frames)].sort((a,b)=>a-b).map(frame=>({frame,output:[pcm[frame*2],pcm[frame*2+1]]})),pcm:btoa(str)});
 }finally{Math.random=old;}}
 return out;
 },{radioProgram:radio.program,mixerProgram:mixer.program,clackProgram,cases});
const hash=s=>createHash('sha256').update(s).digest('hex');for(const c of result)writeFileSync(join(dir,`source-${c.name}.f32`),Buffer.from(c.pcm,'base64'));const meta={source:'Actual source 44.1kHz constructor noise/clack/Tyres/Weather/Radio/Siren/Passing/Rotor order plus shared Radio graph, same injected global SplitMix stream, controlled PCM only; no network/codec/Playing readiness claim',browser:await browser.version(),source_sha256:hash(radio.source),preferences_sha256:hash(radio.preferences),mixer_sha256:hash(mixer.source),cases:result.map(({pcm,...c})=>c)};writeFileSync(join(dir,'metadata.json'),JSON.stringify(meta));writeFileSync(new URL('rust/tests/fixtures/radio-facade-audio.json',radio.root),JSON.stringify(meta)+'\n');console.log(`Exported ${result.length} actual source radio constructor/full-Voice graphs at the controlled decoded-PCM boundary`);
}finally{await browser.close();}
