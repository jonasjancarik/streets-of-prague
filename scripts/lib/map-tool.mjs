// Compatibility launchers for standalone survey staging. The Python pipeline
// invokes the Rust executable directly.
import { spawn, execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { createInterface } from 'node:readline';

const root = resolve(import.meta.dirname, '../..');
let binary = process.env.SOP_MAP_BIN;
function executable() {
  if (binary) return binary;
  const portable = process.platform === 'win32' && existsSync(join(root, '.local-rust/cargo/bin/cargo.exe'));
  const build = ['build', '--locked', '-p', 'sop-map', '--message-format=json-render-diagnostics'];
  const args = portable ? ['-NoProfile', '-File', join(root, 'scripts/rust.ps1'), ...build] : build;
  const shell = process.env.PATH.split(';').some(dir => existsSync(join(dir, 'pwsh.exe'))) ? 'pwsh' : 'powershell';
  const log = execFileSync(portable ? shell : 'cargo', args, {
    cwd:join(root, 'rust'), encoding:'utf8', stdio:['ignore','pipe','inherit'], maxBuffer:16*1024*1024
  });
  for (const line of log.trim().split(/\r?\n/)) {
    const event = JSON.parse(line);
    if (event.executable && event.target?.name === 'sop-map') {
      binary = event.executable;
      return binary;
    }
  }
  throw Error('Cargo did not produce sop-map');
}
export function run(...args) {
  execFileSync(executable(), args, {stdio:'inherit'});
}
export function worker(...args) {
  const child = spawn(executable(), args, {stdio:['pipe','pipe','inherit']});
  const lines = createInterface({input:child.stdout})[Symbol.asyncIterator]();
  const stopped = new Promise((resolve, reject) => {
    child.once('error', reject);
    child.once('close', code => code === 0 ? resolve() : reject(Error('sop-map exited ' + code)));
  });
  return {
    async send(request) {
      child.stdin.write(JSON.stringify(request) + '\n');
      const reply = await lines.next();
      if (reply.done) throw Error('sop-map closed the survey stream');
      return JSON.parse(reply.value);
    },
    close() { child.stdin.end(); return stopped; }
  };
}
