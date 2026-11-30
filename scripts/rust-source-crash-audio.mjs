// Actual source extraction and control-only Web Audio recorder. No copied recipe.
import {readFileSync} from 'node:fs';
import ts from 'typescript';
export const root=new URL('../',import.meta.url);
export const sources=Object.fromEntries(['soundmix','crashsound','audio','impacts','main'].map(n=>[n,readFileSync(new URL(`src/${n}.ts`,root),'utf8')]));
const js=s=>ts.transpileModule(s,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText.replace(/\bexport /g,'');
const ast=ts.createSourceFile('audio.ts',sources.audio,ts.ScriptTarget.Latest,true),sound=ast.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='Sound'),method=sound.members.find(n=>n.name?.getText(ast)==='crash').getText(ast);
const mainAst=ts.createSourceFile('main.ts',sources.main,ts.ScriptTarget.Latest,true);let listener;
function visit(n){if(!listener&&ts.isCallExpression(n)&&n.expression.getText(mainAst)==='onCrash'&&n.arguments[0]?.getText(mainAst).includes('sound.crash'))listener=n.arguments[0].getText(mainAst);ts.forEachChild(n,visit);}visit(mainAst);if(!listener)throw Error('Actual main sound listener not found');
export const program=js(sources.soundmix)+'\n'+js(sources.crashsound)+'\n'+js(`class SourceSound { ${method} } function dispatch(e,sound,px,py,inCar){return (${listener})(e);}`)+ '\nreturn {crashMix,CRASH_KINDS,CRASH_CLIPS,PICK,SATURATE,playCrash,SourceSound,dispatch};';
export const impactsProgram=js(sources.impacts)+'\nreturn {crash,onCrash};';
export function recording(){
  const nodes=[],sources=[],writes=[];
  const param=value=>({assigned:value,_value:Math.fround(value),get value(){return this._value;},set value(v){this.assigned=v;this._value=Math.fround(v);},events:[],setValueAtTime(value,time){this.events.push({op:'set',value,time});},linearRampToValueAtTime(value,time){this.events.push({op:'linear',value,time});},exponentialRampToValueAtTime(value,time){this.events.push({op:'exp',value,time});},setTargetAtTime(value,time,tau){this.events.push({op:'target',value,time,tau});writes.push({value,time,tau});},cancelScheduledValues(time){this.events.push({op:'cancel',time});}});
  const node=kind=>{const n={kind,links:[],connect(to){this.links.push(to);return to;}};nodes.push(n);return n;};
  const ctx={state:'running',_time:0,reads:0,get currentTime(){this.reads++;return this._time;},nodes,sources,writes,
    createBiquadFilter(){return{...node('filter'),type:'lowpass',frequency:param(350),Q:param(1)};},
    createGain(){return{...node('gain'),gain:param(1)};},
    createWaveShaper(){return node('shaper');},
    createStereoPanner(){const n=node('pan');n.pan=param(0);return n;},
    createBufferSource(){const n={...node('buffer'),playbackRate:param(1),start(...args){this.started=args;},stop(t){this.stopped=t;}};sources.push(n);return n;},
    createOscillator(){const n={...node('osc'),type:'sine',frequency:param(440),start(...args){this.started=args;},stop(t){this.stopped=t;}};sources.push(n);return n;}};
  return ctx;
}
export function parts(ctx,noise){return ctx.sources.map(s=>{
  const at=s.started[0],dest=n=>n.kind==='filter'?'air':'blow';
  if(s.kind==='osc'){const g=s.links[0],f=s.frequency.events,gain=g.gain.events,len=gain[2].time-at;return{type:'tone',at,level:gain[1].value,from:f[0].value,to:f[1]?.value??f[0].value,len,drop:f[1]?(f[1].time-at)/len:.6,dest:dest(g.links[0])};}
  if(s.buffer===noise){const f=s.links[0],g=f.links[0],e=g.gain.events,rise=e[1].time-at;return{type:'grain',at,level:e[1].value,filter:f.type,hz:f.frequency.assigned,q:f.Q.assigned,len:e[2].time-e[1].time,rise,rate:s.playbackRate.value,offset:s.started[1],dest:dest(g.links[0])};}
  const g=s.links[0],e=g.gain.events;return{type:'clip',at,level:e[0].value,name:s.buffer.name,rate:s.playbackRate.value,last:e[2].time-at};
});}
