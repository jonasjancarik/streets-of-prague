// Compare a known clear-background capture region with actual source grade and
// Three RenderOutput/OETF callbacks. This is output correctness, not scene parity.
import {readFileSync,writeFileSync} from 'node:fs';
import {inflateSync} from 'node:zlib';
import {resolve} from 'node:path';
import assert from 'node:assert/strict';
import {sourceOutput} from './rust-reference-grade.mjs';
function png(path) {
  const b=readFileSync(path);assert.equal(b.subarray(0,8).toString('hex'),'89504e470d0a1a0a');
  let width,height;const compressed=[];
  for(let at=8;at<b.length;){
    const length=b.readUInt32BE(at),kind=b.toString('ascii',at+4,at+8),data=b.subarray(at+8,at+8+length);assert.equal(data.length,length);
    if(kind==='IHDR'){width=data.readUInt32BE(0);height=data.readUInt32BE(4);assert.equal(data[8],8);assert.equal(data[9],6);assert.equal(data[12],0);}
    if(kind==='IDAT')compressed.push(data);at+=length+12;
  }
  assert(width>0&&height>0&&width*height<=16*1024*1024);
  const stride=width*4,raw=inflateSync(Buffer.concat(compressed),{maxOutputLength:(stride+1)*height});assert.equal(raw.length,(stride+1)*height);
  const pixels=Buffer.alloc(stride*height);
  const paeth=(a,b,c)=>{const p=a+b-c,pa=Math.abs(p-a),pb=Math.abs(p-b),pc=Math.abs(p-c);return pa<=pb&&pa<=pc?a:pb<=pc?b:c;};
  for(let y=0;y<height;y++){
    const filter=raw[y*(stride+1)];assert(filter<=4);
    for(let x=0;x<stride;x++){
      const at=y*stride+x,left=x>=4?pixels[at-4]:0,up=y?pixels[at-stride]:0,corner=y&&x>=4?pixels[at-stride-4]:0;
      pixels[at]=(raw[y*(stride+1)+1+x]+[0,left,up,Math.floor((left+up)/2),paeth(left,up,corner)][filter])&255;
    }
  }
  return {width,height,at:(x,y)=>Array.from(pixels.subarray((y*width+x)*4,(y*width+x)*4+4))};
}
const path=resolve(process.argv[2]),metadata=JSON.parse(readFileSync(path.replace(/\.png$/i,'.json'),'utf8'));
assert.equal(metadata.shared_lighting.active,true);assert.equal(metadata.shared_lighting.profile,'BaseLightingNoPost');
assert.equal(metadata.capture_output_format,'Rgba8Unorm');
const {source}=metadata.shared_lighting;
const input={exposure:Math.fround(source.exposure),look_enabled:true,look:{shadow:source.look.shadow.map(Math.fround),light:source.look.light.map(Math.fround),sat:Math.fround(source.look.sat),contrast:Math.fround(source.look.contrast)}};
const want=sourceOutput(input,[...source.diagnostic_background_linear,1]).map(v=>Math.round(Math.max(0,Math.min(1,v))*255));
// Inspected walking-eye scene: the narrow sky opening is in the upper centre;
// upper corners contain walls and the HUD. Keep the probe region explicit.
const image=png(path),points=[[.45,.2],[.46,.23],[.47,.25]].map(([x,y])=>[Math.floor(image.width*x),Math.floor(image.height*y)]);
const samples=points.map(([x,y])=>({x,y,pixel:image.at(x,y)}));
for(const sample of samples)for(let c=0;c<4;c++)assert(Math.abs(sample.pixel[c]-want[c])<=1,`source output ${path} at ${sample.x},${sample.y}: ${sample.pixel} != ${want}`);
const report={passed:true,profile:'BaseLightingNoPost',expected:want,samples,tolerance_bytes:1,qualification:'Actual captured RGBA8 bytes against actual source grade/Three output callbacks; HalfFloat/f32/UNORM rounding allowance. Known clear diagnostic background points only; no full scene, lighting, alpha-blend, HUD or performance parity claim.'};
writeFileSync(path.replace(/\.png$/i,'.output-check.json'),JSON.stringify(report,null,2));console.log(`Passed: source filmic/LOOK/OETF encoded exactly once into native PNG (${want.join(',')})`);
