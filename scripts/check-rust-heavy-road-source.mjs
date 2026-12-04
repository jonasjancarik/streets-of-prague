// Actual Source commercial road bodies. Cold preparation; no actor, device or clock.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {createRequire,registerHooks} from 'node:module';
import {resolve,dirname} from 'node:path';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';

const root=resolve(import.meta.dirname,'..'),tools=createRequire(resolve(process.env.SOP_NODE_TOOLS??root,'package.json')),ts=tools('typescript');
const hash=b=>createHash('sha256').update(b).digest('hex');let resolving=false;
registerHooks({resolve(name,context,next){if(resolving||name.startsWith('.')||name.startsWith('node:')||/^[a-zA-Z]+:/.test(name))return next(name,context);let file;try{resolving=true;file=tools.resolve(name);}finally{resolving=false;}if(name==='three')file=file.replace(/three\.cjs$/,'three.module.js');return{url:pathToFileURL(file).href,shortCircuit:true};},load(url,context,next){if(!url.endsWith('.ts'))return next(url,context);let s=readFileSync(new URL(url),'utf8').replaceAll('\r\n','\n').replaceAll('import.meta.env','({})');if(url.endsWith('/car.ts'))s+='\nexport {TYPES,MODEL_PAINT,VR_CAB,truckGeometry,garbageGeometry,doorsOf};';return{format:'module',shortCircuit:true,source:ts.transpileModule(s,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText};}});
globalThis.location??={search:''};globalThis.self??=globalThis;globalThis.localStorage??={getItem:()=>null,setItem:()=>{}};globalThis.ProgressEvent??=class extends Event{constructor(t,i){super(t);Object.assign(this,i);}};
const {Car,TYPES,MODEL_PAINT,VR_CAB,truckGeometry,garbageGeometry,doorsOf,axlesOf}=await import('../src/car.ts'),{drivingSpec}=await import('../src/driveTune.ts'),THREE=await import('three');

const text=readFileSync(resolve(root,'src/main.ts'),'utf8'),ast=ts.createSourceFile('main.ts',text,ts.ScriptTarget.Latest,true);let capture,expression;
function find(n){if(ts.isVariableDeclaration(n)&&n.name.getText(ast)==='capture'&&n.initializer&&ts.isArrowFunction(n.initializer))capture=n.initializer;ts.forEachChild(n,find);}find(ast);assert(capture);
function field(n){if(ts.isPropertyAssignment(n)&&n.name.getText(ast)==='car'&&ts.isConditionalExpression(n.initializer))expression=n.initializer.whenTrue;ts.forEachChild(n,field);}field(capture);assert(expression);const encode=new Function('c',`return JSON.stringify(${expression.getText(ast)})`);
const cases=[];for(const type of ['truck','artic','garbage']){let draws=0;const c=new Car(type,()=>{draws++;return .5},1,-179,.7,'#12AbEF');c.damage=8.5;assert.equal(draws,1);const paint=type==='garbage'?'#e8701e':'#12AbEF';assert.equal(c.paint,paint);assert.equal(c.variant,null);const raw=encode(c);assert.deepEqual(JSON.parse(raw),{type,paint,variant:null,damage:8.5,broken:0,blows:[]});cases.push({type,draws,raw});}
console.log(JSON.stringify({source:'actual Car constructor and main.capture car expression',source_sha256:Object.fromEntries(['src/car.ts','src/main.ts'].map(p=>[p,hash(readFileSync(resolve(root,p)))])),cases},null,2));
