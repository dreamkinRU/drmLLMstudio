import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';

const { outputFiles } = await build({
  entryPoints: [fileURLToPath(new URL('../src/models/plan.ts', import.meta.url))],
  bundle: true, platform: 'node', format: 'esm', write: false,
});
const { inferencePlan, isModelPath, isModelMutationError } = await import(
  'data:text/javascript;base64,' + Buffer.from(outputFiles[0].contents).toString('base64')
);
const GiB = 2 ** 30;
const model = {
  name: 'fixture.gguf', sizeBytes: String(4 * GiB), sha256: 'a'.repeat(64), mode: 'local',
  architecture: 'llama', contextLength: 4096, layers: 32,
  embeddingLength: 4096, attentionHeads: 32, kvHeads: 8,
};
const hardware = {
  ramAvailableBytes: String(32 * GiB),
  gpus: [{ software: false, dedicatedBytes: String(16 * GiB) }],
};

test('CPU keeps weights and KV on host even with available GPU', () => {
  const plan = inferencePlan(model, hardware, 'cpu');
  assert.ok(plan);
  assert.equal(plan.context, 4096);
  assert.equal(plan.gpuLayers, 0);
  assert.equal(plan.vram, 0);
  assert.ok(plan.kv > 0);
  assert.equal(plan.ram, Number(model.sizeBytes) + plan.kv);
  assert.equal(plan.uncertain, false);
});

test('unknown architecture never promises fit or automatic offload', () => {
  const plan = inferencePlan({ ...model, architecture: 'unknown' }, hardware, 'vulkan');
  assert.ok(plan);
  assert.equal(plan.uncertain, true);
  assert.equal(plan.kv, null);
  assert.equal(plan.gpuLayers, 0);
  assert.equal(plan.vram, 0);
  assert.equal(plan.context, 2048);
});

test('unknown RAM yields no plan', () => {
  for (const ramAvailableBytes of [undefined, null, '', 'unknown', '0']) {
    assert.equal(inferencePlan(model, { ...hardware, ramAvailableBytes }, 'auto'), null);
  }
});

test('GGUF and complete sha256 blob names are recognized', () => {
  const hash = 'a1'.repeat(32);
  for (const path of ['model.gguf', 'MODEL.GGUF', 'models/model.gguf',
    'sha256-' + hash, 'blobs/sha256-' + hash, 'blobs\\sha256-' + hash]) {
    assert.equal(isModelPath(path), true, path);
  }
});

test('false extensions and malformed blob names are rejected', () => {
  for (const path of ['model.gguf.tmp', 'model.gguf.zip', 'model.gguf/other',
    'model.safetensors', '', 'sha256-' + 'a'.repeat(63),
    'sha256-' + 'a'.repeat(65), 'sha256-' + 'g'.repeat(64),
    'prefix-sha256-' + 'a'.repeat(64)]) {
    assert.equal(isModelPath(path), false, path);
  }
});

test('invalid GPU capacity never enables automatic offload', () => {
  for (const dedicatedBytes of ['Infinity', '1e309', 'NaN', '1.5', '-1']) {
    const plan = inferencePlan(model, {
      ...hardware,
      gpus: [{ software: false, dedicatedBytes }],
    }, 'auto');
    assert.ok(plan, dedicatedBytes);
    assert.equal(plan.gpuLayers, 0, dedicatedBytes);
    assert.equal(plan.vram, 0, dedicatedBytes);
  }
});

test('an invalid GPU sample does not erase a valid GPU capacity', () => {
  const validHardware = {
    ...hardware,
    gpus: [{ software: false, dedicatedBytes: String(2 * GiB) }],
  };
  const valid = inferencePlan(model, validHardware, 'auto');
  const mixed = inferencePlan(model, {
    ...validHardware,
    gpus: [...validHardware.gpus, { software: false, dedicatedBytes: 'Infinity' }],
  }, 'auto');
  assert.deepEqual(mixed, valid);
});

test('GPU capacity overflow falls back to conservative host planning', () => {
  const max = Number.MAX_SAFE_INTEGER;
  const plan = inferencePlan(model, {
    ...hardware,
    gpus: [
      { software: false, dedicatedBytes: String(max) },
      { software: false, dedicatedBytes: String(max) },
    ],
  }, 'auto');
  assert.ok(plan);
  assert.equal(plan.gpuLayers, 0);
  assert.equal(plan.vram, 0);
});

test('valid multiple GPUs retain their aggregate capacity', () => {
  const plan = inferencePlan(model, {
    ...hardware,
    gpus: [
      { software: false, dedicatedBytes: String(8 * GiB) },
      { software: false, dedicatedBytes: String(8 * GiB) },
    ],
  }, 'auto');
  assert.deepEqual(plan, inferencePlan(model, hardware, 'auto'));
});

test('unsafe geometry arithmetic cannot produce a precise plan', () => {
  const max = Number.MAX_SAFE_INTEGER;
  const plan = inferencePlan({
    ...model,
    sizeBytes: String(max),
    contextLength: 32768,
    layers: max,
    kvHeads: max,
    keyLength: max,
    valueLength: max,
    attentionHeads: 1,
    embeddingLength: 1,
  }, {
    ramAvailableBytes: String(max),
    gpus: [{ software: false, dedicatedBytes: String(max) }],
  }, 'auto');
  assert.equal(plan, null);
});

test('only confirmed GGUF mutation errors invalidate registered identity', () => {
  assert.equal(isModelMutationError(new Error('GGUF изменился после регистрации SHA-256; выберите файл заново')), true);
  assert.equal(isModelMutationError('Повторная проверка SHA-256 не выполнена: Changed'), true);
  assert.equal(isModelMutationError(new Error('network unavailable')), false);
  assert.equal(isModelMutationError(null), false);
});

test('large KV values fall back to a smaller safe context', () => {
  const max = Number.MAX_SAFE_INTEGER;
  const plan = inferencePlan({
    ...model,
    contextLength: 32768,
    layers: 1,
    kvHeads: 1,
    keyLength: 2 ** 39,
    valueLength: 2 ** 39,
    attentionHeads: 1,
    embeddingLength: 1,
  }, {
    ramAvailableBytes: String(max),
    gpus: [{ software: false, dedicatedBytes: String(max) }],
  }, 'auto');
  assert.ok(plan);
  assert.equal(plan.context, 2048);
  for (const key of ['context', 'gpuLayers', 'kv', 'ram', 'vram']) {
    assert.ok(Number.isSafeInteger(plan[key]) && plan[key] >= 0, key);
  }
});
