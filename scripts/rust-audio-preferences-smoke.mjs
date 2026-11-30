// Actual isolated native profiles and audio callback. Correctness, not performance.
import {spawn} from 'node:child_process';
import {mkdirSync,readFileSync,writeFileSync,readdirSync} from 'node:fs';
import {createServer} from 'node:net';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..'),out=join(root,'docs/evidence/rust-stage8/audio-preferences',`${Date.now()}-${process.pid}`);
mkdirSync(out,{recursive:true});const profile=join(out,'profile');mkdirSync(profile);
const file=key=>join(profile,`kv-${Buffer.from(key).toString('hex')}.json`);
const write=(key,value)=>writeFileSync(file(key),value);
const stored=key=>readFileSync(file(key),'utf8');
const buses=['engine','tyres','traffic','horns','trams','city','weather','radio','bangs'];
const mix=Object.fromEntries(buses.map(b=>[b,1]));mix.engine=1.25;mix.city=.2;
write('sound','off');write('mix',JSON.stringify(mix));write('anc','on');write('radio','off');
// Audio binding must not apply/migrate unrelated source intents.
write('playerView','vr');write('carHandling','arcade');
const unchanged=['playerView','carHandling'].map(k=>[k,readFileSync(file(k))]);
const slot=await checkIn('bench','Isolated native audio preference correctness; performance unqualified');await slot.take();
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const results=[];
async function session(name,{mute=false,path=profile,terminate=false}={},work){
 const dir=join(out,name);mkdirSync(dir);let log='',exited=false;
 const reservation=createServer();await new Promise(r=>reservation.listen(0,'127.0.0.1',r));const port=reservation.address().port;await new Promise(r=>reservation.close(r));
 const child=spawn(join(root,'rust/target/release/sop-native.exe'),['--stream','--scripted','--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--save-dir',path,'--test-port',String(port),...(mute?['--mute']:[])],{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=warn,wgpu_core=warn,wgpu_hal=warn'}});
 child.stdout.on('data',b=>log+=b);child.stderr.on('data',b=>log+=b);
 const done=new Promise((r,j)=>{child.on('error',j);child.on('exit',code=>{exited=true;r(code);});});
 const timeout=setTimeout(()=>child.kill(),90000),command=c=>send(c,port),states=[];
 async function call(c){const s=await command(c);assert(!s.error,s.error);states.push({command:c,state:s});return s;}
 try{
  const deadline=Date.now()+60000;let state;
  while(Date.now()<deadline){assert(!exited,log);try{state=await command({op:'status'});}catch{}
   if(state?.ground_ready&&(mute||state.audio_context.present))break;await sleep(50);
  }
  assert(state?.ground_ready,log);assert.equal(state.audio_context.present,!mute,log);
  assert.equal(state.game.view,'third','Audio profile applied stored VR camera intent');
  await work(state,call);
  if(terminate){child.kill();await done;}else{await call({op:'shutdown'});assert.equal(await done,0,log);}
  assert(!log.includes('"level":"ERROR"'),log);
  results.push({name,states,closure:terminate?'harness_terminated':'ordinary_shutdown'});console.log(`Passed native audio preferences: ${name}`);
 }finally{clearTimeout(timeout);if(!exited){child.kill();await Promise.race([done,sleep(1000)]);}writeFileSync(join(dir,'native.log'),log);writeFileSync(join(dir,'states.json'),JSON.stringify(states,null,2));}
}
try{
 await session('stored-off',{},async(s,call)=>{
  let p=s.audio_preferences;assert.equal(p.profile_mode,'Ready');assert(p.attached);assert(!p.on&&!p.effective_on);assert(p.anc&&!p.radio_on);assert.equal(p.volumes[0],1.25);assert.equal(p.volumes[5],.2);assert.equal(p.read_failures,0);assert.equal(p.last,null);
  s=await call({op:'audio_volume',bus:'horns',value:1.5});assert.equal(s.audio_preferences.volumes[3],1.5);assert.equal(s.audio_preferences.last.persistence,'Stored');assert.equal(s.audio_preferences.last.runtime,'Parameter(Queued)');
  s=await call({op:'audio_anc',on:false});assert(!s.audio_preferences.anc);assert.equal(stored('anc'),'off');
  s=await call({op:'audio_radio',on:true});assert(s.audio_preferences.radio_on&&!s.audio_preferences.radio_available);assert.equal(s.audio_preferences.last.runtime,'RadioUnavailable');
  s=await call({op:'audio',on:true});assert(s.audio_on&&s.audio_preferences.effective_on);assert.equal(s.audio_preferences.last.runtime,'Parameter(Queued)');assert.equal(stored('sound'),'');
  s=await call({op:'pause',value:true});assert(!s.audio_context.running);await call({op:'audio',on:false});s=await call({op:'audio',on:true});assert(s.game.paused&&s.audio_context.running,'Source toggle must resume even when already paused');
  const bytes=Object.fromEntries(['sound','mix','anc','radio'].map(k=>[k,readFileSync(file(k)).toString('hex')]));
  for(let i=0;i<5;i++)await call({op:'status'});
  for(const[k,h]of Object.entries(bytes))assert.equal(readFileSync(file(k)).toString('hex'),h,'status wrote preferences');
 });
 await session('forced-mute',{mute:true},async(s,call)=>{
  assert(s.audio_preferences.on&&!s.audio_preferences.effective_on);assert(!s.audio_preferences.attached);assert(!s.audio_context.present);assert.equal(stored('sound'),'');
  s=await call({op:'audio_volume',bus:'engine',value:1.75});assert.equal(s.audio_preferences.last.runtime,'NotAttached');assert.equal(JSON.parse(stored('mix')).engine,1.75);
  s=await call({op:'audio_anc',on:true});assert(s.audio_preferences.anc);await call({op:'audio',on:false});s=await call({op:'audio',on:true});
  assert(s.audio_on&&!s.audio_preferences.effective_on&&!s.audio_context.present);await call({op:'audio_start'});
  assert(!(await call({op:'status'})).audio_context.present,'--mute created an output context');
 });
 await session('reloaded',{},async(s)=>{
  const p=s.audio_preferences;assert(p.on&&p.effective_on&&p.anc&&p.radio_on&&p.attached);assert.equal(p.volumes[0],1.75);assert.equal(p.volumes[3],1.5);assert.equal(p.volumes[5],.2);assert.equal(p.last,null);
 });
 const blocked=join(out,'unavailable-root');writeFileSync(blocked,'This isolated file is intentionally not a profile directory.');
 // A broken save profile intentionally prevents the ordinary final save/exit.
 // This audio-only fault probe terminates its own process after observations.
 await session('storage-failure',{path:blocked,terminate:true},async(s,call)=>{
  assert.equal(s.audio_preferences.profile_mode,'Unavailable');assert(s.audio_preferences.open_error);assert(s.audio_preferences.attached);
  s=await call({op:'audio_volume',bus:'engine',value:.75});assert.equal(s.audio_preferences.last.persistence,'Failed');assert.equal(s.audio_preferences.last.runtime,'Parameter(Queued)');assert.equal(s.audio_preferences.volumes[0],.75);assert(s.audio_preferences.last_write_error);
 });
 for(const[k,bytes]of unchanged)assert(readFileSync(file(k)).equals(bytes),`Changed unrelated ${k}`);
 assert(readdirSync(profile).every(n=>/^kv-[0-9a-f]+\.json$/.test(n)),'Unexpected noncanonical profile filename');
 writeFileSync(join(out,'result.json'),JSON.stringify({performance_qualified:false,source_radio_producer:false,sessions:results.map(r=>({name:r.name,commands:r.states.length,closure:r.closure}))},null,2));
 console.log(`Passed: real native profile load/edit/restart, forced mute, source pause/toggle order and storage failure; ${out}`);
}finally{slot.out();}
