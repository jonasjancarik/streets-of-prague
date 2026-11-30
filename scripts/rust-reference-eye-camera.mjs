// Record actual main.ts eye-height/lens statements, including ordered probes.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
const path=new URL('../src/main.ts',import.meta.url),source=readFileSync(path,'utf8');
const height=source.match(/eyeH \+= \(base - eyeH\)[^;]+;/)?.[0];
const start=source.indexOf('const moving = gaitActive &&'),stop=source.indexOf('const cab = ride.driving',start),positionStart=source.indexOf('camera.position.set(ex, eye, -ey);',stop),positionStop=source.indexOf(';',source.indexOf('camera.lookAt(',positionStart))+1;
assert(height&&start>0&&stop>start&&positionStart>stop);
const body=`${height}\n${source.slice(start,stop)}\n${source.slice(positionStart,positionStop)}`;
const execute=new Function('state','input',`let {eyeH,eyeAhead}=state;const {base,dt,me,eyes,gait,gaitActive,streetFoot,wall_probe,wall_at}=input;const firstPersonOptions={motion:'gentle'},reduceMotion={matches:false},walker={flight:!wall_probe,onRoof:false,perch:0,gz:12.25,level:0};let closeWall=false;const queries=[],world={cellAt(x,y,level,z){queries.push([x,y,level,z]);return queries.length===wall_at;}};const camera={aspect:input.aspect,position:{set(...p){this.value=p;}},lookAt(...p){this.target=p;}};const aim=me.h+eyes.yaw*Math.PI/180,pitch=eyes.pitch*Math.PI/180;${body}\nreturn {eyeH,eyeAhead,eye:camera.position.value,target:camera.target,near:closeWall?.055:.2,queries};`);
let state={eyeH:0,eyeAhead:.30},seed=11;const random=()=>((seed=(Math.imul(seed,1664525)+1013904223)>>>0)/2**32),cases=[];
for(let n=0;n<512;n++){
 const heading=(random()-.5)*Math.PI*20,yaw=(random()-.5)*360,pitch=(random()-.5)*164,active=n%7!==0,dt=n%17===0?0:[1/120,1/60,.05,.1][n%4];
 const input={base:n%47===0?200+random()*20:212+Math.sin(n*.1)*.3,dt,me:{x:(random()-.5)*2000,y:(random()-.5)*2000,h:heading},eyes:{yaw,pitch},gait:{rise:(random()-.5)*.08,sway:(random()-.5)*.028},gaitActive:active,streetFoot:true,wall_probe:n%11!==0,wall_at:n%5,aspect:[16/9,9/16,1,2.4][n%4]};
 const expected=execute(state,input);state={eyeH:expected.eyeH,eyeAhead:expected.eyeAhead};cases.push({input,expected});
}
const fixture={source:'src/main.ts',sha256:createHash('sha256').update(source).digest('hex'),kernel_sha256:createHash('sha256').update(body).digest('hex'),cases};writeFileSync(new URL('../rust/tests/fixtures/eye-camera.json.gz',import.meta.url),gzipSync(JSON.stringify(fixture)));console.log(`Recorded ${cases.length} actual source eye frames with ordered short-circuit wall probes`);
