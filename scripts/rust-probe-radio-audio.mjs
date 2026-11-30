// Source radio automation/channel probes. Blank offline context, no requests/playback.
import{mkdirSync,writeFileSync}from'node:fs';
import{resolve,join}from'node:path';
import{chromium}from'playwright';
import{sourceRadioProgram}from'./rust-source-radio-audio.mjs';
import{sourceMixerProgram}from'./rust-source-mixer.mjs';
const radio=sourceRadioProgram(),mixer=sourceMixerProgram();
const dir=resolve(process.argv[2]??'.codex-attachments/audio-radio-probes');mkdirSync(dir,{recursive:true});
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer','--mute-audio','--disable-background-networking']});
try{const page=await browser.newPage();await page.route('**/*',r=>r.abort());const report=await page.evaluate(async({radioProgram,mixerProgram})=>{
 const SR=44100,{noiseBuffer}=new Function(mixerProgram)(),out=[];
 for(const c of[{name:'static-stop-same-time',at:0},{name:'static-stop-after-quantum',at:.1},{name:'static-retune-same-time',at:0,retune:true},{name:'static-retune-after-quantum',at:.1,retune:true}]){
  const raw=new OfflineAudioContext(2,SR,SR),logs=[],nodes=new WeakMap();let nodeId=0;const media=[];
  const unwrap=v=>nodes.get(v)??v;
  const param=(p,id,name)=>new Proxy(p,{get(o,k){if(k==='value'){logs.push({kind:'read',id,name,frame:Math.round(raw.currentTime*SR),value:o.value});return o.value;}const v=Reflect.get(o,k,o);return typeof v==='function'?(...args)=>{logs.push({kind:String(k),id,name,frame:Math.round(raw.currentTime*SR),args});return v.apply(o,args.map(unwrap));}:v;},set(o,k,v){return Reflect.set(o,k,v,o);}});
  const node=n=>{const id=++nodeId,params=new Map(),p=new Proxy(n,{get(o,k){const v=Reflect.get(o,k,o);if(v instanceof AudioParam){if(!params.has(k))params.set(k,param(v,id,String(k)));return params.get(k);}if(typeof v==='function')return(...args)=>{const r=v.apply(o,args.map(unwrap));return k==='connect'?args[0]:r;};return v;},set(o,k,v){return Reflect.set(o,k,v,o);}});nodes.set(p,n);return p;};
  const ctx=new Proxy(raw,{get(o,k){if(k==='createMediaElementSource')return()=>node(raw.createGain());const v=Reflect.get(o,k,o);return typeof v==='function'?(...args)=>{const r=v.apply(o,args.map(unwrap));return r instanceof AudioNode?node(r):r;}:v;}});
  class Media{constructor(){this.paused=true;this.listeners={};media.push(this);}addEventListener(k,f){this.listeners[k]=f;}play(){this.paused=false;return Promise.resolve();}pause(){this.paused=true;}removeAttribute(){}load(){}emit(k){this.listeners[k]?.();}}
  let seed=17;const old=Math.random;Math.random=()=>(seed=seed*16807%2147483647)/2147483647;
  try{const api=new Function('env',radioProgram)({localStorage:{getItem:k=>k==='radio'?'off':null,setItem(){}},Audio:Media,Math}),sound=new api.Radio(ctx,noiseBuffer(raw),raw.destination);sound.pick(0);sound.update(true,{});
   const stop=()=>{if(c.retune)sound.pick(1);else media[0].emit('playing');};if(c.at===0)stop();else raw.suspend(c.at).then(()=>{stop();return raw.resume();});const b=await raw.startRendering(),pcm=new Float32Array(b.length*2);for(let i=0;i<b.length;i++)for(let ch=0;ch<2;ch++)pcm[i*2+ch]=b.getChannelData(ch)[i];const bytes=new Uint8Array(pcm.buffer);let s='';for(let i=0;i<bytes.length;i+=8192)s+=String.fromCharCode(...bytes.subarray(i,i+8192));out.push({...c,logs,pcm:btoa(s)});
  }finally{Math.random=old;}
 }
 // Real AudioParam timing independent of any mocked media/gain scalar.
 const params=[];for(const at of[0,.1]){const ctx=new OfflineAudioContext(1,SR,SR),gain=ctx.createGain(),v=ctx.createConstantSource();v.offset.value=1;v.connect(gain).connect(ctx.destination);gain.gain.setValueAtTime(.15,0);v.start(0);const reads=[];const probe=()=>{reads.push(['before',gain.gain.value]);gain.gain.cancelScheduledValues(ctx.currentTime);reads.push(['after-cancel',gain.gain.value]);gain.gain.setValueAtTime(gain.gain.value,ctx.currentTime);gain.gain.linearRampToValueAtTime(0,ctx.currentTime+.25);};if(at===0)probe();else ctx.suspend(at).then(()=>{probe();return ctx.resume();});const b=await ctx.startRendering();params.push({at,reads,samples:[0,1,127,128,4416,6000,10000,12000,15000].map(frame=>({frame,value:b.getChannelData(0)[frame]}))});}
 const channelCases=[];
 for(const forceStereo of[false,true]){
  const raw=new OfflineAudioContext(2,SR*2,SR),media=[];
  class Media{constructor(){this.paused=true;this.listeners={};media.push(this);}addEventListener(k,f){this.listeners[k]=f;}play(){if(!this.started){this.started=true;this.node.start(raw.currentTime);}this.paused=false;return Promise.resolve();}pause(){this.paused=true;if(this.started&&!this.stopped){this.stopped=true;this.node.stop(raw.currentTime);}}removeAttribute(){}load(){}emit(k){this.listeners[k]?.();}}
  const ctx=new Proxy(raw,{get(o,k){if(k==='createMediaElementSource')return el=>{const stereo=el.src.includes('wave_'),buffer=raw.createBuffer(stereo?2:1,SR*2,SR);for(let ch=0;ch<buffer.numberOfChannels;ch++){const data=buffer.getChannelData(ch);for(let i=0;i<data.length;i++)data[i]=.03*Math.sin(2*Math.PI*(ch?1700:500)*i/SR);}
    const node=raw.createBufferSource();node.buffer=buffer;el.node=node;if(forceStereo){const g=raw.createGain();g.channelCountMode='explicit';g.channelCount=2;node.connect(g);return g;}return node;};const v=Reflect.get(o,k,o);return typeof v==='function'?v.bind(o):v;}});
  const api=new Function('env',radioProgram)({localStorage:{getItem:k=>k==='radio'?'off':null,setItem(){}},Audio:Media,Math}),sound=new api.Radio(ctx,raw.createBuffer(1,SR*2,SR),raw.destination);sound.pick(0);sound.update(true,{});media[0].emit('playing');raw.suspend(.3).then(()=>{sound.pick(1);media[1].emit('playing');return raw.resume();});raw.suspend(.8).then(()=>{sound.pick(-1);return raw.resume();});const b=await raw.startRendering(),pcm=new Float32Array(b.length*2);for(let i=0;i<b.length;i++)for(let ch=0;ch<2;ch++)pcm[i*2+ch]=b.getChannelData(ch)[i];let encoded='';const bytes=new Uint8Array(pcm.buffer);for(let i=0;i<bytes.length;i+=8192)encoded+=String.fromCharCode(...bytes.subarray(i,i+8192));channelCases.push({name:forceStereo?'forced-stereo':'source-layout',pcm:btoa(encoded)});
 }
 return{cases:out,params,channelCases};
 },{radioProgram:radio.program,mixerProgram:mixer.program});
for(const c of report.cases){writeFileSync(join(dir,`source-${c.name}.f32`),Buffer.from(c.pcm,'base64'));delete c.pcm;}
let channelDiff=0;const channelPcm=report.channelCases.map(c=>Buffer.from(c.pcm,'base64'));for(let i=0;i<channelPcm[0].length;i+=4)channelDiff=Math.max(channelDiff,Math.abs(channelPcm[0].readFloatLE(i)-channelPcm[1].readFloatLE(i)));for(const c of report.channelCases){writeFileSync(join(dir,`${c.name}.f32`),Buffer.from(c.pcm,'base64'));delete c.pcm;}report.channelMaxDiff=channelDiff;
writeFileSync(join(dir,'metadata.json'),JSON.stringify({browser:await browser.version(),...report},null,2));console.log(JSON.stringify({browser:await browser.version(),channelMaxDiff:channelDiff,params:report.params,reads:report.cases.map(c=>({name:c.name,reads:c.logs.filter(l=>l.kind==='read')}))},null,2));
}finally{await browser.close();}
