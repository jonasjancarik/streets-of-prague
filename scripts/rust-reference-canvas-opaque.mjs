// Actual source Geo/ringPath/fillPolys on a blank GPU-disabled Chrome Canvas.
// Raw opaque black/white bytes only; no stroke approximation, game or FPS run.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync,gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {chromium} from 'playwright';
import ts from 'typescript';
const root=new URL('../',import.meta.url),hash=b=>createHash('sha256').update(b).digest('hex');
const source=readFileSync(new URL('src/map/geo.ts',root),'utf8'),ast=ts.createSourceFile('geo.ts',source,ts.ScriptTarget.Latest,true);
const names=['Geo','ringPath','fillPolys'],selected=names.map(name=>ast.statements.find(n=>n.name?.getText(ast)===name).getText(ast));
const js=ts.transpileModule(selected.join('\n').replaceAll('export ',''),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const base=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/canvas-masks.json.gz',root)))),cases=[];
function add(name,width,height,geo,draws,extra={}){
 const device=draws.map(d=>({paint:d.paint,polys:d.polys.map(p=>p.map(r=>r.map(([x,y])=>[Math.fround((x+geo.origin[0])*2),Math.fround((geo.size[1]-(y+geo.origin[1]))*2)])))}));
 cases.push({name,width,height,geo,draws,device,...extra});
}
const rect=(x,y,w,h)=>[[x,y],[x+w,y],[x+w,y+h],[x,y+h]];
const world=(rings,geo)=>rings.map(r=>r.map(([x,y])=>[x/2-geo.origin[0],geo.size[1]-y/2-geo.origin[1]]));
for(const c of base.cases){
 const geo={size:[c.box[2]-c.box[0],c.box[3]-c.box[1]],origin:[-c.box[0],-c.box[1]]};
 add('white:'+c.name,c.width,c.height,geo,[{paint:'white',polys:c.polys}]);
 const background=world([rect(0,0,c.width,c.height)],geo);
 add('black:'+c.name,c.width,c.height,geo,[{paint:'white',polys:[background]},{paint:'black',polys:c.polys}]);
}
for(let i=0;i<64;i++){
 const width=[16,31,32,33,64,65][i%6],height=[31,16,32,64,33,65][i%6],geo={size:[width/2,height/2],origin:[531.123,833.999]};
 const a=i*Math.PI/17,cx=width/2,cy=height/2;
 const rotated=rect(-cx*.9,-cy*.4,cx*1.8,cy*.8).map(([x,y])=>[cx+x*Math.cos(a)-y*Math.sin(a),cy+x*Math.sin(a)+y*Math.cos(a)]);
 const local=[rect(.03125,.0625,width-.0625,height-.125),rotated,rect(cx*.5+.001,cy*.5,cx,cy),rotated.toReversed(),rect(1,1,width-2,height-2)];
 const draws=local.map((ring,n)=>({paint:n%2?'black':'white',polys:[world([ring],geo)]}));
 // Every prefix is observed from the actual source, preventing final repaint
 // from concealing a byte error in an earlier command.
 for(let prefix=1;prefix<=draws.length;prefix++)add(`ordered:${i}:${prefix}`,width,height,geo,draws.slice(0,prefix));
}
for(const value of [0,1,7,8,99,100,101,127,128,247,248,254,255])for(const paint of ['white','black']){
 const width=16,height=8,geo={size:[8,4],origin:[531.123,833.999]},coverage=value===255?1:(value+.25)/255;
 const draw={paint,polys:[world([rect(1,1,10,coverage)],geo)]},background={paint:'white',polys:[world([rect(0,0,width,height)],geo)]};
 add(`threshold:${paint}:${value}`,width,height,geo,paint==='black'?[background,draw]:[draw]);
}
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer']});
try{
 const page=await browser.newPage();await page.route('**/*',r=>r.abort());
 for(let start=0;start<cases.length;start+=24){const batch=cases.slice(start,start+24),images=await page.evaluate(({js,batch})=>{
  const {Geo,fillPolys}=new Function(js+';return {Geo,fillPolys};')();
  return batch.map(c=>{const canvas=new OffscreenCanvas(c.width,c.height),ctx=canvas.getContext('2d',{willReadFrequently:true});ctx.imageSmoothingEnabled=false;ctx.fillStyle='#000';ctx.fillRect(0,0,c.width,c.height);const geo=new Geo(c.geo);for(const draw of c.draws){ctx.fillStyle=draw.paint==='white'?'#fff':'#000';fillPolys(ctx,geo,draw.polys,2);}const rgba=ctx.getImageData(0,0,c.width,c.height).data,red=[];for(let i=0;i<rgba.length;i+=4){if(rgba[i+3]!==255||rgba[i]!==rgba[i+1]||rgba[i]!==rgba[i+2])throw Error('opaque monochrome precondition');red.push(rgba[i]);}return red;});
 },{js,batch});batch.forEach((c,i)=>c.red=images[i]);}
 const value={source:'actual unmodified source Geo/ringPath/fillPolys; source tileGrid black initial fill, ordered white/black source-over fills; raw red readback, no strokes or threshold approximation',source_sha256:hash(Buffer.from(source)),methods_sha256:hash(Buffer.from(selected.join('\n'))),browser:browser.version(),platform:process.platform,cases};
 const bytes=Buffer.from(JSON.stringify(value));if(bytes.length>64*1024*1024)throw Error('fixture inflation cap');
 writeFileSync(new URL('rust/tests/fixtures/canvas-opaque.json.gz',root),gzipSync(bytes));
 console.log(JSON.stringify({cases:cases.length,pixels:cases.reduce((n,c)=>n+c.red.length,0),decoded_bytes:bytes.length,thresholds:[99,100,101].map(v=>cases.some(c=>c.name.startsWith('threshold:')&&c.red.includes(v)))}));
}finally{await browser.close();}
