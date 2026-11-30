// Shared actual-source graph extraction for CPU offline harnesses.
import {readFileSync} from 'node:fs';
import ts from 'typescript';
export function sourceMixerProgram(){
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/audio.ts',root),'utf8'),ast=ts.createSourceFile('audio.ts',source,ts.ScriptTarget.Latest,true),sound=ast.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='Sound');
const method=name=>sound.members.find(n=>n.name?.getText(ast)===name),st=method('start').body.statements;
const first=st.findIndex(n=>ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>d.name.getText(ast)==='comp')),last=st.findIndex(n=>ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>d.name.getText(ast)==='bus'));
const declarations=ast.statements.filter(n=>ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>['BUSES','NOISY','DUCKED','ANC_CUT'].includes(d.name.getText(ast)))).map(n=>n.getText(ast).replace(/^export /,''));
const crash=method('crash').body.statements.find(n=>ts.isIfStatement(n)&&n.expression.getText(ast).startsWith('dip > 0.02'));
const quiet=method('update').body.statements.find(n=>n.getText(ast).startsWith('this.master.gain.setTargetAtTime'));
if(first<0||last<=first||!crash||!quiet)throw Error('source mixer shape changed');
const voiceNames=['EVERYDAY','SPORTY','DIESEL','KONA','ELECTRIC_VOICE','ELECTRIC','V8_VOICE','PETROL','ENGINES','SURFACES','TYRE','AVAS_KMH','AVAS_RISE','AVAS_NOTES','AVAS_PULSE','BLIP','SMOOTH','gain','filter','loop','DOOR_LEVEL','FOOTSTEPS','HORNS','SONIC','SIREN_VOICES'];
const voiceVars=ast.statements.flatMap(n=>ts.isVariableStatement(n)?n.declarationList.declarations.filter(d=>voiceNames.includes(d.name.getText(ast))).map(d=>'const '+d.getText(ast)+';'):[]).join('\n');
const voiceClasses=ast.statements.filter(n=>(ts.isClassDeclaration(n)&&['Drivetrain','Engine','Tyres','Horn','SirenVoice','WeatherSound','PassingVoice'].includes(n.name?.text))||(ts.isFunctionDeclaration(n)&&['softClip','noiseBuffer','ding','patterBuffer'].includes(n.name?.text))).map(n=>n.getText(ast)).join('\n');
const panSource=readFileSync(new URL('src/soundmix.ts',root),'utf8'),panAst=ts.createSourceFile('soundmix.ts',panSource,ts.ScriptTarget.Latest,true),pan=panAst.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name?.text==='sourcePan').getText(panAst);
const passage=panAst.statements.find(n=>ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>d.name.getText(panAst)==='PASSAGE_SOUND')).getText(panAst).replace(/^export /,'');
const soundUpdate=method('update').body.statements,heardAt=soundUpdate.findIndex(n=>ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>d.name.getText(ast)==='heard'));
const sirenGuard=soundUpdate.find(n=>ts.isIfStatement(n)&&n.expression.getText(ast).includes("ctx.state !== 'running'"));if(heardAt<0||!sirenGuard)throw Error('source siren selection moved');
const shelter=soundUpdate.find(n=>n.getText(ast).startsWith('this.shelter =')),weather=soundUpdate.find(n=>n.getText(ast).startsWith('this.weather!.update')),strikes=soundUpdate.find(n=>ts.isIfStatement(n)&&n.expression.getText(ast)==='s.strikes !== undefined');if(!shelter||!weather||!strikes)throw Error('source weather ordering moved');
const carsAt=soundUpdate.findIndex(n=>n.getText(ast).startsWith('const cars:')),traffic=soundUpdate.find(n=>n.getText(ast).startsWith('this.buses.traffic.gain.setTargetAtTime'));if(carsAt<0||!traffic)throw Error('source passing selection moved');
const passingMix=panAst.statements.filter(n=>(ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>['PASSING','GEARS'].includes(d.name.getText(panAst))))||(ts.isFunctionDeclaration(n)&&['passingFalloff','passingNote','passingLevels'].includes(n.name?.text))).map(n=>n.getText(panAst)).join('\n');
const sirenMix=panAst.statements.filter(n=>(ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>['SIREN_RANGE','SIREN_LEVEL'].includes(d.name.getText(panAst))))||(ts.isFunctionDeclaration(n)&&n.name?.text==='sirenGain')).map(n=>n.getText(panAst)).join('\n');
const program=ts.transpileModule(`return (()=>{${declarations.join('\n')}
const clamp=(v,a,b)=>Math.max(a,Math.min(b,v));${voiceVars} ${voiceClasses} ${pan} ${passage} ${sirenMix} ${passingMix}
class Mix {constructor(ctx,initial){this.ctx=ctx;this.on=initial?.on??true;this.anc=initial?.anc??false;this.volumes=Object.fromEntries(BUSES.map((b,i)=>[b,initial?.volumes?.[i]??1]));this.buses={};this.shelves={};${st.slice(first,last).map(n=>n.getText(ast)).join('\n')}}
${['level','setVolume','setAnc','toggle','doorShut','footfall','horn'].map(n=>method(n).getText(ast)).join('\n')}
resume(){} duckAt(dip){const t=this.ctx.currentTime;${crash.getText(ast)}} quietAt(quiet){const s={quiet},t=this.ctx.currentTime;${quiet.getText(ast)}} trafficAt(aloft){const t=this.ctx.currentTime;${traffic.getText(ast)}} }
class PassingCalls{constructor(ctx,noise,dest){this.ctx=ctx;this.on=true;this.right=null;this.passing=Array.from({length:PASSING.voices},(_,i)=>new PassingVoice(ctx,noise,dest,i));}update(s){const ctx=this.ctx;${sirenGuard.getText(ast)} const car=s.car;this.right=s.right??null;${soundUpdate.slice(carsAt,carsAt+6).map(n=>n.getText(ast)).join('\n')}}}
class WeatherCalls{constructor(ctx,noise,dest){this.ctx=ctx;this.on=true;this.strikes=-1;this.weather=new WeatherSound(ctx,noise,dest);}update(s){${shelter.getText(ast)} const ctx=this.ctx;${sirenGuard.getText(ast)} const t=ctx.currentTime;${weather.getText(ast)} ${strikes.getText(ast)}}}
class SirenCalls{constructor(ctx,dest){this.ctx=ctx;this.on=true;this.right=null;this.sirens=Array.from({length:SIREN_VOICES},()=>new SirenVoice(ctx,dest));}update(s){const ctx=this.ctx;${sirenGuard.getText(ast)} const car=s.car,aloft=clamp(s.aloft??0,0,1);this.right=s.right??null;${soundUpdate.slice(heardAt,heardAt+4).map(n=>n.getText(ast)).join('\n')}}} class HornCalls{${method('horn').getText(ast)}} return {Mix,BUSES,Engine,Tyres,PETROL,noiseBuffer,patterBuffer,PASSAGE_SOUND,Horn,HornCalls,SirenCalls,WeatherCalls,PassingCalls};})();`,{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText.replace(/\bexport\s+/g,'' );
return {root,source,panSource,program};
}
