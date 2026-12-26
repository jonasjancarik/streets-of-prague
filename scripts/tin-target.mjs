import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { run } from './lib/map-tool.mjs';

const {values, positionals} = parseArgs({allowPositionals:true, options:{
  data:{type:'string'}, out:{type:'string'}, tiles:{type:'string'}, 'compress-grid':{type:'string'}
}});
const area = positionals[0] ?? 'ujezd';
const data = resolve(values.data ?? resolve(import.meta.dirname, '../public/data'));
const out = resolve(values.out ?? resolve(import.meta.dirname, '../pipeline/.cache/tin/target'));
const tiles = values.tiles?.split(',') ?? JSON.parse(readFileSync(resolve(data, area + '_now/index.json'), 'utf8'))
  .tiles.map(([i,j]) => i + '_' + j);
// The full Prague key list exceeds the Windows command line limit.
for (let i = 0; i < tiles.length; i += 512) {
  run('terrain', area, '--data', data, '--out', out, '--tiles', tiles.slice(i, i + 512).join(','),
    '--compress-grid', values['compress-grid'] ?? 'no');
}
