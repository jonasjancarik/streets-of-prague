// Actual source graph, Zones, kerbRows/parkingSigns and tile caller CPU oracle.
// No offline City raster, actor population, renderer or guessed colliders used.
import './offline-city.mjs';
import {network,parking} from './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),hashes={};
function ast(path){const s=readFileSync(new URL(path,root),'utf8');hashes[path]=createHash('sha256').update(s).digest('hex');return ts.createSourceFile(path,s,ts.ScriptTarget.Latest,true);}
const ta=ast('src/tiles.ts'),pa=ast('src/parking.ts');ast('src/network.ts');ast('src/roadLevels.ts');ast('src/map/signs.ts');ast('src/map/directions.ts');
const {loadTrafficSigns,signIndex}=await import('../src/map/signs.ts');
const transpile=s=>ts.transpileModule(s,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
let zones,loop,generate,directions,signDelivery,directionDelivery;
function find(n){if(ts.isVariableStatement(n)){if(n.declarationList.declarations.some(d=>d.name.getText(ta)==='zones'))zones=n.getText(ta);if(n.declarationList.declarations.some(d=>d.name.getText(ta)==='directionsHere'))directions=n.getText(ta);}if(ts.isForStatement(n)&&n.getText(ta).startsWith('for (let n = 0; signsAll'))loop=n.getText(ta);if(ts.isIfStatement(n)&&n.getText(ta).startsWith("if (signsAll && !location.search.includes('noparkingsigns'))"))generate=n.getText(ta);if(ts.isPropertyAssignment(n)&&n.name.getText(ta)==='signs'&&n.initializer.getText(ta).includes('new Float32Array(signPoints)'))signDelivery=n.initializer.getText(ta);if(ts.isPropertyAssignment(n)&&n.name.getText(ta)==='directions'&&n.initializer.getText(ta).includes('directionsHere'))directionDelivery=n.initializer.getText(ta);ts.forEachChild(n,find);}find(ta);if(![zones,loop,generate,directions,signDelivery,directionDelivery].every(Boolean))throw Error('actual caller statements moved');
const body=transpile(`const [x0,y0,x1,y1]=t.box;${zones} const signPoints:number[]=[];${loop}${generate}${directions}return {points:signPoints,signs:${signDelivery},directions:${directionDelivery}};`);
const run=new Function('signsAll','edges','t','location','Zones','parkingSigns','signIndex',body);
const privateCode=pa.statements.filter(n=>ts.isFunctionDeclaration(n)&&n.name?.text==='kerbRows'||ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>['NO_KERB_PARKING','DIVIDED','LANE'].includes(d.name.getText(pa)))).map(n=>n.getText(pa)).join('\n');
const rows=new Function('Polyline',transpile(privateCode)+';return kerbRows;')(network.Polyline);
const assets={};
async function asset(name,raw){const bytes=Buffer.isBuffer(raw)?raw:Buffer.from(JSON.stringify(raw));const value=await loadTrafficSigns('fixture',3000,async()=>new Response(bytes));if(!value)throw Error('complete source asset required');assets[name]={bytes:bytes.toString('base64'),sha256:createHash('sha256').update(bytes).digest('hex'),value};return name;}
for(const area of ['ujezd','centrum','praha'])await asset(area,readFileSync(new URL(`public/data/${area}_now/traffic-signs.json`,root)));
await asset('synthetic',{signs:['stop',''],points:[[10.0000001,-6,0,0]],directions:[[10.0000001,-6,0,'plates',[[0,'Praha','','','blue']]]]});
const rect=(x0,y0,x1,y1)=>[[[x0,y0],[x1,y0],[x1,y1],[x0,y1]]];
const section=(code='P1-100',category='RES',polys=[rect(-100,-100,500,100)])=>({code,category,spaces:12,share:1,polys});
const edge=(id='edge',pts=[[0,0],[200,0]],patch={})=>({id,u:id+':u',v:id+':v',hw:'residential',width:8,kerb:[6,6],pts,...patch});
const job=(patch={})=>({edges:[edge()],sections:[section()],crossings:[],box:[-100,-100,500,100],search:'',...patch});
const cases=[];
function add(name,assetName,jobs){const a=assets[assetName].value,signs={...a,names:[...a.names]},steps=[];
for(const input of jobs){const g=new network.DriveGraph(),warm=g.add(input.warm??[]),es=g.add(input.edges),requests=[],before=[...signs.names];const out=run(signs,es,input,{search:input.search},parking.Zones,parking.parkingSigns,(s,name)=>{const index=signIndex(s,name);requests.push({name,index:index<0?null:index});return index;});const sourceRows=es.flatMap(e=>rows(e).map(r=>({edge:e.n,side:r.side,o:r.o,kerb:r.kerb,length:r.line.length,cum:r.line.cum,angles:r.line.angs})));steps.push({...input,expected:{before,names:[...signs.names],cols:signs.cols,requests,points_bits:out.signs?Array.from(new Uint32Array(out.signs.points.buffer)):null,directions:out.directions??null,computed_f64:out.points,rows:sourceRows,batch_n:es.map(e=>e.n)}});g.remove(es);g.remove(warm);if(g.edges.length)throw Error('source graph cleanup');}
cases.push({name,asset:assetName,jobs:steps});}
for(const area of ['ujezd','centrum','praha'])for(const key of {ujezd:['2_0','1_0','2_2'],centrum:['4_4','4_5','16_3'],praha:['79_51','63_50','42_63']}[area]){const bytes=readFileSync(new URL(`public/data/${area}_now/tiles/${key}.json`,root)),t=JSON.parse(bytes);add(`real-declared:${area}:${key}`,area,[job({edges:t.drive??[],sections:t.sections??[],crossings:t.crossings??[],box:t.box,tile_sha256:createHash('sha256').update(bytes).digest('hex')})]);}
for(const search of ['', '?nosigns','?noparkingsigns','?nosigns&noparkingsigns','?x=nosigns','?x=noparkingsigns'])add('flags:'+search,'synthetic',[job({search})]);
for(const length of [29.999999999999996,30,31.999999999999996,32,32.00000000000001,81.99999999999999,82,82.00000000000001,100,200])add('length:'+length,'synthetic',[job({edges:[edge('length',[[0,0],[length,0]])]})]);
for(const o of ['parallel','diagonal','perpendicular','no'])for(const oneway of [false,true])add('orientation:'+o+':'+oneway,'synthetic',[job({edges:[edge('orientation',[[0,0],[100,0]],{oneway,park:[o,o],lanes:3})]})]);
for(const right of [6.3999999999999995,6.4,6.400000000000001])add('divided:'+right,'synthetic',[job({edges:[edge('divided',[[0,0],[100,0]],{hw:'primary',oneway:true,lanes:3,width:12,kerb:[right,8]})]})]);
for(const x of [14.999999999999998,15,15.000000000000002])add('crossing:'+x,'synthetic',[job({crossings:[[],[[100,100]],[[x,-20],[x,20]],[[0,0],[0,0]]]})]);
add('first-section-holes-code-switch','synthetic',[job({sections:[section('P1-100','RES',[[...rect(0,-20,150,20),...rect(20,-10,60,10)]]),section('P2-900','MIX'),section('P3-100','VIS')]})]);
for(const code of ['P1-100','P01-900','P10-0123','P5-123suffix','wrong','P1-١00',''])add('code:'+code,'synthetic',[job({sections:[section(code)]})]);
add('first-known-graph-fields','synthetic',[job({warm:[edge('known',[[0,0],[100,0]])],edges:[edge('known',[[0,0],[20,0]],{hw:'motorway',park:['no','no']}),edge('known',[[0,0],[300,0]],{bridge:true})]})]);
add('repeated-points-bends-levels','synthetic',[job({edges:[edge('bends',[[0,0],[0,0],[40,0],[80,30],[140,-10],[200,0]],{level:7,levels:[[0,7],[40,0]]})]})]);
add('bridge-tunnel-motorway','synthetic',[job({edges:[edge('bridge',undefined,{bridge:true}),edge('tunnel',undefined,{tunnel:true}),edge('motorway',undefined,{hw:'motorway'})]})]);
add('f64-owned-before-final-f32','synthetic',[job({edges:[edge('boundary',[[0.0000001,0],[100.0000001,0]])],box:[10.00000005,-20,60,20]})]);
add('empty-complete-data','synthetic',[job({edges:[],sections:[],crossings:[]})]);
add('atlas-saturation-and-failed-sign-repeats','synthetic',[...Array.from({length:110},(_,i)=>job({sections:[section(`P${i+1}-100`)],edges:[edge('short',[[0,0],[40,0]])],search:'?nosigns'})),job({sections:[section('P1-100','VIS')],edges:[edge('failed',[[0,0],[40,0]])]})]);
const savedAssets=Object.fromEntries(Object.entries(assets).map(([name,{bytes,sha256}])=>[name,{bytes,sha256}]));
const out=Buffer.from(JSON.stringify({source:'Actual unmodified DriveGraph.add/remove, Zones, kerbRows, parkingSigns, signIndex, loadTrafficSigns and actual tile caller selection/generation/delivery AST. Real data explicitly raw-declared, not native effective-input proof.',node:process.versions.node,hashes,assets:savedAssets,cases}));if(out.length>64*1024*1024)throw Error('fixture cap '+out.length);writeFileSync(new URL('rust/tests/fixtures/parking-signs.json.gz',root),gzipSync(out));console.log(JSON.stringify({cases:cases.length,jobs:cases.reduce((n,c)=>n+c.jobs.length,0),requests:cases.reduce((n,c)=>n+c.jobs.reduce((n,j)=>n+j.expected.requests.length,0),0),bytes:out.length}));
