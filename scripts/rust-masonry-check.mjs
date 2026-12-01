// Installed material observer; called on the route harness's confirmed child.
import assert from 'node:assert/strict';
import {readFileSync,statSync} from 'node:fs';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
const wrap=n=>Math.atan2(Math.sin(n),Math.cos(n));
export function auditMasonry(cache){
 const path=join(cache,'tiles/2_1.facades.bin');assert(statSync(path).size<=64*1024*1024);const b=readFileSync(path);assert.equal(b.toString('utf8',0,8),'SOPFACA1');const n=b.readUInt32LE(12);assert(n<=65536);const meta=JSON.parse(b.toString('utf8',64,64+n));assert.equal(meta.area,'ujezd');assert.deepEqual(meta.tile,[2,1]);let at=64+Math.ceil(n/4)*4,target=null,count=0;
 for(let g=0;g<b.readUInt32LE(16);g++){const parents=b.readUInt32LE(at),lens=Array.from({length:12},(_,i)=>b.readUInt32LE(at+4+i*4));at+=64+parents*4;const fields=[];for(const l of lens){fields.push(at);at+=l*4;assert(at<=b.length);}for(let t=0;t<lens[0]/9;t++){if(b.readFloatLE(fields[5]+t*48+8)!==0)continue;count++;const p=[0,0,0];for(let v=0;v<3;v++)for(let a=0;a<3;a++)p[a]+=b.readFloatLE(fields[0]+(t*9+v*3+a)*4)/3;if(p[1]<14||p[1]>16)continue;const d=Math.hypot(p[0]-2.7,p[2]-184);if(!target||d<target.distance)target={position:p,distance:d,normal:Array.from({length:3},(_,a)=>b.readFloatLE(fields[1]+t*36+a*4))};}}
 assert.equal(at,b.length);assert(count>0&&target&&target.distance<10,'genuine close default-route masonry missing');return{cache_sha256:createHash('sha256').update(b).digest('hex'),tile:[2,1],kind:0,triangles:count,target,scope:'actual existing fine geometry; no regenerated source or injected wall'};
}
export function checkMasonryStatus(s){const m=s.masonry_material;assert(m?.ready&&!m.error,'source masonry material unavailable');assert(m.chunks>0);assert.equal(m.gpu_bytes,6291448);assert.equal(m.cpu_bytes,4718616);return m;}
export function checkMasonryCapture(s,view){checkMasonryStatus(s);const d=s.capture_draw;assert(d);assert.equal(d.world_masonry_fallback_draws,0,'masonry fell back to FlatLit');if(view==='overhead')assert.equal(d.world_masonry_draws,0,'fine masonry leaked into ordinary overview');else assert(d.world_masonry_draws>0,'genuine masonry is not submitted');}
export async function checkMasonry({call,step,shot,mark,source}){
 let state=await call({op:'status'});checkMasonryStatus(state);assert(!state.game.driving&&!state.game.paused&&!state.game.boarding.play);const actor=[state.game.walker.x,state.game.walker.y],goal=source.target.position,heading=state.game.walker.h;
 async function captured(name,view){const metadata=await shot(name,view);const live=await call({op:'status'});assert.deepEqual(metadata.game,live.game,'material capture/status actor mismatch');return {...live,...metadata};}
 async function aim(view){await call({op:'view',view});await step({},24);for(let n=0;n<2;n++){state=await call({op:'status'});const w=state.game.walker,e=state.camera.eye;await call({op:'orbit',yaw:wrap(Math.atan2(-goal[2]-w.y,goal[0]-w.x)-w.h),pitch:Math.atan2(goal[1]-e[1],Math.hypot(goal[0]-e[0],goal[2]-e[2]))});await step({},12);}}
 await aim('third');let s=await captured('masonry-third','third');checkMasonryCapture(s,'third');
 await aim('eye');s=await captured('masonry-foot-eye','eye');checkMasonryCapture(s,'eye');assert(s.camera.eye[1]-s.ground>.8&&s.camera.eye[1]-s.ground<2.4,'not actual pedestrian eye height');
 const delta=s.camera.eye.map((v,i)=>v-goal[i]);assert(delta.reduce((v,n,i)=>v+n*source.target.normal[i],0)>2.,'eye is behind actual facade');
 s=await captured('masonry-overhead','overhead');checkMasonryCapture(s,'overhead');assert(Math.abs(s.camera.eye[1]-s.camera.target[1]-100)<1e-4);
 assert(Math.hypot(s.game.walker.x-actor[0],s.game.walker.y-actor[1])<.001,'material inspection moved the player');
 // Source foot-eye controls consume orbit yaw into the actual walker heading.
 // Restore through those same controls before returning to the route's TPV.
 await call({op:'view',view:'eye'});await step({},24);state=await call({op:'status'});
 await call({op:'orbit',yaw:wrap(heading-state.game.walker.h),pitch:0});await step({},12);
 state=await call({op:'status'});assert(Math.abs(wrap(state.game.walker.h-heading))<1e-8,'material inspection did not restore actual route heading');
 await call({op:'view',view:'third'});await call({op:'orbit',yaw:0,pitch:0});await step({},24);
 state=await call({op:'status'});assert(Math.abs(wrap(state.game.walker.h-heading))<1e-8);assert(Math.hypot(state.game.walker.x-actor[0],state.game.walker.y-actor[1])<.001);
 mark('source-masonry-inspected');return{source,views:['third','eye','overhead'],heading_before:heading,heading_after:state.game.walker.h,actor_before:actor,actor_after:[state.game.walker.x,state.game.walker.y],visual_review_required:true};
}
