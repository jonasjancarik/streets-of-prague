import { resolve } from 'node:path';
import { run, worker } from './lib/map-tool.mjs';
import { stage } from './rust-stage-city-survey.mjs';

const [path, mode, target, flag, fraction] = process.argv.slice(2);
const dir = resolve(path);
if (!mode) run('survey', dir);
else {
  if (mode !== '--stage' || !target) throw Error('Expected MAP --stage OUT [--part N/OF]');
  const part = flag === '--part' ? fraction.split('/').map(Number) : undefined;
  if (flag && !(part?.length === 2 && part.every(Number.isSafeInteger) && part[0] >= 1 && part[0] <= part[1]))
    throw Error('--part N/OF');
  const survey = worker('survey', dir), parking = worker('parking');
  try {
    await stage(dir, target, (i,j,drive) => survey.send({i,j,drive}), part, parking.send);
  } finally {
    await Promise.all([survey.close(), parking.close()]);
  }
}
