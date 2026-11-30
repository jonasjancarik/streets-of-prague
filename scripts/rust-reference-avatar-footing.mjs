// Actual PlayerGaze/PlayerFooting on the source rig/mixer, CPU only.
import{sourceKind,sourceAction,sourceTurn}from'./rust-reference-avatar-clips.mjs';import{readFileSync,writeFileSync}from'node:fs';import{gzipSync,gunzipSync}from'node:zlib';import{createHash}from'node:crypto';import*as THREE from'three';
const{PlayerGaze}=await import('../src/avatarGaze.ts'),{PlayerFooting}=await import('../src/playerFooting.ts');
const root=new URL('../',import.meta.url),geometry=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/avatar-source.json.gz',root)))),{scene,kind}=sourceKind('female-adult-01','f'),mixer=new THREE.AnimationMixer(scene),actions=new Map();
const action=key=>{if(!actions.has(key)){const a=mixer.clipAction(kind.clips[key]).play();a.setEffectiveWeight(0);actions.set(key,a);}return actions.get(key);};for(const key of Object.keys(kind.clips))if(!sourceAction(key))action(key);
const gaze=new PlayerGaze(scene),feet=new PlayerFooting(scene),camera=new THREE.PerspectiveCamera(),inputs=[];
const input=(ground,extra={})=>({ground,dt:.016,gaze:1,grounded:1,phase:.04,plant:.9,clip:'idle_neutral_01',time:.37,position:[0,0,0],yaw:0,scale:[1,1,1],forward:[.8,-.1,.55],...extra});
inputs.push(input('flat'),input('flat'),...Array.from({length:7},(_,i)=>input('slope',{position:[i*.02,0,0],yaw:.15,dt:.033})),...Array.from({length:7},(_,i)=>input('step',{position:[.12+i*.005,0,0],dt:.033})),input('drop'),input('missing'),input('flat',{forward:[-1,0,0]}),input('flat',{forward:[0,1,.02]}),input('flat',{clip:'jump',time:kind.clips.jump.duration*.4,gaze:0,grounded:0}),{release:true},input('flat',{dt:0}),input('flat',{scale:[1.1,.9,.8],gaze:0,grounded:0}),...Array.from({length:5},(_,i)=>input('slope',{clip:'walk',time:.2+i*.03,phase:.12+i*.02,dt:.02})),input('flat'),{release:true},input('flat'));
const profile=(name,x,z)=>name==='flat'?0:name==='slope'?.12*x+.08*z:name==='step'?(z>0?.16:0):name==='drop'?(z>0?.45:0):NaN;
const names=geometry.parts[0].joints,inverse=geometry.parts[0].bone_inverse.map(a=>new THREE.Matrix4().fromArray(a)),frames=[];
for(const input of inputs){const calls=[];if(input.release){gaze.release();feet.release();}else{
 gaze.restore();feet.restore();for(const a of actions.values())a.setEffectiveWeight(0);const a=action(input.clip);a.time=input.time;a.setEffectiveWeight(1);mixer.update(0);
 scene.position.fromArray(input.position);scene.quaternion.setFromAxisAngle(new THREE.Vector3(0,1,0),input.yaw).multiply(sourceTurn);scene.scale.fromArray(input.scale);scene.updateMatrixWorld(true);
 const direction=new THREE.Vector3(...input.forward).normalize();camera.position.copy(scene.position).add(new THREE.Vector3(0,1.7,0));camera.lookAt(camera.position.clone().add(direction));camera.updateMatrixWorld(true);camera.getWorldDirection(direction);
 gaze.apply(input.dt,camera,scene,input.gaze);if(input.grounded>.01)feet.apply(input.dt,(x,z)=>{calls.push([x,z]);return profile(input.ground,x,z);},input.position[1],input.grounded,input.phase,input.plant);else feet.release();
 input.root=scene.matrix.toArray();input.camera_forward=direction.toArray();
 }
 scene.updateMatrixWorld(true);const unroot=scene.matrixWorld.clone().invert(),palette=Float32Array.from(names.flatMap((name,i)=>new THREE.Matrix4().multiplyMatrices(unroot,scene.getObjectByName(name).matrixWorld).multiply(inverse[i]).toArray()));frames.push({input,calls,palette:[...palette]});
}
const hash=b=>createHash('sha256').update(b).digest('hex');writeFileSync(new URL('rust/tests/fixtures/avatar-footing.json.gz',root),gzipSync(JSON.stringify({source_hashes:Object.fromEntries(['src/avatarGaze.ts','src/playerFooting.ts'].map(p=>[p,hash(readFileSync(new URL(p,root)))])),frames,qualification:'Actual source gaze and skeletal footing classes, restore/sample/apply/release, Three mixer on real source rig; deterministic ground callbacks. No game/browser/shader/GPU execution.'})));
console.log(`Exported ${frames.length} source gaze/footing frames and ${frames.reduce((n,f)=>n+f.calls.length,0)} ground queries`);
