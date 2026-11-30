// Separate diagnostic counterfactuals, never replacements for shipping graphs.
export const SAMPLER_KINDS=['coverage','sampler_uv','sampler_default_grad','sampler_coarse_grad','sampler_fine_grad','sampler_implicit','sampler_default','sampler_coarse','sampler_fine'];
export function samplerGraphs(TSL,reference,actualPlaster){
 const sample=reference.plasterScan();
 if(!sample.isTextureNode||sample.value!==actualPlaster||!sample.uvNode)throw Error('actual source plaster TextureNode/UV identity required');
 const uv=sample.uvNode;
 const derivative=(axis,control)=>TSL.wgslFn(`fn stone_${axis}_${control}(p:vec2<f32>)->vec2<f32>{return dpd${axis}${control==='default'?'':control[0].toUpperCase()+control.slice(1)}(p);}`)(uv);
 const pairs=Object.fromEntries(['default','coarse','fine'].map(c=>[c,[derivative('x',c),derivative('y',c)]]));
 return {coverage:TSL.vec4(1,1,1,1),sampler_uv:TSL.vec4(uv,0,1),sampler_implicit:sample,...Object.fromEntries(Object.entries(pairs).flatMap(([c,[dx,dy]])=>[['sampler_'+c+'_grad',TSL.vec4(dx,dy)],['sampler_'+c,sample.grad(dx,dy)]]))};
}
