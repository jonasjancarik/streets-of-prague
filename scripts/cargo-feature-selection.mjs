// Standalone helper for the public `cargo metadata` JSON format (version 1).
// Two pure functions only: no I/O, no Cargo invocation, no network.
// Package and feature names are deliberately limited to bounded ASCII
// identifiers. This is stricter than Cargo itself.

const NAME_RE = /^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$/;
const VERSION_RE = /^[0-9A-Za-z.+-]{1,64}$/;
const FEATURES_PREFIX = '--features=';
const MAX_ARGS = 3;
const MAX_EXPLICIT_FEATURES = 16;
const MAX_ARG_LENGTH = FEATURES_PREFIX.length + MAX_EXPLICIT_FEATURES * 65;
const MAX_PACKAGES = 2048;
const MAX_NODES = 2048;
const MAX_MEMBERS = 256;
const MAX_FEATURES = 256;

function fail(message) {
  throw new Error(`feature-selection: ${message}`);
}

function show(value) {
  if (typeof value !== 'string') return `<${value === null ? 'null' : typeof value}>`;
  return JSON.stringify(value.length > 70 ? `${value.slice(0, 70)}...` : value);
}

function checkName(value, what) {
  if (typeof value !== 'string' || !NAME_RE.test(value)) fail(`invalid ${what} ${show(value)}`);
  return value;
}

function requireObject(value, what) {
  if (value === null || typeof value !== 'object' || Array.isArray(value)) fail(`${what} must be an object`);
  return value;
}

function requireArray(value, what, max) {
  if (!Array.isArray(value)) fail(`${what} must be an array`);
  if (value.length > max) fail(`${what} exceeds ${max} entries`);
  return value;
}

// Validates a list of names, rejects duplicates, returns a sorted copy.
function uniqueNames(list, what, max) {
  requireArray(list, `${what} list`, max);
  const seen = new Set();
  for (const name of list) {
    checkName(name, what);
    if (seen.has(name)) fail(`duplicate ${what} ${show(name)}`);
    seen.add(name);
  }
  return [...seen].sort();
}

function makeSelection(rootPackage, features, noDefaultFeatures, allFeatures) {
  if (allFeatures && features.length > 0) fail('--all-features cannot be combined with an explicit feature list');
  const cargoArgs = [];
  if (features.length > 0) cargoArgs.push('--features', features.map((f) => `${rootPackage}/${f}`).join(','));
  if (noDefaultFeatures) cargoArgs.push('--no-default-features');
  if (allFeatures) cargoArgs.push('--all-features');
  return { package: rootPackage, features, noDefaultFeatures, allFeatures, cargoArgs };
}

export function parseFeatureSelection(args, rootPackage) {
  checkName(rootPackage, 'root package name');
  requireArray(args, 'args', MAX_ARGS);
  let features = null;
  let noDefaultFeatures = false;
  let allFeatures = false;
  for (const arg of args) {
    if (typeof arg !== 'string') fail(`argument must be a string, got ${show(arg)}`);
    if (arg.length > MAX_ARG_LENGTH) fail('argument too long');
    if (arg === '--no-default-features') {
      if (noDefaultFeatures) fail('duplicate --no-default-features');
      noDefaultFeatures = true;
    } else if (arg === '--all-features') {
      if (allFeatures) fail('duplicate --all-features');
      allFeatures = true;
    } else if (arg.startsWith(FEATURES_PREFIX)) {
      if (features !== null) fail('duplicate --features');
      const value = arg.slice(FEATURES_PREFIX.length);
      if (value === '') fail('empty --features list');
      features = uniqueNames(value.split(','), 'feature name', MAX_EXPLICIT_FEATURES);
    } else {
      fail(`unsupported argument ${show(arg)}; only --features=A[,B], --no-default-features and --all-features are accepted`);
    }
  }
  return makeSelection(rootPackage, features ?? [], noDefaultFeatures, allFeatures);
}

function normalizeSelection(selection, rootPackage) {
  requireObject(selection, 'selection');
  if (selection.package !== undefined && selection.package !== rootPackage) {
    fail(`selection package ${show(selection.package)} does not match ${show(rootPackage)}`);
  }
  if (typeof selection.noDefaultFeatures !== 'boolean' || typeof selection.allFeatures !== 'boolean') {
    fail('selection flags must be booleans');
  }
  const features = uniqueNames(selection.features, 'selection feature', MAX_EXPLICIT_FEATURES);
  return makeSelection(rootPackage, features, selection.noDefaultFeatures, selection.allFeatures);
}

export function confirmFeatureSelection(metadata, rootPackage, selection) {
  checkName(rootPackage, 'root package name');
  const sel = normalizeSelection(selection, rootPackage);
  requireObject(metadata, 'metadata');
  if (metadata.version !== undefined && metadata.version !== 1) fail('unsupported metadata format version');
  const packages = requireArray(metadata.packages, 'metadata.packages', MAX_PACKAGES);
  const members = requireArray(metadata.workspace_members, 'metadata.workspace_members', MAX_MEMBERS);
  const resolve = requireObject(metadata.resolve, 'metadata.resolve (null when produced with --no-deps)');
  const nodes = requireArray(resolve.nodes, 'metadata.resolve.nodes', MAX_NODES);

  const memberIds = new Set();
  for (const id of members) {
    if (typeof id !== 'string' || id === '') fail('workspace member id must be a non-empty string');
    if (memberIds.has(id)) fail(`duplicate workspace member id ${show(id)}`);
    memberIds.add(id);
  }

  const packageIds = new Set();
  const roots = [];
  for (const pkg of packages) {
    requireObject(pkg, 'package entry');
    if (typeof pkg.id !== 'string' || pkg.id === '') fail('package id must be a non-empty string');
    if (typeof pkg.name !== 'string') fail(`package ${show(pkg.id)} has no string name`);
    if (packageIds.has(pkg.id)) fail(`duplicate package id ${show(pkg.id)}`);
    packageIds.add(pkg.id);
    if (pkg.name === rootPackage && memberIds.has(pkg.id)) roots.push(pkg);
  }
  if (roots.length === 0) fail(`no workspace member named ${show(rootPackage)}`);
  if (roots.length > 1) fail(`multiple workspace members named ${show(rootPackage)}`);
  const root = roots[0];

  const declaredMap = requireObject(root.features, `features of ${show(rootPackage)}`);
  const declaredNames = Object.keys(declaredMap);
  if (declaredNames.length > MAX_FEATURES) fail(`declared features exceed ${MAX_FEATURES}`);
  for (const name of declaredNames) {
    checkName(name, 'declared feature');
    const items = requireArray(declaredMap[name], `definition of feature ${show(name)}`, MAX_FEATURES);
    if (items.some((item) => typeof item !== 'string')) fail(`definition of feature ${show(name)} must contain strings`);
  }
  const declared = new Set(declaredNames);

  const nodeIds = new Set();
  let rootNode = null;
  for (const node of nodes) {
    requireObject(node, 'resolve node');
    if (typeof node.id !== 'string' || node.id === '') fail('resolve node id must be a non-empty string');
    if (nodeIds.has(node.id)) fail(`duplicate resolve node id ${show(node.id)}`);
    nodeIds.add(node.id);
    if (node.id === root.id) rootNode = node;
  }
  if (rootNode === null) fail(`no resolve node for ${show(rootPackage)}`);

  const activated = uniqueNames(rootNode.features, 'activated feature', MAX_FEATURES);
  const active = new Set(activated);
  for (const name of activated) {
    if (!declared.has(name)) fail(`activated feature ${show(name)} is not declared by ${show(rootPackage)}; metadata is inconsistent`);
  }
  for (const name of sel.features) {
    if (!declared.has(name)) fail(`requested feature ${show(name)} is not declared by ${show(rootPackage)}`);
    if (!active.has(name)) fail(`requested feature ${show(name)} is not activated in the resolve graph; metadata is stale or used a different selection`);
  }
  if (sel.allFeatures) {
    for (const name of declaredNames) {
      if (!active.has(name)) fail(`--all-features selected but declared feature ${show(name)} is not activated`);
    }
  }
  // Default features stay on unless --no-default-features, so 'default' must be active when declared.
  if (!sel.noDefaultFeatures && declared.has('default') && !active.has('default')) {
    fail(`default features expected but feature 'default' is not activated for ${show(rootPackage)}`);
  }
  // Deliberately no check that 'default' is absent under --no-default-features:
  // feature unification across the workspace can still enable it.

  const pkg = { name: rootPackage };
  if (root.version !== undefined) {
    if (typeof root.version !== 'string' || !VERSION_RE.test(root.version)) fail('malformed root package version');
    pkg.version = root.version;
  }
  return { package: pkg, selection: sel, activatedFeatures: activated };
}
