// Actual source Car physicalStep/move + impacts.ts + actual main sound listener.
// Analytic CPU fixture world with genuinely empty registered dynamic obstacles;
// this is not a streamed/native world or actor-producer admission.
import './offline-city.mjs';
import {loadModels,carModule as C,three} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {root,program} from './rust-source-crash-audio.mjs';
const api=new Function(program)();await loadModels();three.TextureLoader.prototype.load=function(){return new three.Texture();};new C.CarPool(new three.Scene()).prepare([{type:'hatch'}]);
const {sourcePan}=await import('../src/soundmix.ts');
const {PhysicalHandling}=await import('../src/physicalHandling.ts'),{drivingSpec}=await import('../src/driveTune.ts'),{onCrash}=await import('../src/impacts.ts');
const contexts=[{active:'emitter',right:null},{active:'emitter',right:{x:0,z:1}},{active:'fixed',position:[-7,3],occupied:null,right:null},{active:'fixed',position:[-7,3],occupied:77,right:{x:1,z:0}}],ids=new WeakMap();let nextId=0,current=null,phase='physical',step=0;
const move=C.Car.prototype.move;C.Car.prototype.move=function(...args){const previous=phase;phase='move';try{return move.apply(this,args);}finally{phase=previous;}};
const stop=onCrash(e=>{if(!current)throw Error('No fixture motion owner');if(e.b!==null)throw Error('Intrinsic source fixture unexpectedly emitted body-body event');const actor=ids.get(e.a),body=[e.a.x,e.a.y],calls=[];for(const context of contexts){const occupied=context.active==='emitter'?e.a:context.occupied===null?null:{id:context.occupied},position=context.active==='emitter'?body:context.position;api.dispatch(e,{crash(actual,distance,east,north,mine){calls.push({context,...{distance,east,north,mine},listener:position,pan:mine?0:sourcePan(east,north,distance,30,context.right)});}},()=>position[0],()=>position[1],occupied);}
 current.frames[step].events.push({actor,phase,impact:{speed:e.speed,kind:e.kind,x:e.x,y:e.y,mass:e.mass},body,calls});});
const cases=[];function run(name,options={}){
 const def={x:0,y:0,speed:8,dt:1/60,frames:140,initial_height:8,wall:null,move_only:false,...options};const c=new C.Car('hatch',()=>.5,def.x,def.y,0);c.spec=C.TYPES.hatch;c.variant=null;c.mode='player';c.vx=def.speed;ids.set(c,nextId++);
 if(!def.move_only)c.physics=new PhysicalHandling(c,drivingSpec(c.spec),C.axlesOf(c),()=>def.initial_height);
 current={name,definition:def,actor:ids.get(c),frames:[]};const grid={height:()=>0,at:(x)=>def.wall!==null&&x>=def.wall?255:0};
 for(step=0;step<def.frames;step++){phase='physical';current.frames.push({events:[]});const f=current.frames[step];f.returned=def.move_only?c.move(def.dt,grid):c.update(def.dt,{throttle:0,steer:0,handbrake:false},grid,'physical');f.after=[c.x,c.y];}
 cases.push(current);current=null;return cases.at(-1);
}
run('move-wall',{x:5,wall:6,move_only:true,frames:1,dt:1/30,initial_height:0});
run('move-wall-zero-dt',{x:5,wall:6,move_only:true,frames:1,dt:0,initial_height:0});
const drop=run('physical-drop'),first=drop.frames.flatMap(f=>f.events).find(e=>e.phase==='physical'&&e.impact.kind==='car');if(!first)throw Error('Actual physical fixture did not produce a real landing');
const both=run('physical-drop-wall',{wall:first.body[0]+C.TYPES.hatch.L/2+.03});if(!both.frames.some(f=>f.events.length>=2&&f.events[0].phase==='physical'&&f.events[1].phase==='move'))throw Error('Actual source fixture did not produce ordered landing+move in one step');
stop();C.Car.prototype.move=move;
const files=['src/car.ts','src/physicalHandling.ts','src/impacts.ts','src/main.ts','public/cars.glb'];const metadata={source:'actual Car physicalStep/move callbacks + impacts.ts delivery + extracted main.ts sound listener; analytic fixture terrain/flat wall and actual empty dynamic registries; no GPU/audio/device/native admission',hashes:Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')])),contexts,cases};writeFileSync(new URL('rust/tests/fixtures/motion-impact-audio.json',root),JSON.stringify(metadata)+'\n');console.log(`Exported ${cases.length} source motion runs/${cases.reduce((n,c)=>n+c.frames.length,0)} steps/${cases.reduce((n,c)=>n+c.frames.reduce((n,f)=>n+f.events.length,0),0)} source callbacks`);
