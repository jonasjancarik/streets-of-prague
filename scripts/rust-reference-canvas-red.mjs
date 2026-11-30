// Actual Geo/fillPolys/strokeLines in GPU-disabled Chrome. No game/FPS run.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
import {chromium} from 'playwright';
import ts from 'typescript';
const root=new URL('../',import.meta.url),hash=b=>createHash('sha256').update(b).digest('hex');
const source=readFileSync(new URL('src/map/geo.ts',root),'utf8'),ast=ts.createSourceFile('geo.ts',source,ts.ScriptTarget.Latest,true);
const methods=['Geo','ringPath','fillPolys','strokeLines'].map(name=>ast.statements.find(n=>n.name?.getText(ast)===name).getText(ast));
const js=ts.transpileModule(methods.join('\n').replaceAll('export ',''),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const cases=[],labels=[0,1,2,5,40,60,90,100,120,140,150,170,180,200,255];
const rect=(x,y,w,h)=>[[x,y],[x+w,y],[x+w,y+h],[x,y+h]];
function add(name,width,height,res,deviceDraws){
 const geo={size:[width/res,height/res],origin:[531.123,833.999]},world=p=>[p[0]/res-geo.origin[0],geo.size[1]-p[1]/res-geo.origin[1]];
 const draws=deviceDraws.map(d=>d.kind==='fill'?{...d,polys:d.polys.map(p=>p.map(r=>r.map(world)))}:{...d,lines:d.lines.map(r=>r.map(world))});
 const device=draws.map(d=>{const transform=p=>[Math.fround((p[0]+geo.origin[0])*res),Math.fround((geo.size[1]-(p[1]+geo.origin[1]))*res)];return d.kind==='fill'?{...d,polys:d.polys.map(p=>p.map(r=>r.map(transform)))}:{...d,lines:d.lines.map(r=>r.map(transform)),width:Math.fround(d.width)};});
 cases.push({name,width,height,res,geo,draws,device});
}
for(let red=0;red<256;red++)for(let shape=0;shape<4;shape++){
 const width=[16,32,33,65][shape],height=[8,33,32,65][shape],background=(red*73+19)&255;
 const ring=[rect(1.03125,1.0625,width-2.125,.84375),[[1.125,1.0625],[width-1.875,2.09375],[width*.57,height-1.03125]],[[width*.49,-4],[width*.51,-3],[width*.52,height+4]],[[1,1],[width-1,height-1],[1,height-1],[width-1,1]]][shape];
 add(`channel:${red}:${shape}`,width,height,shape%2+1,[{kind:'fill',red:background,polys:[[rect(0,0,width,height)]]},{kind:'fill',red,polys:[[ring]]}]);
}
for(const red of labels)for(const coverage of [1,7,8,99,100,101,127,128,247,248,254,255]){
 add(`coverage:${red}:${coverage}`,16,8,1,[{kind:'fill',red:200,polys:[[rect(0,0,16,8)]]},{kind:'fill',red,polys:[[rect(1,1,10,coverage===255?1:(coverage+.25)/255)]]}]);
}
for(const red of labels)for(const cap of ['butt','square'])for(const width of [1.0001,1.8,2,27,32]){
 add(`stroke:${red}:${cap}:${width}`,65,65,1,[{kind:'fill',red:90,polys:[[rect(0,0,65,65)]]},{kind:'stroke',red,cap,width,lines:[[[-4,2.03125],[31.8125,31.90625],[50.0625,4.03125],[32.0625,60.03125]],[[1.125,63.84375],[65.03125,1.09375]]]}]);
}
for(let i=0;i<48;i++){
 const n=[16,32,33,65][i%4],a=i*Math.PI/19,rotate=p=>{const x=p[0]-n/2,y=p[1]-n/2;return[n/2+x*Math.cos(a)-y*Math.sin(a),n/2+x*Math.sin(a)+y*Math.cos(a)];};
 const draws=[0,1,2,3,4].map(k=>({kind:'fill',red:labels[(i+k*5)%labels.length],polys:[[rect(k*.03125,k*.0625,n-k*.5,n-k*.25).map(rotate)]]}));
 for(let prefix=1;prefix<=draws.length;prefix++)add(`ordered:${i}:${prefix}`,n,n,1,draws.slice(0,prefix));
}
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer']});
try{
 const page=await browser.newPage();await page.route('**/*',r=>r.abort());
 for(let start=0;start<cases.length;start+=24){const batch=cases.slice(start,start+24),images=await page.evaluate(({js,batch})=>{
  const {Geo,fillPolys,strokeLines}=new Function(js+';return {Geo,fillPolys,strokeLines};')();
  return batch.map(c=>{const canvas=new OffscreenCanvas(c.width,c.height),ctx=canvas.getContext('2d',{willReadFrequently:true}),geo=new Geo(c.geo);ctx.fillStyle='#000';ctx.fillRect(0,0,c.width,c.height);ctx.lineJoin='miter';ctx.miterLimit=10;for(const d of c.draws){const color=`rgb(${d.red},0,0)`;if(d.kind==='fill'){ctx.fillStyle=color;fillPolys(ctx,geo,d.polys,c.res);}else{ctx.strokeStyle=color;ctx.lineWidth=d.width;ctx.lineCap=d.cap;strokeLines(ctx,geo,d.lines,c.res);}}const rgba=ctx.getImageData(0,0,c.width,c.height).data,red=[];for(let i=0;i<rgba.length;i+=4){if(rgba[i+3]!==255||rgba[i+1]!==0||rgba[i+2]!==0)throw Error('opaque red precondition');red.push(rgba[i]);}return red;});
 },{js,batch});batch.forEach((c,i)=>c.red=images[i]);}
 const value={source:'actual unmodified Geo/ringPath/fillPolys/strokeLines; opaque rgb(red,0,0) over opaque black, raw bytes; no categorical threshold',source_sha256:hash(Buffer.from(source)),methods_sha256:hash(Buffer.from(methods.join('\n'))),browser:browser.version(),platform:process.platform,labels,cases};
 const bytes=Buffer.from(JSON.stringify(value));if(bytes.length>64*1024*1024)throw Error('fixture inflation cap');
 writeFileSync(new URL('rust/tests/fixtures/canvas-red.json.gz',root),gzipSync(bytes));console.log(JSON.stringify({cases:cases.length,pixels:cases.reduce((n,c)=>n+c.red.length,0),decoded_bytes:bytes.length}));
}finally{await browser.close();}
