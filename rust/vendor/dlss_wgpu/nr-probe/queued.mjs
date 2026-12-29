import { spawnSync } from 'node:child_process';
import { closeSync, openSync } from 'node:fs';
import { checkIn } from '../../../../scripts/game-lock.mjs';

const [host, driver, input, output] = process.argv.slice(2);
if (!output) throw new Error('Expected probe host, driver, input and output');
const slot = await checkIn('bench', 'DLSS NR Vulkan probe');
try {
  await slot.take();
  const log = openSync(output + '.log', 'wx');
  try {
    const result = spawnSync(host, [driver, input, output], {
      windowsHide: true, stdio: ['ignore', 'inherit', log],
    });
    if (result.error) throw result.error;
    process.exitCode = result.status ?? 1;
  } finally {
    closeSync(log);
  }
} finally {
  slot.out();
}
