// Pinned meshoptimizer1.1.1 MIT codec, no workers or gameplay state.
import {MeshoptDecoder} from './vendor/meshopt_decoder.mjs';
const MAX_CALL=1024*1024;
function decode(target,count,stride,source,mode,filter){
 if(!(target instanceof Uint8Array)||!(source instanceof Uint8Array)||!Number.isSafeInteger(count)||!Number.isSafeInteger(stride)||count<=0||stride<=0||target.length!==count*stride||Math.ceil(count/4)*4*stride+source.length>MAX_CALL)throw Error('bounded Source meshopt bridge');
 if(!['ATTRIBUTES','TRIANGLES'].includes(mode)||!['NONE','EXPONENTIAL','OCTAHEDRAL'].includes(filter))throw Error('unsupported Source meshopt bridge mode');
 MeshoptDecoder.decodeGltfBuffer(target,count,stride,source,mode,filter);
}
export async function prepareMeshopt(WebGame){
 if(!MeshoptDecoder.supported)throw Error('Source detailed actors require meshoptimizer WebAssembly');
 await MeshoptDecoder.ready;
 WebGame.install_meshopt_decoder(decode);
}
