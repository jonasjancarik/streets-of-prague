// Canonical shipped Basis WASM, CPU only; authored source mip RGBA hashes.
import{readFileSync,writeFileSync}from'node:fs';import{createHash}from'node:crypto';import{createRequire}from'node:module';import{fileURLToPath}from'node:url';import{gzipSync}from'node:zlib';import path from'node:path';
const root=new URL('../',import.meta.url),js=readFileSync(new URL('public/rocketbox/basis_transcoder.js',root),'utf8'),wasm=readFileSync(new URL('public/rocketbox/basis_transcoder.wasm',root)),filename=fileURLToPath(new URL('public/rocketbox/basis_transcoder.js',root));
const factory=new Function('require','__dirname','__filename',js+'\nreturn BASIS;')(createRequire(import.meta.url),path.dirname(filename),filename);
const basis=await factory({wasmBinary:wasm});basis.initializeBasis();
const asset=readFileSync(new URL('public/rocketbox/female-adult-01.glb',root)),json=JSON.parse(asset.subarray(20,20+asset.readUInt32LE(12)).toString()),bin=asset.subarray(20+asset.readUInt32LE(12)+8);
const sha=b=>createHash('sha256').update(b).digest('hex');
const fnv=bytes=>{let h=0xcbf29ce484222325n;for(const v of bytes)h=BigInt.asUintN(64,(h^BigInt(v))*0x100000001b3n);return h.toString(16).padStart(16,'0');};
const images=[];
for(const im of json.images){const view=json.bufferViews[im.bufferView],bytes=bin.subarray(view.byteOffset,view.byteOffset+view.byteLength),ktx=new basis.KTX2File(new Uint8Array(bytes));
 try{if(!ktx.isValid()||!ktx.startTranscoding())throw Error(`invalid canonical source texture ${im.name}`);const levels=[];
  for(let l=0;l<ktx.getLevels();l++){const width=Math.max(1,ktx.getWidth()>>l),height=Math.max(1,ktx.getHeight()>>l),size=ktx.getImageTranscodedSizeInBytes(l,0,0,13),rgba=new Uint8Array(size);if(size!==width*height*4||!ktx.transcodeImage(rgba,l,0,0,13,0,-1,-1))throw Error(`canonical mip failed ${im.name} ${l}`);const count=Math.min(16,size/4);levels.push({width,height,bytes:size,sha256:sha(rgba),fnv64:fnv(rgba),samples:Array.from({length:count},(_,i)=>{const at=Math.floor(i*(size/4-1)/Math.max(1,count-1))*4;return{offset:at,rgba:[...rgba.subarray(at,at+4)]};})});}
  images.push({name:im.name,encoded_sha256:sha(bytes),space:im.name.includes('_normal.')?'linear_normal':'srgb',levels});
 }finally{ktx.close();ktx.delete();}
}
writeFileSync(new URL('rust/tests/fixtures/avatar-textures.json.gz',root),gzipSync(JSON.stringify({asset_sha256:sha(asset),basis_js_sha256:sha(Buffer.from(js)),basis_wasm_sha256:sha(wasm),images,qualification:'Actual shipped Basis WASM RGBA32 decoding of every authored mip. CPU only; no texture filtering, rendering or GPU acceptance.'})));
console.log(`Exported ${images.length} canonical Basis texture chains (${images.reduce((sum,i)=>sum+i.levels.reduce((sum,l)=>sum+l.bytes,0),0)} RGBA bytes)`);
