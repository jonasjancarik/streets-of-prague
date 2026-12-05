// Web Audio adapter only. Rust owns every event, rule, recipe and the Source
// engine/drivetrain/tyre/crash DSP (the same native files); this file decodes
// the actual Source recordings, builds the Source Sound.start output graph
// (bus gains from the stored mix, ANC shelf, shared duck, 0.8 master, -14 dB
// 4:1 compressor) and plays Rust-rendered PCM blocks and one-shot recipes.
const RATE=44100,LEAD=.08,MAX_BLOCKS=6,IN_FLIGHT=8,POOL=8,VOICES=8;
const BUSES=['engine','tyres','traffic','horns','trams','city','weather','radio','bangs'];
// Buses this adapter feeds; noisy ones pass the ANC shelf and the shared duck.
const FED=['engine','tyres','city','bangs'],NOISY=new Set(['engine','tyres','city']);
// Actual Source crash recordings (public/audio); bump-door is the door clip.
const CRASH=['crash-car-1','crash-car-2','crash-car-3','crash-mid','crash-heavy','crash-metal','crash-plastic','bump-1','bump-2','bump-3','body-1','body-2'];
const LIMIT={door:{encoded:2*1024*1024,seconds:8},feet:{encoded:2*1024*1024,seconds:8},crash:{encoded:256*1024,seconds:4}};
export class BrowserAudio {
 constructor(button){this.button=button;this.on=true;this.playing=true;this.voices=new Set();this.blocks=new Set();this.pool=[];this.played=0;this.dropped=0;this.generation=0;this.error=null;
  this.volumes=Object.fromEntries(BUSES.map(b=>[b,1]));this.anc=false;this.door=null;this.feet=null;this.loading=null;this.layout=null;this.prepare=null;this.until=0;
  this.recordings=[];this.crash={queued:[],attached:[],refused:{},loading:false,started:false};
  this.stats={blocks:0,underruns:0,held:0,renderMs:0,renderMax:0,renders:0,created:0,tyreBlocks:0,tyrePeak:0};this.paint();}
 paint(){this.button.textContent=this.on?'Sound on · M':'Sound off · M';this.button.setAttribute('aria-pressed',String(this.on));}
 // Stored Source `sound`, `mix` and `anc` from the shared Rust preferences.
 configure(p){if(!p)return;this.on=!!p.on;for(const b of BUSES)if(Number.isFinite(p.volumes?.[b]))this.volumes[b]=Math.min(2,Math.max(0,p.volumes[b]));this.anc=!!p.anc;this.paint();this.mix();this.gate();}
 setOn(on){this.on=!!on;this.paint();this.gate();}
 toggle(){this.setOn(!this.on);}
 running(){return this.ctx?.state==='running'&&this.playing;}
 gate(playing=this.playing){this.playing=playing;const audible=this.on&&playing;
  if(this.master&&this.audible!==audible){this.master.gain.setTargetAtTime(audible?.8:0,this.ctx.currentTime,.05);this.audible=audible;}
  if(!audible&&this.voices.size)this.stop();
  // Hold (pause, hidden, graphics/restore, suspended context) freezes the Rust
  // audio clock: no block is rendered and scheduled ones stop. Mute does not.
  if(!this.running())this.hold();}
 stop(){for(const v of [...this.voices]){try{v.source.stop();}catch{}v.release();}}
 hold(){if(this.blocks.size)this.stats.held++;for(const b of [...this.blocks]){try{b.source.stop();}catch{}b.release();}this.until=0;}
 mix(){if(!this.bus)return;const t=this.ctx.currentTime;
  for(const b of FED){this.bus[b].gain.setTargetAtTime(this.volumes[b]*(this.anc&&NOISY.has(b)?.5:1),t,.05);if(this.shelf[b])this.shelf[b].gain.setTargetAtTime(this.anc?-22:0,t,.4);}}
 graph(ctx){
  this.master=ctx.createGain();this.audible=undefined;const comp=ctx.createDynamicsCompressor();comp.threshold.value=-14;comp.ratio.value=4;
  this.master.connect(comp).connect(ctx.destination);
  this.duck=ctx.createGain();this.duck.gain.value=1;this.duck.connect(this.master);
  this.bus={};this.shelf={};
  for(const b of FED){const g=ctx.createGain();g.gain.value=this.volumes[b]*(this.anc&&NOISY.has(b)?.5:1);this.bus[b]=g;
   if(NOISY.has(b)){const s=ctx.createBiquadFilter();s.type='lowshelf';s.frequency.value=500;s.gain.value=this.anc?-22:0;this.shelf[b]=s;g.connect(s).connect(this.duck);}else g.connect(this.master);}
  // Planar Rust block: engine, tyres, crash L, crash R, duck-1 (audio-rate).
  this.splitter=ctx.createChannelSplitter(5);const crash=ctx.createChannelMerger(2);
  this.splitter.connect(this.bus.engine,0);this.splitter.connect(this.bus.tyres,1);
  this.splitter.connect(crash,2,0);this.splitter.connect(crash,3,1);crash.connect(this.bus.bangs);
  this.splitter.connect(this.duck.gain,4);
  this.gate();}
 async activate(event){
  if(!event.isTrusted||!this.on)return;
  try{
   if(this.ctx?.state==='closed')this.dispose();
   if(!this.ctx){
    // The shared Source graph runs at the native 44.1 kHz audio clock.
    const ctx=new AudioContext({latencyHint:'interactive',sampleRate:RATE});
    if(!(ctx.sampleRate>0)){void ctx.close();return;}
    this.ctx=ctx;this.generation++;this.layout=null;this.prepare=null;this.until=0;this.pool=[];this.graph(ctx);
   }
   // Resume while the trusted event is still on the stack, before any fetch.
   const resumed=this.ctx.resume();
   if(!(this.door&&this.feet)&&!this.loading)this.loading=this.load(this.ctx,this.generation).finally(()=>{this.loading=null;});
   await resumed;this.error=null;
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
 // context, hand decoded recordings to Rust, then keep the block lead.
 service(game){
  if(!this.ctx||this.ctx.state!=='running')return;
  if(!this.prepare){
   if(this.ctx.sampleRate!==RATE){this.prepare={error:`context runs at ${this.ctx.sampleRate} Hz; Source foreground graph needs ${RATE} Hz`};return;}
   try{this.layout=JSON.parse(game.audio_prepare(this.ctx.sampleRate));this.prepare={ok:true};void this.loadCrash(this.ctx,this.generation);}
   catch(error){this.prepare={error:String(error)};}
  }
  if(!this.prepare.ok)return;
  while(this.crash.queued.length){const r=this.crash.queued.shift();
   if(this.crash.attached.includes(r.name))continue;
   try{game.audio_recording(r.name,r.buffer.getChannelData(0));this.crash.attached.push(r.name);}catch(error){this.crash.refused[r.name]=String(error);}}
  this.pump(n=>game.audio_render(n));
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
   // Observer only: Source squeal PCM delivered on the tyre channel (1).
   let tyre=0;for(let i=block;i<2*block;i++)tyre=Math.max(tyre,Math.abs(view[i]));if(tyre>0)this.stats.tyreBlocks++;this.stats.tyrePeak=Math.max(this.stats.tyrePeak,tyre);
   const source=ctx.createBufferSource();source.buffer=buffer;source.connect(this.splitter);
   let released=false;const item={source,release:()=>{if(released)return;released=true;source.disconnect();this.blocks.delete(item);if(this.pool.length<POOL&&ctx===this.ctx)this.pool.push(buffer);}};
   this.blocks.add(item);source.onended=item.release;
   try{source.start(this.until);}catch(error){item.release();throw error;}
   this.until+=block/RATE;this.stats.blocks++;
  }
 }
 state(){return {running:this.running(),on:this.on,door:this.door?.duration||0,feet:this.feet?.duration||0};}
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
 status(){const decoded=b=>b?b.length*b.numberOfChannels*4:0;
  return {on:this.on,playing:this.playing,state:this.ctx?.state||'uninitialized',rate:this.ctx?.sampleRate||0,ready:!!this.door,duration:this.door?.duration||0,
   feet_ready:!!this.feet,feet_duration:this.feet?.duration||0,decoded_bytes:decoded(this.door)+decoded(this.feet),voices:this.voices.size,capacity:VOICES,played:this.played,dropped:this.dropped,
   foreground:{prepare:this.prepare,layout:this.layout,blocks_in_flight:this.blocks.size,pool:this.pool.length,lead:LEAD,scheduled_ahead:this.ctx&&this.until?Math.max(0,this.until-this.ctx.currentTime):0,...this.stats,renderAvgMs:this.stats.renders?this.stats.renderMs/this.stats.renders:0},
   crash:{attached:[...this.crash.attached],refused:{...this.crash.refused},pending:this.crash.queued.length,loading:this.crash.loading},
   mix:{volumes:{...this.volumes},anc:this.anc},error:this.error};}
 dispose(){this.generation++;this.stop();this.hold();const ctx=this.ctx;this.ctx=null;this.bus=null;this.shelf=null;this.master=null;this.duck=null;this.splitter=null;this.pool=[];this.layout=null;this.prepare=null;
  this.crash.queued=this.crash.queued.filter(r=>r.name==='bump-door');this.crash.started=false;if(ctx)void ctx.close();}
}
