// CPU-only actual-source constructor/capture check. No browser, data writes or RNG rerolls.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
import {loadModels,carModule as C} from './offline-city.mjs';
const option=process.argv.slice(2);assert(option.length<=1&&option.every(a=>/^--class=(suv|estate|coupe|pickup|taxi)$/.test(a)),'optional --class=suv|estate|coupe|pickup|taxi only');
const kind=option[0]?.slice(8)??'suv';
const expected={suv:{count:7,first:'Schade|Vexa|1.5 T'},estate:{count:3,first:'Schade|Avanta Kombi|1.4 T'},coupe:{id:'flat6',count:1,first:'Kronberg|Silhouette|3.0 S'},pickup:{id:'v8',count:1,first:'Prairie|Rancher|5.0 V8'},taxi:{id:'taxi',count:6,first:'Schade|Avanta|1.5 T',paint:'#e9c62f',firstOnly:true}}[kind];
await loadModels();
const source=readFileSync(new URL('../src/main.ts',import.meta.url),'utf8');
const ast=ts.createSourceFile('main.ts',source,ts.ScriptTarget.Latest,true);
let capture,expression;
function find(n){
  if(ts.isVariableDeclaration(n)&&n.name.getText(ast)==='capture'&&n.initializer&&ts.isArrowFunction(n.initializer))capture=n.initializer;
  ts.forEachChild(n,find);
}
find(ast);assert.ok(capture,'actual main.capture arrow');
function car(n){
  if(ts.isPropertyAssignment(n)&&n.name.getText(ast)==='car'&&ts.isConditionalExpression(n.initializer))expression=n.initializer.whenTrue;
  ts.forEachChild(n,car);
}
car(capture);assert.ok(expression,'actual source capture.car');
const encode=new Function('c',`return JSON.stringify(${expression.getText(ast)})`);
const variants=C.VARIANTS[kind].filter(v=>v.id===(expected.id??kind));
assert.equal(variants.length,expected.count);
assert.equal(`${variants[0].make}|${variants[0].model}|${variants[0].engine}`,expected.first);
const cases=[];
for(const v of expected.firstOnly?variants.slice(0,1):variants){
  let draws=0;
  const c=new C.Car(kind,()=>{draws++;return .5},1,-179,.7,'#12AbEF');
  const name=`${v.make}|${v.model}|${v.engine}`;
  c.setVariant(name);c.damage=8.5;
  assert.equal(draws,2);assert.equal(c.ram,undefined);assert.equal(c.courier,undefined);assert.equal(c.paint,expected.paint??'#12AbEF');
  const raw=encode(c);
  assert.deepEqual(JSON.parse(raw),{type:kind,paint:expected.paint??'#12AbEF',variant:name,damage:8.5,broken:0,blows:[]});
  cases.push({name,draws,raw});
}
const hashes=Object.fromEntries(['src/main.ts','src/car.ts'].map(p=>[p,createHash('sha256').update(readFileSync(new URL('../'+p,import.meta.url))).digest('hex')]));
console.log(JSON.stringify({source:'actual Car constructor + main.capture car expression',hashes,cases},null,2));
