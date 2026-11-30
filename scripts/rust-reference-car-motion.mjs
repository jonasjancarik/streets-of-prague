// Actual source Car.update/move/collideGrid; empty registered dynamic obstacles
// are an explicit fixture scene, not a native population/readiness substitute.
import './offline-city.mjs';
import {loadModels,carModule as C,three} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
const root=new URL('../',import.meta.url);
await loadModels();
three.TextureLoader.prototype.load=function(){return new three.Texture();};
new C.CarPool(new three.Scene()).prepare([{type:'hatch'}]);
const {posts}=await import('../src/posts.ts'),{fences}=await import('../src/fences.ts'),{looseFurniture}=await import('../src/looseFurniture.ts'),{shelterGlass}=await import('../src/shelterGlass.ts');
const shade=await import('../src/shading.ts'),tune=await import('../src/driveTune.ts'),{onCrash}=await import('../src/impacts.ts');
const defaults={...tune.DRIVE_TUNE},original={};let calls=[],queries=[],crashes=[],knocks=[];
for(const [name,o]of [['furniture',looseFurniture],['glass',shelterGlass],['posts',posts],['fences',fences]]){
 original[name]=o.collide;o.collide=function(c){calls.push(name);return original[name].call(this,c);};
}
const originalGrid=C.Car.prototype.collideGrid,originalKnock=C.Car.prototype.knock;
C.Car.prototype.collideGrid=function(g){calls.push('grid');return originalGrid.call(this,g);};
C.Car.prototype.knock=function(x,y,speed,nx,ny){if(!this.two&&speed>=C.DENT.from)knocks.push({x,y,speed,normal:[nx,ny]});return originalKnock.call(this,x,y,speed,nx,ny);};
const unlisten=onCrash(e=>crashes.push({speed:e.speed,kind:e.kind,x:e.x,y:e.y,mass:e.mass}));
const cases=[];
const state=c=>({dents:c.two?null:{blows:c.blows.map(b=>({...b})),version:c.dentVersion,broken:c.broken,ram:!!c.ram},body:[c.x,c.y,c.h,c.vx,c.vy,c.w,c.damage,c.skidFront,c.skidBack],braking:c.braking,lean:c.lean,pedaling:c.pedaling,fall:c.fell??null,tipped:c.tipped??null,wheels:c.wheels?{lean:c.wheels.lean,slip:c.wheels.slip,squeeze:c.wheels.squeeze,bump:c.wheels.bump}:null});
function run(def){
 const car=new C.Car(def.kind,()=>.5,def.x??0,def.y??0,def.h??0);car.spec=C.TYPES[def.kind];car.variant=null;car.mode='player';car.vx=(def.speed??0)*Math.cos(car.h);car.vy=(def.speed??0)*Math.sin(car.h);
 Object.assign(tune.DRIVE_TUNE,defaults,def.tuning??{});shade.WET.value=def.wet??0;shade.SNOW.value=def.snow??0;shade.STREET_SNOW.value=def.street_snow??0;
 const height=(x,y)=>{const z=def.scene==='kerb'?(x>=2?def.step??.12:0):(def.grade??0)*x+(def.level??0);queries.push(['height',x,y,z]);return z;};
 const at=(x,y)=>{let n=0;if(def.scene==='wall')n=x>=6?255:0;if(def.scene==='corner')n=x>=4&&y>=1?255:0;if(def.scene==='blocked')n=255;queries.push(['at',x,y,n]);return n;};
 const grid={at,...(def.scene==='absent'?{}:{height})},initial=state(car),frames=[];
 for(let frame=0;frame<(def.frames??600);frame++){
  const dt=def.dt??[1/60,.025,1/120][frame%3],ctl={throttle:frame<300?def.throttle??1:frame<450?0:-1,steer:def.steer??0,handbrake:!!def.handbrake,cap:def.cap??null};
  calls=[];queries=[];crashes=[];knocks=[];
  const impact=def.move?car.move(dt,grid):car.update(dt,ctl,grid,'physical');
  frames.push({dt,controls:ctl,impact,calls,queries,crashes,knocks,...(frame%10===0||car.fell||impact?{state:state(car)}:{})});
  if(car.fell||impact)break; // main throwOff/dent-driven subsequent motion is gated.
 }
 cases.push({definition:def,initial,frames});
}
for(const kind of ['bike','moto'])for(const dt of [1/30,1/60,1/120]){
 for(const scene of ['plane','wall','kerb','absent'])run({kind,dt,scene});
 run({kind,dt,scene:'plane',wet:.9,snow:.7,street_snow:.8,steer:.7});
 run({kind,dt,scene:'plane',grade:.09,level:7,cap:5,steer:.2});
 run({kind,dt,scene:'kerb',speed:6,h:Math.acos(.2),throttle:0});
 run({kind,dt,scene:'corner',h:.4,speed:8,throttle:0});
}
run({kind:'bike',scene:'plane',grade:-.22,speed:8,throttle:-1,dt:1/120});
run({kind:'moto',scene:'wall',speed:40,throttle:0,dt:1/30});
run({kind:'moto',scene:'plane',tuning:{accel:.8,vmax:.9,brake:.7,grip:.85,radius:1.1,response:.75,drag:1.2},steer:.4});
for(const kind of ['hatch','van','pickup','police','bike','moto'])for(const scene of ['wall','blocked'])run({kind,scene,move:true,x:scene==='blocked'?0:5,speed:scene==='blocked'?.1:8,throttle:0,dt:1/30,frames:1});
run({kind:'hatch',scene:'plane',frames:120,dt:1/60});
run({kind:'hatch',scene:'absent',frames:120,dt:1/60});
Object.assign(tune.DRIVE_TUNE,defaults);unlisten();
const files=['src/car.ts','src/twoWheel.ts','src/driveTune.ts','src/impacts.ts'];
const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/car-motion.json.gz',root),gzipSync(JSON.stringify({source:'actual Car.update/move/collideGrid with actual empty dynamic registries and ordered callbacks; no native scene/rider/dent qualification',hashes,cases}),{level:9}));
console.log(`Exported ${cases.length} actual Car motion traces/${cases.reduce((n,c)=>n+c.frames.length,0)} steps, falls ${cases.filter(c=>c.frames.at(-1).state?.fall).length}`);
