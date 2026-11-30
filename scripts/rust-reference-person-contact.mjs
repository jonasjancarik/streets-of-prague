// Focused actual main.ts bump/civilian/player caller + actual Crowd.leap,
// Walker.knock, Car.topAt. Empty transit/crew contexts, no game/GPU.
import {loadModels,carModule as C,network as N,three} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const {Crowd,Walker}=await import('../src/people.ts');
const {Anim}=await import('../src/figures.ts');
await loadModels();three.TextureLoader.prototype.load=function(){return new three.Texture();};new C.CarPool(new three.Scene()).prepare([{type:'hatch'}]);
const root=new URL('../',import.meta.url),main=readFileSync(new URL('src/main.ts',root),'utf8');
const start=main.indexOf('    const bump = ',main.indexOf('// People and cars'));
const stop=main.indexOf('    // Nobody walks through a tram',start);
const playerStart=main.indexOf('    if (!walker.flight',stop),playerEnd=main.indexOf('    // Furniture knocked loose',playerStart);
const npcStart=main.indexOf('    for (const p of crowd.people)',stop),npcEnd=main.indexOf('    for (const o of police.officers)',npcStart);
const js=s=>ts.transpileModule(s,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const bumpFactory=new Function('carsNear','nearB','near','apart','clamp','grid',js(main.slice(start,stop))+'return bump;');
const npcExec=new Function('crowd','bump','near','px','py','offTrams','open',js(main.slice(npcStart,npcEnd)));
const playerExec=new Function('walker','onCar','inCar','getIn','arrest','offTrams','bump','hurt','crash','inHeli','ride','dt','shake',js(main.slice(playerStart,playerEnd))+'return {onCar,shake};');
const raw=readFileSync(new URL('public/figures.glb',root)),g=JSON.parse(raw.subarray(20,20+raw.readUInt32LE(12)));
const clips=Object.fromEntries(g.animations.map(a=>{let frames=Math.round(Math.max(...a.samplers.map(s=>g.accessors[s.input].max[0]))*24);return[a.name,{duration:frames/24,frames,row:0,loop:['idle','walk','jog','run'].includes(a.name)}];}));
const near=(a,b,r)=>Math.abs(a.x-b.x)<r&&Math.abs(a.y-b.y)<r;
const apart=(a,b)=>a.gz!==undefined&&b.gz!==undefined&&Math.abs(a.gz-b.gz)>3;
const state=p=>({x:p.x,y:p.y,h:p.h,vx:p.vx,vy:p.vy,z:p.z,perch:p.perch??null,down:p.down??null,state:p.state??null,t:p.t??null,anim:Object.fromEntries(['name','t','from','ft','w','fade','blend','phase','gait'].map(k=>[k,p.anim[k]]))});
const defs=[
 {name:'civilian-player-leap',npc:true,speed:6},
 {name:'civilian-traffic-push-only',npc:true,speed:6,mode:'traffic'},
 {name:'civilian-speed-three',npc:true,speed:3},
 {name:'civilian-blocked-target-still-leaps',npc:true,speed:6,blocked:true},
 {name:'civilian-other-deck',npc:true,speed:6,gz:3.000001},
 {name:'player-speed-four-no-injury',speed:4},
 {name:'player-fast-knock-injury-crash',speed:4.00001},
 {name:'player-down-no-repeat-injury',speed:8,down:1},
 {name:'player-airborne-push-no-injury',speed:8,z:.50001},
 {name:'player-jump-onto-roof',speed:0,jump:true},
 {name:'player-jump-onto-bonnet',speed:0,jump:true,x:1.05},
 {name:'player-on-side-of-car',speed:0,jump:true,y:1.1},
 {name:'player-carried-then-thrown',speed:0,jump:true,carry:true},
];
const cases=[];
for(const def of defs){const ox=def.mode==='traffic'?73:0,oy=def.mode==='traffic'?-2:0;const car=new C.Car('hatch',()=>.5,ox,oy,0);car.spec=C.TYPES.hatch;car.mass=car.spec.mass;car.variant=null;Object.assign(car,{vx:def.speed,vy:0,gz:0,mode:def.mode??(def.npc?'player':'loose')});
 const grid={at:(x,y)=>def.blocked&&Math.abs(y)>1.15?255:0,height:()=>0};
 const anim=new Anim({clips},def.jump?'jump':'walk',def.jump?.45:1.4);
 const p=def.npc?{x:ox+(def.x??0),y:oy+(def.y??-1.12),h:0,vx:0,vy:0,z:0,state:'walk',t:0,anim,gz:def.gz??0}:Object.assign(Object.create(Walker.prototype),{x:def.x??0,y:def.y??0,h:0,vx:0,vy:0,z:def.z??0,perch:0,down:def.down??0,flight:null,level:0,gz:def.gz??0,anim,grid,world:{},mesh:new three.Group(),body:new three.Group(),ring:new three.Object3D()});
 const crowd={people:[p],r:()=>.7,leap:Crowd.prototype.leap};let onCar=null;const frames=[];
 for(let step=0;step<(def.carry?3:1);step++){
  if(step===1){car.x=.2;car.h=.15;car.vx=2;}
  if(step===2){car.x=.4;car.h=.3;car.vx=8.00001;}
  const events=[],queries=[];const carsNear=(x,y,r,out)=>{queries.push([x,y,r]);return[car]};const bump=bumpFactory(carsNear,[],near,apart,N.clamp,grid);
  const initial=state(p);const inputCar={x:car.x,y:car.y,h:car.h,vx:car.vx,vy:car.vy};let shake=0;
  if(def.npc){let draws=0;crowd.r=()=>{draws++;return.7};npcExec(crowd,bump,near,()=>0,()=>0,()=>{},()=>true);if(draws)events.push({kind:'leap',draws});}
  else{const out=playerExec(p,onCar,null,{active:false},{active:false},()=>{},bump,n=>events.push({kind:'hurt',points:n}),(c,w,s,k,x,y,m)=>events.push({kind:'crash',speed:s,point:[x,y],mass:m}),null,{on:false},1/60,0);onCar=out.onCar;shake=out.shake;}
  frames.push({initial,car:inputCar,queries,events,shake,final:state(p),carrier:onCar?{position:[onCar.x,onCar.y],h:onCar.h}:null});
 }
 cases.push({definition:def,frames});
}
const files=['src/main.ts','src/people.ts','src/car.ts','src/figures.ts'];const hashes=Object.fromEntries(files.map(p=>[p,createHash('sha256').update(readFileSync(new URL(p,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/person-contact.json',root),JSON.stringify({source:'Verbatim actual main bump/NPC/player loops; actual Car.topAt, Crowd.leap and Walker.knock; certified absent transit/crews/fences; direct current-frame callback fixtures, no population/GPU readiness',hashes,cases}));
console.log(`Exported ${cases.length} focused source person contact branches`);
