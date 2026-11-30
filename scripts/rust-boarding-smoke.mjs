// Ordinary E transitions in the real native renderer. Not a performance run.
import {spawn} from 'node:child_process';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..'),out=join(root,'docs/evidence/rust-stage5/boarding-smoke');mkdirSync(out,{recursive:true});
const slot=await checkIn('game','Rust timed E boarding and authored door poses');await slot.take();
const port=5800,child=spawn(join(root,'rust/target/release',process.platform==='win32'?'sop-native.exe':'sop-native'),['--stream','--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--at=1,-181.12','--test-port',String(port),'--scripted','--mute','--width','1920','--height','1080'],{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
let log='',exited=false;child.stdout.on('data',b=>{log+=b;});child.stderr.on('data',b=>{log+=b;});
const done=new Promise((resolve,reject)=>{child.on('error',reject);child.on('exit',code=>{exited=true;resolve(code);});});
const sleep=ms=>new Promise(r=>setTimeout(r,ms)),command=async v=>{const s=await send(v,port);assert(!s.error,JSON.stringify(s));return s;},timeout=setTimeout(()=>child.kill(),120000),states=[];
const step=async(input={})=>{const s=await command({op:'step',dt:1/60,input});assert(s.ground_ready&&!s.blocked);assert.equal(s.handling,'physical');states.push(s);return s;};
async function capture(name,s){
 for(const view of ['third','overhead','eye']){
   await command({op:'view',view});const path=join(out,`${name}-${view}.png`);await command({op:'capture',path});
   const f=JSON.parse(readFileSync(path.replace(/\.png$/,'.json'))).foreground;
   assert.equal(f.actors[0].visible,!s.game.driving);
   assert.deepEqual(f.actors[1].animation.door_angles,s.game.car.door?.slice(0,4)??[0,0,0,0]);
   const axis=f.actors[0].transform.axes[2];assert(Math.abs(axis[2]-s.game.walker.base_scale/1.35)<1e-12);
 }
 await command({op:'view',view:'third'});
}
try{
 const start=Date.now();let s;
 while(Date.now()-start<60000){if(exited)throw Error(log);try{s=await send({op:'status'},port);}catch{}if(s?.streaming?.failed)throw Error(JSON.stringify(s.tile_errors));if(s?.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted)break;await sleep(100);}
 assert(s?.ground_ready,'boarding neighbourhood did not converge');
 s=await command({op:'place',x:3.7,y:-181,h:Math.PI/2,level:0});
 const carKey=s.audio.car_key,epoch=s.audio.epoch;
 s=await command({op:'interact'});assert.equal(s.game.boarding.play.phase,'walk');assert(!s.game.driving);
 s=await command({op:'interact'});assert.equal(s.game.boarding.play,null,'second E did not cancel walking approach');
 s=await command({op:'interact'});const phases=new Set();let opened=false,seated=false;
 for(let i=0;i<360;i++){
   s=await step({throttle:1,steer:1,run:true,jump:true});const p=s.game.boarding.play;
   assert.equal(s.game.walker.z,0,'manual jump escaped boarding');
   if(p)phases.add(p.phase);
   if(!opened&&p?.phase==='open'&&p.t>.23){assert(s.game.car.door.some((v,i)=>i<4&&v>.3));await capture('open',s);opened=true;
     await command({op:'pause',value:true});const before=s.game.car.door;const paused=await step({});assert.deepEqual(paused.game.car.door,before);await command({op:'pause',value:false});
   }
   if(!seated&&p?.phase==='sit'&&p.t>.25){assert(s.game.walker.base_scale<1.35);await capture('sit',s);seated=true;}
   if(!p&&s.game.driving)break;
 }
 assert(opened&&seated&&s.game.driving&&!s.game.boarding.play,'timed entry failed');
 assert(['walk','open','sit'].every(p=>phases.has(p)));
 for(let i=0;i<20;i++)s=await step();assert.equal(s.game.car.door,null,'entry door failed to close');
 assert.equal(s.audio.door_events,1);assert.equal(s.audio.recent.length,1);assert.equal(s.audio.recent[0].distance,0,'door listener should be the occupied car');
 s=await command({op:'interact'});assert(s.game.driving&&s.game.boarding.play.kind==='out','exit should initially keep avatar hidden');let rose=false;
 for(let i=0;i<120;i++){
   s=await step({throttle:1,jump:true});const p=s.game.boarding.play;
   if(!rose&&p?.phase==='rise'&&p.t>.15){assert(!s.game.driving);assert.equal(s.game.walker.animation.name,'getin');await capture('rise',s);rose=true;}
   if(!p&&!s.game.driving)break;
 }
 assert(rose&&!s.game.driving&&!s.game.boarding.play,'timed exit failed');
 for(let i=0;i<20;i++)s=await step();assert.equal(s.game.car.door,null);assert.equal(s.game.walker.base_scale,1.35);assert.equal(s.game.collisions,0);
 assert.equal(s.audio.car_key,carKey);assert.equal(s.audio.epoch,epoch);assert.equal(s.audio.door_events,2);
 assert.deepEqual(s.audio.recent.map(e=>e.sequence),[1,2]);assert(s.audio.recent[1].distance>0&&s.audio.recent[1].distance<5);
 for(let i=0;i<5;i++)assert.equal((await command({op:'status'})).audio.door_events,2,'snapshot replayed a door sound');
 await command({op:'shutdown'});assert.equal(await done,0,log);assert(!log.includes('"level":"ERROR"'),log);
 writeFileSync(join(out,'result.json'),JSON.stringify({phases:[...phases],states},null,2));
 console.log(`Passed: timed E entry/exit, walking cancellation, pause, ${states.length} steps and nine authored-door/action views`);
}finally{
 clearTimeout(timeout);if(!exited){try{await command({op:'shutdown'});}catch{}await sleep(100);if(!exited)child.kill();}writeFileSync(join(out,'native.log'),log);slot.out();
}
