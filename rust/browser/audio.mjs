// Web Audio adapter only. Rust owns every event, rule, recipe and DSP: the
// Source engine/drivetrain/tyre/crash, WeatherSound, passing traffic and
// traffic horn/bell (toot) and player Horn graphs (the same native files) rendered into blocks, the city Ambience targets, inputs and start
// offsets, the stored Settings > Sound values. This file decodes the actual
// Source recordings, builds the Source Sound.start output graph (nine bus
// gains from the stored mix, ANC shelf on the noisy buses, the shared duck on
// the ducked ones, 0.8 master, -14 dB 4:1 compressor), plays Rust-rendered
// PCM blocks and one-shot recipes, runs the seven recorded ambience loops
// through a lowpass and a gain into the city bus (Source Ambience) and moves
// those params to the targets Rust queued. Hold suspends the context, as
// Source sound.hold does; mute only lowers the master. The car radio's media
// adapter (radio.mjs) plays the Rust radio owner's streams on this same
// context into the radio bus.
import {BrowserRadio} from './radio.mjs';
const RATE=44100,LEAD=.08,MAX_BLOCKS=6,IN_FLIGHT=8,POOL=8,VOICES=8;
// Planar Rust block channels (foreground_audio::CHANNELS); exact layout below.
const CHANNELS=10;
const BUSES=['engine','tyres','traffic','horns','trams','city','weather','radio','bangs'];
// Source audio.ts NOISY (ANC shelf and cut) and DUCKED (shared crash duck).
const NOISY=new Set(['engine','tyres','traffic','trams','city','weather']),DUCKED=new Set([...NOISY,'radio']);
const ANC_CUT=.5,ANC_SHELF=-22;
// Actual Source crash recordings (public/audio); bump-door is the door clip.
const CRASH=['crash-car-1','crash-car-2','crash-car-3','crash-mid','crash-heavy','crash-metal','crash-plastic','bump-1','bump-2','bump-3','body-1','body-2'];
// Source AMBIENCE recordings in Source (and Rust NAMES) order.
const AMBIENCE=['crowd','crowd2','traffic','night','blackbird','garden','morning'];
const LIMIT={door:{encoded:2*1024*1024,seconds:8},feet:{encoded:2*1024*1024,seconds:8},crash:{encoded:256*1024,seconds:4},
 // Native ambience bank caps: 4 MiB per clip, 16 MiB encoded, 90 s, 128 MiB PCM.
 ambience:{encoded:4*1024*1024,total:16*1024*1024,seconds:90,pcm:128*1024*1024},
 // Native footfall loader caps.
 density:{meta:16*1024,png:8*1024*1024,cells:4194304}};
export class BrowserAudio {
 constructor(button,{data=null,sourceDensity=false,radio={}}={}){this.button=button;this.radio=new BrowserRadio(radio);this.data=data;this.sourceDensity=sourceDensity;this.on=true;this.playing=true;this.voices=new Set();this.blocks=new Set();this.pool=[];this.played=0;this.dropped=0;this.generation=0;this.error=null;
  this.volumes=Object.fromEntries(BUSES.map(b=>[b,1]));this.anc=false;this.door=null;this.feet=null;this.loading=null;this.layout=null;this.prepare=null;this.until=0;
  this.recordings=[];this.crash={queued:[],attached:[],refused:{},loading:false,started:false};
  // Recorded loops survive a recreated context; their nodes do not.
  this.world={buffers:[],loading:false,error:null,encoded:0,pcm:0,loops:[],generation:0,offsets:null,refused:null,applied:0,sequence:0,detach:false,
   density:{pending:null,loading:false,admitted:false,error:null}};
  this.context={suspends:0,resumes:0,suspending:false,resuming:false};
  this.stats={blocks:0,underruns:0,held:0,renderMs:0,renderMax:0,renders:0,created:0,tyreBlocks:0,tyrePeak:0,weatherBlocks:0,weatherPeak:0,trafficBlocks:0,trafficPeak:0,hornBlocks:0,hornPeak:0};this.paint();}
 paint(){this.button.textContent=this.on?'Sound on · M':'Sound off · M';this.button.setAttribute('aria-pressed',String(this.on));}
 // Source Sound.level: the stored volume, halved on a noisy bus with ANC.
 level(b){return this.volumes[b]*(this.anc&&NOISY.has(b)?ANC_CUT:1);}
 // Stored Source `sound`, `mix` and `anc` from the shared Rust preferences,
 // applied as Source does: setVolume moves only that bus (0.05 s), setAnc
 // moves the noisy buses and their shelves (0.4 s), toggle the master.
 configure(p){if(!p)return;
  const volumes=Object.fromEntries(BUSES.map(b=>[b,Number.isFinite(p.volumes?.[b])?Math.min(2,Math.max(0,p.volumes[b])):this.volumes[b]]));
  const anc=!!p.anc,changed=BUSES.filter(b=>volumes[b]!==this.volumes[b]),ancChanged=anc!==this.anc;
  this.volumes=volumes;this.anc=anc;
  if(this.bus){const t=this.ctx.currentTime;
   for(const b of changed)this.bus[b].gain.setTargetAtTime(this.level(b),t,.05);
   if(ancChanged)for(const b of NOISY){this.bus[b].gain.setTargetAtTime(this.level(b),t,.4);this.shelf[b].gain.setTargetAtTime(anc?ANC_SHELF:0,t,.4);}}
  if(!!p.on!==this.on)this.setOn(!!p.on);}
 setOn(on){this.on=!!on;this.paint();this.gate();if(this.on)this.resume();}
 toggle(){this.setOn(!this.on);}
 running(){return this.ctx?.state==='running'&&this.playing;}
 // `playing` false is Source sound.hold(true): pause, hidden page, graphics
 // or restore holds. The context is suspended, so the loops, the weather and
 // the engine freeze with the Rust audio clock; it resumes when play goes on
 // with sound on. Mute keeps the context (and clock) running at master 0.
 gate(playing=this.playing){this.playing=playing;
  if(this.master&&this.audible!==this.on){this.master.gain.setTargetAtTime(this.on?.8:0,this.ctx.currentTime,.05);this.audible=this.on;}
  if(!(this.on&&playing)&&this.voices.size)this.stop();
  if(!(this.on&&playing))this.radio.hold();
  if(this.ctx&&this.ctx.state!=='closed'){
   if(!playing&&this.ctx.state==='running'&&!this.context.suspending){this.context.suspending=true;this.context.suspends++;this.ctx.suspend().catch(()=>{}).finally(()=>{this.context.suspending=false;});}
   else if(playing)this.resume();
  }
  if(!this.running())this.hold();}
 // Source resume: only while sound is on and play is not held.
 resume(){const ctx=this.ctx;if(!ctx||ctx.state==='running'||ctx.state==='closed'||!this.on||!this.playing||this.context.resuming)return;
  this.context.resuming=true;this.context.resumes++;ctx.resume().catch(()=>{}).finally(()=>{this.context.resuming=false;});}
 stop(){for(const v of [...this.voices]){try{v.source.stop();}catch{}v.release();}}
 hold(){if(this.blocks.size)this.stats.held++;for(const b of [...this.blocks]){try{b.source.stop();}catch{}b.release();}this.until=0;}
 graph(ctx){
  this.master=ctx.createGain();this.master.gain.value=this.on?.8:0;this.audible=this.on;const comp=ctx.createDynamicsCompressor();comp.threshold.value=-14;comp.ratio.value=4;
  this.master.connect(comp).connect(ctx.destination);
  this.duck=ctx.createGain();this.duck.gain.value=1;this.duck.connect(this.master);
  this.bus={};this.shelf={};
  for(const b of BUSES){const g=ctx.createGain(),to=DUCKED.has(b)?this.duck:this.master;g.gain.value=this.level(b);this.bus[b]=g;
   if(NOISY.has(b)){const s=ctx.createBiquadFilter();s.type='lowshelf';s.frequency.value=500;s.Q.value=.7;s.gain.value=this.anc?ANC_SHELF:0;this.shelf[b]=s;g.connect(s).connect(to);}else g.connect(to);}
  // Planar Rust block: engine, tyres, crash L, crash R, duck-1 (audio-rate),
  // weather, then Source passing traffic L and R (each car already panned by
  // Rust, as Source PassingVoice's StereoPanner into the traffic bus), then
  // Source traffic horns/bicycle bells L and R (each toot panned by Rust, as
  // Source toot's StereoPanner into the horns bus: no ANC shelf, no duck),
  // with your own mono Horn/bell added equally to both by Rust.
  this.splitter=ctx.createChannelSplitter(CHANNELS);const crash=ctx.createChannelMerger(2),traffic=ctx.createChannelMerger(2),horns=ctx.createChannelMerger(2);
  this.splitter.connect(this.bus.engine,0);this.splitter.connect(this.bus.tyres,1);
  this.splitter.connect(crash,2,0);this.splitter.connect(crash,3,1);crash.connect(this.bus.bangs);
  this.splitter.connect(this.duck.gain,4);this.splitter.connect(this.bus.weather,5);
  this.splitter.connect(traffic,6,0);this.splitter.connect(traffic,7,1);traffic.connect(this.bus.traffic);
  this.splitter.connect(horns,8,0);this.splitter.connect(horns,9,1);horns.connect(this.bus.horns);
  this.gate();}
 // Source start: the first trusted key press, click or tap creates the
 // context (also with sound off, at master 0) and resumes it if play runs.
 async activate(event){
  if(!event?.isTrusted)return;
  // Inside the trusted event: a radio stream the autoplay policy refused.
  this.radio.gesture();
  try{
   if(this.ctx?.state==='closed')this.dispose();
   if(!this.ctx){
    // The shared Source graphs run at the native 44.1 kHz audio clock.
    const ctx=new AudioContext({latencyHint:'interactive',sampleRate:RATE});
    if(!(ctx.sampleRate>0)){void ctx.close();this.error='no audio device (sample rate 0); the next key press tries again';return;}
    this.ctx=ctx;this.generation++;this.layout=null;this.prepare=null;this.until=0;this.pool=[];this.graph(ctx);
   }
   // Resume while the trusted event is still on the stack, before any fetch.
   const ctx=this.ctx,resumed=this.on&&this.playing&&ctx.state!=='running'?ctx.resume():null;
   if(!(this.door&&this.feet)&&!this.loading)this.loading=this.load(ctx,this.generation).finally(()=>{this.loading=null;});
   if(this.data&&!this.world.loading&&this.world.buffers.length<AMBIENCE.length&&!this.world.error)void this.loadWorld(ctx);
   if(this.data&&!this.sourceDensity&&!this.world.density.admitted&&!this.world.density.pending&&!this.world.density.loading&&!this.world.density.error)void this.loadDensity();
   if(resumed)await resumed;this.error=null;
   if(!this.playing)this.gate(false);
  }catch(error){this.error=String(error);}
 }
 async fetchBounded(url,limit){
  const response=await fetch(url);if(!response.ok)throw Error(url+' HTTP '+response.status);
  if(Number(response.headers.get('content-length'))>limit)throw Error(url+' exceeds input budget');
  const bytes=await response.arrayBuffer();if(bytes.byteLength>limit)throw Error(url+' exceeds input budget');
  return bytes;}
 async decode(ctx,url,limit,channels){
  const buffer=await ctx.decodeAudioData(await this.fetchBounded(url,limit.encoded));
  if(!(buffer.duration>0&&buffer.duration<=limit.seconds&&buffer.numberOfChannels<=channels&&buffer.length*buffer.numberOfChannels*4<=8*1024*1024))throw Error(url+' exceeds decoded budget');
  return buffer;}
 async load(ctx,generation){
  for(const [key,url] of [['door','/audio/bump-door.m4a'],['feet','/audio/footfalls.wav']]){
   if(this[key])continue;
   try{const buffer=await this.decode(ctx,url,LIMIT[key],2);if(generation!==this.generation||ctx!==this.ctx||ctx.state==='closed')return;this[key]=buffer;
    if(key==='door')this.crash.queued.push({name:'bump-door',buffer});}
   catch(error){if(generation===this.generation)this.error=String(error);}
  }
 }
 // Source Ambience recordings, one at a time (bounded peak), all or none:
 // 44.1 kHz stereo, within the native bank caps. Rust admits their exact
 // qualified lengths and draws their start offsets.
 async loadWorld(ctx){
  const w=this.world;w.loading=true;
  try{for(let i=w.buffers.length;i<AMBIENCE.length;i++){
   const url=`/audio/amb-${AMBIENCE[i]}.m4a`,bytes=await this.fetchBounded(url,LIMIT.ambience.encoded);
   if(w.encoded+bytes.byteLength>LIMIT.ambience.total)throw Error('ambience recordings exceed 16 MiB encoded');
   w.encoded+=bytes.byteLength;
   const buffer=await ctx.decodeAudioData(bytes);
   if(!(buffer.sampleRate===RATE&&buffer.numberOfChannels===2&&buffer.duration<=LIMIT.ambience.seconds))throw Error(url+' is not the qualified 44.1 kHz stereo recording');
   if(w.pcm+buffer.length*8>LIMIT.ambience.pcm)throw Error('ambience recordings exceed 128 MiB decoded');
   w.pcm+=buffer.length*8;w.buffers.push(buffer);
  }}catch(error){w.error=String(error);w.buffers=[];w.pcm=0;w.encoded=0;}finally{w.loading=false;}
 }
 // Source loadFootfall: footfall.json and footfall.png from the Source world's
 // data; the browser decodes the PNG unscaled and uncorrected, and Rust
 // qualifies the encoded profile and reads the red channel.
 async loadDensity(){
  const d=this.world.density;d.loading=true;
  try{
   const meta=new Uint8Array(await this.fetchBounded(`${this.data}/footfall.json`,LIMIT.density.meta));
   const png=new Uint8Array(await this.fetchBounded(`${this.data}/footfall.png`,LIMIT.density.png));
   const image=await createImageBitmap(new Blob([png],{type:'image/png'}),{premultiplyAlpha:'none',colorSpaceConversion:'none'});
   try{
    if(!(image.width*image.height>0&&image.width*image.height<=LIMIT.density.cells))throw Error('footfall raster exceeds 4194304 cells');
    const canvas=new OffscreenCanvas(image.width,image.height),c=canvas.getContext('2d',{willReadFrequently:true});
    c.drawImage(image,0,0);d.pending={meta,png,rgba:new Uint8Array(c.getImageData(0,0,image.width,image.height).data.buffer)};
   }finally{image.close();}
  }catch(error){d.error=String(error);}finally{d.loading=false;}
 }
 // Crash recordings only after Rust prepared (and paid for) their slots.
 async loadCrash(ctx,generation){
  if(this.crash.loading||this.crash.started)return;this.crash.loading=this.crash.started=true;
  try{for(const name of CRASH){
   if(this.crash.attached.includes(name))continue; // Rust retains its PCM across contexts
   try{const buffer=await this.decode(ctx,`/audio/${name}.m4a`,LIMIT.crash,1);if(generation!==this.generation||ctx!==this.ctx)return;this.crash.queued.push({name,buffer});}
   catch(error){this.crash.refused[name]=String(error);}
  }}finally{this.crash.loading=false;}
 }
 // Host frame path (never during a held Rust borrow): prepare once per
 // context, hand decoded recordings and the density to Rust, start the
 // ambience loops, apply the latest Rust targets, then keep the block lead.
 service(game,dt=0){
  const w=this.world;
  this.radio.flush(game);
  if(this.sourceDensity)w.density.admitted=game.source_density_ready();
  if(w.detach){w.detach=false;game.audio_ambience_detach();}
  if(!this.ctx||this.ctx.state==='closed')return;
  if(!this.prepare){
   if(this.ctx.sampleRate!==RATE){this.prepare={error:`context runs at ${this.ctx.sampleRate} Hz; the Source audio graphs need ${RATE} Hz`};return;}
   try{this.layout=JSON.parse(game.audio_prepare(this.ctx.sampleRate));
    if(this.layout.channels!==CHANNELS){const got=this.layout.channels;this.layout=null;throw Error(`Rust renders ${got} block channels; the page routes ${CHANNELS}`);}
    this.prepare={ok:true};void this.loadCrash(this.ctx,this.generation);}
   catch(error){this.prepare={error:String(error)};}
  }
  if(!this.prepare.ok)return;
  while(this.crash.queued.length){const r=this.crash.queued.shift();
   if(this.crash.attached.includes(r.name))continue;
   try{game.audio_recording(r.name,r.buffer.getChannelData(0));this.crash.attached.push(r.name);}catch(error){this.crash.refused[r.name]=String(error);}}
  if(w.density.pending){const p=w.density.pending;w.density.pending=null;
   try{game.audio_density(p.meta,p.png,p.rgba);w.density.admitted=true;}catch(error){w.density.error=String(error);}}
  if(w.buffers.length===AMBIENCE.length&&w.generation!==this.generation&&!w.refused)this.startLoops(game);
  if(w.loops.length)this.applyTargets(game);
  this.radio.service(game,this,dt,this.running());
  if(this.ctx.state==='running')this.pump(n=>game.audio_render(n));
 }
 // Source Ambience constructor: each loop through a 20 kHz lowpass (Q 0.7)
 // and a silent gain into the city bus, started at the Rust-drawn offset.
 startLoops(game){
  const ctx=this.ctx,w=this.world;
  let offsets;try{offsets=game.audio_ambience_attach(this.generation,new Uint32Array(w.buffers.map(b=>b.length)));}
  catch(error){w.refused=String(error);return;}
  w.generation=this.generation;w.offsets=Array.from(offsets);w.sequence=0;
  w.loops=w.buffers.map((buffer,i)=>{
   const source=ctx.createBufferSource(),lp=ctx.createBiquadFilter(),gain=ctx.createGain();
   source.buffer=buffer;source.loop=true;lp.type='lowpass';lp.frequency.value=20000;lp.Q.value=.7;gain.gain.value=0;
   source.connect(lp).connect(gain).connect(this.bus.city);source.start(ctx.currentTime,w.offsets[i]);return {source,lp,gain};});
 }
 // Source Ambience.update: gains over 2 s, muffles over 1 s, from now.
 applyTargets(game){
  const w=this.world,t=game.audio_ambience();if(!(t[0]>w.sequence))return;
  w.sequence=t[0];w.applied++;const now=this.ctx.currentTime;
  for(let i=0;i<w.loops.length;i++){w.loops[i].gain.gain.setTargetAtTime(t[1+i],now,2);w.loops[i].lp.frequency.setTargetAtTime(t[8+i],now,1);}
 }
 pump(render){
  if(!this.running()||!this.layout)return;
  const ctx=this.ctx,now=ctx.currentTime,{block,channels}=this.layout;
  if(this.until<now+.005){if(this.until>0)this.stats.underruns++;this.until=now+.02;}
  for(let n=0;n<MAX_BLOCKS&&this.until<now+LEAD&&this.blocks.size<IN_FLIGHT;n++){
   const t0=performance.now(),view=render(block),ms=performance.now()-t0;
   this.stats.renders++;this.stats.renderMs+=ms;this.stats.renderMax=Math.max(this.stats.renderMax,ms);
   let buffer=this.pool.pop();if(!buffer){buffer=ctx.createBuffer(channels,block,RATE);this.stats.created++;}
   for(let c=0;c<channels;c++)buffer.copyToChannel(view.subarray(c*block,(c+1)*block),c);
   // Observer only: Source squeal PCM on the tyre channel (1), weather PCM (5),
   // passing traffic PCM (6, 7) and traffic horn/bell PCM (8, 9).
   let tyre=0,weather=0,traffic=0,horn=0;for(let i=block;i<2*block;i++)tyre=Math.max(tyre,Math.abs(view[i]));for(let i=5*block;i<6*block;i++)weather=Math.max(weather,Math.abs(view[i]));
   for(let i=6*block;i<8*block;i++)traffic=Math.max(traffic,Math.abs(view[i]));for(let i=8*block;i<10*block;i++)horn=Math.max(horn,Math.abs(view[i]));
   if(tyre>0)this.stats.tyreBlocks++;this.stats.tyrePeak=Math.max(this.stats.tyrePeak,tyre);if(weather>0)this.stats.weatherBlocks++;this.stats.weatherPeak=Math.max(this.stats.weatherPeak,weather);
   if(traffic>0)this.stats.trafficBlocks++;this.stats.trafficPeak=Math.max(this.stats.trafficPeak,traffic);if(horn>0)this.stats.hornBlocks++;this.stats.hornPeak=Math.max(this.stats.hornPeak,horn);
   const source=ctx.createBufferSource();source.buffer=buffer;source.connect(this.splitter);
   let released=false;const item={source,release:()=>{if(released)return;released=true;source.disconnect();this.blocks.delete(item);if(this.pool.length<POOL&&ctx===this.ctx)this.pool.push(buffer);}};
   this.blocks.add(item);source.onended=item.release;
   try{source.start(this.until);}catch(error){item.release();throw error;}
   this.until+=block/RATE;this.stats.blocks++;
  }
 }
 // Source radio controls (R, the HUD): only once the radio owner exists.
 radioCommand(game,kind,value=0){
  if(!this.ctx||!this.radio.page||this.radio.page!==this.generation)return null;
  const r=JSON.parse(game.radio_command(kind,value,this.ctx.currentTime));this.radio.apply(r.e);return r;}
 // The host's output readiness for Rust (Settings > Sound status line).
 output(){if(this.error&&!this.ctx||this.prepare?.error)return 3;if(!this.ctx)return 1;return this.prepare?.ok?0:2;}
 state(){return {running:this.running(),on:this.on,door:this.door?.duration||0,feet:this.feet?.duration||0,output:this.output()};}
 consume(recipes){
  if(!Array.isArray(recipes)||recipes.length>8)throw Error('Unbounded audio batch');
  if(!this.on||!this.playing||this.ctx?.state!=='running')return;
  for(const r of recipes){
   const door=r.sample==='door',buffer=door?this.door:r.sample==='feet'?this.feet:null;
   if(!buffer)continue;
   if(this.voices.size>=VOICES){this.dropped++;continue;}
   const common=[r.offset,r.duration,r.rate,r.gain].every(Number.isFinite)&&r.offset>=0&&r.duration>0&&r.offset+r.duration<=buffer.duration+1e-6&&r.rate>=.8&&r.rate<=1.2&&r.gain>=0&&r.gain<=1;
   if(!common||door&&!([r.pan,r.lowpass,r.q_db].every(Number.isFinite)&&Math.abs(r.pan)<=1))throw Error('Invalid shared audio recipe');
   const ctx=this.ctx,source=ctx.createBufferSource(),gain=ctx.createGain(),nodes=[source,gain];
   source.buffer=buffer;source.playbackRate.value=r.rate;gain.gain.value=r.gain;source.connect(gain);
   if(door){const filter=ctx.createBiquadFilter(),pan=ctx.createStereoPanner();filter.type='lowpass';filter.frequency.value=r.lowpass;filter.Q.value=r.q_db;pan.pan.value=r.pan;gain.connect(filter).connect(pan).connect(this.bus.bangs);nodes.push(filter,pan);}
   else gain.connect(this.bus.city); // Source mono upmix, city bus (ANC + duck)
   let released=false;const voice={source,release:()=>{if(released)return;released=true;for(const n of nodes)n.disconnect();this.voices.delete(voice);}};
   this.voices.add(voice);source.onended=voice.release;
   try{source.start(ctx.currentTime,r.offset,r.duration);this.played++;}catch(error){voice.release();throw error;}
  }
 }
 status(){const decoded=b=>b?b.length*b.numberOfChannels*4:0,w=this.world;
  return {on:this.on,playing:this.playing,state:this.ctx?.state||'uninitialized',rate:this.ctx?.sampleRate||0,ready:!!this.door,duration:this.door?.duration||0,
   feet_ready:!!this.feet,feet_duration:this.feet?.duration||0,decoded_bytes:decoded(this.door)+decoded(this.feet),voices:this.voices.size,capacity:VOICES,played:this.played,dropped:this.dropped,
   output:['ready','awaiting_gesture','loading','error'][this.output()],context:{generation:this.generation,suspends:this.context.suspends,resumes:this.context.resumes,time:this.ctx?.currentTime??null},
   foreground:{prepare:this.prepare,layout:this.layout,blocks_in_flight:this.blocks.size,pool:this.pool.length,lead:LEAD,scheduled_ahead:this.ctx&&this.until?Math.max(0,this.until-this.ctx.currentTime):0,...this.stats,renderAvgMs:this.stats.renders?this.stats.renderMs/this.stats.renders:0},
   crash:{attached:[...this.crash.attached],refused:{...this.crash.refused},pending:this.crash.queued.length,loading:this.crash.loading},
   world:{data:this.data,recordings:w.buffers.length,frames:w.buffers.map(b=>b.length),encoded_bytes:w.encoded,decoded_bytes:w.pcm,loading:w.loading,error:w.error,refused:w.refused,
    generation:w.generation,offsets:w.offsets,loops:w.loops.length,sequence:w.sequence,applied:w.applied,
    gains:w.loops.map(l=>l.gain.gain.value),cutoffs:w.loops.map(l=>l.lp.frequency.value),
    density:{loading:w.density.loading,admitted:w.density.admitted,pending:!!w.density.pending,error:w.density.error,provider:this.sourceDensity?'source_job':'audio_load'}},
   radio:this.radio.status(),
   mix:{volumes:{...this.volumes},anc:this.anc,levels:this.bus?Object.fromEntries(BUSES.map(b=>[b,this.bus[b].gain.value])):null,
    shelves:this.shelf?Object.fromEntries([...NOISY].map(b=>[b,this.shelf[b].gain.value])):null,master:this.master?.gain.value??null},error:this.error};}
 dispose(){this.radio.dispose();this.generation++;this.stop();this.hold();const ctx=this.ctx,w=this.world;
  for(const l of w.loops){try{l.source.stop();}catch{}l.source.disconnect();l.lp.disconnect();l.gain.disconnect();}
  if(w.loops.length)w.detach=true;w.loops=[];w.generation=0;w.offsets=null;w.refused=null;
  this.ctx=null;this.bus=null;this.shelf=null;this.master=null;this.duck=null;this.splitter=null;this.pool=[];this.layout=null;this.prepare=null;
  this.crash.queued=this.crash.queued.filter(r=>r.name==='bump-door');this.crash.started=false;if(ctx)void ctx.close();}
}
