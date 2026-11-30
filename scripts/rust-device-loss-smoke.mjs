// Exclusive actual native device.destroy/recreation correctness; no FPS claims.
import {spawn} from 'node:child_process';
import {mkdirSync,writeFileSync,readFileSync,readdirSync,existsSync} from 'node:fs';
import {createServer} from 'node:net';
import {createHash} from 'node:crypto';
import {join,resolve} from 'node:path';
import assert from 'node:assert/strict';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..'),out=join(root,'docs/evidence/rust-stage9/device-loss',`${Date.now()}-${process.pid}`);
assert(!existsSync(out),'fresh evidence only');mkdirSync(out,{recursive:true});
const profile=join(out,'profile');
const slot=await checkIn('bench','Exclusive native GPU lifecycle correctness (no timing)');await slot.take();
const server=createServer();await new Promise(r=>server.listen(0,'127.0.0.1',r));const port=server.address().port;await new Promise(r=>server.close(r));
const child=spawn(join(root,'rust/target/release/sop-native.exe'),['--stream','--source-atmosphere','--scripted','--mute','--diagnostics','basic','--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--save-dir',profile,'--test-port',String(port),'--width','960','--height','640'],{cwd:root,windowsHide:true,env:{...process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
let log='',exited=false,confirmed=false,last;
const done=new Promise(resolve=>{child.on('error',error=>{exited=true;resolve({error:String(error)});});child.on('exit',(code,signal)=>{exited=true;resolve({code,signal});});});
child.stdout.on('data',b=>log+=b);child.stderr.on('data',b=>log+=b);
const sleep=ms=>new Promise(r=>setTimeout(r,ms)),trace=[],timer=setTimeout(()=>child.kill(),180000);
const call=async value=>{assert(confirmed&&!exited,'own native API must be confirmed before commands');const result=await send(value,port);last=result;return result;};
async function ready(label,generation=-1){const until=Date.now()+60000;while(Date.now()<until){assert(!exited,log);const s=await call({op:'status'});if(s.graphics?.ready&&!s.graphics.initializing&&s.graphics.generation>generation&&s.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted&&!s.save.busy){trace.push({label,state:s});return s;}await sleep(50);}throw Error(`native recovery timeout ${label}`);}
async function save(slotName){await call({op:'save',slot:slotName});const until=Date.now()+15000;while(Date.now()<until){const s=await call({op:'status'});if(!s.save.busy&&s.save.last_slot===slotName)return s;await sleep(30);}throw Error('save did not settle');}
function files(){return Object.fromEntries(readdirSync(profile,{withFileTypes:true}).filter(e=>e.isFile()).map(e=>{const data=readFileSync(join(profile,e.name));return[e.name,{bytes:data.length,sha256:createHash('sha256').update(data).digest('hex')}];}));}
function stable(s){return {game:s.game,progress:s.progress,handling:s.handling,registration:s.hatch_registration,ground:s.ground,level:s.level,cpu_bytes:s.streaming.cpu_bytes,wanted:s.streaming.wanted};}
try{
 const listenUntil=Date.now()+15000;while(Date.now()<listenUntil){assert(!exited,log);const plain=log.replace(/\x1b\[[0-9;]*m/g,'');if(plain.split('\n').some(l=>l.includes('native test API listening')&&l.includes(String(port)))){confirmed=true;break;}await sleep(30);}assert(confirmed,'child did not confirm binding its own port');
 let s=await ready('initial');assert.equal(s.handling,'physical');assert.equal(s.graphics.generation,0);assert(s.hatch_active&&s.detailed_avatar.gpu_ready);
 await call({op:'capture',path:join(out,'before-third.png')});s=await save('hand:42');const saved=files();assert(Object.keys(saved).length>0);
 for(const label of ['walking','driving','driving-repeat']){
  if(label==='driving'){
   s=await call({op:'place',x:3.7,y:-181,h:Math.PI/2,level:0});await call({op:'interact'});
   for(let i=0;i<240;i++){s=await call({op:'step',dt:1/60,input:{}});if(s.game.driving&&!s.game.boarding.play)break;}
   assert(s.game.driving&&!s.game.boarding.play,'ordinary timed entry did not finish');
  }
  s=await ready(`${label}-before`);const before=stable(s),generation=s.graphics.generation,beforeFiles=files();
  const request=await call({op:'gpu_destroy'});assert(request.destroy_requested);assert.equal(request.generation,generation);
  s=await ready(`${label}-after`,generation);assert.equal(s.graphics.generation,generation+1);assert.equal(s.graphics.last_fault.generation,generation);assert.equal(s.graphics.last_fault.callback.reason,'Destroyed');assert.equal(s.graphics.observed_lost,false);
  assert.deepEqual(stable(s),before,'graphics loss changed retained CPU player/world state');assert.deepEqual(files(),beforeFiles,'graphics loss changed existing save files');assert(s.hatch_active&&s.detailed_avatar.gpu_ready);assert(s.shared_lighting.atmosphere.ready);
  await call({op:'capture',path:join(out,`${label}-after-third.png`)});
 }
 const start=[s.game.car.x,s.game.car.y];for(let i=0;i<45;i++)s=await call({op:'step',dt:1/60,input:{throttle:.5}});assert(Math.hypot(s.game.car.x-start[0],s.game.car.y-start[1])>.01,'Physical driving did not resume');
 for(const view of ['overhead','eye','third']){await call({op:'view',view});await call({op:'capture',path:join(out,`recovered-${view}.png`)});}
 await call({op:'shutdown'});const exit=await done;assert.equal(exit.code,0,log);assert(!/panicked|uncaptured GPU error/i.test(log),log);
 writeFileSync(join(out,'result.json'),JSON.stringify({correctness_only:true,performance_qualified:false,trace,saved,after_shutdown_files:files(),final:s},null,2));console.log(`Passed actual native walking/driving GPU destruction/recovery, retained CPU world/player/manual save and resumed Physical controls; ${out}`);
}finally{
 clearTimeout(timer);if(!exited){if(confirmed)try{await send({op:'shutdown'},port);}catch{}await Promise.race([done,sleep(3000)]);if(!exited){child.kill();await Promise.race([done,sleep(3000)]);}}
 writeFileSync(join(out,'native.log'),log);writeFileSync(join(out,'last.json'),JSON.stringify({trace,last},null,2));slot.out();
}
