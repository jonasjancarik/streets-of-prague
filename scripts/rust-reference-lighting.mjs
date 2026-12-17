// Execute actual source Sky.update/grade/cloud state on Three CPU objects only.
// The renderer is an inert exposure holder; no browser, adapter or scene rendering.
import * as THREE from 'three';
import ts from 'typescript';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
const root=new URL('../',import.meta.url),hash=b=>createHash('sha256').update(b).digest('hex'),sourceHashes={};
function read(path){const b=readFileSync(new URL(path,root));sourceHashes[path]=hash(b);return b.toString();}
function constant(path,name){const text=read(path),file=ts.createSourceFile(path,text,ts.ScriptTarget.Latest,true);for(const s of file.statements)if(ts.isVariableStatement(s))for(const d of s.declarationList.declarations)if(d.name.getText(file)===name)return new Function('return ('+d.initializer.getText(file)+');')();throw Error('source constant moved '+name);}
let now=0;
function module(path,imports,append=''){
 const js=ts.transpileModule(read(path)+append,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.CommonJS}}).outputText,exports={};
 new Function('exports','require','performance','globalThis',js)(exports,name=>{if(name==='three')return THREE;if(name in imports)return imports[name];throw Error('unexpected source import '+name);},{now:()=>now},{location:{search:''}});
 return exports;
}
const grade=module('src/grade.ts',{}),clouds=module('src/clouds.ts',{}),CLEAR=constant('src/weather.ts','CLEAR'),MIST=constant('src/weather.ts','MIST');
const uniforms={SKY_REF:{value:new THREE.Color()},STREET_REF:{value:new THREE.Color()},SUN_DIR:{value:new THREE.Vector3()},SUN_LIGHT:{value:new THREE.Color()},WINDOWS:{value:0},SHOP_LIGHTS:{value:new THREE.Vector4()}};
const skyModule=module('src/sky.ts',{'./shading.ts':uniforms,'./streetClockHands.ts':{setStreetClockTime:t=>{uniforms.clock=t;}},'./streetPrints.ts':{lightPrints:d=>{uniforms.prints=d;}},'./weather.ts':{CLEAR,MIST},'./clouds.ts':clouds,'./grade.ts':grade},'\nexport {sunAt};\n');
const renderer={isWebGPURenderer:true},sky=new skyModule.Sky(new THREE.Scene(),renderer),cases=[];
const weather=[{...CLEAR},{...CLEAR,cloud:.137},{...CLEAR,cloud:.55,mist:.13},{...CLEAR,cloud:1,mist:.2},{...CLEAR,cloud:.95,snow:1,cover:.8},{...CLEAR,cloud:.8,mist:.4,cover:.3,flash:1.7}];
function capture(input,light={fill:.3,bounce:1,sun:1,sky:1},tune={exposure:1,look:1,sat:1,contrast:0}){
 Object.assign(skyModule.LIGHT_TUNE,light);Object.assign(grade.GRADE_TUNE,tune);sky.street=input.street;sky.curve=input.curve;now=input.real_seconds*1000;
 sky.update(input.sec_of_day,input.weather,input.street?300:100,input.day_of_year);
 const sun=skyModule.sunAt(input.sec_of_day,input.day_of_year),color=c=>c.toArray();
 cases.push({input,light,tune,output:{elevation:sun.el,azimuth:sun.az,offset:sky.offset.toArray(),sun_direction:uniforms.SUN_DIR.value.toArray(),sun_radiance:color(uniforms.SUN_LIGHT.value),hemi_sky:color(sky.hemi.color.clone().multiplyScalar(sky.hemi.intensity)),hemi_ground:color(sky.hemi.groundColor.clone().multiplyScalar(sky.hemi.intensity)),sky_ref:color(uniforms.SKY_REF.value),street_ref:color(uniforms.STREET_REF.value),cloud:clouds.CLOUD.value.toArray(),exposure:renderer.toneMappingExposure,look:structuredClone(grade.LOOK),night:THREE.MathUtils.clamp((2-sun.el*180/Math.PI)/8,0,1),dark:sky.dark,windows:uniforms.WINDOWS.value}});
}
for(const day of[1,88,89,172,298,299,355,365])for(let hour=0;hour<24;hour++)for(const w of weather)for(const street of[false,true])capture({sec_of_day:hour*3600+17.125,day_of_year:day,weather:w,street,curve:true,real_seconds:1234.567});
// Source elevation-driven mood/look/cloud/directional-light branch boundaries.
for(const degree of[-10,-9,-4,-3,-2,1,2,3,4,8,10,14,16,20,24,40]){
 let lo=0,hi=13.04*3600;for(let i=0;i<60;i++){const mid=(lo+hi)/2;if(skyModule.sunAt(mid,172).el*180/Math.PI<degree)lo=mid;else hi=mid;}
 for(const delta of[-.00001,0,.00001])for(const w of weather)for(const street of[false,true])capture({sec_of_day:(lo+hi)/2+delta,day_of_year:172,weather:w,street,curve:true,real_seconds:1234.567});
}
// Raw fractional day, exact source noon/daylight-saving boundaries, midnight and
// non-default developer controls. Nothing here invents host Clock/Season policy.
for(const day of[88.999999,89,172.5,298.999999,299])for(const sec of[0,12.04*3600,13.04*3600,86399.999])for(const curve of[true,false])capture({sec_of_day:sec,day_of_year:day,weather:weather[2],street:true,curve,real_seconds:1e7+.125},{fill:.62,bounce:.4,sun:1.13,sky:.78},{exposure:1.12,look:.63,sat:.87,contrast:-.07});
const threeRoot=new URL('../',import.meta.resolve('three'));
for(const path of['math/Color.js','math/ColorManagement.js','math/MathUtils.js'])sourceHashes['three/src/'+path]=hash(readFileSync(new URL('src/'+path,threeRoot)));
writeFileSync(new URL('rust/tests/fixtures/lighting-e0af0444.json.gz',root),gzipSync(JSON.stringify({three:THREE.REVISION,node:process.versions.node,v8:process.versions.v8,source_hashes:sourceHashes,cases,qualification:'Actual source Sky.update, sunAt, grade.lookAt and clouds.updateClouds; actual Three colors/light objects. Exposure, print, clock and shading output holders, injected performance.now; no game, browser, GPU, shader, material closure or scene-output qualification.'})));
console.log(`Exported ${cases.length} actual source lighting states (Three ${THREE.REVISION})`);
