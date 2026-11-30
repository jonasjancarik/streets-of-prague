// Actual source Car/collideBodies, source coast, real body/axle assets; CPU only.
import {loadModels,carModule as C,three} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
await loadModels();three.TextureLoader.prototype.load=function(){return new three.Texture();};
const classes=['hatch','sedan','suv','van','coupe','estate','taxi','pickup','police'];
new C.CarPool(new three.Scene()).prepare(classes.map(type=>({type})));
const {onCrash}=await import('../src/impacts.ts');let calls=[];
const unlisten=onCrash(e=>calls.push({speed:e.speed,x:e.x,y:e.y,mass:e.mass}));
const body=c=>[c.x,c.y,c.h,c.vx,c.vy,c.w,c.spin,c.damage,c.skidFront,c.skidBack,c.lean];
const damage=c=>({blows:c.blows.map(b=>({...b})),version:c.dentVersion,broken:c.broken});
const snapshot=c=>({body:body(c),physical:!!c.physics,roll:c.roll?{angle:c.roll.angle,rate:c.roll.rate,lift:c.roll.lift,moving:c.roll.moving,pivot:c.roll.pivot,pivot_x:c.roll.pivotX}:null,damage:damage(c)});
function make(kind,pose,mode){const c=new C.Car(kind,()=>.5,...pose.slice(0,3));c.spec=C.TYPES[kind];c.variant=null;c.mass=c.spec.mass;c.mode=mode;[c.vx,c.vy,c.w,c.spin]=pose.slice(3);return c;}
const pairs=[];
for(const kind of classes)for(const scenario of ['low','shunt','side']){
 const def={kind,scenario,roleA:'player',roleB:scenario==='low'?'traffic':'loose',immovable:scenario==='low',a:[0,0,0,scenario==='low'?2:scenario==='side'?25:17,0,.2,0],b:scenario==='side'?[1.5,1.2,.6,0,0,-.3,0]:[3.3,.3,.05,0,0,.1,0]};
 run(def);
}
for(const [scenario,a,b]of [['coincident',[0,0,0,3,0,0,0],[0,0,0,0,0,0,0]],['separating',[0,0,0,-2,0,0,0],[3,0,0,2,0,0,0]],['miss',[0,0,0,12,0,0,0],[8,0,0,0,0,0,0]],['rear',[0,0,0,-14,0,0,0],[-3.2,.6,.1,0,0,0,0]]])run({kind:'hatch',scenario,a,b,roleA:'player',roleB:'loose',immovable:false});
function run(def){
 const a=make('hatch',def.a,def.roleA),b=make(def.kind,def.b,def.roleB);calls=[];
 const ca=a.circles(),cb=b.circles(),hit=C.collideBodies(a,ca,a.r,1/a.mass,b,cb,b.r,def.immovable?0:1/b.mass);
 const contact={...C.contact};const resolved=[snapshot(a),snapshot(b)],events=[...calls];
 if(hit){a.knock(contact.x,contact.y,hit,-contact.nx,-contact.ny);b.knock(contact.x,contact.y,hit,contact.nx,contact.ny);if(!def.immovable&&hit>8){a.takeImpactDamage(hit-8);b.takeImpactDamage(hit-8);}}
 pairs.push({def,ca,cb,hit,contact,resolved,events,final:[snapshot(a),snapshot(b)]});
}
const coast=[];
for(const kind of classes)for(const slope of [0,.11]){
 const initial=[2,-3,.4,12,5,.7,.3],c=make(kind,initial,'loose'),frames=[];
 for(let i=0;i<45;i++){const dt=[1/60,.025,1/120][i%3];c.arcadeVelocity(c.spec,dt,{throttle:0,steer:0,handbrake:false},0,Math.cos(c.h),Math.sin(c.h),slope,1);frames.push({dt,body:body(c)});}
 coast.push({kind,slope,initial,frames});
}
// Existing Physical receives changed vx/vy/w exactly once through absorb().
const absorb=[];
for(const speed of [4,14]){
 const c=make('hatch',[0,0,0,0,0,0,0],'player'),grid={height:()=>0,at:()=>0},ctl={throttle:1,steer:0,handbrake:false},dt=1/60;
 for(let i=0;i<60;i++)c.update(dt,ctl,grid,'physical');
 const b=make('sedan',[c.x+3.2,c.y+.3,.05,0,0,0,0],'loose');c.vx=speed;
 const hit=C.collideBodies(c,c.circles(),c.r,1/c.mass,b,b.circles(),b.r,1/b.mass),before=snapshot(c),frames=[];
 for(let i=0;i<4;i++){c.update(dt,{throttle:0,steer:0,handbrake:false},grid,'physical');frames.push({body:body(c),origin:[...c.physics.origin],axes:[...c.physics.axes]});}
 absorb.push({speed,dt,hit,before,frames});
}
const poses=[];const posePool=new C.CarPool(new three.Scene());posePool.prepare([{type:'hatch'},{type:'sedan'},{type:'van'}]);
for(const [kind,h]of [['hatch',0],['hatch',1.2],['sedan',-.7],['van',2.8]]){
 const c=make(kind,[1,3,h,4,1,.2,0],'loose'),queries=[],height=(x,y)=>{const z=9+.04*x-.07*y;queries.push([x,y,z]);return z;};
 if(kind==='van')c.lean=.31;
 posePool.render([c],height,0,0,false);const matrix=new three.Matrix4();if(!posePool.matrixOf(c,matrix))throw Error('source car matrix absent');
 poses.push({kind,h,x:c.x,y:c.y,lean:c.lean,queries,matrix:[...matrix.elements]});
}
unlisten();const files=['src/car.ts','src/rollover.ts','src/physicalHandling.ts','public/cars.glb'];
const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL('../'+f,import.meta.url))).digest('hex')]));
writeFileSync(new URL('../rust/tests/fixtures/body-contact.json',import.meta.url),JSON.stringify({source:'Actual collideBodies/Car jolted/upset/knock/takeImpactDamage, null-control source arcadeVelocity, retained Physical absorb; ordinary classes, fixture-empty dynamic registries, no native production-readiness claim',hashes,pairs,coast,absorb,poses}));
console.log(`Exported ${pairs.length} body pairs, ${coast.length} coast traces/${coast.reduce((n,c)=>n+c.frames.length,0)} steps, ${absorb.length} retained Physical impulses`);
