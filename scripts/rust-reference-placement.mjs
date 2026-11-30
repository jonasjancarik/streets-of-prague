// Actual people.ts nearestWalkable, including source ring order and fallback.
import {readFileSync,writeFileSync} from 'node:fs';
import ts from 'typescript';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/people.ts',root),'utf8'),ast=ts.createSourceFile('people.ts',source,ts.ScriptTarget.Latest,true);
const fn=ast.statements.find(s=>ts.isFunctionDeclaration(s)&&s.name?.text==='nearestWalkable');if(!fn)throw Error('source nearestWalkable moved');
const js=ts.transpileModule(fn.getText(ast),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const {nearestWalkable}=await import(`data:text/javascript;base64,${Buffer.from(js).toString('base64')}`);
const cases=[];
for(const x of [0,.25,-.5,12.37])for(const y of [0,.75,-2.5])for(const max_r of [0,1,3.5,12,60,150])for(const boxes of [[],[[-2,-2,2,2]],[[-100,-100,100,100]],[[0,-100,2,100],[-100,0,100,2]]]){
 let queries=0;const at=(x,y)=>{queries++;return boxes.some(b=>x>=b[0]&&y>=b[1]&&x<b[2]&&y<b[3])?255:0;};
 const expected=nearestWalkable({at},x,y,max_r);cases.push({x,y,max_r,boxes,expected,queries});
}
writeFileSync(new URL('rust/tests/fixtures/placement.json',root),JSON.stringify({cases})+'\n');console.log(`Recorded ${cases.length} actual source placement cases`);
