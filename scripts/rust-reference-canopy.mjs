// Actual source procedural mesh/hierarchy, CPU only, no browser/GPU.
import './offline-city.mjs';
import {parachute} from '../src/parachute.ts';
import * as THREE from 'three';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
const root=new URL('../',import.meta.url),canopy=parachute(),[wing,cords]=canopy.children;
const attribute=(g,name)=>{const a=g.attributes[name];return Array.from({length:a.count},(_,i)=>Array.from(a.array.slice(i*a.itemSize,(i+1)*a.itemSize)));};
const geometry={wing:attribute(wing.geometry,'position'),normals:attribute(wing.geometry,'normal'),colors:attribute(wing.geometry,'color'),cords:attribute(cords.geometry,'position'),cord_color:cords.material.color.toArray(),wing_material:wing.material.type,wing_side:wing.material.side,cast_shadow:wing.castShadow,cord_material:cords.material.type,line_segments:cords.isLineSegments};
const parent=new THREE.Group(),body=new THREE.Group();parent.add(body);body.add(canopy);
const frames=[];
for(const inflation of[0,.1,.55,1])for(const heading of[0,.7,-2.2]){
 parent.position.set(12,43,-4);parent.rotation.set(0,heading,0);
 body.rotation.set(.21,0,-.17);body.position.set(0,-1.2,0).applyQuaternion(body.quaternion);body.position.y+=1.2;
 canopy.scale.set(.55+.45*inflation,.8+.2*inflation,.2+.8*inflation);
 parent.updateMatrixWorld(true);
 const model=canopy.matrixWorld,normal=new THREE.Matrix3().getNormalMatrix(model);
 frames.push({inflation,heading,root_position:parent.position.toArray(),body_rotation:body.rotation.toArray().slice(0,3),body_position:body.position.toArray(),canopy_scale:canopy.scale.toArray(),model:model.toArray(),wing:geometry.wing.map(p=>new THREE.Vector3(...p).applyMatrix4(model).toArray()),normals:geometry.normals.map(n=>new THREE.Vector3(...n).applyMatrix3(normal).normalize().toArray()),cords:geometry.cords.map(p=>new THREE.Vector3(...p).applyMatrix4(model).toArray())});
}
const hash=b=>createHash('sha256').update(b).digest('hex');
writeFileSync(new URL('rust/tests/fixtures/canopy.json',root),JSON.stringify({source_hash:hash(readFileSync(new URL('src/parachute.ts',root))),geometry,frames})+'\n');
console.log(`Exported ${geometry.wing.length} wing vertices, ${geometry.cords.length} cord vertices, ${frames.length} actual hierarchy transforms`);
