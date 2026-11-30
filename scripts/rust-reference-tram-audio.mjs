// Actual source controller/callback order against recorded query outcomes.
// This exports analytic actor snapshots, not a live transit simulation.
import {writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {sourceTramProgram} from './rust-source-tram-audio.mjs';
const source=sourceTramProgram(),api=new Function(source.program)(),SR=44100;
const names=['roll','motor','squeal','bell-1','bell-2','bell-3','depart-1','depart-2','arrive'],frames=[352800,110250,66150,77175,46305,52921,617400,304290,374850];
const clips=Object.fromEntries(names.map((name,i)=>[name,{name,duration:frames[i]/SR}]));
const actor=(key,extra={})=>({key,parts:[{x:10,y:0,angle:0},{x:0,y:0,angle:0},{x:-10,y:0,angle:0}],speed:0,dwell:0,halt:0,front:10,halt_ahead:100,ring:null,spotted:0,for_player:false,blocker:false,...extra});
const frame=(sources,extra={})=>({dt:.1,listener:{x:0,y:0,right:null},sources,...extra});
const scenarios=[
 {name:'dwelling-depart-arrive-joints-both-bells',steps:[frame([actor(0,{dwell:18})]),frame([actor(0,{speed:8,front:26,halt_ahead:8,ring:1,spotted:1})]),frame([actor(0,{speed:8,front:400,halt_ahead:8,ring:20,spotted:1})],{dt:20}),frame([actor(0,{speed:2,front:410,halt:1,halt_ahead:0})]),frame([actor(0,{speed:4,front:415,halt:1,halt_ahead:0})])]},
 {name:'initial-braking-latch-and-driven-missing-halt',steps:[frame([actor(1,{speed:10,halt_ahead:1})]),frame([actor(1,{speed:10,front:30,halt_ahead:1})]),frame([actor(1,{speed:10,front:31,halt:2,halt_ahead:1})]),frame([actor(1,{speed:10,front:32,halt:3,halt_ahead:null})])]},
 {name:'strict-bell-timer-ring-jump-and-zero-dt',steps:[frame([actor(0,{for_player:true})],{dt:0}),frame([actor(0,{for_player:true})]),frame([actor(0,{for_player:true,ring:17})],{dt:2}),frame([actor(0,{for_player:true,ring:17})],{dt:0}),frame([actor(0,{for_player:true,ring:17})],{dt:.001}),frame([actor(0,{blocker:true})],{dt:4}),frame([actor(0,{blocker:true})],{dt:.001})]},
 {name:'strict-joint-speed-and-five-second-bogies',steps:[frame([actor(1,{front:23,speed:1})]),frame([actor(1,{front:25,speed:1})]),frame([actor(1,{front:50,speed:4.5})]),frame([actor(1,{front:75,speed:0})]),frame([actor(1,{front:0,speed:12})])]},
 {name:'stable-nearest-part-range-release-and-reuse',steps:[frame([actor(0),actor(1),actor(2),actor(3),actor(4)]),frame([actor(4,{parts:[{x:169,y:0,angle:.8},{x:180,y:0,angle:0},{x:190,y:0,angle:0}]}),actor(5,{parts:[{x:170,y:0,angle:0},{x:180,y:0,angle:0},{x:190,y:0,angle:0}]})],{listener:{x:0,y:0,right:{x:.3,z:-.7}}}),frame([]),frame([actor(5,{speed:10,spotted:1})])]},
 {name:'source-running-on-guard-ignores-playing',steps:[frame([actor(0,{spotted:1})],{running:false}),frame([actor(0,{spotted:1})],{on:false}),frame([actor(0,{spotted:1})],{playing:false}),frame([],{running:false}),frame([],{on:false}),frame([],{playing:false})]},
];
function recorder(){
 const nodes=[],ops=[],order=[],starts=[];let base=0,step=0,reads=0,voices=[];
 const param=value=>({value,setTargetAtTime(value,time,tau){const match=voices.flatMap((v,slot)=>[['out',v.out.gain],['pan',v.pan.pan],['motor_rate',v.motor.playbackRate],['motor',v.motorGain.gain],['roll_rate',v.roll.playbackRate],['roll',v.rollGain.gain],['hum',v.hum.gain],['squeal_rate',v.squeal.playbackRate],['squeal',v.squealGain.gain]].map(([name,param])=>({slot,name,param}))).find(q=>q.param===this);ops.push({...match,param:undefined,value,time,tau});}});
 const node=kind=>{const n={kind,connections:[],gain:param(1),pan:param(0),frequency:param(440),playbackRate:param(1),connect(to){this.connections.push(to);return to;},start(time,offset){starts.push({node:this,time,offset});if(kind==='buffer'&&!this.loop){const g=this.connections[0],out=g.connections[0],slot=voices.findIndex(v=>v.out===out);ops.push({play:true,slot,sample:this.buffer.name,at:time,gain:g.gain.value,rate:this.playbackRate.value});}}};nodes.push(n);return n;};
 return{nodes,ops,order,starts,sampleRate:SR,state:'running',set voices(v){voices=v;},set clock(v){base=v.base;step=v.step;reads=0;},get currentTime(){const at=base+reads++*step;order.push({clock:at});return at/SR;},createGain(){return node('gain');},createStereoPanner(){return node('pan');},createBufferSource(){return node('buffer');},createOscillator(){return node('osc');},createBuffer(ch,length,rate){const pcm=new Float32Array(length);return{duration:length/rate,getChannelData(){return pcm;}};}};
}
const cases=[];
for(const scenario of scenarios){
 const ctx=recorder();let seed=17,draws=0;const old=Math.random;Math.random=()=>{const value=(seed=seed*16807%2147483647)/2147483647;draws++;ctx.order.push({random:value});return value;};
 try{
  // Actual source clack creation is independent of asynchronous bank decode.
  const clack=api.clackBuffer(ctx);clack.name='clack';const clackDraws=draws;ctx.order.length=0;
  const sound=new api.TramCalls(ctx,clips,clack,{});ctx.clock={base:0,step:128};sound.attach();ctx.voices=sound.voices;
  const attach={order:ctx.order.splice(0),starts:ctx.starts.splice(0).map(s=>({sample:s.node.buffer?.name??'hum',time:s.time,offset:s.offset??null})),draws:draws-clackDraws};
  const identities=new Map(),steps=[];
  for(let i=0;i<scenario.steps.length;i++){
   const input=scenario.steps[i],base=44100*(i+1),clock_step=i%2===0?0:128;ctx.clock={base,step:clock_step};ctx.state=input.running===false?'suspended':'running';sound.on=input.on??true;
   const trams=input.sources.map(a=>{let v=identities.get(a.key);if(!v){v={key:a.key};identities.set(a.key,v);}Object.assign(v,{parts:a.parts.map(p=>({x:p.x,y:p.y,ang:p.angle})),speed:a.speed,dwell:a.dwell,halt:a.halt,s:0,ring:a.ring??undefined,spotted:a.spotted,forPlayer:a.for_player,blocker:a.blocker?{}:null,line:{halts:a.halt_ahead===null?[]:{[a.halt]:{s:0}},path:{wrap(){return a.front;},ahead(){return a.halt_ahead;}}}});return v;});
   ctx.ops.length=0;ctx.order.length=0;ctx.starts.length=0;const before=draws;sound.update(input.dt,{x:input.listener.x,y:input.listener.y,right:input.listener.right,trams});
   const voices=sound.voices.map(v=>({key:v.v?.key??null,last_speed:v.lastSpeed,joint:v.joint,bell_t:v.bellT,rung:v.rung,dwelling:v.dwelling,halt:v.halt,arrived:v.arrived,clip_t:v.clipT}));
   steps.push({input,clock:{base,step:clock_step},ops:ctx.ops.map(o=>({...o})),order:ctx.order.splice(0),draws:draws-before,voices});
  }
  cases.push({name:scenario.name,clack_draws:clackDraws,attach,steps});
 }finally{Math.random=old;}
}
const hash=x=>createHash('sha256').update(x).digest('hex');
writeFileSync(new URL('rust/tests/fixtures/tram-audio-control.json',source.root),JSON.stringify({source:'Actual TramVoice, Sound.pick/play and nearest-tram source block against explicit recorded path/actor snapshots; no transit movement or live admission',source_sha256:hash(source.source),trams_sha256:hash(source.tramsSource),bogies:api.BOGIES,cases})+'\n');
console.log(`Exported ${cases.length} source tram traces/${cases.reduce((n,c)=>n+c.steps.length,0)} frames; exact attach clocks/RNG and play late clamps`);
