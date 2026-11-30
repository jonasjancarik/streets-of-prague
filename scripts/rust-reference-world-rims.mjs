// Actual TileWorld.rimAt method and cache, with recorded ready provider calls.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
import assert from 'node:assert/strict';
const source=readFileSync(new URL('../src/tiles.ts',import.meta.url),'utf8'),ground=readFileSync(new URL('../src/ground.ts',import.meta.url),'utf8'),ast=ts.createSourceFile('tiles.ts',source,ts.ScriptTarget.Latest,true),klass=ast.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='TileWorld'),method=klass.members.find(n=>n.name?.getText(ast)==='rimAt').getText(ast);
const constants=['PARAPET','PARAPET_W','FASCIA'].map(k=>{const m=ground.match(new RegExp(`export const ${k} = ([\\d.]+);`));assert(m);return `const ${k}=${m[1]};`;}).join('');
const Oracle=new Function(ts.transpileModule(`${constants}const CLIMB=1.5;class Oracle{terrainRevision=0;loaded=new Map();rims=new Map();rimStamp=-1;${method}};return Oracle;`,{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText)();
const encode=(_,v)=>typeof v==='number'&&!Number.isFinite(v)?String(v):v;
const cases=[];
for(const scene of ['edge','corner','slope','built','low','roof','symmetric','rooftop-key']){
 const o=new Oracle(),trace=[];let active;
 const inside=(x,y)=>scene==='symmetric'?Math.hypot(x,y)<.11:x>=0&&x<=5&&y>=-3&&y<=3;
 const height=(x,y)=>10+(scene==='slope'?x*.03+y*.02:0);
 const record=(kind,point,result)=>(trace.push({kind,point,result}),result);
 o.levelAt=(x,y,l)=>record('level',[x,y,l],inside(x,y)?height(x,y):NaN);
 o.cellAt=(x,y,l,z)=>record('cell',[x,y,l,z],inside(x,y)?0:scene==='built'&&x<-.2?0:255);
 o.below=(x,y,z)=>({h:record('below',[x,y,z],scene==='low'?9:0)});
 o.rooftopAt=(x,y)=>record('roof',[x,y],scene==='roof'?11:-Infinity);
 const steps=[];
 const points=scene==='symmetric'?[[0,0],[.12,0],[.5,0]]:[[-.8,0],[-.31,0],[-.3,0],[-.2,0],[-.01,0],[0,0],[.01,0],[.12,0],[.125,0],[.3,0],[.35,0],[.36,0],[2,0],[4.9,2.9],[5.05,3.05],[5.5,3.5]];
 for(let revision=0;revision<3;revision++)for(const [x,y] of points)for(const z of [10,10.1,13]){
  o.terrainRevision=revision;o.loaded=new Map(Array.from({length:revision+1},(_,i)=>[i,i]));trace.length=0;active={x,y,z,level:scene==='rooftop-key'?10000:1,stamp:o.terrainRevision*1024+o.loaded.size};const result=o.rimAt(x,y,active.level,z);steps.push({input:active,result,queries:trace.slice(),size:o.rims.size});
 }
 trace.length=0;const result=o.rimAt(0,0,0,0);steps.push({input:{x:0,y:0,level:0,z:0,stamp:0},result,queries:trace.slice(),size:o.rims.size});cases.push({scene,steps});
}
writeFileSync(new URL('../rust/tests/fixtures/world-rims.json.gz',import.meta.url),gzipSync(JSON.stringify({source_sha256:createHash('sha256').update(source).digest('hex'),kernel_sha256:createHash('sha256').update(method).digest('hex'),cases},encode)));console.log(`Recorded ${cases.reduce((n,c)=>n+c.steps.length,0)} source rim/cache calls and ${cases.reduce((n,c)=>n+c.steps.reduce((m,s)=>m+s.queries.length,0),0)} actual ordered provider queries`);
