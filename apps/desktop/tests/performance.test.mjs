import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { dirname, resolve } from 'node:path';
import test from 'node:test';
import { build } from 'esbuild';

const here = dirname(fileURLToPath(import.meta.url));
const compiled = await build({
  entryPoints: [resolve(here, '../src/performance.ts')],
  bundle: true,
  platform: 'node',
  format: 'esm',
  write: false,
  logLevel: 'silent',
});
const moduleUrl = `data:text/javascript;base64,${Buffer.from(compiled.outputFiles[0].text).toString('base64')}`;
const { byteUsage, formatGib, performanceVram, performanceRam, measuredNumber, performanceWarnings, VRAM_WARNING_RATIO, TTFT_WARNING_MS } = await import(moduleUrl);

const snapshot = (fields = {}) => ({
  generationId: null, sessionId: null, stage: null, backend: 'vulkan', device: null,
  firstTokenMs: null, prefillMs: null, decodeMs: null, generatedTokens: null,
  decodeTokensPerSecond: null, gpuTotalBytes: '1000', gpuFreeBytes: '250',
  ramTotalBytes: '2000', ramAvailableBytes: '500', ...fields,
});

test('device VRAM and Core RAM use only valid measured byte snapshots', () => {
  assert.deepEqual(performanceVram(snapshot()), { used: 750, total: 1000 });
  assert.deepEqual(performanceRam(snapshot()), { used: 1500, total: 2000 });
  assert.equal(performanceVram(snapshot({ backend: 'cpu' })), null);
  assert.equal(performanceVram(snapshot({ gpuFreeBytes: '1001' })), null);
  assert.equal(performanceRam(snapshot({ ramTotalBytes: '9007199254740992' })), null);
  assert.equal(byteUsage('0', '0'), null);
  assert.equal(byteUsage('1000', '-1'), null);
  assert.equal(byteUsage('1000', '1.5'), null);
  assert.equal(byteUsage('1000', ''), null);
  assert.equal(byteUsage('1000', '0x10'), null);
  assert.equal(byteUsage('1e3', '0'), null);
  assert.equal(byteUsage('01000', '0'), null);
});

test('missing samples stay unknown instead of becoming zero', () => {
  assert.equal(performanceVram(null), null);
  assert.equal(performanceRam(null), null);
  assert.equal(performanceVram(snapshot({ gpuTotalBytes: null })), null);
  assert.equal(measuredNumber(null), null);
  assert.equal(measuredNumber(Number.NaN), null);
  assert.equal(measuredNumber(Number.POSITIVE_INFINITY), null);
  assert.equal(measuredNumber(-1), null);
  assert.equal(measuredNumber(0), 0);
  assert.equal(measuredNumber(12.5), 12.5);
  assert.equal(formatGib('1073741824'), '1.00 GiB');
  assert.equal(formatGib('invalid'), 'Неизвестно');
});

test('approved warning thresholds fire only on measured boundary crossings', () => {
  assert.equal(VRAM_WARNING_RATIO, 0.9);
  assert.equal(TTFT_WARNING_MS, 5000);
  assert.deepEqual(performanceWarnings(snapshot({ gpuFreeBytes: '101', firstTokenMs: 5000 })), []);
  assert.deepEqual(performanceWarnings(snapshot({ gpuFreeBytes: '100', firstTokenMs: 5001 })).map(w => w.id), ['vram', 'ttft']);
  assert.deepEqual(performanceWarnings(snapshot({ backend: 'cpu', gpuFreeBytes: '0', firstTokenMs: null })), []);
  assert.deepEqual(performanceWarnings(snapshot({ gpuFreeBytes: 'invalid', firstTokenMs: Number.NaN })), []);
  assert.deepEqual(performanceWarnings(snapshot({ gpuFreeBytes: '-1', firstTokenMs: -1 })), []);
  assert.deepEqual(performanceWarnings(null), []);
  const warnings = performanceWarnings(snapshot({ gpuFreeBytes: '0', firstTokenMs: 6000 }));
  assert.match(warnings[0].message, /100\.0%/);
  assert.match(warnings[1].message, /6000 мс/);
});
