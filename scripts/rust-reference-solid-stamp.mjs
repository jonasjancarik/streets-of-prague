// Actual source land worker solid-list construction and stamping statements.
// CPU only: no Canvas, game, GPU, audio or replacement placement provider.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),sources={};
function ast(path){const s=readFileSync(new URL(path,root),'utf8');sources[path]=s;return ts.createSourceFile(path,s,ts.ScriptTarget.Latest,true);}
function variable(a,name){const n=a.statements.find(n=>ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>d.name.getText(a)===name));if(!n)throw Error(name);return n.getText(a).replace('export ','');}
const worker=ast('src/tileWorker.ts'),furniture=ast('src/map/furniture.ts'),land=worker.statements.find(n=>n.name?.text==='land');
const stmt=name=>land.body.statements.find(n=>ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>d.name.getText(worker)===name)).getText(worker);
const loop=land.body.statements.find(n=>ts.isForOfStatement(n)&&n.expression.getText(worker)==='solid').getText(worker);
const program=ts.transpileModule([
 ...['KIND','FLAT_FURNITURE','KNOCKABLE','FURNITURE_SIZE','POST_OWNER'].map(n=>variable(furniture,n)),variable(worker,'RES'),
 `function build(furniture,posts){${stmt('solid')};return solid;}`,
 `function stamp(geo,grid,solid){${stmt('looseCells')} ${loop};return {cells:Array.from(grid.cells),loose:[...looseCells]};}`,
 'return {build,stamp,FURNITURE_SIZE,POST_OWNER};'
].join('\n'),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const {build,stamp,FURNITURE_SIZE,POST_OWNER}=new Function(program)();
let state=42;const random=()=>((state=(Math.imul(state,1664525)+1013904223)>>>0)/4294967296);
const cases=[];
function record(name,geo,cells,solids){
 const [width,height]=geo.size.map(v=>Math.ceil(v*2)),grid={w:width,h:height,cells:Uint8Array.from(cells)};
 const g={H:geo.size[1],ox:geo.origin[0],oy:geo.origin[1],px(x,y,s){return[(x+this.ox)*s,(this.H-(y+this.oy))*s];}};
 cases.push({name,geo,cells,solids,width,height,output:stamp(g,grid,solids)});
}
for(let n=0;n<128;n++){
 const [width,height]=[[16,31],[31,16],[32,33],[65,32]][n%4],geo={size:[width/2,height/2],origin:[531.123,-219.875]};
 const point=(u,v)=>[u/2-geo.origin[0],geo.size[1]-v/2-geo.origin[1]];
 const spots=FURNITURE_SIZE.map((_,kind)=>{const [x,y]=point((random()*1.5-.25)*width,(random()*1.5-.25)*height);return {kind,x,y,angle:[0,Math.PI/4,Math.PI/2,Math.PI,random()*Math.PI*2][(kind+n)%5]};});
 const posts=Array.from({length:8},(_,k)=>{const[x,y]=point(k%3===0?width/2:random()*width,k%3===0?height/2:random()*height);return{x,y,z:12.5,mesh:k%2,part:k%3===0?-1:k};});
 const solids=build({spots},posts),cells=Array.from({length:width*height},(_,i)=>(i*13+n)%37===0?[1,254,255][i%3]:0);
 // Deliberate exact duplicates and overlap with fixed and pre-existing walls.
 if(n%2===0)solids.push(...solids.slice(0,6));
 record(`source-list:${n}`,geo,cells,solids);
}
const geo={size:[8,8],origin:[4,4]},center={x:.01,y:-.01,angle:0,size:[.95,.42]};
for(const spots of [[0,1,0],[1,0],[254,1,254],[0,-1,1],[-1,0,1],[POST_OWNER,POST_OWNER+1,POST_OWNER]])
 for(const value of [0,1,254,255])record(`overlap:${spots}:${value}`,geo,Array(256).fill(value),spots.map(spot=>({...center,spot})));
for(const angle of [0,Math.PI/4,Math.PI/2,Math.PI,-Math.PI/4])for(const delta of [0,-Number.EPSILON,Number.EPSILON,-1e-12,1e-12])
 record(`boundary:${angle}:${delta}`,geo,Array(256).fill(0),[{x:.1+delta,y:.1-delta,angle,size:[.15,.15],spot:0}]);
record('empty',geo,Array(256).fill(254),[]);
const f={source:'Actual unmodified land solid list, looseCells/fixed declarations and stamping loop; complete supplied spots/posts, not their placement qualification',hashes:Object.fromEntries(Object.entries(sources).map(([p,s])=>[p,createHash('sha256').update(s).digest('hex')])),node:process.versions.node,cases};
const bytes=Buffer.from(JSON.stringify(f));if(bytes.length>16*1024*1024)throw Error('solid fixture decoded cap');
writeFileSync(new URL('rust/tests/fixtures/solid-stamp.json.gz',root),gzipSync(bytes));console.log(JSON.stringify({cases:cases.length,cells:cases.reduce((n,c)=>n+c.cells.length,0),owners:cases.reduce((n,c)=>n+c.output.loose.length,0),decoded_bytes:bytes.length}));
