// Native formed pipeline, uploaded source motion packets and actual driving views.
// Builds may overlap this correctness check; this is never performance evidence.
import {spawn} from 'node:child_process';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..'),out=join(root,'docs/evidence/rust-stage8/hatch-smoke');mkdirSync(out,{recursive:true});
const source=readFileSync(join(root,'src/car.ts'),'utf8'),fixture=JSON.parse(readFileSync(join(root,'rust/tests/fixtures/hatch-gpu.json'),'utf8'));
const physicalStart=source.indexOf('const { front, rear, track } = axleFit;'),physicalEnd=source.indexOf('twist = clamp((fl - fr - rl + rr) / 4, -.12, .12);',physicalStart),phaseStart=source.indexOf('let travel = this.wheelTravel.get(c);'),phaseEnd=source.indexOf('roll.setXYZW(slot,',phaseStart),phaseStop=source.indexOf(';',phaseEnd)+1;
assert(physicalStart>=0&&physicalEnd>=0&&phaseStart>=0&&phaseEnd>=0,'source CarPool motion moved');
const run=new Function('c','fit','physical','roll','WHEEL_LEVEL','WHEEL_SHIFT','clamp',`const axleFit=fit,suspension=null,k='hatch|formed|street-wheels',STREET_SEDAN='sedan|coachwork|street-wheels',slot=0;let twist=0;${source.slice(physicalStart,physicalEnd+'twist = clamp((fl - fr - rl + rr) / 4, -.12, .12);'.length)}\n${source.slice(phaseStart,phaseStop)}`);
const fit={front:fixture.mounts[0],rear:fixture.mounts[8],track:2*Math.abs(fixture.mounts[2]),radius:fixture.mounts[1]};fit.wheelbase=fit.front-fit.rear;
let context,car;function reset(){context={springRotation:new THREE.Quaternion(),springEuler:new THREE.Euler(),wheelTravel:new WeakMap()};car={};}reset();
const close=(a,b,name)=>{assert.equal(a.length,b.length);for(let i=0;i<a.length;i++)assert(Math.abs(a[i]-b[i])<3e-5,`${name}[${i}]: ${a[i]} != ${b[i]}`);};
function check(s){assert(s.hatch_active);assert.equal(s.hatch_gpu_bytes,3202200);const c=s.game.car;
 Object.assign(car,{x:c.x,y:c.y,h:c.h,forwardSpeed:c.vx*Math.cos(c.h)+c.vy*Math.sin(c.h),mode:s.game.driving?'player':'loose',entryDriver:false});
 const roll=new THREE.InstancedBufferAttribute(new Float32Array(4),4),level={value:new THREE.Vector4()},shift={value:new THREE.Vector4()};
 run.call(context,car,fit,{steer:c.steer,travel:i=>c.travel[i]},roll,level,shift,THREE.MathUtils.clamp);
 close(s.hatch_pose.roll,[...roll.array],'source roll');close(s.hatch_pose.level,Float32Array.from(level.value.toArray()),'source wheel level');close(s.hatch_pose.shift,Float32Array.from(shift.value.toArray()),'source wheel shift');close(s.hatch_pose.doors,c.door?.slice(0,4)??[0,0,0,0],'source doors');
 assert.equal(s.hatch_registration,-roll.array[3]);assert(s.hatch_pose.paint.slice(0,3).every((v,i)=>Math.abs(v-fixture.paint[0].linear[i])<1e-6));
 const hour=Math.floor((s.progress.clock%86400)/3600),night=hour>=22||hour<6,on=night&&(s.game.driving||Math.hypot(c.vx,c.vy)>=.5);
 assert.equal(s.hatch_pose.paint[3],(on?16:0)+(c.braking&&s.game.driving?64:on?32:0));
}
const slot=await checkIn('game','Rust formed hatch source motion and native views');await slot.take();
const port=5800,child=spawn(join(root,'rust/target/release',process.platform==='win32'?'sop-native.exe':'sop-native'),['--stream','--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--at=1,-181.12','--test-port',String(port),'--scripted','--mute','--width','1920','--height','1080'],{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
let log='',exited=false;child.stdout.on('data',b=>log+=b);child.stderr.on('data',b=>log+=b);const done=new Promise((r,j)=>{child.on('error',j);child.on('exit',code=>{exited=true;r(code);});});
const sleep=ms=>new Promise(r=>setTimeout(r,ms)),command=v=>send(v,port),timeout=setTimeout(()=>child.kill(),120000),states=[];
async function step(input={}){const s=await command({op:'step',dt:1/60,input});check(s);assert(!s.blocked);states.push(s);return s;}
async function capture(name){for(const view of ['third','overhead','eye']){check(await command({op:'view',view}));await command({op:'capture',path:join(out,`${name}-${view}.png`)});}await command({op:'view',view:'third'});}
try{
 let s;const deadline=Date.now()+60000;while(Date.now()<deadline){if(exited)throw Error(log);try{s=await command({op:'status'});}catch{}if(s?.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted)break;await sleep(50);}assert(s?.ground_ready);check(s);await capture('parked');
 await command({op:'place',x:3.7,y:-181,h:Math.PI/2,level:0});reset();check(await command({op:'status'}));await command({op:'interact'});
 for(let i=0;i<240;i++){s=await step();if(s.game.driving&&!s.game.boarding.play)break;}assert(s.game.driving&&!s.game.boarding.play);
 for(let i=0;i<120;i++)s=await step({throttle:1});const before=s.hatch_pose.roll.slice(0,2);
 for(let i=0;i<30;i++)s=await step({throttle:1,steer:.3});assert(Math.abs(s.game.car.steer)>.02);assert(Math.abs(s.hatch_pose.roll[2])>.001);assert(s.game.distance_driven>3);assert.notDeepEqual(s.hatch_pose.roll.slice(0,2),before);await capture('steering');
 for(let i=0;i<25;i++)s=await step({throttle:-1});assert(s.game.car.braking);await capture('braking');
 await command({op:'pause',value:true});const paused=await command({op:'status'});for(let i=0;i<5;i++)s=await step({throttle:1,steer:1});assert.deepEqual(s.hatch_pose.roll,paused.hatch_pose.roll);assert.deepEqual(s.hatch_pose.level,paused.hatch_pose.level);
 await command({op:'shutdown'});assert.equal(await done,0,log);assert(!log.includes('"level":"ERROR"'),log);
 writeFileSync(join(out,'result.json'),JSON.stringify({states},null,2));console.log(`Passed: native formed GPU execution, ${states.length} source wheel/door/paint packets, Physical steering/braking, pause and nine views`);
}finally{clearTimeout(timeout);if(!exited){child.kill();await Promise.race([done,sleep(1000)]);}writeFileSync(join(out,'native.log'),log);slot.out();}
