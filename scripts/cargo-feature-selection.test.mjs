import test from 'node:test';
import assert from 'node:assert/strict';
import { parseFeatureSelection, confirmFeatureSelection } from './cargo-feature-selection.mjs';

const ROOT = 'demo-host';
const ROOT_ID = 'demo-host 0.1.0 (synthetic)';
const DECLARED = { default: ['extra-a'], 'extra-a': [], 'extra-b': [] };

const rootPkg = (id = ROOT_ID) => ({
  id, name: ROOT, version: '0.1.0', features: DECLARED,
  manifest_path: '/synthetic/demo-host/Cargo.toml', source: null,
});

function meta({ activated = ['default', 'extra-a'], members = [ROOT_ID], packages, nodes } = {}) {
  return {
    version: 1,
    packages: packages ?? [rootPkg()],
    workspace_members: members,
    resolve: { root: ROOT_ID, nodes: nodes ?? [{ id: ROOT_ID, features: activated, deps: [] }] },
  };
}

const parse = (args) => parseFeatureSelection(args, ROOT);
const confirm = (metadata, selection) => confirmFeatureSelection(metadata, ROOT, selection);

test('default empty selection yields no cargo args', () => {
  assert.deepEqual(parse([]), {
    package: ROOT, features: [], noDefaultFeatures: false, allFeatures: false, cargoArgs: [],
  });
});

test('explicit features are sorted and namespaced to the root package', () => {
  const sel = parse(['--features=extra-b,extra-a']);
  assert.deepEqual(sel.features, ['extra-a', 'extra-b']);
  assert.deepEqual(sel.cargoArgs, ['--features', 'demo-host/extra-a,demo-host/extra-b']);
  assert.deepEqual(parse(['--no-default-features', '--features=extra-a']).cargoArgs,
    ['--features', 'demo-host/extra-a', '--no-default-features']);
  assert.deepEqual(parse(['--all-features', '--no-default-features']).cargoArgs,
    ['--no-default-features', '--all-features']);
});

test('rejects malformed, duplicate and unsupported selections', () => {
  const bad = [
    'extra-a', null, [1], ['--features'], ['--features', 'extra-a'], ['--features='],
    ['--features=extra-a,'], ['--features=,extra-a'], ['--features=extra-a,extra-a'],
    ['--features=dep:extra-a'], ['--features=demo-host/extra-a'], ['--features=extra a'],
    ['--features=*'], ['--features=extra-a;x'], ['--features=_extra'], ['--features=' + 'a'.repeat(65)],
    ['--features=' + Array.from({ length: 17 }, (_, i) => 'f' + i).join(',')],
    ['--features=extra-a', '--features=extra-b'], ['--all-features', '--features=extra-a'],
    ['--all-features', '--all-features'], ['--no-default-features', '--no-default-features'],
    ['--bogus'], ['--features=extra-a', '--no-default-features', '--all-features', '--bogus'],
  ];
  for (const args of bad) {
    assert.throws(() => parse(args), /feature-selection:/, String(args));
  }
  for (const root of ['demo host', '../demo-host', 'demo-host;x', '', undefined]) {
    assert.throws(() => parseFeatureSelection([], root), /invalid root package name/);
  }
});

test('confirms default and explicit selections without leaking source or paths', () => {
  const result = confirm(meta(), parse([]));
  assert.deepEqual(result, {
    package: { name: ROOT, version: '0.1.0' },
    selection: parse([]),
    activatedFeatures: ['default', 'extra-a'],
  });
  assert.doesNotMatch(JSON.stringify(result), /manifest_path|Cargo.toml|synthetic/);
  const explicit = confirm(meta({ activated: ['extra-b', 'default', 'extra-a'] }), parse(['--features=extra-b']));
  assert.deepEqual(explicit.activatedFeatures, ['default', 'extra-a', 'extra-b']);
});

test('rejects missing or ambiguous root package and resolve node', () => {
  const sel = parse([]);
  assert.throws(() => confirm(meta({ members: [] }), sel), /no workspace member named/);
  assert.throws(() => confirm(meta({ members: ['other-id'] }), sel), /no workspace member named/);
  const twoId = 'demo-host 0.2.0 (synthetic)';
  assert.throws(() => confirm(meta({ packages: [rootPkg(), rootPkg(twoId)], members: [ROOT_ID, twoId] }), sel),
    /multiple workspace members/);
  assert.throws(() => confirm(meta({ nodes: [] }), sel), /no resolve node/);
  const node = { id: ROOT_ID, features: ['default', 'extra-a'] };
  assert.throws(() => confirm(meta({ nodes: [node, node] }), sel), /duplicate resolve node id/);
  assert.throws(() => confirm({ ...meta(), resolve: null }, sel), /metadata.resolve/);
  assert.throws(() => confirm({ ...meta(), packages: undefined }, sel), /metadata.packages/);
  const many = Array.from({ length: 2049 }, (_, i) => rootPkg('demo-host ' + i));
  assert.throws(() => confirm(meta({ packages: many }), sel), /exceeds 2048/);
});

test('rejects stale activation, unknown or malformed features and tampered selections', () => {
  assert.throws(() => confirm(meta(), parse(['--features=extra-b'])), /not activated in the resolve graph/);
  assert.throws(() => confirm(meta(), parse(['--features=extra-c'])), /not declared/);
  assert.throws(() => confirm(meta({ activated: ['dep:extra-a'] }), parse([])), /invalid activated feature/);
  assert.throws(() => confirm(meta({ activated: ['extra-a', 'extra-a'] }), parse([])), /duplicate activated feature/);
  assert.throws(() => confirm(meta({ activated: ['extra-a'] }), parse([])), /'default' is not activated/);
  assert.throws(() => confirm(meta(), { ...parse([]), package: 'other-host' }), /does not match/);
  assert.throws(() => confirm(meta(), { features: ['extra-a', 'extra-a'], noDefaultFeatures: false, allFeatures: false }), /duplicate/);
  assert.throws(() => confirm(meta(), { features: ['extra-a'], noDefaultFeatures: false, allFeatures: true }), /all-features/);
});

test('all-features requires every declared root feature to be activated', () => {
  const sel = parse(['--all-features']);
  assert.throws(() => confirm(meta({ activated: ['default', 'extra-a'] }), sel), /declared feature .extra-b. is not activated/);
  const ok = confirm(meta({ activated: ['default', 'extra-a', 'extra-b'] }), sel);
  assert.deepEqual(ok.activatedFeatures, ['default', 'extra-a', 'extra-b']);
});

test('no-default-features does not assume default is absent (workspace unification)', () => {
  const sel = parse(['--no-default-features', '--features=extra-b']);
  const unified = confirm(meta({ activated: ['default', 'extra-a', 'extra-b'] }), sel);
  assert.deepEqual(unified.activatedFeatures, ['default', 'extra-a', 'extra-b']);
  assert.equal(unified.selection.noDefaultFeatures, true);
  assert.deepEqual(confirm(meta({ activated: ['extra-b'] }), sel).activatedFeatures, ['extra-b']);
});

