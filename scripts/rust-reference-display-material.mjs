// CPU-only source arithmetic/sample-plan check. No browser, GPU or game launch.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url), hashes={};
const hash=b=>createHash('sha256').update(b).digest('hex');
function ast(p){const b=readFileSync(new URL(p,root));hashes[p]=hash(b);return ts.createSourceFile(p,b.toString(),ts.ScriptTarget.Latest,true);}
function selected(f,names){const found=[];for(const s of f.statements){if(ts.isFunctionDeclaration(s)&&names.includes(s.name?.text))found.push(s.getText(f));if(ts.isVariableStatement(s))for(const d of s.declarationList.declarations)if(names.includes(d.name.getText(f)))found.push('const '+d.getText(f)+';');}if(found.length!==names.length)throw Error('source declarations moved');return found.join('\n').replaceAll('export ','');}
const buildings=ast('src/webgpu/buildings.ts'), facades=ast('src/facades.ts'),reflections=ast('src/reflections.ts');
let code=selected(buildings,['facadeAttr','fBays','fLook','fStorey','streetPick','shopShutter','shopInterior','plasterScan','streetWallColor','streetGlassLight','streetWallNormal']);
if(!code.includes('return mix(lining, stock, rear)'))throw Error('source interior return moved');
code=code.replace('return mix(lining, stock, rear)','trace({face,ray,tx,ty,tz,travel,hit,width,height,uv,lod}); return mix(lining, stock, rear)');
code=ts.transpileModule(code,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const constants=ts.transpileModule(selected(reflections,['KINDS'])+selected(facades,['F_SURFACE','FLOWERS','F_BAY','F_GROUND','F_STOREY','STOREY_FIT','F_MOD','INTERWAR_BAY','BLANK','ROWS_STEP']),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const tables=new Function(constants+';return {KINDS,F_SURFACE,FLOWERS,F_BAY,F_GROUND,F_STOREY,STOREY_FIT,F_MOD,INTERWAR_BAY,BLANK,ROWS_STEP};')();
  class N{
   constructor(v){this.v=v instanceof N?[...v.v]:Array.isArray(v)?v:[v];}
   zip(b,f){b=as(b).v;return new N(Array.from({length:Math.max(this.v.length,b.length)},(_,i)=>f(this.v[i%this.v.length],b[i%b.length])));}
   add(b){return this.zip(b,(a,b)=>a+b);}sub(b){return this.zip(b,(a,b)=>a-b);}mul(b){return this.zip(b,(a,b)=>a*b);}div(b){return this.zip(b,(a,b)=>a/b);}mod(b){return this.zip(b,(a,b)=>a-b*Math.floor(a/b));}
   equal(b){return this.zip(b,(a,b)=>a===b);}notEqual(b){return this.zip(b,(a,b)=>a!==b);}lessThan(b){return this.zip(b,(a,b)=>a<b);}lessThanEqual(b){return this.zip(b,(a,b)=>a<=b);}greaterThan(b){return this.zip(b,(a,b)=>a>b);}greaterThanEqual(b){return this.zip(b,(a,b)=>a>=b);}and(b){return this.zip(b,(a,b)=>a&&b);}or(b){return this.zip(b,(a,b)=>a||b);}not(){return new N(this.v.map(v=>!v));}
   toVar(){return new N(this);}toInt(){return new N(this.v.map(Math.trunc));}toFloat(){return new N(this);}assign(b){this.v=[...as(b).v];return this;}mulAssign(b){return this.assign(this.mul(b));}
   negate(){return this.mul(-1);}normalize(){return this.div(Math.hypot(...this.v));}cross(b){b=as(b).v;const a=this.v;return new N([a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]);}
   get x(){return as(this.v[0]);}get y(){return as(this.v[1]);}get z(){return as(this.v[2]);}get w(){return as(this.v[3]);}get r(){return this.x;}get xy(){return new N(this.v.slice(0,2));}get xz(){return new N([this.v[0],this.v[2]]);}get rgb(){return new N(this.v.slice(0,3));}get gb(){return new N(this.v.slice(1,3));}
  }
  const as=v=>v instanceof N?v:new N(v),vec=(n,args)=>{const a=args.flatMap(x=>as(x).v);return new N(a.length===1?Array(n).fill(a[0]):a);};
  const vec2=(...a)=>vec(2,a),vec3=(...a)=>vec(3,a),vec4=(...a)=>vec(4,a),floor=v=>new N(as(v).v.map(Math.floor)),fract=v=>as(v).sub(floor(v)),abs=v=>new N(as(v).v.map(Math.abs)),length=v=>as(Math.hypot(...as(v).v)),dot=(a,b)=>as(as(a).mul(b).v.reduce((a,b)=>a+b,0)),mix=(a,b,t)=>as(a).mul(as(1).sub(t)).add(as(b).mul(t)),clamp=(v,a,b)=>as(v).zip(a,Math.max).zip(b,Math.min),smoothstep=(a,b,x)=>{const t=clamp(as(x).sub(a).div(as(b).sub(a)),0,1);return t.mul(t).mul(as(3).sub(t.mul(2)));};
  const select=(c,a,b)=>new N(as(c).v[0]?a:b),If=(c,f)=>{const yes=as(c).v[0];if(yes)f();return{Else(g){if(!yes)g();}};},Fn=f=>f;

const min=(a,b)=>as(a).zip(b,Math.min),max=(a,b)=>as(a).zip(b,Math.max);
const step=(a,b)=>as(b).zip(a,(b,a)=>b>=a?1:0),pow=(a,b)=>as(a).zip(b,Math.pow),atan=(a,b)=>as(a).zip(b,Math.atan2),reflect=(a,b)=>as(a).sub(as(b).mul(dot(a,b)).mul(2));
N.prototype.max=function(b){return this.zip(b,Math.max);};N.prototype.log2=function(){return new N(this.v.map(Math.log2));};
Object.defineProperty(N.prototype,'a',{get(){return this.w;}});
const floatTable=a=>({element:i=>as(a[Math.trunc(as(i).v[0])])});
const constantEnv={...tables,MOD:tables.F_MOD,F_BAY:floatTable(tables.F_BAY),F_GROUND:floatTable(tables.F_GROUND),F_STOREY:floatTable(tables.F_STOREY)};
const cases=[];
for(let k=0;k<24;k++){
 const normal=k%2?[0,0,1]:[.6,0,.8],view=vec3(k%3-1,(k%5-2)*.5,2).normalize();
 const p={facade:[-8+k*.7,.2+(k%4)*.7,12+3*1024,(k%5)+(17+k)*.125/32768],detail:[20,.73,9,k%5],base:[.5,.3,.2],normal,world:[0,1,0],eye:view.mul(6+k).add(vec3(0,1,0)).v,windows:[0,.04,.11][k%3],wet:k%2,close_relief:k%2,plaster:[.6,.2,.8,1],stock:[.3,.15,.05],street:[.2,.3,.5,.7],zenith:[.14,.3,.6],horizon:[.4,.5,.6]};
 const runs=[];
 for(const atlas of [[0,0,0],[7,-4,3]]){
  const traceValues=[],stripSamples=[],shopSamples=[];
  const g={...constantEnv,Fn,If,vec2,vec3,vec4,float:as,int:as,floor,fract,abs,length,dot,mix,clamp,smoothstep,select,min,max,step,pow,atan,reflect,mod:(a,b)=>as(a).mod(b),normalize:v=>as(v).normalize(),distance:(a,b)=>length(as(a).sub(b)),facadeRaw:as(p.facade),facadeRows:as(Math.floor(p.facade[2]/1024)),S:tables.F_SURFACE,FLOWERS:tables.FLOWERS,
   dFdx:()=>vec4(.01,0,0,0),dFdy:()=>vec4(0,.01,0,0),materialColor:as([1,1,1]),vertexColor:()=>as(p.base),attribute:n=>as(n==='detail'?p.detail:.63),facadeModules:()=>as(atlas),uDirt:as(1),uWet:as(p.wet),uShopReady:as(1),uCloseRelief:as(p.close_relief),normalWorldGeometry:as(p.normal),transformNormalToView:v=>v,facadeFinishes:{plaster:1},texture:()=>as(p.plaster),positionWorld:as(p.world),cameraPosition:as(p.eye),uWindows:as(p.windows),uHorizon:as(p.horizon),uZenith:as(p.zenith),reflectStreetOn:as(1),buildingGraph:{glow:as(atlas)},
   reflectedStreet:{sample:uv=>({level:lod=>{stripSamples.push({uv:uv.v,lod:lod.v[0]});return as(p.street);}})},
   shopAtlas:{sample:uv=>({level:lod=>{shopSamples.push({uv:uv.v,lod:lod.v[0]});return as(p.stock);}})},
   trace:v=>traceValues.push(Object.fromEntries(Object.entries(v).map(([k,v])=>[k,v.v]))),
  };
  const r=new Function(...Object.keys(g),code+';return {color:streetWallColor.v,emission:streetGlassLight.v,normal:streetWallNormal.v,bays:fBays(facadeAttr()).v[0],shutter:shopShutter(facadeAttr()).v[0],pick:streetPick(float(17),float(-3),10).v[0]};')(...Object.values(g));
  runs.push({...r,trace:traceValues,stripSamples,shopSamples});
 }
 if(JSON.stringify(runs[0])!==JSON.stringify(runs[1]))throw Error('display still depends on overwritten atlas/glow');
 cases.push({input:p,output:runs[0]});
}
const out={version:1,source_hashes:hashes,node:process.versions,profile:'source display9 with explicit sampled linear values; no GPU/filter/lamps qualification',cases};
const check=process.argv.includes('--check');
const path=check?new URL('rust/tests/fixtures/display-material.json',root):(process.argv[2]??new URL('rust/tests/fixtures/display-material.json',root));
if(check){const expected=JSON.parse(readFileSync(path));if(JSON.stringify(expected.cases)!==JSON.stringify(cases))throw Error('source display arithmetic fixture changed');}
else writeFileSync(path,JSON.stringify(out));
console.log(JSON.stringify({cases:cases.length,bytes:JSON.stringify(out).length,path:String(path)}));
