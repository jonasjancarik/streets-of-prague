// Actual source ringPath closePath semantics in GPU-disabled Chrome.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
import {chromium} from 'playwright';
import ts from 'typescript';
const root=new URL('../',import.meta.url),hash=b=>createHash('sha256').update(b).digest('hex');
const source=readFileSync(new URL('src/map/geo.ts',root),'utf8'),ast=ts.createSourceFile('geo.ts',source,ts.ScriptTarget.Latest,true);
const methods=['Geo','ringPath','fillPolys'].map(name=>ast.statements.find(n=>n.name?.getText(ast)===name).getText(ast));
const js=ts.transpileModule(methods.join('\n').replaceAll('export ',''),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const cases=[],rect=(x,y,w,h)=>[[x,y],[x+w,y],[x+w,y+h],[x,y+h]];
function add(name,width,height,geo,draws,metadata={}){
 const point=p=>[Math.fround(p[0]+geo.origin[0]),Math.fround(geo.size[1]-(p[1]+geo.origin[1]))];
 const device=draws.map(d=>d.kind==='fill'?{...d,polys:d.polys.map(p=>p.map(r=>r.map(point)))}:{...d,rings:d.rings.map(r=>r.map(point)),width:Math.fround(d.width)});
 cases.push({name,width,height,geo,draws,device,...metadata});
}
const shapes={empty:[],point:[[[32,32]]],zero:[[[32,32],[32,32]]],line:[[[8,32],[56,32]]],
 triangle:[[[8.03125,4.0625],[58.125,15.0625],[28.09375,60.03125]]],
 rectangle:[rect(12.03125,10.0625,40.09375,38.03125)],thinrect:[rect(31.03125,4.0625,.125,56.03125)],
 repeated:[[[12,12],[52,12],[52,52],[12,52],[12,12]]],
 duplicates:[[[12,12],[12,12],[32,12],[52,12],[52,52],[12,52],[12,12],[12,12]]],
 bowtie:[[[8,8],[56,56],[8,56],[56,8]]],
 holes:[rect(6,6,52,52),rect(16,16,32,32).toReversed()],
 nested:[rect(6,6,52,52),rect(16,16,32,32)],
 overlap:[rect(6,6,36,36),rect(22,22,36,36)],
 clip:[rect(-8.03125,-4.0625,80.09375,72.03125)],
 cusp:[[[8,8],[56,8],[32,8],[56,56],[8,56]]],
 teeny:[[[8,8],[8+1/32768,8],[56,8],[56,56],[8,56],[8,8+1/32768]]],
 'zero-plus-valid':[[[32,32],[32,32]],rect(8,8,48,48)],
 'move-plus-valid':[[[32,32]],rect(8,8,48,48)],
 'separated-points':[[[16,16]],[[48,48]]],
};
for(const [name,rings]of Object.entries(shapes))for(const width of [1.0001,1.8,2,4,10,27,32])for(const red of [0,1,120,255])for(const reverse of [false,true]){
 const geo={size:[65,65],origin:[531.123,833.999]},world=p=>[p[0]-geo.origin[0],geo.size[1]-p[1]-geo.origin[1]],rs=rings.map(r=>(reverse?r.toReversed():r).map(world));
 add(`closed:${name}:${width}:${red}:${reverse}`,65,65,geo,[{kind:'fill',red:200,polys:[[rect(0,0,65,65).map(world)]]},{kind:'closed',red,width,rings:rs}]);
}
for(let i=0;i<100;i++){
 const n=[16,32,33,65][i%4],a=i*Math.PI/17,c=n/2,angle=Math.acos(-.98)+(i%5-2)*1e-6;
 const rotate=([x,y])=>[c+(x-c)*Math.cos(a)-(y-c)*Math.sin(a),c+(x-c)*Math.sin(a)+(y-c)*Math.cos(a)];
 const raw=[[[c*.15,c],[c,c],[c+Math.cos(angle)*c*.85,c+Math.sin(angle)*c*.85],[c*.6,c*.2]]].map(r=>r.map(rotate));
 const geo={size:[n,n],origin:[531.123,833.999]},world=p=>[p[0]-geo.origin[0],geo.size[1]-p[1]-geo.origin[1]];
 add(`closed-join:${i}`,n,n,geo,[{kind:'closed',red:120,width:[1.8,2,27,32][i%4],rings:raw.map(r=>r.map(world))}]);
}
for(const area of ['ujezd','centrum','praha']){
 const dir=new URL(`public/data/${area}_now/`,root),index=JSON.parse(readFileSync(new URL('index.json',dir))),wanted=new Set([index.tiles[0],index.tiles[Math.floor(index.tiles.length/3)],index.tiles[Math.floor(index.tiles.length*2/3)],index.tiles.at(-1)].map(k=>k[0]+'_'+k[1]));
 for(const key of index.tiles){const name=key[0]+'_'+key[1];if(!wanted.has(name))continue;const bytes=readFileSync(new URL(`tiles/${name}.json`,dir)),tile=JSON.parse(bytes),[x0,y0,x1,y1]=tile.box,geo={size:[x1-x0,y1-y0],origin:[-x0,-y0]},width=Math.ceil(geo.size[0]),height=Math.ceil(geo.size[1]),polys=tile.buildings.map(b=>b.rings),metadata={area,tile:name,built:index.built,metadata_sha256:hash(bytes)};
  const background={kind:'fill',red:2,polys:[[[[x0,y0],[x1,y0],[x1,y1],[x0,y1]]]]};
  add(`real-buildings:${area}:${name}`,width,height,geo,[background,{kind:'fill',red:0,polys},{kind:'closed',red:0,width:2,rings:polys.flat()}],metadata);
 }
}
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer']});
try{
 const page=await browser.newPage();await page.route('**/*',r=>r.abort());
 for(let start=0;start<cases.length;start+=16){const batch=cases.slice(start,start+16),images=await page.evaluate(({js,batch})=>{
  const {Geo,ringPath,fillPolys}=new Function(js+';return {Geo,ringPath,fillPolys};')();
  return batch.map(c=>{const canvas=new OffscreenCanvas(c.width,c.height),ctx=canvas.getContext('2d',{willReadFrequently:true}),geo=new Geo(c.geo);ctx.fillStyle='#000';ctx.fillRect(0,0,c.width,c.height);ctx.lineJoin='miter';ctx.miterLimit=10;ctx.lineCap='butt';for(const d of c.draws){if(d.kind==='fill'){ctx.fillStyle=`rgb(${d.red},0,0)`;fillPolys(ctx,geo,d.polys,1);}else{ctx.beginPath();ringPath(ctx,geo,d.rings,1);ctx.strokeStyle=`rgb(${d.red},0,0)`;ctx.lineWidth=d.width;ctx.stroke();}}const rgba=ctx.getImageData(0,0,c.width,c.height).data,red=[];for(let i=0;i<rgba.length;i+=4){if(rgba[i+3]!==255||rgba[i+1]!==0||rgba[i+2]!==0)throw Error('opaque red precondition');red.push(rgba[i]);}return red;});
 },{js,batch});batch.forEach((c,i)=>c.red=images[i]);}
 const value={source:'actual unmodified Geo/ringPath/fillPolys; explicit closePath per ring, fixed miter10, source res1 building outlines',source_sha256:hash(Buffer.from(source)),methods_sha256:hash(Buffer.from(methods.join('\n'))),browser:browser.version(),platform:process.platform,cases};
 const bytes=Buffer.from(JSON.stringify(value));if(bytes.length>64*1024*1024)throw Error('fixture inflation cap');
 writeFileSync(new URL('rust/tests/fixtures/canvas-closed.json.gz',root),gzipSync(bytes));console.log(JSON.stringify({cases:cases.length,pixels:cases.reduce((n,c)=>n+c.red.length,0),decoded_bytes:bytes.length}));
}finally{await browser.close();}
