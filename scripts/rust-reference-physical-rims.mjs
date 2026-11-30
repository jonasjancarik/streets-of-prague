// Actual PhysicalHandling rim kernel. Analytic fixture inputs certify no streamed
// rimAt producer. Every ordered query contributes to count/tag hash/moments;
// A bounded binary tape keeps every query/return for separately labeled replay.
import './offline-city.mjs';
import {loadModels,carModule as C,three} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
const root=new URL('../',import.meta.url);await loadModels();three.TextureLoader.prototype.load=function(){return new three.Texture();};
const classes=['hatch','sedan','suv','van','coupe','estate','taxi','pickup','police'];new C.CarPool(new three.Scene()).prepare(classes.map(type=>({type})));
const {PhysicalHandling}=await import('../src/physicalHandling.ts'),{drivingSpec}=await import('../src/driveTune.ts');
const normalized=r=>r===null?{kind:'clear'}:r==='air'?{kind:'air'}:{kind:'wall',...r};
const cases=[],tape=Buffer.allocUnsafe(64*1024*1024);let tapeAt=0;
for(const kind of classes)for(const scene of ['absent','clear','air','wall','top'])for(const dt of [1/30,1/60,1/120]){
 const c=new C.Car(kind,()=>.5,scene==='top'?2.5:0,0,scene==='top'?Math.PI/2:.37);c.spec=C.TYPES[kind];c.variant=null;const speed=scene==='wall'?12:scene==='top'?2:0;c.vx=Math.cos(c.h)*speed;c.vy=Math.sin(c.h)*speed;let frame=0,count,hash,sx,sy,wx,wy,weight,probes;
 const height_values=[],rim_values=[],heights=new Map(),rimValues=new Map();
 const reset=()=>{count=0;hash=2166136261;sx=sy=wx=wy=weight=0;probes=[];};reset();
 const record=(type,x,y,data)=>{count++;const values=type==='height'?height_values:rim_values,indices=type==='height'?heights:rimValues,key=JSON.stringify(data);let index=indices.get(key);if(index===undefined){index=values.length;if(index>=256)throw Error('rim dictionary cap');indices.set(key,index);values.push(data);}if(tapeAt+18>tape.length)throw Error('rim query tape cap');tape[tapeAt]=type==='height'?0:1;tape[tapeAt+1]=index;tape.writeDoubleLE(x,tapeAt+2);tape.writeDoubleLE(y,tapeAt+10);tapeAt+=18;const w=1+count%17;sx+=x;sy+=y;wx+=x*w;wy+=y*w;weight+=w;const tag=type==='height'?0:data.kind==='clear'?1:data.kind==='air'?2:3;hash=(Math.imul(hash,16777619)^tag)>>>0;if(frame===0||(frame===9&&kind==='van'&&scene==='top')||count%19===0)probes.push({i:count,type,x,y,...(type==='height'?{height:data}:{rim:data})});};
 const ground=(x,y)=>{const z=scene==='top'&&frame<4?2:0;record('height',x,y,z);return z;};
 const rims=(x,y)=>{let r=null;if(scene==='air')r='air';if(scene==='wall'||scene==='top')r=x>=3&&x<3.65?{top:scene==='top'?3:1,foot:scene==='top'?.8:-1.2,nx:-1,ny:0}:x>=3.65?'air':null;record('rim',x,y,normalized(r));return r;};
 const start=[c.x,c.y,c.h,c.vx,c.vy,c.w],initial_query_start=tapeAt;const S=drivingSpec(c.spec),ph=new PhysicalHandling(c,S,C.axlesOf(c),ground),initial=[c.x,c.y,c.h,c.vx,c.vy,c.w],initial_query_count=(tapeAt-initial_query_start)/18,frames=[];
 for(frame=0;frame<24;frame++){reset();const query_start=tapeAt,ctl={throttle:scene==='wall'?0:.5,steer:scene==='top'?0:.2,handbrake:false};const landing=ph.advance(c,S,ctl,1,dt,ground,scene==='absent'?undefined:rims);c.x+=c.vx*dt;c.y+=c.vy*dt;
  const summary=[count,hash,sx/count,sy/count,wx/weight,wy/weight],query_probes=probes;const positions=[[-2,-2],[0,0],[2,2],[c.x,c.y],[3,0]];const low=positions.map(([x,y])=>{const z=ph.lowAt(x,y);return Number.isFinite(z)?z:null;});const clearance=ph.clearance(()=>scene==='top'&&frame<4?2:0);
  frames.push({controls:ctl,landing,query_start,query_count:count,query_summary:summary,query_probes,state:[c.x,c.y,c.h,c.vx,c.vy,c.w,...ph.origin,...ph.axes,ph.steer,...[0,1,2,3].map(i=>ph.travel(i)),c.skidFront,c.skidBack],braking:c.braking,positions,low,clearance});
 }cases.push({kind,scene,dt,start,initial,initial_query_start,initial_query_count,height_values,rim_values,frames});
}
const hashes=Object.fromEntries(['src/physicalHandling.ts','src/car.ts','src/driveTune.ts','public/cars.glb'].map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
// Lossless byte planes improve gzip without changing a single source double.
const records=tapeAt/18,queryBytes=Buffer.allocUnsafe(tapeAt);for(let i=0;i<records;i++)for(let j=0;j<18;j++)queryBytes[j*records+i]=tape[i*18+j];
writeFileSync(new URL('rust/tests/fixtures/physical-rim-queries.bin.gz',root),gzipSync(queryBytes,{level:9}));
writeFileSync(new URL('rust/tests/fixtures/physical-rims.json.gz',root),gzipSync(JSON.stringify({source:'actual PhysicalHandling.advance rim near/around/parapet/on-top/lowAt/clearance; analytic fixture inputs and separately labeled complete source-return replay, no streamed rimAt/native producer qualification',hashes,queries:{bytes:tapeAt,record_bytes:18,encoding:'18 byte planes of little-endian records; metadata offsets address reconstructed records',sha256:createHash('sha256').update(queryBytes).digest('hex')},cases}),{level:9}));
console.log(`Exported ${cases.length} actual Physical rim traces/${cases.reduce((n,c)=>n+c.frames.length,0)} steps/${cases.reduce((n,c)=>n+c.frames.reduce((a,f)=>a+f.query_summary[0],0),0)} ordered queries/${cases.reduce((n,c)=>n+c.frames.reduce((a,f)=>a+f.query_probes.length,0),0)} coordinate probes`);
