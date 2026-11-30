// Execute the actual source wrappers; recorded providers expose call order.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/roadSurfaces.ts',root),'utf8');
const js=ts.transpileModule(source.replaceAll('export ',''),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const {readRoadSurfaces,withRoadSurfaces}=new Function('exports',js+';return {readRoadSurfaces,withRoadSurfaces};')({});
const scalar=v=>Number.isNaN(v)?'nan':v===Infinity?'inf':v===-Infinity?'-inf':Object.is(v,-0)?'-zero':v;
const sides=[null,{kind:'false'},{kind:'true'},{kind:'label',value:0},{kind:'label',value:1},{kind:'label',value:7}];
const sideValue=s=>s===null?undefined:s.kind==='label'?s.value:s.kind==='true';
const sideRecord=s=>s===undefined?null:typeof s==='boolean'?{kind:s?'true':'false'}:{kind:'label',value:s};
function synthetic(id,{grid=false,lower=false,weight=255,offset=0}={}) {
 const n=5,weights=Array.from({length:n*n},(_,i)=>i<n||i>=n*(n-1)||i%n===0||i%n===n-1?0:weight);
 return {id,box:[0,0,4,4],n:[n,n],weights,...grid?{heights:weights.map((_,i)=>180+offset+(i%n)*.3-Math.floor(i/n)*.2),...lower?{lowerOnly:true}:{}}:{z:[181+offset,.7,-.6,.2,.1,-.3]}};
}
const cases=[];
function add(name,patches) {
 const positions=[];
 for(const p of patches.slice(0,8)) {
  const [x0,y0,x1,y1]=p.box;
  for(const u of [0,1e-12,.3,1,1.5,(x1-x0)/2,x1-x0-1e-12,x1-x0])
   for(const v of [0,.7,1,1.5,(y1-y0)/2,y1-y0])positions.push([x0+u,y0+v]);
 }
 if(!positions.length)positions.push([0,0],[1.5,1.5]);
 const queries=[];
 for(const [x,y] of positions)for(const side of sides)for(const mode of ['finite','missing','nan','inf','negative_inf','negative_zero'])for(const labelMode of ['none','zero','one','nan','missing']) {
  const calls=[];
  const base=(x,y,s)=>{calls.push({kind:'base',x,y,side:sideRecord(s)});if(mode==='missing')throw Error('base');if(mode==='nan')return NaN;if(mode==='inf')return Infinity;if(mode==='negative_inf')return -Infinity;if(mode==='negative_zero')return -0;return 2.5+x*.003-y*.007+(s===undefined?.75:typeof s==='number'?s*.125:s?.5:0);};
  const label=labelMode==='none'?null:(x,y)=>{calls.push({kind:'label',x,y});if(labelMode==='missing')throw Error('label');return labelMode==='one'?1:labelMode==='nan'?NaN:0;};
  let value=null,error=null;try{value=scalar(withRoadSurfaces(base,patches,180,label)(x,y,sideValue(side)));}catch(e){error=e.message;}
  queries.push({x,y,side,mode,labelMode,calls,value,error});
 }
 cases.push({name,patches,queries});
}
add('identity-empty',[]);
add('polynomial',[synthetic('poly')]);
add('polynomial-feather-over-grid',[synthetic('poly',{weight:128}),synthetic('grid',{grid:true})]);
add('grid-full',[synthetic('grid',{grid:true})]);
add('grid-feather-over-grid',[synthetic('top',{grid:true,weight:128}),synthetic('bottom',{grid:true,offset:5})]);
add('lower-full-over-polynomial',[synthetic('lower',{grid:true,lower:true}),synthetic('bottom',{offset:-5})]);
add('lower-feather-recursive',[synthetic('lower',{grid:true,lower:true,weight:192}),synthetic('second',{grid:true,weight:128,offset:-2}),synthetic('third',{offset:5})]);
add('zero-skips-label',[synthetic('zero',{grid:true,weight:0}),synthetic('bottom')]);
const zero=synthetic('zero-lower',{grid:true,lower:true});zero.heights.fill(180);add('lower-negative-zero',[zero]);
for(const area of ['centrum','praha_now']) {
 let bytes;try{bytes=readFileSync(new URL(`public/data/${area}/road-surfaces.json`,root));}catch{continue;}
 const f=JSON.parse(bytes),tiles=readRoadSurfaces(f,f.area,f.built);
 if(!tiles)throw Error('installed matching file rejected');
 for(const [key,patches] of [...tiles].slice(0,3))add(`actual:${area}:${key}`,patches);
}
const bytes=Buffer.from(JSON.stringify({source_sha256:createHash('sha256').update(source).digest('hex'),node:process.versions.node,cases}));
if(bytes.length>64*1024*1024)throw Error('fixture cap');
writeFileSync(new URL('rust/tests/fixtures/road-surfaces.json.gz',root),gzipSync(bytes));
console.log(JSON.stringify({cases:cases.length,queries:cases.reduce((n,c)=>n+c.queries.length,0),decoded_bytes:bytes.length}));

const readers=[];
function reader(name,value,area='fixture',built='build') {
 const result=readRoadSurfaces(value,area,built);
 readers.push({name,value,area,built,tiles:result===null?null:[...result].map(([key,list])=>({key,patches:list.map(p=>({id:p.id,box:p.box,n:p.n,weights:p.weights,heights:p.heights??null,z:p.z??null,lowerOnly:p.heights&&p.lowerOnly===true?true:null}))}))});
}
const valid={version:1,area:'fixture',built:'build',patches:[{...synthetic('first',{grid:true}),tiles:['1_1','00_01']},{...synthetic('second'),tiles:['00_01','2_2']}]};
reader('valid',valid);reader('empty',{...valid,patches:[]});reader('no-build',valid,'fixture',null);reader('stale',valid,'fixture','other');
function mutate(name,fn){const f=structuredClone(valid);fn(f.patches[0],f);reader(name,f);}
for(const [name,fn] of [
 ['duplicate-id',(p,f)=>f.patches[1].id=p.id],['duplicate-tile',p=>p.tiles.push(p.tiles[0])],['bad-key',p=>p.tiles=['1_bad']],
 ['empty-tiles',p=>p.tiles=[]],['bad-dimension',p=>p.n[0]=2.5],['bad-box',p=>p.box[2]+=.5],
 ['edge-weight',p=>p.weights[0]=1],['short-weight',p=>p.weights.pop()],['weight-fraction',p=>p.weights[6]=.5],
 ['weight-negative',p=>p.weights[6]=-1],['heights-null',p=>p.heights=null],['short-height',p=>p.heights.pop()],
 ['two-representations',p=>p.z=[1,2,3,4,5,6]],['lower-false',p=>p.lowerOnly=false],['lower-true',p=>p.lowerOnly=true],
 ['poly-ignored-lower',(p,f)=>f.patches[1].lowerOnly='ignored'],['null-patch',(p,f)=>f.patches[0]=null],
 ['string-version',(p,f)=>f.version='1'],['no-id',p=>delete p.id],['unicode-id',p=>p.id='Žižkov🚋'],
])mutate(name,fn);
function packed(name,weightEdit=s=>s,heightEdit=h=>h) {
 const p={...synthetic(name,{grid:true,lower:true}),tiles:['0_0']};
 p.weights=weightEdit(Buffer.from(p.weights).toString('base64'));
 const values=Array.from({length:25},(_,i)=>[32767,-32768,1,-1,0][i%5]),raw=Buffer.alloc(50);
 for(let i=0;i<25;i++)raw.writeInt16LE(i%5?((values[i]-values[i-1])<<16>>16):values[i],i*2);
 p.heights=heightEdit({base:180,step:.01,data:raw.toString('base64')});
 reader(name,{version:1,area:'fixture',built:'build',patches:[p]});
}
packed('packed-wrapping');packed('packed-whitespace',s=>` \t\n${s}\f\r `);packed('packed-unpadded',s=>s.replace(/=+$/,''),h=>({...h,data:h.data.replace(/=+$/,'')}));
packed('packed-nonzero-pad-bits',s=>s.slice(0,-3)+'B==');packed('packed-bad-vertical-tab',s=>'\v'+s);
packed('packed-extra-padding',s=>s+'=');packed('packed-url-safe',s=>'-'+s.slice(1));packed('packed-odd-height',s=>s,h=>({...h,data:Buffer.alloc(49).toString('base64')}));
packed('packed-zero-step',s=>s,h=>({...h,step:0}));packed('packed-overflow',s=>s,h=>({...h,base:1e308,step:1e308}));
const actualBytes=readFileSync(new URL('public/data/praha_now/road-surfaces.json',root)),actual=JSON.parse(actualBytes),index=JSON.parse(readFileSync(new URL('public/data/praha_now/index.json',root)));
reader('actual-matching',actual,actual.area,actual.built);reader('actual-current-stale',actual,index.area,index.built);
const readerBytes=Buffer.from(JSON.stringify({source_sha256:createHash('sha256').update(source).digest('hex'),readers}));
if(readerBytes.length>32*1024*1024)throw Error('reader fixture cap');
writeFileSync(new URL('rust/tests/fixtures/road-surface-files.json.gz',root),gzipSync(readerBytes));
console.log(JSON.stringify({readers:readers.length,decoded_bytes:readerBytes.length}));
