// Read-only validation of the real retained finite-mass Scene owner.
import assert from 'node:assert/strict';
import {actorKey} from './rust-smoke-cycles.mjs';
const same=(a,b)=>a&&b&&actorKey({id:a})===actorKey({id:b});
export function riddenState(status,id,previous=null){
 const node=status.physics.r2.ridden_bikes.find(p=>same(p.id,id));
 assert(node,'actual full-ID finite-mass Bike owner absent');
 assert(!status.physics.r2.proxies.some(p=>same(p.key?.Car,id)),'same Bike has a second kinematic authority');
 assert(Array.isArray(node.body_handle)&&node.body_handle.length===2,'actual backend body handle absent');
 const m=node.readback;
 assert(m&&m.owner===status.physics.epoch&&m.sequence===status.physics.scene.steps);
 const kind=m.kind??'bike';assert(['bike','moto'].includes(kind),'unknown prepared two-wheel profile');
 assert(Math.abs(m.mass-(kind==='moto'?260:90))<1e-8,'actual Source cycle mass differs');assert.equal(m.wheel_count,2);
 for(const name of ['linear_velocity','angular_velocity','wheel_rotation','wheel_steering','suspension_length'])assert(m[name].every(Number.isFinite),name);
 assert.equal(m.wheel_contact.length,4);assert(m.wheel_contact.every(v=>typeof v==='boolean'));
 for(let n=2;n<4;n++){assert.equal(m.wheel_contact[n],false);for(const name of ['wheel_rotation','wheel_steering','suspension_length'])assert.equal(m[name][n],0);}
 assert(m.model.length===4&&m.model.every(r=>r.length===4&&r.every(Number.isFinite)));
 if(previous){assert.equal(previous.readback.owner,m.owner);assert.deepEqual(previous.body_handle,node.body_handle,'same full ID replaced its dynamic body');}
 return structuredClone(node);
}
export function riddenContact(status,id){
 const body=riddenState(status,id);
 const solved=status.physics.r2.contacts.find(p=>same(p.key?.Car,id)||same(p.source,id));
 assert(solved?.already_solved===true,'ridden contact did not use the same finite-mass solve');
 return {body,solved:structuredClone(solved)};
}
export function selfTest(){
 const id={slot:37,generation:1},model=Array.from({length:4},(_,i)=>Array.from({length:4},(_,j)=>Number(i===j)));
 const readback={owner:7,sequence:11,mass:90,wheel_count:2,linear_velocity:[1,2,0],angular_velocity:[0,0,0],wheel_rotation:[1,2,0,0],wheel_steering:[.1,0,0,0],suspension_length:[.02,.02,0,0],wheel_contact:[true,true,false,false],model};
 const s={physics:{epoch:7,scene:{steps:11},r2:{ridden_bikes:[{id,body_handle:[4,1],readback}],proxies:[],contacts:[{key:{Car:id},already_solved:true}]}}};
 const moto=structuredClone(s);moto.physics.r2.ridden_bikes[0].readback.kind='moto';moto.physics.r2.ridden_bikes[0].readback.mass=260;riddenState(moto,id);
 const wrong=structuredClone(moto);wrong.physics.r2.ridden_bikes[0].readback.mass=90;assert.throws(()=>riddenState(wrong,id));
 const old=riddenState(s,id);riddenState(s,id,old);riddenContact(s,id);
 for(const change of [s=>s.physics.r2.proxies.push({key:{Car:id}}),s=>s.physics.r2.ridden_bikes[0].readback.mass=0,s=>s.physics.r2.ridden_bikes[0].readback.wheel_contact[2]=true,s=>s.physics.r2.contacts[0].already_solved=false]){const bad=structuredClone(s);change(bad);assert.throws(()=>riddenContact(bad,id));}
 const replaced=structuredClone(s);replaced.physics.r2.ridden_bikes[0].body_handle=[5,1];assert.throws(()=>riddenState(replaced,id,old));
}
