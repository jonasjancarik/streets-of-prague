// Actual source material/Texture defaults; CPU-only loader stub, no browser/GPU.
import './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import * as THREE from 'three';
const original=THREE.TextureLoader.prototype.load;
THREE.TextureLoader.prototype.load=function(url,onLoad){const map=new THREE.Texture();onLoad(map);return map;};
try{
 const source=await import('../src/tunnelFinish.ts'),before={},after={};
 for(const kind of ['wall','soffit']){const m=source.tunnelFinish(kind);before[kind]={type:m.type,color:m.color.toArray(),side:m.side,visible:m.visible};}
 source.tunnelFinishesView(true);
 for(const kind of ['wall','soffit']){
  const m=source.tunnelFinish(kind),t=m.map;
  after[kind]={type:m.type,color:m.color.toArray(),side:m.side,visible:m.visible,colorSpace:t.colorSpace,wrapS:t.wrapS,wrapT:t.wrapT,minFilter:t.minFilter,magFilter:t.magFilter,anisotropy:t.anisotropy,generateMipmaps:t.generateMipmaps,flipY:t.flipY};
 }
 source.tunnelFinishesView(false);
 const root=new URL('../',import.meta.url),hash=b=>createHash('sha256').update(b).digest('hex');
 const three=new URL('../',import.meta.resolve('three'));
 const sourceHashes=Object.fromEntries(['src/textures/Texture.js','src/renderers/webgpu/utils/WebGPUTexturePassUtils.js'].map(f=>[f,hash(readFileSync(new URL(f,three)))]));
 writeFileSync(new URL('rust/tests/fixtures/tunnel-materials.json',root),JSON.stringify({source_hash:hash(readFileSync(new URL('src/tunnelFinish.ts',root))),three_hashes:sourceHashes,before,after,hidden:['wall','soffit'].map(k=>!source.tunnelFinish(k).visible)},null,2)+'\n');
 console.log('Exported actual source wall/soffit material and texture defaults');
}finally{THREE.TextureLoader.prototype.load=original;}
