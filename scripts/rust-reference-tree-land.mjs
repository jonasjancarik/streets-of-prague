// Actual treeInstances Grid declarations in GPU-disabled Chrome; no placement
// algorithm is substituted, and this does not certify effective worker inputs.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {chromium} from 'playwright';
import ts from 'typescript';
const root=new URL('../',import.meta.url),sources={};
function ast(path){const s=readFileSync(new URL(path,root),'utf8');sources[path]=s;return ts.createSourceFile(path,s,ts.ScriptTarget.Latest,true);}
function selected(a,names){return a.statements.filter(n=>names.includes(n.name?.text)||ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>names.includes(d.name.getText(a)))).map(n=>n.getText(a)).join('\n');}
const g=ast('src/map/geo.ts'),v=ast('src/map/vegetation.ts'),w=ast('src/map/woodScatter.ts'),p=ast('src/map/pitches.ts');
const tree=v.statements.find(n=>n.name?.text==='treeInstances');
const declarations=tree.body.statements.filter(n=>ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>['d','grid','young'].includes(d.name.getText(v)))).map(n=>n.getText(v));
if(declarations.length!==3)throw Error('actual tree raster declarations moved');
const program=ts.transpileModule([
 selected(g,['Geo','Grid','ringPath','fillPolys','strokeLines']),selected(v,['CLEARING','SURVEYED']),
 selected(w,['WOOD']),selected(p,['PITCH_LOOKS','PITCH_KINDS']),
 `function raster(geo){${declarations.join('\n')};return {grid,young};} return {Geo,raster};`
].join('\n').replaceAll('export ',''),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const cases=[];
for(const area of ['ujezd','centrum','praha']){
 const dir=new URL(`public/data/${area}_now/`,root),index=JSON.parse(readFileSync(new URL('index.json',dir))),best=Array(5).fill(null);
 for(const t of index.tiles){const key=`${t[0]}_${t[1]}`,bytes=readFileSync(new URL(`tiles/${key}.json`,dir)),m=JSON.parse(bytes),scores=[Object.values(m.areas??{}).reduce((n,p)=>n+p.length,0),m.buildings.reduce((n,b)=>n+b.rings.flat().length,0),m.walls?.length??0,m.areas?.young_wood?.length??0,Object.keys(m.roads??{}).length];
  for(let i=0;i<scores.length;i++)if(!best[i]||scores[i]>best[i].score)best[i]={score:scores[i],key,m,hash:createHash('sha256').update(bytes).digest('hex')};
 }
 for(const {key,m,hash}of new Map(best.map(b=>[b.key,b])).values()){
  const[x0,y0,x1,y1]=m.box,input={size:[x1-x0,y1-y0],origin:[-x0,-y0],areas:m.areas,roads:Object.entries(m.roads),buildings:m.buildings.map(b=>({rings:b.rings})),walls:(m.walls??[]).map(w=>({pts:w.pts}))};
  cases.push({name:`${area}:${key}`,area,built:index.built,metadata_sha256:hash,input});
 }
}
const kinds=['field','dtm_yard','dtm_green','dtm_garden','dtm_wood','dtm_pitch','cover_grass','garden','lawn','park','meadow','verge','ipr_lawn','ipr_meadow','ipr_bed','ipr_shrubs','ipr_grove','orchard','wood','wood_clearing','worn','square','square_setts','square_asphalt','square_loose','pitch','pitch_site','pitch_tartan','pitch_sand','pitch_play','pitch_clay','pitch_grey','pitch_blue','pitch_green','pitch_red','pitch_turf','parking','no_trees','water','pool','bridge'];
for(const kind of [...kinds,'young_wood','unused']){
 const size=[16,16],origin=[531.123,833.999],world=([x,y])=>[x-origin[0],size[1]-y-origin[1]];
 const shape=[[[.03125,.0625],[15.9375,.25],[14.84375,15.90625],[.125,15.5]].map(world)];
 cases.push({name:`isolated:${kind}`,input:{size,origin,areas:{[kind]:[shape]},roads:[],buildings:[],walls:[]}});
}
for(let n=0;n<64;n++){
 const width=[16,31,32,33,64,65][n%6],height=[31,16,33,64,65,32][n%6],size=[width+(n%7===0?1e-13:0),height],origin=[531.123,833.999];
 const point=([x,y])=>[x-origin[0],size[1]-y-origin[1]],rect=(x,y,w,h)=>[[[x,y],[x+w,y],[x+w,y+h],[x,y+h]].map(point)];
 const areas={};for(let k=0;k<kinds.length;k++)areas[kinds[k]]=[rect((k%8)*width/8+.03125,(k%5)*height/5+.0625,width/3,height/4)];
 if(n%3!==0)areas.young_wood=[rect(-1,1.0625,width*.6,height*.8),rect(width*.7,-1,width*.2,height+2)];
 const buildings=[{rings:rect(width*.1,height*.2,width*.6,height*.5).concat(rect(width*.2,height*.3,width*.2,height*.1))}];
 if(n%4===0)buildings.push({rings:rect(width*.3,height*.6,.0625,height*.2)});
 cases.push({name:`synthetic:${n}`,input:{size,origin,areas,roads:[['2',[rect(width*.1,0,.84375,height)]],['1',[rect(0,height*.3,width,.71875)]],['unknown',[rect(-1,0,1.0625,height)]]],buildings,walls:[{pts:[[0,height*.9],[width*.5,height*.3],[width,height*.9]].map(point)},{pts:[[width*.9,-1],[width*.9,height+1]].map(point)}]}});
}
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer']});
try{
 const page=await browser.newPage();await page.route('**/*',r=>r.abort());
 for(const c of cases){
  // Source Object.keys applies JavaScript integer-key ordering before drawing.
  c.input.roads=Object.entries(Object.fromEntries(c.input.roads));
  Object.assign(c,await page.evaluate(({program,input})=>{
  const {Geo,raster}=new Function(program)(),d={...input,roads:Object.fromEntries(input.roads)},r=raster(new Geo(d));
  return {width:r.grid.w,height:r.grid.h,land:Array.from(r.grid.cells),young:r.young?Array.from(r.young.cells):null};
 },{program,input:c.input}));}
 const fixture={source:'Actual unmodified treeInstances d/grid/young declarations, Geo/Grid/fillPolys/strokeLines and source constants; explicit raw-declared inputs, not effective-world proof',hashes:Object.fromEntries(Object.entries(sources).map(([p,s])=>[p,createHash('sha256').update(s).digest('hex')])),browser:browser.version(),node:process.versions.node,cases};
 const bytes=Buffer.from(JSON.stringify(fixture));if(bytes.length>64*1024*1024)throw Error('tree land fixture decoded cap');
 writeFileSync(new URL('rust/tests/fixtures/tree-land.json.gz',root),gzipSync(bytes));
 console.log(JSON.stringify({cases:cases.length,cells:cases.reduce((n,c)=>n+c.land.length+(c.young?.length??0),0),decoded_bytes:bytes.length}));
}finally{await browser.close();}
