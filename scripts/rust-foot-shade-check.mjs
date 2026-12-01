// Actual authored contact shade + installed conforming-decal observer.
// Runs only inside the owned route child; visual readability is Root-reviewed.
import assert from 'node:assert/strict';
import {readFileSync,statSync} from 'node:fs';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
const wrap=n=>Math.atan2(Math.sin(n),Math.cos(n));
export function auditFootShade(cache){
 const path=join(cache,'tiles/2_1.facades.bin');assert(statSync(path).size<=64*1024*1024);
 const b=readFileSync(path);assert.equal(b.toString('utf8',0,8),'SOPFACA1');const n=b.readUInt32LE(12);assert(n<=65536);
 const m=JSON.parse(b.toString('utf8',64,64+n));assert.equal(m.area,'ujezd');assert.deepEqual(m.tile,[2,1]);
 let at=64+Math.ceil(n/4)*4,target=null,triangles=0;
 for(let g=0;g<b.readUInt32LE(16);g++){
  const parents=b.readUInt32LE(at),lens=Array.from({length:12},(_,i)=>b.readUInt32LE(at+4+i*4));at+=64+parents*4;
  const fields=[];for(const length of lens){fields.push(at);at+=length*4;assert(at<=b.length);}
  assert.equal(lens[6]%12,0);
  for(let t=0;t<lens[6]/12;t++){
   assert(++triangles<=8192);const vertices=Array.from({length:3},(_,v)=>Array.from({length:4},(_,a)=>b.readFloatLE(fields[6]+(t*12+v*4+a)*4)));
   assert(vertices.flat().every(Number.isFinite));assert(vertices.every(v=>v[3]>=0&&v[3]<=1));
   const position=Array.from({length:3},(_,a)=>vertices.reduce((sum,v)=>sum+v[a]/3,0)),distance=Math.hypot(position[0]-2.7,position[2]-184);
   if(!target||distance<target.distance)target={position,distance,vertices};
  }
 }
 assert.equal(at,b.length);assert(triangles>0&&target?.distance<8,'actual nearby Source shade missing');
 return{tile:[2,1],cache_sha256:createHash('sha256').update(b).digest('hex'),triangles,target,source_hashes:m.source_hashes,scope:'original authored XY/alpha; native Y from actual prepared visible ground, no source/cache/ground/IR mutation'};
}
const targetRow=s=>s.foot_shade?.cpu?.tiles?.find(r=>r.ticket.tile[0]===2&&r.ticket.tile[1]===1);
export function checkFootShadeStatus(s){
 const f=s.foot_shade,r=targetRow(s);assert(f?.requested&&f.ready&&!f.gpu_error,'contact-shade kit unavailable');
 assert(r?.ready&&r.uploaded&&!r.error,'actual 2_1 whole-tile shade unavailable');
 assert(f.cpu.source_faces>0&&f.cpu.vertices>0&&f.gpu_bytes>0);assert.equal(f.cpu.per_tile_aux_cpu_cap,3*1024*1024);
 assert(f.cpu.max_quantized_width<=Math.min(2*f.cpu.max_quantized_ulp,1e-4));return f;
}
export async function waitForFootShade({call,step}){
 for(let n=0;n<600;n++){
  const s=await call({op:'status'}),r=targetRow(s);assert(!s.foot_shade?.gpu_error,'contact shade GPU creation failed');
  assert(!r?.error,`contact shade target failed: ${r?.error}`);
  if(s.foot_shade?.ready&&r?.ready&&r.uploaded){checkFootShadeStatus(s);return s;}
  await step({},6);await new Promise(r=>setTimeout(r,20));
 }
 assert.fail('bounded contact-shade CPU/GPU readiness wait');
}
export function checkFootShadeCapture(s,view){
 checkFootShadeStatus(s);const d=s.capture_draw;assert(d);
 if(view==='overhead')assert.equal(d.foot_shade_draws,0,'street contact shade leaked into normal overview');
 else assert(d.foot_shade_draws>0&&d.foot_shade_triangles>0,'actual source contact geometry was not submitted');
}
export async function checkFootShade({call,step,shot,mark,source}){
 let s=await waitForFootShade({call,step});assert(!s.game.driving&&!s.game.paused&&!s.game.boarding.play);
 const actor=[s.game.walker.x,s.game.walker.y],heading=s.game.walker.h,goal=source.target.position;
 async function aim(view){await call({op:'view',view});await step({},24);for(let n=0;n<2;n++){s=await call({op:'status'});const w=s.game.walker,e=s.camera.eye;await call({op:'orbit',yaw:wrap(Math.atan2(-goal[2]-w.y,goal[0]-w.x)-w.h),pitch:Math.atan2(goal[1]-e[1],Math.hypot(goal[0]-e[0],goal[2]-e[2]))});await step({},12);}}
 async function picture(name,view){const m=await shot(name,view),live=await call({op:'status'});assert.deepEqual(m.game,live.game);const p={...live,...m};checkFootShadeCapture(p,view);return p;}
 await aim('third');await picture('foot-shade-third','third');await aim('eye');s=await picture('foot-shade-eye','eye');assert(s.camera.eye[1]-s.ground>.8&&s.camera.eye[1]-s.ground<2.4,'not ordinary pedestrian eye height');
 s=await picture('foot-shade-top','overhead');assert(Math.abs(s.camera.eye[1]-s.camera.target[1]-100)<1e-4);
 assert(Math.hypot(s.game.walker.x-actor[0],s.game.walker.y-actor[1])<.001,'shade observer moved player');
 await call({op:'view',view:'eye'});await step({},24);s=await call({op:'status'});
 await call({op:'orbit',yaw:wrap(heading-s.game.walker.h),pitch:0});await step({},12);s=await call({op:'status'});assert(Math.abs(wrap(s.game.walker.h-heading))<1e-8,'shade observer did not restore actual heading');
 await call({op:'view',view:'third'});await call({op:'orbit',yaw:0,pitch:0});await step({},24);s=await call({op:'status'});assert(Math.abs(wrap(s.game.walker.h-heading))<1e-8);assert(Math.hypot(s.game.walker.x-actor[0],s.game.walker.y-actor[1])<.001);
 mark('source-foot-shade-inspected');return{source,views:['third','eye','overhead'],heading_before:heading,heading_after:s.game.walker.h,actor_before:actor,actor_after:[s.game.walker.x,s.game.walker.y],actual_status:s.foot_shade,visual_review_required:true,precision_parity_claim:false};
}
