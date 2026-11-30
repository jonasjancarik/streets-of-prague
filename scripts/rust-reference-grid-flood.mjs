// Actual tileGrid post-paint body, actual Geo/Grid and stampEdges. A supplied
// raw Canvas red raster isolates this from the separately qualified paint stage.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync,gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),sources={};
function source(path){const text=readFileSync(new URL(path,root),'utf8');sources[path]=text;return ts.createSourceFile(path,text,ts.ScriptTarget.Latest,true);}
function compile(s){return ts.transpileModule(s,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ES2022}}).outputText.replace(/\bexport\s+/g,'');}
const geoAst=source('src/map/geo.ts'),geoCode=geoAst.statements.filter(n=>ts.isClassDeclaration(n)&&['Geo','Grid'].includes(n.name?.text)).map(n=>n.getText(geoAst)).join('\n');
const {Geo,Grid}=new Function(compile(geoCode)+';return {Geo,Grid};')();
const workerAst=source('src/tileWorker.ts'),worker=workerAst.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name?.text==='tileGrid').getText(workerAst);
const stepAst=source('src/stepEdges.ts'),step=stepAst.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name?.text==='stampEdges').getText(stepAst);
const stampEdges=new Function(compile(step)+';return stampEdges;')();
const post=new Function('Grid','stampEdges','RES',compile(worker)+';return tileGrid;');
let state=71484;const random=()=>{state=(Math.imul(state,1664525)+1013904223)>>>0;return state/2**32;};
const cases=[];
function record(name,geo,red,seeds,edges){
 const g=new Geo(geo),[w,h]=[Math.ceil(g.W*2),Math.ceil(g.H*2)];
 const PreparedGrid=function(geo,res,_paint){return new Grid(geo,res,null,Uint8Array.from(red));};
 const result=post(PreparedGrid,stampEdges,2)(g,{},Float64Array.from(seeds.flat()),edges);
 const queryPoints=[[g.minX,g.minY],[g.minX,g.maxY],[g.maxX,g.minY],[g.maxX,g.maxY],[g.minX-.01,g.cy],[g.cx,g.cy]];
 for(let i=0;i<128;i++){const x=g.minX+random()*g.W,y=g.minY+random()*g.H;queryPoints.push([x,y]);}
 cases.push({name,geo,width:w,height:h,red,seeds,edges,cells:Array.from(result.cells),queries:queryPoints.map(([x,y])=>({x,y,index:result.indexAt(x,y),cell:result.at(x,y)}))});
}
for(let n=0;n<128;n++){
 const w=[8,15,16,31,32,33,64,65][n%8],h=[15,8,33,16,65,32,31,64][n%8],geo={size:[w/2,h/2],origin:[531.123,-219.875]},g=new Geo(geo),red=Array(w*h).fill(0);
 for(let j=0;j<h;j++)for(let i=0;i<w;i++)if((i*31+j*17+n)%19===0||i===Math.floor(w/2)||j===Math.floor(h/2))red[j*w+i]=[99,100,101,254,255][(i+j+n)%5];
 const seeds=[];for(let i=0;i<(n%7)*3;i++)seeds.push([g.minX+(random()*1.5-.25)*g.W,g.minY+(random()*1.5-.25)*g.H]);
 if(n%3===0)seeds.push([g.cx,g.cy],[g.cx,g.cy]);if(n%4===0)seeds.push([NaN,NaN],[Infinity,0],[-Infinity,0]);
 const edge={a:[g.minX+g.W*.2,g.minY+g.H*.2],b:[g.minX+g.W*.8,g.minY+g.H*.8],nx:-Math.SQRT1_2,ny:Math.SQRT1_2,ha:0,hb:2,drop:2,wet:false,parapet:false,first:true,last:true};
 record('synthetic:'+n,geo,red,seeds,n%2?[edge]:[]);
}
const steps=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/steps.json.gz',root))));
for(const c of steps.cases){const [x0,y0,x1,y1]=c.box,geo={size:[x1-x0,y1-y0],origin:[-x0,-y0]},w=Math.ceil(geo.size[0]*2),h=Math.ceil(geo.size[1]*2);
 record('actual-step:'+c.name,geo,Array(w*h).fill(0),[[x0+.25,y0+.25],[(x0+x1)/2,(y0+y1)/2]],c.edges);
}
const f={source:'Unmodified tileWorker.tileGrid after supplied raw red painting, unmodified actual Geo/Grid and stampEdges. No fake native world readiness.',hashes:Object.fromEntries(Object.entries(sources).map(([p,s])=>[p,createHash('sha256').update(s).digest('hex')])),node:process.versions.node,cases};
writeFileSync(new URL('rust/tests/fixtures/grid-flood.json.gz',root),gzipSync(JSON.stringify(f)));
console.log(`Recorded ${cases.length} source grids / ${cases.reduce((n,c)=>n+c.cells.length,0)} cells`);
