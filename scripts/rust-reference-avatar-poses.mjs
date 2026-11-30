// Actual Three AnimationMixer/property binding/Float32 skeleton palettes.
// Offline deformed vertices use the source matrix/weight equations, no GPU.
import{sourceKind,sourceAction}from'./rust-reference-avatar-clips.mjs';import{readFileSync,writeFileSync}from'node:fs';import{gzipSync,gunzipSync}from'node:zlib';import{createHash}from'node:crypto';import*as THREE from'three';
const root=new URL('../',import.meta.url),source=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/avatar-source.json.gz',root)))),{scene,kind}=sourceKind('female-adult-01','f');
const pose=(clip,phase,weight=1)=>({clip,time:kind.clips[clip].duration*phase,weight});
const cases=[[],[pose('walk',0)],[pose('walk',.237)],[pose('run',1)],[pose('jog',.44,.3),pose('run',.44,.7)],[pose('idle_neutral_01',.1,.3),pose('walk',.61,.7)],[pose('jump',.4)],[pose('jump',1)],[pose('fall',.3)],[pose('getup',1)],[pose('getin',1)],[pose('jump',.3,.45),pose('fall',.7,.55)],[pose('walk',.21,.55),pose('jump',.62,.45)],[pose('walk',.17),pose('arm',.16,50)],[pose('walk',.4,.2),pose('jump',.7,.3),pose('fall',.2,.4)],[pose('bike',.5)],[]];
// Repeat and reverse evaluation; source mixer retains registration and its two
// property buffers, while every case supplies explicit effective weights.
const sequence=[...cases.keys(),...cases.keys()].map((i,n)=>n<cases.length?i:cases.length-1-i);
const mixer=new THREE.AnimationMixer(scene),actions=new Map();
const register=key=>{if(!actions.has(key)){const a=mixer.clipAction(kind.clips[key]).play();a.setEffectiveWeight(0);actions.set(key,a);}};
for(const key of Object.keys(kind.clips))if(!sourceAction(key))register(key);
const names=source.parts[0].joints,inverse=source.parts[0].bone_inverse.map(a=>new THREE.Matrix4().fromArray(a)),vertexCount=source.parts.reduce((n,p)=>n+p.attributes.position.values.length/3,0),chunks=[];
const header=Buffer.alloc(16);header.write('AVP1');header.writeUInt32LE(sequence.length,4);header.writeUInt32LE(vertexCount,8);header.writeUInt32LE(names.length,12);chunks.push(header);
for(const id of sequence){for(const a of actions.values())a.setEffectiveWeight(0);for(const s of cases[id]){register(s.clip);const a=actions.get(s.clip);a.time=s.time;a.setEffectiveWeight(s.weight);}mixer.update(0);scene.updateMatrixWorld(true);
 const palette=names.map((name,i)=>new THREE.Matrix4().multiplyMatrices(scene.getObjectByName(name).matrixWorld,inverse[i]));const f32=Float32Array.from(palette.flatMap(m=>m.toArray())),matrices=palette.map((_,i)=>new THREE.Matrix4().fromArray(f32,i*16));
 const meshWorld=scene.getObjectByName('Bip01').matrixWorld,meshInverse=meshWorld.clone().invert(),meshNormal=new THREE.Matrix3().getNormalMatrix(meshWorld);
 const frame=Buffer.alloc(4+f32.byteLength+vertexCount*24);frame.writeUInt32LE(id);Buffer.from(f32.buffer).copy(frame,4);let at=4+f32.byteLength;
 for(const p of source.parts){const a=p.attributes;for(let i=0;i<a.position.values.length/3;i++){const position=new THREE.Vector4(...a.position.values.slice(i*3,i*3+3).map(Math.fround),1),normal=new THREE.Vector3(...a.normal.values.slice(i*3,i*3+3).map(Math.fround)),out=new THREE.Vector4(0,0,0,0),n=new THREE.Vector3();for(let k=0;k<4;k++){const j=a.skinIndex.values[i*4+k],w=Math.fround(a.skinWeight.values[i*4+k]);out.addScaledVector(position.clone().applyMatrix4(matrices[j]),w);n.addScaledVector(normal.clone().applyMatrix3(new THREE.Matrix3().setFromMatrix4(matrices[j])),w);}out.applyMatrix4(meshInverse);out.w=1;out.applyMatrix4(meshWorld);n.applyMatrix3(new THREE.Matrix3().setFromMatrix4(meshInverse)).applyMatrix3(meshNormal).normalize();for(const v of [...out.toArray().slice(0,3),...n.toArray()]){frame.writeFloatLE(v,at);at+=4;}}}
 chunks.push(frame);
}
const sha=b=>createHash('sha256').update(b).digest('hex'),three=new URL('../',import.meta.resolve('three'));
writeFileSync(new URL('rust/tests/fixtures/avatar-poses.bin.gz',root),gzipSync(Buffer.concat(chunks)));
writeFileSync(new URL('rust/tests/fixtures/avatar-poses.json',root),JSON.stringify({cases,sequence,source_hashes:Object.fromEntries(['src/animation/AnimationMixer.js','src/animation/PropertyMixer.js','src/math/Quaternion.js','src/math/interpolants/QuaternionLinearInterpolant.js'].map(f=>[f,sha(readFileSync(new URL(f,three)))])),qualification:'Actual Three AnimationMixer and Float32 bone palettes on source rig; offline weighted source attached-bind matrix equations and unit world-normal directions in asset space. No source visual controller, gaze, footing, shader or GPU execution.'},null,2)+'\n');
console.log(`Exported ${sequence.length} source mixer frames, ${names.length} bones and ${vertexCount} deformed vertices per frame`);
