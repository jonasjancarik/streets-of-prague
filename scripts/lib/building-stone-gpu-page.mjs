// Executed only in the root-owned, GPU-authorized blank reference page.
export async function runSource({ bundle, instantiateText, walls, limits }) {
    const Base = await import('three'), GPU = await import('three/webgpu'), TSL = await import('three/tsl'), { default: proj4 } = await import('/proj4.js');
    const THREE = { ...Base, ...GPU, ShaderChunk: Base.ShaderChunk }, clock = { now: 1234567 }, source = new Function('return (' + instantiateText + ')')()(bundle, THREE, TSL, proj4, clock);
    const facades = source.load('src/facades.ts'), finishes = source.load('src/facadeFinishes.ts'), passage = source.load('src/passageMaterial.ts'), strips = source.load('src/reflections.ts');
    if (matchMedia('(pointer: coarse)').matches)
        throw Error('desktop canonical source atlas policy required');
    await facades.loadFacadeAtlas();
    finishes.loadFacadeFinishes();
    passage.passageView(true);
    strips.loadStrips();
    const end = performance.now() + 60000;
    while (!facades.FACADE_ON.value || !finishes.facadeFinishes.plaster || !finishes.facadeFinishes.masks || !finishes.facadeFinishes.shops || !finishes.facadeFinishes.signs || !strips.STRIPS_ON.value || !(passage.passageAtlas.value.image instanceof HTMLImageElement)) {
        if (performance.now() > end)
            throw Error('genuine source atlas/finishes/strips/passage readiness failed');
        await new Promise(r => setTimeout(r, 10));
    }
    const atlas = facades.FACADE_ATLAS.value;
    if (atlas.image.width !== 256 || atlas.image.height !== 512 || atlas.image.depth !== 144)
        throw Error('actual source array policy changed');
    // Graph construction follows actual completed resource publication.
    const building = source.load('src/webgpu/buildings.ts'), common = source.load('src/webgpu/common.ts'), shading = source.load('src/shading.ts'), clouds = source.load('src/clouds.ts'), skyModule = source.load('src/sky.ts'), weather = source.load('src/weather.ts'), grade = source.load('src/grade.ts');
    const adapter = await navigator.gpu?.requestAdapter({ powerPreference: 'high-performance' });
    if (!adapter || adapter.info.isFallbackAdapter !== false)
        throw Error('real nonfallback GPU required');
    if (adapter.limits.maxTextureDimension2D < 4096 || adapter.limits.maxTextureArrayLayers < 144)
        throw Error('genuine source reference resource limits unsupported (not a Portable qualification)');
    const { GPUFeatureName } = await import('/three/src/renderers/webgpu/utils/WebGPUConstants.js');
    const requiredFeatures = Object.values(GPUFeatureName).filter(name => adapter.features.has(name));
    const device = await adapter.requestDevice({ requiredFeatures }), errors = [], resources = [], bindLayouts = [], binds = [], uniformWrites = new Map, ids = new WeakMap;
    let nextId = 0, textureBytes = 0, bufferBytes = 0;
    device.addEventListener('uncapturederror', e => errors.push(String(e.error?.message ?? e.error)));
    const id = x => {
        if (!ids.has(x))
            ids.set(x, ++nextId);
        return ids.get(x);
    };
    const queue = new Proxy(device.queue, { get(t, k) {
            if (k === 'writeBuffer')
                return (b, off, data, dataOff = 0, size) => {
                    if (b.usage & GPUBufferUsage.UNIFORM) {
                        const elem = data.BYTES_PER_ELEMENT ?? 1, start = (data.byteOffset ?? 0) + dataOff * elem, len = size === undefined ? data.byteLength - dataOff * elem : size * elem;
                        uniformWrites.set(id(b), { offset: off, bytes: Array.from(new Uint8Array(data.buffer ?? data, start, len)) });
                    }
                    return t.writeBuffer(b, off, data, dataOff, size);
                };
            const v = Reflect.get(t, k, t);
            return typeof v === 'function' ? v.bind(t) : v;
        } });
    const observed = new Proxy(device, { get(t, k) {
            if (k === 'queue')
                return queue;
            if (k === 'createTexture')
                return d => {
                    const size = Array.isArray(d.size) ? d.size : [d.size.width, d.size.height ?? 1, d.size.depthOrArrayLayers ?? 1], bpp = d.format.startsWith('rgba32') ? 16 : d.format.startsWith('rgba16') ? 8 : d.format.startsWith('rg16') ? 4 : d.format.startsWith('r8') ? 1 : 4;
                    let bytes = 0;
                    for (let l = 0; l < (d.mipLevelCount ?? 1); l++)
                        bytes += Math.max(1, size[0] >> l) * Math.max(1, size[1] >> l) * (size[2] ?? 1) * bpp * (d.sampleCount ?? 1);
                    if (!Number.isSafeInteger(bytes) || bytes <= 0 || !size.every(x => Number.isInteger(x) && x > 0))
                        throw Error('unaccountable texture descriptor');
                    textureBytes += bytes;
                    if (textureBytes > 256 * 1024 * 1024)
                        throw Error('reference aggregate texture creation cap');
                    const x = t.createTexture(d);
                    resources.push({ id: id(x), kind: 'texture', descriptor: JSON.parse(JSON.stringify(d)), logical_bytes: bytes });
                    return x;
                };
            if (k === 'createSampler')
                return d => { const x = t.createSampler(d); resources.push({ id: id(x), kind: 'sampler', descriptor: JSON.parse(JSON.stringify(d)) }); return x; };
            if (k === 'createBuffer')
                return d => {
                    bufferBytes += Number(d.size);
                    if (bufferBytes > 128 * 1024 * 1024)
                        throw Error('reference aggregate buffer creation cap');
                    const x = t.createBuffer(d);
                    resources.push({ id: id(x), kind: 'buffer', descriptor: JSON.parse(JSON.stringify(d)) });
                    return x;
                };
            if (k === 'createBindGroupLayout')
                return d => { const x = t.createBindGroupLayout(d); bindLayouts.push({ id: id(x), descriptor: JSON.parse(JSON.stringify(d)) }); return x; };
            if (k === 'createBindGroup')
                return d => { const x = t.createBindGroup(d); binds.push({ id: id(x), layout: id(d.layout), entries: d.entries.map(e => ({ binding: e.binding, resource: e.resource.buffer ? { buffer: id(e.resource.buffer), offset: e.resource.offset ?? 0, size: e.resource.size ?? e.resource.buffer.size } : { id: id(e.resource) } })) }); return x; };
            const v = Reflect.get(t, k, t);
            return typeof v === 'function' ? v.bind(t) : v;
        } });
    const renderer = new THREE.WebGPURenderer({ device: observed, antialias: false, alpha: true });
    await renderer.init();
    renderer.setPixelRatio(1);
    renderer.setSize(128, 128, false);
    renderer.toneMapping = THREE.NoToneMapping;
    renderer.outputColorSpace = THREE.LinearSRGBColorSpace;
    THREE.DirectionalLight.registerNode(source.load('src/webgpu/clouds.ts').CloudSunNode);
    const scene = new THREE.Scene(), sky = new skyModule.Sky(scene, renderer);
    scene.background = null;
    renderer.toneMapping = THREE.NoToneMapping;
    const placeSun = new Function('sun', 'sky', bundle.sunPlacement);
    const fogBlock = new Function('streetCam', 'weather', 'sky', 'eyeReach', 'scene', 'BACKDROP', bundle.fogBlock), builders = [];
    renderer.debug.onNodeBuilderCreated = (builder, object) => builders.push({ builder, object });
    const legacy = source.load('src/streetMaterial.ts').material, cacheKey = legacy.customProgramCacheKey(), material = renderer.library.fromMaterial(legacy), port = common.ports.filter(p => p.match.test(cacheKey));
    if (!material.isMeshLambertNodeMaterial || port.length !== 1)
        throw Error('actual source Lambert conversion/port changed');
    port[0].port(material, legacy);
    const sourcePolicy = { type: legacy.type, cache_key: cacheKey, converted_type: material.type, vertex_colors: legacy.vertexColors, side: legacy.side, transparent: legacy.transparent, depth_test: legacy.depthTest, depth_write: legacy.depthWrite, depth_func: legacy.depthFunc, fog: legacy.fog, emissive: legacy.emissive.toArray(), profile: bundle.profile };
    if (legacy.side !== THREE.FrontSide || legacy.transparent || !legacy.depthWrite || legacy.depthFunc !== THREE.LessEqualDepth || legacy.emissive.toArray().some(x => x !== 0))
        throw Error('source stone render state changed');
    const target32 = new THREE.RenderTarget(128, 128, { type: THREE.FloatType, format: THREE.RGBAFormat, depthBuffer: true, samples: 0 }), target16 = new THREE.RenderTarget(128, 128, { type: THREE.HalfFloatType, format: THREE.RGBAFormat, depthBuffer: true, samples: 0 });
    target32.texture.colorSpace = target16.texture.colorSpace = THREE.NoColorSpace;
    const diagnostics = { coverage: TSL.vec4(1, 1, 1, 1), emissive: TSL.vec4(building.REFERENCE.streetGlassLight, 1), color: TSL.vec4(building.REFERENCE.streetWallColor, 1), normal_geometry: TSL.vec4(TSL.normalWorldGeometry, 1), normal_relief_view: TSL.vec4(building.REFERENCE.streetWallNormal, 1), plaster: building.REFERENCE.plasterScan(), plaster_uv_footprint: TSL.Fn(() => { const f = building.REFERENCE.facadeAttr(), d = TSL.attribute('detail', 'vec4'); return TSL.vec4(f.xy.add(TSL.vec2(.71, .83).mul(d.w)).mul(.5), TSL.length(TSL.abs(TSL.dFdx(f).xy).add(TSL.abs(TSL.dFdy(f).xy))), 1); })(), depth_ao: TSL.vec4(TSL.positionView.z.negate(), building.REFERENCE.buildingGraph.ambient, 0, 1) };
    const diagnosticMaterials = Object.fromEntries(Object.entries(diagnostics).map(([key, node]) => { const m = new THREE.MeshBasicNodeMaterial(); m.side = legacy.side; m.depthFunc = legacy.depthFunc; m.toneMapped = false; m.fog = false; m.fragmentNode = TSL.Fn(() => { TSL.If(building.REFERENCE.cutMask.not(), () => TSL.Discard()); return node; })(); return [key, m]; }));
    const serialize = v => v?.isTexture ? { texture_uuid: v.uuid, width: v.image?.width, height: v.image?.height, depth: v.image?.depth ?? 1, color_space: v.colorSpace, flip_y: v.flipY, premultiply: v.premultiplyAlpha, mipmaps: v.generateMipmaps, wrap_s: v.wrapS, wrap_t: v.wrapT, min_filter: v.minFilter, mag_filter: v.magFilter, anisotropy: v.anisotropy } : v?.toArray ? v.toArray() : typeof v === 'number' || typeof v === 'boolean' ? v : Array.isArray(v) || ArrayBuffer.isView(v) ? Array.from(v) : null;
    const textures = Object.fromEntries(Object.entries({ facade_atlas: atlas, ...finishes.facadeFinishes, strips: strips.STRIPS.value, passage: passage.passageAtlas.value, noise: shading.NOISE.value, cloud: clouds.CLOUD_MAP.value }).map(([k, v]) => [k, serialize(v)]));
    const bytesToBase64 = bytes => {
        let s = '';
        for (let i = 0; i < bytes.length; i += 32768)
            s += String.fromCharCode(...bytes.subarray(i, i + 32768));
        return btoa(s);
    };
    let jobs = 0, readbackTotal = 0;
    const summary = [];
    async function capture(mesh, camera, kind, stem, frame) {
        if (++jobs > limits.max_jobs)
            throw Error('reference job cap');
        const target = kind === 'hdr' ? target16 : target32;
        mesh.material = kind === 'hdr' ? material : diagnosticMaterials[kind];
        renderer.setRenderTarget(target);
        renderer.setClearColor(0, 0);
        renderer.clear();
        await renderer.renderAsync(scene, camera);
        const raw = await renderer.readRenderTargetPixelsAsync(target, 0, 0, 128, 128), bytes = new Uint8Array(raw.buffer, raw.byteOffset, raw.byteLength);
        readbackTotal += bytes.length;
        if (readbackTotal > limits.max_readback_bytes)
            throw Error('readback cap');
        const copy = new Uint8Array(bytes);
        let covered = null;
        if (kind !== 'hdr') {
            const floats = new Float32Array(copy.buffer);
            if (!floats.every(Number.isFinite))
                throw Error('nonfinite actual source diagnostic');
            if (kind === 'coverage') {
                covered = 0;
                for (let i = 0; i < floats.length; i += 4) {
                    if (![0, 1].includes(floats[i]) || ![1, 2, 3].every(k => floats[i + k] === floats[i]))
                        throw Error('raw source coverage is not exact binary RGBA');
                    covered += floats[i];
                }
                if (!covered && stem.endsWith('-front'))
                    throw Error('baseline fixture did not cover any pixel');
            }
        }
        renderer.clear();
        await renderer.renderAsync(scene, camera);
        const second = await renderer.readRenderTargetPixelsAsync(target, 0, 0, 128, 128), again = new Uint8Array(second.buffer, second.byteOffset, second.byteLength);
        readbackTotal += again.length;
        if (readbackTotal > limits.max_readback_bytes)
            throw Error('repeat readback cap');
        if (!copy.every((v, i) => v === again[i]))
            throw Error('source raw repeated capture changed (no tolerance)');
        const shaders = await renderer.debug.getShaderAsync(scene, camera, mesh), uniforms = [];
        for (const x of builders)
            if (x.object.object === mesh || x.object.material === mesh.material) {
                for (const stage of ['vertex', 'fragment'])
                    for (const u of x.builder.uniforms[stage] ?? [])
                        uniforms.push({ stage, name: u.name, type: u.type, value: serialize(u.value) });
            }
        const name = `${stem}-${kind}`;
        await globalThis.saveStoneArtifact(name + '.raw', bytesToBase64(copy));
        await globalThis.saveStoneRecord(name + '.json', { kind, frame, extent: [128, 128], storage: kind === 'hdr' ? 'rgba16float' : 'rgba32float', row_order: 'WebGPU top-left readback, no flip', camera: { projection: camera.projectionMatrix.toArray(), world: camera.matrixWorld.toArray(), view: camera.matrixWorldInverse.toArray(), model_view: mesh.modelViewMatrix.toArray(), normal_view: mesh.normalMatrix.toArray(), model: mesh.matrixWorld.toArray() }, uniforms, uniform_buffer_writes: Array.from(uniformWrites, ([id, v]) => ({ id, ...v })), shaders });
        summary.push({ name, bytes: copy.length, covered_pixels: covered, repeat_exact: true });
        if (errors.length)
            throw Error('uncaptured GPU errors ' + errors.join(';'));
    }
    try {
        for (let index = 0; index < walls.length; index++) {
            const wall = walls[index];
            if (!wall.stone_indices)
                continue;
            const [vb, ab, ib] = await Promise.all(['v44', 'a36', 'indices'].map(s => fetch('/geometry/' + wall.stem + '.' + s).then(r => {
                if (!r.ok)
                    throw Error('geometry fetch');
                return r.arrayBuffer();
            })));
            const v = new THREE.InterleavedBuffer(new Float32Array(vb), 11), a = new THREE.InterleavedBuffer(new Float32Array(ab), 9), geometry = new THREE.BufferGeometry();
            for (const [n, size, off, b] of [['position', 3, 0, v], ['normal', 3, 3, v], ['color', 3, 6, v], ['facade', 4, 0, a], ['detail', 4, 4, a], ['sky', 1, 8, a]])
                geometry.setAttribute(n, new THREE.InterleavedBufferAttribute(b, size, off));
            geometry.setIndex(new THREE.BufferAttribute(new Uint32Array(ib), 1));
            geometry.computeBoundingBox();
            const box = geometry.boundingBox, center = box.getCenter(new THREE.Vector3()), size = box.getSize(new THREE.Vector3()), counts = new Map;
            for (let i = 0; i < v.array.length; i += 11) {
                const n = [v.array[i + 3], v.array[i + 4], v.array[i + 5]];
                if (Math.abs(n[1]) < .2) {
                    const k = n.join(',');
                    counts.set(k, (counts.get(k) ?? 0) + 1);
                }
            }
            const dominant = [...counts].sort((a, b) => b[1] - a[1])[0];
            if (!dominant)
                throw Error('no actual wall normal');
            const n = new THREE.Vector3(...dominant[0].split(',').map(Number)).normalize(), distance = Math.max(size.x, size.y, size.z) * 1.1 + 1, camera = new THREE.PerspectiveCamera(60, 1, .1, 4000);
            camera.coordinateSystem = THREE.WebGPUCoordinateSystem;
            camera.position.copy(center).addScaledVector(n, distance);
            camera.lookAt(center);
            camera.updateProjectionMatrix();
            camera.updateMatrixWorld(true);
            const mesh = new THREE.Mesh(geometry, material);
            scene.add(mesh);
            const setFrame = variant => { clock.now = 1234567; const w = { ...weather.CLEAR, ...variant.weather }; sky.street = true; sky.curve = true; sky.update(43200, w, 300, 172); placeSun(sky.sun, sky); scene.background = new THREE.Color('#2a2622'); fogBlock(true, { now: w }, sky, variant.eyeReach ?? 350, scene, '#2a2622'); scene.background = null; shading.WET.value = variant.wet ?? 0; shading.DIRT.value = variant.dirt ?? 1; shading.CUTAWAY.value.fromArray(variant.cut ?? [0, 0, 0, 0]); return { source_input: { sec_of_day: 43200, day_of_year: 172, real_seconds: 1234.567, street: true, sky_height: 300, eye_reach: variant.eyeReach ?? 350, curve: true, weather: w, wet: shading.WET.value, dirt: shading.DIRT.value, cut: shading.CUTAWAY.value.toArray() }, lighting: { sun_direction: shading.SUN_DIR.value.toArray(), sun_radiance: shading.SUN_LIGHT.value.toArray(), hemi_sky: sky.hemi.color.clone().multiplyScalar(sky.hemi.intensity).toArray(), hemi_ground: sky.hemi.groundColor.clone().multiplyScalar(sky.hemi.intensity).toArray(), cloud: clouds.CLOUD.value.toArray() }, fog: { color: sky.fog.color.toArray(), near: sky.fog.near, far: sky.fog.far }, grade: { exposure: renderer.toneMappingExposure, look: structuredClone(grade.LOOK), look_enabled: grade.LOOK_ON } }; };
            const frame = setFrame({});
            for (const kind of ['hdr', 'coverage'])
                await capture(mesh, camera, kind, wall.stem + '-front', frame);
            if ((wall.group === 0 && wall.case % 4 === 0) || wall.case === 1)
                for (const kind of ['color', 'emissive', 'normal_geometry', 'normal_relief_view', 'plaster', 'plaster_uv_footprint', 'depth_ao'])
                    await capture(mesh, camera, kind, wall.stem + '-front', frame);
            if (index === 0) {
                const tangent = new THREE.Vector3(n.z, 0, -n.x);
                for (const [name, variant] of [['wet', { wet: 1, weather: { wet: 1 } }], ['clean', { dirt: 0 }], ['cut', { cut: [center.x, center.y - 1, center.z, Math.max(size.x, size.z) + 1] }], ['fog', { weather: { cloud: 1, rain: 1, mist: .4 }, eyeReach: 350 }]]) {
                    if (name === 'fog') {
                        camera.position.copy(center).addScaledVector(n, 200);
                        camera.fov = 2 * Math.atan(Math.max(size.x, size.y, size.z) * .6 / 200) * 180 / Math.PI;
                        camera.lookAt(center);
                        camera.updateProjectionMatrix();
                        camera.updateMatrixWorld(true);
                    }
                    const f = setFrame(variant);
                    for (const kind of ['hdr', 'coverage'])
                        await capture(mesh, camera, kind, wall.stem + '-' + name, f);
                }
                setFrame({});
                camera.fov = 60;
                camera.updateProjectionMatrix();
                camera.position.copy(center).addScaledVector(n, 4).addScaledVector(tangent, 3);
                camera.position.y = box.min.y + 1.75;
                camera.lookAt(center.x, box.min.y + 1.6, center.z);
                camera.updateMatrixWorld(true);
                const f = setFrame({});
                for (const kind of ['hdr', 'coverage', 'normal_relief_view', 'plaster_uv_footprint'])
                    await capture(mesh, camera, kind, wall.stem + '-eye-oblique', f);
            }
            scene.remove(mesh);
            geometry.dispose();
        }
        return { adapter: { ...adapter.info, vendor: adapter.info.vendor, architecture: adapter.info.architecture, device: adapter.info.device, description: adapter.info.description, isFallbackAdapter: adapter.info.isFallbackAdapter }, device_limits: Object.fromEntries(Object.getOwnPropertyNames(Object.getPrototypeOf(device.limits)).filter(k => k !== 'constructor').map(k => [k, device.limits[k]])), browser_context: { user_agent: navigator.userAgent, platform: navigator.platform, source_sign_font_checks: { georgia: document.fonts.check('bold 46px Georgia'), sans_serif: document.fonts.check('bold 44px sans-serif') } }, required_features: requiredFeatures, source_policy: sourcePolicy, textures, resources, bind_layouts: bindLayouts, binds, logical_created_texture_bytes: textureBytes, logical_created_buffer_bytes: bufferBytes, jobs: summary, readback_bytes: readbackTotal, errors, qualified: false, qualification: 'Actual source-only GPU observation. No native stone material comparison, facade replacement, numeric tolerance, performance or release acceptance.' };
    }
    finally {
        target16.dispose();
        target32.dispose();
        for (const m of Object.values(diagnosticMaterials))
            m.dispose();
        material.dispose();
        renderer.dispose();
        device.destroy();
    }
}
