// Focused CPU-only actual source material choices/room arithmetic. No browser/GPU.
import {readFileSync,writeFileSync} from 'node:fs';import ts from 'typescript';
const root=new URL('../',import.meta.url);
const ast=p=>ts.createSourceFile(p,readFileSync(new URL(p,root),'utf8'),ts.ScriptTarget.Latest,true);
function selected(f,names){const out=[];for(const s of f.statements){if(ts.isFunctionDeclaration(s)&&names.includes(s.name?.text))out.push(s.getText(f));if(ts.isVariableStatement(s))for(const d of s.declarationList.declarations)if(names.includes(d.name.getText(f)))out.push('const '+d.getText(f)+';');}if(out.length!==names.length)throw Error('source declarations moved');return out.join('\n').replaceAll('export ','');}
const js=s=>ts.transpileModule(s,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const facades=ast('src/facades.ts'),source=ast('src/webgpu/buildings.ts');
const names=['SHEETS','INTERWAR_BAY','F_UP','F_DOOR','F_WALL','F_MOD','F_PANEL','F_ELEVATION','SHOPFRONTS','GATES','F_STREET_WIDTH','F_BAY','F_GROUND','F_STOREY','STOREY_FIT','F_SURFACE','FLOWERS','BLANK','ROWS_STEP'];
const tables=new Function(js(selected(facades,names))+';return {'+names.join(',')+'};')();
const deps=['ROOM_DEPTH','facadeAttr','fTwoTone','fLook','fSeed','fComposition','fHash','luma','fade','fStorey','fBays','streetPick','facadeModules','plasterScan'];
const helpers=js(selected(source,deps));
const body=js(selected(source,['streetWallColor','streetWallNormal']));
let room=selected(source,['room']);const old='return mix(lit, vec3(0.85, 0.8, 0.7), blind);';
if(!room.includes(old))throw Error('source room changed');room=room.replace(old,'const value=mix(lit,vec3(.85,.8,.7),blind);traceRoom({at,size,along,ray,n,pick,value});return value;');
const glow=js(room+'\n'+selected(source,['windowGlow'])),glass=js(selected(source,['streetGlassLight']));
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

N.prototype.addAssign=function(b){return this.assign(this.add(b));};N.prototype.oneMinus=function(){return as(1).sub(this);};
Object.defineProperty(N.prototype,'g',{get(){return this.y;}});Object.defineProperty(N.prototype,'b',{get(){return this.z;}});
const chain=(c,f)=>{let took=!!as(c).v[0];if(took)f();const api={ElseIf(c,g){if(!took&&as(c).v[0]){took=true;g();}return api;},Else(g){if(!took)g();}};return api;};
const sin=v=>new N(as(v).v.map(Math.sin)),cos=v=>new N(as(v).v.map(Math.cos));
const cases=[];
for(const kind of [1,5])for(let style=0;style<5;style++)for(const explicit of [-1,77]){
 const p={kind,facade:[3.7,explicit<0?.4:5.2,12+6*1024,style+(480+style)/32768],detail:[explicit,.73,kind,kind===1?.42:0],base:[.51,.33,.19],normal:[0,0,1],world:[2,5,3],eye:[3,5.5,8],windows:.11,wet:.4,atlas:kind===1?[.025,.035,.06,.7]:[.18,.11,.07,.8]};
 const samples=[],rooms=[];
 const g={...constantEnv,Fn,If:chain,vec2,vec3,vec4,float:as,int:as,floor,fract,abs,length,dot,mix,clamp,smoothstep,select,min,max,step,pow,atan,reflect,sin,cos,normalize:v=>as(v).normalize(),mod:(a,b)=>as(a).mod(b),distance:(a,b)=>length(as(a).sub(b)),facadeRaw:as(p.facade),facadeRows:as(6),S:tables.F_SURFACE,FLOWERS:tables.FLOWERS,
  F_UP:floatTable(tables.F_UP),F_DOOR:floatTable(tables.F_DOOR),F_WALL:floatTable(tables.F_WALL),F_MOD:floatTable(tables.F_MOD),elevation:floatTable(tables.F_ELEVATION),panelLayers:floatTable(tables.F_PANEL),streetWidth:floatTable(tables.F_STREET_WIDTH),uStreetFacade:as(1),uRoofDetail:as(1),uWindows:as(p.windows),uHorizon:as([.4,.5,.6]),uZenith:as([.14,.3,.6]),
  materialColor:as([1,1,1]),vertexColor:()=>as(p.base),attribute:n=>as(n==='detail'?p.detail:.63),dFdx:v=>vec4(.01,0,0,0),dFdy:v=>vec4(0,.01,0,0),uDirt:as(1),uWet:as(p.wet),uShopReady:as(1),uCloseRelief:as(1),normalWorldGeometry:as(p.normal),transformNormalToView:v=>v,facadeFinishes:{plaster:1},texture:()=>as([.6,.2,.8,1]),positionWorld:as(p.world),cameraPosition:as(p.eye),reflectStreetOn:as(1),KINDS:Array(7),traceRoom:v=>rooms.push(Object.fromEntries(Object.entries(v).map(([k,v])=>[k,v.v]))),
  atlas:{sample:uv=>({depth:layer=>({grad:(dx,dy)=>{samples.push({uv:uv.v,layer:layer.v[0],dx:dx.v,dy:dy.v});return as(p.atlas);}})})},
  reflectedStreet:{sample:()=>({level:()=>as([.2,.3,.5,.7])})},
 };
 const run=code=>new Function(...Object.keys(g),helpers+code)(...Object.values(g));
 const first=run(body+';return {color:streetWallColor,normal:streetWallNormal};');g.diffuseColor=first.color;g.normalWorld=first.normal;
 const emitted=run(glow+';return windowGlow();');g.buildingGraph={glow:emitted};
 const emission=run(glass+';return streetGlassLight;');
 cases.push({input:p,color:first.color.v,normal:first.normal.v,emission:emission.v,samples,rooms});
 if(kind===5&&emission.v.some(v=>v!==0))throw Error('joinery must never emit');
}
const out={version:1,source:'actual src/webgpu/buildings.ts callbacks; explicit sampled inputs, Native streetFacade/roomdetail enabled; no GPU/filter equivalence',cases};
const path=new URL('rust/tests/fixtures/window-material.json',root);
if(process.argv.includes('--check')){if(JSON.stringify(JSON.parse(readFileSync(path)))!==JSON.stringify(out))throw Error('source window material fixture changed');}else writeFileSync(path,JSON.stringify(out));
console.log(JSON.stringify({cases:cases.length,rooms:cases.reduce((n,c)=>n+c.rooms.length,0)}));
