// Exact source TramVoice + source Sound nearest-tram block/pick/play. Shared
// source mixer is reused; this helper creates no device, actor or network.
import {readFileSync} from 'node:fs';
import ts from 'typescript';
import {sourceMixerProgram} from './rust-source-mixer.mjs';
export function sourceTramProgram(){
 const shared=sourceMixerProgram(),source=shared.source,ast=ts.createSourceFile('audio.ts',source,ts.ScriptTarget.Latest,true),tramsSource=readFileSync(new URL('src/trams.ts',shared.root),'utf8'),trams=ts.createSourceFile('trams.ts',tramsSource,ts.ScriptTarget.Latest,true);
 const vars=(tree,names)=>tree.statements.flatMap(n=>ts.isVariableStatement(n)?n.declarationList.declarations.filter(d=>names.includes(d.name.getText(tree))).map(d=>'const '+d.getText(tree)+';'):[]).join('\n');
 const sound=ast.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='Sound'),method=name=>sound.members.find(n=>n.name?.getText(ast)===name),update=method('update').body.statements;
 const near=update.findIndex(n=>n.getText(ast).startsWith('const near:')),guard=update.find(n=>ts.isIfStatement(n)&&n.expression.getText(ast).includes("ctx.state !== 'running'"));
 if(near<0||update.slice(near,near+6).at(-1)?.getText(ast).includes('voice?.update')!==true)throw Error('source tram selection moved');
 const voice=ast.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='TramVoice'),place=ast.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name?.text==='place'),clack=ast.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name?.text==='clackBuffer');
 const environment=update.find(n=>n.getText(ast).startsWith('this.buses.trams.gain.setTargetAtTime'));if(!environment)throw Error('source tram environment moved');
 const panAst=ts.createSourceFile('soundmix.ts',shared.panSource,ts.ScriptTarget.Latest,true),pan=panAst.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name?.text==='sourcePan');
 const program=`const base=(()=>{${shared.program}})();const clamp=(v,a,b)=>Math.max(a,Math.min(b,v));
 ${vars(ast,['TRAM_VOICES','TRAM_RANGE','JOINT','MOTOR_SPEED','BRAKE','SMOOTH','LOOPS','ONCE','gain','loop'])}
 ${vars(trams,['SECTION','GAP','STEP','HALF','BOGIE','BOGIES','frontOf'])}
 ${pan.getText(panAst)} ${place.getText(ast)} ${clack.getText(ast)} ${voice.getText(ast)}
 class TramCalls{constructor(ctx,clips,clack,dest){this.ctx=ctx;this.on=true;this.right=null;this.clips=clips;this.clack=clack;this.voices=[];this.dest=dest;}attach(){for(let i=0;i<TRAM_VOICES;i++)this.voices.push(new TramVoice(this,this.dest));}
 ${method('pick').getText(ast)} ${method('play').getText(ast)}
 update(dt,s){const ctx=this.ctx;${guard.getText(ast)}this.right=s.right??null;${update.slice(near,near+6).map(n=>n.getText(ast)).join('\n')}}}
 class TramMix extends base.Mix{tramsAt(aloft){const t=this.ctx.currentTime;${environment.getText(ast)}}}
 return{...base,Mix:TramMix,TramCalls,TramVoice,clackBuffer,BOGIES,HALF,frontOf};`;
 return{...shared,tramsSource,program:ts.transpileModule(program,{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText.replace(/\bexport\s+/g,'')};
}
