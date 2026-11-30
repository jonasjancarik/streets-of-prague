// Independent actual-source input oracle for native correctness checks. Browser
// decode is GPU-disabled and completes before the native device instance opens.
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {chromium} from 'playwright';
import ts from 'typescript';
const root=new URL('../',import.meta.url);
function ast(path){const text=readFileSync(new URL(path,root),'utf8');return ts.createSourceFile(path,text,ts.ScriptTarget.Latest,true);}
function select(a,vars,funcs,classes=[]){return a.statements.filter(n=>ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>vars.includes(d.name.getText(a)))||ts.isFunctionDeclaration(n)&&funcs.includes(n.name?.text)||ts.isClassDeclaration(n)&&classes.includes(n.name?.text)).map(n=>n.getText(a)).join('\n');}
function compile(text){return ts.transpileModule(text,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ES2022}}).outputText.replace(/\bexport\s+/g,'');}
export async function sourceAmbienceInputs(map){
 const meta=JSON.parse(readFileSync(join(map,'footfall.json'))),png=readFileSync(join(map,'footfall.png'));
 const densityProgram=compile(select(ast('src/footfall.ts'),['QUIET','CROWDING','BUILT_UP_BUSY'],[],['Footfall']));
 const roadProgram=compile(select(ast('src/soundmix.ts'),['clamp','ROAD_NOISE','ROAD_NEAR','ROAD_FAR'],['roadNoise']));
 const tileAst=ast('src/tiles.ts'),around=tileAst.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='TileWorld').members.find(n=>ts.isMethodDeclaration(n)&&n.name.getText(tileAst)==='around').getText(tileAst);
 const Picker=new Function(compile('class Picker{'+around+'}')+';return Picker;')();
 const Season=new Function(compile(readFileSync(new URL('src/season.ts',root),'utf8'))+';return Season;')();
 const Footfall=new Function(densityProgram+';return Footfall;')(),roadNoise=new Function(roadProgram+';return roadNoise;')();
 const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer','--mute-audio']});let red;
 try{
  const page=await browser.newPage();await page.route('**/*',r=>r.abort());
  red=await page.evaluate(async({png,meta})=>{
   const blob=new Blob([Uint8Array.from(atob(png),c=>c.charCodeAt(0))],{type:'image/png'});
   const img=await createImageBitmap(blob,{colorSpaceConversion:'none',premultiplyAlpha:'none'});
   const [w,h]=meta.size,ctx=new OffscreenCanvas(w,h).getContext('2d',{willReadFrequently:true});
   ctx.drawImage(img,0,0);const px=ctx.getImageData(0,0,w,h).data;img.close();
   return Array.from({length:w*h},(_,i)=>px[i*4]);
  },{png:png.toString('base64'),meta});
 }finally{await browser.close();}
 const share=Float32Array.from(red,v=>(v/255)**2),density=new Footfall(share,...meta.size,meta.box,meta.cell);
 density.beyond=()=>{throw Error('source footprint requires unqualified countryside');};
 const index=JSON.parse(readFileSync(join(map,'index.json'))),available=new Set(index.tiles.map(t=>`${t[0]}_${t[1]}`));
 const picker=Object.assign(new Picker(),{T:index.tile,ox:index.origin[0],oy:index.origin[1],has:(i,j)=>available.has(`${i}_${j}`)}),tiles=new Map();
 return{
  spatial(x,y){const keys=picker.around(x,y,150),raw=keys.flatMap(k=>{if(!tiles.has(k))tiles.set(k,JSON.parse(readFileSync(join(map,`tiles/${k}.json`))));return tiles.get(k).drive??[];});return{busy:Math.max(0,Math.min(1,density.around(x,y,150)/.2)),road:roadNoise(raw,x,y)};},
  season(day){const s=new Season(new URLSearchParams({date:String(day)}));return[s.fresh,s.dry,s.cold];},
 };
}
