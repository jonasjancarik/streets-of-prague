// Root-owned, serialized GPU correctness probe. No game, shader or timing scene.
// This script DOES use the GPU. The presentation lane prepares it but never runs it.
import {chromium} from 'playwright';
import ts from 'typescript';
import {readFileSync,writeFileSync,mkdirSync,existsSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {resolve,sep} from 'node:path';
import {createHash} from 'node:crypto';
import {gunzipSync} from 'node:zlib';
const args=process.argv.slice(2);
if(!args.includes('--gpu-authorized'))throw Error('GPU correctness probe requires root-owned serialized device authorization (--gpu-authorized).');
const root=new URL('../',import.meta.url),three=new URL('../',import.meta.resolve('three')),hash=b=>createHash('sha256').update(b).digest('hex');
const outIndex=args.indexOf('--out'),out=outIndex<0?fileURLToPath(new URL('.codex-attachments/cache/sky-upload-proof/',root)):resolve(args[outIndex+1]);mkdirSync(out,{recursive:true});
const bank=readFileSync(new URL('public/cloud-bank.webp',root)),originalHash=hash(bank);
if(originalHash!=='8965791cf3e1b243e026abcfccf59cc3f7b95d2d0f3178865a7254ae70a196d7')throw Error('Source WebP version changed; do not reuse this reference qualification.');
const cloudSource=readFileSync(new URL('src/cloudBank.ts',root),'utf8');
if(!cloudSource.includes('import.meta.env.BASE_URL'))throw Error('source cloudBank BASE_URL boundary moved');
const cloudModule=ts.transpileModule(cloudSource.replace('import.meta.env.BASE_URL',JSON.stringify('/')),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ES2022}}).outputText;
const browser=await chromium.launch({channel:'chrome',headless:true});
try {
 const cdp=await browser.newBrowserCDPSession(),version=await cdp.send('Browser.getVersion');
 if(browser.version()!=='158.0.8127.89'||version.revision!=='@1de57fa19722fa6d6841d4f596c394d015580656')throw Error('Reference Chrome baseline changed; qualify a new version explicitly.');
 const page=await browser.newPage();
 await page.route('http://localhost/**',async route=>{
  const url=new URL(route.request().url());
  if(url.pathname==='/cloud-bank.webp')return route.fulfill({contentType:'image/webp',body:bank});
  if(url.pathname==='/cloudBank.js')return route.fulfill({contentType:'application/javascript',body:cloudModule});
  if(url.pathname.startsWith('/three/')){
   const base=fileURLToPath(three),path=resolve(base,decodeURIComponent(url.pathname.slice(7)));
   if(!path.startsWith(base.endsWith(sep)?base:base+sep)||!path.endsWith('.js'))throw Error('unexpected Three module path');
   return route.fulfill({contentType:'application/javascript',body:readFileSync(path)});
  }
  if(url.pathname!=='/'&&url.pathname!=='/favicon.ico')throw Error('unexpected oracle URL '+url.href);
  return route.fulfill({contentType:'text/html',body:'<!doctype html><title>Source sky upload correctness</title><script type="importmap">{"imports":{"three":"/three/build/three.module.js"}}</script>'});
 });
 await page.goto('http://localhost/');
 const result=await page.evaluate(async()=>{
  const cloud=await import('/cloudBank.js');
  const ready=new Promise(resolve=>cloud.onCloudBank(resolve));cloud.wantCloudBank();
  const map=await Promise.race([ready,new Promise((_,reject)=>setTimeout(()=>reject(Error('source cloudBank callback did not become ready')),30000))]);
  const textureUtils=await import('/three/src/renderers/webgpu/utils/WebGPUTextureUtils.js');
  if(!(map.image instanceof HTMLImageElement)||map.image.width!==2760||map.image.height!==1610||map.flipY||map.premultiplyAlpha||map.generateMipmaps||map.colorSpace!=='')throw Error('actual source cloud bank state differs');
  const adapter=await navigator.gpu?.requestAdapter({powerPreference:'high-performance'});if(!adapter)throw Error('no real WebGPU adapter');
  if(adapter.info.isFallbackAdapter)throw Error('fallback GPU adapter is not this native/reference proof');
  if(adapter.limits.maxTextureDimension2D<2760)throw Error('reference adapter cannot fit source bank');
  const device=await adapter.requestDevice();
  const format=textureUtils.getFormat(map,device);if(format!=='rgba8unorm')throw Error('source bank GPU format differs: '+format);
  const width=2760,height=1610,row=width*4,padded=Math.ceil(row/256)*256;
  const texture=device.createTexture({label:'source HTMLImage cloud bank byte proof',size:[width,height,1],format,mipLevelCount:1,usage:GPUTextureUsage.COPY_DST|GPUTextureUsage.COPY_SRC|GPUTextureUsage.TEXTURE_BINDING|GPUTextureUsage.RENDER_ATTACHMENT});
  const buffer=device.createBuffer({label:'source bank exact padded readback',size:padded*height,usage:GPUBufferUsage.COPY_DST|GPUBufferUsage.MAP_READ});
  let observed,caught;device.pushErrorScope('validation');
  const instrumented={queue:{copyExternalImageToTexture:(source,destination,size)=>{
   observed={html_image:source.source===map.image,flip_y:source.flipY,premultiplied_alpha:destination.premultipliedAlpha,color_space:destination.colorSpace,mip_level:destination.mipLevel,origin_z:destination.origin.z,width:size.width,height:size.height};
   try{device.queue.copyExternalImageToTexture(source,destination,size);}catch(e){caught=String(e);throw e;}
  }}};
  // Execute the actual Three187 upload method and its actual reusable descriptors.
  textureUtils.default.prototype._copyImageToTexture.call({backend:{device:instrumented}},map.image,texture,{size:{width,height}},0,map.flipY,map.premultiplyAlpha);
  if(caught)throw Error('source Three upload caught: '+caught);
  if(!observed?.html_image||observed.flip_y||observed.premultiplied_alpha||observed.color_space!=='srgb')throw Error('actual source copy flags differ');
  const encoder=device.createCommandEncoder();encoder.copyTextureToBuffer({texture},{buffer,bytesPerRow:padded,rowsPerImage:height},[width,height,1]);device.queue.submit([encoder.finish()]);await buffer.mapAsync(GPUMapMode.READ);
  const bytes=new Uint8Array(buffer.getMappedRange()),rgba=new Uint8Array(row*height);for(let y=0;y<height;y++)rgba.set(bytes.subarray(y*padded,y*padded+row),y*row);
  buffer.unmap();const error=await device.popErrorScope();if(error)throw Error(error.message);
  const bitmap=await createImageBitmap(map.image,{premultiplyAlpha:'none',colorSpaceConversion:'default',imageOrientation:'none'}),frame=new VideoFrame(bitmap,{timestamp:0,alpha:'keep'}),candidate=new Uint8Array(frame.allocationSize({format:'RGBA',colorSpace:'srgb'}));await frame.copyTo(candidate,{format:'RGBA',colorSpace:'srgb'});frame.close();bitmap.close();
  const base64=bytes=>{let s='';for(let i=0;i<bytes.length;i+=16384)s+=String.fromCharCode(...bytes.subarray(i,i+16384));return btoa(s);};
  const metadata={platform:navigator.platform,user_agent:navigator.userAgent,adapter:{vendor:adapter.info.vendor,architecture:adapter.info.architecture,device:adapter.info.device,description:adapter.info.description,isFallbackAdapter:adapter.info.isFallbackAdapter},device_limits:{maxTextureDimension2D:device.limits.maxTextureDimension2D,maxBufferSize:device.limits.maxBufferSize},width,height,row_bytes:row,padded_row_bytes:padded,readback_bytes:padded*height,format,observed,source_sampler:{wrap_s:map.wrapS,wrap_t:map.wrapT,min:map.minFilter,mag:map.magFilter,mips:map.generateMipmaps,flip_y:map.flipY,premultiply_alpha:map.premultiplyAlpha,color_space:map.colorSpace,anisotropy:map.anisotropy},bank_ready:cloud.BANK_READY.value};
  texture.destroy();buffer.destroy();device.destroy();return{metadata,rgba:base64(rgba),candidate:base64(candidate)};
 });
 const rgba=Buffer.from(result.rgba,'base64'),candidate=Buffer.from(result.candidate,'base64');if(rgba.length!==17774400||candidate.length!==rgba.length)throw Error('readback byte length mismatch');
 function comparison(b){if(b.length!==rgba.length)throw Error('comparison dimensions differ');const changed=[0,0,0,0],max=[0,0,0,0];for(let i=0;i<b.length;i++){let e=Math.abs(b[i]-rgba[i]),c=i%4;if(e)changed[c]++;max[c]=Math.max(max[c],e);}return{sha256:hash(b),changed,max};}
 const comparisons={unpremultiplied_image_bitmap:comparison(candidate)};
 for(const kind of['webcodecs','canvas']){const path=new URL(`.codex-attachments/cache/sky-textures-chrome/${kind}.rgba.gz`,root);if(existsSync(path))comparisons[kind]=comparison(gunzipSync(readFileSync(path)));}
 const sources={};for(const path of['src/cloudBank.ts','src/webgpu/dome.ts'])sources[path]=hash(readFileSync(new URL(path,root)));for(const path of['src/renderers/webgpu/utils/WebGPUTextureUtils.js','src/renderers/webgpu/descriptors/GPUCopyExternalImageDestInfo.js','src/loaders/TextureLoader.js','src/loaders/ImageLoader.js','package.json'])sources['three/'+path]=hash(readFileSync(new URL(path,three)));
 const evidence={version,...result.metadata,source_webp_sha256:originalHash,rgba_sha256:hash(rgba),rgba_bytes:rgba.length,source_hashes:sources,comparisons,qualification:'Executed actual source cloudBank.ts TextureLoader callback (only BASE_URL substituted) and actual Three187 WebGPUTextureUtils._copyImageToTexture on HTMLImageElement. RGBA8Unorm copy/readback, padding removed, all bytes recorded. No game, shader, performance timing, native renderer/profile admission or arbitrary-decoder claim.'};
 writeFileSync(resolve(out,'source-bank.rgba'),rgba);writeFileSync(resolve(out,'cpu-unpremultiplied-candidate.rgba'),candidate);writeFileSync(resolve(out,'source-bank-upload.json'),JSON.stringify(evidence,null,2));console.log(JSON.stringify(evidence,null,2));
}finally{await browser.close();}
