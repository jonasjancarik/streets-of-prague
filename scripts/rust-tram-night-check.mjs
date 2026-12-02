// Short ordinary night-platform picture extension; no extra ride/save/device cycle.
import assert from 'node:assert/strict';
import {readFileSync,statSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {createHash} from 'node:crypto';
import {STOP,tram} from './rust-tram-passenger-check.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';
const root=resolve(import.meta.dirname,'..'),sleep=ms=>new Promise(r=>setTimeout(r,ms));
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
export function auditNightTram(){
 const paths=['src/lamps.ts','src/trams.ts','src/tramStreet.ts','public/data/praha_now/lines.json','public/data/praha_now/tiles/52_61.json'];
 const files=paths.map(p=>{const f=join(root,p);assert(statSync(f).size<=4*1024*1024);return readFileSync(f);});
 const tile=JSON.parse(files[4]);assert(tile.walk.some(e=>e.pts.some(p=>Math.hypot(p[0]-STOP[0],p[1]-STOP[1])<35)),'actual platform walking graph absent');
 return{scope:'Source tram cabin/head/tail map pools and front markers from genuine Újezd platform at night; short ordinary Foot approach/wait and Eye/TPV/top pictures only. Existing ride/save/recovery evidence is reused; no extra night ride, glints, air beams, close shadows, audio or performance qualification',stop:STOP,files:Object.fromEntries(paths.map((p,i)=>[p,{bytes:files[i].length,sha256:createHash('sha256').update(files[i]).digest('hex')}]))};
}
function held(s){return{clock:s.progress.clock,money:s.progress.money,car:s.game.car,actors:s.trams.runtime.actors.map(({pictured,...actor})=>actor)};}
export function tramNightPicture(s,id,view){
 const t=tram(s),l=s.street_lamps,n=l?.tram_lights,r=l?.render;
 assert(l?.dynamic_tram_lights===true&&l.source_ready&&l.gpu_ready&&!l.source_error&&!l.view_error,'actual tram-night light family unavailable');
 assert.equal(l.shadow_level,0);assert(r?.on>.5&&r.tram_pools===n?.pools&&r.tram_glows===n?.glows);
 assert(n.bodies>0&&n.pools>=2&&n.glows>=2&&n.cabin_pools>0&&n.cpu_bytes>0&&n.cpu_bytes<=256*1024);
 assert.equal(n.clipped_pools,0);assert.equal(n.clipped_glows,0);assert(r.pools<=6000&&r.glows<=8000&&r.pools>=n.pools&&r.glows>=n.glows);
 const a=t.runtime.actors.find(a=>a.id===id),sample=l.tram_light_samples?.find(p=>p?.id===id);
 assert(a?.pictured&&sample&&sample.parts.length===3&&sample.ground.every(Number.isFinite),'same actual accepted tram sample absent');
 assert.deepEqual(sample.parts,a.parts,'light is not on current actual tram parts');
 assert(sample.picture.sequence>0&&sample.pool_origins.length===5&&sample.pool_origins.flat().every(Number.isFinite));
 if(view!=='overhead'){assert(sample.picture.fitted?.lenses?.flat().every(Number.isFinite),'close view requires actual fitted front optics');}
 if(s.capture_draw){assert(s.capture_draw.actor_draws>0&&s.capture_draw.street_lamp_glows>0);assert.equal(s.capture_draw.street_lamp_map_passes,2);}
 if(view==='eye'){assert(!s.game.driving&&!t.runtime.active&&s.game.view==='eye');const feet=s.game.walker_support.gz+s.game.walker.z;assert(Number.isFinite(feet)&&s.camera.eye[1]-feet>.8&&s.camera.eye[1]-feet<2.4);}
 if(view==='overhead')assert(Math.abs(s.camera.eye[1]-s.camera.target[1]-100)<1e-4,'normal Foot top must retain100m');
 return{sample,counts:n,render:r,camera:s.camera,draw:s.capture_draw??null};
}
export async function observeTramNight({call,step,mark,shot,recordWalkRoute}){
 const source=auditNightTram();let s=await call({op:'status'});tram(s);assert(!s.game.driving&&!s.trams.runtime.active);
 assert(Math.abs(s.progress.clock-79200)<2,'night seed must change only actual saved clock');
 await walkSourceRoute({call,step,mark,recordWalkRoute},{goal:STOP,label:'night-tram-real-platform',endpointGap:10,arrived:s=>Math.hypot(s.game.walker.x-STOP[0],s.game.walker.y-STOP[1])<10,guard:s=>{tram(s);assert(!s.trams.runtime.active);assert.equal(s.game.collisions,0);}});
 let ticks=0,id=null;const waiting=[];
 for(;ticks<7200;){
   s=await call({op:'status'});const r=tram(s).runtime;
   const samples=s.street_lamps?.tram_light_samples??[];
   const sample=samples.find(p=>{if(!p?.picture?.fitted)return false;const a=r.actors.find(a=>a.id===p.id);return a?.pictured&&a.dwell>0&&Math.hypot(a.parts[1].x-s.game.walker.x,a.parts[1].y-s.game.walker.y)<45;});
   if(sample){id=sample.id;break;}
   s=await step({handbrake:true},6);ticks+=6;assert.equal(s.game.collisions,0);if(waiting.length<64&&ticks%120===0)waiting.push({ticks,clock:s.progress.clock,board:s.trams.runtime.board});
 }
 assert(id!==null,'bounded actual scheduled fitted tram did not arrive near genuine platform');
 await call({op:'pause',value:true});s=await call({op:'status'});const frozen=held(s);
 // New late picture work runs on render turns. Read-only wall wait never moves,
 // re-times or fabricates a scheduled actor to make this sample ready.
 const until=Date.now()+10000;while(Date.now()<until){s=await call({op:'status'});if(s.street_lamps?.tram_light_samples?.some(p=>p?.id===id&&p.picture.fitted))break;await sleep(30);}
 const receipts=[];
 for(const [label,view]of [['tram-night-platform-third','third'],['tram-night-platform-eye','eye'],['tram-night-platform-top','overhead']]){
   s=await call({op:'view',view});await step({},1);s=await call({op:'status'});
   const sample=s.street_lamps?.tram_light_samples?.find(p=>p?.id===id);assert(sample?.picture.fitted);
   const lens=sample.picture.fitted.lenses,target=[(lens[0][0]+lens[1][0])/2.,(lens[0][1]+lens[1][1])/2.,(lens[0][2]+lens[1][2])/2.],w=s.game.walker;
   const options=view==='overhead'?{}:{yaw:wrap(Math.atan2(-target[2]-w.y,target[0]-w.x)-w.h),pitch:Math.atan2(target[1]-s.camera.eye[1],Math.hypot(target[0]-s.camera.eye[0],target[2]-s.camera.eye[2]))};
   s=await shot(label,view,options);assert.deepEqual(held(s),frozen,'night framing advanced actual Source clock/money/actors');receipts.push(tramNightPicture(s,id,view));
 }
 await call({op:'pause',value:false});mark('actual-night-tram-pictures',s);
 return{completed:true,night_light_pictures:true,id,waiting_real_ticks:ticks,waiting,source,receipts,expected_money:s.progress.money,initial_clock:79200,scope:source.scope};
}
export function selfTestNight(){
 const audit=auditNightTram();assert(audit.files['src/lamps.ts']);
 const actors=[{id:7,line:0,pictured:true,parts:[0,1,2].map(x=>({x,y:0,angle:0}))}],sample={id:7,parts:actors[0].parts,ground:[1,1,1],pool_origins:Array.from({length:5},()=>[1,2]),picture:{sequence:1,fitted:{lenses:[[1,2,3],[1,2,4]]}}};
 const s={pause_menu:{scene_epoch:1},game:{driving:false,boarding:{play:null},view:'third'},trams:{requested:true,ready:true,profile:'native_known_all_source_tram_services',runtime:{epoch:1,actors,lines:[{ref:'15'}],active:false}},street_lamps:{dynamic_tram_lights:true,source_ready:true,gpu_ready:true,shadow_level:0,tram_lights:{bodies:1,pools:5,glows:2,cabin_pools:3,cpu_bytes:144000,clipped_pools:0,clipped_glows:0},render:{on:1,tram_pools:5,tram_glows:2,pools:8,glows:10},tram_light_samples:[sample]}};
 tramNightPicture(s,7,'third');assert.throws(()=>tramNightPicture(s,8,'third'));const foreign=structuredClone(s);foreign.street_lamps.tram_light_samples[0].parts=structuredClone(foreign.street_lamps.tram_light_samples[0].parts);foreign.street_lamps.tram_light_samples[0].parts[0].x+=1;assert.throws(()=>tramNightPicture(foreign,7,'third'));return audit;
}
