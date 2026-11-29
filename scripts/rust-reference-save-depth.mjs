// Separate JSON parser/resource boundary audit. Deep extension data is opaque to
// save.ts; retain JSON.parse/upgrade and JSON.stringify outcomes independently.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/save.ts',root),'utf8'),ast=ts.createSourceFile('save.ts',source,ts.ScriptTarget.Latest,true);
const code=ast.statements.filter(n=>!ts.isImportDeclaration(n)).map(n=>n.getText(ast)).join('\n');
const compiled=ts.transpileModule(code,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const {upgrade}=await import(`data:text/javascript;base64,${Buffer.from(compiled).toString('base64')}`);
const fixture=JSON.parse(readFileSync(new URL('rust/tests/fixtures/saves.json',root))),base=fixture.cases.find(c=>c.name==='v2-minimal').raw;
const cases=[];
for(const depth of [0,1,8,32,64,120,121,122,123,124,125,126,127,128,129,130,131,132,256,1024,4096,8192,65536]){
 const raw=base.slice(0,-1)+',"extension":'+'['.repeat(depth)+'0'+']'.repeat(depth)+'}';
 let parsed=false,accepted=false,encoded=false;
 try{const value=JSON.parse(raw);parsed=true;const data=upgrade(value);accepted=data!==null;if(accepted){try{JSON.stringify(data);encoded=true;}catch{}}}catch{}
 cases.push({depth,bytes:Buffer.byteLength(raw),raw,parsed,accepted,encoded});
}
writeFileSync(new URL('rust/tests/fixtures/save-depth.json',root),JSON.stringify({source:'actual save.ts upgrade, Node JSON.parse/JSON.stringify; engine-specific stringify stack gate recorded separately',node:process.version,source_sha256:createHash('sha256').update(source).digest('hex'),cases})+'\n');
console.log(JSON.stringify(cases.map(({depth,bytes,parsed,accepted,encoded})=>({depth,bytes,parsed,accepted,encoded})),null,2));
