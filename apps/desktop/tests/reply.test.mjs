import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { dirname, resolve } from 'node:path';
import test from 'node:test';
import { build } from 'esbuild';

// Compile the actual production module in memory; no duplicated presentation logic.
const here = dirname(fileURLToPath(import.meta.url));
const source = resolve(here, '../src/chatPresentation.ts');
const compiled = await build({
  entryPoints: [source],
  bundle: true,
  platform: 'node',
  format: 'esm',
  write: false,
  logLevel: 'silent',
});
assert.equal(compiled.outputFiles.length, 1);
const moduleUrl = `data:text/javascript;base64,${Buffer.from(compiled.outputFiles[0].contents).toString('base64')}`;
const { presentReply, replyCompletion } = await import(moduleUrl);

test('partial think opening is concealed during streaming, without mutating raw text', () => {
  for (const raw of ['<', '<t', '<th', '<thi', '<think', '<think>']) {
    const before = raw;
    assert.deepEqual(presentReply(raw, true), { answer: '', reasoning: '' });
    assert.equal(raw, before);
  }
  const raw = '<think>Черновик мысли <thi';
  assert.deepEqual(presentReply(raw, true), { answer: '', reasoning: 'Черновик мысли' });
  assert.equal(raw, '<think>Черновик мысли <thi');
});

test('completed think displays reasoning separately from the answer', () => {
  const raw = '  <think>  Рассуждение 🧠  </think>  Итоговый ответ ✅';
  assert.deepEqual(presentReply(raw), {
    answer: 'Итоговый ответ ✅',
    reasoning: 'Рассуждение 🧠',
  });
  assert.equal(raw, '  <think>  Рассуждение 🧠  </think>  Итоговый ответ ✅');
});

test('ordinary response preserves exact source text in the answer', () => {
  const raw = '  Простой ответ 🦊\n\n';
  assert.deepEqual(presentReply(raw), { answer: raw, reasoning: '' });
  assert.deepEqual(replyCompletion(raw, 'completed'), { label: null, notice: null });
});

test('empty response is classified as missing answer only after successful completion', () => {
  assert.deepEqual(presentReply(''), { answer: '', reasoning: '' });
  assert.deepEqual(replyCompletion('', 'completed'), {
    label: 'Ответ не сформирован',
    notice: 'Модель завершила генерацию без текста ответа.',
  });
  assert.deepEqual(replyCompletion('<think>Размышление</think>', 'finished'), {
    label: 'Ответ не сформирован',
    notice: 'Модель завершила генерацию без итогового ответа. Попробуйте увеличить лимит токенов или задать короткий запрос.',
  });
});

test('token_limit distinguishes partial answer from missing answer', () => {
  assert.deepEqual(replyCompletion('Незавершённый ответ', 'completed', 'token_limit'), {
    label: 'Лимит токенов',
    notice: 'Достигнут лимит генерации. Ответ может быть неполным.',
  });
  assert.deepEqual(replyCompletion('<think>Думаю</think>', 'finished', 'token_limit'), {
    label: 'Лимит токенов',
    notice: 'Лимит токенов исчерпан; итоговый ответ не сформирован. Выберите быстрый режим для совместимой модели или увеличьте лимит токенов.',
  });
});

test('failed and cancelled generations do not claim a successful terminal answer', () => {
  const raw = '<think>Неполное рассуждение';
  for (const state of ['error', 'failed', 'cancelled', 'canceled', 'stopped', null, undefined]) {
    assert.deepEqual(replyCompletion(raw, state, 'token_limit'), { label: null, notice: null });
    assert.equal(raw, '<think>Неполное рассуждение');
  }
});
