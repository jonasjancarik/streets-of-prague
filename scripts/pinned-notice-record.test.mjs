import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { createPinnedNoticeRecord, PinnedNoticeError, LIMITS } from './pinned-notice-record.mjs';

const COMMIT = '0123456789abcdef0123456789abcdef01234567';
const sha = (data) => createHash('sha256').update(data).digest('hex');
const LIB_ARCHIVE = sha('synthetic demo-library-1.2.3.crate');
const CORE_ARCHIVE = sha('synthetic demo_core-0.1.0+build.1.crate');
const ABC_SHA256 = 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad';
const RAW = `https://raw.githubusercontent.com/demo-owner/demo-library/${COMMIT}`;

function fixture() {
  return {
    repository: 'https://github.com/demo-owner/demo-library',
    commit: COMMIT,
    packages: [
      {
        name: 'demo-library',
        version: '1.2.3',
        lockedArchiveSha256: LIB_ARCHIVE,
        actualArchiveSha256: LIB_ARCHIVE,
        vcsInfo: { git: { sha1: COMMIT }, path_in_vcs: '' },
      },
      {
        name: 'demo_core',
        version: '0.1.0+build.1',
        lockedArchiveSha256: CORE_ARCHIVE,
        actualArchiveSha256: CORE_ARCHIVE,
        vcsInfo: { git: { sha1: COMMIT, dirty: true }, path_in_vcs: 'crates/demo-core' },
      },
    ],
    files: [
      { path: 'LICENSE-MIT', bytes: Buffer.from('MIT License\r\n\r\nCopyright (c) Demo Owner\n') },
      { path: 'crates/demo-core/NOTICE.txt', bytes: new Uint8Array([97, 98, 99]) },
    ],
  };
}

function rejects(mutate, pattern, options) {
  const input = fixture();
  mutate(input);
  assert.throws(
    () => createPinnedNoticeRecord(input, options),
    (error) => {
      assert.ok(error instanceof PinnedNoticeError, String(error));
      assert.match(error.message, pattern);
      return true;
    },
  );
}

test('builds a pinned record for root and subdirectory packages with verbatim file hashes', () => {
  const input = fixture();
  const licence = input.files[0].bytes;
  assert.deepEqual(createPinnedNoticeRecord(input), {
    repository: 'https://github.com/demo-owner/demo-library',
    commit: COMMIT,
    packages: [
      { name: 'demo-library', version: '1.2.3', lockedArchiveSha256: LIB_ARCHIVE, pathInVcs: '', vcsDirty: null },
      { name: 'demo_core', version: '0.1.0+build.1', lockedArchiveSha256: CORE_ARCHIVE, pathInVcs: 'crates/demo-core', vcsDirty: true },
    ],
    files: [
      { path: 'LICENSE-MIT', bytes: licence.length, sha256: sha(licence), url: `${RAW}/LICENSE-MIT` },
      { path: 'crates/demo-core/NOTICE.txt', bytes: 3, sha256: ABC_SHA256, url: `${RAW}/crates/demo-core/NOTICE.txt` },
    ],
  });
});

test('preserves dirty flags exactly: true, false, absent as null', () => {
  const input = fixture();
  input.packages[0].vcsInfo.git.dirty = false;
  assert.deepEqual(createPinnedNoticeRecord(input).packages.map((p) => p.vcsDirty), [false, true]);
  assert.equal(createPinnedNoticeRecord(fixture()).packages[0].vcsDirty, null);
  rejects((i) => { i.packages[0].vcsInfo.git.dirty = 'false'; }, /dirty must be a boolean/);
  rejects((i) => { i.packages[0].vcsInfo.git.dirty = null; }, /dirty must be a boolean/);
});

test('refuses checksum and commit mismatches', () => {
  rejects((i) => { i.packages[1].actualArchiveSha256 = LIB_ARCHIVE; }, /packages\[1\]\.actualArchiveSha256 does not equal lockedArchiveSha256/);
  rejects((i) => { i.packages[0].vcsInfo.git.sha1 = 'f'.repeat(40); }, /packages\[0\]\.vcsInfo\.git\.sha1 does not equal commit/);
  rejects((i) => { i.packages[0].vcsInfo.git.sha1 = COMMIT.toUpperCase(); }, /sha1 does not equal commit/);
  rejects((i) => { delete i.packages[0].vcsInfo.git.sha1; }, /sha1 does not equal commit/);
});

test('rejects non-canonical repository URLs and malformed commits', () => {
  for (const repository of [
    'http://github.com/demo-owner/demo-library',
    'https://github.com/demo-owner/demo-library/',
    'https://github.com/demo-owner/demo-library.git',
    'https://github.com/demo-owner/demo-library?tab=readme',
    'https://github.com/demo-owner/demo-library#readme',
    'https://github.com:443/demo-owner/demo-library',
    'https://user:pass@github.com/demo-owner/demo-library',
    'https://www.github.com/demo-owner/demo-library',
    'https://github.com/demo-owner',
    'https://github.com/demo-owner/demo-library/tree/main',
    'https://github.com/../demo-library',
    'https://github.com/demo-owner/.',
    'https://github.com/demo owner/demo-library',
    ' https://github.com/demo-owner/demo-library',
    'https://github.com/demo-owner/demo-library\n',
    42,
  ]) {
    rejects((i) => { i.repository = repository; }, /repository must be a canonical/);
  }
  for (const commit of [COMMIT.toUpperCase(), COMMIT.slice(1), `${COMMIT}0`, 'g'.repeat(40), undefined]) {
    rejects((i) => { i.commit = commit; }, /commit must be exactly 40 lowercase hex/);
  }
});

test('canonical GitLab pinned projects retain their genuine raw-file URLs',()=>{
  const input=fixture();input.repository='https://gitlab.com/gilrs-project/gilrs';
  const record=createPinnedNoticeRecord(input);
  assert.equal(record.files[0].url,`https://gitlab.com/gilrs-project/gilrs/-/raw/${COMMIT}/LICENSE-MIT`);
  for(const repository of ['https://gitlab.com/user/group/project','https://user:pass@gitlab.com/user/project','https://gitlab.com/user/project?ref=main']){
    rejects(i=>{i.repository=repository;},/repository must be a canonical/);
  }
});

test('rejects malformed hashes and package identities', () => {
  for (const hash of ['A'.repeat(64), 'a'.repeat(63), 'a'.repeat(65), `${'a'.repeat(63)}g`, 7]) {
    rejects((i) => { i.packages[0].lockedArchiveSha256 = hash; i.packages[0].actualArchiveSha256 = hash; }, /lockedArchiveSha256 must be exactly 64 lowercase hex/);
    rejects((i) => { i.packages[0].actualArchiveSha256 = hash; }, /actualArchiveSha256 must be exactly 64 lowercase hex/);
  }
  for (const name of ['', 'demo library', 'demo+library', '-demo', '../demo', 'd\u00e9mo', 'a'.repeat(129), null]) {
    rejects((i) => { i.packages[0].name = name; }, /packages\[0\]\.name must be/);
  }
  for (const version of ['', '1.0.0/evil', '1.0.0 beta', '+1.0.0', 'v'.repeat(129), 1]) {
    rejects((i) => { i.packages[0].version = version; }, /packages\[0\]\.version must be/);
  }
  const ok = fixture();
  ok.packages[0].name = 'n'.repeat(128);
  ok.packages[0].version = `1.0.0+${'b'.repeat(122)}`;
  assert.equal(createPinnedNoticeRecord(ok).packages[0].version.length, 128);
});

test('rejects malformed objects and arrays', () => {
  for (const input of [null, [], 'x', Buffer.from('x')]) {
    assert.throws(() => createPinnedNoticeRecord(input), /input must be a plain object/);
  }
  const inherited = Object.assign(Object.create({ commit: COMMIT }), fixture());
  delete inherited.commit;
  assert.throws(() => createPinnedNoticeRecord(inherited), /commit must be exactly 40/);
  rejects((i) => { i.packages = []; }, /packages must be an array of 1\.\.32/);
  rejects((i) => { i.files = {}; }, /files must be an array of 1\.\.32/);
  rejects((i) => { i.packages = Array.from({ length: 33 }, (_, n) => ({ ...i.packages[0], version: `1.0.${n}` })); }, /packages must be an array of 1\.\.32/);
  rejects((i) => { i.files.push(null); }, /files\[2\] must be a plain object/);
  rejects((i) => { i.files = new Array(1); }, /files\[0\] must be a plain object/);
  rejects((i) => { i.packages[0].vcsInfo = JSON.stringify(i.packages[0].vcsInfo); }, /vcsInfo must be a plain object/);
  rejects((i) => { i.packages[0].vcsInfo.git = [COMMIT]; }, /vcsInfo\.git must be a plain object/);
});

test('preserves an absent legacy package path as unknown, distinct from root', () => {
  const input = fixture();
  delete input.packages[0].vcsInfo.path_in_vcs;
  assert.equal(createPinnedNoticeRecord(input).packages[0].pathInVcs, null);
  assert.equal(createPinnedNoticeRecord(fixture()).packages[0].pathInVcs, '');
  rejects((i) => { i.packages[0].vcsInfo.path_in_vcs = null; }, /path_in_vcs must be a string/);
});

const UNSAFE_PATHS = ['/LICENSE', '../LICENSE', 'docs/../LICENSE', './LICENSE', 'docs//LICENSE', 'docs/', 'docs\\LICENSE', 'C:/LICENSE', 'docs/a:b', 'LICENSE\n', 'LICENSE\u0000', 'docs/LICENSE.', 'docs/ LICENSE', 'docs/LICENS\u00c9', '...'];

test('rejects unsafe file paths and path_in_vcs values', () => {
  for (const path of UNSAFE_PATHS) {
    rejects((i) => { i.files[0].path = path; }, /files\[0\]\.path contains an unsafe path component/);
    rejects((i) => { i.packages[1].vcsInfo.path_in_vcs = path; }, /packages\[1\]\.vcsInfo\.path_in_vcs contains an unsafe path component/);
  }
  rejects((i) => { i.files[0].path = ''; }, /files\[0\]\.path must be 1\.\.512 characters/);
  rejects((i) => { i.files[0].path = 'a'.repeat(513); }, /must be 1\.\.512 characters/);
  rejects((i) => { i.packages[1].vcsInfo.path_in_vcs = `crates/${'a'.repeat(506)}`; }, /must be 1\.\.512 characters/);
  rejects((i) => { i.files[0].path = ['LICENSE']; }, /files\[0\]\.path must be a string/);
  const ok = fixture();
  ok.files[0].path = `.github/${'a'.repeat(504)}`;
  assert.equal(createPinnedNoticeRecord(ok).files[0].path.length, 512);
});

test('refuses duplicate packages, duplicate paths and Windows case collisions', () => {
  rejects((i) => { i.packages.push({ ...i.packages[0] }); }, /packages\[2\] duplicates package demo-library@1\.2\.3/);
  rejects((i) => { i.files.push({ path: 'LICENSE-MIT', bytes: new Uint8Array(1) }); }, /files\[2\]\.path duplicates LICENSE-MIT/);
  rejects((i) => { i.files.push({ path: 'license-mit', bytes: new Uint8Array(1) }); }, /files\[2\]\.path case-insensitively collides with LICENSE-MIT/);
  rejects((i) => { i.files.push({ path: 'Crates/Demo-Core/notice.TXT', bytes: new Uint8Array(1) }); }, /collides with crates\/demo-core\/NOTICE\.txt/);
  const ok = fixture();
  ok.packages.push({ ...ok.packages[0], version: '1.2.4' });
  assert.equal(createPinnedNoticeRecord(ok).packages.length, 3);
});

test('enforces tiny byte limits, which callers may only tighten', () => {
  const tiny = { maxFileBytes: 4, maxTotalBytes: 6 };
  const small = (i) => { i.files = [{ path: 'A', bytes: new Uint8Array(4) }, { path: 'B', bytes: Buffer.alloc(2) }]; };
  const ok = fixture();
  small(ok);
  assert.deepEqual(createPinnedNoticeRecord(ok, tiny).files.map((f) => f.bytes), [4, 2]);
  rejects((i) => { i.files = [{ path: 'A', bytes: new Uint8Array(5) }]; }, /files\[0\]\.bytes exceeds 4 bytes/, tiny);
  rejects((i) => { small(i); i.files[1].bytes = Buffer.alloc(3); }, /files exceed 6 total bytes/, tiny);
  rejects((i) => { i.files[0].bytes = new Uint8Array(LIMITS.maxFileBytes + 1); }, /exceeds 1048576 bytes/);
  for (const bytes of ['abc', [97, 98, 99], new ArrayBuffer(3), new Uint16Array(1), undefined]) {
    rejects((i) => { i.files[0].bytes = bytes; }, /files\[0\]\.bytes must be a Buffer or Uint8Array/);
  }
  for (const options of [{ maxFileBytes: LIMITS.maxFileBytes + 1 }, { maxTotalBytes: 0 }, { maxFileBytes: 1.5 }, { maxTotalBytes: '6' }]) {
    rejects(() => {}, /options\.max(File|Total)Bytes must be an integer/, options);
  }
  rejects(() => {}, /options must be a plain object/, null);
});

function deepFreeze(value) {
  if (value && typeof value === 'object' && !ArrayBuffer.isView(value)) {
    for (const key of Object.keys(value)) deepFreeze(value[key]);
    Object.freeze(value);
  }
  return value;
}

function assertNoBinary(value) {
  if (value && typeof value === 'object') {
    assert.ok(!ArrayBuffer.isView(value) && !(value instanceof ArrayBuffer));
    for (const child of Object.values(value)) assertNoBinary(child);
  }
}

test('does not mutate inputs or retain buffers and unknown fields', () => {
  const input = fixture();
  input.secret = 'drop me';
  input.packages[0].extra = 1;
  input.packages[0].vcsInfo.extra = 2;
  input.packages[0].vcsInfo.git.extra = 3;
  input.files[0].extra = 4;
  input.files[1].bytes = Buffer.from('--abc--').subarray(2, 5);
  const snapshot = input.files.map((f) => Buffer.from(f.bytes));
  deepFreeze(input);
  const result = createPinnedNoticeRecord(input);
  assert.deepEqual(input.files.map((f) => Buffer.from(f.bytes)), snapshot);
  assertNoBinary(result);
  assert.deepEqual(Object.keys(result), ['repository', 'commit', 'packages', 'files']);
  assert.deepEqual(Object.keys(result.packages[0]), ['name', 'version', 'lockedArchiveSha256', 'pathInVcs', 'vcsDirty']);
  assert.deepEqual(Object.keys(result.files[0]), ['path', 'bytes', 'sha256', 'url']);
  assert.notEqual(result.packages, input.packages);
  assert.notEqual(result.files[0], input.files[0]);
  assert.equal(result.files[1].sha256, ABC_SHA256);
  assert.equal(result.files[1].bytes, 3);
  input.files[0].bytes.fill(0);
  assert.equal(result.files[0].sha256, sha(snapshot[0]));
});
