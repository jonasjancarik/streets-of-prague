// Browser-compatible observation guards. Keep genuine branded objects, never
// pass a GPUDevice/GPUQueue Proxy across WebIDL boundaries such as configure().
export function wrapOwnMethods(object, hooks) {
    const undo = [];
    try {
        for (const [name, hook] of Object.entries(hooks)) {
            const original = object[name];
            if (typeof original !== 'function')
                throw Error('missing native observation method ' + name);
            const descriptor = Object.getOwnPropertyDescriptor(object, name);
            Object.defineProperty(object, name, { configurable: true, writable: true, value: (...args) => hook(original.bind(object), ...args) });
            undo.push(() => descriptor ? Object.defineProperty(object, name, descriptor) : delete object[name]);
        }
    }
    catch (e) {
        for (const restore of undo.reverse())
            restore();
        throw e;
    }
    return () => { for (const restore of undo.reverse())
        restore(); };
}
export function requireWebGpuBackend(renderer, device, features) {
    if (renderer.backend?.isWebGPUBackend !== true || renderer.backend.device !== device)
        throw Error('source reference requires exact real WebGPU backend/device; fallback rejected');
    for (const name of features)
        if (!device.features.has(name))
            throw Error('source reference missing requested actual device feature ' + name);
}
export function requireWgslCapture(shaders, uniformWrites, resources) {
    if (!/@vertex\b/.test(shaders.vertexShader) || !/@fragment\b/.test(shaders.fragmentShader) || /^\s*#version/m.test(shaders.vertexShader + shaders.fragmentShader))
        throw Error('source capture is not real WGSL; fallback shader rejected');
    if (![...uniformWrites.values()].some(x => x.bytes.length > 0) || !resources.some(x => x.kind === 'texture') || !resources.some(x => x.kind === 'buffer' && (x.descriptor.usage & 64)))
        throw Error('source WGSL capture missing actual uploaded uniforms/resources');
}
