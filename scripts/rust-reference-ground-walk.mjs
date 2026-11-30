// Actual source bridge compilation/wrappers and Canvas-produced kerb rasters.
// Blank GPU-disabled Chrome only; no game scene or native producer claim.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
import ts from 'typescript';
import {chromium} from 'playwright';
const root=new URL('../',import.meta.url),sources={};
function actual(path){const text=readFileSync(new URL(path,root),'utf8');sources[path]=createHash('sha256').update(text).digest('hex');const ast=ts.createSourceFile(path,text,ts.ScriptTarget.Latest,true);return ts.transpileModule(ast.statements.filter(s=>!ts.isImportDeclaration(s)).map(s=>s.getText(ast)).join('\n').replaceAll('export ',''),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;}
const bridgeProgram='const WATER=1;'+actual('src/map/bridgeWalk.ts'),kerbProgram=actual('src/kerbDrop.ts');
const {bridgeWalk,withBridgeWalk}=new Function(bridgeProgram+';return {bridgeWalk,withBridgeWalk};')();
const encode=v=>Object.is(v,-0)?'-0':Number.isNaN(v)?'nan':v===Infinity?'inf':v===-Infinity?'-inf':v;
const sides=[null,{kind:'false'},{kind:'true'},{kind:'label',value:0},{kind:'label',value:1},{kind:'label',value:7}];
const valueSide=s=>s===null?undefined:s.kind==='label'?s.value:s.kind==='true';
const encodedSide=s=>s===undefined?null:typeof s==='boolean'?{kind:s?'true':'false'}:{kind:'label',value:s};
const baseValue=(x,y,s,mode)=>mode==='nan'?NaN:mode==='inf'?Infinity:mode==='-inf'?-Infinity:mode==='-0'?-0:2.5+x*.003-y*.007+(s===undefined?.03125:typeof s==='number'?s*.125:s?.5:0);
const bridges=[];
function edge(u,v,pts,extra={}){return{id:u+'>'+v,u,v,pts,hw:'steps',width:3,...extra};}
function bridge(name,ways){const fit=bridgeWalk(ways),positions=[[0,0],[-100,-100]];if(fit){positions.push([fit.box[0],fit.box[1]],[fit.box[2],fit.box[3]],[fit.box[0]-1e-12,fit.box[1]]);for(const s of fit.segments)for(const t of [0,.5,1])for(const d of [0,s.half,s.half+.7,s.half+1.4,s.half+1.40000001]){const length=Math.sqrt(s.d2);positions.push([s.x+t*s.dx-d*s.dy/length,s.y+t*s.dy+d*s.dx/length]);}}
 const queries=[];for(const [x,y]of positions)for(const side of sides)for(const mode of ['finite','missing','nan','inf','-inf','-0']){const calls=[],base=(x,y,s)=>{calls.push({x,y,side:encodedSide(s)});if(mode==='missing')throw Error('unready');return baseValue(x,y,s,mode);};let value=null,error=false;try{value=encode(withBridgeWalk(base,fit,180)(x,y,valueSide(side)));}catch{error=true;}queries.push({x,y,side,mode,calls,value,error});}bridges.push({name,ways,fit:fit??null,queries});}
for(const [area,key]of [['centrum','10_11'],['praha','58_67']]){const d=JSON.parse(readFileSync(new URL(`public/data/${area}_now/tiles/${key}.json`,root)));bridge(`${area}:${key}`,d.walk);}
bridge('source-undefined',undefined);bridge('empty',[]);
bridge('no-anchor',[edge('3426549810','3426549811',[[0,0],[10,0]])]);
bridge('filters-and-rails',[
 edge('1238413407','3426549812',[[0,0],[10,0]]),edge('3426549812','1238413407',[[10,2],[0,2]]),
 edge('3426549810','3426549811',[[0,4],[10,4]]),edge('3426549811','3426549813',[[0,6],[10,6]],{hw:'footway'}),
 edge('1238413407','1548698464',[[0,8],[10,8]],{bridge:true}),edge('1238413407','1548698464',[[0,10],[10,10]],{tunnel:true}),
 edge('1238413407','1548698464',[[0,12],[10,12]],{level:1}),edge('1238413407','1548698464',[[0,14],[10,14]],{level:0,width:0}),
 edge('1238413407','missing',[[0,16],[10,16]]),edge('1238413407','3426549812',[[0,18]]),
]);
bridge('tiny-total-source-order',[edge('1238413407','1548698464',[[0,0],[.0005,0],[.0015,0],[.0015,0],[10,1]],{width:99})]);
bridge('all-tiny',[edge('1238413407','3426549812',[[0,0],[.000999,0],[.000999,0]])]);
const tie=[edge('1238413407','3426549812',[[0,0],[10,0]]),edge('3426549810','3426549811',[[0,0],[10,0]])];bridge('nearest-tie',tie);bridge('nearest-tie-reverse',tie.toReversed());
const square=(x0,y0,x1,y1)=>[[[x0,y0],[x1,y0],[x1,y1],[x0,y1]]],kerbInputs=[];
for(const [name,box,low,joins]of [
 ['empty',[0,0,4,4],[],[]],['full',[0,0,4,4],[square(0,0,4,4)],[]],
 ['edge-ramp',[0,0,4,4],[square(0,0,2,4)],[]],['diagonal',[0,0,4,4],[[[[0,0],[4,4],[0,4]]]],[]],
 ['hole',[-1.125,-2.25,4.375,3.25],[[...square(-1.125,-2.25,4.375,3.25),...square(0,0,2,2)]],[]],
 ['fade-join',[0,0,12,8],[square(0,0,12,8)],[square(-2,1,2,5)]],
 ['fade-outside',[0,0,4,4],[square(0,0,4,4)],[square(-5,-5,-3,-3)]],
 ['no-covered-join',[0,0,4,4],[square(0,0,4,4)],[square(-100,-100,-99,-99)]],
 ['subpixel',[0,0,4,4],[[[[0,0],[4,.01],[4,.02],[0,.01]]]],[]],
 ])kerbInputs.push({name,box,low,joins});
for(const [area,key]of [['ujezd','3_2'],['centrum','10_11'],['praha','58_67']]){const d=JSON.parse(readFileSync(new URL(`public/data/${area}_now/tiles/${key}.json`,root))),r=d.roads;kerbInputs.push({name:`raw-declared:${area}:${key}`,box:d.box,low:[...(r.road??[]),...(r.sett??[]),...(r.parking??[]),...(r.trambed??[])],joins:[...(d.structures??[]).flatMap(s=>s.polys),...(r.bridge??[]),...(d.areas.bridge??[])]});}
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer']});let kerbs;
try{const page=await browser.newPage();await page.route('**/*',r=>r.abort());kerbs=await page.evaluate(({kerbProgram,inputs,sides})=>{
 const api=new Function(kerbProgram+';return {kerbDrop,dropAt,streetDepth,withKerbs};')(),encode=v=>Object.is(v,-0)?'-0':Number.isNaN(v)?'nan':v===Infinity?'inf':v===-Infinity?'-inf':v,decode=s=>s===null?undefined:s.kind==='label'?s.value:s.kind==='true',sideOf=s=>s===undefined?null:typeof s==='boolean'?{kind:s?'true':'false'}:{kind:'label',value:s};
 return inputs.map(input=>{const k=api.kerbDrop(input.box,input.low,input.joins),[x0,y0,x1,y1]=input.box,positions=[];
  for(const x of [x0-20,x0,x0+.125,x0+.25,x0+.375,(x0+x1)/2,x1-.125,x1,x1+20])for(const y of [y0-20,y0,y0+.125,(y0+y1)/2,y1-.125,y1,y1+20])positions.push([x,y]);
  const queries=[];for(const [x,y]of positions)for(const side of sides)for(const mode of ['finite','missing','nan','inf','-inf','-0']){const calls=[],base=(x,y,s)=>{calls.push({x,y,side:sideOf(s)});if(mode==='missing')throw Error('unready');return mode==='nan'?NaN:mode==='inf'?Infinity:mode==='-inf'?-Infinity:mode==='-0'?-0:2.5+x*.003-y*.007+(s===undefined?.03125:typeof s==='number'?s*.125:s?.5:0);};let value=null,error=false;try{value=encode(api.withKerbs(base,k)(x,y,decode(side)));}catch{error=true;}queries.push({x,y,side,mode,calls,value,error,drop:k?api.dropAt(k,x,y):null,depth:api.streetDepth(k,x,y)});}
  return{name:input.name,input,raster:k?{...k,drop:Array.from(k.drop),fade:k.fade?{...k.fade,cells:Array.from(k.fade.cells)}:null}:null,queries};});
 },{kerbProgram,inputs:kerbInputs,sides});console.log('Chrome '+browser.version());}finally{await browser.close();}
const {withKerbs}=new Function(kerbProgram+';return {withKerbs};')(),stacks=[];
for(const [bridgeName,kerbName]of [['centrum:10_11','raw-declared:centrum:10_11'],['praha:58_67','raw-declared:praha:58_67'],['empty','full']]){const b=bridges.find(c=>c.name===bridgeName),k=kerbs.find(c=>c.name===kerbName),queries=[];for(const q of k.queries.filter(q=>['finite','missing','nan'].includes(q.mode))){const calls=[],base=(x,y,s)=>{calls.push({x,y,side:encodedSide(s)});if(q.mode==='missing')throw Error('unready');return baseValue(x,y,s,q.mode);};let value=null,error=false;try{value=encode(withKerbs(withBridgeWalk(base,b.fit??undefined,180),k.raster)(q.x,q.y,valueSide(q.side)));}catch{error=true;}queries.push({...q,calls,value,error});}stacks.push({bridge_name:bridgeName,kerb_name:kerbName,queries});}
const output={source:'Actual unmodified bridgeWalk/withBridgeWalk and kerbDrop/dropAt/streetDepth/withKerbs, including actual Canvas painting. Raw-declared recipe cases are not effective world provider qualification.',sources,bridges,kerbs,stacks};const bytes=Buffer.from(JSON.stringify(output));if(bytes.length>64*1024*1024)throw Error('fixture limit');writeFileSync(new URL('rust/tests/fixtures/ground-walk.json.gz',root),gzipSync(bytes));console.log(JSON.stringify({bridge_cases:bridges.length,bridge_queries:bridges.reduce((n,c)=>n+c.queries.length,0),kerb_cases:kerbs.length,kerb_queries:kerbs.reduce((n,c)=>n+c.queries.length,0),stack_queries:stacks.reduce((n,c)=>n+c.queries.length,0),decoded_bytes:bytes.length}));
