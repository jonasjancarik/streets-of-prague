// Fast checks for the inputs used by native tests and live street scenes.
// node scripts/rust-test-assets.mjs --fixtures traffic,parking --record docs/evidence/inputs.json
// node scripts/rust-test-assets.mjs --expect docs/evidence/inputs.json
import { createHash } from 'node:crypto';
import { closeSync, existsSync, mkdirSync, openSync, readFileSync, readSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { isDeepStrictEqual, parseArgs } from 'node:util';

const root = resolve(import.meta.dirname, '..');
const json = path => JSON.parse(readFileSync(path, 'utf8'));

export function fileHash(path) {
  const stat = statSync(path);
  if (!stat.isFile() || !stat.size) throw Error(`Missing or empty file: ${path}`);
  const hash = createHash('sha256'), buffer = Buffer.allocUnsafe(Math.min(stat.size, 1024 * 1024));
  const fd = openSync(path, 'r');
  try {
    let n;
    while ((n = readSync(fd, buffer)) > 0) hash.update(buffer.subarray(0, n));
    return hash.digest('hex');
  } finally { closeSync(fd); }
}

export function mapStamp(data, area, files = []) {
  const index = join(data, 'index.json'), map = json(index);
  if (map.area !== area || map.format !== 2 || !map.tiles?.length || !map.built)
    throw Error(`${index}: expected ${area} format 2 with tiles, got ${map.area} format ${map.format}`);
  return { area, built: map.built, pipeline: map.pipeline ?? null, index: fileHash(index),
    files: Object.fromEntries(files.map(name => [name, fileHash(join(data, name))])) };
}

// Mirrors sop_world::models::traffic::CLASSES. Cached street play uses a bank
// instead, so an older cars.glb must only block tests that decode that file.
export function trafficStamp(assets) {
  const path = join(assets, 'cars.glb'), data = readFileSync(path);
  if (data.length < 20 || data.toString('ascii', 0, 4) !== 'glTF' || data.readUInt32LE(4) !== 2 ||
      data.readUInt32LE(8) !== data.length || data.toString('ascii', 16, 20) !== 'JSON')
    throw Error(`Invalid GLB: ${path}`);
  const gltf = JSON.parse(data.toString('utf8', 20, 20 + data.readUInt32LE(12)));
  const nodes = new Set(gltf.nodes.map(n => n.name));
  const missing = 'hatch sedan suv van coupe estate taxi pickup mini mpv smallvan classic'.split(' ').filter(k => !nodes.has(k));
  if (missing.length) throw Error(`${path}: missing traffic bodies ${missing.join(', ')}. Check SOP_NATIVE_PUBLIC_ROOT.`);
  return { cars: fileHash(path) };
}

export function sceneStamp({ data, assets, bank }, { life, trams, river, departures }) {
  if (!statSync(assets).isDirectory()) throw Error(`Expected public folder: ${assets}`);
  const map = mapStamp(data, 'praha', life ? ['buses.json'] : []);
  const files = [];
  if (life) files.push('bus-service-v1.bin', 'near-traffic-v1.bin');
  if (trams) files.push('tram-services-v2.bin');
  if (river) files.push('river-boats-v1.bin', 'ferry-service-v1.bin', 'funicular-v1.bin');
  const manifest = join(bank, 'banks-verified.json');
  const verified = files.length && existsSync(manifest) ? json(manifest) : {};
  const models = {};
  // Keep the source files in the provenance even when the game uses a bank.
  for (const name of ['cars.glb', 'car-drivers.glb']) {
    const path = join(assets, name);
    if (existsSync(path)) models[name] = fileHash(path);
  }
  for (const name of files) {
    models[name] = fileHash(join(bank, name));
    if (verified.entries?.[name] && verified.entries[name] !== models[name])
      throw Error(`${name} does not match ${manifest}`);
  }
  if (life && verified.buses && verified.buses !== map.files['buses.json'])
    throw Error(`Bus data in ${data} does not match ${manifest}`);
  if (life) models.timetable = fileHash(join(departures, 'bus-timetable-0.json'));
  return { map, models };
}

export function checkFixtures(names, env = process.env, checkout = root) {
  const local = join(checkout, 'public'), assets = env.SOP_NATIVE_PUBLIC || local;
  const paths = {
    traffic: env.SOP_NATIVE_PUBLIC_ROOT || local,
    parking: join(assets, 'data/praha_now'),
    ujezd: env.SOP_TEST_UJEZD_DATA || join(local, 'data/ujezd_now'),
    bridge: env.SOP_SOURCE_DATA || join(local, 'data/ujezd_now'),
    survey: env.SOP_SURVEY_DATA,
    tram: join(local, 'data/praha_now'),
  };
  const result = {};
  for (const name of names) {
    if (!Object.hasOwn(paths, name)) throw Error(`Unknown fixture "${name}". Choose ${Object.keys(paths).join(', ')}`);
    if (!paths[name]) throw Error('Set SOP_SURVEY_DATA to the assembled Prague survey');
    // Cargo runs binary unit tests from the package directory.
    const path = resolve(checkout, 'rust/crates/sop-native', paths[name]);
    const stamp = name === 'traffic' ? trafficStamp(path)
      : name === 'ujezd' ? mapStamp(path, 'ujezd', ['tiles/1_1.json'])
      : name === 'bridge' ? mapStamp(path, 'ujezd', ['tiles/2_2.json'])
      : name === 'parking' ? mapStamp(path, 'praha', ['buses.json', 'tiles/50_58.json'])
      : name === 'survey' ? mapStamp(path, 'praha', ['tiles/60_62.json', 'tiles/60_63.json'])
      : mapStamp(path, 'praha');
    result[name] = { path, stamp };
  }
  return result;
}

export function verifyFixtures({ fixtures, expect, record }, env = process.env, checkout = root) {
  const previous = expect === undefined ? undefined : json(expect);
  if (expect !== undefined && (!previous || typeof previous !== 'object' || Array.isArray(previous)))
    throw Error(`Invalid fixture record: ${expect}`);
  const names = fixtures === undefined ? (previous ? Object.keys(previous) : ['ujezd','parking','traffic']) : fixtures.split(',');
  if (!names.length || (previous && Object.keys(previous).some(k => !names.includes(k)))) throw Error('Incomplete fixture selection');
  const result = checkFixtures(names, env, checkout);
  for (const [name, { path, stamp }] of Object.entries(result)) {
    if (previous && !isDeepStrictEqual(previous[name]?.stamp, stamp))
      throw Error(`${name} at ${path} differs from ${expect}. Check the data edition and fixture overrides.`);
    console.log(`${name} ${stamp.built ?? 'GLB'} ${(stamp.index ?? stamp.cars).slice(0, 12)} ${path}`);
  }
  if (record) {
    mkdirSync(dirname(record), { recursive: true });
    writeFileSync(record, JSON.stringify(result, null, 2), { flag: 'wx' });
  }
  return result;
}

// For simple filters, check inputs of known consumers before compiling.
// Leave complicated libtest selections (--skip, --list, etc.) to explicit checks.
export function inferFixtures(filters) {
  if (!filters.length || filters.some(f => f.startsWith('-'))) return;
  const matches = test => filters.some(f => test.includes(f));
  const names = [];
  if (matches('native_vehicle_lights::tests::actual_census_inputs_keep_source_shade_pool_limits_and_paid_ownership') ||
      matches('native_vehicle_lights::tests::source_broken_sides_braking_and_real_mount_projection') ||
      matches('native_vehicle_lights::tests::source_parked_day_and_fitted_markers_have_distinct_rules')) names.push('traffic');
  if (matches('native_parking_job::worker_invoice_tests::local_parking_matches_ordered_async_bytes_and_limits')) names.push('parking');
  if (matches('native_tram_environment::tests::logical_parked_tram_blocker_uses_current_full_id_owner_and_rejects_stale_or_duplicate_dtos')) names.push('tram');
  if (matches('native_physics::canonical::bridge_opening::tests::actual_legii_parapet_keeps_full_geometry_underdeck_boundaries_and_same_scene_drive')) names.push('bridge');
  return names.join(',') || undefined;
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const { values } = parseArgs({ options: { fixtures: { type: 'string' }, record: { type: 'string' }, expect: { type: 'string' } } });
  verifyFixtures(values);
}
