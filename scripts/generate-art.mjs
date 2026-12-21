// Pictures for the game's posters, signs and displays, drawn by the Codex CLI.
//
//   node scripts/generate-art.mjs --out docs/evidence/night/art/street prompts.json
//
// prompts.json: { "name": "what to draw, with any lettering spelled exactly", … }.
// Each becomes OUT/name.png, about a minute each, four at a time; pictures already
// there are kept. It runs in an empty scratch folder and sees nothing of the project.
import { spawn } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';

const { values: o, positionals: [file] } = parseArgs({ allowPositionals: true, options: { out: { type: 'string' }, jobs: { type: 'string', default: '4' } } });
if (!o.out || !file) { console.error('needs --out DIR prompts.json'); process.exit(2); }
const out = resolve(o.out);
mkdirSync(out, { recursive: true });
const todo = Object.entries(JSON.parse(readFileSync(file, 'utf8'))).filter(([name]) => !existsSync(join(out, `${name}.png`)));

async function draw([name, want]) {
  const dir = mkdtempSync(join(tmpdir(), 'sop-art-'));
  const prompt = `Use your built-in image generation tool to make ONE image, save it as picture.png in the current directory and do nothing else. ${want} No real brands, logos or recognisable people.`;
  const child = spawn('codex', ['exec', '--ephemeral', '--skip-git-repo-check', '-s', 'workspace-write', '-C', dir, '-'], { stdio: ['pipe', 'pipe', 'pipe'], windowsHide: true, timeout: 280_000 });
  let log = '';
  for (const io of [child.stdout, child.stderr]) io.on('data', (d) => { log += d; });
  child.stdin.end(prompt);
  await new Promise((done) => { child.on('close', done); child.on('error', (e) => { log += e; done(); }); });
  const picture = join(dir, 'picture.png');
  if (existsSync(picture)) { copyFileSync(picture, join(out, `${name}.png`)); console.log(`${name}.png`); }
  else { writeFileSync(join(out, `${name}.log`), log); console.error(`${name}: no picture, see ${name}.log`); process.exitCode = 1; }
}
await Promise.all(Array.from({ length: Number(o.jobs) }, async () => { while (todo.length) await draw(todo.shift()); }));
