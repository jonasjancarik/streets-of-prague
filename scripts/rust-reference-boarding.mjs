// Actual source GetIn clock/movement, Anim and Car geometry/open commands.
// Hook calls are recorded; no traffic/crowd/ownership actors are fabricated.
import './offline-city.mjs';
import {Group,Matrix4,Object3D} from 'three';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
const {Car,loadCars}=await import('../src/car.ts'),{Walker}=await import('../src/people.ts'),{GetIn}=await import('../src/getin.ts'),{Anim,FIGURE_SIZE}=await import('../src/figures.ts');
const root=new URL('../',import.meta.url),bytes=readFileSync(new URL('public/cars.glb',root));
await loadCars('data:model/gltf-binary;base64,'+bytes.toString('base64'));
const hatch=new Car('hatch',()=>.5),geometry={length:hatch.spec.L,width:hatch.spec.W,doors:hatch.doors};
const raw=readFileSync(new URL('public/figures.glb',root)),json=JSON.parse(raw.subarray(20,20+raw.readUInt32LE(12)));
const names=['idle','walk','jog','run','fall','getup','jump','getin','latchLeft','latchRight','seatLeft','seatRight','pull'];
const clips=Object.fromEntries(json.animations.filter(a=>names.includes(a.name)).map(a=>{const frames=Math.round(Math.max(...a.samplers.map(s=>json.accessors[s.input].max[0]))*24);return [a.name,{duration:frames/24,frames,row:0,loop:['idle','walk','jog','run'].includes(a.name)}];}));
const cases=[];
function add(name,{fps=60,door=1,driver=false,shared=false,out=false,initial={},figure_size=1,frames=300,changes={}}={}){
 FIGURE_SIZE.value=figure_size;
 const c=Object.create(Car.prototype);Object.assign(c,{x:0,y:0,h:0,vx:0,vy:0,w:0,spec:{L:geometry.length,W:geometry.width},type:'hatch',paint:'#888888',entryDriver:false});Object.defineProperty(c,'doors',{value:geometry.doors});
 const w=Object.create(Walker.prototype);Object.assign(w,{x:3,y:0,h:3,z:0.4,speed:2,down:0,vx:2,vy:1,side:0,perch:0.3,level:0,flight:null,anim:new Anim({clips}),mesh:new Group(),body:new Group(),ring:new Object3D(),base:new Matrix4().makeScale(1.35,1.35,1.35),grid:{height:(x,y)=>2+.03*x+.02*y,at:()=>0},...initial});
 const events=[];const g=new GetIn({walker:w,evict:(_c,pulled)=>{events.push({evicted:pulled});return shared;},seated:()=>events.push({seated:true}),left:(_c,at)=>events.push({left:at})});
 if(out&&door===2)w.grid.at=(_x,y)=>y>.8?255:0;
 if(out)g.exit(c);else g.enter(c,geometry.doors.find(d=>d.n===door),driver);
 const states=[];
 for(let i=0;i<frames;i++){
   events.length=0;const change=changes[i]??{};
   if(change.car)Object.assign(c,change.car);
   if(change.knock)w.knock(...change.knock);
   if(change.cancel)g.cancel();else g.update(1/fps);
   // The actual source calls this once per rendered frame, independently of
   // GetIn.update. Each trace deliberately uses one render per source step.
   let shut=0;Car.onShut=()=>shut++;c.swing(1/fps);
   const a=w.anim,p=g.play;
   states.push({change,events:events.map(e=>({...e})),play:p?{kind:p.kind,door:p.door,phase:p.phase,t:p.t,...(p.kind==='in'?{driver:p.driver,shared_door:!!p.sharedDoor,from:p.from,h0:p.h0}:{})}:null,entry_driver:c.entryDriver,door_state:c.door?Array.from(c.door):null,shut,car:{x:c.x,y:c.y,h:c.h,vx:c.vx,vy:c.vy,w:c.w},walker:{x:w.x,y:w.y,h:w.h,z:w.z,speed:w.speed,vx:w.vx,vy:w.vy,side:w.side,down:w.down,perch:w.perch,phase:a.phase,base_scale:w.base.elements[0],animation:{name:a.name,t:a.t,from:a.from,ft:a.ft,w:a.w,fade:a.fade,blend:a.blend,phase:a.phase,gait:a.gait}}});
 }
 cases.push({name,fps,door,driver,shared,out,initial,figure_size,states});
}
for(const fps of [30,60,120])for(const door of [1,2])add(`enter-${door}-${fps}`,{fps,door,frames:fps*3});
add('driving-door-pull',{driver:true,initial:{x:-.2774999737739563,y:1.425},frames:150});
add('passenger-driver-other-door',{door:2,driver:true,initial:{x:-.2774999737739563,y:-1.425},frames:150});
add('passenger-driver-shared-door',{door:2,driver:true,shared:true,initial:{x:-.2774999737739563,y:-1.425},frames:150});
add('car-braking-and-receding',{changes:{0:{car:{vx:8,vy:-3,w:1}},15:{car:{x:.4,y:.1,h:.15}}},frames:220});
add('approach-timeout',{changes:Object.fromEntries(Array.from({length:250},(_,i)=>[i,{car:{x:i*.1+10}}])),frames:255});
for(const [phase,frame] of [['walk',5],['open',10],['sit',35]])add('cancel-'+phase,{initial:phase==='walk'?{}:{x:-.2774999737739563,y:1.425},driver:true,changes:{[frame]:{cancel:true}},frames:frame+3});
add('cancel-pull',{driver:true,initial:{x:-.2774999737739563,y:1.425},changes:{30:{cancel:true}},frames:34});
for(const fps of [30,60,120])add('exit-'+fps,{out:true,fps,frames:fps});
add('exit-walled-driver-door',{out:true,door:2,frames:60});
add('exit-autoclose-moving',{out:true,changes:{12:{car:{vx:2,vy:0}}},frames:60});
add('exit-moving-pose',{out:true,changes:{8:{car:{x:.5,y:-.3,h:.2}}},frames:60});
for(const frame of [2,15])add('cancel-exit-'+frame,{out:true,changes:{[frame]:{cancel:true}},frames:frame+3});
add('overhead-gait',{figure_size:1.35,frames:200});
add('knock-host-cancellation',{changes:{12:{knock:[2,-1],cancel:true}},frames:16});
const files=['src/getin.ts','src/driverExit.ts','src/car.ts','src/people.ts','src/figures.ts','public/figures.glb','public/cars.glb'];
const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/boarding.json',root),JSON.stringify({source:'actual GetIn enter/exit/update/cancel, Walker sync/knock, Anim and loaded hatch door geometry/open/swing; recorded hooks, not live driver actors; one explicit render swing per trace step',hashes,clips,cases}));
console.log(`Exported ${cases.length} boarding traces / ${cases.reduce((n,c)=>n+c.states.length,0)} source steps`);
