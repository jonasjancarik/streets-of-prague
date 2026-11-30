// Full actual treeInstances pipeline. Raw Canvas grids are recorded inputs to
// the Rust placement checkpoint, not qualification of a native land producer.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {chromium} from 'playwright';
import ts from 'typescript';
const root=new URL('../',import.meta.url),sources={},hash=b=>createHash('sha256').update(b).digest('hex');
function ast(path){const text=readFileSync(new URL(path,root),'utf8');sources[path]=text;return ts.createSourceFile(path,text,ts.ScriptTarget.Latest,true);}
function selected(a,functions,variables=[],classes=[]){return a.statements.filter(n=>ts.isFunctionDeclaration(n)&&functions.includes(n.name?.text)||ts.isClassDeclaration(n)&&classes.includes(n.name?.text)||ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>variables.includes(d.name.getText(a)))).map(n=>n.getText(a)).join('\n').replaceAll('export ','');}
const geo=selected(ast('src/map/geo.ts'),['rng','ringPath','fillPolys','strokeLines'],[],['Geo','Grid']);
const wood=selected(ast('src/map/woodScatter.ts'),['toBand','valueNoise','woodDepth','conifer','scatterWoods','edgeShrubs'],['WOOD','PARK','GROVE','SHRUB','CONIFER','CONIFERS','MARGIN','BAND_SCALE','bandTop']);
const vegetation=selected(ast('src/map/vegetation.ts'),['photoTint','treeInstances','gardenTrees','canopyCells','canopyTrees'],['CANOPY_CELL','OUTLINE','BIG_CROWN','CLEARING','GARDEN','ORCHARD','FIELD','YARD','OPEN','FENCE','SURVEYED','SHRUBBERY','VERGE','EVERGREEN','PHOTO_CROWN','LIGHT','CHROMA','PHOTO_SUM','STEM']);
const pitches=selected(ast('src/map/pitches.ts'),[],['PITCH_LOOKS','PITCH_KINDS']);
const program=ts.transpileModule(geo+'\n'+wood+'\n'+pitches+'\n'+vegetation,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const threeFile=new URL(import.meta.resolve('three')).pathname.replace(/three\.module\.js$/,'three.core.js');
const three=readFileSync(new URL('file://'+threeFile),'utf8'),cases=[];
const rect=(x,y,w,h)=>[[[x,y],[x+w,y],[x+w,y+h],[x,y+h]]];
function blank(size=[64,64],origin=[0,0]){return{size,origin,areas:{},roads:{},buildings:[],walls:[],trees:[],shrubs:[]};}
for(const area of ['ujezd','centrum','praha']){
 const dir=new URL(`public/data/${area}_now/`,root),index=JSON.parse(readFileSync(new URL('index.json',dir))),best=Array(3).fill(null);
 for(const k of index.tiles){const name=k[0]+'_'+k[1],bytes=readFileSync(new URL(`tiles/${name}.json`,dir)),d=JSON.parse(bytes),scores=[d.trees.length,(d.areas.wood??[]).length,(d.areas.garden??[]).length];for(let i=0;i<scores.length;i++)if(!best[i]||scores[i]>best[i].score)best[i]={score:scores[i],name,d,hash:hash(bytes)};}
 for(const t of new Map(best.map(t=>[t.name,t])).values()){const[x0,y0,x1,y1]=t.d.box,d={...blank([x1-x0,y1-y0],[-x0,-y0]),...t.d,size:[x1-x0,y1-y0],origin:[-x0,-y0]};cases.push({name:`real:${area}:${t.name}`,input:d,profile:'none',metadata_sha256:t.hash,built:index.built});}
}
for(const kind of ['wood','park','ipr_grove','garden','orchard','ipr_shrubs','wood_clearing','field'])for(const young of [false,true]){
 const input=blank([64,64],[-531.123,-833.999]);input.areas[kind]=[rect(531.123,833.999,64,64)];if(young)input.areas.young_wood=[rect(531.123,833.999,48,64)];cases.push({name:`synthetic:${kind}:young=${young}`,input,profile:'ramp'});
}
for(let band=0;band<=4;band++)for(const profile of ['none','low','medium']){
 const input=blank([32,32],[-531.123,-833.999]);input.canopy={w:16,h:16,runs:band+'74'};input.areas.garden=[rect(531.123,833.999,32,32)];
 input.trees=[[534,839,0,25,6,110,90,120,80,105,120,90,100,65,35,60],[540,845,1,20,3],[546,851,2,8,1],[551,854,0,4,0],[557,859,1,41,5],[561,862,0,40.0001,9]];input.shrubs=[[536,848],[550,839]];input.walls=[{pts:[[539,834],[539,866]],kind:'wall'}];input.buildings=[{rings:rect(555,835,5,5)}];
 cases.push({name:`synthetic:canopy=${band}:${profile}`,input,profile});
}
const shrub=blank([250,250],[-531.123,-833.999]);shrub.areas.ipr_shrubs=[rect(531.123,833.999,250,250)];cases.push({name:'synthetic:source-shrub-density',input:shrub,profile:'none'});
for(const offset of [0,64]){const input=blank([64,64],[-531.123-offset,-833.999]);input.areas.wood=[rect(531.123+offset,833.999,64,64)];input.canopy={w:32,h:32,runs:'2sg'};cases.push({name:`synthetic:wood-seam:${offset}`,input,profile:'none'});}
// Keep the shared land cases stable. Extra same-land cases distinguish the
// source fit<.35 branch at exact adjacent representable room inputs.
const roomBits=new BigUint64Array(new Float64Array([9.25]).buffer)[0],boundaries=[-1n,0n,1n].map(delta=>({name:`boundary:fit35:${delta}`,input:structuredClone(cases.find(c=>c.name==='synthetic:canopy=2:none').input),profile:'constant',room:new Float64Array(new BigUint64Array([roomBits+delta]).buffer)[0]}));
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer']});
try{const page=await browser.newPage();await page.route('**/*',r=>r.abort());
 await page.evaluate(async code=>{globalThis.sourceThree=await import('data:text/javascript;base64,'+code);},Buffer.from(three).toString('base64'));
 for(const c of [...cases,...boundaries]){const result=await page.evaluate(({program,c})=>{
  const grids=[],queries=[],THREE=globalThis.sourceThree;
  const make=new Function('THREE',program+';return {treeInstances,Geo,Grid};'),base=make(THREE);
  const ObservedGrid=class extends base.Grid{constructor(g,res,paint){super(g,res,paint);grids.push({width:this.w,height:this.h,cells:Array.from(this.cells)});}};
  const run=new Function('THREE','Grid',program.replace('class Grid {','class UnusedGrid {')+';return {treeInstances,Geo};')(THREE,ObservedGrid);
  const height=(x,y)=>{const value=c.profile==='ramp'?2+x*.001-y*.002:0;queries.push({kind:'height',x,y,value});return value;};
  const room=(x,y)=>{const value=c.profile==='constant'?c.room:c.profile==='low'?.25:c.profile==='medium'?4+(x%5):Infinity;queries.push({kind:'room',x,y,value:Number.isFinite(value)?value:null});return value;};
  const result=run.treeInstances(new run.Geo(c.input),height,room),bits=a=>Array.from(new Uint32Array(a.buffer,a.byteOffset,a.length));
  return{grids,queries,count:result.count,big:result.big,shrubs:result.shrubs,conifers:result.conifers,matrices:bits(result.matrices),colours:bits(result.colours),yearly:bits(result.yearly),outlines:bits(result.outlines)};
 },{program,c});Object.assign(c,result);}
 for(const c of cases){const d=c.input;c.land_input={size:d.size,origin:d.origin,areas:d.areas,roads:Object.entries(d.roads),buildings:d.buildings.map(b=>({rings:b.rings})),walls:d.walls.map(w=>({pts:w.pts}))};}
 const value={source:'actual unmodified complete treeInstances/scatterWoods/edgeShrubs/gardenTrees/canopyTrees and Three r187; actual Canvas res1 land and young masks; Float32 bit arrays, explicit synthetic height/room query records',browser:browser.version(),node:process.versions.node,hashes:Object.fromEntries(Object.entries(sources).map(([p,s])=>[p,hash(s)])),three_core_sha256:hash(three),cases,boundaries};
 const bytes=Buffer.from(JSON.stringify(value));if(bytes.length>64*1024*1024)throw Error('fixture inflation cap '+bytes.length);writeFileSync(new URL('rust/tests/fixtures/tree-instances.json.gz',root),gzipSync(bytes));console.log(JSON.stringify({cases:cases.length,trees:cases.reduce((n,c)=>n+c.count,0),queries:cases.reduce((n,c)=>n+c.queries.length,0),decoded_bytes:bytes.length}));
}finally{await browser.close();}
