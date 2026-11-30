import{test}from'node:test';import assert from'node:assert/strict';import*as TSL from'three/tsl';import{Texture}from'three';import{samplerGraphs,SAMPLER_KINDS}from'../lib/building-stone-sampler.mjs';
test('diagnostic TextureNode alternatives retain exact texture/UV and positive WGSL gradient controls',()=>{
 // Graph identity/unit test only; this empty test Texture is never decoded,
 // uploaded or admitted as canonical source readiness.
 const texture=new Texture,uv=TSL.attribute('facade','vec4').xy,sample=TSL.texture(texture,uv),g=samplerGraphs(TSL,{plasterScan:()=>sample},texture);
 assert.deepEqual(Object.keys(g).sort(),[...SAMPLER_KINDS].sort());assert.equal(g.sampler_implicit,sample);assert.equal(sample.gradNode,null);
 for(const c of ['default','coarse','fine']){const node=g['sampler_'+c];assert.equal(node.value,texture);assert.equal(node.uvNode,uv);const suffix=c==='default'?'':c[0].toUpperCase()+c.slice(1);for(const[i,axis]of['x','y'].entries()){assert.equal(node.gradNode[i].functionNode.code,`fn stone_${axis}_${c}(p:vec2<f32>)->vec2<f32>{return dpd${axis}${suffix}(p);}`);assert.equal(node.gradNode[i].parameters[0],uv);}}
});
test('missing/mismatched actual source texture or UV is refused before resource work',()=>{const texture=new Texture,sample=TSL.texture(texture,TSL.vec2(0));assert.throws(()=>samplerGraphs(TSL,{plasterScan:()=>sample},new Texture),/identity/);assert.throws(()=>samplerGraphs(TSL,{plasterScan:()=>TSL.vec4(1)},texture),/identity/);});
