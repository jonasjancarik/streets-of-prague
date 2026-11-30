// One bounded source save-damage regression, no browser/device/network/scene.
import './offline-city.mjs';
import {loadModels,carModule as C,three} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url);await loadModels();
three.TextureLoader.prototype.load=function(){return new three.Texture()};
new C.CarPool(new three.Scene()).prepare([{type:'hatch'}]);
const c=new C.Car('hatch',()=>.5,1,-179,0),ops=[];
for(let i=0;i<8;i++){const op=[-1.75+.5*i,.8,.6];c.dent(...op);ops.push(op);}
if(c.blows.length!==8)throw Error('source stable-slot setup changed');
for(let i=0;i<8;i++){c.blows[i].origin=`source-${i}`;c.blows[i].opaque={text:'\ud800'};c.blows[i]['\ud800']='kept';}
const before=JSON.stringify(c.blows);const next=[.2,.8,2];c.dent(...next);
const after=JSON.stringify(c.blows);
const source=readFileSync(new URL('src/main.ts',root),'utf8'),ast=ts.createSourceFile('main.ts',source,ts.ScriptTarget.Latest,true);
let resume;const visit=n=>{if(ts.isIfStatement(n)&&n.expression.getText(ast)==='s.car.blows')resume=n;ts.forEachChild(n,visit)};visit(ast);
if(!resume)throw Error('source resume-blows block moved');
const normalize=new Function('s','DENT_SHAPE','BLOWS',ts.transpileModule(`const car={blows:[],dentVersion:0};${resume.thenStatement.getText(ast)}return car.blows`,{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText);
const legacy=JSON.parse(before);delete legacy[0].y;delete legacy[0].dy;legacy[0].depth=-2;legacy[1].depth=5;legacy[2].landed=true;legacy[2].depth=5;delete legacy[3].y;delete legacy[3].dy;legacy.push({...legacy[7],origin:'discarded-ninth'});
const result={source:'actual Car.dent stable-slot merge and original main.ts resume blow assignment',hashes:{main:createHash('sha256').update(source).digest('hex'),car:createHash('sha256').update(readFileSync(new URL('src/car.ts',root))).digest('hex')},ops,next,before_raw:before,after_raw:after,legacy_raw:JSON.stringify(legacy),normalized_raw:JSON.stringify(normalize({car:{blows:legacy}},C.DENT_SHAPE,C.BLOWS))};
writeFileSync(new URL('rust/tests/fixtures/saved-damage.json',root),JSON.stringify(result)+'\n');
console.log('Recorded actual source eight-slot merge and first8/default/clamp saved-dent normalization');
