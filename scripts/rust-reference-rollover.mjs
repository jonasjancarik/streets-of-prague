// Actual source ordinary Rollover; no body/actor/native admission.
import './offline-city.mjs';
import {carModule as C} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
const {Rollover,tripSpeed}=await import('../src/rollover.ts'),root=new URL('../',import.meta.url);
const classes=['hatch','sedan','suv','van','coupe','estate','taxi','pickup','police'];
const snapshot=r=>({angle:r.angle,rate:r.rate,lift:r.lift,moving:r.moving,pivot:r.pivot,pivot_x:r.pivotX});
const cases=[];
function run(def){const spec=C.TYPES[def.kind],r=def.method==='lying'?Rollover.lying(spec,def.angle):new Rollover(spec,def.side,def.speed),initial=snapshot(r),frames=[];let elapsed=0,frame=0;
 while(elapsed<def.seconds-1e-9){const dt=Math.min(def.seconds-elapsed,def.dt??[1/60,.025,1/120][frame%3]),push=def.method==='lying'?(frame===4?[1,8]:frame===45?[-1,5]:null):null;if(push)r.push(spec,...push);const step=r.step(dt);frames.push({dt,push,step:{...step,corner:step.corner??null},state:snapshot(r),face:r.face});elapsed+=dt;frame++;}cases.push({definition:def,initial,frames});}
for(const kind of classes)for(const side of [-1,1])for(const speed of [4,12,24])for(const dt of [1/30,1/60,1/120,null])run({kind,method:'new',side,speed,dt,seconds:3});
for(const kind of classes)for(const angle of [-Math.PI,-1.2,-.6,0,.6,1.2,Math.PI])run({kind,method:'lying',angle,dt:null,seconds:2.5});
const angles=[-Math.PI,Math.PI,-2*Math.PI,0,.5999999999999999,.6,.6000000000000001,2.3999999999999995,2.4,2.4000000000000004,-.6,-2.4];
const queries=classes.map(kind=>({kind,trip_speed:tripSpeed(C.TYPES[kind]),faces:angles.map(angle=>{const r=Rollover.lying(C.TYPES[kind],angle);return{angle,state:snapshot(r),face:r.face};})}));
const hashes=Object.fromEntries(['src/rollover.ts','src/car.ts'].map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/rollover.json.gz',root),gzipSync(JSON.stringify({source:'actual Rollover new/lying/push/step/face/tripSpeed, ordinary source TYPES only; no heavy, actor, bridge or native admission',hashes,queries,cases}),{level:9}));
console.log(`Exported ${cases.length} actual rollover traces/${cases.reduce((n,c)=>n+c.frames.length,0)} steps/${cases.reduce((n,c)=>n+c.frames.filter(f=>f.step.corner).length,0)} corner landings/${cases.reduce((n,c)=>n+c.frames.filter(f=>f.state.lift<0).length,0)} negative intermediate lifts`);
