// Durable Stage 1 platform probe. This tests APIs, not Rust rendering or headset parity.
import { createServer } from 'node:http';
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { chromium } from 'playwright';
import { checkIn } from './game-lock.mjs';
import { gpuFlags } from './gpu-flags.mjs';
const output = resolve(process.argv[2] || 'docs/evidence/rust-phase1/browser-capabilities.json');
const slot = await checkIn('game', 'Rust Stage 1 capability probe');
await slot.take();
const server = createServer((_, response) => { response.setHeader('Content-Type','text/html');response.end('<!doctype html><title>Rust capability probe</title>'); });
await new Promise(resolve => server.listen(0,'127.0.0.1',resolve));
let browser;
try {
  browser = await chromium.launch({ channel:'chrome',headless:true,args:gpuFlags() });
  const page = await browser.newPage();
  await page.goto(`http://127.0.0.1:${server.address().port}`);
  const result = await page.evaluate(async () => {
    const report = { userAgent:navigator.userAgent,secureContext:isSecureContext };
    const canvas = document.createElement('canvas');canvas.width=canvas.height=16;
    const gl = canvas.getContext('webgl2',{preserveDrawingBuffer:true});
    report.webgl2 = {available:!!gl};
    if (gl) {
      const compile = (type,source) => { const shader=gl.createShader(type);gl.shaderSource(shader,source);gl.compileShader(shader);if (!gl.getShaderParameter(shader,gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(shader));return shader; };
      const program = gl.createProgram();
      gl.attachShader(program,compile(gl.VERTEX_SHADER,'#version 300 es\nvoid main(){vec2 p[3]=vec2[3](vec2(-1.,-1.),vec2(3.,-1.),vec2(-1.,3.));gl_Position=vec4(p[gl_VertexID],0.,1.);}'));
      gl.attachShader(program,compile(gl.FRAGMENT_SHADER,'#version 300 es\nprecision highp float;out vec4 color;void main(){color=vec4(1.,0.,0.,1.);}'));
      gl.linkProgram(program);if(!gl.getProgramParameter(program,gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(program));
      gl.useProgram(program);gl.drawArrays(gl.TRIANGLES,0,3);
      const pixel = new Uint8Array(4);gl.readPixels(8,8,1,1,gl.RGBA,gl.UNSIGNED_BYTE,pixel);
      const debug = gl.getExtension('WEBGL_debug_renderer_info');
      report.webgl2 = { available:true,trianglePixel:[...pixel],error:gl.getError(),renderer:debug?gl.getParameter(debug.UNMASKED_RENDERER_WEBGL):gl.getParameter(gl.RENDERER),maxTextureSize:gl.getParameter(gl.MAX_TEXTURE_SIZE),maxVertexAttributes:gl.getParameter(gl.MAX_VERTEX_ATTRIBS) };
      try { await gl.makeXRCompatible();report.webgl2.xrCompatible=true; } catch(e) { report.webgl2.xrCompatible=false;report.webgl2.xrError=String(e); }
    }
    report.webgpu = {available:!!navigator.gpu};
    if(navigator.gpu) {
      const adapter=await navigator.gpu.requestAdapter();
      if(adapter) { const device=await adapter.requestDevice();report.webgpu={available:true,deviceCreated:true,info:{vendor:adapter.info.vendor,architecture:adapter.info.architecture,description:adapter.info.description},limits:{maxBufferSize:adapter.limits.maxBufferSize,maxBindGroups:adapter.limits.maxBindGroups},features:[...adapter.features]};device.destroy(); }
    }
    report.xr = {available:!!navigator.xr,webglLayer:typeof XRWebGLLayer!=='undefined',webglBinding:typeof XRWebGLBinding!=='undefined',webgpuBinding:typeof XRGPUBinding!=='undefined'};
    if(navigator.xr) for(const mode of ['inline','immersive-vr','immersive-ar']) { try { report.xr[mode]=await navigator.xr.isSessionSupported(mode); } catch(e) {report.xr[mode]=String(e);} }
    return report;
  });
  result.checkedAt = new Date().toISOString();
  mkdirSync(dirname(output),{recursive:true});writeFileSync(output,JSON.stringify(result,null,2)+'\n');
  console.log(JSON.stringify(result,null,2));
  if(result.webgl2.trianglePixel?.join(',')!=='255,0,0,255' || result.webgl2.error!==0) throw Error('WebGL2 triangle probe failed');
} finally { await browser?.close();await new Promise(resolve=>server.close(resolve));slot.out(); }
