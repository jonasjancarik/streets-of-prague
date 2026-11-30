// CPU-only reference: execute unmodified source facade producers in pinned Chrome.
// Synthetic wall positions/ground/sky are explicit inputs, not a native tile producer.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync,gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {chromium} from 'playwright';
import ts from 'typescript';
const root=new URL('../',import.meta.url),sources={},hash=b=>createHash('sha256').update(b).digest('hex');
function source(path){const s=readFileSync(new URL(path,root),'utf8');sources[path]=s;return ts.createSourceFile(path,s,ts.ScriptTarget.Latest,true);}
function program(ast){return ts.transpileModule(ast.statements.filter(n=>!ts.isImportDeclaration(n)).map(n=>n.getText(ast)).join('\n').replaceAll('export ','').replaceAll('import.meta.env.BASE_URL',"''"),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;}
const facade=program(source('src/facades.ts')),pipe=program(source('src/map/rainpipe.ts')),wall=program(source('src/map/streetFacade.ts'));
const names=['baysOf','wallLength','BLANK','F_SURFACE','F_GROUND','F_STOREY','STOREY_FIT','F_UP','F_DOOR','F_WALL','F_MOD','F_ELEVATION','F_PANEL','F_STREET_WIDTH','SHOPFRONTS','LOOK','STYLE','DOOR_PLATES','PLAQUE','FLOWERS'];
const finishes=source('src/facadeFinishes.ts');
const finishProgram=program(finishes).replaceAll('import.meta.env.BASE_URL',"''");
const sign=finishes.statements.find(n=>ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>d.name.getText(finishes)==='SIGN_WORDS')).getText(finishes).replace('export ','');
const openings=JSON.parse(readFileSync(new URL('src/map/facadeOpenings.json',root))),caps=JSON.parse(readFileSync(new URL('src/map/facadeCaps.json',root)));
const three=readFileSync(new URL(import.meta.resolve('three').replace(/three\.module\.js$/,'three.core.js')),'utf8');
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer']});
try{
 const page=await browser.newPage();await page.route('**/*',r=>r.abort());
 await page.evaluate(async code=>{globalThis.sourceThree=await import('data:text/javascript;base64,'+code);},Buffer.from(three).toString('base64'));
 const cases=[];
 for(let style=0;style<5;style++)for(const passage of [false,true])for(const rotated of [false,true]){
  const input={style,passage,rotated,origin:rotated?[531.123,-833.999]:[0,0],width:12,height:13,sky:.63};
  const result=await page.evaluate(({facade,pipe,wall,sign,names,openings,caps,input})=>{
   const THREE=globalThis.sourceThree;
   const f=new Function('THREE','proj4',facade+';return {facadeCoords,finishWalls,paintWalls,pack: {'+names.join(',')+'}};')(THREE,()=>{throw Error('unexpected projection');});
   const rainpipe=new Function(pipe+';return rainpipe;')(),SIGN_WORDS=new Function(sign+';return SIGN_WORDS;')();
   const run=new Function('THREE',...names.map(n=>n==='F_SURFACE'?'S':n),'openings','caps','rainpipe','SIGN_WORDS',wall+';return {buildStreetWall,packStreetWalls};')(THREE,...names.map(n=>f.pack[n]),openings,caps,rainpipe,SIGN_WORDS);
   const p=[],ground=(x,y)=>input.rotated?.012*x-.009*y:0;
   const rect=(x0,y0,x1,y1)=>{for(const[x,y]of[[x0,y0],[x1,y0],[x1,y1],[x0,y0],[x1,y1],[x0,y1]]){
    const a=input.rotated?.71:0,wx=input.origin[0]+x*Math.cos(a),wz=input.origin[1]+x*Math.sin(a);
    p.push(wx,y+ground(wx,-wz),wz);
   }};
   if(input.passage){rect(0,0,5,13);rect(5,3,7,13);rect(7,0,12,13);}else rect(0,0,12,13);
   const position=Float32Array.from(p),lines=[],fac=f.facadeCoords(position,ground,()=>input.style,lines);
   const original=new THREE.Color('#a89d88'),base=()=>[168,157,136],color=Float32Array.from(p.map((_,i)=>[original.r,original.g,original.b][i%3]));
   f.finishWalls(position,fac,lines,base);f.paintWalls(position,color,fac,base);
   const arrays={position,color,facade:fac,shops:Float32Array.from([2,1,4]),plaques:Float32Array.from([3,1.8,0])},sky=new Float32Array(position.length/3).fill(input.sky);
   const packed=run.packStreetWalls(fac,lines),groups=[];
   for(let k=0;k<packed.length;){const n=packed[k++];groups.push(run.buildStreetWall(arrays,sky,packed.subarray(k,k+n)));k+=n;}
   const bits=a=>Array.from(new Uint32Array(a.buffer,a.byteOffset,a.length));
   return {groups:groups.map(g=>g&&Object.fromEntries(Object.entries(g).map(([k,v])=>[k,bits(v)]))),input_bits:{position:bits(position),color:bits(color),facade:bits(fac),sky:bits(sky)},packed:Array.from(packed)};
  },{facade,pipe,wall,sign,names,openings,caps,input});
  cases.push({name:`style${style}:passage${passage}:rotated${rotated}`,input,...result});
 }
 const texture=await page.evaluate(async code=>{
  const T=globalThis.sourceThree,requests=[];
  class Loader {load(url,ready){requests.push(url);ready(new T.Texture());}async loadAsync(url){requests.push(url);return new T.Texture();}}
  const s=new Function('THREE',code+';return {loadFacadeFinishes,facadeFinishes};')({...T,TextureLoader:Loader});
  s.loadFacadeFinishes();await new Promise(r=>setTimeout(r,0));const t=s.facadeFinishes.plaster;
  return {requests,width:640,height:640,wrap_s:t.wrapS,wrap_t:t.wrapT,flip_y:t.flipY,anisotropy:t.anisotropy,mag:t.magFilter,min:t.minFilter,color_space:t.colorSpace,premultiply_alpha:t.premultiplyAlpha,generate_mipmaps:t.generateMipmaps};
 },finishProgram);
 const value={source:'Actual facadeCoords + finishWalls + paintWalls + packStreetWalls + complete buildStreetWall, unmodified functions, Three r187; synthetic explicit geometry/ground/sky. Float32 bit arrays. Actual loadFacadeFinishes with source Three Texture defaults, intercepted image loader only, BASE_URL empty. No game/GPU.',browser:browser.version(),node:process.versions.node,hashes:Object.fromEntries(Object.entries(sources).map(([p,s])=>[p,hash(s)])),three_core_sha256:hash(three),texture,cases};
 const bytes=Buffer.from(JSON.stringify(value));if(bytes.length>64*1024*1024)throw Error('fixture inflation cap '+bytes.length);
 const output=new URL('rust/tests/fixtures/building-stone.json.gz',root);
 if(process.argv.includes('--check')){if(!gunzipSync(readFileSync(output)).equals(bytes))throw Error('executed source fixture differs; do not silently repin');}
 else writeFileSync(output,gzipSync(bytes));
 console.log(JSON.stringify({browser:browser.version(),cases:cases.length,vertices:cases.reduce((n,c)=>n+c.groups.reduce((n,g)=>n+(g?.position.length??0)/3,0),0),bytes:bytes.length}));
}finally{await browser.close();}
