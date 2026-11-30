// Actual source grade and Three RenderOutput/ColorSpace/ToneMapping callbacks.
// CPU numeric-node adapter only: no renderer, browser, GPU or frame-target work.
import * as THREE from 'three';import ts from 'typescript';import{readFileSync,writeFileSync}from'node:fs';import{createHash}from'node:crypto';import{gzipSync,gunzipSync}from'node:zlib';
import {pathToFileURL} from 'node:url';
import {resolve} from 'node:path';
const root=new URL('../',import.meta.url),three=new URL('../',import.meta.resolve('three')),hash=b=>createHash('sha256').update(b).digest('hex'),sourceHashes={},cache=new Map();
function file(path,engine=false){const key=(engine?'three/src/':'')+path;if(cache.has(key))return cache.get(key);const b=readFileSync(new URL((engine?'src/':'')+path,engine?three:root));sourceHashes[key]=hash(b);const f=ts.createSourceFile(path,b.toString(),ts.ScriptTarget.Latest,true);cache.set(key,f);return f;}
function callback(path,name,engine=false){const f=file(path,engine);for(const s of f.statements)if(ts.isVariableStatement(s))for(const d of s.declarationList.declarations)if(d.name.getText(f)===name){let out;function visit(n){if(ts.isArrowFunction(n)&&!out){out=n;return;}n.forEachChild(visit);}visit(d.initializer);return out.getText(f);}throw Error('source callback moved '+name);}
function method(path,name,g){const f=file(path,true);for(const s of f.statements)if(ts.isClassDeclaration(s)){const m=s.members.find(m=>m.name?.getText(f)===name);if(m)return build('function('+m.parameters.map(p=>p.getText(f)).join(',')+')'+m.body.getText(f),g);}throw Error('source method moved '+name);}
function build(text,g){const js=ts.transpileModule('const result=('+text+');',{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;return new Function(...Object.keys(g),js+'return result;')(...Object.values(g));}
let active;
class N{
 constructor(v){this.v=Array.isArray(v)?v:[v];}map(f){return new N(this.v.map(f));}zip(b,f){b=as(b).v;return new N(Array.from({length:Math.max(this.v.length,b.length)},(_,i)=>f(this.v[i%this.v.length],b[i%b.length])));}
 add(x){return this.zip(x,(a,b)=>a+b);}sub(x){return this.zip(x,(a,b)=>a-b);}mul(x){return this.zip(x,(a,b)=>a*b);}div(x){return this.zip(x,(a,b)=>a/b);}pow(x){return this.zip(x,(a,b)=>a**b);}max(x){return this.zip(x,Math.max);}min(x){return this.zip(x,Math.min);}clamp(a=0,b=1){return this.max(a).min(b);}negate(){return this.map(x=>-x);}oneMinus(){return this.map(x=>1-x);}dot(x){return as(this.mul(x).v.reduce((a,b)=>a+b,0));}lessThan(x){return this.zip(x,(a,b)=>a<b);}lessThanEqual(x){return this.zip(x,(a,b)=>a<=b);}equal(x){return this.zip(x,(a,b)=>a===b);}select(yes,no){return this.v[0]?as(yes):as(no);}toVar(){return new N([...this.v]);}assign(x){this.v=[...as(x).v];return this;}
 get x(){return as(this.v[0]);}get y(){return as(this.v[1]);}get r(){return as(this.v[0]);}get g(){return as(this.v[1]);}get b(){return as(this.v[2]);}get a(){return as(this.v[3]);}get rgb(){return as(this.v.slice(0,3));}
 toneMapping(mode){return toneSetup.call({colorNode:this,_toneMapping:mode,exposureNode:as(active.exposure)},active.builder);}
 workingToColorSpace(target){return colorSetup.call({colorNode:this,source:'WorkingColorSpace',target,resolveColorSpace:resolveColor},active.builder);}
}
const as=x=>x instanceof N?x:new N(x),vec=(...args)=>as(args.flatMap(x=>as(x).v)),vec3=(...args)=>{const n=vec(...args);return n.v.length===1?as(Array(3).fill(n.v[0])):n;},vec4=(...args)=>{const n=vec(...args);return n.v.length===1?as(Array(4).fill(n.v[0])):n;};
const mix=(a,b,t)=>{a=as(a);b=as(b);t=as(t);const count=Math.max(a.v.length,b.v.length,t.v.length);return as(Array.from({length:count},(_,i)=>{const x=a.v[i%a.v.length],y=b.v[i%b.v.length],k=t.v[i%t.v.length];return typeof k==='boolean'?(k?y:x):x*(1-k)+y*k;}));};
const smoothstep=(a,b,x)=>as(x).sub(a).div(as(b).sub(a)).clamp().map(t=>t*t*(3-2*t));
const gradeModule={};new Function('exports',ts.transpileModule(readFileSync(new URL('src/grade.ts',root),'utf8'),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.CommonJS}}).outputText)(gradeModule);file('src/grade.ts');
function grade(input){return build(callback('src/webgpu/grade.ts','gradeCurve'),{GRADE:gradeModule.GRADE,LOOK_ON:input.look_enabled,LUMA:as([.2126,.7152,.0722]),float:as,vec3,dot:(a,b)=>as(a).dot(b),mix,clamp:(x,a,b)=>as(x).clamp(a,b),max:(a,b)=>as(a).max(b),smoothstep,select:(condition,yes,no)=>as(condition).select(yes,no),lookShadow:as(input.look.shadow),lookLight:as(input.look.light),lookTone:as([input.look.sat,input.look.contrast])});}
const oetf=build(callback('nodes/display/ColorSpaceFunctions.js','sRGBTransferOETF',true),{mix}),eotf=build(callback('nodes/display/ColorSpaceFunctions.js','sRGBTransferEOTF',true),{mix}),premultiply=build(callback('nodes/display/PremultiplyAlphaFunctions.js','premultiplyAlpha',true),{vec4}),unpremultiply=build(callback('nodes/display/PremultiplyAlphaFunctions.js','unpremultiplyAlpha',true),{vec4});
const toneSetup=method('nodes/display/ToneMappingNode.js','setup',{vec4,NoToneMapping:THREE.NoToneMapping,error:()=>{throw Error('unsupported source tone selection');}}),resolveColor=method('nodes/display/ColorSpaceNode.js','resolveColorSpace',{ColorManagement:THREE.ColorManagement,WORKING_COLOR_SPACE:'WorkingColorSpace',OUTPUT_COLOR_SPACE:'OutputColorSpace'}),colorSetup=method('nodes/display/ColorSpaceNode.js','setup',{ColorManagement:THREE.ColorManagement,SRGBTransfer:THREE.SRGBTransfer,vec4,sRGBTransferOETF:color=>oetf([color]),sRGBTransferEOTF:color=>eotf([color]),mat3:()=>{throw Error('unexpected non-sRGB primaries');}}),outputSetup=method('nodes/display/RenderOutputNode.js','setup',{vec4,premultiplyAlpha:color=>premultiply([color]),unpremultiplyAlpha:color=>unpremultiply([color]),NoColorSpace:THREE.NoColorSpace,NoToneMapping:THREE.NoToneMapping,ColorManagement:THREE.ColorManagement});
function output(input,color){const fn=grade(input);active={exposure:input.exposure,builder:{context:{toneMapping:THREE.CustomToneMapping,outputColorSpace:THREE.SRGBColorSpace},renderer:{outputColorSpace:THREE.SRGBColorSpace,library:{getToneMappingFunction:mode=>{if(mode!==THREE.CustomToneMapping)throw Error('unexpected grade selection');return(c,ex)=>fn([c,ex]);}}}}};return outputSetup.call({colorNode:as(color),_toneMapping:null,outputColorSpace:null,premultipliedAlpha:true},{context:active.builder.context}).v;}
export {output as sourceOutput};
// Prepare once for an immutable frame. No global frame cache: only this small
// owned snapshot and the actual compiled source callback live in the closure.
// The legacy sourceOutput above deliberately remains unchanged as the oracle.
export function prepareSourceOutput(input) {
 const snapshot={exposure:input.exposure,look_enabled:input.look_enabled,look:{shadow:[...input.look.shadow],light:[...input.look.light],sat:input.look.sat,contrast:input.look.contrast}};
 const fn=grade(snapshot),state={exposure:snapshot.exposure,builder:{context:{toneMapping:THREE.CustomToneMapping,outputColorSpace:THREE.SRGBColorSpace},renderer:{outputColorSpace:THREE.SRGBColorSpace,library:{getToneMappingFunction:mode=>{if(mode!==THREE.CustomToneMapping)throw Error('unexpected grade selection');return(c,ex)=>fn([c,ex]);}}}}};
 return color=>{
  const previous=active;active=state;
  try{return outputSetup.call({colorNode:as(color),_toneMapping:null,outputColorSpace:null,premultipliedAlpha:true},{context:active.builder.context}).v;}
  finally{active=previous;}
 };
}
export const gradeOracleHashes=sourceHashes;
if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
const lighting=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/lighting.json.gz',root)))),looks=[],cases=[];
for(const deg of[-12,-6,0,12,40])for(const dull of[0,1])looks.push(structuredClone(gradeModule.lookAt(deg,dull)));
looks.push(lighting.cases[2900].output.look);
for(const exposure of[0,.03,.52,1,2.8,-.08,-1,-4])for(const look of looks)for(const look_enabled of[false,true])for(const color of[[0,0,0,1],[.18,.18,.18,1],[.8,.06,.005,1],[3,.6,.04,1],[65504,300,.4,1],[-.01,.000242229102167,.0031308,1],[.0015654,.09,.6,.5],[0,0,0,0],[.3,.4,.2,-.1],[.3,.4,.2,1.2]]){const input={exposure,look,look_enabled,color};cases.push({input,grade:grade(input)([as(color.slice(0,3)),as(exposure)]).v,output:output(input,color)});}
const transfer=[];for(const x of[-.1,0,.00001,.0031308-1e-9,.0031308,.0031308+1e-9,.18,1,12])transfer.push({linear:[x,x*.6,x*1.3],encoded:oetf([as([x,x*.6,x*1.3])]).v});
const blends=[];for(const alpha of[.1,.48,.7,.95]){const background=[.03,.5,4],foreground=[12,.05,.2],input={exposure:.95,look:looks[2],look_enabled:true},hdr=background.map((b,i)=>foreground[i]*alpha+b*(1-alpha)),correct=output(input,[...hdr,1]),a=output(input,[...foreground,1]),b=output(input,[...background,1]),incorrect=a.slice(0,3).map((a,i)=>a*alpha+b[i]*(1-alpha));blends.push({input,alpha,foreground,background,hdr,correct,incorrect});}
for(const path of['src/renderer.ts','src/webgpu/post.ts','src/webgpu.ts','src/main.ts'])file(path);for(const path of['renderers/common/Renderer.js','renderers/common/RenderPipeline.js','nodes/display/PassNode.js','renderers/common/nodes/NodeManager.js'])file(path,true);
for(const c of cases)for(const values of[c.grade,c.output])if(!values.every(Number.isFinite))throw Error('nonfinite source output oracle');
writeFileSync(new URL('rust/tests/fixtures/grade.json.gz',root),gzipSync(JSON.stringify({three:THREE.REVISION,node:process.versions.node,v8:process.versions.v8,source_hashes:sourceHashes,cases,transfer,blends,qualification:'Actual current source gradeCurve and actual Three RenderOutputNode/ToneMappingNode/ColorSpaceNode/premultiply/transfer callbacks executed on CPU numeric nodes. Explicit premultiplied HDR inputs/LOOK/exposure. Transparent blend controls exercise linear arithmetic before actual output versus incorrect output-before-blend; no hardware blending, render target, shader/GPU, browser, postFX or active native output qualification.'})));
console.log(`Exported ${cases.length} actual source grade/output states, ${transfer.length} OETF and ${blends.length} blend-order controls`);
}
