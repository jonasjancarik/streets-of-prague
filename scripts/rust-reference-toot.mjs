// Actual Sound.toot control recipe only. No browser, game, network or playback.
import {writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {sourceMixerProgram} from './rust-source-mixer.mjs';
const {root,source,program}=sourceMixerProgram(),{Mix}=new Function(program)();
const cases=[];
for(const input of [
  {name:'near-short',d:5,dx:5,dy:0,long:false,right:null},
  {name:'street-long',d:25,dx:15,dy:20,long:true,right:{x:0,z:1}},
  {name:'range-edge',d:120,dx:-120,dy:0,long:false,right:null},
  {name:'outside',d:120.001,dx:0,dy:0,long:false,right:null},
  {name:'held',d:1,dx:1,dy:0,long:false,right:null,running:false},
  {name:'muted',d:1,dx:1,dy:0,long:false,right:null,on:false},
]) {
  const nodes=[],calls=[];let clock=0,draws=0;
  const param=value=>({value,setTargetAtTime(value,time,tau){calls.push({op:'target',value,time,tau});}});
  const node=type=>{const n={type,gain:param(1),frequency:param(440),Q:param(1),pan:param(0),
      connect(to){return to},start(t){calls.push({op:'start',time:t})},stop(t){calls.push({op:'stop',time:t})}};nodes.push(n);return n;};
  const ctx={state:input.running===false?'suspended':'running',get currentTime(){clock++;return .25},
    createGain:()=>node('gain'),createBiquadFilter:()=>node('filter'),createStereoPanner:()=>node('pan'),createOscillator:()=>node('osc')};
  const s={ctx,on:input.on??true,right:input.right,buses:{horns:{}}};
  const old=Math.random;Math.random=()=>[.2,.8][draws++];
  try{Mix.prototype.toot.call(s,input.d,input.dx,'car',input.long,input.dy);}finally{Math.random=old;}
  cases.push({input,clock_reads:clock,random_draws:draws,calls,nodes:nodes.map(n=>({type:n.type,frequency:n.frequency.value,Q:n.Q.value,pan:n.pan.value,gain:n.gain.value}))});
}
writeFileSync(new URL('rust/tests/fixtures/toot.json',root),JSON.stringify({source_sha256:createHash('sha256').update(source).digest('hex'),scope:'actual source Sound.toot control recipe; no device/browser/network',cases})+'\n');
console.log(`Recorded ${cases.length} actual source traffic toot recipes`);
