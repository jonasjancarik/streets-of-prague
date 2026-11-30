// Actual source traffic bell/Moto/heavy control recipe; CPU only, no playback.
import {writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {sourceMixerProgram} from './rust-source-mixer.mjs';
const {root,source,program}=sourceMixerProgram(),{Mix}=new Function(program)();
const cases=[];
for(const input of [
  {kind:'bike',d:5,dx:5,dy:0,long:true},
  {kind:'moto',d:5,dx:5,dy:0,long:false},
  {kind:'moto',d:25,dx:-15,dy:20,long:true,right:{x:0,z:1}},
  {kind:'heavy',d:120,dx:-120,dy:0,long:false},
  {kind:'bike',d:1,dx:1,dy:0,long:false,on:false},
]){
  const nodes=[],calls=[];let clock=0,draws=0;
  const param=value=>({value,setTargetAtTime(value,time,tau){calls.push({op:'target',value,time,tau});},
    setValueAtTime(value,time){calls.push({op:'set',value,time});},
    exponentialRampToValueAtTime(value,time){calls.push({op:'exponential',value,time});}});
  const node=type=>{const n={type,gain:param(1),frequency:param(440),Q:param(1),pan:param(0),
    connect(to){return to;},start(time){calls.push({op:'start',time});},stop(time){calls.push({op:'stop',time});}};nodes.push(n);return n;};
  const ctx={state:'running',get currentTime(){clock++;return .25;},createGain:()=>node('gain'),
    createBiquadFilter:()=>node('filter'),createStereoPanner:()=>node('pan'),createOscillator:()=>node('sine')};
  const old=Math.random;Math.random=()=>[.2,.8][draws++];
  try{Mix.prototype.toot.call({ctx,on:input.on??true,right:input.right??null,buses:{horns:{}}},input.d,input.dx,input.kind,input.long,input.dy);}
  finally{Math.random=old;}
  cases.push({input,clock_reads:clock,random_draws:draws,calls,nodes:nodes.map(n=>({type:n.type,frequency:n.frequency.value,gain:n.gain.value,pan:n.pan.value}))});
}
writeFileSync(new URL('rust/tests/fixtures/cycle-toot.json',root),JSON.stringify({source_sha256:createHash('sha256').update(source).digest('hex'),cases})+'\n');
console.log(`Recorded ${cases.length} actual source traffic family recipes`);
