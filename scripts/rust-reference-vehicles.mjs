// Actual source Car.setVariant/drivingSpec + prepared GLB wheel/door metadata,
// and PhysicalHandling traces. This catalog does not qualify native rendering.
import './offline-city.mjs';
import {loadModels,carModule as C,three} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const {PhysicalHandling}=await import('../src/physicalHandling.ts'),{drivingSpec}=await import('../src/driveTune.ts');
const root=new URL('../',import.meta.url);await loadModels();
const asset=readFileSync(new URL('public/e0af0444/cars.glb',root)),assetJson=JSON.parse(asset.subarray(20,20+asset.readUInt32LE(12)));
const source=readFileSync(new URL('src/car.ts',root),'utf8'),ast=ts.createSourceFile('car.ts',source,ts.ScriptTarget.Latest,true);let weather,physicalGate;
function visit(n){if(ts.isVariableDeclaration(n)&&n.name.getText(ast)==='weatherLoss')weather=n.initializer.getText(ast);if(ts.isVariableDeclaration(n)&&n.name.getText(ast)==='physical'&&n.initializer.getText(ast).includes("handling === 'physical'"))physicalGate=n.initializer.getText(ast);ts.forEachChild(n,visit);}visit(ast);
if(!weather)throw Error('source weatherLoss moved');
const weatherLoss=new Function('S','WET','SNOW','STREET_SNOW','return '+weather);
if(!physicalGate)throw Error('source Physical admission moved');const physicalEligible=new Function('handling','S','return '+physicalGate);
const source_admission=Object.entries(C.TYPES).map(([kind,s])=>({kind,physical:physicalEligible.call({mode:'player'},'physical',s),two:s.two??null,heavy:!!s.heavy,cabin:s.cabin??null,variants:(C.VARIANTS[kind]??[]).length}));
const classes=['hatch','sedan','suv','van','coupe','estate','mini','mpv','smallvan','classic','taxi','pickup','police'],pool=new C.CarPool(new three.Scene());
// Axle/door factory preparation only: do not fetch finish textures or claim GPU
// readiness. Metadata and actual PhysicalHandling still come from source/assets.
const deferred_textures=[];three.TextureLoader.prototype.load=function(url){deferred_textures.push(url);return new three.Texture();};
pool.prepare(classes.map(type=>({type})));
const profiles=[],cases=[],door_points=[],weather_queries=[];
for(const type of classes)for(const style of type==='police'?['default','police_city']:['default'])for(const variant of [null,...(C.VARIANTS[type]??[])]){
 const c=new C.Car(type,()=>style==='police_city'?.9:.5);
 if(variant)c.setVariant(`${variant.make}|${variant.model}|${variant.engine}`);else{c.spec=C.TYPES[type];c.variant=undefined;}
 const s=drivingSpec(c.spec),axles=C.axlesOf(c);
 if(!physicalEligible.call({mode:'player'},'physical',c.spec))throw Error('source does not select Physical: '+type);
 const mounts=assetJson.nodes.find(n=>n.name===c.key)?.extras?.wheelMounts;
 if(!Array.isArray(mounts)||mounts.length!==16||!mounts.every(Number.isFinite))throw Error('unready authored wheel mounts: '+type);
 if(axles.front!==mounts[0]||axles.rear!==mounts[8]||axles.track!==2*Math.abs(mounts[2])||axles.radius!==mounts[1])throw Error('prepared source axle metadata differs: '+type);
 const spec={height:s.H,mass:s.mass,accel:s.accel,vmax:s.vmax,grip:s.grip,drive:s.drive??'fwd',brake:s.brake??16,radius:s.radius??3.8,response:s.response??9,drag:s.drag??.6,reverse:s.reverse??.3,weather:s.weather??1,cabin:s.cabin};
 const p={class:type,body_style:style,variant:variant?{id:variant.id,name:`${variant.make}|${variant.model}|${variant.engine}`}:null,spec,axles,toughness:c.spec.tough??3,geometry:{length:s.L,width:s.W,doors:c.doors}};profiles.push(p);
 door_points.push(c.doors.map(d=>({seat:c.seat(d),beside:c.beside(d)})));
 for(const condition of [{wet:1,snow:1,street_snow:1,driven:false},{wet:.5,snow:1,street_snow:0,driven:true}]){
  c.mode=condition.driven?'player':'loose';
  weather_queries.push({profile:profiles.length-1,condition,road:1-weatherLoss.call(c,s,{value:condition.wet},{value:condition.snow},{value:condition.street_snow})});
 }
 if(process.argv.includes('--catalog-only'))continue;
 for(const condition of [{wet:0,snow:0,street_snow:0,driven:true},{wet:.8,snow:0,street_snow:0,driven:true},{wet:.2,snow:.9,street_snow:.7,driven:true}]){
  const body={x:0,y:0,h:0,vx:0,vy:0,w:0,braking:false,skidFront:0,skidBack:0},slope=condition.snow?0.035:0;
  const ground=(x,y)=>slope*x+.01*y,ph=new PhysicalHandling(body,s,axles,ground);
  c.mode=condition.driven?'player':'loose';
  const actualRoad=1-weatherLoss.call(c,s,{value:condition.wet},{value:condition.snow},{value:condition.street_snow});
  const inputs=[],samples=[];let frame=0;
  const phases=[{seconds:.3,throttle:0,steer:0,handbrake:true},{seconds:2,throttle:1,steer:0},{seconds:1,throttle:.6,steer:.4},{seconds:1,throttle:1,steer:-.3,cap:5},{seconds:1.5,throttle:-1,steer:0},{seconds:1,throttle:-1,steer:-.3},{seconds:.5,throttle:1,steer:0,cap:-1},{seconds:.5,throttle:0,steer:.8,handbrake:true}];
  for(const phase of phases){let elapsed=0;while(elapsed<phase.seconds-1e-9){const dt=Math.min(phase.seconds-elapsed,[1/60,.025,1/120][frame%3]),ctl={throttle:phase.throttle,steer:phase.steer,handbrake:!!phase.handbrake,cap:phase.cap??null};
   inputs.push({dt,...ctl});const landing=ph.advance(body,s,ctl,actualRoad,dt,ground);body.x+=body.vx*dt;body.y+=body.vy*dt;elapsed+=dt;frame++;
   if(frame%15===0||elapsed>=phase.seconds-1e-9)samples.push({frame,state:[body.x,body.y,body.h,body.vx,body.vy,body.w,...ph.origin,...ph.axes,ph.steer,...[0,1,2,3].map(i=>ph.travel(i)),body.skidFront,body.skidBack],braking:body.braking,landing:landing?.speed??0});
  }}
  cases.push({profile:profiles.length-1,condition,road:actualRoad,slope,inputs,samples});
 }
}
const rustNumber=n=>{if(!Number.isFinite(n))throw Error('nonfinite source profile');const s=String(n);return /[.eE]/.test(s)?s:s+'.';};
const specCode=s=>`PhysicalSpec{${Object.entries(s).map(([k,v])=>k+':'+(k==='drive'?`Drive::${v[0].toUpperCase()+v.slice(1)}`:Array.isArray(v)?'Some(['+v.map(rustNumber).join(',')+'])':rustNumber(v))).join(',')}}`;
const records=profiles.map(p=>`Record{class:FourWheelClass::${p.class[0].toUpperCase()+p.class.slice(1)},body_style:BodyStyle::${p.body_style==='police_city'?'PoliceCity':'Default'},variant:${p.variant?`Some((${JSON.stringify(p.variant.id)},${JSON.stringify(p.variant.name)}))`:'None'},spec:${specCode(p.spec)},toughness:${rustNumber(p.toughness)},axles:Axles{${Object.entries(p.axles).map(([k,v])=>`${k}:${rustNumber(v)}`).join(',')}},length:${rustNumber(p.geometry.length)},width:${rustNumber(p.geometry.width)},doors:&[${p.geometry.doors.map(d=>`Door{${Object.entries(d).map(([k,v])=>`${k}:${k==='n'?v:typeof v==='boolean'?v:rustNumber(v)}`).join(',')}}`).join(',')}]}`);
writeFileSync(new URL('rust/crates/sop-core/src/vehicle_profiles.rs',root),'// Generated by scripts/rust-reference-vehicles.mjs from actual source/assets.\nconst CATALOG:&[Record]=&[\n'+records.join(',\n')+'\n];\n');
if(process.argv.includes('--catalog-only')){writeFileSync(new URL('rust/tests/fixtures/vehicles-e0af0444.json',root),JSON.stringify({source_admission,profiles,door_points,weather_queries}));console.log('Generated',records.length,'records');process.exit(0);}
const inputs=cases[0].inputs,canonical=JSON.stringify(inputs);
for(const c of cases){if(JSON.stringify(c.inputs)!==canonical)throw Error('trace inputs differ');delete c.inputs;}
const files=['src/car.ts','src/physicalHandling.ts','src/driveTune.ts','public/e0af0444/cars.glb'];
const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/vehicles.json',root),JSON.stringify({source:'actual prepared Car axle/door geometry, setVariant/drivingSpec, PhysicalHandling.advance/travel; AST-extracted source admission/weather expressions; CPU factory preparation defers finish textures; no native model/spawn qualification; no rims/dents',hashes,source_admission,deferred_textures,profiles,door_points,weather_queries,inputs,cases}));
console.log(`Exported ${profiles.length} profiles, ${cases.length} physical traces /${cases.length*inputs.length} steps`);
