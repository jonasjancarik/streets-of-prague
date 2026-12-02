// Web Audio adapter only: actual events and all spatial recipes come from Rust.
export class BrowserAudio {
 constructor(button){this.button=button;this.on=true;this.playing=true;this.voices=new Set();this.played=0;this.dropped=0;this.generation=0;this.error=null;this.paint();}
 paint(){this.button.textContent=this.on?'Sound on · M':'Sound off · M';this.button.setAttribute('aria-pressed',String(this.on));}
 toggle(){this.on=!this.on;this.paint();this.gate();}
 gate(playing=this.playing){this.playing=playing;const audible=this.on&&playing;if(this.master&&this.audible!==audible){this.master.gain.setTargetAtTime(audible ? .8 : 0,this.ctx.currentTime,.05);this.audible=audible;}if(!audible&&this.voices.size)this.stop();}
 stop(){for(const v of [...this.voices]){try{v.source.stop();}catch{}v.release();}}
 async activate(event){
  if(!event.isTrusted||!this.on)return;
  try{
   if(!this.ctx){
    const ctx=new AudioContext({latencyHint:'interactive'});
    if(!(ctx.sampleRate>0)){void ctx.close();return;}
    this.ctx=ctx;this.generation++;
    this.master=ctx.createGain();this.audible=undefined;const comp=ctx.createDynamicsCompressor();comp.threshold.value=-14;comp.ratio.value=4;
    this.master.connect(comp).connect(ctx.destination);this.gate();
   }
   // Resume while the trusted event is still on the stack, before any fetch.
   const resumed=this.ctx.resume();
   if(!this.buffer&&!this.loading)this.loading=this.load(this.ctx,this.generation).finally(()=>{this.loading=null;});
   await resumed;this.error=null;
  }catch(error){this.error=String(error);}
 }
 async load(ctx,generation){
  try{
   const response=await fetch('/audio/bump-door.m4a');if(!response.ok)throw Error('Door recording HTTP '+response.status);
   if(Number(response.headers.get('content-length'))>2*1024*1024)throw Error('Door recording exceeds input budget');
   const bytes=await response.arrayBuffer();if(bytes.byteLength>2*1024*1024)throw Error('Door recording exceeds input budget');
   const buffer=await ctx.decodeAudioData(bytes);
   if(!(buffer.duration>0&&buffer.duration<=8&&buffer.numberOfChannels<=2&&buffer.length*buffer.numberOfChannels*4<=8*1024*1024))throw Error('Door recording exceeds decoded budget');
   if(generation!==this.generation||ctx!==this.ctx||ctx.state==='closed')return;
   this.buffer=buffer;
  }catch(error){if(generation===this.generation)this.error=String(error);}
 }
 state(){return {running:this.ctx?.state==='running'&&this.playing,on:this.on,seconds:this.buffer?.duration||0};}
 consume(recipes){
  if(!this.on||!this.playing||this.ctx?.state!=='running'||!this.buffer)return;
  if(!Array.isArray(recipes)||recipes.length>8)throw Error('Unbounded audio batch');
  for(const r of recipes){
   if(this.voices.size>=8){this.dropped++;continue;}
   if(r.sample!=='door'||![r.offset,r.duration,r.rate,r.gain,r.pan,r.lowpass,r.q_db].every(Number.isFinite)||r.offset<0||r.duration<=0||r.duration>this.buffer.duration||r.rate<.9||r.rate>1.1||r.gain<0||r.gain>1||Math.abs(r.pan)>1)throw Error('Invalid shared audio recipe');
   const ctx=this.ctx,source=ctx.createBufferSource(),gain=ctx.createGain(),filter=ctx.createBiquadFilter(),pan=ctx.createStereoPanner();
   source.buffer=this.buffer;source.playbackRate.value=r.rate;gain.gain.value=r.gain;filter.type='lowpass';filter.frequency.value=r.lowpass;filter.Q.value=r.q_db;pan.pan.value=r.pan;
   source.connect(gain).connect(filter).connect(pan).connect(this.master);
   let released=false;const voice={source,release:()=>{if(released)return;released=true;source.disconnect();gain.disconnect();filter.disconnect();pan.disconnect();this.voices.delete(voice);}};
   this.voices.add(voice);source.onended=voice.release;
   try{source.start(ctx.currentTime,r.offset,r.duration);this.played++;}catch(error){voice.release();throw error;}
  }
 }
 status(){return {on:this.on,playing:this.playing,state:this.ctx?.state||'uninitialized',ready:!!this.buffer,duration:this.buffer?.duration||0,decoded_bytes:this.buffer?this.buffer.length*this.buffer.numberOfChannels*4:0,voices:this.voices.size,capacity:8,played:this.played,dropped:this.dropped,error:this.error};}
 dispose(){this.generation++;this.stop();const ctx=this.ctx;this.ctx=null;this.buffer=null;if(ctx)void ctx.close();}
}
