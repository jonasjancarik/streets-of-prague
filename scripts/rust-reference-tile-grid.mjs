// Actual complete source tileGrid on explicit land inputs. These data fixtures
// do not certify upstream landmark/building selection or native world readiness.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {chromium} from 'playwright';
import ts from 'typescript';
const root=new URL('../',import.meta.url),sources={};
function ast(path){const s=readFileSync(new URL(path,root),'utf8');sources[path]=s;return ts.createSourceFile(path,s,ts.ScriptTarget.Latest,true);}
function selected(a,functions,classes=[]){return a.statements.filter(n=>ts.isFunctionDeclaration(n)&&functions.includes(n.name?.text)||ts.isClassDeclaration(n)&&classes.includes(n.name?.text)).map(n=>n.getText(a)).join('\n');}
const geo=selected(ast('src/map/geo.ts'),['ringPath','fillPolys','strokeLines','clipLine'],['Geo','Grid']);
const worker=selected(ast('src/tileWorker.ts'),['tileGrid']),step=selected(ast('src/stepEdges.ts'),['stampEdges']),shed=selected(ast('src/map/sheds.ts'),['shedCorners']);
const program=ts.transpileModule(geo+'\n'+step+'\n'+shed+'\nconst RES=2;\n'+worker+'\nreturn {Geo,Grid,tileGrid,clipLine};',{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ES2022}}).outputText.replace(/\bexport\s+/g,'');
const cases=[];
for(const area of ['ujezd','centrum','praha']){
 const dir=new URL(`public/data/${area}_now/`,root),index=JSON.parse(readFileSync(new URL('index.json',dir))),best=Array(5).fill(null);
 for(const t of index.tiles){const key=`${t[0]}_${t[1]}`,bytes=readFileSync(new URL(`tiles/${key}.json`,dir)),m=JSON.parse(bytes),scores=[m.walls?.length??0,m.passages?.length??0,m.buildings.length,m.sheds?.length??0,m.areas?.water?.length??0];
  for(let i=0;i<scores.length;i++)if(!best[i]||scores[i]>best[i].score)best[i]={score:scores[i],key,m,hash:createHash('sha256').update(bytes).digest('hex')};
 }
 for(const {key,m,hash}of new Map(best.map(b=>[b.key,b])).values())for(const levels of [true,false]){
  const[x0,y0,x1,y1]=m.box,input={size:[x1-x0,y1-y0],origin:[-x0,-y0],areas:{water:m.areas.water??[],bridge:m.areas.bridge??[]},roads:{bridge:m.roads.bridge??[]},walls:m.walls??[],buildings:m.buildings.map(b=>({rings:b.rings})),sheds:m.sheds??[],passages:m.passages??[],levels};
  cases.push({name:`${area}:${key}:levels=${levels}`,area,built:index.built,metadata_sha256:hash,input,box:m.box,paths:[...(m.drive??[]),...(m.walk??[])].map(e=>e.pts),edges:[]});
 }
}
for(let i=0;i<64;i++){
 const w=[16,31,32,33,64,65][i%6],h=[31,16,33,64,65,32][i%6],x0=-531.123,y0=-219.875,box=[x0,y0,x0+w/2,y0+h/2],point=(u,v)=>[x0+u/2,y0+(h-v)/2],rect=(x,y,w,h)=>[[point(x,y),point(x+w,y),point(x+w,y+h),point(x,y+h)]];
 const input={size:[w/2,h/2],origin:[-x0,-y0],areas:{water:[rect(.1,.1,w*.48,h*.9)],bridge:[rect(0,h*.4,w,h*.2)]},roads:{bridge:[rect(w*.4,0,w*.2,h)]},buildings:[{rings:rect(w*.55,1,w*.4,h-2)}],walls:[{pts:[point(w*.2,1),point(w*.3,h/2),point(w*.2,h-1)]}],sheds:[[...point(w*.3,h*.8),i*Math.PI/17,2,3,1.8]],passages:[{pts:[point(w*.5,h*.6),point(w,h*.6)],w:[1,1.5,2,3][i%4]}],levels:i%2===0};
 cases.push({name:`synthetic:${i}`,input,box,paths:[[point(1,1),point(w-1,h-1)],[point(1,h-1),point(w-1,1)]],edges:[]});
}
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer']});
try{
 const page=await browser.newPage();await page.route('**/*',r=>r.abort());
 for(const c of cases){const result=await page.evaluate(({program,c})=>{
  const {Geo,Grid,tileGrid,clipLine}=new Function(program)(),geo=new Geo(c.input),seeds=[];
  // Exact source main seed interpolation (the caller's clipped raw drive/walk
  // paths); zero-length segments intentionally retain their NaN seed.
  for(const path of c.paths)for(const pts of clipLine(path,c.box))for(let i=0;i<pts.length-1;i++){
   const[ax,ay]=pts[i],[bx,by]=pts[i+1],n=Math.ceil(Math.hypot(bx-ax,by-ay)/3);
   for(let s=0;s<=n;s++)seeds.push(ax+((bx-ax)*s)/n,ay+((by-ay)*s)/n);
  }
  let red;const ObservedGrid=class extends Grid{constructor(g,res,paint){super(g,res,paint);red=Array.from(this.cells);}};
  // Bind only the observed constructor; tileGrid/paint/threshold/flood bodies
  // and all source geometry helpers remain unmodified.
  const run=new Function('Grid',program.replace('class Grid {','class UnusedGrid {'))(ObservedGrid).tileGrid;
  const grid=run(geo,c.input,Float64Array.from(seeds),c.edges);
  return{red,cells:Array.from(grid.cells),width:grid.w,height:grid.h,seeds:Array.from({length:seeds.length/2},(_,i)=>seeds.slice(i*2,i*2+2))};
 },{program,c});Object.assign(c,result);}
 const value={source:'Actual unmodified complete tileGrid, actual Geo/Grid/fillPolys/strokeLines/shedCorners/stampEdges; observed pre-threshold red; explicit raw-declared land-input fixtures, not effective-world provider proof',hashes:Object.fromEntries(Object.entries(sources).map(([p,s])=>[p,createHash('sha256').update(s).digest('hex')])),browser:browser.version(),node:process.versions.node,cases};
 const json=Buffer.from(JSON.stringify(value));if(json.length>64*1024*1024)throw Error('tile-grid fixture decoded cap');writeFileSync(new URL('rust/tests/fixtures/tile-grid.json.gz',root),gzipSync(json));
 console.log(`Recorded ${cases.length} complete source tile grids / ${cases.reduce((n,c)=>n+c.cells.length,0)} cells / ${json.length} decoded bytes`);
}finally{await browser.close();}
