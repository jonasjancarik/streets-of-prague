// Focused caller oracle: execute original main.ts closures, real Car helpers,
// Walker.blocked/sync/knock and Anim. Analytic provider is explicitly not native
// full-world qualification. No browser/GPU, new population or copied algorithm.
import {loadModels,carModule as C,three} from './offline-city.mjs';
import ts from 'typescript';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
const {Walker,nearestWalkable}=await import('../src/people.ts');
const {Anim}=await import('../src/figures.ts');
await loadModels();three.TextureLoader.prototype.load=function(){return new three.Texture();};
const main=readFileSync(new URL('../src/main.ts',import.meta.url),'utf8'),ast=ts.createSourceFile('main.ts',main,ts.ScriptTarget.Latest,true);
function expr(name){let found;function visit(n){if(ts.isVariableDeclaration(n)&&n.name.getText(ast)===name)found=n.initializer?.getText(ast);ts.forEachChild(n,visit);}visit(ast);if(!found)throw Error('missing source '+name);return ts.transpileModule('('+found+')',{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText;}
const people=readFileSync(new URL('../src/people.ts',import.meta.url),'utf8'),pa=ts.createSourceFile('people.ts',people,ts.ScriptTarget.Latest,true);
let selfLook;function findLook(n){if(ts.isBinaryExpression(n)&&n.left.getText(pa)==='this.look'&&n.right.getText(pa).includes("'#d9612c'"))selfLook=new Function('return ('+n.right.getText(pa)+')')();ts.forEachChild(n,findLook);}findLook(pa);if(!selfLook)throw Error('source SELF look absent');
let seatLook;function findSeat(n){if(ts.isIfStatement(n)&&n.expression.getText(ast)==='best.two'&&n.thenStatement.getText(ast).includes('best.rider = walker.look'))seatLook=n.thenStatement.getText(ast);ts.forEachChild(n,findSeat);}findSeat(ast);if(!seatLook)throw Error('source seat appearance branch absent');
const raw=readFileSync(new URL('../public/figures.glb',import.meta.url)),json=JSON.parse(raw.subarray(20,20+raw.readUInt32LE(12)));
const clips=Object.fromEntries(json.animations.filter(a=>['idle','fall'].includes(a.name)).map(a=>{const frames=Math.round(Math.max(...a.samplers.map(s=>json.accessors[s.input].max[0]))*24);return[a.name,{duration:frames/24,frames,row:0,loop:a.name==='idle'}];}));
const run=new Function('C','Walker','three','nearestWalkable','Anim','selfLook','clips','input',`
 const c=new C.Car(input.kind,()=>.5,2,3,.4); c.spec=C.TYPES[input.kind];c.variant=null;c.mass=c.spec.mass;c.mode='loose';c.rider=null;
 Object.assign(c,{vx:input.speed*Math.cos(c.h),vy:input.speed*Math.sin(c.h),lean:-.3});if(input.tip)c.tipped=-1;
 const events=[],level=input.level, height=(x,y)=>level?3:2+.03*x+.02*y;
 const at=(x,y)=>input.wall==='both'?255:input.wall==='left'&&y>3.1?255:0;
 const world={track(w){w.level=level;w.gz=height(w.x,w.y);return level;}};
 const grid={at,height,view:(w)=>({at,height(x,y){world.track(w);return height(x,y);}})};
 const walker=Object.create(Walker.prototype);Object.assign(walker,{x:2,y:4,h:0,z:0,speed:0,down:0,vx:0,vy:0,side:0,perch:.4,level:0,flight:null,look:selfLook,anim:new Anim({clips}),mesh:new three.Group(),body:new three.Group(),ring:new three.Object3D(),grid});
 const loose=[c],tileCars=new Set([c]),telemetry={did(){}},VEHICLE_NAMES={},showBanner=()=>{},variantName=()=>'',bikeShare={},clock={t:0},wallet={};let inCar=null,shake=0;
 const hurt=points=>events.push({hurt:points});const JUMP_OUT=4;
 const fallOut=${expr('fallOut')}; const leaveCar=${expr('leaveCar')}; const takeSeat=${expr('takeSeat')}; const tipBike=${expr('tipBike')};
 const enterOrExit=()=>{leaveCar(inCar);}; const throwOff=${expr('throwOff')};
 const best=c,box=c.courier,agent=null,bags={carried:null,carry(v){this.carried=v;}};
 ${seatLook}
 takeSeat(c);
 const mounted={rider:c.rider,tipped:c.tipped??null,lean:c.lean,perch:walker.perch,driving:inCar===c,loose:loose.length,tile:tileCars.has(c)};
 if(input.cause==='exit'){const vx=c.vx,vy=c.vy;leaveCar(c);fallOut(vx,vy);}else{c.fell=input.cause==='contact'?undefined:input.cause;throwOff(c.fell);}
 return {mounted,walker:{x:walker.x,y:walker.y,h:walker.h,vx:walker.vx,vy:walker.vy,down:walker.down,perch:walker.perch,level:walker.level,gz:walker.gz,animation:walker.anim.name,drawHeight:walker.mesh.position.y},car:{vx:c.vx,vy:c.vy,lean:c.lean,tipped:c.tipped??null,rider:c.rider,courier:c.courier??null,fell:c.fell??null},events,shake,driving:inCar===c,loose:loose.length};
`);
const cases=[];
for(const kind of ['bike','moto'])for(const input of [
 {cause:'exit',speed:0,wall:null,level:0,tip:true},
 {cause:'exit',speed:3.999,wall:null,level:0},
 {cause:'exit',speed:4,wall:'left',level:0},
 {cause:'exit',speed:8,wall:'both',level:2},
 {cause:'slide',speed:6,wall:null,level:0},
 {cause:'kerb',speed:6,wall:'left',level:0},
 {cause:'over',speed:2,wall:null,level:0},
 {cause:'contact',speed:13,wall:null,level:0},
]){const args={kind,...input};cases.push({input:args,...run(C,Walker,three,nearestWalkable,Anim,selfLook,clips,args)});}
const files=['src/main.ts','src/people.ts','src/car.ts','src/figures.ts','public/figures.glb'];
const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL('../'+f,import.meta.url))).digest('hex')]));
writeFileSync(new URL('../rust/tests/fixtures/cycle-seat.json',import.meta.url),JSON.stringify({source:'actual AST main takeSeat/leaveCar/fallOut/throwOff/tipBike and seat Look branch; actual Car/Walker/Anim; analytic ready height and static cells, empty source fences, no traffic/ownership/render readiness claim',hashes,selfLook,cases}));
console.log(`Exported ${cases.length} actual source seat/exit/fall transitions`);
