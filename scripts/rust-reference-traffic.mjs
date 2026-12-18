// Actual Traffic.spawn/update and Car constructor/refit; no renderer/device runs.
import './offline-city.mjs';
import {loadModels,network as N,carModule as C,three} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const T=await import('../src/traffic.ts'),Spawn=await import('../src/spawn.ts');
const root=new URL('../',import.meta.url);
const admissionOnly=process.argv.includes('--admission-only');
if (!admissionOnly) await loadModels();
function source(file){const text=readFileSync(new URL(file,root),'utf8');return {text,ast:ts.createSourceFile(file,text,ts.ScriptTarget.Latest,true)};}
function initializer(file,name){const {ast}=source(file);let result;function visit(n){if(ts.isVariableDeclaration(n)&&n.name.getText(ast)===name)result=n.initializer.getText(ast);ts.forEachChild(n,visit);}visit(ast);if(!result)throw Error('source initializer moved '+name);return new Function('return '+ts.transpileModule('('+result+')',{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText)();}
const PAINT=initializer('src/car.ts','PAINT'),MODEL_PAINT=initializer('src/car.ts','MODEL_PAINT'),LOAD=initializer('src/traffic.ts','TRAFFIC_LOAD');
const classes=['hatch','sedan','suv','van','coupe','estate','mini','mpv','smallvan','classic','taxi','pickup'],catalog=Object.entries(C.TYPES).map(([kind,s])=>({kind,traffic:s.traffic??s.weight,class:classes.includes(kind)||['police','truck','artic','garbage'].includes(kind)?kind:null,paints:classes.includes(kind)||['truck','artic'].includes(kind)?MODEL_PAINT[kind]??PAINT:[],fixed_paint:s.color??null,variants:classes.includes(kind)?(C.VARIANTS[kind]??[]).map(v=>[`${v.make}|${v.model}|${v.engine}`,v.freq]):[]}));
const rn=n=>Number.isInteger(n)?n+'.':String(n),str=JSON.stringify;
const records=catalog.map(b=>`Body{kind:${str(b.kind)},traffic:${rn(b.traffic)},class:${b.class?'Some(FourWheelClass::'+b.class[0].toUpperCase()+b.class.slice(1)+')':'None'},paints:&[${b.paints.map(str).join(',')}],fixed_paint:${b.fixed_paint?'Some('+str(b.fixed_paint)+')':'None'},variants:&[${b.variants.map(v=>'('+str(v[0])+','+rn(v[1])+')').join(',')}]}`);
if (!admissionOnly) writeFileSync(new URL('rust/crates/sop-core/src/traffic_catalog.rs',root),'// Generated from actual source by scripts/rust-reference-traffic.mjs.\nconst BODIES:&[Body]=&[\n'+records.join(',\n')+'\n];\nconst COURIER_BOXES:&[&str]=&['+C.COURIER_BOXES.map(str).join(',')+'];\n'+Object.entries(LOAD).map(([k,v])=>`const ${k.toUpperCase()}:[f64;24]=[${v.map(rn).join(',')}];`).join('\n')+'\n');
if(process.argv.includes('--catalog-only')){console.log('Generated',records.length,'records');process.exit(0);}
// Cut the actual spawn method at its new Car boundary, never mirror its choices.
const {ast:ta}=source('src/traffic.ts'),tc=ta.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='Traffic'),method=tc.members.find(n=>n.name?.getText(ta)==='spawn');
let boundary;function visit(n){if(ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>d.name.getText(ta)==='car'))boundary=n;ts.forEachChild(n,visit);}visit(method);
if(!boundary)throw Error('source Traffic.spawn constructor boundary moved');
const methodText=method.getText(ta),offset=boundary.getStart(ta)-method.getStart(ta),end=boundary.end-method.getStart(ta);
const {narrowAt,runAhead}=await import('../src/narrowRuns.ts');
const Probe=new Function('narrowAt','runAhead','TYPES','randomType','lorryRoad','COURIER_BOXES','Car','Route','roadHint','courierLook','randomLook','pickTraffic',ts.transpileModule('class Probe{'+methodText.slice(0,offset)+'return {edge,s,kind,ordinary,box};'+methodText.slice(end)+'};return Probe;',{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText)(narrowAt,runAhead,C.TYPES,C.randomType,T.lorryRoad,C.COURIER_BOXES,undefined,N.Route,undefined,undefined,undefined,Spawn.pickTraffic);
Probe.prototype.prepareSpawn=T.Traffic.prototype.prepareSpawn;
const raw=(id,u,v,pts,patch={})=>({id,u,v,pts,width:8,hw:'residential',...patch});
const raws=[raw('a','a','b',[[0,0],[100,0]],{levels:[[0,0],[70,1]]}),raw('b','b','c',[[100,0],[100,100]],{level:1}),raw('c','c','d',[[100,100],[200,100]],{level:1}),raw('d','d','e',[[200,100],[300,150]],{bridge:true}),raw('back','b','a',[[100,0],[0,0]]),raw('short','s','ss',[[0,500],[4,500]]),raw('motor','m','mm',[[10000,0],[10100,0]],{hw:'motorway'})];
const graph=()=>{const g=new N.DriveGraph();g.add(raws);return g;};
const path=p=>({pts:p.pts,cum:p.cum,angs:p.angs,length:p.length});
const snapshot=a=>({kind:a.car.type,variant:a.car.modelName,paint:a.car.paint,car:[a.car.x,a.car.y,a.car.h,a.car.vx,a.car.vy,a.car.w],braking:a.car.braking,support:{hint:a.car.hint??null,road_level:a.car.roadLevel??null,grounded:!!a.car.grounded},state:{speed:a.speed,cruise:a.cruise,stuck:a.stuck,jam:a.jam,ignore:a.ignore,off:a.off,off_v:a.offV??null,notice:a.notice??null},route:{s:a.route.s,dead:a.route.dead,ended:a.route.ended,head:a.route.head.n,legs:a.route.legs.map(l=>({edge:l.edge?.n??null,s0:l.s0,s1:l.s1,turn:l.turn??null,speed:l.speed??null,path:path(l.path)}))},radius:a.car.r,offsets:a.car.offsets});
const cases=[];
if (!admissionOnly) for(const kind of classes)for(const mode of ['explicit','ordinary'])for(const dt of [1/30,1/60,1/120]){
 const g=graph(),random=[];let draws=0;const total=catalog.reduce((n,b)=>n+b.traffic,0),lower=catalog.slice(0,catalog.findIndex(b=>b.kind===kind)).reduce((n,b)=>n+b.traffic,0),typeRoll=(lower+catalog.find(b=>b.kind===kind).traffic*.5)/total;
 const rng=()=>{const value=mode==='ordinary'&&draws===1?typeRoll:[.02,.43,.75,.29,.999999999,.11,.68,.5][draws%8];draws++;random.push(value);return value;};
 const t=new T.Traffic(g,new three.Scene(),rng,46),edges=[g.edges[0]],sampler=t.prepareSpawn(edges,mode==='ordinary'?null:kind),avoid=[];
 const agent=t.spawn((x,y,e,s)=>{avoid.push({point:[x,y],edge:e.n,s,result:true});return true;},edges,mode==='ordinary'?null:kind,sampler);
 if(agent.car.type!==kind)throw Error('wrong controlled source class');
 const initial=snapshot(agent),samples=[];const spawnDraws=draws;
 for(let step=0;step<Math.round(8/dt);step++){t.update(dt,()=>[]);if(step%15===0||step===Math.round(8/dt)-1)samples.push({step:step+1,draws,state:t.agents.includes(agent)?snapshot(agent):null});}
 cases.push({kind,mode,dt,random,avoid,initial,spawnDraws,samples});
}
const boundaries=[];
for(const kind of Object.keys(C.TYPES))for(const seed of [0,.5,.999999999]){
 const g=graph(),random=[];const rng=()=>{random.push(seed);return seed;};const p=new Probe();Object.assign(p,{g,r:rng,agents:[]});
 const edges=[g.edges[0]],candidate=p.spawn(null,edges,kind);boundaries.push({kind,seed,random,candidates:[1],expected:candidate?{edge:candidate.edge.n,s:candidate.s,kind:candidate.kind,ordinary:candidate.ordinary,courier:candidate.box??null}:null});
}
for(const seed of [0,.2,.5,.8,.95,.999999999])for(const candidates of [[1],[6],[7],[1,1,2,3,6,7]]){
 const g=graph(),random=[];const rng=()=>{random.push(seed);return seed;};const p=new Probe();Object.assign(p,{g,r:rng,agents:[]});const c=p.spawn(null,candidates.map(n=>g.edges[n-1]),null);boundaries.push({kind:null,seed,random,candidates,expected:c?{edge:c.edge.n,s:c.s,kind:c.kind,ordinary:c.ordinary,courier:c.box??null}:null});
}
for(const policy of ['reject','occupied','twelfth','one-success']){
 const g=graph(),random=[],avoid=[];let n=0;const rng=()=>{random.push(.5);return .5;};const p=new Probe();Object.assign(p,{g,r:rng,agents:policy==='occupied'?[{car:{x:50,y:-2}}]:[]});
 const c=p.spawn((x,y,e,s)=>{const result=policy==='reject'?false:policy==='twelfth'?++n>=12:true;avoid.push({point:[x,y],edge:e.n,s,result});return result;},[g.edges[0]],'hatch');boundaries.push({kind:'hatch',seed:.5,random,candidates:[1],policy,avoid,expected:c?{edge:c.edge.n,s:c.s,kind:c.kind,ordinary:c.ordinary,courier:c.box??null}:null});
}
const weights=[];for(const ordinary of [false,true]){const g=graph(),edges=g.edges;const sampler=Spawn.prepareTraffic(edges,e=>e.path.length*(ordinary?N.roadWeight(e.hw):1),ordinary);for(const roll of [0,Number.EPSILON,.2,.5,.8,.999999999])weights.push({ordinary,roll,weights:sampler.weights,total:sampler.total,picked:Spawn.pickTraffic(sampler,()=>roll).n});}
const times=[0,1800,3600,86399,86400,5*86400,6*86400,7*86400,...Array.from({length:7*48},(_,i)=>i*1800)].map(t=>({t,load:T.roadLoad(t),wanted:T.trafficWanted(t)}));
const files=['src/traffic.ts','src/spawn.ts','src/narrowRuns.ts','src/car.ts','src/network.ts','src/roadLevels.ts','public/e0af0444/cars.glb','public/figures.glb'];const hashes=Object.fromEntries(files.filter(f=>!admissionOnly||f.startsWith("src/")).map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
// Route construction and narrow-run admission precede new Car. Preserve the
// historical free-flow fixture when refreshing only this admission boundary.
writeFileSync(new URL('rust/tests/fixtures/traffic-admission.json',root),JSON.stringify({
  source:'Traffic.spawn through the last check before new Car',raws,boundaries,weights,times,
  hashes:Object.fromEntries(Object.entries(hashes).filter(([file])=>file.startsWith('src/')))
})+'\n');
if (!admissionOnly) writeFileSync(new URL('rust/tests/fixtures/traffic.json',root),JSON.stringify({source:'actual Traffic.spawn/update/prepareSpawn, Car constructor/refit and spawn picker; AST source spawn boundary before new Car for unsupported profiles; branch-free free-flow traces are reference-only and do not activate live movement',hashes,catalog,raws,cases,boundaries,weights,times}));
console.log(`Exported ${cases.length} actual traffic traces, ${boundaries.length} preconstructor admission boundaries`);
