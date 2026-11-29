// CPU-only oracle: actual Three GLTFLoader + AnimationMixer, no browser/GPU.
// Keep component evidence separate from source figures.ts' baked-vertex playback.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
import * as THREE from 'three';
import {GLTFLoader} from 'three/examples/jsm/loaders/GLTFLoader.js';
globalThis.ProgressEvent??=class extends Event {constructor(type,init){super(type);Object.assign(this,init);}};
const root=new URL('../',import.meta.url),fixtures=new URL('rust/tests/fixtures/',root);
function keyFixture(timeScale=1){
 const chunks=[],views=[],accessors=[];let length=0;
 const add=(data,type,componentType,min,max)=>{
   const padding=(4-length%4)%4;if(padding){chunks.push(Buffer.alloc(padding));length+=padding;}
   const bytes=Buffer.from(data.buffer,data.byteOffset,data.byteLength),view=views.length;
   views.push({buffer:0,byteOffset:length,byteLength:bytes.length});chunks.push(bytes);length+=bytes.length;
   const sizes={SCALAR:1,VEC3:3,VEC4:4,MAT4:16},index=accessors.length;
   accessors.push({bufferView:view,componentType,count:data.length/sizes[type],type,...(min?{min,max}:{})});return index;
 };
 const f=(values,type='VEC3',min,max)=>add(Float32Array.from(values),type,5126,min,max);
 const q=angle=>[0,0,Math.sin(angle/2),Math.cos(angle/2)];
 const pos=f([0,0,0,.1,0,0,0,.1,0],'VEC3',[0,0,0],[.1,.1,0]),normal=f([0,1,0,0,1,0,0,1,0]),joints=add(Uint16Array.from([0,1,0,0,0,1,0,0,0,1,0,0]),'VEC4',5123),weights=f([.5,.5,0,0,.5,.5,0,0,.5,.5,0,0],'VEC4'),indices=add(Uint16Array.from([0,1,2]),'SCALAR',5123),inverse=f([...new THREE.Matrix4().elements,...new THREE.Matrix4().elements],'MAT4');
 function clip(name,channels){const samplers=[];return {name,channels:channels.map(([node,path,times,values,interpolation='LINEAR'])=>{times=times.map(t=>t*timeScale);const sampler=samplers.length;samplers.push({input:f(times,'SCALAR',[Math.min(...times)],[Math.max(...times)]),output:f(values,path==='rotation'?'VEC4':'VEC3'),interpolation});return {sampler,target:{node,path}};}),samplers};}
 const animations=[
   clip('idle',[
     [3,'translation',[0,.25],[0,0,0,0,.4,0],'STEP'],
     [3,'rotation',[0,.75,1.5],[...q(0),...q(.4),...q(-.7)]],
     [0,'scale',[.1,.9],[1,1,1,1.2,.8,1.1]],
   ]),
   clip('walk',[
     [0,'rotation',[0,.3,1.2],[...q(.1),...q(-.8),...q(.5).map(v=>-v)]],
     [3,'translation',[0,.5,1.2],[.1,0,0,.3,.2,0,-.1,.1,0]],
     [3,'scale',[0,.6],[1,1,1,1.1,1,1],'STEP'],
   ]),
 ];
 const padding=(4-length%4)%4;if(padding){chunks.push(Buffer.alloc(padding));length+=padding;}
 const json={asset:{version:'2.0'},scene:0,scenes:[{nodes:[2]}],nodes:[
   {name:'Child',translation:[-.1,1,0]},
   {name:'Body',mesh:0,skin:0},
   {name:'Figure',children:[1,3],translation:[3,-1,.5],rotation:q(.2)},
   {name:'Root',children:[0]},
 ],meshes:[{primitives:[{attributes:{POSITION:pos,NORMAL:normal,JOINTS_0:joints,WEIGHTS_0:weights},indices}]}],skins:[{joints:[3,0],inverseBindMatrices:inverse}],animations,buffers:[{byteLength:length}],bufferViews:views,accessors};
 const text=Buffer.from(JSON.stringify(json)),padded=Buffer.concat([text,Buffer.alloc((4-text.length%4)%4,32)]),binary=Buffer.concat(chunks),header=Buffer.alloc(20),binHeader=Buffer.alloc(8);
 header.writeUInt32LE(0x46546c67,0);header.writeUInt32LE(2,4);header.writeUInt32LE(20+padded.length+8+binary.length,8);header.writeUInt32LE(padded.length,12);header.writeUInt32LE(0x4e4f534a,16);binHeader.writeUInt32LE(binary.length,0);binHeader.writeUInt32LE(0x004e4942,4);
 return Buffer.concat([header,padded,binHeader,binary]);
}
writeFileSync(new URL('pose-keys.glb',fixtures),keyFixture());
writeFileSync(new URL('pose-tiny-keys.glb',fixtures),keyFixture(.0001));
const hash=b=>createHash('sha256').update(b).digest('hex'),models=[];
for(const [asset,avatar] of [['public/figures.glb',true],['rust/tests/fixtures/pose-keys.glb',true],['rust/tests/fixtures/pose-tiny-keys.glb',true],['public/cars.glb',false]]){
 const bytes=readFileSync(new URL(asset,root)),gltf=await new GLTFLoader().parseAsync(bytes.buffer.slice(bytes.byteOffset,bytes.byteOffset+bytes.byteLength),'');
 const parts=[];gltf.scene.traverse(o=>{if(o.isSkinnedMesh)parts.push(o);});
 const mixer=new THREE.AnimationMixer(gltf.scene),idle=gltf.animations.find(c=>c.name==='idle'),walk=gltf.animations.find(c=>c.name==='walk'),samples=[];
 const tests=[];
 for(const [time,phase] of [[0,0],[.000025,.5],[.13,.17],[.25,.5],[.250001,.25],[.5,.9],[.6,.999999],[.75,1],[.9,1.25],[1,2],[1.49,-.2],[1.5,1000000.1234567],[-.125,-1.2],[123456.123456789,.3]])for(const blend of [0,.2,.5,1])tests.push({idle_time:time,walk_phase:phase,blend});
 for(const input of tests){
   mixer.stopAllAction();
   if(avatar)for(const [clip,time,weight] of [[idle,input.idle_time,1-input.blend],[walk,input.walk_phase*walk.duration,input.blend]]){
     const action=mixer.clipAction(clip);action.play();action.paused=true;action.time=((time%clip.duration)+clip.duration)%clip.duration;action.setEffectiveWeight(weight);
   }
   mixer.update(0);gltf.scene.updateMatrixWorld(true);
   const palette=Array.from({length:64},()=>new THREE.Matrix4().elements);
   if(parts.length){const skin=parts.at(-1).skeleton;skin.update();for(let i=0;i<skin.bones.length;i++)palette[i]=[...skin.boneMatrices.slice(i*16,i*16+16)];}
   samples.push({...input,palette});
 }
 models.push({asset,avatar,hash:hash(bytes),joints:parts.at(-1)?.skeleton.bones.map(b=>b.name)??[],samples});
}
const files=['node_modules/three/examples/jsm/loaders/GLTFLoader.js','node_modules/three/src/animation/AnimationMixer.js','node_modules/three/src/animation/PropertyMixer.js','node_modules/three/src/math/Interpolant.js','src/figures.ts'];
const threeRoot=new URL('../',import.meta.resolve('three'));
const hashes=Object.fromEntries(files.map(f=>[f,hash(readFileSync(f.startsWith('node_modules/three/')?new URL(f.slice('node_modules/three/'.length),threeRoot):new URL(f,root)))]));
writeFileSync(new URL('poses.json.gz',fixtures),gzipSync(JSON.stringify({source:'actual Three GLTFLoader/AnimationMixer CPU bone palettes; original figures/cars and synthetic key/hierarchy edge cases',three:THREE.REVISION,hashes,models})));
console.log(`Exported ${models.length} models and ${models.reduce((n,m)=>n+m.samples.length,0)} pose palettes`);
