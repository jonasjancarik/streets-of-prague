// Export immutable reference traces; TypeScript is a build/test oracle, never a native dependency.
import {registerHooks} from 'node:module';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import ts from 'typescript';
registerHooks({load(url,context,next){if(!url.endsWith('.ts'))return next(url,context);return{format:'module',shortCircuit:true,source:ts.transpileModule(readFileSync(new URL(url),'utf8').replaceAll('import.meta.env','({})'),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText};}});
const {carModule}=await import('./offline-city.mjs');
const {drivingSpec}=await import('../src/driveTune.ts');
const {PhysicalHandling}=await import('../src/physicalHandling.ts');
const spec=drivingSpec(carModule.TYPES.hatch);
const b=readFileSync(new URL('../public/cars.glb',import.meta.url));const j=JSON.parse(b.toString('utf8',20,20+b.readUInt32LE(12)));
const mounts=j.nodes.find(n=>n.name==='hatch').extras.wheelMounts;
const axles={front:mounts[0],rear:mounts[8],track:2*Math.abs(mounts[2]),radius:mounts[1]};
const phases=[{seconds:1,throttle:0,steer:0,handbrake:true},{seconds:8,throttle:1,steer:0},{seconds:3,throttle:.6,steer:.35},{seconds:4,throttle:-1,steer:0},{seconds:3,throttle:-1,steer:-.3},{seconds:2,throttle:0,steer:.8,handbrake:true}];
function trace(slope,variable){
 const car={x:0,y:0,h:0,vx:0,vy:0,w:0,braking:false,skidFront:0,skidBack:0};const ground=(x,y)=>slope*x;const ph=new PhysicalHandling(car,spec,axles,ground);let frame=0;const inputs=[],samples=[];
 for(const phase of phases){let elapsed=0;while(elapsed<phase.seconds-1e-9){const dt=Math.min(phase.seconds-elapsed,variable?[1/60,.05,1/120,1/30][frame%4]:1/60);const ctl={throttle:phase.throttle,steer:phase.steer,handbrake:!!phase.handbrake};inputs.push({dt,...ctl});ph.advance(car,spec,ctl,1,dt,ground);car.x+=car.vx*dt;car.y+=car.vy*dt;elapsed+=dt;frame++;
 if(frame%30===0||elapsed>=phase.seconds-1e-9)samples.push({frame,state:[car.x,car.y,car.h,car.vx,car.vy,car.w,...ph.origin,ph.steer,...[0,1,2,3].map(i=>ph.travel(i))]});}}
 return{slope,inputs,samples};
}
const cases=[trace(0,false),trace(.04,false),trace(0,true)];
if(JSON.stringify(cases)!==JSON.stringify([trace(0,false),trace(.04,false),trace(0,true)]))throw Error('Reference traces not reproducible');
const out=new URL('../rust/tests/fixtures/physical.json',import.meta.url);
mkdirSync(new URL('../rust/tests/fixtures/',import.meta.url),{recursive:true});
writeFileSync(out,JSON.stringify({reference:'aeab7ce9d6e1c944ebba6c4ee4b166ca2809d2cf',spec,axles,tolerance:1e-7,cases}));console.log(`Exported three repeatable physical traces (${cases.reduce((n,c)=>n+c.inputs.length,0)} steps)`);
