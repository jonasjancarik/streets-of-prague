// Actual Sound constructor preference prefix and live setters against inert
// AudioParam/context/storage spies. No browser, device, network or playback.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url), names=['audio','network','radio'];
const sources=Object.fromEntries(names.map(n=>[n,readFileSync(new URL(`src/${n}.ts`,root),'utf8')]));
const ast=Object.fromEntries(names.map(n=>[n,ts.createSourceFile(n+'.ts',sources[n],ts.ScriptTarget.Latest,true)]));
const vars=(file,names)=>ast[file].statements.flatMap(s=>ts.isVariableStatement(s)?s.declarationList.declarations.filter(d=>names.includes(d.name.getText(ast[file]))).map(d=>(s.declarationList.flags&ts.NodeFlags.Const?'const ':'let ')+d.getText(ast[file])+';'):[]).join('\n');
const sound=ast.audio.statements.find(s=>ts.isClassDeclaration(s)&&s.name.text==='Sound');
const constructor=sound.members.find(ts.isConstructorDeclaration).body.statements.slice(0,5).map(s=>s.getText(ast.audio)).join('\n');
if(!constructor.includes("getItem('anc')"))throw Error('source prefix moved');
const members=sound.members.filter(m=>['volumes','anc','on','ctx','radio','setVolume','setAnc','toggle','level','radioOn','setRadio','resume'].includes(m.name?.getText(ast.audio))).map(m=>m.getText(ast.audio)).join('\n');
const body=`${vars('network',['clamp'])}\n${vars('audio',['BUSES','NOISY','ANC_CUT','ANC_SHELF'])}\n${vars('radio',['KEY','radioOn','setRadioSaved'])}\nclass SourceSound{${members}\nconstructor(){${constructor}}}\nreturn new SourceSound();`;
const compiled=ts.transpileModule(body,{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText.replace(/^export\s+/gm,'');
const create=new Function('localStorage','document',compiled),cases=[];
const edits=[{op:'toggle'},{op:'toggle'},...['engine','tyres','traffic','horns','trams','city','weather','radio','bangs'].map((bus,i)=>({op:'volume',bus,value:[3,-1,.25,.4,.65,1.1,1.5,0,2][i]})),{op:'anc',value:true},{op:'anc',value:true},{op:'volume',bus:'engine',value:1.3},{op:'anc',value:false},{op:'radio',value:false},{op:'radio',value:true}];
for(const config of [
 {name:'running',context:'running'}, {name:'held',context:'suspended'},
 {name:'before-context',context:null},
 {name:'imported',context:'running',entries:[['sound','off'],['mix','{"engine":1.2,"weather":0.5}'],['anc','on'],['radio','off']]},
 {name:'storage-errors',context:'suspended',read_fail:['sound','anc','radio'],write_fail:['sound','mix','anc','radio']},
]) {
 const map=new Map(config.entries??[]),writes=[],effects=[],order=[];
 const store={getItem(k){if(config.read_fail?.includes(k))throw Error('read');return map.get(k)??null},setItem(k,v){const ok=!config.write_fail?.includes(k);writes.push({key:k,value:v,ok});order.push('store:'+k);if(!ok)throw Error('write');map.set(k,v)}};
 const s=create(store,{hidden:false});
 const target=(node)=>({setTargetAtTime(value,time,tau){effects.push({node,value,time,tau});order.push('param:'+node)}});
 if(config.context){s.ctx={currentTime:1.25,state:config.context,resume(){effects.push({resume:true});order.push('resume');return Promise.resolve()}};s.master={gain:target('master')};s.buses=Object.fromEntries(Object.keys(s.volumes).map(b=>[b,{gain:target(b)}]));s.shelves=Object.fromEntries(Object.keys(s.volumes).map(b=>[b,{gain:target('shelf:'+b)}]));}
 const snapshot=()=>({on:s.on,volumes:{...s.volumes},anc:s.anc,radio_on:s.radioOn});
 const initial=snapshot(),steps=[];
 for(const edit of edits){if(edit.op==='toggle')s.toggle();else if(edit.op==='volume')s.setVolume(edit.bus,edit.value);else if(edit.op==='anc')s.setAnc(edit.value);else s.setRadio(edit.value);steps.push({edit,state:snapshot(),writes:writes.splice(0),effects:effects.splice(0),order:order.splice(0)})}
 cases.push({...config,initial,steps});
}
const hashes=Object.fromEntries(names.map(n=>[n,createHash('sha256').update(sources[n]).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/native-audio-preferences.json',root),JSON.stringify({source:'Actual Sound preference constructor prefix + setters, no radio backend, inert actual-parameter spies',hashes,cases})+'\n');
console.log(`Exported ${cases.length} actual-source cases, ${cases.reduce((n,c)=>n+c.steps.length,0)} commands`);
