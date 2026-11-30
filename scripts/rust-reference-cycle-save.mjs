// Actual source cycle capture object, CPU-only, no browser/device/network.
import {loadModels,carModule as C} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url);await loadModels();
const source=readFileSync(new URL('src/main.ts',root),'utf8');
const ast=ts.createSourceFile('main.ts',source,ts.ScriptTarget.Latest,true);
let capture;
const visit=n=>{if(ts.isVariableDeclaration(n)&&n.name.getText(ast)==='capture'&&n.initializer&&ts.isArrowFunction(n.initializer))capture=n.initializer;ts.forEachChild(n,visit)};visit(ast);
if(!capture)throw Error('capture source moved');
let car;
const find=n=>{if(ts.isPropertyAssignment(n)&&n.name.getText(ast)==='car'&&ts.isConditionalExpression(n.initializer))car=n.initializer.whenTrue;ts.forEachChild(n,find)};find(capture);
if(!car)throw Error('source captured car object moved');
const encode=new Function('c',`return JSON.stringify(${car.getText(ast)})`);
const cases=[];
for(const kind of ['bike','moto'])for(const box of [undefined,'#d70f64']){
  const c=new C.Car(kind,()=>.5,12,23,.7,'#12AbEF',box);
  c.damage=19.25;c.vx=4;c.lean=.3;c.knock(12.5,23,15);c.dent(.3,.3,2);
  cases.push({kind,box:box??null,raw:encode(c)});
}
writeFileSync(new URL('rust/tests/fixtures/cycle-save.json',root),JSON.stringify({source:'actual main.capture car expression; actual Car constructor and two-wheel knock/dent guards',hashes:{main:createHash('sha256').update(source).digest('hex'),car:createHash('sha256').update(readFileSync(new URL('src/car.ts',root))).digest('hex')},cases})+'\n');
console.log('Recorded four actual source Bike/Moto save objects');
