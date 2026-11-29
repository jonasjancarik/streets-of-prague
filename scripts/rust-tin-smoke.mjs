// Native Praha TIN integration; geometry correctness remains separate from timing claims.
import {spawn} from 'node:child_process';
import {mkdirSync,writeFileSync,readFileSync} from 'node:fs';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..'),out=join(root,'docs/evidence/rust-stage4/tin-smoke');
mkdirSync(out,{recursive:true});
const slot=await checkIn('game','Rust Praha TIN integration');await slot.take();
const binary=join(root,'rust/target/release',process.platform==='win32'?'sop-native.exe':'sop-native'),port=5795;
const child=spawn(binary,['--stream','--data',join(root,'public/data/praha_now'),'--assets',join(root,'public'),'--at=130,-221','--test-port',String(port),'--scripted','--mute','--width','1920','--height','1080','--metrics-out',join(out,'metrics.json')],{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
let exited=false,log='';child.stdout.on('data',b=>{log+=b;});child.stderr.on('data',b=>{log+=b;});
const done=new Promise((resolve,reject)=>{child.on('error',reject);child.on('exit',code=>{exited=true;resolve(code);});});
const timeout=setTimeout(()=>child.kill(),120000),sleep=ms=>new Promise(r=>setTimeout(r,ms));
const command=v=>send(v,port);let ready;
try{
  const start=Date.now();let last=0;
  while(Date.now()-start<90000){
    if(exited)throw Error(log);
    try{ready=await command({op:'status'});}catch{}
    if(ready?.streaming?.failed)throw Error(JSON.stringify(ready));
    if(ready?.ground_ready&&ready.streaming.coarse_ready===ready.streaming.wanted&&ready.streaming.pending_jobs===0)break;
    if(Date.now()-last>10000){last=Date.now();console.log(JSON.stringify(ready?.streaming??'loading first TIN tile'));}
    await sleep(150);
  }
  assert(ready?.ground_ready&&ready.streaming.coarse_ready===ready.streaming.wanted,'TIN neighborhood did not converge');
  assert(!ready.blocked,'selected road start is blocked');
  await command({op:'place',x:130,y:-221,h:3,driving:true});
  let s;for(let i=0;i<60;i++)s=await command({op:'step',dt:1/60,input:{throttle:1}});
  assert(s.game.distance_driven>1&&!s.blocked&&Number.isFinite(s.ground));assert.equal(s.handling,'physical');
  for(const view of ['third','overhead','eye']){await command({op:'view',view});await command({op:'capture',path:join(out,`${view}.png`)});}
  await command({op:'shutdown'});assert.equal(await done,0,log);assert(!log.includes('"level":"ERROR"'),log);
  const metrics=JSON.parse(readFileSync(join(out,'metrics.json')));
  assert(metrics.startup.some(e=>e.name.endsWith('.tin.bin.gz')),'native did not read declared TIN payloads');
  writeFileSync(join(out,'result.json'),JSON.stringify({ready,final:s},null,2));
  console.log(`Passed: ${ready.streaming.coarse_ready} Praha TIN tiles, Physical movement and three camera views`);
}finally{
  clearTimeout(timeout);if(!exited){try{await command({op:'shutdown'});}catch{}await sleep(100);if(!exited)child.kill();}
  writeFileSync(join(out,'native.log'),log);slot.out();
}
