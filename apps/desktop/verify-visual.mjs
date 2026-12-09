import { spawnSync } from 'node:child_process';
import { readdirSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';

// No additional dependencies: use the desktop lockfile's TypeScript compiler.
const require = createRequire(import.meta.url);
const root = fileURLToPath(new URL('../../packages/visual/', import.meta.url));
const compiler = process.env.DRM_TSC || require.resolve('typescript/bin/tsc');
function run(label, args, cwd) {
  console.log(`\n=== ${label} ===`);
  const result = spawnSync(process.execPath, args, { cwd, stdio: 'inherit' });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`${label}: exit ${result.status ?? result.signal}`);
}
function tests(cwd) {
  const files = readdirSync(resolve(cwd, 'tests')).filter(x => x.endsWith('.test.mjs')).sort();
  if (!files.length) throw new Error(`Missing tests in ${cwd}`);
  return files.map(x => resolve(cwd, 'tests', x));
}
run('Visual runtime and foundation', ['--test', ...tests(root)], root);
for (const name of ['drmrender', 'drmevolution']) {
  const cwd = resolve(root, 'plugins', name);
  run(`${name}: TypeScript build`, [compiler, '-p', 'tsconfig.json'], cwd);
  run(`${name}: unit tests`, ['--test', ...tests(cwd)], cwd);
}
console.log('PASS: Visual unit gates (not browser/native/hardware acceptance).');
