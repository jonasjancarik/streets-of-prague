// Exact source extraction; no replacement rotor controller or graph.
import {readFileSync} from 'node:fs';
import ts from 'typescript';
import {sourceMixerProgram} from './rust-source-mixer.mjs';
export function sourceRotorProgram(){
 const shared=sourceMixerProgram(),{root,source,panSource}=shared;
 const ast=ts.createSourceFile('audio.ts',source,ts.ScriptTarget.Latest,true);
 const mixAst=ts.createSourceFile('soundmix.ts',panSource,ts.ScriptTarget.Latest,true);
 const carSource=readFileSync(new URL('src/car.ts',root),'utf8'),carAst=ts.createSourceFile('car.ts',carSource,ts.ScriptTarget.Latest,true);
 const car=carAst.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='Car');
 const getters=['speed','forwardSpeed'].map(name=>car.members.find(n=>ts.isGetAccessorDeclaration(n)&&n.name?.getText(carAst)===name).getText(carAst)).join('\n');
 const sound=ast.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='Sound');
 const update=sound.members.find(n=>n.name?.getText(ast)==='update').body.statements;
 const at=update.findIndex(n=>n.getText(ast).startsWith('const lz ='));
 const guard=update.find(n=>ts.isIfStatement(n)&&n.expression.getText(ast).includes("ctx.state !== 'running'"));
 const rotor=ast.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='RotorVoice');
 if(at<0||!guard||!rotor||!update[at+4].getText(ast).startsWith('for (const h of rotors)'))throw Error('Source rotor selection moved');
 const mix=mixAst.statements.filter(n=>(ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>d.name.getText(mixAst)==='ROTORS'))||(ts.isFunctionDeclaration(n)&&n.name?.text==='rotorFalloff')).map(n=>n.getText(mixAst)).join('\n');
 const code=ts.transpileModule(`class SourceCar{${getters}}\n${mix}\n${rotor.getText(ast)}
 class RotorCalls {constructor(ctx,noise,own,others){this.ctx=ctx;this.on=true;this.right=null;this.rotors=Array.from({length:ROTORS.voices},(_,i)=>new RotorVoice(ctx,noise,own,others,i));}
 update(s){const ctx=this.ctx;${guard.getText(ast)} this.right=s.right??null;${update.slice(at,at+5).map(n=>n.getText(ast)).join('\n')}}}`,
 {compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText.replace(/\bexport\s+/g,'');
 const program=shared.program.replace(/return \{\s*Mix,\s*BUSES/,`${code}\nreturn {SourceCar,RotorCalls,RotorVoice,ROTORS,rotorFalloff,Mix,BUSES`);
 if(program===shared.program)throw Error('Shared source export moved');
 return {...shared,program,carSource};
}
