// Actual Source7/10/14/16 finish faces; no injected geometry or synthetic scene.
import assert from 'node:assert/strict';
import {readFileSync,statSync} from 'node:fs';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
const wrap=n=>Math.atan2(Math.sin(n),Math.cos(n));
export function auditFinish(cache){
 const path=join(cache,'tiles/2_1.facades.bin');assert(statSync(path).size<=64*1024*1024);const b=readFileSync(path);assert.equal(b.toString('utf8',0,8),'SOPFACA1');const n=b.readUInt32LE(12);assert(n<=65536);const m=JSON.parse(b.toString('utf8',64,64+n));assert.equal(m.area,'ujezd');assert.deepEqual(m.tile,[2,1]);let at=64+Math.ceil(n/4)*4,target=null;const counts={7:0,10:0,14:0,16:0};
 for(let g=0;g<b.readUInt32LE(16);g++){const parents=b.readUInt32LE(at),lens=Array.from({length:12},(_,i)=>b.readUInt32LE(at+4+i*4));at+=64+parents*4;const fields=[];for(const l of lens){fields.push(at);at+=l*4;assert(at<=b.length);}for(let t=0;t<lens[0]/9;t++){const kind=b.readFloatLE(fields[5]+t*48+8);if(!(kind in counts))continue;counts[kind]++;const p=[0,0,0];for(let v=0;v<3;v++)for(let a=0;a<3;a++)p[a]+=b.readFloatLE(fields[0]+(t*9+v*3+a)*4)/3;const normal=Array.from({length:3},(_,a)=>b.readFloatLE(fields[1]+t*36+a*4)),distance=Math.hypot(p[0]-2.7,p[2]-184);if(kind!==7||p[1]<14||p[1]>17||Math.abs(normal[1])>.3||(2.7-p[0])*normal[0]+(184-p[2])*normal[2]<2)continue;if(!target||distance<target.distance)target={kind,position:p,normal,distance};}}
 assert.equal(at,b.length);assert.deepEqual(counts,{7:146,10:46,14:0,16:0});assert(target&&target.distance<8,'actual front-facing near-route grille glass missing');return{cache_sha256:createHash('sha256').update(b).digest('hex'),tile:[2,1],counts,target,scope:'actual Source grille glass and infill; no precast/balconyGlass in this route; no injected model'};
}
export function checkFinishStatus(s){const m=s.finish_material;assert(m?.ready&&!m.error,'source finish unavailable');assert(m.chunks>0&&m.cpu_bytes>0&&m.cpu_bytes<=256);assert(m.shared_window_material);assert.equal(m.gpu_buffer_bytes,0);assert.equal(m.gpu_texture_bytes,0);return m;}
export function checkFinishCapture(s,view){checkFinishStatus(s);assert.equal(s.capture_draw.world_finish_fallback_draws,0,'finish used FlatLit');if(view==='overhead')assert.equal(s.capture_draw.world_finish_draws,0);else assert(s.capture_draw.world_finish_draws>0,'actual source finish not submitted');}
export async function checkFinish({call,step,shot,mark,source}){
 let s=await call({op:'status'});checkFinishStatus(s);assert(!s.game.driving&&!s.game.paused&&!s.game.boarding.play);const actor=[s.game.walker.x,s.game.walker.y],goal=source.target.position,heading=s.game.walker.h;
 async function aim(view){await call({op:'view',view});await step({},24);for(let n=0;n<2;n++){s=await call({op:'status'});const w=s.game.walker,e=s.camera.eye;await call({op:'orbit',yaw:wrap(Math.atan2(-goal[2]-w.y,goal[0]-w.x)-w.h),pitch:Math.atan2(goal[1]-e[1],Math.hypot(goal[0]-e[0],goal[2]-e[2]))});await step({},12);}}
 async function picture(name,view){const m=await shot(name,view),live=await call({op:'status'});assert.deepEqual(m.game,live.game);const p={...live,...m};checkFinishCapture(p,view);return p;}
 await aim('third');await picture('finish-third','third');await aim('eye');s=await picture('finish-foot-eye','eye');assert(s.camera.eye[1]-s.ground>.8&&s.camera.eye[1]-s.ground<2.4);assert(s.camera.eye.reduce((sum,v,i)=>sum+(v-goal[i])*source.target.normal[i],0)>2,'eye is behind actual facade face');s=await picture('finish-overhead','overhead');assert(Math.abs(s.camera.eye[1]-s.camera.target[1]-100)<1e-4);assert(Math.hypot(s.game.walker.x-actor[0],s.game.walker.y-actor[1])<.001);
 // Actual foot-eye look changes the walker; restore using its real controls.
 await call({op:'view',view:'eye'});await step({},24);s=await call({op:'status'});
 await call({op:'orbit',yaw:wrap(heading-s.game.walker.h),pitch:0});await step({},12);
 s=await call({op:'status'});assert(Math.abs(wrap(s.game.walker.h-heading))<1e-8,'finish inspection changed route heading');
 await call({op:'view',view:'third'});await call({op:'orbit',yaw:0,pitch:0});await step({},24);
 s=await call({op:'status'});assert(Math.abs(wrap(s.game.walker.h-heading))<1e-8);assert(Math.hypot(s.game.walker.x-actor[0],s.game.walker.y-actor[1])<.001);
 mark('source-finish-inspected');return{source,heading_before:heading,heading_after:s.game.walker.h,actor_before:actor,actor_after:[s.game.walker.x,s.game.walker.y],visual_review_required:true};
}
