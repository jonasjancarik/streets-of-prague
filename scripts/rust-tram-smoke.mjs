// Actual native bank/device ownership, optional failure and context lifecycle.
// No invented actors, audible listening or performance qualification.
import {spawn} from 'node:child_process';
import {createServer as netServer} from 'node:net';
import {createServer as httpServer} from 'node:http';
import {mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {resolve,join,sep} from 'node:path';
import assert from 'node:assert/strict';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..'),publicRoot=join(root,'public');
const out=join(root,'docs/evidence/rust-stage8/tram-native',`${Date.now()}-${process.pid}`);mkdirSync(out,{recursive:true});
const slot=await checkIn('game','Native tram bank/context correctness; no performance measurement');await slot.take();
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
let denied=0;
const server=httpServer((req,res)=>{
 try{
  const path=decodeURIComponent(new URL(req.url,'http://localhost').pathname);
  if(path==='/audio/motor.wav'){denied++;res.writeHead(404).end('deliberately absent required tram asset');return;}
  const file=resolve(publicRoot,'.'+path);if(!file.startsWith(publicRoot+sep)){res.writeHead(403).end();return;}
  res.end(readFileSync(file));
 }catch{res.writeHead(404).end();}
});
await new Promise(r=>server.listen(0,'127.0.0.1',r));
async function session(name,{failure=false,mute=false}={}){
 const dir=join(out,name);mkdirSync(dir);const reservation=netServer();await new Promise(r=>reservation.listen(0,'127.0.0.1',r));const port=reservation.address().port;await new Promise(r=>reservation.close(r));
 const child=spawn(join(root,'rust/target/release/sop-native.exe'),['--stream','--scripted','--data',join(root,'public/data/ujezd_now'),'--assets',failure?`http://127.0.0.1:${server.address().port}`:publicRoot,'--test-port',String(port),...(mute?['--mute']:[])],{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=warn,wgpu_core=warn,wgpu_hal=warn'}});
 let log='',exited=false,s;const states=[];
 child.stdout.on('data',b=>log+=b);child.stderr.on('data',b=>log+=b);
 const done=new Promise((r,j)=>{child.on('error',j);child.on('exit',code=>{exited=true;r(code);});});const timeout=setTimeout(()=>child.kill(),90000);
 async function call(command){s=await send(command,port);assert(!s.error,s.error);states.push({command,state:s});return s;}
 function verify(state){const a=state.tram_audio;assert.equal(a.live_producer,false);assert.equal(a.pending,false);assert.equal(a.enabled,!mute);
  if(mute){assert.equal(state.audio_context.present,false);assert.equal(a.bank_ready,false);assert.equal(a.attached,false);assert.equal(a.canonical_and_clack_pcm_bytes,0);return;}
  assert(state.audio_context.present&&state.audio.device,`actual audio device unavailable: ${state.audio_context.error}`);
  assert.equal(a.attach_error,null);assert.equal(a.queue_full,0);assert.equal(a.voice_full,0);assert.equal(a.invalid,0);assert.equal(a.attach_rejected,0);assert.equal(a.outstanding,0);assert.equal(a.retired,0);
  if(failure){assert(a.load_error);assert(state.audio.samples.every(Boolean),'tram-only failure disturbed legacy clip readiness');assert.equal(a.bank_ready,false);assert.equal(a.attached,false);assert.equal(a.attachments,0);assert.equal(a.context_pcm_bytes,26460);assert.equal(a.canonical_and_clack_pcm_bytes,26460);}
  else{assert.equal(a.load_error,null);assert.equal(a.bank_ready,true);assert.equal(a.attached,true);assert.equal(a.attachments,1);assert.equal(a.canonical_bank_pcm_bytes,8008564);assert.equal(a.context_pcm_bytes,8035024);assert.equal(a.canonical_and_clack_pcm_bytes,8035024);}
 }
 async function clock(moving){await sleep(180);const a=(await call({op:'status'})).audio_context.clock_frames;await sleep(180);const b=(await call({op:'status'})).audio_context.clock_frames;assert(moving?b>a:b===a,`clock ${a}->${b}`);verify(s);}
 try{
  const end=Date.now()+60000;while(Date.now()<end){assert(!exited,log);try{s=await send({op:'status'},port);}catch{}
   if(s?.ground_ready&&!s.tram_audio?.pending&&(mute||s.audio_context?.present)&&(!s.tram_audio?.bank_ready||s.tram_audio?.attached))break;await sleep(50);}
  assert(s?.ground_ready,log);verify(s);states.push({command:{op:'initial'},state:s});
  for(let i=0;i<5;i++)verify(await call({op:'status'}));
  if(!mute){await clock(true);await call({op:'pause',value:true});await clock(false);
   await call({op:'audio',on:false});await call({op:'audio',on:true});assert(s.game.paused&&s.audio_context.running);await clock(true);
   await call({op:'audio',on:false});await clock(true);await call({op:'audio',on:true});await call({op:'pause',value:false});
   for(let i=0;i<90;i++){verify(await call({op:'step',dt:1/60,input:{throttle:1}}));}
   await call({op:'reset'});verify(s);await call({op:'step',dt:1/60,input:{}});verify(s);
  }
  await call({op:'shutdown'});assert.equal(await done,0,log);assert(!log.includes('"level":"ERROR"'),log);console.log(`Passed native tram ownership: ${name}`);
 }finally{clearTimeout(timeout);if(!exited){child.kill();await Promise.race([done,sleep(1000)]);}writeFileSync(join(dir,'native.log'),log);writeFileSync(join(dir,'states.json'),JSON.stringify(states,null,2));}
}
try{await session('attached');await session('missing-required-asset',{failure:true});assert.equal(denied,1);await session('forced-mute',{mute:true});writeFileSync(join(out,'result.json'),JSON.stringify({sessions:3,missing_asset_requests:denied,performance_qualified:false,live_producer:false}));console.log(`Passed: serialized native tram bank attachment, hold/mute/epoch, terminal asset failure and forced mute; ${out}`);}
finally{await new Promise(r=>server.close(r));slot.out();}
