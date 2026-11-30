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
    return () => {
        for (const restore of undo.reverse())
            restore();
    };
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
    if (![...uniformWrites.values()].some(x => x.bytes.length > 0 && x.write_count > 0) || !resources.some(x => x.kind === 'texture') || !resources.some(x => x.kind === 'buffer' && (x.descriptor.usage & 64)))
        throw Error('source WGSL capture missing actual uploaded uniforms/resources');
}
const byteView = data => { if (!ArrayBuffer.isView(data) && !(data instanceof ArrayBuffer))
    throw Error('unqualified uniform CPU storage'); return ArrayBuffer.isView(data) ? new Uint8Array(data.buffer, data.byteOffset, data.byteLength) : new Uint8Array(data); };
// Cold observer scratch. Weak ownership does not retain retired GPU buffers.
// Creation is observed before accepting WebGPU's specified zero initialization;
// all partial writes are merged, never replaced by only the last write range.
export class UniformUploads {
    constructor({ maxBufferBytes = 65536, maxCreatedBytes = 8 * 1024 * 1024 } = {}) { this.states = new WeakMap; this.maxBufferBytes = maxBufferBytes; this.maxCreatedBytes = maxCreatedBytes; this.createdBytes = 0; }
    create(buffer, descriptor, id) { const size = Number(descriptor.size); if (this.states.has(buffer) || !Number.isSafeInteger(size) || size <= 0 || size % 4 || size > this.maxBufferBytes || buffer.size !== size || !(buffer.usage & 64) || descriptor.mappedAtCreation)
        throw Error('unqualified observed uniform buffer creation'); if (this.createdBytes + size > this.maxCreatedBytes)
        throw Error('uniform observer cumulative CPU byte cap'); this.createdBytes += size; this.states.set(buffer, { id, size, bytes: new Uint8Array(size), write_count: 0 }); }
    write(buffer, offset, data, dataOffset = 0, size) { const state = this.states.get(buffer); if (!state)
        throw Error('uniform write has no observed buffer creation'); const element = data.BYTES_PER_ELEMENT ?? 1, source = byteView(data), start = dataOffset * element, length = size === undefined ? source.length - start : size * element; if (!Number.isSafeInteger(offset) || offset < 0 || offset % 4 || !Number.isSafeInteger(start) || start < 0 || !Number.isSafeInteger(length) || length < 0 || length % 4 || start + length > source.length || offset + length > state.size)
        throw Error('uniform write bounds/alignment'); if (length) {
        state.bytes.set(source.subarray(start, start + length), offset);
        state.write_count++;
    } }
    snapshot(buffer, cpu) { const state = this.states.get(buffer); if (!state)
        throw Error('active uniform buffer has no observed creation'); if (buffer.size !== state.size)
        throw Error('active uniform GPU size changed'); const source = byteView(cpu); if (source.length > state.size)
        throw Error('active uniform CPU/GPU size mismatch'); for (let i = 0; i < state.size; i++)
        if (state.bytes[i] !== (i < source.length ? source[i] : 0))
            throw Error('active uniform bytes lack required matching writes'); if (!state.write_count && source.some(x => x !== 0))
        throw Error('nonzero active uniform has no observed write'); return { id: state.id, size: state.size, cpu_bytes: source.length, write_count: state.write_count, initialization: 'observed_real_gpu_buffer_creation_webgpu_zero_initialized', status: state.write_count ? 'observed_merged_uploads_and_zero_initialization' : 'observed_creation_zero_initialized_no_write', bytes: Array.from(state.bytes) }; }
}
// Called at the actual backend.draw boundary after binding/node updates. Builder
// caches can be shared across meshes, so an old builder callback is not a draw.
export function snapshotActiveDraw(renderObject, expected, backend, uploads, id, serialize, knownGroup = () => false) {
    if (renderObject.object !== expected.mesh || renderObject.material !== expected.material || renderObject.camera !== expected.camera || renderObject.context?.renderTarget !== expected.target)
        throw Error('active draw identity/camera/target mismatch');
    if (backend.get(renderObject.pipeline).error === true || renderObject.getDrawParameters() === null)
        throw Error('active source draw was skipped');
    const groups = renderObject.getBindings();
    if (!Array.isArray(groups) || !groups.length)
        throw Error('active source draw has no bindings');
    const writes = new Map, uniforms = [], bindingGroups = [];
    for (let groupIndex = 0; groupIndex < groups.length; groupIndex++) {
        const group = groups[groupIndex], gpuGroup = backend.get(group).group;
        if (!gpuGroup || !knownGroup(gpuGroup))
            throw Error('active bind group missing observed actual GPU group');
        const activeGroup = { index: groupIndex, name: group.name, gpu_bind_group_id: id(gpuGroup), binding_entries: [] };
        bindingGroups.push(activeGroup);
        for (let bindingIndex = 0; bindingIndex < group.bindings.length; bindingIndex++) {
            const binding = group.bindings[bindingIndex];
            if (!binding.isUniformBuffer) {
                if (binding.isSampledTexture) {
                    const texture = backend.get(binding.texture).texture;
                    if (!texture)
                        throw Error('active sampled texture missing actual GPU texture');
                    activeGroup.binding_entries.push({ binding: bindingIndex, name: binding.name, visibility: binding.visibility, kind: 'sampled_texture', gpu_texture_id: id(texture), value: serialize(binding.texture) });
                }
                else if (binding.isSampler) {
                    const sampler = backend.get(binding).sampler;
                    if (!sampler)
                        throw Error('active sampler missing actual GPU sampler');
                    activeGroup.binding_entries.push({ binding: bindingIndex, name: binding.name, visibility: binding.visibility, kind: 'sampler', gpu_sampler_id: id(sampler), value: serialize(binding.texture) });
                }
                else
                    throw Error('unknown active binding representation');
                continue;
            }
            const gpu = backend.get(binding).buffer;
            if (!gpu)
                throw Error('active uniform binding missing GPU buffer');
            const packed = uploads.snapshot(gpu, binding.buffer);
            activeGroup.binding_entries.push({ binding: bindingIndex, name: binding.name, visibility: binding.visibility, kind: 'uniform_buffer', buffer_id: packed.id });
            let current = writes.get(packed.id);
            if (current && current.gpu !== gpu)
                throw Error('active uniform buffer id collision');
            if (!current) {
                current = { gpu, record: { ...packed, bindings: [] } };
                writes.set(packed.id, current);
            }
            current.record.bindings.push({ group: groupIndex, binding: bindingIndex, name: binding.name, visibility: binding.visibility });
            const seen = new Set;
            if (binding.uniforms) {
                for (const u of binding.uniforms) {
                    if (seen.has(u.name))
                        throw Error('duplicate active uniform declaration');
                    seen.add(u.name);
                    const offset = u.offset * 4, length = u.itemSize * 4;
                    if (!Number.isInteger(offset) || !Number.isInteger(length) || offset < 0 || length < 1 || offset + length > packed.size)
                        throw Error('active uniform field outside bound bytes');
                    uniforms.push({ group: groupIndex, binding: bindingIndex, buffer_id: packed.id, name: u.name, type: u.getType(), visibility: binding.visibility, gpu_byte_offset: offset, gpu_byte_length: length, value: serialize(u.getValue()) });
                }
            }
            else if (binding.isNodeUniformBuffer) {
                uniforms.push({ group: groupIndex, binding: bindingIndex, buffer_id: packed.id, name: binding.nodeUniform.name ?? binding.name, type: binding.nodeUniform.bufferType ?? binding.nodeUniform.nodeType, visibility: binding.visibility, gpu_byte_offset: 0, gpu_byte_length: packed.cpu_bytes, value: serialize(binding.nodeUniform.value) });
            }
            else
                throw Error('unknown active uniform binding representation');
        }
    }
    if (!writes.size || !uniforms.length)
        throw Error('active source draw lacks uniform metadata');
    const state = renderObject.getNodeBuilderState();
    return { shaders: { vertexShader: state.vertexShader, fragmentShader: state.fragmentShader }, uniforms, binding_groups: bindingGroups, uniform_buffer_writes: [...writes.values()].map(x => x.record) };
}
export function requireRepeatedUniformBytes(a, b) { const key = x => x.uniform_buffer_writes.map(w => ({ id: w.id, size: w.size, bytes: w.bytes })); if (JSON.stringify(key(a)) !== JSON.stringify(key(b)))
    throw Error('source repeated active uniform bytes changed'); }
