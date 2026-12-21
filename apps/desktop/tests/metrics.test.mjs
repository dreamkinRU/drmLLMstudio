import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { dirname, resolve } from 'node:path';
import test from 'node:test';
import { build } from 'esbuild';

const here = dirname(fileURLToPath(import.meta.url));
const compiled = await build({
  entryPoints: [resolve(here, '../src/chatPresentation.ts')],
  bundle: true,
  platform: 'node',
  format: 'esm',
  write: false,
  logLevel: 'silent',
});
assert.equal(compiled.outputFiles.length, 1);
const moduleUrl = `data:text/javascript;base64,${Buffer.from(compiled.outputFiles[0].text).toString('base64')}`;
const { metricFields, mergeMetricReport, measuredVram, replyCompletion } = await import(moduleUrl);

const report = (fields) => Object.entries(fields).map(([key, value]) => `${key}=${value}`).join('\n');

test('metric fields parse CRLF and preserve values containing equals signs', () => {
  const fields = metricFields('backend=vulkan\r\ndevice=GPU=0\r\nfinish_reason=token_limit\r\ninvalid\r\n=missing\r\n');
  assert.equal(fields.backend, 'vulkan');
  assert.equal(fields.device, 'GPU=0');
  assert.equal(fields.finish_reason, 'token_limit');
  assert.equal(Object.hasOwn(fields, 'invalid'), false);
  assert.equal(Object.hasOwn(fields, ''), false);
  assert.deepEqual(replyCompletion('', 'completed', fields.finish_reason), {
    label: 'Лимит токенов',
    notice: 'Лимит токенов исчерпан; итоговый ответ не сформирован. Выберите быстрый режим для совместимой модели или увеличьте лимит токенов.',
  });
});

test('duplicate fields use the last value and malformed lines are ignored', () => {
  const fields = metricFields('a=1\na=2\nnoequals\n=bad\nx=y=z\n');
  assert.equal(fields.a, '2');
  assert.equal(fields.x, 'y=z');
  assert.equal(Object.hasOwn(fields, 'noequals'), false);
  assert.equal(Object.hasOwn(fields, ''), false);
});

test('metric keys cannot collide with object prototypes', () => {
  const previous = 'backend=vulkan\nsafe=old';
  const latest = 'stage=decoding\ntoString=\nconstructor=\n__proto__=';
  const fields = metricFields(mergeMetricReport(previous, latest));
  assert.equal(Object.getPrototypeOf(fields), null);
  assert.equal(fields.safe, 'old');
  assert.equal(fields.toString, '');
  assert.equal(fields.constructor, '');
  assert.equal(fields.__proto__, '');
  assert.equal(fields.stage, 'decoding');
});

test('empty phase values preserve last-known-good measurements', () => {
  const previous = report({
    backend: 'vulkan', device: 'GPU0', gpu_total_bytes: '1000', gpu_free_bytes: '400',
    gpu_layers_reported: '12', gpu_layers_reported_total: '32',
    gpu_model_buffer_mib: '128.5', host_model_buffer_mib: '64.25',
    tokens_per_second: '12.5', stage: 'decoding',
  });
  const latest = report({
    stage: 'model_reused', device: '', gpu_total_bytes: '', gpu_free_bytes: '',
    gpu_layers_reported: '', gpu_layers_reported_total: '',
    gpu_model_buffer_mib: '', host_model_buffer_mib: '', tokens_per_second: '', warm_model: '1',
  });
  const fields = metricFields(mergeMetricReport(previous, latest));
  assert.equal(fields.backend, 'vulkan');
  assert.equal(fields.device, 'GPU0');
  assert.equal(fields.gpu_total_bytes, '1000');
  assert.equal(fields.gpu_free_bytes, '400');
  assert.equal(fields.gpu_layers_reported, '12');
  assert.equal(fields.gpu_layers_reported_total, '32');
  assert.equal(fields.gpu_model_buffer_mib, '128.5');
  assert.equal(fields.host_model_buffer_mib, '64.25');
  assert.equal(fields.tokens_per_second, '12.5');
  assert.equal(fields.stage, 'model_reused');
  assert.equal(fields.warm_model, '1');
  assert.deepEqual(measuredVram(fields), { used: 600, total: 1000 });
});

test('non-empty updates and valid zero measurements replace older values', () => {
  const previous = report({ backend: 'vulkan', device: 'GPU0', gpu_total_bytes: '1000', gpu_free_bytes: '400', tokens_per_second: '12.5' });
  const fields = metricFields(mergeMetricReport(previous, report({ device: 'GPU1', gpu_free_bytes: '0', tokens_per_second: '0', stage: 'decoding' })));
  assert.equal(fields.device, 'GPU1');
  assert.equal(fields.gpu_total_bytes, '1000');
  assert.equal(fields.gpu_free_bytes, '0');
  assert.equal(fields.tokens_per_second, '0');
  assert.equal(fields.stage, 'decoding');
  assert.deepEqual(measuredVram(fields), { used: 1000, total: 1000 });
});

test('explicit empty values still clear on a backend transition', () => {
  const previous = report({
    backend: 'vulkan', device: 'GPU0', gpu_total_bytes: '1000', gpu_free_bytes: '400',
    gpu_layers_reported: '12', tokens_per_second: '12.5', stage: 'decoding', model_load_ms: '10',
  });
  const latest = report({
    backend: 'cpu', device: '', gpu_total_bytes: '0', gpu_free_bytes: '0',
    gpu_layers_reported: '', tokens_per_second: '', stage: 'model_loading', model_load_ms: '',
  });
  const fields = metricFields(mergeMetricReport(previous, latest));
  assert.equal(fields.backend, 'cpu');
  assert.equal(fields.device, '');
  assert.equal(fields.gpu_total_bytes, '0');
  assert.equal(fields.gpu_free_bytes, '0');
  assert.equal(fields.gpu_layers_reported, '');
  assert.equal(fields.tokens_per_second, '');
  assert.equal(fields.stage, 'model_loading');
  assert.equal(fields.model_load_ms, '');
  assert.equal(measuredVram(fields), null);
});

test('phase-only reports retain previous values and null previous is supported', () => {
  const previous = report({ backend: 'vulkan', gpu_total_bytes: '1000', gpu_free_bytes: '400', tokens_per_second: '8.25' });
  const fields = metricFields(mergeMetricReport(previous, 'stage=decoding'));
  assert.equal(fields.gpu_total_bytes, '1000');
  assert.equal(fields.gpu_free_bytes, '400');
  assert.equal(fields.tokens_per_second, '8.25');
  assert.equal(fields.stage, 'decoding');
  assert.equal(metricFields(mergeMetricReport(null, 'stage=backend_initialization')).stage, 'backend_initialization');
});

test('VRAM accepts only safe non-negative integer byte counts within the device total', () => {
  assert.deepEqual(measuredVram(metricFields('backend=vulkan\ngpu_total_bytes=1000\ngpu_free_bytes=250')), { used: 750, total: 1000 });
  assert.deepEqual(measuredVram(metricFields('backend=vulkan\ngpu_total_bytes=1000\ngpu_free_bytes=0')), { used: 1000, total: 1000 });
  for (const [total, free] of [
    ['0', '0'], ['1000', '1001'], ['-1', '0'], ['1000', '-1'],
    ['1.5', '0'], ['1000', '0.5'], ['9007199254740992', '0'],
    ['NaN', '0'], ['Infinity', '0'], ['', '0'], ['1000', ''], ['1000', 'unknown'],
  ]) {
    assert.equal(measuredVram(metricFields(report({ backend: 'vulkan', gpu_total_bytes: total, gpu_free_bytes: free }))), null, `${total}/${free}`);
  }
  assert.equal(measuredVram(metricFields('backend=cpu\ngpu_total_bytes=1000\ngpu_free_bytes=250')), null);
});
