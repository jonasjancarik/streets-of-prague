// Literal source shader specialization; CPU only. Never starts a GPU/browser.
import{readFileSync,writeFileSync}from'node:fs';import{createHash}from'node:crypto';import ts from'typescript';
const root=new URL('../',import.meta.url),three=new URL('../',import.meta.resolve('three')),hash=b=>createHash('sha256').update(b).digest('hex');
if(JSON.parse(readFileSync(new URL('package.json',three))).version!=='0.187.0')throw Error('pinned Three187 changed');
const original=readFileSync(new URL('src/renderers/webgpu/utils/WebGPUTexturePassUtils.js',three));
if(hash(original)!=='d15c9b19468eac2c89457e1606af85fe5f9221afbb78cd8717f27ead9e59bf38')throw Error('source mip utility changed');
const ast=ts.createSourceFile('TexturePassUtils.js',original.toString(),ts.ScriptTarget.Latest,true),found=[];
function visit(n){if(ts.isVariableDeclaration(n)&&n.name.getText(ast)==='mipmapSource')found.push(n.initializer.getText(ast));n.forEachChild(visit);}visit(ast);if(found.length!==1)throw Error('source shader declaration moved');
const shader=new Function('return '+found[0])(),marker='@group( 0 ) @binding( 1 )',first=shader.indexOf(marker),array=shader.lastIndexOf(marker,shader.indexOf('var img2dArray')),end=shader.indexOf('const faceMat');
if(first<0||array<=first||end<=array)throw Error('source array specialization boundaries moved');
const output='// Literal Three187 WebGPUTexturePassUtils array-layer0 mip path.\n// MIT: rust/licenses/three-LICENSE.txt. Source SHA256 '+hash(original)+'\n// Only unused 2D/cube declarations/entrypoints removed; vertex/array code unchanged.\n'+shader.slice(0,first)+shader.slice(array,end).trimEnd()+'\n';
const path=new URL('rust/shaders/plaster_mips.wgsl',root);if(process.argv.includes('--check')){if(readFileSync(path,'utf8').replaceAll('\r\n','\n')!==output)throw Error('literal source shader differs; no silent repin');}else writeFileSync(path,output);
console.log(JSON.stringify({source_sha256:hash(original),full_shader_sha256:hash(shader),specialized_sha256:hash(output),gpu_executed:false}));
