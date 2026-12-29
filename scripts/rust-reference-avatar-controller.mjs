// Actual LifeSize.claim/pose/frame on real source rig. Renderer/resource-only
// collaborators are inert; the animation, gaze, footing and DriverExit run.
// Reproduce the fixture with Node 24 in a checkout of f4c7bf030, before
// the TypeScript game was removed. Its PlayerFooting.sit corrects the feet
// in the seat frame during DriverExit (frames 74 through 80).
import{sourceKind,sourceAction}from'./rust-reference-avatar-clips.mjs';import*as THREE from'three';import{readFileSync,writeFileSync}from'node:fs';import{gzipSync,gunzipSync}from'node:zlib';import{createHash}from'node:crypto';
const{LifeSize}=await import('../src/rocketbox.ts'),{DriverExit}=await import('../src/driverExit.ts');const root=new URL('../',import.meta.url),{kind}=sourceKind('female-adult-01','f');
const life=Object.create(LifeSize.prototype);Object.assign(life,{group:new THREE.Group(),middle:{frame(){}},enabled:true,warmed:[true],kinds:[kind],baseKinds:Array(14).fill(0),figureActions:Object.fromEntries(Object.entries(kind.clips).filter(([k])=>sourceAction(k))),live:new Map(),spare:[[]],ids:new WeakMap(),ids_:0,on:true,cam:new THREE.Vector3(),waiting:[],state:'ready',offered:[],waitingPriority:0,reserved:0,nextSeen:false,batches:{available:false,setEnabled(){}},umbrellas:{instanceMatrix:{},setMatrixAt(){},setColorAt(){}}});
const fig={self:true,lifeSize:true,avatarSeed:0,colours(){return undefined;}},camera=new THREE.PerspectiveCamera(),geometry=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/avatar-source.json.gz',root)))),names=geometry.parts[0].joints,inverse=geometry.parts[0].bone_inverse.map(a=>new THREE.Matrix4().fromArray(a));
const inputs=[],add=(name,extra={})=>inputs.push({name,time:0,from:null,from_time:0,from_weight:0,looped:['idle','walk','jog','run','bike','moto'].includes(name),from_looped:false,blend:false,gait:0,phase:.23,foot_down:0,position:[0,0,0],yaw:0,scale:[1.35,1.35,1.35],dt:.016,idle_choice:.73,forward:[.8,-.1,.55],ground:'flat',...extra});
add('idle',{dt:0});for(let i=0;i<8;i++)add('idle',{yaw:.12*i,ground:i<4?'flat':'slope'});
for(let i=0;i<20;i++)add(i<5?'walk':i<12?'jog':'run',{position:[i*.075,0,-i*.025],gait:Math.min(2,i/8),blend:true,ground:'slope'});
for(let i=0;i<8;i++)add('walk',{position:[1.42-i*.045,0,-.5],yaw:.2});
for(let i=0;i<8;i++)add('idle',{position:[1.1,0,-.5]});
for(const t of[0,.13,.29,.44,.66,.9])add('jump',{time:t,position:[1.1,.3,-.5],from:'run',from_time:.3,from_weight:.4,from_looped:true});
for(let i=0;i<7;i++)add('fall',{time:i===0?.02:99,position:[1.1,0,-.5],from:'jump',from_time:.8,from_weight:.3});
for(let i=0;i<9;i++)add('idle',{position:[1.1,0,-.5]});
for(const name of['getin','bike','bike','moto','moto','getin','idle'])add(name,{time:.3,foot_down:name==='bike'?1:.45,position:[2,0,-1],dt:.033});
const seat=new THREE.Matrix4().compose(new THREE.Vector3(2,.9,-1),new THREE.Quaternion().setFromEuler(new THREE.Euler(.1,.6,-.12)),new THREE.Vector3(.85,.91,.88));
for(const progress of[0,0,.1,.3,.5,.7,.9,1])add('idle',{position:[2.8,.2,-.8],seat:{seat:seat.toArray(),door:[2.6,1.4],elapsed:progress*.62,duration:.62}});
// Reach real source idle succession/phone visibility with explicit presentation
// randomness. No shared city RNG is touched.
for(let i=0;i<130;i++)add('idle',{position:[2.8,.2,-.8],dt:.125,idle_choice:.99});
inputs.push({release:true});add('run',{position:[10,0,4],phase:.8});add('idle',{position:[10,0,4],dt:0});
const profile=(name,x,z)=>name==='slope'?.12*x+.08*z:0,frames=[];const random=Math.random;
for(const input of inputs){const calls=[];let random_calls=0;if(input.release){life.frame(.016,true,camera);frames.push({input});continue;}
 const matrix=new THREE.Matrix4().compose(new THREE.Vector3(...input.position),new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0,1,0),input.yaw),new THREE.Vector3(...input.scale));input.target=matrix.toArray();
 const direction=new THREE.Vector3(...input.forward).normalize();camera.position.set(0,1.7,0);camera.lookAt(camera.position.clone().add(direction));camera.updateMatrixWorld(true);camera.getWorldDirection(direction);input.camera_forward=direction.toArray();
 const anim={name:input.name,t:input.time,from:input.from??undefined,ft:input.from_time,w:input.from_weight,blend:input.blend,gait:input.gait,phase:input.phase,footDown:input.foot_down,clips:Object.fromEntries(Object.keys(kind.clips).map(k=>[k,{loop:k===input.name?input.looped:k===input.from?input.from_looped:false}]))};
 if(input.seat){const s=input.seat;const exit=new DriverExit(new THREE.Matrix4().fromArray(s.seat),...s.door,false);exit.elapsed=s.elapsed;anim.driverExit=exit;}
 if(!life.claim(fig,0,matrix,anim,-1))throw Error('source rejected qualified foreground input '+JSON.stringify({name:input.name,on:life.on,keys:Object.keys(life.figureActions),frames:frames.length}));Math.random=()=>{random_calls++;return input.idle_choice;};try{life.frame(input.dt,true,camera,(x,z)=>{calls.push([x,z]);return profile(input.ground,x,z);});}finally{Math.random=random;}
 const p=[...life.live.values()][0];p.root.updateMatrixWorld(true);const unroot=p.root.matrixWorld.clone().invert();const palette=Float32Array.from(names.flatMap((name,i)=>new THREE.Matrix4().multiplyMatrices(unroot,p.root.getObjectByName(name).matrixWorld).multiply(inverse[i]).toArray()));
 frames.push({input,calls,random_calls,root:p.root.matrix.toArray(),phone:p.phone.visible,speed:p.speed,phase:p.phase,stride_sign:p.strideSign,stride_yaw:p.strideYaw,rest:p.rest,samples:Object.keys(p.w).map(k=>({clip:k,weight:p.actions[k].getEffectiveWeight(),time:p.actions[k].time})),palette:[...palette]});
}
const hash=b=>createHash('sha256').update(b).digest('hex');writeFileSync(new URL('rust/tests/fixtures/avatar-controller.json.gz',root),gzipSync(JSON.stringify({source_hashes:Object.fromEntries(['src/rocketbox.ts','src/driverExit.ts','src/avatarGaze.ts','src/playerFooting.ts'].map(p=>[p,hash(readFileSync(new URL(p,root)))])),frames,qualification:'Actual source LifeSize.claim/pose/frame, DriverExit, Three mixer, gaze/footing on selected source rig; renderer-only pool collaborators inert. Explicit presentation random, no game/browser/GPU.'})));
console.log(`Exported ${frames.length} source controller frames; ${frames.filter(f=>f.phone).length} visible-phone frames`);
