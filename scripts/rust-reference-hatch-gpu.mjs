// Actual CarPool motion statements, GLSL rollWheel and Three quaternion oracle.
// CPU-only; no browser/device/game scene.
import{registerHooks}from'node:module';
import{readFileSync,writeFileSync}from'node:fs';
import{gunzipSync,gzipSync}from'node:zlib';
import{createHash}from'node:crypto';
import ts from'typescript';
import*as THREE from'three';
registerHooks({load(url,context,next){if(!url.endsWith('.ts'))return next(url,context);let source=readFileSync(new URL(url),'utf8').replaceAll('import.meta.env','({})');if(url.endsWith('/car.ts'))source+='\nexport {streetWheelMaterial,passengerGlass};';return{format:'module',shortCircuit:true,source:ts.transpileModule(source,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText};}});
globalThis.location??={search:''};globalThis.self??=globalThis;globalThis.localStorage??={getItem:()=>null,setItem:()=>{}};
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/car.ts',root),'utf8');
const {streetWheelMaterial,passengerGlass}=await import('../src/car.ts');
const full=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/formed-hatch.json.gz',root)))),geometry=full.cases.find(c=>c.name==='complete');
const physicalStart=source.indexOf('const { front, rear, track } = axleFit;'),physicalEnd=source.indexOf('twist = clamp((fl - fr - rl + rr) / 4, -.12, .12);',physicalStart);
const phaseStart=source.indexOf('let travel = this.wheelTravel.get(c);'),phaseEnd=source.indexOf('roll.setXYZW(slot,',phaseStart),phaseStop=source.indexOf(';',phaseEnd)+1;
if(physicalStart<0||physicalEnd<0||phaseStart<0||phaseEnd<0)throw Error('source motion blocks moved');
const physicalBody=source.slice(physicalStart,physicalEnd+'twist = clamp((fl - fr - rl + rr) / 4, -.12, .12);'.length);
const phaseBody=source.slice(phaseStart,phaseStop);
const run=new Function('c','fit','physical','roll','WHEEL_LEVEL','WHEEL_SHIFT','clamp',`const axleFit=fit,suspension=null,k='hatch|formed|street-wheels',STREET_SEDAN='sedan|coachwork|street-wheels',slot=0;let twist=0;${physicalBody}\n${phaseBody}`);
const rollSource=source.match(/vec3 rollWheel\(vec3 p\) \{([\s\S]*?)\n\}/)?.[1];if(!rollSource)throw Error('source rollWheel moved');
const vec2=(x,y)=>({x,y}),vec3=(x,y,z)=>typeof x==='object'?vec3(x.x,x.y,y):{x,y,z,get xy(){return vec2(this.x,this.y)}};
const rollWheel=new Function('p','hinge','roll','vec2','vec3',rollSource.replaceAll(/\b(?:vec2|vec3|float) (?=\w+ =)/g,'let ').replaceAll('floor(','Math.floor(').replaceAll('sqrt(','Math.sqrt(').replaceAll('max(','Math.max('));
const fit={front:full.mounts[0],rear:full.mounts[8],track:2*Math.abs(full.mounts[2]),radius:full.mounts[1]};fit.wheelbase=fit.front-fit.rear;
const roots=[[0,0],[-13.123,4.705],[100000003.005,-200000003.005]],samples=[];
const bits=values=>values.map(value=>{const b=Buffer.alloc(8);b.writeDoubleLE(value);return b.readBigUInt64LE().toString(16).padStart(16,'0');});
for(const origin of roots){
 const context={springRotation:new THREE.Quaternion(),springEuler:new THREE.Euler(),wheelTravel:new WeakMap()},c={x:origin[0],y:origin[1],h:0,forwardSpeed:0,mode:'player',entryDriver:false};
 for(const [dx,dy,heading,steering,travel]of[[0,0,0,0,[0,0,0,0]],[.2,.05,.31,.28,[.03,-.01,.02,-.02]],[-.1,.2,-1.7,-.42,[-.06,.08,.12,-.05]],[.4,-.3,2.9,.55,[.2,-.2,-.2,.2]]]){
  Object.assign(c,{x:origin[0]+dx,y:origin[1]+dy,h:heading});
  const roll=new THREE.InstancedBufferAttribute(new Float32Array(4),4),level={value:new THREE.Vector4()},shift={value:new THREE.Vector4()};
  run.call(context,c,fit,{steer:steering,travel:i=>travel[i]},roll,level,shift,THREE.MathUtils.clamp);
  samples.push({origin,position:[c.x,c.y],heading,steering,travel,input_bits:{origin:bits(origin),position:bits([c.x,c.y]),heading:bits([heading]),steering:bits([steering]),travel:bits(travel)},roll:[...roll.array],level:[...Float32Array.from(level.value.toArray())],shift:[...Float32Array.from(shift.value.toArray())]});
 }
}
const selected=[0,1,2,3,6],header=Buffer.alloc(12);header.write('HGP1');header.writeUInt32LE(selected.length,4);header.writeUInt32LE(geometry.positions.length/3,8);const chunks=[header];
for(const id of selected){
 const sample=samples[id],row=Buffer.alloc(4);row.writeUInt32LE(id);chunks.push(row);
 const roll=Object.fromEntries(['x','y','z','w'].map((k,i)=>[k,sample.roll[i]])),q=new THREE.Quaternion(...sample.level),shift=new THREE.Vector3(...sample.shift.slice(0,3));
 const values=new Float32Array(geometry.positions.length*2);
 for(let i=0;i<geometry.positions.length/3;i++){
  const h=vec3(...geometry.hinges.slice(i*3,i*3+3));let p=new THREE.Vector3(...geometry.positions.slice(i*3,i*3+3)),n=new THREE.Vector3(...geometry.normals.slice(i*3,i*3+3));
  if(h.z<0){
   const axle=new THREE.Vector3(h.x,-h.z-(h.z<-1?2:0),h.y),m=p.clone().sub(axle),spun=rollWheel(vec3(...m.toArray()),h,roll,vec2,vec3),normal=rollWheel(vec3(...n.toArray()),h,roll,vec2,vec3);
   p.copy(axle).add(new THREE.Vector3(spun.x,spun.y,spun.z));p.y+=Math.sign(-h.x*h.y)*.0025*Math.floor((roll.z+1)*.5);n.set(normal.x,normal.y,normal.z);
   if(roll.w<0){p.sub(new THREE.Vector3(0,.44,0)).applyQuaternion(q).add(new THREE.Vector3(0,.44,0)).add(shift);n.applyQuaternion(q);}
  }
  values.set([...p.toArray(),...n.toArray()],i*6);
 }chunks.push(Buffer.from(values.buffer));
}
const material=m=>({type:m.type,side:m.side,transparent:m.transparent,opacity:m.opacity,depth_write:m.depthWrite,depth_test:m.depthTest,depth_func:m.depthFunc,single_pass:m.forceSinglePass,specular:m.specular.toArray(),shininess:m.shininess});
const hash=b=>createHash('sha256').update(b).digest('hex');
writeFileSync(new URL('rust/tests/fixtures/hatch-gpu.json',root),JSON.stringify({source_hash:hash(Buffer.from(source)),mounts:full.mounts,samples,selected,materials:{opaque:material(streetWheelMaterial),glazing:material(passengerGlass)},paint:['#a03f3f','#123456','#ffffff'].map(hex=>({hex,linear:new THREE.Color(hex).toArray()})),qualification:'actual CarPool source statements and GLSL rollWheel; Three applyQuaternion matches source wheelLevel formula; no dents/wheelBend/worldlight/GPU execution'},null,2)+'\n');
writeFileSync(new URL('rust/tests/fixtures/hatch-gpu-vertices.bin.gz',root),gzipSync(Buffer.concat(chunks)));
console.log(`Exported ${samples.length} source motion packets, ${selected.length} complete vertex poses and source material properties`);
