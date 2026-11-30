// Actual source main.throwRider and Bags through real source Crowd methods.
import {loadModels,carModule as C,three} from './offline-city.mjs';
import ts from 'typescript';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
await loadModels();const {Crowd}=await import('../src/people.ts'),{WalkGraph}=await import('../src/network.ts'),{WARDROBE}=await import('../src/figures.ts'),{Bags}=await import('../src/bags.ts');
const text=readFileSync(new URL('../src/main.ts',import.meta.url),'utf8'),ast=ts.createSourceFile('main.ts',text,ts.ScriptTarget.Latest,true);
function expr(name){let found;function visit(n){if(ts.isVariableDeclaration(n)&&n.name.getText(ast)===name)found=n.initializer?.getText(ast);ts.forEachChild(n,visit);}visit(ast);if(!found)throw Error('missing source '+name);return ts.transpileModule('('+found+')',{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText;}
const tip=new Function('return '+expr('tipBike'))();
const raw=readFileSync(new URL('../public/figures.glb',import.meta.url)),j=JSON.parse(raw.subarray(20,20+raw.readUInt32LE(12))),clips=Object.fromEntries(j.animations.map(a=>{const frames=Math.round(Math.max(...a.samplers.map(s=>j.accessors[s.input].max[0]))*24);return[a.name,{duration:frames/24,frames,row:0,loop:['idle','walk','jog','run','bike','moto'].includes(a.name)}];}));
const edges=[{id:'a',u:'0',v:'1',pts:[[0,0],[20,0]],width:4,hw:'footway'}];
const cases=[];
for(const def of [{kind:'bike',box:true,seed:104729,blocked:false,v:[8,2],hurt:1},{kind:'moto',box:true,seed:null,blocked:true,v:[-2,-3],hurt:0},{kind:'bike',box:false,seed:null,blocked:false,v:[-1,0],hurt:0}]){
 let seed=21,random=[],calls=[];const r=()=>{seed=(Math.imul(seed,1664525)+1013904223)>>>0;const n=seed/4294967296;random.push(n);return n;};
 const walk=new WalkGraph();walk.add(edges);const c=Object.create(Crowd.prototype);
 Object.assign(c,{walk,grid:{at:(x,y)=>{calls.push(['cell',x,y]);return def.blocked&&y<0?255:0;}},r,kit:{clips},people:[],fig:{capacity:24,look(){},mesh:{count:0}},serial:0,totalLen:20,cell:16,segs:new Map(),footfall:null,road:null,sideCache:new Map(),clock:0,budget:0,tick:0,heads:new Int32Array(4096).fill(-1),links:new Int32Array(24),spans:new Float64Array(192),spanN:0,threatScan:[],lo:0,hi:0,pave:false,sign:1,way:{now:0,ahead:Infinity,lo:0,hi:0,pave:false,sign:1,bx:0,by:0,ux:0,uy:0,nx:0,ny:0}});c.index(walk.edges);Object.assign(WARDROBE,{cold:.2,warm:.4});
 const b=new Bags(new three.Scene(),(x,y)=>{calls.push(['height',x,y]);return 2+.02*x-.03*y;});
 const car=new C.Car(def.kind,()=>.5,4,0,.4,undefined,def.box?C.COURIER_BOXES[0]:undefined);car.rider={shirt:'#d70f64',trousers:'#23272e',skin:'#e3b99a',hair:'#2a1d15',sleeves:true};if(def.seed!==null)car.rider.riderSeed=def.seed;
 const run=new Function('tipBike','walker','crowd','bags','return '+expr('throwRider'))(tip,{blocked:(x,y)=>c.blocked(x,y)},c,b);
 run(car,...def.v,def.hurt);const p=c.people[0];
 const person={x:p.x,y:p.y,h:p.h,vx:p.vx,vy:p.vy,state:p.state,t:p.t,then:p.then,hurt:p.hurt??null,grave:!!p.grave,seed:p.anim.riderSeed??null,look:Object.fromEntries(['shirt','trousers','skin','hair','sleeves'].map(k=>[k,p.look[k]]))};
 const bags=b.list.map(q=>({x:q.x,y:q.y,colour:q.colour,age:q.age,height:q.mesh.position.y,h:q.mesh.rotation.y}));
 const after={tipped:car.tipped,rider:car.rider,courier:car.courier??null};const draws=random.length;run(car,...def.v,def.hurt);
 if(random.length!==draws||c.people.length!==1||b.list.length!==bags.length)throw Error('source repeated ejection');
 cases.push({definition:def,person,bags,after,random,cells:calls.filter(c=>c[0]==='cell'),heights:calls.filter(c=>c[0]==='height')});
}
const life=[];
for(const def of [{x:0,dt:[180,0,1.5,1.5,0,.0001]},{x:150,dt:[0]},{x:150.00001,dt:[0]}]){
 const calls=[],b=new Bags(new three.Scene(),(x,y)=>{calls.push([x,y]);return 2+.02*x-.03*y;});b.drop(def.x,0,C.COURIER_BOXES[1],.4);const frames=[];
 for(const dt of def.dt){b.update(dt,0,0);frames.push({dt,bags:b.list.map(q=>({x:q.x,y:q.y,age:q.age,height:q.mesh.position.y}))});}
 life.push({definition:def,calls,frames});
}
const files=['src/main.ts','src/people.ts','src/figures.ts','src/car.ts','src/bags.ts','public/figures.glb'];const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL('../'+f,import.meta.url))).digest('hex')]));
writeFileSync(new URL('../rust/tests/fixtures/throw-rider.json',import.meta.url),JSON.stringify({source:'AST actual main.throwRider/tipBike, actual Crowd/Bags including selected blocked side, inheritedseed, repeatedcall and exact lifecycle edges; source empty fence registry',hashes,edges,cases,life}));
console.log('Exported3 ordered actualthrowRider cases/3bag lifecycleedges');
