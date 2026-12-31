import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import test from 'node:test';
import {adaptiveMemory, checkCityResidency} from './rust-rapier-r2-local.mjs';
import {selfTest as sceneBudgetTest} from './rust-physics-scene-budget.mjs';

// The native unit test compares these snapshots to its serialized plans.
const fixture = new URL('../rust/tests/fixtures/city-memory.json', import.meta.url);
const {plans, cpu_world_limit, render_world_limit} = JSON.parse(readFileSync(fixture, 'utf8'));
const admission = plan => ({
  source_gpu_profile: 'native_full_city_adaptive_v1', memory_plan: plan,
  limit_bytes: plan.cpu, source_gpu_profile_bytes: plan.gpu, cpu_world_limit, render_world_limit,
});

for (const [name, plan] of Object.entries(plans)) {
  test('replay native city memory for ' + name, () => {
    assert.deepEqual(adaptiveMemory(admission(plan)), {cpu: plan.cpu, gpu: plan.gpu});
    // Both copies of an incorrect result agree. Only replay can catch it.
    for (const key of ['cpu', 'gpu']) for (const delta of [1, -1]) {
      assert.throws(() => adaptiveMemory(admission({...plan, [key]: plan[key] + delta})));
    }
  });
}

test('commit, pressure and host caps must explain the reported ceilings', () => {
  for (const [name, change] of [
    ['tight', {windows_commit_bytes: null}], ['shared', {windows_commit_bytes: null}],
    ['mac', {mac_normal_pressure: false}], ['capped', {caps_mib: [8192, 8192]}],
    ['windows', {version: 4}], ['windows', {caps_mib: [0, null]}],
    ['windows', {caps_mib: [null, 2 ** 44]}], ['shared_capped', {caps_mib: [null, null]}],
  ]) {
    const plan = structuredClone(plans[name]);
    Object.assign(plan.policy, change);
    assert.throws(() => adaptiveMemory(admission(plan)));
  }
});

test('64-bit plans can exceed 8 GiB and support large explicit limits', () => {
  const {workstation, missing_gpu, shared_busy} = plans;
  assert.equal(workstation.cpu, 96 * 1024 ** 3);
  assert(workstation.gpu > 8 * 1024 ** 3);
  assert(missing_gpu.cpu > 8 * 1024 ** 3);
  for (const plan of [workstation, shared_busy]) {
    assert.throws(() => adaptiveMemory(admission({...plan, charged: [-1, 0]})));
    assert.throws(() => adaptiveMemory(admission({...plan, charged: undefined})));
    assert.throws(() => adaptiveMemory(admission({...plan, max_mib: 8192})));
  }
});

test('fallback and 32-bit ceilings still apply when the requested budget is larger', () => {
  const mib = 1024 ** 2;
  const fallback = {...plans.windows, ram: null, local: null, shared: true,
    policy: {...plans.windows.policy, windows_commit_bytes: null}, cpu: 2048 * mib, gpu: 1280 * mib};
  adaptiveMemory(admission(fallback));
  assert.throws(() => adaptiveMemory(admission({...fallback, gpu: 1281 * mib})));
  const narrow = {...plans.windows, max_mib: 2048, cpu: 2048 * mib, gpu: 2048 * mib,
    policy: {...plans.windows.policy, caps_mib: [2048, 2048]}};
  adaptiveMemory(admission(narrow));
  assert.throws(() => adaptiveMemory(admission({...narrow, cpu: 2049 * mib})));
});

test('a required page can borrow from RAM without raising optional retention', () => {
  const turn = plans.missing_gpu_turn, start = plans.missing_gpu;
  assert.equal(turn.cpu + turn.gpu, start.cpu + start.gpu);
  assert.equal(turn.gpu - start.gpu, 14 * 1024 ** 2);
  const flags = {cpu: false, gpu: true};
  const policy = {
    demand: {choice: 'auto', limit_gib: 0}, pending: null,
    targets: [turn.cpu, start.gpu], pressure: true, pressure_by_resource: flags,
    resize_wait: {cpu: false, gpu: false},
  };
  const entry = {...admission(turn), memory_policy: policy};
  adaptiveMemory(entry);
  assert.throws(() => adaptiveMemory({...entry, memory_policy: {...policy, targets: [turn.cpu, turn.gpu]}}));
  for (const change of [{gpu_request_bytes: undefined}, {gpu_request_bytes: 0}, {caps_mib: [null, 1280]}]) {
    assert.throws(() => adaptiveMemory(admission({...turn, policy: {...turn.policy, ...change}})));
  }
  const measured = plans.windows;
  assert.throws(() => adaptiveMemory(admission({
    ...measured, policy: {...measured.policy, gpu_request_bytes: 1},
  })));
});

test('a pending CPU shrink validates its own sample and leaves the GPU independent', () => {
  const active = {...plans.windows, gpu: plans.tight.gpu,
    policy: {...plans.windows.policy, caps_mib: [null, null]}};
  const state = {
    demand: {choice: 'high', limit_gib: 0},
    pending: plans.tight, pressure: true, pressure_by_resource: {cpu: true, gpu: false},
    resize_wait: {cpu: true, gpu: false}, targets: [plans.tight.cpu, active.gpu],
  };
  const replay = change => adaptiveMemory({...admission(active), memory_policy: {...state, ...change}});
  replay({});
  replay({demand: {choice: 'custom', limit_gib: 2}, targets: [2 * 1024 ** 3, 2 * 1024 ** 3]});
  for (const change of [
    {pending: null}, {pressure: false}, {pressure_by_resource: {cpu: false, gpu: true}},
    {targets: [active.cpu, active.gpu]}, {pending: {...plans.tight, cpu: 1}},
    {pending: plans.capped, targets: [plans.capped.cpu, plans.capped.gpu]},
  ]) assert.throws(() => replay(change));
});

test('a zero GPU target can wait on real owners without spending shared RAM twice', () => {
  const mib = 1024 ** 2;
  for (const active of [plans.shared, plans.windows]) {
    const pending = {...active, local: {...active.local, budget: 128 * mib},
      cpu: active.shared ? 4096 * mib : active.cpu, gpu: 0};
    const state = {
      demand: {choice: 'auto', limit_gib: 0}, pending, pressure: true,
      pressure_by_resource: {cpu: false, gpu: true}, resize_wait: {cpu: false, gpu: true},
      targets: [active.cpu, 0],
    };
    const replay = change => adaptiveMemory({...admission(active), memory_policy: {...state, ...change}});
    replay({});
    assert.throws(() => replay({targets: [active.cpu, active.gpu]}));
    assert.throws(() => replay({pending: {...pending, gpu: mib}}));
    if (active.shared) assert.throws(() => replay({targets: [pending.cpu, 0]}));
    assert.throws(() => adaptiveMemory(admission(pending)));
  }
});

test('CPU-only support may exceed the image count within its own byte and slot limits', () => {
  const {cpu, gpu} = plans.windows;
  const a = {...admission(plans.windows), gpu_limit_bytes: gpu - 100, charged_now: [cpu, gpu]};
  const c = {wanted: 81, coarse_ready: 49, pending_jobs: 2,
    cpu_bytes: cpu, gpu_bytes: gpu - 100, external_gpu_bytes: 90};
  checkCityResidency(c, a);
  for (const over of [{wanted: 82}, {coarse_ready: 50}, {pending_jobs: 3},
    {cpu_bytes: cpu + 1}, {gpu_bytes: gpu - 99}, {external_gpu_bytes: 101}]) {
    assert.throws(() => checkCityResidency({...c, ...over}, a));
  }
  for (const invalid of [{cpu_world_limit: 82}, {render_world_limit: 81},
    {charged_now: [cpu + 1, gpu]}, {charged_now: [cpu, gpu + 1]}]) {
    assert.throws(() => checkCityResidency(c, {...a, ...invalid}));
  }
  const older = {...a, memory_plan: {}, cpu_world_limit: 65};
  checkCityResidency({...c, wanted: 65}, older);
  assert.throws(() => checkCityResidency({...c, wanted: 66}, older));
  assert.throws(() => checkCityResidency(c, {...a, source_gpu_profile: 'native_1024mib'}));
});

test('historical scene limits and supplemental shape reservations', sceneBudgetTest);
