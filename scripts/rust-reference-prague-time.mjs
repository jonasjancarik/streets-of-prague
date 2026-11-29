// Run the actual clock.ts/season.ts Intl expressions against fixed UTC instants.
import ts from 'typescript';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
const root=new URL('../',import.meta.url),parts=[];
for(const [file,names] of [['clock.ts',['DAYS','pragueNow']],['season.ts',['BEFORE','dayOf','pragueToday']]]){
 const source=readFileSync(new URL('src/'+file,root),'utf8'),ast=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true);
 for(const name of names){
   const fn=ast.statements.find(s=>ts.isFunctionDeclaration(s)&&s.name?.text===name);
   if(fn)parts.push(fn.getText(ast));
   else {let found;for(const s of ast.statements)if(ts.isVariableStatement(s))for(const d of s.declarationList.declarations)if(d.name.getText(ast)===name)found=`const ${d.getText(ast)};`;if(!found)throw Error('missing '+name);parts.push(found);}
 }
}
const code=ts.transpileModule(parts.join('\n')+'\nexport {pragueNow,pragueToday};',{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const source=await import('data:text/javascript;base64,'+Buffer.from(code).toString('base64'));
const ActualDate=Date,cases=[],times=new Set();
for(const year of [1970,1996,2000,2024,2025,2026,2027,2030,2035])for(const month of [0,1,2,5,9,11])for(const hour of [0,12,23])times.add(ActualDate.UTC(year,month,15,hour,17,49));
for(const month of [2,9])for(const day of [25,26,27,28,29,30,31])for(const hour of [0,1,2])for(const second of [0,59])times.add(ActualDate.UTC(2026,month,day,hour,59,second));
for(const date of ['2024-02-29T23:30:00Z','2024-03-01T00:00:00Z','2024-12-31T23:59:59Z','2026-12-31T23:59:59Z','1969-12-31T23:00:00Z'])times.add(ActualDate.parse(date));
try{
 for(const millis of times){globalThis.Date=class extends ActualDate {constructor(...args){super(...(args.length?args:[millis]));}};const now=source.pragueNow();cases.push({millis,day:now.day,seconds:now.sec,season_day:source.pragueToday()});}
}finally{globalThis.Date=ActualDate;}
const hashes=Object.fromEntries(['src/clock.ts','src/season.ts'].map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/prague-time.json',root),JSON.stringify({source:'actual pragueNow/pragueToday via TypeScript AST; Intl Europe/Prague, injected Date; no copied timezone algorithm',icu:process.versions.icu,hashes,cases}));
console.log(`Exported ${cases.length} actual Prague clock/date observations`);
