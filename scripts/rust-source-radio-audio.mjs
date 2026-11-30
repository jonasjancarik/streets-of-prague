// Isolated exact source modules; injected storage/media never access the network.
import {readFileSync} from 'node:fs';
import ts from 'typescript';
export function sourceRadioProgram(){
 const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/radio.ts',root),'utf8'),preferences=readFileSync(new URL('src/radio-preferences.ts',root),'utf8');
 const ast=ts.createSourceFile('radio.ts',source,ts.ScriptTarget.Latest,true);
 const radio=ast.statements.filter(n=>!ts.isImportDeclaration(n)).map(n=>n.getText(ast)).join('\n');
 const transpile=s=>ts.transpileModule(s,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText.replace(/\bexport\s+/g,'');
 const program=`const {localStorage,Audio,Math}=env;
 const preferences=(()=>{${transpile(preferences)}return {stationAllowed,stationDistribution,stationWeight,setStationDistribution,setStationAllowed,onRadioPreferencesChange};})();
 const {stationAllowed,stationDistribution,stationWeight}=preferences;
 const onRadioPreferencesChange=listener=>preferences.onRadioPreferencesChange(()=>{env.listener?.(1);listener();});
 ${transpile(radio)}return {...preferences,Radio,STATIONS,selectStation,radioOn};`;
 return{root,source,preferences,program};
}
