// Actual complete source skyAt/fbm2/hash12 callbacks, explicit sampled values.
// No browser game, graphics context, GPU, native scene or timing measurement.
import * as THREE from 'three';import ts from'typescript';
import {pathToFileURL} from 'node:url';import {resolve} from 'node:path';
import{readFileSync,writeFileSync}from'node:fs';import{gzipSync,gunzipSync}from'node:zlib';import{createHash}from'node:crypto';
const root=new URL('../',import.meta.url),three=new URL('../',import.meta.resolve('three')),hash=b=>createHash('sha256').update(b).digest('hex'),hashes={};
function source(path,engine=false){const b=readFileSync(new URL(engine?'src/'+path:path,engine?three:root));hashes[(engine?'three/src/':'')+path]=hash(b);return ts.createSourceFile(path,b.toString(),ts.ScriptTarget.Latest,true);}
function expression(file,name){for(const s of file.statements)if(ts.isVariableStatement(s))for(const d of s.declarationList.declarations)if(d.name.getText(file)===name)return d.initializer.getText(file);throw Error('source declaration moved '+name);}
const domeFile=source('src/webgpu/dome.ts'),commonFile=source('src/webgpu/common.ts'),domeExpression=expression(domeFile,'skyAt'),commonExpressions=Object.fromEntries(['vnoise','fbm2','hash12'].map(n=>[n,expression(commonFile,n)]));
let instrumented=domeExpression;let skyStage=0;
function instrument(n){
 if(ts.isExpressionStatement(n)&&/^sky\.(assign|addAssign)/.test(n.getText(domeFile))){const text=n.getText(domeFile);instrumented=instrumented.replace(text,text+`\ntrace_stage(${skyStage++},sky);`);}
 if(ts.isReturnStatement(n)&&n.expression?.getText(domeFile).startsWith('vec4(mix(uHorizon')){const names='d,mu,sunward,band,deckNoise,deck,deckShade,deckColor,distanceHaze,coverFair,lit,fair,cloud,cover,seed,star';instrumented=instrumented.replace(n.getText(domeFile),'return trace_final('+n.expression.getText(domeFile)+',{'+names+'});');}
 n.forEachChild(instrument);
}instrument(domeFile);if(skyStage!==6)throw Error('source sky mutation boundary moved');
const compile=(text,g)=>new Function(...Object.keys(g),ts.transpileModule('const result=('+text+');',{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText+'return result;')(...Object.values(g));
// f32 mode rounds each scalar operation explicitly, not JS's whole expressions.
// GPU contraction/builtin precision is a separate qualification.
function numeric(round=x=>x){
 class N{
  constructor(v){this.v=(Array.isArray(v)?v:[v]).map(round);}
  zip(b,f){b=as(b).v;return new N(Array.from({length:Math.max(this.v.length,b.length)},(_,i)=>f(this.v[i%this.v.length],b[i%b.length])));}
  add(b){return this.zip(b,(a,b)=>a+b);}sub(b){return this.zip(b,(a,b)=>a-b);}mul(b){return this.zip(b,(a,b)=>a*b);}div(b){return this.zip(b,(a,b)=>a/b);}
  mod(b){return this.zip(b,(a,b)=>round(a-round(b*Math.floor(round(a/b)))));}
  toVar(){return new N([...this.v]);}assign(b){this.v=as(b).v;return this;}addAssign(b){return this.assign(this.add(b));}
  greaterThan(b){return this.zip(b,(a,b)=>a>b?1:0);}and(b){return this.zip(b,(a,b)=>a&&b?1:0);}
 }
 for(const [name,indices]of Object.entries({x:[0],y:[1],z:[2],w:[3],r:[0],g:[1],xy:[0,1],xz:[0,2],xyz:[0,1,2],yzx:[1,2,0],ba:[2,3]}))Object.defineProperty(N.prototype,name,{get(){return new N(indices.map(i=>this.v[i]));}});
 const as=x=>x instanceof N?x:new N(x),vector=(n,a)=>{let v=a.flatMap(x=>as(x).v);if(v.length===1)v=Array(n).fill(v[0]);if(v.length!==n)throw Error('vector dimensions');return as(v);},vec2=(...a)=>vector(2,a),vec3=(...a)=>vector(3,a),vec4=(...a)=>vector(4,a);
 const dot=(a,b)=>as(as(a).mul(b).v.reduce((a,b)=>round(a+b),0)),length=x=>as(Math.sqrt(dot(x,x).v[0])),normalize=x=>as(x).div(length(x)),floor=x=>as(x).zip(0,Math.floor),fract=x=>as(x).sub(floor(x));
 const min=(a,b)=>as(a).zip(b,Math.min),max=(a,b)=>as(a).zip(b,Math.max),clamp=(x,a,b)=>min(max(x,a),b),mix=(a,b,t)=>as(a).mul(as(1).sub(t)).add(as(b).mul(t)),smoothstep=(a,b,x)=>{const t=clamp(as(x).sub(a).div(as(b).sub(a)),0,1);return t.mul(t).mul(as(3).sub(t.mul(2)));};
 const If=(condition,fn)=>{const take=as(condition).v[0]!==0;if(take)fn();return{Else:fn=>{if(!take)fn();}};};
 return{as,round,float:as,vec2,vec3,vec4,normalize,dot,mix,max,min,clamp,atan:(a,b)=>as(a).zip(b,Math.atan2),mod:(a,b)=>as(a).mod(b),pow:(a,b)=>as(a).zip(b,(a,b)=>a**b),smoothstep,floor,fract,length,step:(edge,x)=>as(x).zip(edge,(x,e)=>x>=e?1:0),If,Fn:f=>f};
}
const atmosphere=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/atmosphere.json.gz',root)))),clouds=await import('../src/clouds.ts');source('src/clouds.ts');
function execute(frame,ray,samples,f32=false,seedOverride){
 const g=numeric(f32?Math.fround:x=>x),as=g.as,noise_uv=[],bank_uv=[],cloud_uv=[],stages=[];let noiseIndex=0,bankIndex=0,cloudIndex=0,seed,locals;
 g.trace_stage=(i,value)=>{stages[i]=[...value.v];};g.trace_final=(rgba,values)=>{locals=Object.fromEntries(Object.entries(values).map(([k,v])=>[k,[...v.v]]));return rgba;};
 g.noise={sample:uv=>{noise_uv.push(uv.v);return{level:()=>({r:as(samples.deck_noise[noiseIndex++])})};}};
 g.vnoise=compile(commonExpressions.vnoise,g);g.fbm2=compile(commonExpressions.fbm2,g);const hash=compile(commonExpressions.hash12,g);g.hash12=p=>{seed=hash(p).v[0];return as(seedOverride??seed);};
 const u=frame.output.dome;Object.assign(g,{CLOUD_SPAN:2400,BANK:{azimuths:12,elevations:7,size:224,border:3,shadowHeight:1100},LAYER:1100,bankReady:as(samples.bank_ready?1:0),uCloud:as(frame.cloud),uZenith:as(u.zenith),uHorizon:as(u.horizon),uLit:as(u.cloudLit),uBase:as(u.cloudBase),uDisc:as(u.disc),uGlow:as(u.glow),uDusk:as(u.dusk),uSun:as(u.sun),uShade:as(u.shade),uAir:as(u.air)});
 g.bank={sample:uv=>{bank_uv.push(uv.v);return{level:()=>as(samples.bank[bankIndex++])};}};
 g.map={sample:uv=>{cloud_uv.push(uv.v);const ready=samples.bank_ready;return{level:()=>({r:as(samples.cloud[ready?cloudIndex++:2])})};}};
 const rgba=compile(instrumented,g)(as(ray.direction),as(ray.over)).v;
 return{rgba,noise_uv,bank_uv,cloud_uv,seed,stages,locals};
}
export { execute as sourceSky };
export const skyOracleHashes=hashes;
export function sourceHash(p,f32=true){const g=numeric(f32?Math.fround:x=>x);return compile(commonExpressions.hash12,g)(g.as(p)).v[0];}
if(process.argv[1] && pathToFileURL(resolve(process.argv[1])).href===import.meta.url){
const bank=[[.12,.08,.4,.6],[.89,.52,.73,.31],[.4,.33,.51,.59],[.67,.29,.49,.42]],patterns=[{deck_noise:[.05,.12,.22,.34],bank,cloud:[.74,.28,.71]},{deck_noise:[.95,.82,.76,.88],bank:bank.map(a=>a.map(x=>1-x)),cloud:[.25,.91,.82]}],cases=[];
let random=0x44bb1122;const next=()=>{random=(Math.imul(random,1664525)+1013904223)>>>0;return random/4294967296;};
const rays=[];for(const y of[-.6,-.021,-.02,-.019,-.001,0,.009,.01,.019,.02,.021,.025,.04,.10,.20,.32,.68,.999])for(const az of[-2.1,.42]){const r=Math.sqrt(1-y*y);rays.push({direction:[Math.cos(az)*r,y,Math.sin(az)*r],over:[83.7,-133.9]});}
// Add actually visible source stars, not merely seed-threshold samples.
const ng=numeric(),actualHash=compile(commonExpressions.hash12,ng),starDirections=[];
for(let k=0;k<20000&&starDirections.length<12;k++){const d=new THREE.Vector3(next()*2-1,.15+next()*.8,next()*2-1).normalize().toArray(),cell=d.map(x=>x*190),id=cell.map(Math.floor),dist=Math.hypot(...cell.map(x=>x-Math.floor(x)-.5)),seed=actualHash(ng.vec2(id[0]+id[2]*57.3,id[1]+id[2]*13.7)).v[0];if(seed>.972&&dist<.23){rays.push({direction:d,over:[-2048.125,4096.75]});starDirections.push({d,seed,dist});}}
for(let index=0;index<atmosphere.cases.length;index+=73){const source=atmosphere.cases[index];clouds.updateClouds(source.input.real_seconds,0);const frame={...source,cloud:clouds.CLOUD.value.toArray()};
 const localRays=[...rays];const sun=source.output.dome.sun;localRays.push({direction:sun.slice(0,3),over:[0,0]},{direction:[sun[0]*.99,sun[1],sun[2]*1.01],over:[1247.25,-612.5]});
 for(let r=0;r<localRays.length;r++)for(const bank_ready of[false,true]){const samples={...patterns[(index+r)%patterns.length],bank_ready},ray=localRays[r],output=execute(frame,ray,samples),f32=execute(frame,ray,samples,true);cases.push({frame,ray,samples,output,f32});}
}
const hashCases=[];let classificationDifferences=0;
for(let k=0;k<4096;k++){const d=new THREE.Vector3(next()*2-1,next()*2-1,next()*2-1).normalize().toArray(),p=[Math.floor(d[0]*190)+Math.floor(d[2]*190)*57.3,Math.floor(d[1]*190)+Math.floor(d[2]*190)*13.7],g=numeric(Math.fround),f32=compile(commonExpressions.hash12,g)(g.as(p)).v[0],f64=actualHash(ng.as(p)).v[0];if((f32>=.972)!==(f64>=.972))classificationDifferences++;hashCases.push({p,f32,f64});}
const cameras=[];source('renderers/common/Background.js',true);source('nodes/accessors/Position.js',true);source('geometries/SphereGeometry.js',true);
for(const path of['scenes/Scene.js','cameras/PerspectiveCamera.js','core/Raycaster.js','math/Matrix4.js','math/Vector3.js','math/Ray.js','objects/Mesh.js'])source(path,true);
const sphere=new THREE.Mesh(new THREE.SphereGeometry(1,32,32),new THREE.MeshBasicMaterial({side:THREE.BackSide}));sphere.updateMatrixWorld();
for(const extent of[[640,360],[1377,911],[301,777]])for(const pose of[{eye:[12,2,-7],target:[15,2.3,-11],roll:.37,fov:55},{eye:[12475.3,1.75,-19345.7],target:[12473,2.1,-19343],roll:-.61,fov:72}])for(const offaxis of[false,true]){
 const camera=new THREE.PerspectiveCamera(pose.fov,extent[0]/extent[1],.055,6000);camera.coordinateSystem=THREE.WebGPUCoordinateSystem;camera.position.fromArray(pose.eye);camera.lookAt(new THREE.Vector3(...pose.target));camera.rotateZ(pose.roll);if(offaxis)camera.setViewOffset(extent[0]*2,extent[1]*2,extent[0]*.31,extent[1]*.27,...extent);camera.updateProjectionMatrix();camera.updateMatrixWorld();
 for(const sample of[[.5,.5],[extent[0]/2,extent[1]/2],[extent[0]-.5,extent[1]-.5],[extent[0]*.17,extent[1]*.73]]){const ndc=new THREE.Vector2(sample[0]/extent[0]*2-1,1-sample[1]/extent[1]*2),raycaster=new THREE.Raycaster();raycaster.setFromCamera(ndc,camera);const ray=raycaster.ray.direction.clone(),unitRay=new THREE.Raycaster(new THREE.Vector3(),ray),hit=unitRay.intersectObject(sphere)[0];if(!hit)throw Error('source background sphere missing ray');const p=sphere.geometry.attributes.position,b=hit.barycoord,face=hit.face,interpolated=new THREE.Vector3();for(const [i,w]of[[face.a,b.x],[face.b,b.y],[face.c,b.z]])interpolated.addScaledVector(new THREE.Vector3().fromBufferAttribute(p,i).normalize(),w);interpolated.normalize();
 cameras.push({extent,sample,inverse_projection:camera.projectionMatrixInverse.toArray(),camera_world:camera.matrixWorld.toArray(),direction:ray.toArray(),over:[camera.position.x,camera.position.z],sphere_direction:interpolated.toArray(),face:[face.a,face.b,face.c],barycentric:b.toArray(),offaxis});}
}
writeFileSync(new URL('rust/tests/fixtures/sky-composition.json.gz',root),gzipSync(JSON.stringify({three:THREE.REVISION,node:process.versions.node,v8:process.versions.v8,source_hashes:hashes,cases,hash_cases:hashCases,classification_differences:classificationDifferences,stars:starDirections,cameras,qualification:'Actual entire skyAt plus actual common.ts vnoise/fbm2/hash12 callbacks via numeric TSL adapter, explicit texture samples, actual previously Chrome-qualified Sky.update frames. Separate f64 and operation-rounded f32 records, not GPU precision equivalence. Actual Three perspective/WebGPU matrices, Raycaster and 32x32 Background sphere normalized vertex interpolation. No GPU/resource/native scene/performance or atlas decode admission.'})));
console.log(JSON.stringify({cases:cases.length,hash_cases:hashCases.length,classificationDifferences,visibleStars:starDirections.length,cameras:cameras.length}));

}
