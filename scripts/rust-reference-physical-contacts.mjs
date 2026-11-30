// Actual PhysicalHandling.advance Landing output. Ground changes are explicit
// fixture environment inputs, not an alternate implementation of the controller.
import './offline-city.mjs';
import {loadModels,carModule as C,three} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
const root=new URL('../',import.meta.url);await loadModels();
three.TextureLoader.prototype.load=function(){return new three.Texture();};
const classes=['hatch','sedan','suv','van','coupe','estate','taxi','pickup','police'];
new C.CarPool(new three.Scene()).prepare(classes.map(type=>({type})));
const {PhysicalHandling}=await import('../src/physicalHandling.ts'),{drivingSpec}=await import('../src/driveTune.ts');
const cases=[];
for(const kind of classes)for(const dt of [1/30,1/60,1/120,null])for(const drop of [.3,3,12]){
 const definition={kind,dt,drop,grade:drop===3?.07:0,cross:drop===3?.02:0,base:10,change_frame:8},c=new C.Car(kind,()=>.5,12.5,-18.25,.37);c.spec=C.TYPES[kind];c.variant=null;
 let frame=0,elapsed=0;const height=(x,y)=>definition.base+definition.grade*x+definition.cross*y-(frame>=definition.change_frame?drop:0),s=drivingSpec(c.spec),ph=new PhysicalHandling(c,s,C.axlesOf(c),height),frames=[];
 while(elapsed<5-1e-9){const dt=Math.min(5-elapsed,definition.dt??[1/60,.025,1/120][frame%3]),controls={throttle:0,steer:0,handbrake:true},landing=ph.advance(c,s,controls,1,dt,height);
  c.x+=c.vx*dt;c.y+=c.vy*dt;
  const state=[c.x,c.y,c.h,c.vx,c.vy,c.w,...ph.origin,...ph.axes,ph.steer,...[0,1,2,3].map(i=>ph.travel(i)),c.skidFront,c.skidBack];
  frames.push({dt,controls,landing,...(frame%15===0||landing?{state}:{} )});elapsed+=dt;frame++;
 }
 cases.push({definition,frames});
}
const files=['src/physicalHandling.ts','src/car.ts','src/driveTune.ts','public/cars.glb'];const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/physical-contacts.json.gz',root),gzipSync(JSON.stringify({source:'actual PhysicalHandling.advance hardest hull contact in source order; explicit dropped ground fixture and authored axle geometry; no dents, rims, player injury or native admission',hashes,cases}),{level:9}));
console.log(`Exported ${cases.length} actual Physical contact traces/${cases.reduce((n,c)=>n+c.frames.length,0)} steps/${cases.reduce((n,c)=>n+c.frames.filter(f=>f.landing).length,0)} contacts/${cases.reduce((n,c)=>n+c.frames.filter(f=>f.landing?.speed>.8).length,0)} hard contacts`);
