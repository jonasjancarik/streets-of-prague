// Actual source TwoWheel.step and kerb probes; no model/actor/native/GPU admission.
import './offline-city.mjs';
import {carModule as C} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
import ts from 'typescript';
const {TwoWheel}=await import('../src/twoWheel.ts'),D=await import('../src/driveTune.ts');
const root=new URL('../',import.meta.url);
function expression(file,name,predicate=()=>true){const code=readFileSync(new URL(file,root),'utf8'),ast=ts.createSourceFile(file,code,ts.ScriptTarget.Latest,true);let found;function visit(n){if(ts.isVariableDeclaration(n)&&n.name.getText(ast)===name&&n.initializer&&predicate(n.initializer.getText(ast)))found=n.initializer.getText(ast);ts.forEachChild(n,visit);}visit(ast);if(!found)throw Error('source expression moved '+name);return found;}
const RIDE=new Function('return '+expression('src/twoWheel.ts','RIDE'))();
const weatherLoss=new Function('S','WET','SNOW','STREET_SNOW','return '+expression('src/car.ts','weatherLoss'));
const thrustOf=new Function('ctl','clamp','fx','fy','return '+expression('src/car.ts','thrust',s=>s.includes('ctl.cap')));
const clamp=(v,a,b)=>Math.max(a,Math.min(b,v)),defaults={...D.DRIVE_TUNE};
const profiles=['bike','moto'].map(kind=>{const s=C.TYPES[kind];return{kind,spec:{length:s.L,width:s.W,height:s.H,mass:s.mass,accel:s.accel,vmax:s.vmax,turn:s.turn,brake:s.brake??16,radius:s.radius??2.5,drag:s.drag??.6,weather:s.weather??1,toughness:s.tough??3},ride:RIDE[kind]};});
const rn=n=>Number.isInteger(n)?n+'.':String(n);const fields=o=>Object.entries(o).map(([k,v])=>`${k}:${rn(v)}`).join(',');
writeFileSync(new URL('rust/crates/sop-core/src/two_wheel_profiles.rs',root),'// Generated from actual TYPES/RIDE by scripts/rust-reference-two-wheel.mjs.\n'+profiles.map(p=>`const ${p.kind.toUpperCase()}:Profile=Profile{kind:Kind::${p.kind==='bike'?'Bike':'Moto'},spec:Spec{${fields(p.spec)}},ride:Ride{${fields(p.ride)}}};`).join('\n')+'\n');
const tunings=[{accel:1,vmax:1,brake:1,grip:1,radius:1,response:1,drag:1},{accel:.8,vmax:.9,brake:.7,grip:.85,radius:1.1,response:.75,drag:1.2}];
const cases=[];
const body=(speed=0,h=0)=>({x:0,y:0,h,w:0,vx:Math.cos(h)*speed,vy:Math.sin(h)*speed,braking:false,skidFront:0,skidBack:0,lean:0,pedaling:false});
const carState=c=>[c.h,c.w,c.vx,c.vy,c.skidFront,c.skidBack,c.lean];
const wheelState=w=>({lean:w.lean,slip:w.slip,squeeze:w.squeeze,bump:w.bump});
function run(def){
 Object.assign(D.DRIVE_TUNE,defaults,def.tuning);const spec=C.TYPES[def.kind],S=D.drivingSpec(spec),w=new TwoWheel(),c=body(def.speed??0,def.h??0);if(def.state)Object.assign(w,def.state);const initial={car:{...c},state:wheelState(w)},inputs=[],samples=[];let frame=0,fall=null;
 const ground=(x,y)=>{if(def.terrain==='kerb')return x>=def.kerb_at?(def.kerb_height??.12):0;return (def.grade??0)*x+(def.cross_grade??0)*y;};
 for(const phase of def.phases){let elapsed=0;while(elapsed<phase.seconds-1e-9){const dt=Math.min(phase.seconds-elapsed,def.dt??[1/60,.025,1/120][frame%3]),ctl={throttle:phase.throttle,steer:phase.steer??0,handbrake:!!phase.handbrake,cap:phase.cap??null},thrust=thrustOf.call(c,ctl,clamp,Math.cos(c.h),Math.sin(c.h)),condition=phase.condition??def.condition??{wet:0,snow:0,street_snow:0};
   const road=1-weatherLoss.call({driven:true},S,{value:condition.wet},{value:condition.snow},{value:condition.street_snow});
   const fx=Math.cos(c.h),fy=Math.sin(c.h),slope=def.terrain==='kerb'?0:(ground(c.x+fx*spec.L/2,c.y+fy*spec.L/2)-ground(c.x-fx*spec.L/2,c.y-fy*spec.L/2))/spec.L;
   const probes=[],height=def.terrain==='absent'?undefined:(x,y)=>{const z=ground(x,y);probes.push({x,y,z});return z;};
   inputs.push({x:c.x,y:c.y,dt,controls:ctl,thrust,road,slope,probes});fall=w.step(c,spec,S,ctl,thrust,road,slope,dt,height);frame++;elapsed+=dt;
   if(frame%15===0||elapsed>=phase.seconds-1e-9||fall)samples.push({frame,car:carState(c),braking:c.braking,pedaling:c.pedaling,state:wheelState(w),fall});
   if(fall)break;
   // External fixture pose input only. No claim to source Car.move/collisions:
   // record the next x/y explicitly; the Rust helper never integrates position.
   c.x+=c.vx*dt;c.y+=c.vy*dt;
  }if(fall)break;}
 cases.push({definition:def,initial,inputs,samples,fall,effective:{accel:S.accel,vmax:S.vmax,brake:S.brake??16,radius:S.radius??2.5,drag:S.drag??.6}});
}
const phases=[{seconds:5,throttle:1},{seconds:2,throttle:1,steer:.6},{seconds:2,throttle:.6,steer:-.4,cap:5},{seconds:1,throttle:0,handbrake:true},{seconds:2,throttle:-1},{seconds:2,throttle:-1,steer:.7},{seconds:2,throttle:1},{seconds:1,throttle:0}];
for(const kind of ['bike','moto'])for(const dt of [1/30,1/60,1/120,null])for(const tuning of tunings)for(const condition of [{wet:0,snow:0,street_snow:0},{wet:.9,snow:0,street_snow:0},{wet:.2,snow:.9,street_snow:.7}])run({name:'source ride',kind,dt,tuning,condition,terrain:'plane',grade:condition.snow?.08:0,cross_grade:.01,phases});
for(const kind of ['bike','moto']){
 const nose=C.TYPES[kind].L/2-.3;
 for(const [name,speed,h,kerb_height]of [['safe bump',4,0,.12],['fast kerb',kind==='bike'?8:12,0,.12],['high kerb',4,0,.4],['shallow kerb',6,Math.acos(.2),.12],['too tall for wheel helper',4,0,1.2]])run({name,kind,speed,h,kerb_height,kerb_at:Math.cos(h)*(nose+.5),terrain:'kerb',tuning:tunings[0],dt:1/60,phases:[{seconds:2,throttle:0}]});
 run({name:'wet sudden lean',kind,speed:kind==='bike'?8:20,terrain:'absent',tuning:tunings[0],state:{lean:.7},condition:{wet:1,snow:1,street_snow:1},dt:1/120,phases:[{seconds:2,throttle:-1,steer:1}]});
 run({name:'no height callbacks',kind,speed:5,terrain:'absent',tuning:tunings[0],dt:1/30,phases:[{seconds:1,throttle:1,steer:.4}]});
}
run({name:'bicycle downhill over bars',kind:'bike',speed:8,terrain:'plane',grade:-.22,tuning:tunings[0],dt:1/120,phases:[{seconds:2,throttle:-1}]});
Object.assign(D.DRIVE_TUNE,defaults);
const files=['src/twoWheel.ts','src/car.ts','src/driveTune.ts'];const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/two-wheel.json.gz',root),gzipSync(JSON.stringify({source:'actual TwoWheel.step/kerb and actual drivingSpec; AST-extracted original thrust/weather expressions; explicit external pose/terrain inputs, not a Car.move/boarding/native model implementation',hashes,profiles,cases}),{level:9}));
console.log(`Exported ${cases.length} source two-wheel traces /${cases.reduce((n,c)=>n+c.inputs.length,0)} steps; falls ${JSON.stringify(cases.reduce((m,c)=>(m[c.fall??'none']=(m[c.fall??'none']??0)+1,m),{}))}`);
