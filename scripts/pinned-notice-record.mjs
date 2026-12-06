// Pure in-memory notice record builder for public open-source notice collection.
// No network, filesystem, archive extraction, process spawning or legal advice.
// A matching archive checksum authenticates bytes only if the caller computed
// actualArchiveSha256 from the published archive. This helper cannot establish
// provenance by itself. Root-commit licence files are a supplement, not proof of
// legal compliance or of clean source when vcsDirty is true.
import { createHash } from 'node:crypto';

export class PinnedNoticeError extends Error {
  constructor(message) {
    super(message);
    this.name = 'PinnedNoticeError';
  }
}

export const LIMITS = Object.freeze({
  maxEntries: 32,
  maxPath: 512,
  maxFileBytes: 1024 * 1024,
  maxTotalBytes: 8 * 1024 * 1024,
});

const HEX40 = /^[0-9a-f]{40}$/;
const HEX64 = /^[0-9a-f]{64}$/;
const REPO = /^https:\/\/(github\.com|gitlab\.com)\/([A-Za-z0-9_.-]{1,100})\/([A-Za-z0-9_.-]{1,100})$/;
const NAME = /^[A-Za-z0-9][A-Za-z0-9_.-]{0,127}$/;
const VERSION = /^[A-Za-z0-9][A-Za-z0-9_.+-]{0,127}$/;
const SEGMENT = /^[A-Za-z0-9_.+-]+$/;
const REPO_TEXT = 'a canonical HTTPS github.com or gitlab.com OWNER/REPO URL';
const HEX64_TEXT = 'exactly 64 lowercase hex characters';

const fail = (message) => {
  throw new PinnedNoticeError(message);
};
const own = (object, key) => (Object.hasOwn(object, key) ? object[key] : undefined);

function record(value, label) {
  if (value === null || typeof value !== 'object' || Object.prototype.toString.call(value) !== '[object Object]') {
    fail(`${label} must be a plain object`);
  }
  return value;
}

function text(value, pattern, label, expected) {
  if (typeof value !== 'string' || !pattern.test(value)) fail(`${label} must be ${expected}`);
  return value;
}

// Slash-separated relative ASCII path. Every component matches SEGMENT and may not
// end with '.', which rules out '.', '..' and Windows trailing-dot aliases.
function safePath(value, label, allowEmpty) {
  if (typeof value !== 'string') fail(`${label} must be a string`);
  if (value === '' && allowEmpty) return value;
  if (value.length < 1 || value.length > LIMITS.maxPath) fail(`${label} must be 1..${LIMITS.maxPath} characters`);
  for (const segment of value.split('/')) {
    if (!SEGMENT.test(segment) || segment.endsWith('.')) fail(`${label} contains an unsafe path component`);
  }
  return value;
}

function entries(value, label, build) {
  if (!Array.isArray(value) || value.length < 1 || value.length > LIMITS.maxEntries) {
    fail(`${label} must be an array of 1..${LIMITS.maxEntries} entries`);
  }
  const out = [];
  for (let i = 0; i < value.length; i += 1) {
    const itemLabel = `${label}[${i}]`;
    out.push(build(record(value[i], itemLabel), itemLabel));
  }
  return out;
}

function limit(options, key) {
  const value = own(options, key);
  if (value === undefined) return LIMITS[key];
  if (!Number.isInteger(value) || value < 1 || value > LIMITS[key]) {
    fail(`options.${key} must be an integer from 1 to ${LIMITS[key]}`);
  }
  return value;
}

// options may only tighten maxFileBytes / maxTotalBytes (useful for tests).
export function createPinnedNoticeRecord(input, options = {}) {
  record(options, 'options');
  const maxFileBytes = limit(options, 'maxFileBytes');
  const maxTotalBytes = limit(options, 'maxTotalBytes');
  record(input, 'input');

  const repository = text(own(input, 'repository'), REPO, 'repository', REPO_TEXT);
  const [, host, owner, repo] = REPO.exec(repository);
  if (/^\.+$/.test(owner) || /^\.+$/.test(repo) || /\.git$/i.test(repo)) fail(`repository must be ${REPO_TEXT}`);
  const commit = text(own(input, 'commit'), HEX40, 'commit', 'exactly 40 lowercase hex characters');

  const packageKeys = new Set();
  const packages = entries(own(input, 'packages'), 'packages', (pkg, label) => {
    const name = text(own(pkg, 'name'), NAME, `${label}.name`, 'a bounded ASCII package name');
    const version = text(own(pkg, 'version'), VERSION, `${label}.version`, 'a bounded ASCII version');
    const key = `${name}@${version}`;
    if (packageKeys.has(key)) fail(`${label} duplicates package ${key}`);
    packageKeys.add(key);
    const locked = text(own(pkg, 'lockedArchiveSha256'), HEX64, `${label}.lockedArchiveSha256`, HEX64_TEXT);
    const actual = text(own(pkg, 'actualArchiveSha256'), HEX64, `${label}.actualArchiveSha256`, HEX64_TEXT);
    if (actual !== locked) fail(`${label}.actualArchiveSha256 does not equal lockedArchiveSha256`);
    const vcs = record(own(pkg, 'vcsInfo'), `${label}.vcsInfo`);
    const git = record(own(vcs, 'git'), `${label}.vcsInfo.git`);
    if (own(git, 'sha1') !== commit) fail(`${label}.vcsInfo.git.sha1 does not equal commit`);
    const dirty = own(git, 'dirty');
    if (Object.hasOwn(git, 'dirty') && typeof dirty !== 'boolean') {
      fail(`${label}.vcsInfo.git.dirty must be a boolean when present`);
    }
    // Older published Cargo VCS records omit the package subdirectory. Unknown
    // is not evidence that the crate came from the repository root.
    const pathInVcs = Object.hasOwn(vcs, 'path_in_vcs')
      ? safePath(own(vcs, 'path_in_vcs'), `${label}.vcsInfo.path_in_vcs`, true)
      : null;
    // Absent dirty is reported as null, never upgraded to a pristine-source claim.
    return { name, version, lockedArchiveSha256: locked, pathInVcs, vcsDirty: typeof dirty === 'boolean' ? dirty : null };
  });

  const seenPaths = new Map();
  let total = 0;
  const files = entries(own(input, 'files'), 'files', (file, label) => {
    const path = safePath(own(file, 'path'), `${label}.path`, false);
    const folded = path.toLowerCase();
    const previous = seenPaths.get(folded);
    if (previous === path) fail(`${label}.path duplicates ${path}`);
    if (previous !== undefined) fail(`${label}.path case-insensitively collides with ${previous}`);
    seenPaths.set(folded, path);
    const bytes = own(file, 'bytes');
    if (!(bytes instanceof Uint8Array)) fail(`${label}.bytes must be a Buffer or Uint8Array`);
    if (bytes.byteLength > maxFileBytes) fail(`${label}.bytes exceeds ${maxFileBytes} bytes`);
    total += bytes.byteLength;
    if (total > maxTotalBytes) fail(`files exceed ${maxTotalBytes} total bytes`);
    return {
      path,
      bytes: bytes.byteLength,
      sha256: createHash('sha256').update(bytes).digest('hex'),
      url: host === 'github.com' ? `https://raw.githubusercontent.com/${owner}/${repo}/${commit}/${path}`
        : `https://gitlab.com/${owner}/${repo}/-/raw/${commit}/${path}`,
    };
  });

  return { repository, commit, packages, files };
}
