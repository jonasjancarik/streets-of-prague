// Blank GPU-disabled OfflineAudioContext only. No server/device/playback/game.
import {mkdirSync,writeFileSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
import {chromium} from 'playwright';
import {sourceRotorProgram} from './rust-source-rotor-audio.mjs';
const source=sourceRotorProgram(),api=new Function(source.program)();
const q=(key,x=30,y=0,z=55,spin=1,extra={})=>({key,x,y,z,vx:0,vy:0,spin,mine:false,...extra});
const listener=(extra={})=>({x:0,y:0,z:0,occupied_car_velocity:null,right:{x:1,z:0},...extra});
const snap=(time,sources,extra={})=>({time,kind:'frame',listener:listener(),sources,...extra});
const controls=[
 {name:'threshold3d-stable-own-range',steps:[snap(0,[q(0,0,0,0,.01),q(1,0,0,449.99999999999994),q(2,0,0,450),q(3,0,0,450.00000000000006)]),snap(.1,[q(4,0,0,900,1,{mine:true}),q(1,30,0,40),q(6,0,30,40)]),snap(.2,[q(6,0,30,40),q(1,30,0,40),q(7,0,0,1)]),snap(.3,[])]},
 {name:'spin-pan-doppler-and-retained-routing',steps:[snap(0,[q(0,1,0,0,.010000000000000002),q(1,-1,0,0,.02)]),snap(.1,[q(0,10,20,90,.8,{vx:100,vy:-100}),q(1,-2,4,250,.4,{vx:-100,vy:100})],{listener:listener({occupied_car_velocity:[-5,8],right:{x:0,z:1}})}),snap(.2,[q(0,50,0,30,1,{mine:true}),q(1,-50,0,100,1)],{listener:listener({right:null})}),snap(.3,[q(0,50,0,30,.4),q(1,-50,0,100,.8,{mine:true})]),snap(.4,[])]},
 {name:'independent-clock-reads-and-guards',steps:[snap(0,[q(0),q(1,-30)]),snap(.1,[],{clock_step:128}),snap(.2,[q(2),q(3)],{clock_step:128}),snap(.4,[],{on:false}),snap(.5,[],{running:false}),snap(.6,[])]},
];
function state(input,keys){const rotors=input.sources.map(r=>{let key=keys.get(r.key);if(!key){key={id:r.key};keys.set(r.key,key);}return{...r,key};});const l=input.listener;return{rotors,x:l.x,y:l.y,z:l.z,car:l.occupied_car_velocity?{vx:l.occupied_car_velocity[0],vy:l.occupied_car_velocity[1]}:null,right:l.right};}
function recording(){const writes=[],order=[],param=value=>({value,setValueAtTime(value,time){writes.push({param:this,value,time,op:'set'});},setTargetAtTime(value,time,tau){writes.push({param:this,value,time,tau,op:'target'});}}),node=()=>({connect(to){return to;},start(){}});return{state:'running',at:0,step:0,writes,order,get currentTime(){const t=this.at;this.at+=this.step;this.order.push(t);return t;},createOscillator(){return{...node(),frequency:param(440),setPeriodicWave(){}};},createPeriodicWave(){return{};},createBufferSource(){return{...node(),playbackRate:param(1)};},createGain(){return{...node(),gain:param(1)};},createBiquadFilter(){return{...node(),frequency:param(350),Q:param(1)};},createStereoPanner(){return{...node(),pan:param(0)};}};}
const logs=[];for(const c of controls){const ctx=recording(),s=new api.RotorCalls(ctx,{}, {},{}),keys=new Map(),steps=[];if(ctx.order.length)throw Error('Unexpected constructor clock read');for(const input of c.steps){ctx.at=input.time;ctx.step=(input.clock_step??0)/44100;ctx.state=input.running===false?'suspended':'running';s.on=input.on??true;ctx.writes.length=0;ctx.order.length=0;s.update(state(input,keys));const names=new Map();s.rotors.forEach((v,i)=>{for(const[n,p]of[['mod',v.mod.frequency],['thud',v.thud.frequency],['whine',v.whine.frequency],['whine_gain',v.whineGain.gain],['out',v.out.gain],['pan',v.pan.pan],['mine',v.mine.gain],['other',v.other.gain]])names.set(p,{slot:i,param:n});});steps.push({input,keys:s.rotors.map(v=>v.key?.id??null),clocks:ctx.order.slice(),writes:ctx.writes.map(({param,...w})=>({...names.get(param),...w}))});}logs.push({name:c.name,steps});}
const base=[
 {name:'own-full-spin',seconds:3,events:[snap(0,[q(0,0,0,0,1,{mine:true})])]},
 {name:'other-overhead-pan',seconds:3,events:[snap(0,[q(0)])]},
 {name:'dual-loop-offsets-wrap',seconds:6,events:[snap(0,[q(0,10,0,10,.8),q(1,-10,0,20,.6)])]},
 {name:'spinup-winddown',seconds:5,events:[0,.2,.4,.6,.8,1,.8,.4,.1,0].map((spin,i)=>snap(i*.35,[q(0,0,0,0,spin,{mine:true})]))},
 {name:'doppler-route-pan-handoff',seconds:4,events:[snap(0,[q(0,10,0,10,1,{vx:-80}),q(1,-10,0,10,.8,{vx:80})]),snap(.5,[q(0,10,0,10,1,{mine:true}),q(1,-10,0,10,.8)],{listener:listener({occupied_car_velocity:[40,0]})}),snap(1,[q(0,10,0,10,.7),q(1,-10,0,10,1,{mine:true})],{listener:listener({right:{x:0,z:1}})}),snap(1.5,[q(0,-5,0,50,.4),q(1,5,0,5,.6)],{listener:listener({right:null})}),snap(2,[])]},
 {name:'released-reused-retained-phases',seconds:4,events:[snap(0,[q(0)]),snap(.4,[]),snap(.6,[q(1,-10,0,10,.5)]),snap(1,[q(2,0,0,10,.8),q(3,-10,0,0,.7)]),snap(1.5,[])]},
 {name:'hold-mute-epochs',seconds:4,events:[snap(0,[q(0,5,0,10,1,{mine:true}),q(1,-10,0,30,.8)]),{time:.3,kind:'toggle'},snap(.4,[]),{time:.6,kind:'hold',silence_frames:4097},{time:.8,kind:'epoch'}, {time:1,kind:'toggle'},snap(1.1,[q(0,10,0,30,.5),q(1,-10,0,0,1,{mine:true})]),snap(2,[])]},
 {name:'separate-update-release-clock-times',seconds:3,events:[snap(0,[q(0,0,0,0,1,{mine:true}),q(1,-10,0,30,.8)],{clock_step:128}),snap(.4,[],{clock_step:128}),snap(.7,[q(2,10,0,10,.4),q(3,-10,0,20,.9)],{clock_step:128}),snap(1.3,[],{clock_step:128})]},
];
const cases=[...base,...base.map(c=>({...c,name:'shared-'+c.name,mixed:true})),{name:'shared-settings-anc-aloft-duck',seconds:4,mixed:true,events:[snap(0,[q(0,0,0,0,.7,{mine:true}),q(1,-5,0,50)]),{time:.3,kind:'anc',value:true},snap(.3,[q(0,0,0,0,.7,{mine:true}),q(1,-5,0,50)],{aloft:.8}),{time:.6,kind:'volume',bus:'engine',value:1.7},{time:.6,kind:'volume',bus:'traffic',value:.4},snap(.8,[q(0,0,0,0,.7,{mine:true}),q(1,-5,0,50)],{aloft:.2}),{time:1,kind:'duck',value:.8},{time:1.4,kind:'quiet',value:true},{time:1.8,kind:'quiet',value:false},{time:2,kind:'anc',value:false},snap(2.2,[])]}];
// Composition-only audio input: proves both shared bus additions, not a new
// gameplay claim that the player occupies a car and helicopter simultaneously.
cases.push({name:'shared-simultaneous-foreground-passing-rotors',seconds:3,mixed:true,coexist:{foreground:{vx:14,vy:0,h:0,vmax:36,throttle:.7,dt:.05},passing:{key:81,x:5,y:8,vx:12,vy:0}},events:[snap(0,[q(0,0,0,0,.8,{mine:true}),q(1,-5,0,30,.9)],{listener:listener({occupied_car_velocity:[14,0]})}),{time:.3,kind:'anc',value:true},{time:.5,kind:'volume',bus:'engine',value:.7},{time:.7,kind:'volume',bus:'traffic',value:1.4},{time:1,kind:'duck',value:.7},snap(1.5,[],{listener:listener({occupied_car_velocity:[14,0]})})]});
const dir=resolve(process.argv[2]??'.codex-attachments/audio-rotor');mkdirSync(dir,{recursive:true});
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer','--mute-audio','--disable-background-networking']});
try{const page=await browser.newPage();await page.route('**/*',r=>r.abort());const result=await page.evaluate(async({program,cases})=>{
 const{SourceCar,RotorCalls,PassingCalls,Engine,Tyres,PETROL,Mix,noiseBuffer}=new Function(program)(),out=[],SR=44100;
 for(const c of cases){let seed=17;const previous=Math.random;Math.random=()=>(seed=seed*16807%2147483647)/2147483647;
 try{const channels=c.mixed?2:4,length=SR*c.seconds,raw=new OfflineAudioContext(channels,length,SR);let held=false,clockStep=0,clockReads=0;
 const ctx=new Proxy(raw,{get(o,k){if(k==='state')return held?'suspended':'running';if(k==='currentTime')return raw.currentTime+clockReads++*clockStep/SR;const v=Reflect.get(o,k,o);return typeof v==='function'?v.bind(o):v;}});
 const mix=c.mixed?new Mix(ctx):null;let own,other;
 if(mix){own=mix.buses.engine;other=mix.buses.traffic;}else{own=ctx.createGain();other=ctx.createGain();const merge=ctx.createChannelMerger(4);for(const[node,index]of[[own,0],[other,2]]){const split=ctx.createChannelSplitter(2);node.connect(split);split.connect(merge,0,index);split.connect(merge,1,index+1);}merge.connect(ctx.destination);}
 const noise=noiseBuffer(ctx);let passing=null,passingCar=null,foregroundCar=null;
 if(c.coexist){const f=c.coexist.foreground;foregroundCar=Object.assign(new SourceCar(),{vx:f.vx,vy:f.vy,h:f.h,two:false,spec:{vmax:f.vmax}});const engine=new Engine(ctx,noise,mix.buses.engine,foregroundCar,PETROL),tyres=new Tyres(ctx,noise,mix.buses.tyres);engine.update(f.dt,f.throttle);tyres.update(foregroundCar,'asphalt',0);passing=new PassingCalls(ctx,noise,mix.buses.traffic);passingCar=Object.assign(new SourceCar(),c.coexist.passing,{spec:{heavy:false,two:null},variant:null});}
 const sound=new RotorCalls(ctx,noise,own,other),keys=new Map(),events=[];
 const play=e=>{if(e.kind==='frame'){sound.on=mix?.on??sound.on;const rotors=e.sources.map(r=>{if(!keys.has(r.key))keys.set(r.key,{});return{...r,key:keys.get(r.key)};});const l=e.listener;if(mix&&sound.on&&!held){mix.quietAt(false);mix.trafficAt(e.aloft??0);}if(passing){passing.on=sound.on;passing.update({traffic:[{car:passingCar}],car:foregroundCar,x:l.x,y:l.y,right:l.right});}clockStep=e.clock_step??0;clockReads=0;sound.update({x:l.x,y:l.y,z:l.z,rotors,car:l.occupied_car_velocity?{vx:l.occupied_car_velocity[0],vy:l.occupied_car_velocity[1]}:null,right:l.right});clockStep=0;}
 else if(e.kind==='toggle'){if(mix)mix.toggle();sound.on=!sound.on;}
 else if(e.kind==='hold'){held=true;sound.update({rotors:[],x:0,y:0,z:0,car:null});held=false;}
 else if(e.kind==='epoch'){}else if(e.kind==='anc')mix.setAnc(e.value);else if(e.kind==='volume')mix.setVolume(e.bus,e.value);else if(e.kind==='quiet')mix.quietAt(e.value);else mix.duckAt(e.value);
 events.push({...e,frame:Math.round(raw.currentTime*SR)});};
 const groups=new Map();for(const e of c.events){if(e.time===0)play(e);else{const block=Math.ceil(e.time*SR/128);if(!groups.has(block))groups.set(block,[]);groups.get(block).push(e);}}
 for(const group of groups.values())raw.suspend(group[0].time).then(()=>{for(const e of group)play(e);return raw.resume();});
 const rendered=await raw.startRendering(),pcm=new Float32Array(length*channels);for(let i=0;i<length;i++)for(let ch=0;ch<channels;ch++)pcm[i*channels+ch]=rendered.getChannelData(ch)[i];
 const indices=[0,1,127,128,129,263,264,265,...Array.from({length:500},(_,i)=>Math.floor(i*length/500)),...events.flatMap(e=>[e.frame,e.frame+1,e.frame+128]),length-1];
 const bytes=new Uint8Array(pcm.buffer);let binary='';for(let i=0;i<bytes.length;i+=8192)binary+=String.fromCharCode(...bytes.subarray(i,i+8192));
 out.push({...c,events,length,channels,samples:[...new Set(indices)].sort((a,b)=>a-b).map(frame=>({frame,output:Array.from({length:channels},(_,ch)=>pcm[frame*channels+ch])})),pcm:btoa(binary)});
 }finally{Math.random=previous;}}
 return out;
 },{program:source.program,cases});
 const hypot=await page.evaluate(()=>{let seed=17;const random=()=>(seed=seed*16807%2147483647)/2147483647;const inputs=[[0,0,0],[270,360,0],[150,300,300],[150,300,299.99999999999994],[150,300,300.00000000000006],[1e-300,2e-300,3e-300],[1e300,2e300,3e300],...Array.from({length:512},()=>Array.from({length:3},()=>(random()-.5)*1000))];return inputs.map(input=>({input,result:Math.hypot(...input)}));});
 const hash=v=>createHash('sha256').update(v).digest('hex');const metadata={source:'Actual RotorVoice + Sound.update selection; same LCG17 noise; raw four channels EngineL/R,TrafficL/R and shared source mixer stereo. CPU only, no live actors',browser:await browser.version(),source_sha256:hash(source.source),soundmix_sha256:hash(source.panSource),car_sha256:hash(source.carSource),hypot,logs,cases:result.map(({pcm,...c})=>c)};
 for(const c of result)writeFileSync(join(dir,`source-${c.name}.f32`),Buffer.from(c.pcm,'base64'));
 writeFileSync(join(dir,'metadata.json'),JSON.stringify(metadata));writeFileSync(new URL('rust/tests/fixtures/rotor-audio.json',source.root),JSON.stringify(metadata)+'\n');console.log(`Exported ${logs.reduce((n,c)=>n+c.steps.length,0)} source control frames + ${result.length} raw/shared rotor graphs`);
}finally{await browser.close();}
