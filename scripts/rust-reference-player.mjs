// Exercise actual Walker.update/blocked/knock/sync and figures.ts Anim. No game,
// renderer or constructor is needed. Ledge flight is explicitly excluded here;
// leaveLedge returns false in these grounded/jump/knock fixture worlds.
import './offline-city.mjs';
import {Group,Object3D} from 'three';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
const {Walker}=await import('../src/people.ts');
const {Anim,FIGURE_SIZE,jumpHeight}=await import('../src/figures.ts');
const root=new URL('../',import.meta.url),raw=readFileSync(new URL('public/figures.glb',root)),json=JSON.parse(raw.subarray(20,20+raw.readUInt32LE(12)));
const names=['idle','walk','jog','run','jump','fall','getup'];
const clips=Object.fromEntries(json.animations.filter(a=>names.includes(a.name)).map(a=>{const frames=Math.round(Math.max(...a.samplers.map(s=>json.accessors[s.input].max[0]))*24);return [a.name,{duration:frames/24,frames,row:0,loop:['idle','walk','jog','run'].includes(a.name)}];}));
const cases=[],height=(x,y)=>2+.03*x+.02*y;
const repeat=(n,input)=>Array.from({length:n},()=>({input}));
function add(name,events,{dt=1/60,figure_size=1,wall=null,initial={}}={}){
 FIGURE_SIZE.value=figure_size;
 const w=Object.create(Walker.prototype);
 Object.assign(w,{x:0,y:0,h:0,z:0,speed:0,down:0,vx:0,vy:0,side:0,perch:0,level:0,flight:null,anim:new Anim({clips}),mesh:new Group(),body:new Group(),ring:new Object3D(),...initial});
 w.grid={at:(x,y)=>wall===null?0:(x>=wall?255:0),height};
 w.leaveLedge=()=>false;
 const states=[];
 for(const e of events){
   if(e.knock)w.knock(...e.knock);
   const input={throttle:0,steer:0,run:false,jump:false,strafe:false,aim:null,...e.input};
   w.update(e.dt??dt,{move:input.throttle,turn:input.steer,run:input.run,jump:input.jump,strafe:input.strafe,aim:input.aim});
   const a=w.anim;
   states.push({dt:e.dt??dt,input,knock:e.knock??null,state:{x:w.x,y:w.y,h:w.h,phase:a.phase,z:w.z,speed:w.speed,vx:w.vx,vy:w.vy,side:w.side,down:w.down,perch:w.perch,animation:{name:a.name,t:a.t,from:a.from,ft:a.ft,w:a.w,fade:a.fade,blend:a.blend,phase:a.phase,gait:a.gait}},draw_height:w.mesh.position.y});
 }
 cases.push({name,wall,figure_size,initial,states});
}
for(const fps of [30,60,120])add('walk-run-reverse-'+fps,[...repeat(fps,{throttle:1}),...repeat(fps,{throttle:1,run:true}),...repeat(fps,{throttle:-1}),...repeat(fps,{})],{dt:1/fps});
add('overhead-gait-scale',[...repeat(90,{throttle:1,run:true}),...repeat(30,{})],{figure_size:1.35});
add('turn-and-shuffle',[...repeat(70,{steer:1}),...repeat(35,{steer:-.6}),...repeat(25,{throttle:1,steer:.7}),...repeat(15,{})]);
add('strafe-diagonal-normalization',[...repeat(50,{throttle:1,steer:1,strafe:true}),...repeat(30,{throttle:-1,steer:-1,run:true,strafe:true}),...repeat(50,{steer:1,strafe:true}),...repeat(20,{})]);
add('aim-facing-and-reversal',[...repeat(30,{aim:{h:Math.PI,mag:1}}),...repeat(30,{aim:{h:-Math.PI+0.1,mag:.5}}),...repeat(40,{aim:{h:-1,mag:1}}),...repeat(20,{})]);
add('single-captured-jump',[...repeat(20,{throttle:1}),{input:{throttle:1,jump:true}},...repeat(85,{throttle:1})]);
add('held-jump-restarts-after-clip',[...repeat(150,{jump:true})]);
add('collision-body-stencil',[...repeat(100,{throttle:1}),...repeat(35,{throttle:-1})],{wall:3});
add('knock-getup-and-interruption',[...repeat(30,{throttle:1,run:true}),{knock:[7,-3]},...repeat(70,{}),{knock:[-2,5]},...repeat(160,{}),...repeat(50,{throttle:1})]);
add('perch-and-camera-input',[{input:{jump:true}},...repeat(60,{throttle:.5})],{initial:{perch:.4}});
const heights=Array.from({length:105},(_,i)=>{const t=i/96;return [t,jumpHeight(t,1.1)];});
const files=['src/people.ts','src/figures.ts','public/figures.glb'];
const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/player.json',root),JSON.stringify({source:'actual people.ts Walker update/blocked/knock/sync and figures.ts Anim/jumpHeight; fence list empty; leaveLedge explicitly disabled; no flight/IK claims',hashes,clips,heights,cases}));
console.log(`Exported ${cases.length} player traces and ${cases.reduce((n,c)=>n+c.states.length,0)} source transitions`);
