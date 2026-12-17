// Source audio recipes with recording Web Audio parameter nodes; no device/context
// playback. WalkingGait and sourcePan execute their actual source bodies.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),files=['audio','soundmix','streetView'];
const sources=Object.fromEntries(files.map(n=>[n,readFileSync(new URL(`src/${n}.ts`,root),'utf8')]));
const ast=Object.fromEntries(Object.entries(sources).map(([n,s])=>[n,ts.createSourceFile(n+'.ts',s,ts.ScriptTarget.Latest,true)]));
const vars=(file,names)=>ast[file].statements.flatMap(s=>ts.isVariableStatement(s)?s.declarationList.declarations.filter(d=>names.includes(d.name.getText(ast[file]))).map(d=>'const '+d.getText(ast[file])+';'):[]).join('\n');
const sound=ast.audio.statements.find(s=>ts.isClassDeclaration(s)&&s.name.text==='Sound');
const methods=sound.members.filter(m=>['footfall','doorShut'].includes(m.name?.getText(ast.audio))).map(m=>m.getText(ast.audio)).join('\n');
const gait=ast.streetView.statements.find(s=>ts.isClassDeclaration(s)&&s.name.text==='WalkingGait').getText(ast.streetView);
const pan=ast.soundmix.statements.find(s=>ts.isFunctionDeclaration(s)&&s.name.text==='sourcePan').getText(ast.soundmix);
const foot=ast.soundmix.statements.find(s=>ts.isFunctionDeclaration(s)&&s.name.text==='footfallGain').getText(ast.soundmix);
const body=`const clamp=(n,a,b)=>Math.max(a,Math.min(b,n));${pan}
${foot}
${vars('audio',['FOOTSTEPS','DOOR_LEVEL','gain','filter'])}
class SourceSound {${methods}}
${gait}
return {SourceSound,WalkingGait,sourcePan};`;
const js=ts.transpileModule(body,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText.replace(/^export\s+/gm,'');
const ref=new Function(js)(),cases=[];
const node=()=>({connect(to){return to},disconnect(){}});
function context(duration){const ctx={state:'running',currentTime:10,gains:[],filters:[],pans:[],sources:[],createGain(){const n={...node(),gain:{value:0}};this.gains.push(n);return n;},createBiquadFilter(){const n={...node(),frequency:{value:0},Q:{value:0}};this.filters.push(n);return n;},createStereoPanner(){const n={...node(),pan:{value:0}};this.pans.push(n);return n;},createBufferSource(){const n={...node(),playbackRate:{value:1},start(...args){this.start_args=args}};this.sources.push(n);return n;}};return ctx;}
const original=Math.random;
function record(kind,input){const ctx=context(),s=new ref.SourceSound();Object.assign(s,{ctx,on:input.on,steps:{duration:input.seconds},lastStep:input.last_step??-1,shelter:0,right:input.right,crashClips:{'bump-door':{duration:input.seconds}},buses:{city:node(),bangs:node()}});ctx.state=input.running?'running':'suspended';let used=0;Math.random=()=>input.random[used++];try{if(kind==='door')s.doorShut(input.distance,input.east,input.north);else s.footfall(input.kind,input.strength,input.footing,input.third);}finally{Math.random=original;}
 const src=ctx.sources[0];cases.push({kind,input,used,last_step:s.lastStep,expected:src?{offset:src.start_args[1]??0,duration:src.start_args[2]??input.seconds,rate:src.playbackRate.value,gain:ctx.gains[0].gain.value,pan:ctx.pans[0]?.pan.value??null,lowpass:ctx.filters[0]?.frequency.value??null,q_db:ctx.filters[0]?.Q.value??.7}:null});}
for(const distance of [0,.01,5,10,20,80,80.01])for(const right of [null,{x:1,z:0},{x:0,z:1}])for(const random of [[0],[.5],[.999]])record('door',{running:true,on:true,seconds:1.2,distance,east:distance/2,north:distance/3,right,random});
record('door',{running:false,on:true,seconds:1.2,distance:0,east:0,north:0,right:null,random:[]});record('door',{running:true,on:false,seconds:1.2,distance:0,east:0,north:0,right:null,random:[]});
for(const third of [false,true])for(const footing of ['hard','grass','snow','gravel'])for(const seconds of [1.75,7.239,7.24,7.25])for(const kind of ['step','land'])for(const strength of [0,.5,1])record('foot',{running:true,on:true,seconds,footing,kind,strength,third,last_step:2,random:[.25,.75]});
const gaitCases=[];
for(const [name,ops]of [['walk',Array.from({length:120},()=>({dt:.05,metres:.18,airborne:false}))],['blocked',Array.from({length:20},()=>({dt:.05,metres:0,airborne:false}))],['short-hop',[{dt:.12,metres:0,airborne:true},{dt:.05,metres:.01,airborne:false}]],['flight-land',[{dt:.5,metres:2,airborne:true},{dt:.05,metres:.1,airborne:false},{dt:.05,metres:.1,airborne:false}]],['crossing-large-step',[{dt:1,metres:8,airborne:false},{dt:0,metres:1,airborne:false},{dt:-1,metres:0,airborne:false}]]]){const g=new ref.WalkingGait();gaitCases.push({name,steps:ops.map(input=>({input,contact:g.advance(input.dt,input.metres,input.airborne),phase:g.phase,strength:g.strength,landing:g.landing,rise:g.rise,sway:g.sway}))});}
writeFileSync(new URL('rust/tests/fixtures/sound-e0af0444.json',root),JSON.stringify({source:'actual audio.ts footfall/recorded doorShut/gain/filter through recording nodes; actual soundmix.footfallGain, soundmix.sourcePan and streetView.WalkingGait; injected audio random; no playback',hashes:Object.fromEntries(Object.entries(sources).map(([n,s])=>[n,createHash('sha256').update(s).digest('hex')])),cases,gait_cases:gaitCases})+'\n');
console.log(`Exported ${cases.length} source sound recipes and ${gaitCases.reduce((n,c)=>n+c.steps.length,0)} gait steps`);
