// Native Stage 2 driver: actual window, shared typed commands, no JavaScript simulation.
import {spawn} from 'node:child_process';
import {command as nativeCommand} from './rust-control.mjs';
import {mkdirSync,writeFileSync,readFileSync} from 'node:fs';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import {checkIn} from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..');const args=process.argv.slice(2);const live=args.includes('--live');
const duration=Number(args.find(a=>a.startsWith('--seconds='))?.split('=')[1]||600);
const port=Number(args.find(a=>a.startsWith('--port='))?.split('=')[1]||5787);
const binary=resolve(args.find(a=>a.startsWith('--binary='))?.slice(9)||join(root,'rust/target/debug',process.platform==='win32'?'sop-native.exe':'sop-native'));
const out=join(root,'screenshots/rust-stage2');mkdirSync(out,{recursive:true});
const slot=await checkIn('game','Rust TPV walk/drive acceptance');await slot.take();
const child=spawn(binary,['--test-port',String(port),...(live?[]:['--scripted']),'--mute','--width','1920','--height','1080'],{cwd:join(root,'rust'),env:{...process.env,RUST_LOG:'sop_native=info,sop_app=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
let log='';child.stdout.on('data',b=>{log+=b;});child.stderr.on('data',b=>{log+=b;});
let exited=false;child.on('exit',()=>{exited=true;});
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const command=value=>nativeCommand(value,port);
const frames=[];
async function step(input={},count=1){let s;for(let i=0;i<count;i++)s=await command({op:'step',dt:1/60,input});if(s)frames.push(s);return s;}
async function shot(name){return command({op:'capture',path:join(out,`${name}.png`)});}
const route=[[-1,47],[-62,40],[-62,-96],[-1,-96]];
let segment=0;
function controller(s){
 const c=s.game.car,speed=Math.hypot(c.vx,c.vy);let a=segment===0?route.at(-1):route[segment-1],b=route[segment];
 let dx=b[0]-a[0],dy=b[1]-a[1],len=Math.hypot(dx,dy),t=Math.max(0,Math.min(1,((c.x-a[0])*dx+(c.y-a[1])*dy)/(len*len)));
 if(t>.98&&Math.hypot(c.x-b[0],c.y-b[1])<7){segment=(segment+1)%route.length;return controller(s);}
 let left=6,at=[a[0]+dx*t,a[1]+dy*t],index=segment;
 for(let k=0;k<route.length;k++){const end=route[index],d=Math.hypot(end[0]-at[0],end[1]-at[1]);if(d>=left){at=[at[0]+(end[0]-at[0])*left/d,at[1]+(end[1]-at[1])*left/d];break;}left-=d;at=end;index=(index+1)%route.length;}
 const distance=Math.hypot(at[0]-c.x,at[1]-c.y),err=Math.atan2(Math.sin(Math.atan2(at[1]-c.y,at[0]-c.x)-c.h),Math.cos(Math.atan2(at[1]-c.y,at[0]-c.x)-c.h));
 const curvature=2*Math.sin(err)/Math.max(3,distance),range=Math.min(Math.atan(2.42/5.28),.065+Math.atan(2.42*12/(speed*speed+1)));
 return {throttle:Math.max(-1,Math.min(1,((Math.abs(err)>.3?2:3.5)-speed)*.8)),steer:Math.max(-1,Math.min(1,(Math.atan(2.42*curvature)+.0027*speed*speed*curvature)/range))};
}
let result={};
try{
 let ready;const start=Date.now();while(Date.now()-start<90000){if(exited)throw Error(log);try{ready=await command({op:'status'});if(ready.ready)break;}catch{}await sleep(250);}assert(ready?.ready,'native MVP did not become ready');await assert.rejects(command({op:'input',input:{throttle:2}}));
 if(live){
   // Real-time acceptance traverses under the ordinary frame loop, not fast-forward steps.
   await command({op:'input',input:{throttle:1}});await sleep(650);await command({op:'input',input:{}});await command({op:'orbit',yaw:1,pitch:0});await sleep(1000);await shot('live-walking');await command({op:'interact'});segment=0;let maxDamage=0;const start=Date.now();let last=0;let s=await command({op:'status'});
   while(Date.now()-start<duration*1000){await command({op:'input',input:controller(s)});await sleep(80);s=await command({op:'status'});assert(!s.blocked&&Number.isFinite(s.ground),'live ground gap');maxDamage=Math.max(maxDamage,s.game.car.damage);if(Date.now()-start-last>15000){last=Date.now()-start;console.log(`live ${(last/1000).toFixed(0)}s: ${s.game.car.x.toFixed(1)},${s.game.car.y.toFixed(1)} ${Math.hypot(s.game.car.vx,s.game.car.vy).toFixed(1)}m/s, collisions ${s.game.collisions}`);writeFileSync(join(out,'live-progress.json'),JSON.stringify(s));}}
   await command({op:'input',input:{handbrake:true}});await shot('live-final');assert(s.game.distance_walked>1&&s.game.distance_driven>duration*1.5,'live route did not move enough');result={durationSeconds:(Date.now()-start)/1000,state:s,maxDamage};
 }else{
   await command({op:'place',x:7,y:-184,h:Math.PI/2});await command({op:'orbit',yaw:Math.PI/2,pitch:0});await shot('camera-wall');const cam=await command({op:'status'});assert(cam.camera.eye[0]<10.1&&!cam.camera_blocked,'camera did not retract safely');await command({op:'reset'});await shot('walk-start');let s=await step({throttle:1},45);assert(s.game.distance_walked>1,'walk did not move');
   await command({op:'interact'});assert((await command({op:'status'})).game.driving,'did not enter');
   s=await step({throttle:1},180);assert(s.game.car.vy>2,'car did not accelerate');await shot('driving');
   s=await step({throttle:-1},180);assert(s.game.car.vy<-.3,'brake/reverse failed');await step({handbrake:true},180);await shot('reverse-stop');
   const paused=await command({op:'pause',value:true});const after=await step({throttle:1},30);assert.deepEqual(after.game.car,paused.game.car,'pause advanced vehicle');await command({op:'pause',value:false});
   await command({op:'view',view:'overhead'});await shot('overhead');await command({op:'view',view:'eye'});await shot('eye');await command({op:'view',view:'third'});
   await command({op:'place',x:0,y:-179,h:0,driving:true});s=await step({throttle:1},240);assert(s.game.collisions>0,'wall collision did not occur');await shot('wall-collision');
   await step({handbrake:true},240);await command({op:'interact'});assert(!(await command({op:'status'})).game.driving,'did not exit');await shot('exit');
   await command({op:'reset'});await command({op:'place',x:-1,y:-179,h:Math.PI/2,driving:true});segment=0;const begin=await command({op:'status'});
   for(let frame=0;frame<60*180;frame++){let s=frame===0?begin:frames.at(-1);s=await step(controller(s));if(frame%600===0)console.log(`route ${frame/60}s: segment ${segment}, ${s.game.car.x.toFixed(1)},${s.game.car.y.toFixed(1)}, collisions ${s.game.collisions}`);assert(!s.blocked,'route entered blocked ground');}
   s=frames.at(-1);assert(s.game.distance_driven>200,'route did not cover distance');await shot('route');result={state:s,route,trace:frames.filter((_,i)=>i%30===0)};
 }
 result.metrics=await command({op:'metrics'});assert(!log.includes('"level":"ERROR"'),log);writeFileSync(join(out,live?'live.json':'acceptance.json'),JSON.stringify(result,null,2));console.log('Native acceptance passed');
}finally{try{await command({op:'shutdown'});}catch{}if(!exited)child.kill();writeFileSync(join(out,live?'live.log':'acceptance.log'),log);slot.out();}
