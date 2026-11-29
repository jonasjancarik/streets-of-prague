// Integrated native controls/action rendering. Correctness captures are not timings.
import './offline-city.mjs';
import {spawn} from 'node:child_process';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
const {jumpHeight}=await import('../src/figures.ts');
const root=resolve(import.meta.dirname,'..'),out=join(root,'docs/evidence/rust-stage5/player-smoke');
mkdirSync(out,{recursive:true});
const slot=await checkIn('game','Rust source walking controls and named jump');await slot.take();
const port=5799,child=spawn(join(root,'rust/target/release',process.platform==='win32'?'sop-native.exe':'sop-native'),['--stream','--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--at=132,-23.77','--test-port',String(port),'--scripted','--mute','--width','1920','--height','1080'],{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
let log='',exited=false;child.stdout.on('data',b=>{log+=b;});child.stderr.on('data',b=>{log+=b;});
const done=new Promise((resolve,reject)=>{child.on('error',reject);child.on('exit',code=>{exited=true;resolve(code);});});
const sleep=ms=>new Promise(r=>setTimeout(r,ms)),command=async v=>{const s=await send(v,port);assert(!s.error,JSON.stringify(s));return s;},timeout=setTimeout(()=>child.kill(),120000),states=[];
const step=async input=>{const s=await command({op:'step',dt:1/60,input});assert(!s.blocked&&s.ground_ready);assert.equal(s.handling,'physical');states.push(s);return s;};
async function capture(name){
 for(const view of ['third','overhead','eye']){
   await command({op:'view',view});const path=join(out,`${name}-${view}.png`);await command({op:'capture',path});
   const meta=JSON.parse(readFileSync(path.replace(/\.png$/,'.json'))),actor=meta.foreground.actors[0];
   const action=actor.animation.action;
   if(name==='jump')assert.equal(action.name,'jump');
   else assert(action.name==='run'||(action.from==='run'&&action.w>.95),'source gait did not blend into run');
   assert(meta.actor_texture_gpu_bytes>12000000,'required named action bank missing');
 }
 await command({op:'view',view:'third'});
}
try{
 const begin=Date.now();let s;
 while(Date.now()-begin<60000){if(exited)throw Error(log);try{s=await send({op:'status'},port);}catch{}if(s?.streaming?.failed)throw Error(JSON.stringify(s.tile_errors));if(s?.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted)break;await sleep(100);}
 assert(s?.ground_ready,'player neighborhood did not converge');
 const h=Math.atan2(13.75,337.61),x=132,y=-26.02+(132-76.67)*13.75/337.61;
 s=await command({op:'place',x,y,h,level:1});
 for(let i=0;i<20;i++)s=await step({steer:1});
 assert.equal(s.game.walker.h,h,'street-view steering should strafe without turning');
 assert(s.game.walker.vy>.5,'left strafe did not produce sideways map velocity');
 // Source pending look is consumed by a simulation step, then movement uses it.
 await command({op:'orbit',yaw:.2,pitch:0});s=await step({});assert(Math.abs(s.game.walker.h-(h+.2))<1e-12);
 s=await command({op:'place',x,y,h,level:1});
 for(let i=0;i<100;i++)s=await step({throttle:1,run:true});
 assert(s.game.walker.speed>6,'source run speed not reached');await capture('run');
 s=await step({throttle:1,run:true,jump:true});let peak=0;
 for(let i=0;i<90;i++){
   const w=s.game.walker;
   if(w.animation.name==='jump')assert(Math.abs(w.z-jumpHeight(w.animation.t,1.1))<1e-10,'jump differs from captured source curve');
   peak=Math.max(peak,w.z);
   if(i===22){assert(w.z>.5,'jump capture missed arc');await capture('jump');
     await command({op:'pause',value:true});const before=s.game.walker;
     const paused=await step({throttle:1,jump:true});assert.deepEqual(paused.game.walker,before,'pause advanced player action');
     await command({op:'pause',value:false});
   }
   s=await step({throttle:1,run:true});
 }
 assert(peak>1&&s.game.walker.z===0,'jump did not finish on the bridge');
 assert.notEqual(s.game.walker.animation.name,'jump','one-step jump unexpectedly retriggered');
 assert.equal(s.game.collisions,0);assert.equal(s.level,1);
 await command({op:'shutdown'});assert.equal(await done,0,log);assert(!log.includes('"level":"ERROR"'),log);
 writeFileSync(join(out,'result.json'),JSON.stringify({peak,states},null,2));
 console.log(`Passed: ${states.length} source control/jump steps, pause preservation and six named-action views`);
}finally{
 clearTimeout(timeout);if(!exited){try{await command({op:'shutdown'});}catch{}await sleep(100);if(!exited)child.kill();}
 writeFileSync(join(out,'native.log'),log);slot.out();
}
