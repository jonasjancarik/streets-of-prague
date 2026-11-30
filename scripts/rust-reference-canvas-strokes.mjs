// Actual Geo/fillPolys/strokeLines in pinned, GPU-disabled Chrome.
// Identity device Canvas, source miter10 and butt/square normal-width strokes.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
import {chromium} from 'playwright';
import ts from 'typescript';
const root=new URL('../',import.meta.url),hash=b=>createHash('sha256').update(b).digest('hex');
const source=readFileSync(new URL('src/map/geo.ts',root),'utf8'),ast=ts.createSourceFile('geo.ts',source,ts.ScriptTarget.Latest,true),methods=['Geo','ringPath','fillPolys','strokeLines'].map(name=>ast.statements.find(n=>n.name?.getText(ast)===name).getText(ast));
const js=ts.transpileModule(methods.join('\n').replaceAll('export ',''),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const cases=[];
const wide=process.argv.includes('--wide');
function add(name,width,height,geo,draws,metadata={}){
 const transform=p=>[Math.fround((p[0]+geo.origin[0])*2),Math.fround((geo.size[1]-(p[1]+geo.origin[1]))*2)];
 const device=draws.map(d=>d.kind==='fill'?{...d,polys:d.polys.map(p=>p.map(r=>r.map(transform)))}:{...d,lines:d.lines.map(r=>r.map(transform)),width:Math.fround(d.width)});
 cases.push({name,width,height,geo,draws,device,...metadata});
}
const geo={size:[32,32],origin:[531.123,833.999]},world=p=>[p[0]/2-geo.origin[0],geo.size[1]-p[1]/2-geo.origin[1]];
const rect=(x,y,w,h)=>[[x,y],[x+w,y],[x+w,y+h],[x,y+h]];
const shapes={
 horizontal:[[[8,32],[56,32]]],vertical:[[[32,8],[32,56]]],diagonal:[[[8.125,7.0625],[55.75,56.875]]],
 zero:[[[32,32],[32,32]]],point:[[[32,32]]],empty:[[]],
 'zero-three':[[[32,32],[32,32],[32,32]]],
 'zero-two-same':[[[32,32],[32,32]],[[32,32],[32,32]]],
 'zero-two-separated':[[[16,16],[16,16]],[[48,48],[48,48]]],
 'zero-plus-move':[[[16,16],[16,16]],[[48,48]]],
 'move-plus-zero':[[[16,16]],[[48,48],[48,48]]],
 'valid-plus-move':[[[16,16],[48,16]],[[8,48]]],
 'valid-plus-zero':[[[16,16],[48,16]],[[48,48],[48,48]]],
 'zero-plus-valid':[[[16,48],[16,48]],[[16,16],[48,16]]],
 'zero-first':[[[8,32],[8,32],[56,32]]], 'zero-last':[[[8,32],[56,32],[56,32]]],
 'zero-middle':[[[8,32],[32,16],[32,16],[56,32]]],
 'teeny-below':[[[8,32],[8+1/32768,32],[56,32]]], 'teeny-above':[[[8,32],[8+1/8192,32],[56,32]]],
 'teeny-alone':[[[32,32],[32+1/32768,32]]], 'teeny-pair':[[[32,32],[32+1/32768,32],[32+1/16384,32]]],
 reverse:[[[8,32],[56,32],[8,32]]],right:[[[8,8],[56,8],[56,56]]],
 'open-repeated-first':[[[12,12],[52,12],[52,52],[12,52],[12,12]]],
 crossing:[[[8,8],[56,56]],[[8,56],[56,8]]],
 connected:[[[8,32],[32,32]],[[32,32],[56,32]]],
 'clipped-end':[[[-16,32],[80,32]]], 'clipped-diagonal':[[[-20,-10],[80,70]]],
 'retrace-join':[[[8,8],[56,8],[32,32],[56,8],[56,56]]],
};
for(const width of (wide?[32.000004,35,42.2,48,64]:[1.0001,1.8,2,3,10,20,27,32]))for(const cap of ['butt','square'])for(const paint of ['black','white'])for(const[name,lines]of Object.entries(shapes)){
 const background={kind:'fill',paint:'white',polys:[[rect(0,0,64,64).map(world)]]};
 const stroke={kind:'stroke',paint,width,cap,lines:lines.map(r=>r.map(world))};
 add(`synthetic:${name}:${width}:${cap}:${paint}`,64,64,geo,paint==='black'?[background,stroke]:[stroke]);
}
for(const basis of [Math.acos(-.98),Math.acos(-1+1/4096),Math.acos(1-1/4096),Math.PI,0])for(const delta of [-1e-5,-1e-7,0,1e-7,1e-5])for(const sign of [-1,1])for(const cap of ['butt','square']){
 const angle=(basis+delta)*sign,lines=[[[8,32],[32,32],[32+24*Math.cos(angle),32+24*Math.sin(angle)]]];
 add(`join:${basis}:${delta}:${sign}:${cap}`,64,64,geo,[{kind:'stroke',paint:'white',width:wide?42.2:1.8,cap,lines:lines.map(r=>r.map(world))}]);
}
for(let i=0;i<16;i++)for(const cap of ['butt','square']){
 const a=i*Math.PI/13,rotate=([x,y])=>[32+(x-32)*Math.cos(a)-(y-32)*Math.sin(a),32+(x-32)*Math.sin(a)+(y-32)*Math.cos(a)];
 const lines=[[[8,32],[56,32]],[[32,8],[32,56]],[[8,8],[56,56]]].map(r=>r.map(p=>world(rotate(p))));
 const stroke={kind:'stroke',paint:'white',width:(wide?[35,42.2,48,64]:[1.8,2,27,32])[i%4],cap,lines};
 add(`combined:${i}:${cap}`,64,64,geo,[stroke]);add(`separate:${i}:${cap}`,64,64,geo,lines.map(line=>({...stroke,lines:[line]})));
}
for(const area of ['ujezd','centrum','praha']){
 const dir=new URL(`public/data/${area}_now/`,root),index=JSON.parse(readFileSync(new URL('index.json',dir))),selected=[index.tiles[0],index.tiles[Math.floor(index.tiles.length/3)],index.tiles[Math.floor(index.tiles.length*2/3)],index.tiles.at(-1)];
 let walls=0,passages=0,zero=false;
 const seen=new Set();
 for(const key of [...selected,...index.tiles]){
  if(walls>=4&&passages>=4&&(area!=='ujezd'||zero))break;
  const keyName=key[0]+'_'+key[1];if(seen.has(keyName))continue;seen.add(keyName);
  const tileFile=new URL(`tiles/${key[0]}_${key[1]}.json`,dir),bytes=readFileSync(tileFile),tile=JSON.parse(bytes),[x0,y0,x1,y1]=tile.box,g={size:[x1-x0,y1-y0],origin:[-x0,-y0]},width=Math.ceil(g.size[0]*2),height=Math.ceil(g.size[1]*2),metadata={area,tile:`${key[0]}_${key[1]}`,built:index.built,metadata_sha256:hash(bytes)};
  const background={kind:'fill',paint:'white',polys:[[[[x0,y0],[x1,y0],[x1,y1],[x0,y1]]]]};
  if(tile.walls?.length&&walls<4){add(`real-walls:${area}:${walls++}`,width,height,g,[{kind:'stroke',paint:'white',width:1.8,cap:'butt',lines:tile.walls.map(w=>w.pts)}],metadata);}
  if(tile.passages?.length&&passages<4){add(`real-passages:${area}:${passages++}`,width,height,g,[background,...tile.passages.map(p=>({kind:'stroke',paint:'black',width:p.w*2,cap:'square',lines:[p.pts]}))],metadata);}
  if(area==='ujezd'&&!zero)for(const wall of tile.walls??[])if(wall.pts.some((p,i)=>i&&p[0]===wall.pts[i-1][0]&&p[1]===wall.pts[i-1][1])){add('real-zero-wall',width,height,g,[{kind:'stroke',paint:'white',width:1.8,cap:'butt',lines:[wall.pts]}],metadata);zero=true;break;}
 }
}
if(wide){
 const furniture=readFileSync(new URL('src/map/furniture.ts',root),'utf8'),a=ts.createSourceFile('furniture.ts',furniture,ts.ScriptTarget.Latest,true);
 const body=a.statements.find(n=>n.name?.text==='furnitureInstances');let walkExpression,passageExpression;
 function visit(n){if(ts.isBinaryExpression(n)&&n.left.getText(a)==='ctx.lineWidth'){
  const text=n.right.getText(a);if(text.includes('e.width'))walkExpression=text;if(text.includes('p.w'))passageExpression=text;
 }ts.forEachChild(n,visit);}visit(body);
 if(!walkExpression||!passageExpression)throw Error('source furniture widths moved');
 const widthFor=(expression,name)=>new Function(name,'s',ts.transpileModule('return '+expression+';',{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText);
 const walkWidth=widthFor(walkExpression,'e'),passageWidth=widthFor(passageExpression,'p');
 for(const area of ['ujezd','centrum','praha']){
  const dir=new URL(`public/data/${area}_now/`,root),index=JSON.parse(readFileSync(new URL('index.json',dir)));let bestWalk,bestPassage;
  for(const key of index.tiles){const file=new URL(`tiles/${key[0]}_${key[1]}.json`,dir),bytes=readFileSync(file),tile=JSON.parse(bytes),[x0,y0,x1,y1]=tile.box,g={size:[x1-x0,y1-y0],origin:[-x0,-y0]};
   for(const [kind,entries,widthFn]of [['walk',tile.walk??[],walkWidth],['passage',tile.passages??[],passageWidth]])for(const e of entries){const width=widthFn(e,2),old=kind==='walk'?bestWalk:bestPassage;
    if(!old||width>old.width){const record={g,width,lines:[e.pts],metadata:{area,tile:`${key[0]}_${key[1]}`,built:index.built,metadata_sha256:hash(bytes),furniture_source_sha256:hash(Buffer.from(furniture)),width_expression:kind==='walk'?walkExpression:passageExpression}};if(kind==='walk')bestWalk=record;else bestPassage=record;}
   }
  }
  for(const [kind,b]of [['walk',bestWalk],['passage',bestPassage]])if(b){const width=Math.ceil(b.g.size[0]*2),height=Math.ceil(b.g.size[1]*2);add(`furniture-${kind}:${area}:${b.width}`,width,height,b.g,[{kind:'stroke',paint:'white',width:b.width,cap:'butt',lines:b.lines}],b.metadata);}
 }
}
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer']});
try{
 const page=await browser.newPage();await page.route('**/*',r=>r.abort());
 for(let start=0;start<cases.length;start+=16){const batch=cases.slice(start,start+16),images=await page.evaluate(({js,batch})=>{
  const {Geo,fillPolys,strokeLines}=new Function(js+';return {Geo,fillPolys,strokeLines};')();
  return batch.map(c=>{const canvas=new OffscreenCanvas(c.width,c.height),ctx=canvas.getContext('2d',{willReadFrequently:true}),geo=new Geo(c.geo);ctx.fillStyle='#000';ctx.fillRect(0,0,c.width,c.height);ctx.lineJoin='miter';ctx.miterLimit=10;for(const d of c.draws){if(d.kind==='fill'){ctx.fillStyle=d.paint==='white'?'#fff':'#000';fillPolys(ctx,geo,d.polys,2);}else{ctx.strokeStyle=d.paint==='white'?'#fff':'#000';ctx.lineCap=d.cap;ctx.lineWidth=d.width;strokeLines(ctx,geo,d.lines,2);}}const rgba=ctx.getImageData(0,0,c.width,c.height).data,red=[];for(let i=0;i<rgba.length;i+=4){if(rgba[i+3]!==255||rgba[i]!==rgba[i+1]||rgba[i]!==rgba[i+2])throw Error('opaque monochrome precondition');red.push(rgba[i]);}return red;});
 },{js,batch});batch.forEach((c,i)=>c.red=images[i]);}
 const value={source:'actual unmodified source Geo/fillPolys/strokeLines in pinned Chrome; source normal-width miter10 butt/square open strokes, opaque raw red bytes',source_sha256:hash(Buffer.from(source)),methods_sha256:hash(Buffer.from(methods.join('\n'))),browser:browser.version(),platform:process.platform,cases};
 const bytes=Buffer.from(JSON.stringify(value));if(bytes.length>64*1024*1024)throw Error('fixture byte cap '+bytes.length);
 writeFileSync(new URL(wide?'rust/tests/fixtures/canvas-wide-strokes.json.gz':'rust/tests/fixtures/canvas-strokes.json.gz',root),gzipSync(bytes));console.log(JSON.stringify({cases:cases.length,pixels:cases.reduce((n,c)=>n+c.red.length,0),decoded_bytes:bytes.length}));
}finally{await browser.close();}
