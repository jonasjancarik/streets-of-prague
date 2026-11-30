// Actual source levelMask in a blank GPU-disabled Chromium CPU canvas. This
// expands the original level corpus; it does not start the game or measure FPS.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync,gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {chromium} from 'playwright';
import ts from 'typescript';
const root=new URL('../',import.meta.url),hash=b=>createHash('sha256').update(b).digest('hex');
const source=readFileSync(new URL('src/ground.ts',root),'utf8'),ast=ts.createSourceFile('ground.ts',source,ts.ScriptTarget.Latest,true);
const method=ast.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name?.text==='levelMask').getText(ast);
let resolution;for(const node of ast.statements)if(ts.isVariableStatement(node))for(const d of node.declarationList.declarations)if(d.name.getText(ast)==='DECK_RES')resolution=Number(d.initializer.getText(ast));
if(resolution!==2)throw Error('source deck resolution moved; review fixture inputs');
const js=ts.transpileModule(method.replace('export ',''),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const cases=[];
function add(name,box,polys,extra={}){
 const width=Math.ceil((box[2]-box[0])*resolution),height=Math.ceil((box[3]-box[1])*resolution);
 cases.push({name,box,width,height,polys,device:polys.map(p=>p.map(r=>r.map(([x,y])=>[Math.fround((x-box[0])*resolution),Math.fround((box[3]-y)*resolution)]))),...extra});
}
const old=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/levels.json.gz',root))));
for(const c of old.cases)c.structures.forEach((s,i)=>add(`original:${c.name}:${s.level}:${i}`,c.box,s.polys,{old_mask_sha256:hash(Uint8Array.from(c.masks[i]))}));
for(const area of ['ujezd','centrum','praha']){
 const dir=new URL(`public/data/${area}_now/`,root),index=JSON.parse(readFileSync(new URL('index.json',dir))),keys=index.terrain.structures??[];
 const selected=new Set(Array.from({length:4},(_,i)=>keys[Math.round(i*(keys.length-1)/3)]));let count=0;
 for(const key of [...selected,...keys]){
  if(count>=8)break;
  const path=new URL(`tiles/${key}.json`,dir),bytes=readFileSync(path),tile=JSON.parse(bytes);
  for(let n=0;n<Math.min(2,tile.structures.length)&&count<8;n++){
   const s=tile.structures[n];const name=`real:${area}:${key}:${s.level}:${n}`;if(cases.some(c=>c.name===name))continue;
   add(name,tile.box,s.polys,{area,built:index.built,tile:key,level:s.level,metadata_sha256:hash(bytes)});count++;
  }
 }
}
function device(name,width,height,polys){const box=[-531.123,-833.999,-531.123+width/2,-833.999+height/2];add(name,box,polys.map(p=>p.map(r=>r.map(([x,y])=>[box[0]+x/2,box[3]-y/2]))),{synthetic:true});}
const rect=(x,y,w,h)=>[[x,y],[x+w,y],[x+w,y+h],[x,y+h]];
const rotate=(p,a,cx,cy)=>p.map(([x,y])=>[cx+x*Math.cos(a)-y*Math.sin(a),cy+x*Math.sin(a)+y*Math.cos(a)]);
const regular=(n,r,cx,cy,step=1)=>Array.from({length:n},(_,i)=>{const a=(i*step%n)*Math.PI*2/n;return[cx+Math.cos(a)*r,cy+Math.sin(a)*r];});
for(const width of [15,31,32,33,64])for(const shift of [0,.001,.03125,.0625,.125,.249,.5,.999]){
 device(`rectangle:${width}:${shift}`,width,32,[[rect(shift,shift,width-2*shift,31.75-shift)]]);
 device(`thin-diagonal:${width}:${shift}`,width,32,[[[[.01,shift],[width-.01,31.5+shift],[width-.01,31.51+shift],[.01,shift+.01]]]]);
}
for(let i=0;i<32;i++){
 const width=[16,32,33,64][i%4],height=[16,33,32,64][i%4],cx=width/2,cy=height/2,a=i*Math.PI/17;
 device(`rotated-rectangle:${i}`,width,height,[[rotate(rect(-cx*.8,-cy*.3,cx*1.6,cy*.6),a,cx,cy)]]);
 device(`triangle:${i}`,width,height,[[rotate([[-cx*.83,-cy*.45],[cx*.76,-cy*.4],[cx*.19,cy*.9]],a,cx,cy)]]);
 device(`concave-notch:${i}`,width,height,[[rotate([[-cx*.9,-cy*.8],[cx*.9,-cy*.8],[cx*.9,cy*.8],[cx*.1,cy*.8],[cx*.1,-cy*.1],[-cx*.1,-cy*.1],[-cx*.1,cy*.8],[-cx*.9,cy*.8]],a,cx,cy)]]);
 device(`self-star:${i}`,width,height,[[regular(5,Math.min(cx,cy)*.94,cx,cy,2)]]);
 device(`bowtie:${i}`,width,height,[[rotate([[-cx*.8,-cy*.8],[cx*.8,cy*.8],[-cx*.8,cy*.8],[cx*.8,-cy*.8]],a,cx,cy)]]);
}
for(let i=0;i<48;i++){
 const width=[16,31,32,33,64,65][i%6],height=[31,16,32,64,33,65][i%6],cx=width/2,cy=height/2,offset=(i%8)/32;
 const outer=rect(1+offset,1+offset,width-2-2*offset,height-2-2*offset),hole=rect(cx*.5,cy*.5,cx,cy),island=rect(cx*.8,cy*.8,cx*.4,cy*.4);
 device(`hole:${i}`,width,height,[[outer,i%2?hole:hole.toReversed()]]);
 device(`nested-evenodd:${i}`,width,height,[[outer,hole,island]]);
 device(`overlapping-contours:${i}`,width,height,[[rect(.25,.25,cx+2,cy+2),rect(cx-2,cy-2,cx+1,cy+1)]]);
 device(`sequential-overlap:${i}`,width,height,[[rect(.25,.25,cx+2,cy+2)],[rect(cx-2,cy-2,cx+1,cy+1)]]);
}
for(let i=0;i<32;i++){
 const width=[16,32,33,64][i%4],height=width,cx=width/2,cy=height/2;
 device(`outside-clip:${i}`,width,height,[[rotate(rect(-cx*1.7,-cy*.7,cx*3.4,cy*1.4),i*Math.PI/19,cx,cy)]]);
 device(`retrace:${i}`,width,height,[[[[.1,.1],[width-.1,.1],[width-.1,height-.1],[.1,.1],[width-.1,height-.1],[width-.1,.1],[.1,.1]]]]);
 device(`collinear:${i}`,width,height,[[[[0,cy],[cx*.25,cy],[cx*.5,cy],[cx,cy],[width,cy],[cx,cy],[0,cy]]]]);
 device(`disjoint:${i}`,width,height,[[rect(.01,.01,cx*.8,cy*.8),rect(cx*1.1,cy*1.1,cx*.8,cy*.8)]]);
}
for(const [name,polys] of [['empty',[]],['empty-contours',[[[]]]],['point',[[[[5,5]]]]],['line',[[[[1,1],[9,9]]]]]])device(name,32,32,polys);
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer']});
try{
 const page=await browser.newPage();await page.route('**/*',r=>r.abort());
 for(let start=0;start<cases.length;start+=32){
  const batch=cases.slice(start,start+32),masks=await page.evaluate(({js,resolution,batch})=>{
   const run=new Function(`const DECK_RES=${resolution};`+js+';return levelMask;')();
   return batch.map(c=>Array.from(run(c.box,c.polys,1).cells));
  },{js,resolution,batch});batch.forEach((c,i)=>{c.cells=masks[i];if(c.old_mask_sha256&&hash(Uint8Array.from(c.cells))!==c.old_mask_sha256)throw Error('original source mask changed '+c.name);});
 }
 const value={source:'actual ground.ts levelMask, unmodified function body; white/evenodd/Canvas readback',source_sha256:hash(Buffer.from(source)),method_sha256:hash(Buffer.from(method)),browser:browser.version(),node:process.versions.node,platform:process.platform,resolution,cases,qualification:'CPU Canvas line masks only; original masks, additional actual map structures, convex/concave, holes, overlapping and retraced/self-intersecting contours, clipping, thin fractional edges and small Mask/large RLE bounds. No game, render visibility, movement, GPU or performance qualification.'};
 const encoded=Buffer.from(JSON.stringify(value));if(encoded.length>64*1024*1024)throw Error('fixture byte cap');
 writeFileSync(new URL('rust/tests/fixtures/canvas-masks.json.gz',root),gzipSync(encoded));
 console.log(`Recorded ${cases.length} actual source Canvas masks / ${cases.reduce((n,c)=>n+c.cells.length,0)} cells (${encoded.length} decoded bytes)`);
}finally{await browser.close();}
