// Media adapter for the Rust car radio (sop-web radio.rs, the shared Source
// controller sop_app::sound::radio). Rust owns every rule: the stations, the
// car that owns one, the saved intent and station policy, static, gains,
// linger and warm. This file only carries out the effect rows Rust returns, on
// the page's one AudioContext and its existing radio bus, and reports media
// events back. Each event is stamped (context generation, radio controller,
// stream generation) and delivered from the frame path only, so a closed or
// stale element can never reach a later owner or context. Like Source
// radio.ts: an <audio> per stream, crossOrigin anonymous, through
// MediaElementSource and a small car speaker (highpass 190, peaking 1400 +3 dB,
// lowpass 5200) into an output gain; static from a two-second noise buffer.
// The browser buffers live media itself; this page does not bound that.
const FADE=.25,MAX_STREAMS=2,MAX_EVENTS=16,MAX_ROWS=288,STATIONS=10;
export const EVENT={playing:0,error:1,pause:2,rejected:3,resumed:4};
export const ROW={open:0,close:1,play:2,output:3,gain:4,staticStart:5,staticStop:6,fail:7};
// MediaError codes. 4 is also what a refused cross-origin (CORS) stream
// reports; the page cannot tell the two apart.
const MEDIA_ERRORS=['','aborted','network','decode','unsupported_or_cors'];
const biquad=(ctx,type,frequency,Q=.7)=>{const f=ctx.createBiquadFilter();f.type=type;f.frequency.value=frequency;f.Q.value=Q;return f;};
export class BrowserRadio{
 constructor({onFail=()=>{},createAudio=()=>new Audio(),random=Math.random,controls=null,command=null}={}){
  this.onFail=onFail;this.createAudio=createAudio;this.random=random;this.controls=controls;this.command=command;
  this.ctx=null;this.page=0;this.context=null;this.stations=[];this.noiseAllowance=0;this.refusedPage=0;this.detachPage=0;
  this.streams=new Map();this.static=null;this.noise=null;this.events=[];this.out=null;this.nodes=[];this.hudKey='';this.hudIndex=-1;
  this.stats={attaches:0,detaches:0,opened:0,closed:0,plays:0,heldPlays:0,retries:0,events:0,dropped:0,rows:0,fails:0,mediaErrors:{},staticStarts:0,staticRefused:0,holds:0};
  this.refusal=null;
 }
 // A closed context's owner goes first (also while no context exists).
 flush(game){if(this.detachPage){const page=this.detachPage;this.detachPage=0;game.radio_detach(page);this.stats.detaches++;}}
 // Frame path (BrowserAudio.service, after the shared graph prepared). Never
 // called while another Rust borrow is held.
 service(game,audio,dt,running){
  this.flush(game);
  const ctx=audio.ctx;if(!ctx||ctx.state==='closed'||!audio.bus)return;
  if(this.page!==audio.generation){if(this.refusedPage===audio.generation)return;this.attach(game,audio,running);if(this.page!==audio.generation)return;}
  for(const e of this.events.splice(0,MAX_EVENTS))this.apply(game.radio_media(this.page,e.context,e.generation,e.kind,ctx.currentTime));
  const r=JSON.parse(game.radio_frame(this.page,ctx.currentTime,dt,running));
  this.apply(r.e);this.paint(r.h);
 }
 // Source Sound.start constructs the Radio with the context. One attempt per
 // context generation: a refusal is reported, not retried every frame.
 attach(game,audio,running){
  const ctx=audio.ctx;let table;
  try{table=JSON.parse(game.radio_attach(audio.generation,ctx.currentTime,running));}
  catch(error){this.refusal=String(error);this.refusedPage=audio.generation;return;}
  if(!(Array.isArray(table.stations)&&table.stations.length===STATIONS&&table.stations.every(s=>typeof s.url==='string'&&typeof s.name==='string')&&Number.isSafeInteger(table.context))){
   this.refusal='invalid radio station table';this.refusedPage=audio.generation;this.detachPage=audio.generation;return;}
  const hp=biquad(ctx,'highpass',190),lp=biquad(ctx,'lowpass',5200),body=biquad(ctx,'peaking',1400,.9);body.gain.value=3;
  this.out=ctx.createGain();this.out.gain.value=0;hp.connect(body).connect(lp).connect(this.out).connect(audio.bus.radio);
  this.nodes=[hp,body,lp,this.out];this.input=hp;this.ctx=ctx;this.page=audio.generation;this.context=table.context;
  this.stations=table.stations;this.noiseAllowance=table.noise_bytes;this.refusal=null;this.stats.attaches++;this.build();
 }
 apply(raw){
  const rows=typeof raw==='string'?JSON.parse(raw):raw;
  if(!Array.isArray(rows)||rows.length>MAX_ROWS)throw Error('Unbounded radio effect batch');
  for(const r of rows){
   if(!Array.isArray(r)||r.length!==6||!r.every(Number.isFinite))throw Error('Invalid radio effect row');
   const [kind,context,generation,index,at,level]=r;this.stats.rows++;
   const stream=kind<=ROW.gain&&kind!==ROW.output;
   if((stream||kind===ROW.staticStart||kind===ROW.staticStop)&&context!==this.context)throw Error('Radio effect for another controller');
   if(kind===ROW.open)this.open(generation,index);
   else if(kind===ROW.close)this.close(generation);
   else if(kind===ROW.play)this.play(generation);
   else if(kind===ROW.output)this.level(this.out,at,level);
   else if(kind===ROW.gain){const s=this.streams.get(generation);if(s&&s.level!==level){s.level=level;this.level(s.gain,at,level);}}
   else if(kind===ROW.staticStart)this.startStatic(generation,at);
   else if(kind===ROW.staticStop)this.endStatic(generation);
   else if(kind===ROW.fail){this.stats.fails++;this.onFail(this.stations[index]?.name??null);}
   else throw Error('Unknown radio effect');
  }
 }
 level(param,at,level){if(!param||!this.ctx)return;const t=Math.max(at,this.ctx.currentTime),g=param.gain;g.cancelScheduledValues(t);g.setTargetAtTime(level,t,FADE/3);}
 open(generation,index){
  const station=this.stations[index];
  if(!station||this.streams.has(generation))throw Error('Invalid radio stream');
  if(this.streams.size>=MAX_STREAMS)throw Error('Radio streams exceed the Source maximum of two');
  const ctx=this.ctx,el=this.createAudio(),abort=new AbortController(),s={generation,index,el,abort,source:null,gain:null,level:0,blocked:false,alive:true,error:null};
  const report=kind=>{if(!s.alive)return;const last=this.events.at(-1);
   if(last&&last.generation===generation&&last.kind===kind)return;
   if(this.events.length>=MAX_EVENTS){this.stats.dropped++;return;}
   this.events.push({context:this.context,generation,kind});this.stats.events++;};
  s.report=report;
  el.addEventListener('playing',()=>report(EVENT.playing),{signal:abort.signal});
  el.addEventListener('error',()=>{const code=el.error?.code||0,name=MEDIA_ERRORS[code]||'unknown';s.error=name;this.stats.mediaErrors[name]=(this.stats.mediaErrors[name]||0)+1;report(EVENT.error);},{signal:abort.signal});
  el.addEventListener('pause',()=>report(EVENT.pause),{signal:abort.signal});
  el.crossOrigin='anonymous';el.src=station.url;
  s.gain=ctx.createGain();s.gain.gain.value=0;s.source=ctx.createMediaElementSource(el);s.source.connect(s.gain).connect(this.input);
  this.streams.set(generation,s);this.stats.opened++;
 }
 // Source close: pause, drop the source and load() to stop the download.
 close(generation){const s=this.streams.get(generation);if(!s)return;this.release(s);this.streams.delete(generation);this.stats.closed++;}
 release(s){s.alive=false;s.abort.abort();try{s.el.pause();}catch{}s.el.removeAttribute('src');try{s.el.load();}catch{}s.source?.disconnect();s.gain?.disconnect();}
 play(generation){
  const s=this.streams.get(generation);if(!s)return;
  // Refused by the autoplay policy: wait for the next trusted gesture.
  if(s.blocked){this.stats.heldPlays++;return;}
  this.stats.plays++;this.start(s,false);
 }
 start(s,retry){let p;try{p=s.el.play();}catch(error){p=Promise.reject(error);}
  Promise.resolve(p).then(()=>{if(retry&&s.alive){s.blocked=false;s.report(EVENT.resumed);}},error=>{
   // Source ignores a rejected play (an AbortError from a close is normal);
   // only the autoplay refusal is reported, once.
   if(s.alive&&error?.name==='NotAllowedError'&&!s.blocked){s.blocked=true;s.report(EVENT.rejected);}});}
 // A trusted key press, click or tap: retry refused elements once each.
 gesture(){for(const s of this.streams.values())if(s.blocked&&s.alive){this.stats.retries++;this.start(s,true);}}
 // Source sound.hold: the context is suspended; the elements stop now. Rust
 // closes them at the next frame (streaming off) or plays them again.
 hold(){if(!this.streams.size)return;this.stats.holds++;for(const s of this.streams.values())try{s.el.pause();}catch{}}
 // Source noiseBuffer, lazily and within the allowance Rust paid for.
 startStatic(generation,at){
  const ctx=this.ctx;this.dropStatic();
  if(!this.noise){const length=ctx.sampleRate*2;if(length*4>this.noiseAllowance){this.stats.staticRefused++;return;}
   const b=ctx.createBuffer(1,length,ctx.sampleRate),d=b.getChannelData(0);for(let i=0;i<d.length;i++)d[i]=this.random()*2-1;this.noise=b;}
  const t=Math.max(at,ctx.currentTime),src=ctx.createBufferSource(),g=ctx.createGain(),band=biquad(ctx,'bandpass',2600,.5);
  src.buffer=this.noise;src.loop=true;g.gain.setValueAtTime(.15,t);src.connect(band).connect(g).connect(this.out);src.start(t);
  this.static={generation,src,g,band};this.stats.staticStarts++;
 }
 endStatic(generation){
  const v=this.static;if(!v||v.generation!==generation)return;this.static=null;
  const n=this.ctx.currentTime;v.g.gain.cancelScheduledValues(n);v.g.gain.setValueAtTime(v.g.gain.value,n);v.g.gain.linearRampToValueAtTime(0,n+.25);
  v.src.onended=()=>{v.src.disconnect();v.band.disconnect();v.g.disconnect();};v.src.stop(n+.3);
 }
 dropStatic(){const v=this.static;if(!v)return;this.static=null;try{v.src.stop();}catch{}v.src.disconnect();v.band.disconnect();v.g.disconnect();}
 // The context closes (sound restart, page hide, whole game): every element
 // and node goes now; Rust drops the owner at the next frame.
 dispose(){
  for(const s of this.streams.values())this.release(s);this.streams.clear();this.dropStatic();
  for(const n of this.nodes)n.disconnect();this.nodes=[];this.out=null;this.input=null;this.noise=null;this.events=[];
  if(this.page)this.detachPage=this.page;this.page=0;this.context=null;this.ctx=null;this.paint([false,-1]);
 }
 // Ordinary station controls (Source main.ts #radio): previous, the station
 // list with Radio off, next and on/off, shown only in a car with a radio.
 build(){
  const root=this.controls;if(!root||root.childElementCount)return;
  const button=(what,text,label)=>{const b=document.createElement('button');b.type='button';b.dataset.radio=what;b.textContent=text;b.setAttribute('aria-label',label);return b;};
  const list=document.createElement('select');list.setAttribute('aria-label','Radio station');
  for(const [i,name] of [[-1,'Radio off'],...this.stations.map((s,i)=>[i,s.name])])list.add(new Option(name,String(i)));
  list.addEventListener('change',()=>{this.command?.('pick',Number(list.value));list.blur();});
  root.addEventListener('click',e=>{const what=e.target.closest?.('button')?.dataset.radio;if(!what)return;
   this.command?.(what==='power'?'set':what,what==='power'?Number(this.hudIndex<0):0);document.activeElement?.blur?.();});
  root.append(button('prev','‹','Previous station'),list,button('next','›','Next station'),button('power','⏻','Radio on or off'));
 }
 paint(h){
  if(!Array.isArray(h))return;const [shown,index]=h,key=shown+':'+index;this.hudIndex=index;if(key===this.hudKey)return;this.hudKey=key;
  const root=this.controls;if(!root)return;root.hidden=!shown;const list=root.querySelector('select');
  if(list){list.value=String(index);list.classList.toggle('off',index<0);}
 }
 status(){return {page:this.page,context:this.context,refusal:this.refusal,streams:[...this.streams.values()].map(s=>({generation:s.generation,index:s.index,station:this.stations[s.index]?.id,level:s.level,blocked:s.blocked,paused:s.el.paused,ready_state:s.el.readyState,network_state:s.el.networkState,error:s.error})),
  static:!!this.static,noise_bytes:this.noise?this.noise.length*4:0,noise_allowance:this.noiseAllowance,output:this.out?.gain.value??null,pending_events:this.events.length,hud:this.hudKey,stats:{...this.stats,mediaErrors:{...this.stats.mediaErrors}},
  media_buffering:'browser_managed_unbounded_by_page'};}
}
