import test from 'node:test';
import assert from 'node:assert/strict';
import { duration, run, score, words } from './benchmark.mjs';

test('normalizes words across RU/EN/DE without erasing lexical differences', () => {
  assert.deepEqual(words('Привет, WORLD! Größe 42'), ['привет', 'world', 'größe', '42']);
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
  assert.equal(result.stderr.trim(), 'diagnostic');
  await assert.rejects(run(process.execPath, ['-e', 'process.exit(4)']), /exit=4/);
  await assert.rejects(run(process.execPath, ['-e', 'setInterval(()=>{},1000)'], 100), /timed out/);
});
