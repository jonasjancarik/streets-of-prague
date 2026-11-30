// Actual Car.update Physical handoff + rolling; no native/bridge admission.
import './offline-city.mjs';
import {loadModels,carModule as C,three} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
const root=new URL('../',import.meta.url);await loadModels();three.TextureLoader.prototype.load=function(){return new three.Texture();};
const classes=['hatch','sedan','suv','van','coupe','estate','taxi','pickup','police'];new C.CarPool(new three.Scene()).prepare(classes.map(type=>({type})));
const {Rollover}=await import('../src/rollover.ts'),{onCrash}=await import('../src/impacts.ts');
const roll=r=>r?{angle:r.angle,rate:r.rate,lift:r.lift,moving:r.moving,pivot:r.pivot,pivot_x:r.pivotX}:null;
const damage=c=>({blows:c.blows.map(b=>({...b})),version:c.dentVersion,broken:c.broken,ram:!!c.ram});
let events=[],rolled=null,heightCalls=0,atCalls=0;const originalStep=Rollover.prototype.step,originalKnock=C.Car.prototype.knock;
Rollover.prototype.step=function(dt){const step=originalStep.call(this,dt);rolled={...step,corner:step.corner??null};return step;};
C.Car.prototype.knock=function(x,y,speed,nx,ny){const result=originalKnock.call(this,x,y,speed,nx,ny);if(!this.two&&speed>=C.DENT.from)events.push({kind:'knock',x,y,speed,normal:nx===undefined?null:[nx,ny],damage:this.damage,version:this.dentVersion});return result;};
const unlisten=onCrash(e=>events.push({kind:'crash',speed:e.speed,type:e.kind,x:e.x,y:e.y,mass:e.mass,damage:e.a.damage,version:e.a.dentVersion}));
const runs=[];
function run(def){
 const c=new C.Car(def.kind,()=>.5,0,0,0);c.spec=C.TYPES[def.kind];c.variant=null;c.mode='player';c.touchDriving=!!def.touch;
 if(def.setup==='tip'){c.vx=8;c.vy=3;c.w=.2;c.tip(def.side,def.speed);}else if(def.setup==='lying'){c.roll=Rollover.lying(c.spec,def.angle);c.lean=-def.angle;if(def.angle===Math.PI)c.landed(c.spec.W/2,c.spec.H,def.angle,5);}
 const initial={body:[c.x,c.y,c.h,c.vx,c.vy,c.w,c.damage,c.lean,c.sunk,c.skidFront,c.skidBack],braking:c.braking,roll:roll(c.roll),damage:damage(c)};let frame=0,elapsed=0;const frames=[];
 const height=(x,y)=>{heightCalls++;return def.setup==='natural'&&def.side*y>=3?.3:0;};const at=(x,y)=>{atCalls++;return def.scene==='wall'&&x>=6?255:0;};const grid={height,at};let lastVersion=c.dentVersion,lastBroken=c.broken;
 while(elapsed<def.seconds-1e-9){const dt=Math.min(def.dt,def.seconds-elapsed),delta=def.setup==='natural'&&frame===8?[0,def.side*18]:null;if(delta){c.vx+=delta[0];c.vy+=delta[1];}
  events=[];rolled=null;heightCalls=atCalls=0;const before=!!c.physics,ctl={throttle:def.setup==='tip'?.4:0,steer:0,handbrake:def.setup!=='tip'},impact=c.update(dt,ctl,grid,'physical'),handoff=before&&!c.physics&&!!c.roll,p=c.physics;
  const changed=c.dentVersion!==lastVersion||c.broken!==lastBroken;lastVersion=c.dentVersion;lastBroken=c.broken;
  frames.push({dt,controls:ctl,delta,impact,rolled,handoff,height_calls:heightCalls,at_calls:atCalls,events:events.map(e=>({...e})),body:[c.x,c.y,c.h,c.vx,c.vy,c.w,c.damage,c.lean,c.sunk,c.skidFront,c.skidBack],braking:c.braking,overturned:c.overturned,roll:roll(c.roll),physical:p?{state:[p.up,p.still,p.rollAngle,p.speed,p.spin],tipped:p.tipped,planted:p.planted,tumbling:p.tumbling,contacts:p.wheels.map(w=>w.contact)}:null,damage_version:c.dentVersion,broken:c.broken,...(changed?{damage:damage(c)}:{})});elapsed+=dt;frame++;
 }runs.push({definition:def,initial,frames});
}
for(const kind of classes)for(const dt of [1/30,1/60,1/120])for(const side of [-1,1])run({kind,dt,side,setup:'natural',scene:'open',seconds:8});
for(const kind of classes)for(const dt of [1/30,1/60,1/120])for(const side of [-1,1])for(const speed of [4,12])run({kind,dt,side,speed,setup:'tip',scene:'wall',seconds:2.5});
for(const kind of classes)for(const dt of [1/30,1/60,1/120])for(const angle of [0,1.4,Math.PI])run({kind,dt,angle,setup:'lying',scene:'open',touch:kind==='van',seconds:1});
unlisten();const files=['src/car.ts','src/physicalHandling.ts','src/rollover.ts','src/impacts.ts','public/cars.glb'];const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/car-rollover.json.gz',root),gzipSync(JSON.stringify({source:'actual Car.update Physical/rolling phases, real Rollover and damage; explicit external blow/fixture kerb, empty dynamic registries, exact world query counts; lossless damage snapshots at every change; no native/rim/overboard admission',hashes,runs}),{level:9}));
console.log(`Exported ${runs.length} actual Car rollover traces/${runs.reduce((n,r)=>n+r.frames.length,0)} steps/${runs.reduce((n,r)=>n+r.frames.filter(f=>f.handoff).length,0)} Physical handoffs/${runs.reduce((n,r)=>n+r.frames.filter(f=>f.rolled?.corner).length,0)} rolling corner landings`);
