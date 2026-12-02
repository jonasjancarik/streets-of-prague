// Read actual nearby bodies on the existing route. No actor, input or RNG mutation.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {actorKey} from './rust-smoke-cycles.mjs';
const key=id=>actorKey({id}),same=(a,b)=>a&&b&&key(a)===key(b);
const profiles=JSON.parse(readFileSync(new URL('../rust/tests/fixtures/vehicles.json',import.meta.url))).profiles.filter(p=>p.class==='sedan'&&p.body_style==='default');
assert.equal(profiles.length,15,'actual Source Sedan catalogue changed');
export const sourceSedanProfile=p=>Object.hasOwn(p,'variant')?profiles.find(q=>q.variant===null?p.variant===null:q.variant.id===p.variant?.id&&q.variant.name===p.variant?.name):undefined;
export function sedanState(s,node,profile,previous=null){
 const p=s.physics,r=p.r2,m=node.readback;
 assert(node.id&&m?.kind==='sedan'&&m.owner===p.epoch&&m.sequence===p.scene.steps);
 assert.equal(m.wheel_count,4);assert(Math.abs(m.mass-profile.spec.mass)<1e-8,'actual Sedan mass differs from Source');
 assert(node.body_handle.length===2&&node.body_handle.every(Number.isSafeInteger));
 assert(!r.proxies.some(v=>same(v.key?.Car,node.id)),'Sedan also has kinematic authority');
 for(const name of ['linear_velocity','angular_velocity'])assert(m[name].length===3&&m[name].every(Number.isFinite));
 for(const name of ['wheel_rotation','wheel_steering','suspension_length'])assert(m[name].length===4&&m[name].every(Number.isFinite));
 assert(m.wheel_contact.length===4&&m.wheel_contact.every(v=>typeof v==='boolean'));
 assert(m.model.length===4&&m.model.every(v=>v.length===4&&v.every(Number.isFinite)));
 const pose=[...(s.traffic?.poses??[]),...(s.motion?.poses??[])].find(v=>same(v.id,node.id));
 assert(pose?.class==='sedan','genuine finite Sedan picture/owner missing');
 assert(Math.hypot(pose.x-m.model[3][0],pose.y+m.model[3][2])<1e-7,'AI or loose update moved solved Sedan');
 const picture=pose.wheel_picture;assert(picture&&!picture.physical&&picture.external?.owner===p.epoch&&picture.external.sequence===p.scene.steps);
 for(const name of ['wheel_rotation','wheel_steering','suspension_length','wheel_contact'])assert.deepEqual(picture.external[name],m[name]);
 if(previous){assert.equal(previous.readback.owner,m.owner);assert.deepEqual(node.body_handle,previous.body_handle,'same full ID replaced its finite body');}
 return structuredClone(node);
}
export function sedanCollector(){
 let epoch=null,admissions=0,frames=0,contacts=0,intrinsic=0;const retained=new Map(),samples=[];
 return {inspect(s){
  if(!s.physics?.r2?.nearby_sedans)return;
  const p=s.physics,r=p.r2;
  if(epoch===null)epoch=p.epoch;assert.equal(p.epoch,epoch,'collector cannot span Scene lifetimes');
  assert(r.nearby_sedans.length<=32);
  const live=new Set();
  for(const node of r.nearby_sedans){
   const id=key(node.id);live.add(id);const old=retained.get(id);
   const descriptor=s.traffic?.state?.profiles?.find(v=>same(v.id,node.id));
   const profile=descriptor?sourceSedanProfile(descriptor):old?.profile;
   assert(profile,'authentic actual Sedan profile was not observed before transfer');
   const value=sedanState(s,node,profile,old?.node);
   if(!old){admissions++;if(samples.length<32)samples.push({id:node.id,variant:profile.variant,mass:profile.spec.mass,drive:profile.spec.drive,sequence:p.scene.steps});}
   retained.set(id,{node:value,profile});frames++;
   contacts+=r.contacts.filter(c=>c.already_solved&&(same(c.key?.Car,node.id)||same(c.source,node.id))).length;
   intrinsic+=r.npc_prop_impacts.intrinsic?.filter(e=>same(e.body,node.id)).length??0;
  }
  for(const id of retained.keys())if(!live.has(id))retained.delete(id);
  assert(retained.size<=32);
 },summary(){return {admissions,sampled_frames:frames,sampled_solved_contacts:contacts,sampled_intrinsic_notices:intrinsic,samples,
   scope:'read-only genuine nearby Sedans on the selected ordinary route; sampled contacts are not unique event totals',
   finite_body_observed:frames>0,contact_observed:contacts>0,ordinary_takeover_qualified:false,audio_output_measured:false,performance_qualified:false};}};
}
export function selfTest(){
 const id={slot:4,generation:1},profile=profiles.find(p=>p.variant?.id==='diesel');
 const m={kind:'sedan',owner:7,sequence:9,wheel_count:4,mass:profile.spec.mass,linear_velocity:[1,0,0],angular_velocity:[0,0,0],wheel_rotation:[1,2,3,4],wheel_steering:[0,0,0,0],suspension_length:[.2,.2,.2,.2],wheel_contact:[true,true,true,true],model:[[1,0,0,0],[0,1,0,0],[0,0,1,0],[1,2,-3,1]]};
 const node={id,body_handle:[4,1],readback:m},s={physics:{epoch:7,scene:{steps:9},r2:{nearby_sedans:[node],proxies:[],contacts:[],npc_prop_impacts:{intrinsic:[]}}},traffic:{state:{profiles:[{id,variant:profile.variant}]},poses:[{id,class:'sedan',x:1,y:3,wheel_picture:{physical:false,external:m}}]}};
 const previous=sedanState(s,node,profile);sedanState(s,node,profile,previous);
 const collector=sedanCollector();collector.inspect(s);collector.inspect(s);assert.equal(collector.summary().admissions,1);
 for(const change of [s=>s.physics.r2.proxies.push({key:{Car:id}}),s=>s.physics.r2.nearby_sedans[0].readback.mass=90,s=>s.traffic.poses[0].x++,s=>s.traffic.poses[0].wheel_picture.physical=true]){
  const bad=structuredClone(s);change(bad);assert.throws(()=>sedanState(bad,bad.physics.r2.nearby_sedans[0],profile));
 }
}
