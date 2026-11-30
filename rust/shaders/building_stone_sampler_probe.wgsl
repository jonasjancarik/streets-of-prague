// Explanatory counterfactuals only; production scan/implicit LOD is unchanged.
@fragment fn sampler_uv(input:Output)->@location(0) vec4<f32>{cut(input.world);return vec4(plaster_uv(facade_at(input.facade),input.detail),0.,1.);}
@fragment fn sampler_default_grad(input:Output)->@location(0) vec4<f32>{cut(input.world);let uv=plaster_uv(facade_at(input.facade),input.detail);return vec4(dpdx(uv),dpdy(uv));}
@fragment fn sampler_coarse_grad(input:Output)->@location(0) vec4<f32>{cut(input.world);let uv=plaster_uv(facade_at(input.facade),input.detail);return vec4(dpdxCoarse(uv),dpdyCoarse(uv));}
@fragment fn sampler_fine_grad(input:Output)->@location(0) vec4<f32>{cut(input.world);let uv=plaster_uv(facade_at(input.facade),input.detail);return vec4(dpdxFine(uv),dpdyFine(uv));}
@fragment fn sampler_implicit(input:Output)->@location(0) vec4<f32>{cut(input.world);return scan(facade_at(input.facade),input.detail);}
@fragment fn sampler_default(input:Output)->@location(0) vec4<f32>{cut(input.world);let uv=plaster_uv(facade_at(input.facade),input.detail);return textureSampleGrad(plaster,plaster_sampler,uv,dpdx(uv),dpdy(uv));}
@fragment fn sampler_coarse(input:Output)->@location(0) vec4<f32>{cut(input.world);let uv=plaster_uv(facade_at(input.facade),input.detail);return textureSampleGrad(plaster,plaster_sampler,uv,dpdxCoarse(uv),dpdyCoarse(uv));}
@fragment fn sampler_fine(input:Output)->@location(0) vec4<f32>{cut(input.world);let uv=plaster_uv(facade_at(input.facade),input.detail);return textureSampleGrad(plaster,plaster_sampler,uv,dpdxFine(uv),dpdyFine(uv));}
