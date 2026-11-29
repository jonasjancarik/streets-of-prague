// Real native retaining-wall/parapet views from both sides of a surveyed dry step.
// This is a geometry/lifecycle check; screenshot work is excluded from benchmarks.
import './offline-city.mjs';
import {spawn} from 'node:child_process';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import {decodeHeights,pointLabels,terraceAt,flatTerraces,heightSampler,stepLineIndex,lineReach} from '../src/terrain.ts';
import {stepEdges} from '../src/stepEdges.ts';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..'),out=join(root,'docs/evidence/rust-stage4/steps-smoke'),map=join(root,'public/data/ujezd_now');
mkdirSync(out,{recursive:true});
const index=JSON.parse(readFileSync(join(map,'index.json'))),tile=JSON.parse(readFileSync(join(map,'tiles/1_2.json'))),b=gunzipSync(readFileSync(join(map,'tiles/1_2.height.bin.gz')));
const ab=b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),{n,step}=index.terrain,ref=index.iprRef??180,unit=index.terrain.unit??.1;
const height=heightSampler(decodeHeights(ab,n,ref,unit),tile.box.slice(0,2),n,step,pointLabels(ab,n),terraceAt(tile.terraces),flatTerraces(tile.terraces,ref),stepLineIndex(tile.stepLines??[],ref,lineReach(step),unit));
const candidates=stepEdges(tile.terraces,tile.areas.water??[],height,tile.box,[]).filter(e=>!e.wet&&e.drop>3).sort((a,b)=>b.drop-a.drop);
assert(candidates.length,'reference tile has no tall dry steps');
const slot=await checkIn('game','Rust surveyed terrain-step views');await slot.take();
const port=5796,child=spawn(join(root,'rust/target/release',process.platform==='win32'?'sop-native.exe':'sop-native'),['--stream','--data',map,'--assets',join(root,'public'),'--at=-250,100','--test-port',String(port),'--scripted','--mute','--width','1920','--height','1080','--metrics-out',join(out,'metrics.json')],{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
let log='',exited=false;child.stdout.on('data',b=>{log+=b;});child.stderr.on('data',b=>{log+=b;});
const done=new Promise((resolve,reject)=>{child.on('error',reject);child.on('exit',code=>{exited=true;resolve(code);});});
const sleep=ms=>new Promise(r=>setTimeout(r,ms)),command=v=>send(v,port),timeout=setTimeout(()=>child.kill(),120000);
try{
  let ready;const start=Date.now();
  while(Date.now()-start<90000){
    if(exited)throw Error(log);
    try{ready=await command({op:'status'});}catch{}
    if(ready?.streaming?.failed)throw Error(JSON.stringify(ready));
    if(ready?.ground_ready&&ready.streaming.coarse_ready===ready.streaming.wanted&&!ready.streaming.pending_jobs)break;
    await sleep(150);
  }
  assert(ready?.ground_ready&&ready.streaming.coarse_ready===ready.streaming.wanted,'step neighborhood did not converge');
  let selected,upper,lower;
  for(const e of candidates){
    const x=(e.a[0]+e.b[0])/2,y=(e.a[1]+e.b[1])/2;
    try{
      upper=await command({op:'place',x:x+e.nx*3,y:y+e.ny*3,h:Math.atan2(-e.ny,-e.nx)});
      lower=await command({op:'place',x:x-e.nx*3,y:y-e.ny*3,h:Math.atan2(e.ny,e.nx)});
      if(upper.ground-lower.ground<2.5)continue;
      // The high-side guard must be solid; source crossing openings are excluded
      // by this observation rather than assuming every outline has a parapet.
      await assert.rejects(command({op:'place',x:x+e.nx*.25,y:y+e.ny*.25,h:0}));
      selected={edge:e,x,y};break;
    }catch{}
  }
  assert(selected,'no accessible dry step with a guarded high side found');
  const {edge:e,x,y}=selected,states=[];
  for(const side of ['lower','upper']){
    const sign=side==='upper'?1:-1;
    const state=await command({op:'place',x:x+e.nx*3*sign,y:y+e.ny*3*sign,h:Math.atan2(-e.ny*sign,-e.nx*sign)});
    assert(!state.blocked&&state.ground_ready);assert.equal(state.handling,'physical');states.push({side,state});
    for(const view of ['third','overhead','eye']){await command({op:'view',view});await command({op:'capture',path:join(out,`${side}-${view}.png`)});}
  }
  await command({op:'shutdown'});assert.equal(await done,0,log);assert(!log.includes('"level":"ERROR"'),log);
  writeFileSync(join(out,'result.json'),JSON.stringify({built:index.built,selected,upper,lower,states},null,2));
  console.log(`Passed: guarded dry step at ${x.toFixed(2)},${y.toFixed(2)}, ${(upper.ground-lower.ground).toFixed(2)} m relief; six views`);
}finally{
  clearTimeout(timeout);if(!exited){try{await command({op:'shutdown'});}catch{}await sleep(100);if(!exited)child.kill();}
  writeFileSync(join(out,'native.log'),log);slot.out();
}
