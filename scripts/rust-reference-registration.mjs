// Source registrationAtlas Canvas2D only. No game, WebGL/WebGPU or GPU timing.
import{readFileSync,writeFileSync,mkdirSync}from'node:fs';
import{gzipSync}from'node:zlib';
import{createHash}from'node:crypto';
import{chromium}from'playwright';
import ts from'typescript';
import*as THREE from'three';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/registrationPlates.ts',root),'utf8');
const sourceBody=source.slice(source.indexOf('let numbers:'),source.indexOf('export function registrationFaces')).replace('export function','function');
const body=ts.transpileModule(sourceBody,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const cache=new URL('.codex-attachments/cache/registration-chrome/',root);mkdirSync(cache,{recursive:true});
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer'],env:{...process.env,TEMP:decodeURIComponent(cache.pathname).replace(/^\//,''),TMP:decodeURIComponent(cache.pathname).replace(/^\//,'')}});
try{
 const page=await browser.newPage();
 const result=await page.evaluate(body=>{
  // The texture wrapper does not affect source Canvas2D operations; actual
  // Three CanvasTexture defaults are captured separately in the Node process.
  const THREE={CanvasTexture:class{constructor(image){this.image=image;}},SRGBColorSpace:'srgb'};
  const texture=new Function('THREE',body+'\nreturn registrationAtlas();')(THREE),canvas=texture.image,ctx=canvas.getContext('2d');
  return{rgba:[...ctx.getImageData(0,0,canvas.width,canvas.height).data],png:canvas.toDataURL('image/png').split(',')[1],width:canvas.width,height:canvas.height,platform:navigator.platform,user_agent:navigator.userAgent,font:ctx.font,font_available:document.fonts.check(ctx.font),metrics:ctx.measureText('0123456789A').width};
 },body);
 const rgba=Buffer.from(result.rgba),png=Buffer.from(result.png,'base64');
 const defaults=new THREE.CanvasTexture({width:result.width,height:result.height});defaults.colorSpace=THREE.SRGBColorSpace;defaults.anisotropy=4;
 const hash=b=>createHash('sha256').update(b).digest('hex'),cells=Array.from({length:16},(_,cell)=>{let pixels=0;for(let y=0;y<64;y++)for(let x=cell*32;x<(cell+1)*32;x++){const i=(y*512+x)*4;if(rgba[i]!==255||rgba[i+1]!==255||rgba[i+2]!==255)pixels++;}return pixels;});
 if(!cells.slice(0,11).every(n=>n>50)||!cells.slice(11).every(n=>n===0))throw Error('source glyph cells invalid');
 mkdirSync(new URL('rust/crates/sop-render/assets/',root),{recursive:true});
 writeFileSync(new URL('rust/crates/sop-render/assets/registration.rgba.gz',root),gzipSync(rgba));
 writeFileSync(new URL('.codex-attachments/registration-atlas.png',root),png);
 writeFileSync(new URL('rust/tests/fixtures/registration-atlas.json',root),JSON.stringify({source_hash:hash(Buffer.from(source)),rgba_hash:hash(rgba),png_hash:hash(png),browser:browser.version(),platform:result.platform,user_agent:result.user_agent,font:result.font,font_available:result.font_available,metrics:result.metrics,width:result.width,height:result.height,rgba_bytes:rgba.length,cells,texture:{color_space:defaults.colorSpace,anisotropy:defaults.anisotropy,flip_y:defaults.flipY,wrap_s:defaults.wrapS,wrap_t:defaults.wrapT,min_filter:defaults.minFilter,mag_filter:defaults.magFilter,generate_mipmaps:defaults.generateMipmaps},qualification:'actual source Canvas2D body; CPU Chrome --disable-gpu; texture wrapper stub only; actual Three CanvasTexture defaults recorded separately'},null,2)+'\n');
 console.log(`Exported ${result.width}x${result.height} source Arial plate atlas, ${rgba.length} RGBA bytes; CPU Chrome ${browser.version()}`);
}finally{await browser.close();}
