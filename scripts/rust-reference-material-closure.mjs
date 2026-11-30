// Actual Three187 methods/callbacks evaluated on CPU numeric nodes; never a GPU.
import * as THREE from 'three';
import ts from 'typescript';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
const root=new URL('../',import.meta.url),three=new URL('../',import.meta.resolve('three')),hash=b=>createHash('sha256').update(b).digest('hex'),sourceHashes={},sourceCache=new Map();
function source(path){if(sourceCache.has(path))return sourceCache.get(path);const b=readFileSync(new URL('src/'+path,three));sourceHashes[path]=hash(b);const f=ts.createSourceFile(path,b.toString(),ts.ScriptTarget.Latest,true);sourceCache.set(path,f);return f;}
function declaration(path,name){const f=source(path);for(const s of f.statements)if(ts.isVariableStatement(s))for(const d of s.declarationList.declarations)if(d.name.getText(f)===name)return{f,d};throw Error('source declaration moved '+name);}
function callback(path,name){const{f,d}=declaration(path,name);let out;function find(n){if(ts.isArrowFunction(n)&&!out){out=n;return;}n.forEachChild(find);}find(d.initializer);if(!out)throw Error('source callback moved '+name);return out.getText(f);}
function method(path,name){const f=source(path);for(const s of f.statements)if(ts.isClassDeclaration(s)){const m=s.members.find(m=>m.name?.getText(f)===name);if(m)return{f,m};}throw Error('source method moved '+name);}
const build=(text,g)=>new Function(...Object.keys(g),'return ('+text+');')(...Object.values(g));
class N {
 constructor(v){this.v=Array.isArray(v)?v:[v];}
 map(f){return new N(this.v.map(f));}zip(b,f){b=as(b).v;return new N(Array.from({length:Math.max(this.v.length,b.length)},(_,i)=>f(this.v[i%this.v.length],b[i%b.length])));}
 add(x){return this.zip(x,(a,b)=>a+b);}sub(x){return this.zip(x,(a,b)=>a-b);}mul(...x){return x.reduce((a,b)=>a.zip(b,(a,b)=>a*b),this);}div(x){return this.zip(x,(a,b)=>a/b);}max(x){return this.zip(x,Math.max);}min(x){return this.zip(x,Math.min);}pow2(){return this.mul(this);}sqrt(){return this.map(Math.sqrt);}reciprocal(){return this.map(x=>1/x);}exp2(){return this.map(x=>2**x);}pow(x){return this.zip(x,(a,b)=>a**b);}oneMinus(){return this.map(x=>1-x);}negate(){return this.map(x=>-x);}clamp(a=0,b=1){return this.max(a).min(b);}normalize(){return this.div(Math.hypot(...this.v));}dot(x){return new N(this.mul(x).v.reduce((a,b)=>a+b,0));}
 toConst(){return new N([...this.v]);}toVar(){return new N([...this.v]);}assign(x){this.v=[...as(x).v];return this;}addAssign(x){return this.assign(this.add(x));}mulAssign(x){return this.assign(this.mul(x));}
 get x(){return new N(this.v[0]);}get y(){return new N(this.v[1]);}get rgb(){return new N(this.v.slice(0,3));}get rg(){return new N(this.v.slice(0,2));}
}
const as=x=>x instanceof N?x:new N(x),vec=(...args)=>new N(args.flatMap(x=>as(x).v)),vec3=(...args)=>{if(args.length===0)return new N([0,0,0]);const n=vec(...args);return n.v.length===1?new N(Array(3).fill(n.v[0])):n;},mix=(a,b,t)=>as(a).mul(as(t).oneMinus()).add(as(b).mul(t));
const{f:df,d:dd}=declaration('nodes/functions/BSDF/DFGLUT.js','DATA'),data=new Function('return '+dd.initializer.getText(df))(),dfgBytes=Buffer.alloc(data.length*2);data.forEach((n,i)=>dfgBytes.writeUInt16LE(n,i*2));
let lutState;
function sample(lut,uv){
 lutState={width:lut.image.width,height:lut.image.height,format:lut.format,type:lut.type,min:lut.minFilter,mag:lut.magFilter,wrap_s:lut.wrapS,wrap_t:lut.wrapT,mips:lut.generateMipmaps,flip_y:lut.flipY};
 const [u,v]=uv.v,x=u*16-.5,y=v*16-.5,ix=Math.floor(x),iy=Math.floor(y),fx=x-ix,fy=y-iy,clamp=n=>Math.max(0,Math.min(15,n));
 const at=(x,y,c)=>THREE.DataUtils.fromHalfFloat(lut.image.data[(clamp(y)*16+clamp(x))*2+c]);
 return new N([0,1].map(c=>(at(ix,iy,c)*(1-fx)+at(ix+1,iy,c)*fx)*(1-fy)+(at(ix,iy+1,c)*(1-fx)+at(ix+1,iy+1,c)*fx)*fy));
}
const dfg=new Function('DATA','DataTexture','LinearFilter','ClampToEdgeWrapping','RGFormat','HalfFloatType','vec2','texture','let lut=null;return ('+callback('nodes/functions/BSDF/DFGLUT.js','DFGLUT')+');')(data,THREE.DataTexture,THREE.LinearFilter,THREE.ClampToEdgeWrapping,THREE.RGFormat,THREE.HalfFloatType,vec,sample);
const schlick=build(callback('nodes/functions/BSDF/F_Schlick.js','F_Schlick'),{}),visibility=build(callback('nodes/functions/BSDF/V_GGX_SmithCorrelated.js','V_GGX_SmithCorrelated'),{div:(a,b)=>as(a).div(b),EPSILON:as(1e-6)}),distribution=build(callback('nodes/functions/BSDF/D_GGX.js','D_GGX'),{}),lambert=build(callback('nodes/functions/BSDF/BRDF_Lambert.js','BRDF_Lambert'),{});
const physical='nodes/functions/PhysicalLightingModel.js';
function sourceMethod(name,g){const{f,m}=method(physical,name);return build('function('+m.parameters.map(p=>p.getText(f)).join(',')+')'+m.body.getText(f),g);}
const cases=[];
function capture(color,metal,rough,nv,light,ao,environment=true){
 const n=as([0,1,0]),v=as([Math.sqrt(1-nv*nv),nv,0]),l=as(light).normalize(),base=as(color),dielectric=as([0,0,0]),blended=as([0,0,0]),f90=as(0),diffuse=base.mul(1-metal);
 const globals={vec3,normalView:n,positionViewDirection:v,roughness:as(rough),specularColor:dielectric,specularColorBlended:blended,specularF90:f90,diffuseColor:base,diffuseContribution:diffuse,metalness:as(metal),DFGLUT:dfg,mix,F_Schlick:schlick,BRDF_Lambert:lambert};
 const{f:sf,m:sm}=method('materials/nodes/MeshStandardNodeMaterial.js','setupSpecular');build('function()'+sm.body.getText(sf),globals)();
 const ggx=build(callback('nodes/functions/BSDF/BRDF_GGX.js','BRDF_GGX'),{...globals,NormalView:n,defined:()=>false,F_Schlick:schlick,V_GGX_SmithCorrelated:visibility,D_GGX:distribution});globals.BRDF_GGX=ggx;
 const state={computeMultiscattering:sourceMethod('computeMultiscattering',globals)};
 const{f,m}=method(physical,'start'),statements=[...m.body.statements],begin=statements.findIndex(s=>ts.isVariableStatement(s)&&s.declarationList.declarations.some(d=>d.name.getText(f)==='dotNV')),end=statements.findIndex(s=>s.getText(f).includes('super.start'));
 if(begin<0||end<begin)throw Error('source start boundary moved');build('function(){'+statements.slice(begin,end).map(s=>s.getText(f)).join('\n')+'}',globals).call(state);
 const reflected={directDiffuse:vec3(0),directSpecular:vec3(0),indirectDiffuse:vec3(0),indirectSpecular:vec3(0)},radiance=as([2,1,.5]),ambient=as([.6,.4,.2]),iblRadiance=as(environment?[1.1,.8,.4]:[0,0,0]),iblIrradiance=as(environment?[.2,.7,.9]:[0,0,0]);
 sourceMethod('direct',globals).call(state,{lightDirection:l,lightColor:radiance,reflectedLight:reflected});
 const builder={context:{irradiance:ambient,radiance:iblRadiance,iblIrradiance,reflectedLight:reflected,ambientOcclusion:as(ao)}};
 sourceMethod('indirectDiffuse',globals).call(state,builder);const ambientDiffuse=reflected.indirectDiffuse.toConst();
 sourceMethod('indirectSpecular',globals).call(state,builder);const iblDiffuse=reflected.indirectDiffuse.sub(ambientDiffuse),iblSpecular=reflected.indirectSpecular.toConst();
 sourceMethod('ambientOcclusion',globals).call(state,builder);
 const metallicSS=vec3(0),metallicMS=vec3(0);state.computeMultiscattering(metallicSS,metallicMS,f90,base);
 cases.push({input:{color,metal,rough,n:n.v,v:v.v,l:l.v,ao,radiance:radiance.v,ambient:ambient.v,ibl_radiance:iblRadiance.v,ibl_irradiance:iblIrradiance.v},output:{dfg:state.dfg.v,dielectric_f0:dielectric.v,blended_f0:blended.v,f90:f90.v[0],diffuse:diffuse.v,compensation:state.multiScatteringCompensation.v,dielectric_ss:state.singleScatteringDielectric.v,dielectric_ms:state.multiScatteringDielectric.v,metallic_ss:metallicSS.v,metallic_ms:metallicMS.v,ggx:ggx({lightDirection:l,f0:blended,f90,roughness:as(rough)}).v,direct_diffuse:reflected.directDiffuse.v,direct_specular:reflected.directSpecular.v,ambient_diffuse:ambientDiffuse.v,ibl_diffuse:iblDiffuse.v,ibl_specular:iblSpecular.v,occluded_diffuse:reflected.indirectDiffuse.v,occluded_specular:reflected.indirectSpecular.v}});
}
for(const color of[[.8,.15,.03],[.03,.04,.05],[1,1,1],[.004,.04,.4]])for(const metal of[0,.45,1])for(const rough of[.045,.0625,.2,.62,1])for(const nv of[0,.01,.0625,.4,.96875,1])for(const light of[[.4,.8,.3],[.7,.04,-.2],[.1,-.8,.4]])for(const ao of[0,.35,1])capture(color,metal,rough,nv,light,ao);
for(const rough of[.045,.62,1])for(const nv of[0,.4,1])capture([.8,.15,.03],.45,rough,nv,[.4,.8,.3],1,false);
const samples=[];for(const u of[0,.001,.03125,.0625,.13,.5,.96875,1])for(const v of[0,.001,.03125,.0625,.3,.5,.96875,1])samples.push({uv:[u,v],value:dfg({roughness:as(u),dotNV:as(v)}).v});
const license=readFileSync(new URL('LICENSE',three));sourceHashes.LICENSE=hash(license);
for(const [i,c]of cases.entries())for(const[key,value]of Object.entries(c.output))if(!(Array.isArray(value)?value:[value]).every(Number.isFinite))throw Error(`Nonfinite source oracle ${i} ${key}`);
mkdirSync(new URL('rust/licenses/',root),{recursive:true});writeFileSync(new URL('rust/licenses/three-LICENSE.txt',root),license);writeFileSync(new URL('rust/shaders/dfg-rg16f.bin',root),dfgBytes);
writeFileSync(new URL('rust/tests/fixtures/material-closure.json.gz',root),gzipSync(JSON.stringify({three:THREE.REVISION,node:process.versions.node,v8:process.versions.v8,source_hashes:sourceHashes,lut_sha256:hash(dfgBytes),lut_state:lutState,lut_half:[...data],samples,cases,qualification:'Actual Three187 MeshStandard.setupSpecular, PhysicalLightingModel start DFG/scattering portion, computeMultiscattering/direct/indirectDiffuse/indirectSpecular/ambientOcclusion and actual BRDF callbacks, executed using numeric CPU nodes. Actual DFGLUT callback/DataTexture and authored half values, sampled by explicit CPU pixel-center clamp-linear oracle. No actual hardware texture sampling, shader/GPU, environment producer or material extension qualification.'})));
console.log(`Exported ${cases.length} source closures and ${samples.length} DFG sampler cases, ${dfgBytes.length} authored LUT bytes`);
