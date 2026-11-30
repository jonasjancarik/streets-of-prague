// Actual retained detailed-avatar GPU execution and host view/seat ownership.
// Correctness only: builds may overlap; these frames are not timing evidence.
import {spawn} from 'node:child_process';
import {writeFileSync,mkdirSync,readFileSync} from 'node:fs';
import {createServer} from 'node:net';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
const sourceAtmosphere=process.argv.includes('--source-atmosphere');
const sourceLighting=sourceAtmosphere||process.argv.includes('--source-lighting');
const timing=process.argv.includes('--timing');
assert(!timing||sourceLighting,'--timing checks source profiles only; select --source-lighting or --source-atmosphere.');
const root=resolve(import.meta.dirname,'..'),out=join(root,sourceAtmosphere?'docs/evidence/rust-stage8/atmosphere-native':sourceLighting?'docs/evidence/rust-stage8/base-lighting-native':'docs/evidence/rust-stage5/avatar-smoke',`${Date.now()}-${process.pid}`);mkdirSync(out,{recursive:true});
const lifecycle=process.argv.includes('--lifecycle');
const slot=await checkIn('game','Native detailed avatar GPU, actual walking and driver seat');await slot.take();
const reservation=createServer();await new Promise(r=>reservation.listen(0,'127.0.0.1',r));const port=reservation.address().port;await new Promise(r=>reservation.close(r));
const child=spawn(join(root,'rust/target/release/sop-native.exe'),['--stream',...(sourceAtmosphere?['--source-atmosphere']:sourceLighting?['--source-lighting']:[]),'--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--test-port',String(port),'--scripted','--mute',...(timing?['--metrics-out',join(out,'metrics.json'),'--diagnostics','gpu']:[]),...(lifecycle?['--lifecycle-smoke','--capture',join(out,'lifecycle.png')]:[])],{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
let log='',exited=false;child.stdout.on('data',b=>log+=b);child.stderr.on('data',b=>log+=b);const done=new Promise((r,j)=>{child.on('error',j);child.on('exit',code=>{exited=true;r(code);});});
const sleep=ms=>new Promise(r=>setTimeout(r,ms)),command=v=>send(v,port),timeout=setTimeout(()=>child.kill(),120000),states=[];let s;
function check(s){assert(!s.error,s.error);const a=s.detailed_avatar;assert(a.prepared&&a.gpu_ready);assert.equal(a.buffer_gpu_bytes,306624);assert.equal(a.texture_gpu_bytes,19573416);assert.equal(a.cpu_texture_bytes,19573412);assert(a.cpu_bytes<64*1024*1024);assert.equal(a.driver_seat_bytes,24);assert(a.pose.root.every(Number.isFinite));assert.equal(a.street_view,s.game.view!=='overhead');const l=s.shared_lighting;assert(l.ready);assert.equal(l.active,sourceLighting);assert.equal(l.buffer_bytes,128);assert.equal(l.texture_bytes,66560);assert(l.source.sun_direction.every(Number.isFinite));assert(l.source.cloud[2]>=0&&l.source.cloud[2]<=.6);if(sourceLighting){assert.equal(l.profile,sourceAtmosphere?'BaseLightingAtmosphereNoPost':'BaseLightingNoPost');assert.equal(l.grade_buffer_bytes,48);assert.equal(l.hdr_target_bytes,l.hdr_extent[0]*l.hdr_extent[1]*12);assert.equal(l.gpu_timing_qualified,false);if(sourceAtmosphere){checkAtmosphere(l.atmosphere,s.game.view);}}}
function checkAtmosphere(a,view){assert(a.requested&&a.ready);assert.equal(a.buffer_bytes,304);assert.equal(a.texture_bytes,17839936);assert.equal(a.canonical_cpu_bytes,17774400);assert.equal(a.encoded_cpu_bytes,1368848);assert.equal(a.asset_version,'three187-chrome158-cloud-bank-v1');assert.equal(a.eye_reach,400);assert.equal(a.mist_haze,.06);assert.equal(a.state.show_dome,view!=='overhead');assert(a.state.fog.color.every(Number.isFinite));assert(a.state.fog.far>=a.state.fog.near);}
async function step(input={},dt=1/60){s=await command({op:'step',dt,input});check(s);states.push(s);return s;}
function checkTiming(){
 const m=JSON.parse(readFileSync(join(out,'metrics.json'),'utf8'));
 assert.equal(m.metadata.shared_lighting.gpu_timing_qualified,false);
 assert.equal(m.gpu_samples.length,0,'Source frames must never be labelled legacy scene/HUD.');
 const available=m.metadata.shared_lighting.source_gpu_timing.available;
 const frames=new Map(m.frames.map(f=>[f.frame,f]));const seen=new Set();
 assert(m.frames.length>0);
 if(available){assert(m.source_gpu_samples.length>0);assert.equal(m.metadata.shared_lighting.source_gpu_timing.errors,0);}
 else assert.equal(m.source_gpu_samples.length,0);
 for(const sample of m.source_gpu_samples){
  assert(frames.has(sample.frame),`GPU sample has no submitted CPU frame: ${sample.frame}`);
  assert(!seen.has(sample.frame),'Duplicate GPU frame association');seen.add(sample.frame);
  assert.equal(sample.profile,sourceAtmosphere?'BaseLightingAtmosphereNoPost':'BaseLightingNoPost');
  for(const key of ['hdr_scene_ms','output_hud_ms','readback_latency_ms'])assert(Number.isFinite(sample[key])&&sample[key]>=0,key);
 }
 console.log(`Source timing diagnostics: ${m.source_gpu_samples.length} correctly associated samples; performance remains unqualified.`);
}
let captures=0;async function capture(name){await command({op:'capture',path:join(out,`${name}.png`)});captures++;}
try{
 if(lifecycle){
  assert.equal(await done,0,log);assert(!log.includes('"level":"ERROR"'),log);
  const {readFileSync}=await import('node:fs');s=JSON.parse(readFileSync(join(out,'lifecycle.json'),'utf8'));assert.equal(s.lifecycle_step,5);assert.deepEqual(s.size,[960,540]);assert(s.detailed_avatar.gpu_ready);assert.equal(s.detailed_avatar.texture_gpu_bytes,19573416);assert.equal(s.detailed_avatar.cpu_texture_bytes,19573412);assert(s.shared_lighting.ready);assert.equal(s.shared_lighting.active,sourceLighting);assert.equal(s.shared_lighting.buffer_bytes,128);assert.equal(s.shared_lighting.texture_bytes,66560);if(sourceLighting){assert.equal(s.capture_hdr_texture_bytes,960*540*12);assert.equal(s.window_hdr_texture_bytes,960*540*12);assert.equal(s.capture_output_format,'Rgba8Unorm');assert.equal(s.shared_lighting.grade_buffer_bytes,48);if(sourceAtmosphere){assert.equal(s.shared_lighting.profile,'BaseLightingAtmosphereNoPost');checkAtmosphere(s.shared_lighting.atmosphere,s.game.view);}}console.log(`Passed: detailed avatar and ${sourceLighting?'active base':'inactive shared'} lighting resize/minimize/restore/suspend/GPU recreation; ${out}`);
 }else{
 const deadline=Date.now()+60000;while(Date.now()<deadline){assert(!exited,log);try{s=await command({op:'status'});}catch{}if(s?.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted)break;await sleep(50);}assert(s?.ground_ready,log);check(s);
 s=await command({op:'place',x:3.7,y:-181,h:Math.PI/2,level:0});check(s);await capture('idle-third');
 const x=s.game.walker.x,y=s.game.walker.y;for(let i=0;i<90;i++)await step({throttle:1});assert(Math.hypot(s.game.walker.x-x,s.game.walker.y-y)>1);assert(s.detailed_avatar.pose.speed>0.1);assert(Math.abs(s.detailed_avatar.pose.root[12]-s.game.walker.x)<1e-10);assert(Math.abs(s.detailed_avatar.pose.root[14]+s.game.walker.y)<1e-10);await capture('walking-third');
 await step({jump:true});for(let i=0;i<8;i++)await step();await capture('jump-third');for(let i=0;i<75;i++)await step();
 s=await command({op:'view',view:'overhead'});check(s);await capture('walking-overhead');s=await command({op:'view',view:'eye'});check(s);assert.equal(s.eye_camera.error,null);assert.equal(s.camera.near,.2);assert(Math.abs(Math.hypot(s.camera.eye[0]-s.game.walker.x,s.camera.eye[2]+s.game.walker.y)-.3)<1e-10);await capture('walking-eye');s=await command({op:'view',view:'third'});
 s=await command({op:'place',x:3.7,y:-181,h:Math.PI/2,level:0});s=await command({op:'interact'});assert(!s.error,s.error);
 for(let i=0;i<240;i++){await step();if(s.game.driving&&!s.game.boarding.play)break;}assert(s.game.driving&&!s.game.boarding.play);for(let i=0;i<35;i++)await step();await capture('seated-third');s=await command({op:'orbit',yaw:-Math.PI/2,pitch:0});await capture('seated-side');s=await command({op:'orbit',yaw:0,pitch:0});
 for(let i=0;i<60;i++)await step({throttle:1});assert(s.game.distance_driven>1);const held=s.detailed_avatar.pose.root.slice();assert(Math.hypot(held[12]-s.game.car.x,held[14]+s.game.car.y)<2);await capture('driving-third');
 for(const view of ['overhead','eye']){s=await command({op:'view',view});check(s);await capture(`driving-${view}`);}s=await command({op:'view',view:'third'});
 s=await command({op:'pause',value:true});const paused=s.detailed_avatar.pose;for(let i=0;i<5;i++)await step({throttle:1});assert.deepEqual(s.detailed_avatar.pose,paused);s=await command({op:'pause',value:false});
 for(let i=0;i<90;i++)await step({handbrake:true});assert(s.game.car.vx**2+s.game.car.vy**2<2.5**2);s=await command({op:'interact'});assert(!s.error,s.error);
 for(let i=0;i<100;i++){await step();if(!s.game.driving&&!s.game.boarding.play)break;}assert(!s.game.driving&&!s.game.boarding.play);await capture('exited-third');
 for(let i=0;i<400;i++)await step();assert(s.detailed_avatar.pose.idle_draws>0);const draws=s.detailed_avatar.pose.idle_draws;for(let i=0;i<10;i++)check(await command({op:'status'}));assert.equal((await command({op:'status'})).detailed_avatar.pose.idle_draws,draws);
 for(let i=0;i<3600&&!s.detailed_avatar.pose.phone;i++)await step();assert(s.detailed_avatar.pose.phone,'source idle successors never reached real phone attachment');s=await command({op:'orbit',yaw:Math.PI,pitch:0});await capture('phone-front');s=await command({op:'orbit',yaw:0,pitch:0});
 await command({op:'shutdown'});assert.equal(await done,0,log);assert(!log.includes('"level":"ERROR"'),log);writeFileSync(join(out,'result.json'),JSON.stringify({states,captures},null,2));console.log(`Passed: retained detailed avatar GPU, ${states.length} ordinary control steps, actual walking/jump/door/seat/driving/exit, idle RNG, pause and ${captures} view captures; ${out}`);
 }
 if(timing)checkTiming();
}finally{clearTimeout(timeout);if(!exited){child.kill();await Promise.race([done,sleep(1000)]);}writeFileSync(join(out,'native.log'),log);writeFileSync(join(out,'last.json'),JSON.stringify(s??null,null,2));slot.out();}
