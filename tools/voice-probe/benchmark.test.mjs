import test from 'node:test';
import assert from 'node:assert/strict';
import { duration, run, score, words, evaluateReference, tinyTiming } from './benchmark.mjs';

test('normalizes words across RU/EN without erasing lexical differences', () => {
  assert.deepEqual(words('Привет, WORLD! Windows 42'), ['привет', 'world', 'windows', '42']);
  assert.equal(score('Привет мир', 'ПРИВЕТ, мир!').wer, 0);
  assert.equal(score('a b c', 'a x c d').edits, 2);
  assert.equal(score('one two', 'one').wer, 0.5);
  assert.deepEqual(score('', 'hallucination'), { referenceWords: 0, hypothesisWords: 1, edits: 1, wer: null });
});

test('parses PCM16 WAV and rejects invalid rate/length', () => {
  const b = Buffer.alloc(46);
  b.write('RIFF', 0); b.writeUInt32LE(38, 4); b.write('WAVEfmt ', 8);
  b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(1, 22);
  b.writeUInt32LE(16000, 24); b.writeUInt32LE(32000, 28);
  b.writeUInt16LE(2, 32); b.writeUInt16LE(16, 34); b.write('data', 36);
  b.writeUInt32LE(2, 40);
  assert.equal(duration(b), 1 / 16000);
  assert.throws(() => duration(b.subarray(0, 45)));
  b.writeUInt32LE(48000, 24);
  assert.throws(() => duration(b));
});

test('child process output, exit failure and timeout are real', async () => {
  const result = await run(process.execPath, ['-e', 'console.log("hello"); console.error("diagnostic")']);
  assert.equal(result.stdout.trim(), 'hello');
  assert.ok(result.stderr.includes('diagnostic'), 'stderr must pass through, got: ' + JSON.stringify(result.stderr));
  await assert.rejects(run(process.execPath, ['-e', 'process.exit(4)']), /exit=4/);
  await assert.rejects(run(process.execPath, ['-e', 'setInterval(()=>{},1000)'], 100), /timed out/);
});

test('prefix-only evidence cannot be mistaken for full WER', () => {
  const prefix = evaluateReference({ referencePrefix: 'Здравствуйте это тест' }, 'Здравствуйте, это тест речи');
  assert.equal(prefix.wer, null);
  assert.equal(prefix.edits, null);
  assert.equal(prefix.prefixExact, true);
  assert.equal(prefix.hypothesisWords, 4);
  assert.equal(evaluateReference({ referencePrefix: 'Hallo Welt' }, 'Hallo').prefixEdits, 1);
  assert.throws(() => evaluateReference({ reference: '', referencePrefix: 'test' }, ''));
  assert.throws(() => evaluateReference({ referencePrefix: '' }, ''));
});
test('tinyasr compute metrics stay distinct from cold-process latency', () => {
  const log = 'partial: hi\nengine=tinyasr api=10 language=en threads=2 audio_s=11.000 model_load_ms=212 first_partial_compute_ms=121 finish_compute_ms=35 compute_s=3.741 rtf=0.3401\n';
  assert.deepEqual(tinyTiming(log), {modelLoadMs: 212, firstPartialComputeMs: 121, finishComputeMs: 35, computeSeconds: 3.741, computeRtf: 0.3401});
  assert.equal(tinyTiming(log.replace('121', 'none')).firstPartialComputeMs, null);
  assert.equal(tinyTiming('not a measurement'), null);
});
