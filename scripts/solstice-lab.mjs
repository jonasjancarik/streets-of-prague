// Run from the graphics-next checkout. See docs/solstice-lab.md.
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { resolve } from 'node:path';
import { checkIn } from './game-lock.mjs';

const root = resolve('docs/evidence/solstice');
const out = resolve('docs/evidence/square');
mkdirSync(out, { recursive: true });
const mode = process.argv[2];
if (mode === 'prepare') {
  // This landmark uses KHR_mesh_quantization with padded short and byte triples.
  const b = readFileSync('public/old-town-square/south-perimeter.glb');
  const end = 20 + b.readUInt32LE(12);
  const scene = JSON.parse(b.subarray(20, end));
  const bin = b.subarray(end + 8);
  const chunks = [];
  let offset = 0;
  for (const [i, v] of scene.bufferViews.entries()) {
    let data = bin.subarray(v.byteOffset, v.byteOffset + v.byteLength);
    if (i < 2) {
      const a = scene.accessors[i];
      if (a.componentType !== [5122, 5120][i] || !a.normalized || a.type !== 'VEC3')
        throw Error('Unexpected landmark encoding');
      const floats = new Float32Array(a.count * 3);
      const divisor = i ? 127 : 32767;
      for (let k = 0; k < floats.length; k++) {
        const p = Math.floor(k / 3) * v.byteStride + k % 3 * (i ? 1 : 2);
        floats[k] = Math.max(-1, (i ? data.readInt8(p) : data.readInt16LE(p)) / divisor);
      }
      for (const key of ['min', 'max'])
        if (a[key]) a[key] = a[key].map(x => Math.fround(x / divisor));
      data = Buffer.from(floats.buffer);
      a.componentType = 5126;
      delete a.normalized;
      delete v.byteStride;
    }
    v.byteOffset = offset;
    v.byteLength = data.length;
    const pad = (4 - data.length % 4) % 4;
    chunks.push(data, Buffer.alloc(pad));
    offset += data.length + pad;
  }
  delete scene.extensionsUsed;
  delete scene.extensionsRequired;
  scene.buffers = [{ uri: 'square.bin', byteLength: offset }];
  writeFileSync(out + '/square.bin', Buffer.concat(chunks));
  writeFileSync(out + '/square.gltf', JSON.stringify(scene));

  // Modify only the disposable pinned checkout. Keep timestamp slots populated
  // when skipping the GI passes. The control uses a simple ambient sky term.
  if (execFileSync('git', ['rev-parse', 'HEAD'], { cwd: root, encoding: 'utf8' }).trim()
      !== '7f12a9e7e22088c67099092ba39b46b3bca509d1') throw Error('Unexpected Solstice revision');
  function patch(file, changes) {
    const path = root + '/' + file;
    let src = readFileSync(path, 'utf8').replaceAll('\r\n', '\n');
    if (src.startsWith('// Prague lab')) return;
    for (const [from, to] of changes) {
      if (!src.includes(from)) throw Error('Missing ' + from);
      src = src.replace(from, to);
    }
    writeFileSync(path, '// Prague lab\n' + src);
  }
  patch('crates/solstice-render/src/renderer.rs', [
    ['self.volume.record(', `if environment.gi_intensity == 0.0 {
            for id in section::GI_CULL..=section::GI_LIGHT {
                mark(&self.profiler, &mut encoder, id);
            }
        } else { self.volume.record(`],
    ['self.profiler.as_ref(),\n        );\n\n        let sized', 'self.profiler.as_ref(),\n        ); }\n\n        let sized'],
    ['self.screen_gi\n            .record(&mut encoder, &sized.screen_gi, &self.environment, parity);',
     'if environment.gi_intensity != 0.0 { self.screen_gi.record(&mut encoder, &sized.screen_gi, &self.environment, parity); }']
  ]);
  patch('crates/solstice-render/shaders/lighting/deferred.wgsl', [
    ['let gi = textureLoad(gi_tex, pixel, 0);', `var gi = vec4f(PI * clear_sky_radiance(vec3f(0.0, 1.0, 0.0)) * (0.6 + 0.4 * normal.y), 1.0);
    if frame.gi_intensity > 0.0 { gi = textureLoad(gi_tex, pixel, 0) * vec4f(vec3f(frame.gi_intensity), 1.0); }`],
    ['let irradiance = gi.rgb * frame.gi_intensity;', 'let irradiance = gi.rgb;'],
    ['let reflection = reflection_on_surface(pixel, world, normal, distance);',
     'var reflection = vec4f(0.0); if frame.gi_intensity > 0.0 { reflection = reflection_on_surface(pixel, world, normal, distance); }']
  ]);
  patch('apps/viewer/src/main.rs', [
    ['let mut clock = options.clock;\n        for frame in 0..options.frames {',
     'if std::env::var_os("PRAGUE_OVERHEAD").is_some() { camera.fov_y = 38.0_f32.to_radians(); }\n        let mut clock = options.clock;\n        for frame in 0..options.frames {'],
    ['let mut slowest = 0.0_f32;', `println!("adapter {:?}", gpu.adapter_info);
        let ambient = std::env::var_os("PRAGUE_AMBIENT").is_some();
        let mut samples = Vec::new();
        let mut slowest = 0.0_f32;`],
    ['let environment = light(&mut clock, options.environment, 1.0 / 60.0);',
     'let mut environment = light(&mut clock, options.environment, 1.0 / 60.0); if ambient { environment.gi_intensity = 0.0; }'],
    ['if frame > 10 {', 'if frame >= 60 {\n                samples.push(last_time.elapsed().as_secs_f64()*1000.0);'],
    ['save_png(&gpu, &target, options.size, path)?;', 'println!("samples {:?}", samples);\n        save_png(&gpu, &target, options.size, path)?;']
  ]);
} else if (mode === 'bake') {
  execFileSync(root + '/target/release/bake', ['--gltf', 'square.gltf', '--ground',
    '--texture-size', '2048', '--output', 'square.solstice'], { cwd: out, stdio: 'inherit' });
} else if (mode === 'preview' || mode === 'bench') {
  const preview = mode === 'preview';
  const slot = await checkIn('bench', 'Solstice square');
  await slot.take();
  const views = { eye: '-50,1.7,6,-1.88,0.29', overhead: '-10,90,10,0,-1.57078' };
  const frames = preview ? 72 : 300;
  for (const [view, camera] of Object.entries(views)) {
    for (const variant of preview ? ['preview'] : ['ambient1', 'gi1', 'gi2', 'ambient2']) {
      const name = view + '-' + variant;
      const env = { ...process.env };
      delete env.PRAGUE_AMBIENT;
      delete env.PRAGUE_OVERHEAD;
      if (view === 'overhead') env.PRAGUE_OVERHEAD = '1';
      if (variant.startsWith('ambient')) env.PRAGUE_AMBIENT = '1';
      const log = execFileSync(root + '/target/release/viewer', ['square.solstice',
        '--capture', name + '.png', '--size', preview ? '800x450' : '1600x900',
        '--quality', 'high', '--camera', camera, '--sun', '-0.8,0.55,-0.23',
        '--frames', String(frames), '--move', preview ? '0' : '0.02'],
      { cwd: out, env, encoding: 'utf8' });
      writeFileSync(out + '/' + name + '.log', log);
      const times = JSON.parse(log.match(/^samples (.+)$/m)[1]).sort((a,b) => a-b);
      if (times.length !== frames - 60 || !log.includes('no GPU errors') || log.includes('WARNING:'))
        throw Error('Check capture ' + name);
      const ms = [0.5, 0.95, 0.99, 1].map(q => times[Math.ceil(q * times.length)-1].toFixed(2));
      console.log(name, 'median/p95/p99/max ms', ms.join('/'), 'fps',
        (times.length*1000/times.reduce((a,b) => a+b)).toFixed(1),
        'GPU mean ms', log.match(/gpu ms on average: .*total ([.\d]+)/)?.[1]);
    }
  }
  slot.out();
} else throw Error('Choose prepare, bake, preview or bench');
