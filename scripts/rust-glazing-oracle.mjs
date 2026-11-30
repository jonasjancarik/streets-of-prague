// Actual source material/Phong/Fog/blend callbacks and authored geometry rays.
// CPU only. Importing this module never creates a browser, renderer or GPU.
import {registerHooks} from 'node:module';
import {readFileSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
import ts from 'typescript';
import * as THREE from 'three';
import {sourcePhong,lightModelHashes} from './rust-reference-light-models.mjs';
import {sourceOutput,gradeOracleHashes} from './rust-reference-grade.mjs';
const root=new URL('../',import.meta.url),three=new URL('../',import.meta.resolve('three'));
const hash=b=>createHash('sha256').update(b).digest('hex');
registerHooks({load(url,context,next){
  if(!url.endsWith('.ts'))return next(url,context);
  let source=readFileSync(new URL(url),'utf8').replaceAll('import.meta.env','({})');
  if(url.endsWith('/car.ts'))source+='\nexport {passengerGlass,streetWheelMaterial};';
  return {format:'module',shortCircuit:true,source:ts.transpileModule(source,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText};
}});
globalThis.location??={search:''};globalThis.self??=globalThis;
globalThis.localStorage??={getItem:()=>null,setItem:()=>{}};
const {passengerGlass,streetWheelMaterial}=await import('../src/car.ts');
const {default:PipelineUtils}=await import(new URL('src/renderers/webgpu/utils/WebGPUPipelineUtils.js',three));
const blend=PipelineUtils.prototype._getBlending.call({},passengerGlass);
const material={opacity:passengerGlass.opacity,transparent:passengerGlass.transparent,side:passengerGlass.side,
  depth_write:passengerGlass.depthWrite,depth_test:passengerGlass.depthTest,depth_func:passengerGlass.depthFunc,
  single_pass:passengerGlass.forceSinglePass,premultiplied:passengerGlass.premultipliedAlpha,
  fog:passengerGlass.fog,vertex_colors:passengerGlass.vertexColors,color:passengerGlass.color.toArray(),
  specular:passengerGlass.specular.toArray(),shininess:passengerGlass.shininess,blend};
assert.deepEqual(material,{opacity:.7,transparent:true,side:THREE.DoubleSide,depth_write:false,depth_test:true,
  depth_func:THREE.LessEqualDepth,single_pass:true,premultiplied:false,fog:true,vertex_colors:true,
  color:[1,1,1],specular:[.22,.22,.22],shininess:45,
  blend:{color:{srcFactor:'src-alpha',dstFactor:'one-minus-src-alpha',operation:'add'},alpha:{srcFactor:'one',dstFactor:'one-minus-src-alpha',operation:'add'}}});
const files=['src/car.ts','src/webgpu/vehicles.ts','rust/crates/sop-render/assets/cloud-r8.bin'];
const engineFiles=['nodes/fog/Fog.js','renderers/webgpu/utils/WebGPUPipelineUtils.js','objects/Mesh.js','math/Ray.js'];
export const glazingSource={three:THREE.REVISION,node:process.versions.node,v8:process.versions.v8,material,
  hashes:Object.fromEntries([...files.map(p=>[p,hash(readFileSync(new URL(p,root)))]),...engineFiles.map(p=>['three/src/'+p,hash(readFileSync(new URL('src/'+p,three)))])]),lightModelHashes,gradeOracleHashes};

// Execute the actual source Fog callbacks, not a reimplementation of their mix.
const fogText=readFileSync(new URL('src/nodes/fog/Fog.js',three),'utf8');
const fogAST=ts.createSourceFile('Fog.js',fogText,ts.ScriptTarget.Latest,true);
function fogCallback(name,g){
  for(const s of fogAST.statements)if(ts.isVariableStatement(s))for(const d of s.declarationList.declarations)if(d.name.getText(fogAST)===name){
    let arrow;function find(n){if(ts.isArrowFunction(n)&&!arrow){arrow=n;return;}n.forEachChild(find);}find(d.initializer);
    return new Function(...Object.keys(g),ts.transpileModule('const fn=('+arrow.getText(fogAST)+');',{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText+'return fn;')(...Object.values(g));
  }throw Error('actual source Fog declaration moved');
}
class F{
  constructor(v){this.v=Array.isArray(v)?v:[v];}toFloat(){return this;}toVec3(){return this;}
  mix(a,b){a=as(a).v;b=as(b).v;return as(a.map((v,i)=>v*(1-this.v[0])+b[i]*this.v[0]));}
  get rgb(){return as(this.v.slice(0,3));}get a(){return as(this.v[3]);}
}
const as=x=>x instanceof F?x:new F(x),vec4=(a,b)=>as([...as(a).v,...as(b).v]);
const fogFactor=fogCallback('rangeFogFactor',{getViewZNode:b=>as(b.depth),smoothstep:(a,b,x)=>{const t=Math.max(0,Math.min(1,(as(x).v[0]-as(a).v[0])/(as(b).v[0]-as(a).v[0])));return as(t*t*(3-2*t));}});
function sourceFog(rgb,alpha,fog,depth){
  const factor=fog.enabled?fogFactor([as(Math.fround(fog.near)),as(Math.fround(fog.far))],{depth}).v[0]:0;
  return fogCallback('fog',{vec4,output:as([...rgb,alpha])})([as(fog.color.map(Math.fround)),as(factor)]).v;
}
const half=x=>new Float16Array([Math.fround(x)])[0];
const encode=(frame,hdr)=>sourceOutput({...frame.grade,exposure:Math.fround(frame.grade.exposure),look:{
  shadow:frame.grade.look.shadow.map(Math.fround),light:frame.grade.look.light.map(Math.fround),
  sat:Math.fround(frame.grade.look.sat),contrast:Math.fround(frame.grade.look.contrast)}},hdr).map(v=>Math.round(Math.max(0,Math.min(1,v))*255));
const cloudBytes=readFileSync(new URL('rust/crates/sop-render/assets/cloud-r8.bin',root));
function sampleCloud(uv){
  const bytes=cloudBytes;
  const p=uv.map(v=>(v-Math.floor(v))*256-.5),base=p.map(Math.floor),t=p.map((v,i)=>v-base[i]);
  const at=(x,y)=>bytes[((y%256+256)%256)*256+(x%256+256)%256]/255;
  const a=at(base[0],base[1])*(1-t[0])+at(base[0]+1,base[1])*t[0];
  const b=at(base[0],base[1]+1)*(1-t[0])+at(base[0]+1,base[1]+1)*t[0];return a*(1-t[1])+b*t[1];
}
function shade(layer,row){
  if(layer.lighting_result)return layer.lighting_result;
  const l=Object.fromEntries(Object.entries(row.lighting).map(([k,v])=>[k,v.map(Math.fround)]));
  const world=layer.world.map(Math.fround),uv=[world[0]/2400+l.cloud[0],world[2]/2400+l.cloud[1]];
  const output=sourcePhong({...l,color:layer.color,normal:layer.normal,view:world.map(v=>-v),world,
    finish:layer.coat,sample:sampleCloud(uv)}).phong;
  return layer.lighting_result=output.diffuse.map((v,i)=>v+output.specular[i]);
}
export function composite(row,probe,control='correct'){
  let hdr=[...row.background,1].map(half);
  if(probe.opaque)hdr=sourceFog(shade(probe.opaque,row),1,row.fog,probe.opaque.depth).map(half);
  let depth=probe.opaque?.clip_depth??1;
  let encoded=control==='grade_before_blend'?encode(row.frame,hdr):null;
  for(const layer of probe.glass){
    if(control==='depth_write'&&layer.clip_depth>depth)continue;
    const alpha=control==='opaque_alpha'?1:Math.fround(material.opacity);
    const fragment=sourceFog(shade(layer,row),alpha,row.fog,layer.depth);
    if(control==='grade_before_blend'){
      const f=encode(row.frame,[...fragment.slice(0,3),1]);encoded=encoded.map((v,i)=>i===3?255:Math.round(f[i]*alpha+v*(1-alpha)));
    }
    hdr=hdr.map((v,i)=>half(i===3?alpha+v*(1-alpha):fragment[i]*alpha+v*(1-alpha)));
    if(control==='depth_write')depth=layer.clip_depth;
  }
  return {hdr,encoded:encoded??encode(row.frame,hdr)};
}

function geometry(){
  const fixture=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/formed-hatch.json.gz',root))));
  for(const [p,h]of Object.entries(fixture.hashes)){
    const bytes=readFileSync(new URL(p,root)),lf=bytes.toString('utf8').replaceAll('\r\n','\n');
    // Git checkouts may change only line endings. Retain the original fixture
    // hash: an actual source edit must still fail, rather than repinning it.
    assert([hash(bytes),hash(Buffer.from(lf)),hash(Buffer.from(lf.replaceAll('\n','\r\n')))].includes(h),
      'source geometry fixture drift '+p);
  }
  assert.equal(hash(readFileSync(new URL('public/cars.glb',root))),fixture.base_hash);
  assert.equal(hash(readFileSync(new URL('public/hatch-street.glb',root))),fixture.formed_hash);
  const data=fixture.cases.find(c=>c.name==='complete'),g=new THREE.BufferGeometry();
  for(const [name,key,size]of [['position','positions',3],['normal','normals',3],['color','colors',3],['hinge','hinges',3],['painted','painted',1]])g.setAttribute(name,new THREE.Float32BufferAttribute(data[key],size));
  g.setIndex(data.indices);for(const group of data.groups)g.addGroup(group.start,group.count,group.materialIndex);
  return {data,g,hashes:{base:fixture.base_hash,formed:fixture.formed_hash}};
}
export function makePlan(template){
  const {data,g,hashes}=geometry();assert.equal(template.vertices,data.positions.length/3);assert.equal(template.indices,data.indices.length);
  const glassGroup=data.groups.find(g=>g.materialIndex===1),paint=new THREE.Color(template.paint),[width,height]=template.extent;
  for(const row of template.rows){
    const model=new THREE.Matrix4().fromArray(row.model.flat()),projection=new THREE.Matrix4().fromArray(row.matrix.flat());
    const inverse=new THREE.Matrix4().fromArray(row.inverse_projection.flat()),normalMatrix=new THREE.Matrix3().getNormalMatrix(model);
    const mesh=new THREE.Mesh(g,[streetWheelMaterial,passengerGlass]);mesh.matrixAutoUpdate=false;mesh.matrixWorld.copy(model);
    const candidates=new Set();
    for(let offset=glassGroup.start;offset<glassGroup.start+glassGroup.count;offset+=3){
      const p=new THREE.Vector3();for(let k=0;k<3;k++)p.add(new THREE.Vector3().fromBufferAttribute(g.attributes.position,g.index.getX(offset+k)));
      p.multiplyScalar(1/3).applyMatrix4(model).applyMatrix4(projection);
      const x=Math.floor((p.x+1)*width/2),y=Math.floor((1-p.y)*height/2);
      if(x>=1&&x<width-1&&y>=1&&y<height-1)candidates.add(`${x},${y}`);
    }
    const selected=[],rays=[...candidates].sort((a,b)=>a.localeCompare(b));
    for(let k=0;k<rays.length;k+=Math.max(1,Math.floor(rays.length/160))){
      const pixel=rays[k].split(',').map(Number),direction=new THREE.Vector3((pixel[0]+.5)/width*2-1,1-(pixel[1]+.5)/height*2,.5).applyMatrix4(inverse).normalize();
      const clipDepth=h=>Math.fround(h.point.clone().applyMatrix4(projection).z);
      const ray=new THREE.Raycaster(new THREE.Vector3(),direction,0,Infinity),hits=ray.intersectObject(mesh,false).filter(h=>clipDepth(h)>=0&&clipDepth(h)<=1);
      const opaque=hits.find(h=>h.face.materialIndex===0),visible=hits.filter(h=>h.face.materialIndex===1&&h.distance<(opaque?.distance??Infinity));
      if(!visible.length)continue;
      const layer=h=>{
        const offset=h.faceIndex*3,ids=[0,1,2].map(i=>g.index.getX(offset+i));
        const p=ids.map(i=>new THREE.Vector3().fromBufferAttribute(g.attributes.position,i));
        const local=h.point.clone().applyMatrix4(model.clone().invert()),bary=THREE.Triangle.getBarycoord(local,...p,new THREE.Vector3()).toArray();
        const sum=name=>ids.reduce((a,id,i)=>a.addScaledVector(new THREE.Vector3().fromBufferAttribute(g.attributes[name],id),bary[i]),new THREE.Vector3());
        const front=new THREE.Triangle(...p.map(p=>p.clone().applyMatrix4(model))).getNormal(new THREE.Vector3()).dot(direction)<0;
        const normal=sum('normal').applyMatrix3(normalMatrix).multiplyScalar(front?1:-1).normalize();
        const colors=ids.map(id=>new THREE.Vector3().fromBufferAttribute(g.attributes.color,id));
        const own=ids.map(id=>Math.floor(g.attributes.painted.getX(id))%16);
        const color=new THREE.Vector3();let coat=0;
        for(let i=0;i<3;i++){
          const c=colors[i].clone(),brightness=c.dot(new THREE.Vector3(.3,.59,.11)),glazed=brightness<.04&&c.z>c.x*1.25;
          if(own[i]%2)c.multiply(new THREE.Vector3(paint.r,paint.g,paint.b));color.addScaledVector(c,bary[i]);
          const tag=g.attributes.hinge.getZ(ids[i]);
          const t=THREE.MathUtils.smoothstep(brightness,.035,.17);
          coat+=bary[i]*(tag>11.5?.065:own[i]===0&&!glazed?.08+.92*t:1);
        }
        if(h.face.materialIndex===1)coat=1;
        return {face:h.faceIndex,indices:ids,bary,front,world:h.point.toArray(),depth:-h.point.z,clip_depth:clipDepth(h),normal:normal.toArray(),color:color.toArray(),coat,
          tags:ids.map(id=>g.attributes.hinge.getZ(id)),own};
      };
      const glass=visible.map(layer).sort((a,b)=>a.face-b.face),underlay=opaque?layer(opaque):null;
      if(glass.some(l=>Math.min(...l.bary)<.025))continue;
      if(underlay&&(Math.min(...underlay.bary)<.025||underlay.tags.some(t=>t<0||(t>=4.5&&t<=11.5))||underlay.own.some(v=>v>=2)))continue;
      // Reject opaque depth ties and glass-vs-opaque quantization uncertainty.
      // Work directly in the actual supplied projection's Depth32 domain, with
      // a four-ULP margin near1; no duplicated near/far-plane policy.
      const depthMargin=4*2**-24;
      if(opaque&&(visible.some(h=>clipDepth(opaque)-clipDepth(h)<depthMargin)||hits.some(h=>h!==opaque&&h.face.materialIndex===0&&Math.abs(clipDepth(h)-clipDepth(opaque))<depthMargin)))continue;
      const probe={pixel,opaque:underlay,glass};probe.expected=composite(row,probe);
      probe.controls=Object.fromEntries(['opaque_alpha','depth_write','grade_before_blend'].map(c=>[c,composite(row,probe,c).encoded]));
      probe.discrimination=Object.fromEntries(Object.entries(probe.controls).map(([key,v])=>[key,Math.max(...v.map((x,i)=>Math.abs(x-probe.expected.encoded[i])))]));
      selected.push(probe);
      if(selected.length>=24)break;
    }
    // Prefer meaningful error controls and retain different actual layer classes.
    selected.sort((a,b)=>Object.values(b.discrimination).reduce((a,b)=>a+b,0)-Object.values(a.discrimination).reduce((a,b)=>a+b,0));
    row.probes=[...new Set([selected.find(p=>p.opaque),selected.find(p=>!p.opaque&&p.glass.length>1),...selected].filter(Boolean))].slice(0,8);
    assert(row.probes.length,`no stable actual glazing rays in ${row.name}; report the gap rather than fabricate a plane`);
    row.coverage={candidates:candidates.size,selected:row.probes.length,opaque:row.probes.filter(p=>p.opaque).length,
      cabin:row.probes.filter(p=>p.opaque?.tags.every(t=>t>11.5)).length,
      background:row.probes.filter(p=>!p.opaque).length,multi_pane:row.probes.filter(p=>p.glass.length>1).length};
  }
  template.source={...glazingSource,geometry:hashes};return template;
}

export function oracleSelfTest(){
  const fixture=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/light-models.json.gz',root))));
  for(const c of fixture.cases.filter((_,i)=>i%113===0)){
    const actual=sourcePhong(c.input);for(const key of ['diffuse','specular'])actual.phong[key].forEach((v,i)=>assert(Math.abs(v-c.output.phong[key][i])<1e-12));
  }
  assert.equal(half(1+2**-11),1);assert.equal(half(1+3*2**-11),1+2**-9);
  const fog={near:10,far:30,color:[.4,.5,.6],enabled:true};
  assert.deepEqual(sourceFog([.1,.2,.3],.7,fog,20),[.25,.35,.45].map((_,i)=>([.1,.2,.3][i]+Math.fround(fog.color[i]))*.5).concat(.7));
  const rays=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/hatch-glazing-rays.json.gz',root))));
  const actual=makePlan(rays.template);
  for(const row of rays.observations){
    const computed=actual.rows.find(r=>r.name===row.name);
    assert.deepEqual(computed.probes.map(p=>({pixel:p.pixel,opaque_face:p.opaque?.face??null,glass_faces:p.glass.map(g=>g.face),encoded:p.expected.encoded,discrimination:p.discrimination})),row.probes,'actual source geometry/layer/grade fixture drift');
  }
  return {material,light_cases:fixture.cases.length,ray_probes:rays.coverage.probes,half_rounding:'ECMAScript Float16Array, f32 input, ties-to-even',source:glazingSource};
}
