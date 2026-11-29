// Real Divadelni underpass: ordinary entry/exit, Physical suspension, source
// heights, view policy and captures. This correctness run is not a benchmark.
import './offline-city.mjs';
import {spawn} from 'node:child_process';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import {decodeLevels,heightSampler,withRamps} from '../src/terrain.ts';
import {withMagistrala} from '../src/magistrala.ts';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..'),map=join(root,'public/data/ujezd_now'),out=join(root,'docs/evidence/rust-stage4/tunnels-smoke');
mkdirSync(out,{recursive:true});
const index=JSON.parse(readFileSync(join(map,'index.json'))),tile=JSON.parse(readFileSync(join(map,'tiles/4_2.json'))),sIndex=tile.structures.findIndex(s=>s.kind==='tunnel'),structure=tile.structures[sIndex];
const b=gunzipSync(readFileSync(join(map,'tiles/4_2.levels.bin.gz'))),ab=b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),{n,step}=index.terrain,ref=index.iprRef??180;
const sample=withMagistrala(withRamps(heightSampler(decodeLevels(ab,n,tile.structures.length,ref)[sIndex],tile.box,n,step),structure.ramps,ref),tile.magistrala??[],structure.level,ref);
const way=tile.drive.find(e=>e.tunnel&&e.level===structure.level).pts,[a,bp]=way,h=Math.atan2(bp[1]-a[1],bp[0]-a[0]),direction=[Math.cos(h),Math.sin(h)],point=d=>({x:a[0]+direction[0]*d,y:a[1]+direction[1]*d});
const continuation=tile.drive.find(e=>!e.tunnel&&Math.hypot(e.pts[0][0]-bp[0],e.pts[0][1]-bp[1])<.1).pts;
const slot=await checkIn('game','Rust tunnel walking and Physical driving');await slot.take();
const port=5798,child=spawn(join(root,'rust/target/release',process.platform==='win32'?'sop-native.exe':'sop-native'),['--stream','--data',map,'--assets',join(root,'public'),'--at=487,-28','--test-port',String(port),'--scripted','--mute','--width','1920','--height','1080','--metrics-out',join(out,'metrics.json')],{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
let log='',exited=false;child.stdout.on('data',b=>{log+=b;});child.stderr.on('data',b=>{log+=b;});
const done=new Promise((resolve,reject)=>{child.on('error',reject);child.on('exit',code=>{exited=true;resolve(code);});});
const sleep=ms=>new Promise(r=>setTimeout(r,ms)),command=v=>send(v,port),timeout=setTimeout(()=>child.kill(),120000),states=[],probes=[];
async function ready(){
 const start=Date.now();let s;
 while(Date.now()-start<60000){if(exited)throw Error(log);try{s=await command({op:'status'});}catch{}if(s?.streaming?.failed)throw Error(JSON.stringify(s.tile_errors));if(s?.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted)return s;await sleep(100);}
 throw Error('tunnel neighborhood did not converge');
}
function verify(s,driving){
 const p=driving?s.game.car:s.game.walker;assert.equal(s.handling,'physical');assert(!s.blocked&&s.ground_ready);
 if(s.level===structure.level)assert(Math.abs(s.ground-sample(p.x,p.y))<1e-8,`source tunnel height mismatch ${s.ground} vs ${sample(p.x,p.y)}`);
 states.push({driving,level:s.level,x:p.x,y:p.y,ground:s.ground,terrain:s.terrain,collisions:s.game.collisions});
}
try{
 await ready();
 for(let d=-28;d<58;d+=1){const p=point(d),s=await command({op:'surface',...p,level:structure.level});probes.push({d,...p,state:s});}
 writeFileSync(join(out,'probes.json'),JSON.stringify(probes,null,2));
 const deep=probes.filter(p=>p.state.level_height!==null&&p.state.terrain-p.state.level_height>3);
 assert(deep.length,'no covered tunnel along mapped way');
 const start=probes.find(p=>p.d<deep[0].d&&p.state.level_height!==null&&Math.abs(p.state.level_height-p.state.terrain)<1.2&&p.state.cell===0);
 assert(start,'no connected ground approach');
 const finish=probes.find(p=>p.d>deep.at(-1).d&&p.state.level_height!==null&&Math.abs(p.state.level_height-p.state.terrain)<1.2&&p.state.cell===0);
 assert(finish,'no connected ground exit');
 const outside=probes.find(p=>p.d>finish.d&&p.state.level_height===null&&p.state.base_cell===0);
 assert(outside,'no safe ground beyond level footprint');
 for(const driving of [false,true]){
   let s=await command({op:'place',x:start.x,y:start.y,h,driving,level:0}),entered=false,captured=false;
   verify(s,driving);
   for(let i=0;i<1800;i++){
     const actor=driving?s.game.car:s.game.walker,distance=(actor.x-a[0])*direction[0]+(actor.y-a[1])*direction[1];
     let steer=0;
     // The mapped street bends east immediately beyond the mouth. Follow its
     // actual continuation rather than extending the tunnel axis into a wall.
     if(distance>Math.hypot(bp[0]-a[0],bp[1]-a[1])-4){
       const [p,q]=continuation,dx=q[0]-p[0],dy=q[1]-p[1],length=Math.hypot(dx,dy),along=Math.max(0,Math.min(length,((actor.x-p[0])*dx+(actor.y-p[1])*dy)/length));
       const target=Math.min(length,along+4),desired=Math.atan2(p[1]+dy*target/length-actor.y,p[0]+dx*target/length-actor.x),error=Math.atan2(Math.sin(desired-actor.h),Math.cos(desired-actor.h));
       steer=Math.max(-1,Math.min(1,error*2));
     }
     if(!driving && steer!==0){await command({op:'orbit',yaw:steer/2,pitch:0});steer=0;}
     s=await command({op:'step',dt:1/60,input:{throttle:driving?0.4:1,steer,run:!driving}});
     if(i%15===0)verify(s,driving);
     if(s.game.collisions&&!states.some(p=>p.collisions)){writeFileSync(join(out,'collision.json'),JSON.stringify({driving,step:i,state:s,states},null,2));}
     const p=driving?s.game.car:s.game.walker,d=(p.x-a[0])*direction[0]+(p.y-a[1])*direction[1];
     if(s.level===structure.level){entered=true;}
     if(!captured&&s.level===structure.level&&s.terrain-s.ground>3){
       for(const view of ['third','overhead','eye']){
         await command({op:'view',view});const path=join(out,`${driving?'drive':'walk'}-${view}.png`);await command({op:'capture',path});
         const meta=JSON.parse(readFileSync(path.replace(/\.png$/,'.json')));
         assert.equal(meta.tunnel_texture_gpu_bytes,8388600);assert.equal(meta.tunnel_preparation_chain_bytes,8388600);
         assert(meta.world_material_chunks[1]>0&&meta.world_material_chunks[2]>0,'lining material families lost before GPU readiness');
       }
       await command({op:'view',view:'third'});captured=true;
     }
     if(d>outside.d+0.5)break;
   }
   verify(s,driving);assert(entered&&captured,'actor did not enter covered tunnel');assert.equal(s.game.collisions,0,'tunnel route collided');
   const p=driving?s.game.car:s.game.walker;assert((p.x-a[0])*direction[0]+(p.y-a[1])*direction[1]>finish.d,'actor failed to exit tunnel');
   assert.equal(s.level,0,'actor did not return to ordinary ground beyond tunnel');
 }
 await command({op:'shutdown'});assert.equal(await done,0,log);assert(!log.includes('"level":"ERROR"'),log);
 const metrics=JSON.parse(readFileSync(join(out,'metrics.json')));assert(metrics.frames.some(f=>f.draw.world_hidden>0),'view policy never hid bore/lining chunks');
 writeFileSync(join(out,'result.json'),JSON.stringify({built:index.built,states,start,finish,outside},null,2));
 console.log(`Passed: ordinary tunnel walking and Physical driving, ${states.length} layer/source-height checks and six views`);
}finally{
 clearTimeout(timeout);if(!exited){try{await command({op:'shutdown'});}catch{}await sleep(100);if(!exited)child.kill();}
 writeFileSync(join(out,'native.log'),log);slot.out();
}
