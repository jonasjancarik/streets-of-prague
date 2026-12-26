import { parseArgs } from 'node:util';
import { resolve } from 'node:path';
import { run } from './lib/map-tool.mjs';

const {values} = parseArgs({options:{
  data:{type:'string'}, out:{type:'string'}, all:{type:'boolean'}, tile:{type:'string',multiple:true}
}});
const keys = values.tile ?? [];
if (!!values.all === !!keys.length) throw Error('Choose --all or one or more --tile I_J');
const data = resolve(values.data ?? resolve(import.meta.dirname, '../public/data/praha_now'));
const out = resolve(values.out ?? resolve(import.meta.dirname, '../.codex-attachments/cache/passages'));
run('passages', data, '--out', out, ...keys);
