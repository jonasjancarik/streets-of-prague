// Actual Car.update + TileWorld.view/track, explicit analytic fields and certified
// empty dynamic registries. This is not a streamed/native provider qualification.
import './offline-city.mjs';
import {loadModels,carModule as C,three} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
import ts from 'typescript';
const root=new URL('../',import.meta.url);await loadModels();three.TextureLoader.prototype.load=function(){return new three.Texture();};
const classes=['hatch','sedan','suv','van','coupe','estate','taxi','pickup','police'];new C.CarPool(new three.Scene()).prepare(classes.map(type=>({type})));
const text=readFileSync(new URL('src/tiles.ts',root),'utf8'),ast=ts.createSourceFile('tiles.ts',text,ts.ScriptTarget.Latest,true),klass=ast.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='TileWorld');
function constant(file,name){const text=readFileSync(new URL(file,root),'utf8'),a=ts.createSourceFile(file,text,ts.ScriptTarget.Latest,true);for(const s of a.statements)if(ts.isVariableStatement(s))for(const d of s.declarationList.declarations)if(d.name.getText(a)===name)return d.initializer.getText(a);throw Error(name);}
const constants=[['src/tiles.ts','CLIMB'],['src/ground.ts','FASCIA'],['src/roofSurface.ts','ROOFTOP']].map(([f,n])=>`const ${n}=${constant(f,n)};`).join('\n'),names=['levelAt','lowestBridge','surfaceAt','guess','below','track','view'];
const methods=names.map(n=>klass.members.find(m=>m.name?.getText(ast)===n).getText(ast));
const compiled=ts.transpileModule(`${constants}\nconst RES=2;export const methods={${methods.join(',\n')}};`,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const {methods:M}=await import(`data:text/javascript;base64,${Buffer.from(compiled).toString('base64')}`);
const {posts}=await import('../src/posts.ts'),{fences}=await import('../src/fences.ts'),{looseFurniture}=await import('../src/looseFurniture.ts'),{shelterGlass}=await import('../src/shelterGlass.ts'),{onCrash}=await import('../src/impacts.ts'),{PhysicalHandling}=await import('../src/physicalHandling.ts'),{drivingSpec}=await import('../src/driveTune.ts'),shade=await import('../src/shading.ts');
shade.WET.value=shade.SNOW.value=shade.STREET_SNOW.value=0;
let calls=[],events=[];for(const[name,o]of[['furniture',looseFurniture],['glass',shelterGlass],['posts',posts],['fences',fences]]){const original=o.collide;o.collide=function(c){calls.push({kind:name,over:!!c.overboard,physical:!!c.physics});return original.call(this,c);};}
const originalKnock=C.Car.prototype.knock;C.Car.prototype.knock=function(x,y,speed,nx,ny){const r=originalKnock.call(this,x,y,speed,nx,ny);if(speed>=C.DENT.from)events.push({kind:'knock',x,y,speed,normal:nx===undefined?null:[nx,ny],damage:this.damage,version:this.dentVersion});return r;};
const unlisten=onCrash(e=>events.push({kind:'crash',x:e.x,y:e.y,speed:e.speed,mass:e.mass,type:e.kind,damage:e.a.damage,version:e.a.dentVersion}));
const over=c=>c.overboard?{...c.overboard,down:!!c.overboard.down}:null;
const bridge=c=>({overboard:over(c),fall_peak:c.fallPeak,last_deck:c.lastDeck??null,ashore:c.ashore??null,splashed:c.splashed,dropped:c.dropped});
const dent=c=>({blows:c.blows.map(b=>({...b})),version:c.dentVersion,broken:c.broken,ram:!!c.ram});
const state=c=>({body:[c.x,c.y,c.h,c.vx,c.vy,c.w,c.damage,c.lean,c.skidFront,c.skidBack],braking:c.braking,origin:c.physics?[...c.physics.origin]:null,axes:c.physics?[...c.physics.axes]:null,bridge:bridge(c),support:{level:c.level??null,gz:c.gz??null},physical:!!c.physics,roll:c.roll?{angle:c.roll.angle,rate:c.roll.rate,lift:c.roll.lift,moving:c.roll.moving,pivot:c.roll.pivot,pivot_x:c.roll.pivotX}:null});
const on=x=>x<12,deck=x=>8+.9*Math.max(0,Math.min(4,x-6)),normal=r=>r===null?{kind:'clear'}:r==='air'?{kind:'air'}:{kind:'wall',...r};
const runs=[];
for(const kind of classes)for(const scene of ['dry','wet'])for(const dt of [1/30,1/60,1/120])run({kind,scene,dt,seconds:6});
run({kind:'hatch',scene:'handoff',dt:0,seconds:0});
function run(def){
 const c=new C.Car(def.kind,()=>.5,0,0,0);c.spec=C.TYPES[def.kind];c.variant=null;c.mode='player';c.level=2;c.gz=8;c.vx=18;
 const tile={grid:{at:()=>0,indexAt:()=>0},levels:[{level:2,grid:{at:x=>on(x)?255:0},sample:x=>deck(x)}],trunkCells:new Map()};
 const world={...M,terrainRevision:1,terrainAt:(x,y,onWater)=>def.scene==='wet'&&!on(x)&&!onWater?-5:0,rooftopAt:()=>-Infinity,tileAt:()=>tile,facades:{stepAt:()=>false},waterAt:(x)=>def.scene==='wet'&&!on(x),cellAt:x=>def.scene==='handoff'||x>=12?255:0,rimAt:x=>x<11.65?null:x<12.4?{top:12.7,foot:10.4,nx:-1,ny:0}:'air'};
 if(def.scene==='handoff'){c.vx=0;c.physics=new PhysicalHandling(c,drivingSpec(c.spec),C.axlesOf(c),()=>8);c.physics.q.set([Math.cos(Math.PI/4),Math.sin(Math.PI/4),0,0]);c.physics.still=.7;c.overboard={level:2,z:8};c.fallPeak=8;}
 const initial={bridge:bridge(c),body:[c.x,c.y,c.h,c.vx,c.vy,c.w]},frames=[];let stopAfter=Infinity;
 for(let frame=0;frame<(def.seconds?Math.round(def.seconds/def.dt):1);frame++){
  if(frame>stopAfter)break;
  const consumed={splashed:c.splashed,dropped:c.dropped};c.splashed=false;c.dropped=0;calls=[];events=[];
  let count=0,hash=2166136261,sx=0,sy=0,wx=0,wy=0,weight=0;const probes=[];
  const record=(kind,x,y,value)=>{count++;const w=1+count%17;sx+=x;sy+=y;wx+=x*w;wy+=y*w;weight+=w;const tag=kind==='height'?0:kind==='at'?1:kind==='water'?2:value.kind==='clear'?3:value.kind==='air'?4:5;hash=(Math.imul(hash,16777619)^tag)>>>0;if(frame===0||count%127===0||def.scene==='handoff')probes.push({i:count,kind,x,y,value,over:over(c),level:c.level??null,gz:c.gz??null});};
  const grid={view(who){const view=world.view(who),wrapped={};for(const kind of ['height','at','rim','water'])wrapped[kind]=(x,y)=>{const v=view[kind](x,y);record(kind,x,y,kind==='rim'?normal(v):Number.isFinite(v)?v:null);return v;};return wrapped;}};
  const ctl={throttle:0,steer:0,handbrake:false},before=!!c.physics,impact=c.update(def.dt,ctl,grid,'physical');
  frames.push({consumed,controls:ctl,impact,handoff:before&&!c.physics&&!!c.roll,summary:[count,hash,sx/count,sy/count,wx/weight,wy/weight],probes,calls,events,state:state(c),damage:dent(c)});
  if(c.splashed||c.dropped>0)stopAfter=Math.min(stopAfter,frame+1); // one real following host outcome-consumption step
 }runs.push({definition:def,initial,frames});
}
unlisten();const hashes=Object.fromEntries(['src/car.ts','src/tiles.ts','src/physicalHandling.ts','src/rollover.ts','src/driveTune.ts','public/cars.glb'].map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/live-motion.json.gz',root),gzipSync(JSON.stringify({source:'actual Car.update and extracted unchanged TileWorld.view/track/support; explicit analytic field providers/certified empty registries, ordered query digest/probes and observer state; no streamed/native provider admission',hashes,runs}),{level:9}));
console.log(JSON.stringify({runs:runs.length,steps:runs.reduce((n,r)=>n+r.frames.length,0),queries:runs.reduce((n,r)=>n+r.frames.reduce((n,f)=>n+f.summary[0],0),0),splashes:runs.reduce((n,r)=>n+r.frames.filter(f=>f.state.bridge.splashed).length,0),drops:runs.reduce((n,r)=>n+r.frames.filter(f=>f.state.bridge.dropped>0).length,0),handoffs:runs.reduce((n,r)=>n+r.frames.filter(f=>f.handoff).length,0)}));
