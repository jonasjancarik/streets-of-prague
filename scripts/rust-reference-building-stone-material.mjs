// Actual source TSL callbacks evaluated with explicit sampled values/derivatives.
// This proves the narrow 2..4 specialization, not GPU filtering or all materials.
import{readFileSync,writeFileSync}from'node:fs';import{gzipSync,gunzipSync}from'node:zlib';import{createHash}from'node:crypto';import{chromium}from'playwright';import ts from'typescript';
const root=new URL('../',import.meta.url),hash=b=>createHash('sha256').update(b).digest('hex'),hashes={};
function ast(p){const b=readFileSync(new URL(p,root));hashes[p]=hash(b);return ts.createSourceFile(p,b.toString(),ts.ScriptTarget.Latest,true);}
function selected(f,names){const found=[];for(const s of f.statements){if(ts.isFunctionDeclaration(s)&&names.includes(s.name?.text))found.push(s.getText(f));if(ts.isVariableStatement(s))for(const d of s.declarationList.declarations)if(names.includes(d.name.getText(f)))found.push('const '+d.getText(f)+';');}if(found.length!==names.length)throw Error('source declarations moved');return found.join('\n').replaceAll('export ','');}
const source=ast('src/webgpu/buildings.ts'),common=ast('src/webgpu/common.ts'),facades=ast('src/facades.ts'),shading=ast('src/shading.ts');
const declarations=['facadeAttr','fTwoTone','luma','fade','grime','wallFoot','plasterScan','streetWallColor','streetGlassLight','streetWallNormal','cutMask'];
const code=ts.transpileModule(selected(common,['vnoise','fbm2','skyAmbient'])+'\n'+selected(source,declarations),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const constants=ts.transpileModule(selected(facades,['F_SURFACE','FLOWERS'])+'\n'+selected(shading,['SKY_LEAST','NOISE_SIZE','LATTICE']),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const factories=ts.transpileModule(selected(shading,['shadeBuildings'])+'\n'+selected(ast('src/tiles.ts'),['buildingMaterial'])+'\n'+selected(ast('src/streetFacades.ts'),['material']),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const three=readFileSync(new URL(import.meta.resolve('three').replace(/three\.module\.js$/,'three.core.js')),'utf8');
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer']});
try{
 const page=await browser.newPage();await page.route('**/*',r=>r.abort());
 await page.evaluate(async code=>{globalThis.sourceThree=await import('data:text/javascript;base64,'+code);},Buffer.from(three).toString('base64'));
 const materials=await page.evaluate(code=>{const m=new Function('THREE',code+';return {building:buildingMaterial(),street:material};')(globalThis.sourceThree);return Object.fromEntries(Object.entries(m).map(([k,m])=>[k,{type:m.type,lambert:m.isMeshLambertMaterial,color:m.color.toArray(),emissive:m.emissive.toArray(),vertex_colors:m.vertexColors,side:m.side,transparent:m.transparent,depth_write:m.depthWrite,fog:m.fog}]));},factories);
 const result=await page.evaluate(({code,constants})=>{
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
  const S=new Function(constants+';return {F_SURFACE,FLOWERS,SKY_LEAST,LATTICE};')();
  const noiseBytes=Array.from(S.LATTICE),noiseU=[],noiseSamples=[];
  const noise={sample:uv=>({level:()=>{const [u,v]=uv.v;noiseU.push([u,v]);const x=u*256-.5,y=v*256-.5,x0=Math.floor(x),y0=Math.floor(y),fx=x-x0,fy=y-y0,read=(x,y)=>S.LATTICE[(((y%256)+256)%256)*256+((x%256)+256)%256]/255;const value=(read(x0,y0)*(1-fx)+read(x0+1,y0)*fx)*(1-fy)+(read(x0,y0+1)*(1-fx)+read(x0+1,y0+1)*fx)*fy;noiseSamples.push(value);return{r:as(value)};}})};
  const cases=[],variants=[[.001,.002,.003],[100,20,80],[-10,-5,-3],[.2,.6,.1]];
  let evaluator;
  function run(p,atlas){
   noiseU.length=0;noiseSamples.length=0;const plasterUV=[],g={Fn,If,vec2,vec3,vec4,float:as,int:as,floor,fract,abs,length,dot,mix,clamp,smoothstep,select,mod:(a,b)=>as(a).mod(b),normalize:v=>as(v).normalize(),distance:(a,b)=>length(as(a).sub(b)),facadeRaw:as(p.facade),ROWS_STEP:1024,S:S.F_SURFACE,FLOWERS:S.FLOWERS,SKY_LEAST:S.SKY_LEAST,noise,materialColor:as([1,1,1]),vertexColor:()=>as(p.base),attribute:n=>as(n==='detail'?p.detail:p.sky),dFdx:()=>as(p.dx),dFdy:()=>as(p.dy),facadeModules:()=>as(atlas),fBays:()=>as(atlas[0]===100?0:4),uDirt:as(p.dirt),uWet:as(p.wet),uShopReady:as(0),uCloseRelief:as(atlas[0]),normalWorldGeometry:as(p.normal),transformNormalToView:v=>v,facadeFinishes:{plaster:1},texture:(t,uv)=>{if(t!==1)throw Error('unexpected texture');plasterUV.push(uv.v);return as(p.plaster);},positionWorld:as(p.world),uCut:as(p.cut)};
   evaluator??=new Function(...Object.keys(g),code+';return {color:streetWallColor.v,glow:streetGlassLight.v,normal:streetWallNormal.v,ambient:skyAmbient(attribute("sky","float")).v[0],mask:cutMask.v[0]};');
   const out=evaluator(...Object.values(g));return{...out,plaster_uv:plasterUV,noise_uv:[...noiseU],noise_samples:[...noiseSamples]};
  }
  for(const kind of[2,3,4])for(const y of[-.4,0,.14,.2,.749999,.75,1.4,1.6,12])for(const width of[0,.039,.084999,.085,.4,2])for(const dirt of[0,1])for(const wet of[0,1])for(const two of[0,1]){
   const p={facade:[-3.7,y,12+3*1024,1+(two?16:0)/32768+.25/32768],detail:[17,.73,kind,-.27],base:[.51,.33,.19],sky:.63,normal:kind===2?[1,0,0]:kind===3?[0,0,1]:[.6,.8,0],dx:[width*.3,width*.4,0,0],dy:[width*.3,width*.4,0,0],dirt,wet,plaster:[.73,.18,.89,1],world:[y<0?2:1.99,1+y,0],cut:[0,1,0,2]};
   const output=run(p,variants[0]);for(const a of variants.slice(1)){const other=run(p,a);if(JSON.stringify(other)!==JSON.stringify(output))throw Error('atlas dependency survives source overwrite');}
   if(output.glow.some(v=>v!==0))throw Error('stone emitted');cases.push({input:p,output});
  }
  // Explicit contact-clamp/texture/ambient endpoints, independent of source
  // branch sweep. No automatic tolerance can mask changed clamping behavior.
  for(const kind of[2,3,4])for(const offset of[-2,-.320001,-.32,0,.8])for(const ambient of[0,1])for(const sample of[0,.5,1]){
   const p=structuredClone(cases[0].input);p.detail=[17,ambient,kind,offset];p.sky=ambient;p.plaster=[sample,sample,sample,1];p.dirt=1;p.wet=.4;p.world=[2,1.01,0];
   const output=run(p,variants[0]);for(const a of variants.slice(1))if(JSON.stringify(run(p,a))!==JSON.stringify(output))throw Error('endpoint atlas dependency');cases.push({input:p,output});
  }
  return{cases,noise_sha_input:noiseBytes,overwrite_variants:variants};
 },{code,constants});
 const lattice=Buffer.from(result.noise_sha_input);delete result.noise_sha_input;
 const existing=readFileSync(new URL('rust/crates/sop-render/assets/noise-r8.bin',root));if(!existing.equals(lattice))throw Error('source lattice differs');
 const value={source:'Actual streetWallColor/streetGlassLight/streetWallNormal/cutMask + actual grime/wallFoot/facadeAttr/plasterScan/fTwoTone/luma/fade/vnoise/fbm2/skyAmbient callbacks; scalar TSL CPU evaluator with explicit derivatives/plaster samples, repeat-linear exact source noise lattice. World-space static identity mesh; transformNormalToView boundary is identity, no GPU/filtering qualification. Only dead initial facadeModules/fBays injected with four contradictory outputs, proving overwritten dependencies. Actual buildingMaterial/shadeBuildings and street material factories executed using actual source Three.',browser:browser.version(),node:process.versions.node,three_core_sha256:hash(three),source_hashes:hashes,noise_sha256:hash(lattice),materials,...result};
 const bytes=Buffer.from(JSON.stringify(value)),path=new URL('rust/tests/fixtures/building-stone-material.json.gz',root);if(bytes.length>16*1024*1024)throw Error('fixture cap');if(process.argv.includes('--check')){if(!gunzipSync(readFileSync(path)).equals(bytes))throw Error('source fixture differs');}else writeFileSync(path,gzipSync(bytes));
 console.log(JSON.stringify({browser:browser.version(),cases:value.cases.length,bytes:bytes.length,atlas_variants:value.overwrite_variants.length,noise_sha256:value.noise_sha256}));
}finally{await browser.close();}
