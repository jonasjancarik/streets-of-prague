// Actual source retained tram graphs, raw stereo first. Blank GPU-disabled
// OfflineAudioContext only: no page/server/network/device/playback/game.
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
import {chromium} from 'playwright';
import {sourceTramProgram} from './rust-source-tram-audio.mjs';
const source=sourceTramProgram(),SR=44100,hash=x=>createHash('sha256').update(x).digest('hex');
const actor=(key,extra={})=>({key,parts:[{x:10,y:0,angle:0},{x:0,y:0,angle:0},{x:-10,y:0,angle:0}],speed:0,dwell:0,halt:0,front:10,halt_ahead:100,ring:null,spotted:0,for_player:false,blocker:false,...extra});
const frame=(time,sources,extra={})=>({time,kind:'frame',dt:.1,listener:{x:0,y:0,right:null},sources,...extra});
const cases=[
 {name:'hum-standing',seconds:2,events:[frame(0,[actor(0)])]},
 {name:'moving-rate-and-acceleration',seconds:3,events:[frame(0,[actor(0,{speed:12})]),frame(.3,[actor(0,{speed:16,front:15})]),frame(.8,[actor(0,{speed:3,front:19})]),frame(1.2,[actor(0,{speed:0,front:22})])]},
 {name:'curve-squeal-rate',seconds:2,events:Array.from({length:8},(_,i)=>frame(i*.16,[actor(0,{speed:8,parts:[{x:10,y:0,angle:.7},{x:0,y:0,angle:0},{x:-10,y:0,angle:-.7}],front:10+i})]))},
 {name:'recorded-depart-arrive-joint-and-bells',seconds:16,events:[frame(0,[actor(0,{dwell:18})]),frame(.15,[actor(0,{speed:8,front:26,halt_ahead:8,ring:1,spotted:1})]),frame(.5,[actor(0,{speed:8,front:28,halt_ahead:9})]),frame(2,[actor(0,{speed:0,front:40,dwell:15})]),frame(15,[])]},
 {name:'released-reused-slot-retains-old-tail',seconds:5,events:[frame(0,[actor(0,{dwell:18})]),frame(.1,[actor(0,{speed:4,front:25})]),frame(.25,[]),frame(.3,[actor(1,{speed:6,spotted:1,parts:[{x:-30,y:2,angle:.6},{x:-40,y:2,angle:0},{x:-50,y:2,angle:0}]})],{listener:{x:0,y:0,right:{x:1,z:0}}}),frame(1.5,[])]},
 {name:'four-slots-stable-range',seconds:2,events:[frame(0,Array.from({length:5},(_,i)=>actor(i,{speed:3+i,parts:[{x:5+i*8,y:5,angle:0},{x:15+i*8,y:5,angle:0},{x:25+i*8,y:5,angle:0}]}))),frame(.5,[actor(4,{speed:10}),actor(0,{speed:12})]),frame(1,[])]},
 {name:'mute-advances-retained-raw-graph',seconds:2,events:[frame(0,[actor(0,{speed:10,ring:0})]),{time:.2,kind:'on',value:false},frame(.3,[actor(0,{speed:0,ring:7})]),{time:.6,kind:'on',value:true},frame(.6,[actor(0,{speed:3,ring:1})])]},
 {name:'hold-freezes-retained-raw-graph',seconds:2,events:[frame(0,[actor(0,{speed:10,spotted:1})]),{time:.2,kind:'hold',silence_frames:2049},frame(.4,[actor(0,{speed:3})])]},
 {name:'ordinary-epochs-preserve-raw-graph',seconds:2,events:[frame(0,[actor(0,{speed:10,spotted:1})]),{time:.2,kind:'epoch'},{time:.25,kind:'epoch'},frame(.4,[actor(0,{speed:8})])]},
 {name:'late-bank-attachment',seconds:2,attach_at:.3,events:[frame(.3,[actor(0,{speed:9})]),frame(.7,[actor(0,{speed:5})])]},
 {name:'four-separate-constructor-clock-reads',seconds:2,attach_clock_step:128,events:[frame(.03,[actor(0,{speed:9}),actor(1,{speed:3})])]},
 {name:'shared-trams-settings-anc-and-aloft',mixed:true,seconds:3,events:[frame(0,[actor(0,{speed:10})]),{time:.2,kind:'volume',value:1.6},{time:.25,kind:'anc',value:true},frame(.3,[actor(0,{speed:12})],{aloft:.6}),{time:.5,kind:'volume',value:.7},frame(.6,[actor(0,{speed:12})],{aloft:.3}),{time:1,kind:'anc',value:false},frame(1.1,[actor(0,{speed:8})])]},
 {name:'shared-duck-quiet-and-muted-tram-tails',mixed:true,seconds:3,events:[frame(0,[actor(0,{speed:10,spotted:1})]),{time:.2,kind:'duck',value:.85},frame(.5,[actor(0,{speed:8,ring:1})],{quiet:true}),frame(.8,[actor(0,{speed:8})]),{time:1,kind:'on',value:false},frame(1.1,[]),{time:1.4,kind:'on',value:true},frame(1.5,[actor(1,{speed:8})]),{time:1.8,kind:'hold',silence_frames:4097}]},
 {name:'shared-initial-anc-released-bell-tail',mixed:true,initial:{anc:true,volumes:[1,1,1,1,.8,1,1,1,1]},seconds:3,events:[frame(0,[actor(0,{speed:5,spotted:1})]),frame(.4,[]),frame(.5,[actor(1,{speed:0})]),frame(1,[])]},
];
// The actual native Voice always includes the shared mixer. Keep the raw
// kernel probes, and render source mixer references for every raw scenario too.
for(const c of cases.filter(c=>!c.mixed))cases.push({...c,name:'voice-'+c.name,mixed:true,real_voice:true});
for(const c of cases.filter(c=>c.mixed))c.real_voice=true;
const assets=Object.fromEntries(['roll','motor','squeal','bell-1','bell-2','bell-3','depart-1','depart-2','arrive'].map((name,i)=>[name,readFileSync(new URL(`public/audio/${name}.${i<3?'wav':'m4a'}`,source.root)).toString('base64')]));
const dir=resolve(process.argv[2]??'.codex-attachments/audio-tram-dsp');mkdirSync(dir,{recursive:true});
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer','--mute-audio','--disable-background-networking']});
try{
 const page=await browser.newPage();await page.route('**/*',r=>r.abort());const version=await(await browser.newBrowserCDPSession()).send('Browser.getVersion');
 const result=await page.evaluate(async({program,assets,cases})=>{
  const {TramCalls,clackBuffer,Mix}=new Function(program)(),SR=44100,out=[];
  const b64=bytes=>{let s='';for(let i=0;i<bytes.length;i+=8192)s+=String.fromCharCode(...bytes.subarray(i,i+8192));return btoa(s)};
  const decoded={};const decoder=new OfflineAudioContext(1,128,SR);for(const[name,data]of Object.entries(assets))decoded[name]=await decoder.decodeAudioData(Uint8Array.from(atob(data),c=>c.charCodeAt(0)).buffer);
  for(const c of cases){
   const raw=new OfflineAudioContext(2,Math.round(c.seconds*SR),SR);let held=false,attachReads=null;
   const ctx=new Proxy(raw,{get(o,k){if(k==='state')return held?'suspended':'running';if(k==='currentTime'&&attachReads!==null)return raw.currentTime+attachReads++*(c.attach_clock_step??0)/SR;const v=Reflect.get(o,k,o);return typeof v==='function'?v.bind(o):v;}});
   let seed=17,draws=0;const old=Math.random;Math.random=()=>{draws++;return(seed=seed*16807%2147483647)/2147483647;};
   try{
    const mix=c.mixed?new Mix(ctx,c.initial):null,clack=clackBuffer(ctx),s=new TramCalls(ctx,decoded,clack,mix?.buses.trams??raw.destination),identities=new Map(),events=[];s.on=c.initial?.on??true;
    const attach=()=>{const before=draws;attachReads=0;s.attach();const reads=attachReads;attachReads=null;events.push({kind:'attach',frame:Math.round(raw.currentTime*SR),draws:draws-before,reads,clock_step:c.attach_clock_step??0});};
    const update=e=>{const before=draws;if(e.kind==='frame'){
      const trams=e.sources.map(a=>{let v=identities.get(a.key);if(!v){v={key:a.key};identities.set(a.key,v);}Object.assign(v,{parts:a.parts.map(p=>({x:p.x,y:p.y,ang:p.angle})),speed:a.speed,dwell:a.dwell,halt:a.halt,s:0,ring:a.ring??undefined,spotted:a.spotted,forPlayer:a.for_player,blocker:a.blocker?{}:null,line:{halts:a.halt_ahead===null?[]:{[a.halt]:{s:0}},path:{wrap(){return a.front;},ahead(){return a.halt_ahead;}}}});return v;});if(!held&&s.on){mix?.quietAt(e.quiet??false);mix?.tramsAt(e.aloft??0);}s.update(e.dt,{x:e.listener.x,y:e.listener.y,right:e.listener.right,trams});
     }else if(e.kind==='on'){if(mix)mix.toggle();s.on=e.value;}
     else if(e.kind==='volume')mix.setVolume('trams',e.value);
     else if(e.kind==='anc')mix.setAnc(e.value);
     else if(e.kind==='duck')mix.duckAt(e.value);
     else if(e.kind==='hold'){held=true;s.update(.1,{x:0,y:0,trams:[]});held=false;}
     events.push({...e,frame:Math.round(raw.currentTime*SR),draws:draws-before});};
    const schedule=[{time:c.attach_at??0,kind:'attach'},...c.events].sort((a,b)=>a.time-b.time);let i=0;
    while(i<schedule.length&&schedule[i].time===0){const e=schedule[i++];if(e.kind==='attach')attach();else update(e);}
    const next=async()=>{while(i<schedule.length){const time=schedule[i].time;await raw.suspend(time);while(i<schedule.length&&schedule[i].time===time){const e=schedule[i++];if(e.kind==='attach')attach();else update(e);}await raw.resume();}};
    const pending=next(),buffer=await raw.startRendering();await pending;
    const pcm=new Float32Array(buffer.length*2);for(let f=0;f<buffer.length;f++)for(let ch=0;ch<2;ch++)pcm[f*2+ch]=buffer.getChannelData(ch)[f];
    const indices=[0,1,2,127,128,129,255,256,...events.flatMap(e=>[e.frame-1,e.frame,e.frame+1,e.frame+128]),...Array.from({length:600},(_,i)=>Math.floor(i*buffer.length/600)),buffer.length-1].filter(i=>i>=0&&i<buffer.length);
    out.push({...c,events,clack_draws:6615,length:buffer.length,draws,samples:[...new Set(indices)].sort((a,b)=>a-b).map(frame=>({frame,output:[pcm[frame*2],pcm[frame*2+1]]})),pcm:b64(new Uint8Array(pcm.buffer))});
   }finally{Math.random=old;}
  }return out;
 },{program:source.program,assets,cases});
 const boundaries=await page.evaluate(async()=>{const out=[];for(const loop of[false,true])for(const rate of[.9,1.1,.95]){const ctx=new OfflineAudioContext(1,32,44100),buffer=ctx.createBuffer(1,10,44100),input=buffer.getChannelData(0);input[0]=1;input[9]=.3;const node=ctx.createBufferSource();node.buffer=buffer;node.loop=loop;node.playbackRate.value=rate;node.connect(ctx.destination);node.start(0);const rendered=await ctx.startRendering();out.push({loop,rate,input:Array.from(input),output:Array.from(rendered.getChannelData(0))});}return out;});
 const metadata=[];for(const c of result){const{pcm,...entry}=c,bytes=Buffer.from(pcm,'base64');writeFileSync(join(dir,`source-${c.name}.f32`),bytes);metadata.push({...entry,pcm_sha256:hash(bytes)});}
 const report={source:'Actual TramVoice source graph through real decoded recordings and recorded path outcomes; raw stereo plus actual shared Trams bus/ANC/duck/master/compressor; no host/live transit claim',version,source_sha256:hash(source.source),boundaries,cases:metadata};writeFileSync(join(dir,'metadata.json'),JSON.stringify(report));writeFileSync(new URL('rust/tests/fixtures/tram-dsp-audio.json',source.root),JSON.stringify(report)+'\n');console.log(`Exported ${metadata.length} source raw/shared tram graphs and actual controller events`);
}finally{await browser.close();}
