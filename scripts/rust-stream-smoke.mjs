// Real native streaming, cancellation, recovery and view checks. No JS simulation.
import {spawn} from 'node:child_process';
import {createServer} from 'node:http';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import {gunzipSync} from 'node:zlib';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';

const root=resolve(import.meta.dirname,'..');
const binary=resolve(root,process.argv[2]??`rust/target/release/sop-native${process.platform==='win32'?'.exe':''}`);
const out=join(root,'docs/evidence/rust-stage4/stream-smoke');
mkdirSync(out,{recursive:true});
const slot=await checkIn('game','Rust streamed tile cancellation and recovery');
await slot.take();
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
let faults=true,delay=true,exited=false,log='';
const requests=[],states=[];
const server=createServer((req,res)=>{
  const path=new URL(req.url,'http://localhost').pathname;
  if(!/^\/(index\.json|tiles\/\d+_\d+\.(json|height\.bin\.gz|levels\.bin\.gz|ipr\.bin\.gz))$/.test(path)){
    res.writeHead(404).end();return;
  }
  requests.push({path,at:Date.now()});
  const respond=()=>{
    if(faults&&path==='/tiles/1_2.height.bin.gz'){res.writeHead(404).end();return;}
    if(faults&&path==='/tiles/2_2.height.bin.gz'){res.end(Buffer.from([0,1,2]));return;}
    if(faults&&path==='/tiles/3_2.levels.bin.gz'){res.writeHead(404).end();return;}
    try{res.end(readFileSync(join(root,'public/data/ujezd_now',path.slice(1))));}
    catch{res.writeHead(404).end();}
  };
  if(delay&&path.endsWith('.json')&&path!=='/index.json'&&path!=='/tiles/2_1.json')setTimeout(respond,500);
  else respond();
});
await new Promise(r=>server.listen(0,'127.0.0.1',r));
const port=5794;
const child=spawn(binary,['--stream','--data',`http://127.0.0.1:${server.address().port}`,'--assets',join(root,'public'),'--test-port',String(port),'--scripted','--mute','--width','1920','--height','1080','--metrics-out',join(out,'metrics.json')],{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
child.stdout.on('data',b=>{log+=b;});child.stderr.on('data',b=>{log+=b;});
const done=new Promise((resolve,reject)=>{child.on('error',reject);child.on('exit',code=>{exited=true;resolve(code);});});
const command=v=>send(v,port);
const timeout=setTimeout(()=>child.kill(),120000);
async function until(predicate,label){
  const start=Date.now();
  while(Date.now()-start<45000){
    if(exited)throw Error(`native exited: ${log}`);
    let s;try{s=await command({op:'status'});}catch{await sleep(100);continue;}
    if(s.streaming){states.push(s.streaming);assert(s.streaming.wanted<=49&&s.streaming.pending_jobs<=2);assert(s.streaming.cpu_bytes<=768*1024*1024&&s.streaming.gpu_bytes<=512*1024*1024);}
    if(predicate(s))return s;
    await sleep(100);
  }
  throw Error(`timed out: ${label}`);
}
try{
  await until(s=>s.ready&&s.streaming?.pending_jobs>0,'initial tile jobs');
  await command({op:'travel',x:500,y:480,h:Math.PI/2});
  await command({op:'travel',x:2.7,y:-184,h:Math.PI/2});
  await until(s=>s.streaming?.stale_results>0,'superseded completion');
  delay=false;
  const failed=await until(s=>s.streaming?.failed>=3,'missing/corrupt height and missing required level rejection');
  assert(failed.tile_errors.some(e=>e.error.includes('required level height payload')),'missing level payload did not fail explicitly');
  faults=false;
  await command({op:'retry_tiles'});
  const ready=await until(s=>s.ground_ready&&s.streaming?.required_missing===0&&s.streaming.pending_jobs===0&&s.streaming.failed===0&&s.streaming.coarse_ready===s.streaming.wanted,'all wanted tiles converge after retry');
  assert(!ready.blocked&&Number.isFinite(ready.ground));
  const fixture=JSON.parse(gunzipSync(readFileSync(join(root,'rust/tests/fixtures/levels.json.gz')))),probes=[];
  for(const c of fixture.cases.filter(c=>c.name.startsWith('ujezd-'))){
    const w=Math.ceil((c.box[2]-c.box[0])*2),h=Math.ceil((c.box[3]-c.box[1])*2);
    for(let k=0;k<c.structures.length;k++){
      const on=(x,y)=>{const i=Math.floor((x-c.box[0])*2),j=Math.floor((c.box[3]-y)*2);return i>=0&&j>=0&&i<w&&j<h&&c.masks[k][j*w+i]>0;};
      const samples=c.samples[k].filter(([x,y,side,z])=>side===null&&z!==null&&[-.6,.6].every(dx=>[-.6,.6].every(dy=>on(x+dx,y+dy)))).slice(0,20);
      for(const [x,y,,z]of samples){const s=await command({op:'surface',x,y,level:c.structures[k].level});assert(s.ready&&s.layers.some(l=>l.level===s.level));assert(Math.abs(s.level_height-z)<1e-8,`${c.name}: ${s.level_height} != ${z}`);assert.equal(s.cell,0);probes.push({source:c.name,expected:z,state:s});}
    }
  }
  assert(probes.length>=10,'too few interior native level probes');
  for(let i=0;i<45;i++)await command({op:'step',dt:1/60,input:{throttle:1}});
  let s=await command({op:'interact'});assert(s.game.driving);
  for(let i=0;i<180;i++)s=await command({op:'step',dt:1/60,input:{throttle:1}});
  assert(s.game.distance_driven>5&&!s.blocked,'streamed car failed to move safely');
  assert.equal(s.handling,'physical');
  for(const view of ['third','overhead','eye']){
    await command({op:'view',view});
    await command({op:'capture',path:join(out,`${view}.png`)});
  }
  await assert.rejects(command({op:'travel',x:100000,y:100000,h:0}));
  await command({op:'shutdown'});
  assert.equal(await done,0,log);
  assert(!log.includes('"level":"ERROR"'),log);
  const metrics=JSON.parse(readFileSync(join(out,'metrics.json')));
  assert(metrics.frames.length>60);
  assert(metrics.frames.some(f=>f.draw.world_draws>0),'no streamed indexed geometry rendered');
  assert(metrics.frames.every(f=>f.draw.upload_bytes<=4*1024*1024+512*1024),'upload budget exceeded (including HUD/poses)');
  writeFileSync(join(out,'result.json'),JSON.stringify({ready,final:s,requests,states,probes},null,2));
  console.log(`Passed: ${ready.streaming.coarse_ready} tiles, ${ready.streaming.stale_results} stale results rejected; three payload failures/retry, ${probes.length} source level probes, driving and three views`);
}finally{
  clearTimeout(timeout);
  if(!exited){try{await command({op:'shutdown'});}catch{}await sleep(100);if(!exited)child.kill();}
  writeFileSync(join(out,'native.log'),log);
  await new Promise(r=>server.close(r));
  slot.out();
}
