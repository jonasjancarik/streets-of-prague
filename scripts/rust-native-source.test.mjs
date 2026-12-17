// Static identity and catalogue invariants only. No package or Git checkout needed.
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {safeRelative} from './rust-package-windows.mjs';
import {sourcePair, sourceRows, sourceRoots} from './rust-native-source.mjs';

test('a project source companion must match clean embedded and checkout identities', () => {
  const identity = {format:'sop-native-build/1', product:'Streets of Prague Native', native:'0.3.0',
    game:'v1-456-g1234567', commit:'a'.repeat(40), dirty:false};
  const pkg = {ok:true, binarySha256:'c'.repeat(64), binaryBuildIdentity:identity};
  const source = {native:identity.native, describe:identity.game, commit:identity.commit, dirty:false};
  assert.deepEqual(sourcePair(pkg,source),identity);
  for (const change of [{dirty:true},{describe:'other'},{commit:'b'.repeat(40)},{native:'0.4.0'}])
    assert.throws(() => sourcePair(pkg,{...source,...change}),/clean checkout/);
  assert.throws(() => sourcePair({...pkg,binaryBuildIdentity:{...identity,dirty:true}},source));
  assert.throws(() => sourcePair({...pkg,ok:false},source));
});

test('Git source catalogue preserves executable mode and refuses aliases and oversized blobs', () => {
  const names = sourceRoots.map(r => ['rust','src','scripts','pipeline','assets','public','licences','scenarios','worker'].includes(r) ? r+'/file' : r);
  names.push('rust/Cargo.lock','rust/Cargo.toml','rust/crates/sop-native/build.rs',
    'rust/rust-toolchain.toml','rust/vendor/naga/Cargo.toml','scripts/rust.ps1');
  const row = (name,mode='100644',bytes=12) => mode+' blob '+'a'.repeat(40)+'  '+bytes+'\t'+name+'\0';
  const base = names.map(name => row(name)).join('');
  const read = suffix => sourceRows(Buffer.from(base+suffix),safeRelative);
  const valid = read(row('pipeline/run.sh','100755'));
  assert.equal(valid.total,(names.length+1)*12);
  assert.equal(valid.rows.at(-1).permissions,0o755);
  for (const path of ['scripts/FILE','scripts/../data','rust/Target/debug/game','src/.env.local',
    'plans/local','public/a.pem','rust/Cargo.lock/nested','scripts/NUL.txt','src/a:b'])
    assert.throws(() => read(row(path)));
  assert.throws(() => read(row('scripts/alias','120000')));
  assert.throws(() => read(row('assets/huge','100644',2**30)));
  assert.throws(() => read(row('assets/file2').slice(0,-1)));
});
