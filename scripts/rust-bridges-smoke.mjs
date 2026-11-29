// Real native bridge travel through a tile boundary, with independent source
// heights and all three views. Captures are excluded from performance evidence.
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
const root=resolve(import.meta.dirname,'..'),map=join(root,'public/data/ujezd_now'),out=join(root,'docs/evidence/rust-stage4/bridges-smoke');
mkdirSync(out,{recursive:true});
const index=JSON.parse(readFileSync(join(map,'index.json'))),heights=[];
for(const entry of index.tiles){
  const key=entry.slice(0,2).join('_'),t=JSON.parse(readFileSync(join(map,`tiles/${key}.json`)));
  if(!t.structures?.some(s=>s.level===1))continue;
  const b=gunzipSync(readFileSync(join(map,`tiles/${key}.levels.bin.gz`))),ab=b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength),{n,step}=index.terrain,ref=index.iprRef??180;
  const grids=decodeLevels(ab,n,t.structures.length,ref),k=t.structures.findIndex(s=>s.level===1);
  heights.push({box:t.box,key,sample:withMagistrala(withRamps(heightSampler(grids[k],t.box,n,step),t.structures[k].ramps,ref),t.magistrala??[],1,ref)});
}
const expected=(x,y)=>heights.find(t=>x>=t.box[0]&&y>=t.box[1]&&x<t.box[2]&&y<t.box[3]);
const slot=await checkIn('game','Rust bridge walking and Physical driving');await slot.take();
const port=5797,child=spawn(join(root,'rust/target/release',process.platform==='win32'?'sop-native.exe':'sop-native'),['--stream','--data',map,'--assets',join(root,'public'),'--at=132,-23.77','--test-port',String(port),'--scripted','--mute','--width','1920','--height','1080','--metrics-out',join(out,'metrics.json')],{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
let log='',exited=false;child.stdout.on('data',b=>{log+=b;});child.stderr.on('data',b=>{log+=b;});
const done=new Promise((resolve,reject)=>{child.on('error',reject);child.on('exit',code=>{exited=true;resolve(code);});});
 const sleep=ms=>new Promise(r=>setTimeout(r,ms)),command=v=>send(v,port),timeout=setTimeout(()=>child.kill(),120000),states=[];
async function ready(){
 const start=Date.now();let s;
 while(Date.now()-start<60000){if(exited)throw Error(log);try{s=await command({op:'status'});}catch{}if(s?.streaming?.failed)throw Error(JSON.stringify(s.tile_errors));if(s?.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted)return s;await sleep(100);}
 throw Error('bridge neighborhood did not converge');
}
function verify(s,driving){
 const p=driving?s.game.car:s.game.walker,t=expected(p.x,p.y);assert(t,'route outside reference tiles');
 assert.equal(s.handling,'physical');assert.equal(s.level,1);assert(!s.blocked&&s.ground_ready);
 assert(Math.abs(s.ground-t.sample(p.x,p.y))<1e-8,`source height mismatch at ${p.x},${p.y}: ${s.ground} vs ${t.sample(p.x,p.y)}`);
 states.push({driving,tile:t.key,x:p.x,y:p.y,ground:s.ground,terrain:s.terrain,collisions:s.game.collisions});
}
try{
 await ready();
 const surfaces=JSON.parse(gunzipSync(readFileSync(join(root,'rust/tests/fixtures/surfaces.json.gz')))),surfaceChecks=[];
 const roof=surfaces.roof.find(c=>c.name==='raw-ipr-2_2'),water=surfaces.water.find(c=>c.name==='mapped-2_2'),box=heights.find(c=>c.key==='2_2').box;
 for(const [x,y,h] of roof.samples.filter(([x,y,h])=>h!==null&&x>box[0]+10&&x<box[2]-10&&y>box[1]+10&&y<box[3]-10).filter((_,i)=>i%73===0).slice(0,40)){
   const s=await command({op:'surface',x,y,level:10000});assert(s.ready);assert(Math.abs(s.rooftop-h)<1e-8,`survey roof mismatch ${x},${y}: ${s.rooftop} vs ${h}`);assert.equal(s.height,s.rooftop);assert.equal(s.cell,0);surfaceChecks.push({x,y,h,kind:'roof'});
 }
 for(const [x,y,expected] of water.samples.filter(([x,y])=>x>box[0]&&x<box[2]&&y>box[1]&&y<box[3]).filter((_,i)=>i%41===0)){
   const s=await command({op:'surface',x,y});assert(s.ready);assert.equal(s.water,expected);assert(expected?Number.isFinite(s.water_height):s.water_height===null);surfaceChecks.push({x,y,expected,kind:'water'});
 }
 assert(surfaceChecks.some(s=>s.kind==='roof')&&surfaceChecks.some(s=>s.kind==='water'&&s.expected),'no live roof/open-water checks');
 writeFileSync(join(out,'surface-checks.json'),JSON.stringify(surfaceChecks,null,2));
 // Legii's mapped centreline spans the 141.55 m tile seam.
 const h=Math.atan2(13.75,337.61),x=132,y=-26.02+(132-76.67)*13.75/337.61;
 for(const driving of [false,true]){
   let s=await command({op:'place',x,y,h,driving,level:1});verify(s,driving);
   for(let i=0;i<240;i++){s=await command({op:'step',dt:1/60,input:{throttle:1,run:!driving}});if(i%20===0)verify(s,driving);}
   verify(s,driving);
   const p=driving?s.game.car:s.game.walker;assert(p.x>151,'did not cross tile seam');assert.equal(s.game.collisions,0);
   for(const view of ['third','overhead','eye']){await command({op:'view',view});await command({op:'capture',path:join(out,`${driving?'drive':'walk'}-${view}.png`)});}
 }
 assert(new Set(states.map(s=>s.tile)).size>=2,'no tile transition observed');
 assert(states.some(s=>s.ground-s.terrain>2),'no elevated crossing observed');
 let below;
 for(let x=170;x<290;x+=4){
   const y=-26.02+(x-76.67)*13.75/337.61;
   const surface=await command({op:'surface',x,y,level:0});
   const bridge=surface.layers.find(l=>l.level===1);
   if(surface.ready&&surface.cell===0&&bridge?.height-surface.terrain>3){below={x,y};break;}
 }
 assert(below,'no accessible ground beneath the bridge');
 let under=await command({op:'place',...below,h,level:0});
 assert.equal(under.level,0);assert(!under.blocked);
 for(let i=0;i<30;i++)under=await command({op:'step',dt:1/60,input:{throttle:1}});
 assert.equal(under.level,0,'walker under bridge snapped onto deck');
 for(const view of ['third','overhead','eye']){await command({op:'view',view});await command({op:'capture',path:join(out,`under-${view}.png`)});}
 await command({op:'shutdown'});assert.equal(await done,0,log);assert(!log.includes('"level":"ERROR"'),log);
 writeFileSync(join(out,'result.json'),JSON.stringify({built:index.built,states,under},null,2));
 console.log(`Passed: ${states.length} source-height checks, walking and Physical driving across ${[...new Set(states.map(s=>s.tile))].join(', ')}; ground beneath deck remains separate; nine views`);
}finally{
 clearTimeout(timeout);if(!exited){try{await command({op:'shutdown'});}catch{}await sleep(100);if(!exited)child.kill();}
 writeFileSync(join(out,'native.log'),log);slot.out();
}
