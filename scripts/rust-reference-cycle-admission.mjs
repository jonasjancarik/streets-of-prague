// Source constructor/admission oracle; actual Traffic.spawn and figures.randomLook.
import {loadModels,network as N,carModule as C,trafficModule as T,three} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
await loadModels();
const F=await import('../src/figures.ts');
const text=readFileSync(new URL('../src/car.ts',import.meta.url),'utf8');
const ast=ts.createSourceFile('car.ts',text,ts.ScriptTarget.Latest,true);
let value;function visit(n){if(ts.isVariableDeclaration(n)&&n.name.getText(ast)==='MODEL_PAINT')value=n.initializer.getText(ast);ts.forEachChild(n,visit);}visit(ast);
const paints=new Function('return '+ts.transpileModule('('+value+')',{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText)();
writeFileSync(new URL('../rust/crates/sop-core/src/traffic_cycle_catalog.rs',import.meta.url),'// Actual MODEL_PAINT; scripts/rust-reference-cycle-admission.mjs.\n'+['bike','moto'].map(k=>'const '+k.toUpperCase()+'_PAINT:&[&str]=&'+JSON.stringify(paints[k])+';').join('\n')+'\n');
const raws=[{id:'a',u:'a',v:'b',pts:[[0,0],[100,0]],width:8,hw:'residential'},{id:'b',u:'b',v:'c',pts:[[100,0],[170,50]],width:8,hw:'residential'}];
const types=Object.entries(C.TYPES),total=types.reduce((n,[,s])=>n+(s.traffic??s.weight),0);
const cases=[];
for(const kind of ['bike','moto'])for(const box of [false,true])for(const wardrobe of [{cold:0,warm:.4},{cold:1,warm:0},{cold:0,warm:1}])for(const roll of [0,.999999999]){
 Object.assign(F.WARDROBE,wardrobe);
 const lower=types.slice(0,types.findIndex(([k])=>k===kind)).reduce((n,[,s])=>n+(s.traffic??s.weight),0);
 const typeRoll=(lower+(C.TYPES[kind].traffic??C.TYPES[kind].weight)*.5)/total;
 const random=[];const prefix=[.02,typeRoll,.43,box?0:.99, ...(box?[roll]:[])];
 const r=()=>{const i=random.length,v=i<prefix.length?prefix[i]:[roll,.23,.72,.46,.83,.17,.58][(i-prefix.length)%7];random.push(v);return v;};
 const g=new N.DriveGraph();g.add(raws);const t=new T.Traffic(g,new three.Scene(),r,46),edges=[g.edges[0]];
 const a=t.spawn(()=>true,edges,null,t.prepareSpawn(edges,null));
 if(!a||a.car.type!==kind||!!a.car.courier!==box)throw Error('candidate mismatch');
 const c=a.car;cases.push({kind,box,wardrobe,random,draws:random.length,paint:c.paint,courier:c.courier??null,rider:c.rider,position:[c.x,c.y,c.h],speed:a.speed,cruise:a.cruise,route:{s:a.route.s,head:a.route.head.n,legs:a.route.legs.map(l=>({edge:l.edge?.n??null,s0:l.s0,s1:l.s1}))}});
}
const files=['src/traffic.ts','src/figures.ts','src/car.ts','src/network.ts','public/figures.glb'];
const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL('../'+f,import.meta.url))).digest('hex')]));
writeFileSync(new URL('../rust/tests/fixtures/cycle_admission.json',import.meta.url),JSON.stringify({source:'actual Traffic.spawn, Car constructor and randomLook/courierLook; ordinary candidate/paint/rider/Route/cruise RNG order',hashes,raws,cases}));
console.log('Exported '+cases.length+' actual Bike/Moto constructors');
