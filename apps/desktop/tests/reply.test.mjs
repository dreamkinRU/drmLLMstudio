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
const { presentReply, replyCompletion, mergeDialoguePage, continuationProjection, continuationPrefix, continuationSeparator } = await import(moduleUrl);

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

test('late history snapshots cannot reopen a terminal turn after Stop or restart', () => {
  for (const state of ['cancelled', 'interrupted', 'failed', 'completed']) {
    const saved = Object.freeze({generationId: 'g1', state, text: 'Сохранено'});
    const previous = {entries: [saved], nextCursor: 'g1'};
    for (const lateState of ['created', 'streaming', 'stopping']) {
      const late = {...saved, state: lateState, text: 'Поздний фрагмент'};
      for (const append of [true, false]) {
        const merged = mergeDialoguePage(previous, {entries: [late], nextCursor: null}, append);
        assert.deepEqual(merged, {entries: [saved], nextCursor: null});
      }
    }
  }
});

test('overlapping pages allow completion once and retain the resumed tail on refresh', () => {
  const live = {generationId: 'a', state: 'streaming', text: 'Часть'};
  const done = {...live, state: 'completed', text: 'Полный ответ'};
  const tail = {generationId: 'b', state: 'cancelled', text: 'Остановлено'};
  const previous = {entries: [live], nextCursor: 'a'};
  const page = {entries: [done, done, live, tail], nextCursor: 'b'};
  const loaded = mergeDialoguePage(previous, page, true);
  assert.deepEqual(loaded, {entries: [done, tail], nextCursor: 'b'});
  assert.deepEqual(mergeDialoguePage(loaded, previous, false), loaded);
  assert.equal(previous.entries[0].state, 'streaming');
  const other = {entries: [{...live, generationId: 'c'}], nextCursor: null};
  assert.deepEqual(mergeDialoguePage(loaded, other, false), other);
});

test('continuation trims repeated answer only after streaming and keeps reasoning separate', () => {
  const suffix = 'Достаточно длинный фрагмент сохранённого ответа.';
  const prompt = continuationPrefix + 'Вопрос' + continuationSeparator + suffix;
  const raw = '<think>План</think>' + suffix + ' Продолжение.';
  assert.equal(continuationProjection(prompt, raw, true), raw);
  const projected = continuationProjection(prompt, raw);
  assert.deepEqual(presentReply(projected), {reasoning: 'План', answer: 'Продолжение.'});
  assert.equal(continuationProjection(prompt, raw), projected);
  assert.equal(continuationProjection('Вопрос', raw), raw);
});
