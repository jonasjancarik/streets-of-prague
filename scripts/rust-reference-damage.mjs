// Source Car damage and Physical wheel-bend/landing ordering. CPU fixture only.
import './offline-city.mjs';
import {loadModels,carModule as C,three} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
import ts from 'typescript';
const root=new URL('../',import.meta.url);await loadModels();three.TextureLoader.prototype.load=function(){return new three.Texture();};
const classes=['hatch','sedan','suv','van','coupe','estate','taxi','pickup','police'];new C.CarPool(new three.Scene()).prepare(classes.map(type=>({type})));
const text=readFileSync(new URL('src/car.ts',root),'utf8'),ast=ts.createSourceFile('car.ts',text,ts.ScriptTarget.Latest,true),parts=[];
for(const n of ast.statements){if(ts.isFunctionDeclaration(n)&&['blowMove','blowsMove'].includes(n.name?.text)||ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>['ease','fract'].includes(d.name.getText(ast))))parts.push(n.getText(ast));}
if(parts.length!==4)throw Error('actual source displacement helpers moved');
const {clamp}=await import('../src/network.ts');
const displacement=new Function('DS','clamp',ts.transpileModule(parts.join('\n'),{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText+'\nreturn blowsMove;')(C.DENT_SHAPE,clamp);
const damage=c=>({blows:c.blows.map(b=>({...b})),version:c.dentVersion,broken:c.broken,ram:!!c.ram});
const samples=[];
for(const kind of [...classes,'bike','moto'])for(const ram of kind==='police'?[false,true]:[false]){
 const c=new C.Car(kind,()=>.5,12.5,-18.25,.37);c.spec=C.TYPES[kind];c.variant=null;if(ram)c.armour();const s=c.spec,ops=[];
 const opspec=[];
 for(const force of [2.9,3,3.15,3.15625,3.1562500000000004,4.499999999999999,4.5,8,20])for(const[a,l]of[[s.L/2,s.W/2],[-s.L/2,-s.W/2],[0,s.W/2]]){const co=Math.cos(c.h),sn=Math.sin(c.h);opspec.push({kind:'knock',x:c.x+co*a-sn*l,y:c.y+sn*a+co*l,force,push:force===8?[.3,-.8]:null});}
 for(let i=0;i<20;i++)opspec.push({kind:'dent',along:(i%5-2)*s.L/5,left:i%2?s.W/2:-s.W/2,levels:i%4===0?.01:1+(i%3),push:i%3===0?[Math.cos(i),Math.sin(i)]:null});
 for(const angle of [-Math.PI/2,Math.PI,1.1])for(const speed of [1,2,8,20])opspec.push({kind:'landed',across:s.W/2,up:s.H,angle,speed});
 for(const op of opspec){if(op.kind==='knock')c.knock(op.x,op.y,op.force,...(op.push??[]));else if(op.kind==='dent')c.dent(op.along,op.left,op.levels,op.push??undefined);else c.landed(op.across,op.up,op.angle,op.speed);
  const ax=s.two?null:C.axlesOf(c),hubs=ax?[[ax.front,ax.radius,-ax.track/2],[ax.front,ax.radius,ax.track/2],[ax.rear,ax.radius,-ax.track/2],[ax.rear,ax.radius,ax.track/2]]:[],points=[...hubs,[s.L/2,.5,-s.W/2],[0,1,-s.W/2],[0,s.H,0],[-s.L/2,.7,s.W/2]];
  ops.push({input:op,state:damage(c),probes:points.map(p=>({point:p,move:displacement(c.blows,...p,[0,0,0]),bend:C.wheelBend(c.blows,...p)}))});
 }
 samples.push({kind,ram,ops});
}
// At capacity the nearest source record can merge opposite equal pushes. The
// length||1 fallback preserves the resulting zero direction, which restore must
// accept as inert source damage rather than replace or reject it.
{
 const c=new C.Car('hatch',()=>.5,12.5,-18.25,.37);c.spec=C.TYPES.hatch;c.variant=null;const s=c.spec,ops=[];
 const inputs=[...Array.from({length:8},(_,i)=>({kind:'dent',along:s.L/2,left:s.W/2-i*s.W/7,levels:.1,push:[-1,0]})),{kind:'dent',along:-s.L/2,left:s.W/2,levels:.1,push:[1,0]}];
 for(const op of inputs){c.dent(op.along,op.left,op.levels,op.push);const ax=C.axlesOf(c),points=[[ax.front,ax.radius,-ax.track/2],[ax.front,ax.radius,ax.track/2],[ax.rear,ax.radius,-ax.track/2],[ax.rear,ax.radius,ax.track/2],[s.L/2,.5,-s.W/2],[0,1,-s.W/2],[0,s.H,0],[-s.L/2,.7,s.W/2]];ops.push({input:op,state:damage(c),probes:points.map(p=>({point:p,move:displacement(c.blows,...p,[0,0,0]),bend:C.wheelBend(c.blows,...p)}))});}
 if(!c.blows.some(b=>b.dx===0&&b.dy===0&&b.dz===0))throw Error('source zero-direction capacity regression changed');
 samples.push({kind:'hatch',ram:false,ops});
}
const {PhysicalHandling}=await import('../src/physicalHandling.ts'),{onCrash}=await import('../src/impacts.ts');
const originalAdvance=PhysicalHandling.prototype.advance,originalKnock=C.Car.prototype.knock;let currentLanding=null,events=[];
PhysicalHandling.prototype.advance=function(...args){const l=originalAdvance.apply(this,args);currentLanding=l?{...l}:null;return l;};
C.Car.prototype.knock=function(x,y,speed,nx,ny){const r=originalKnock.call(this,x,y,speed,nx,ny);if(!this.two&&speed>=C.DENT.from)events.push({kind:'knock',x,y,speed,normal:nx===undefined?null:[nx,ny],damage:this.damage,version:this.dentVersion});return r;};
const unlisten=onCrash(e=>events.push({kind:'crash',speed:e.speed,type:e.kind,x:e.x,y:e.y,mass:e.mass,damage:e.a.damage,version:e.a.dentVersion}));
const runs=[];
for(const kind of classes)for(const dt of [1/30,1/60,1/120])for(const setup of ['bent','drop']){
 const c=new C.Car(kind,()=>.5,12.5,-18.25,.37);c.spec=C.TYPES[kind];c.variant=null;c.mode='player';
 if(setup==='bent'){c.knock(c.x+Math.cos(c.h)*c.spec.L/2-Math.sin(c.h)*c.spec.W/2,c.y+Math.sin(c.h)*c.spec.L/2+Math.cos(c.h)*c.spec.W/2,15);}
 let frame=0,elapsed=0;const base=10,drop=3,height=(x,y)=>base+(setup==='bent'?.015*x+.01*y:0)-(setup==='drop'&&frame>=8?drop:0),grid={height,at:()=>0},frames=[],initial=damage(c);
 while(elapsed<3-1e-9){const h=Math.min(dt,3-elapsed),ctl={throttle:setup==='bent'?.5:0,steer:setup==='bent'?.15:0,handbrake:setup==='drop'};events=[];currentLanding=null;
  const impact=c.update(h,ctl,grid,'physical');if(c.roll)throw Error(`unqualified rollover boundary ${kind}/${setup}/${frame}`);
  const state=[c.x,c.y,c.h,c.vx,c.vy,c.w,c.damage,...c.physics.origin,...c.physics.axes,c.physics.steer,...[0,1,2,3].map(i=>c.physics.travel(i)),c.skidFront,c.skidBack];
  frames.push({dt:h,controls:ctl,landing:currentLanding,impact,events:events.map(e=>({...e})),state,damage:damage(c),wheel_damage:c.physics.wheels.map(w=>[w.toe,w.grip,w.scrub]),bent_by:c.physics.bentBy});elapsed+=h;frame++;
 }
 runs.push({kind,setup,initial,frames});
}
unlisten();
const files=['src/car.ts','src/physicalHandling.ts','src/driveTune.ts','src/impacts.ts','public/cars.glb'];const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/vehicle-damage.json.gz',root),gzipSync(JSON.stringify({source:'actual Car.knock/dent/landed + AST-executed original blowsMove + wheelBend; actual Car.update landing/dent/bend/crash order with empty dynamic registries; no native deformation/rims/rollover qualification',hashes,samples,runs}),{level:9}));
console.log(`Exported ${samples.length} damage sequences/${samples.reduce((n,c)=>n+c.ops.length,0)} operations and ${runs.length} actual Car runs/${runs.reduce((n,c)=>n+c.frames.length,0)} steps/${runs.reduce((n,c)=>n+c.frames.filter(f=>f.landing?.speed>.8).length,0)} hard landing steps`);
