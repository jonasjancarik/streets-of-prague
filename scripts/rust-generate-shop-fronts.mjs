import { resolve } from 'node:path';
import { run } from './lib/map-tool.mjs';
run('shops', resolve(process.argv[2]));
