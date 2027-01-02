import test from 'node:test';
import assert from 'node:assert/strict';
import { measureLatency, mockWorker } from './latency-probe.mjs';
import { startTiny, FRAME_BYTES } from './session.mjs';

test('latency probe reports first partial and final timings', async () => {
  const r = await measureLatency({ frames: 8, partialAfter: 3, partialDelayMs: 5, finalDelayMs: 5 });
  assert.equal(r.state, 'completed');
  assert.equal(r.text, 'привет мир');
  assert.equal(r.frames, 8);
  assert.ok(r.firstNonemptyPartialMs >= 0, 'first partial measured');
  assert.ok(r.finalAfterStopMs >= 0, 'final after stop measured');
  assert.ok(r.totalMs >= r.finalAfterStopMs);
});

test('latency probe: no partial emitted means null, not zero', async () => {
  const r = await measureLatency({ frames: 4, partialAfter: 99 });
  assert.equal(r.firstNonemptyPartialMs, null);
  assert.equal(r.state, 'completed');
});

test('mock worker speaks the stream protocol', async () => {
  const session = startTiny({ exe: 'm', model: 'm', vad: 'v', threads: 1 }, 'en', () => mockWorker({ partialAfter: 1 }));
  await session.ready();
  await session.push(Buffer.alloc(FRAME_BYTES));
  const snap = await session.finish();
  assert.equal(snap.state, 'completed');
  assert.equal(snap.text, 'привет мир');
});

test('invalid language rejected before spawn', () => {
  assert.throws(() => startTiny({ exe: 'm', model: 'm', vad: 'v', threads: 1 }, 'de', () => mockWorker()), /unsupported language/);
});
