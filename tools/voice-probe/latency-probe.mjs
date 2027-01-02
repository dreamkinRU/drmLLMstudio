// VOICE-03 dev harness: measure first nonempty partial and final latency over the
// stream protocol, without a real model. Mock worker emits ready/ack/partial/final
// with configurable delays; metrics are computed from protocol event timestamps.
// Development-only (Node 20+), not a Studio runtime dependency. No audio persisted.
import { PassThrough } from 'node:stream';
import { EventEmitter } from 'node:events';
import { startTiny, FRAME_BYTES } from './session.mjs';

export function mockWorker({ partialAfter = 3, partialDelayMs = 0, finalDelayMs = 0, partialText = 'при', finalText = 'привет мир' } = {}) {
  const child = new EventEmitter();
  child.stdin = new PassThrough();
  child.stdout = new PassThrough();
  child.stderr = new PassThrough();
  child.kill = () => { child.killed = true; };
  let frames = 0, buffered = 0;
  const hex = s => Buffer.from(s, 'utf8').toString('hex');
  child.stdout.write('ready\n');
  child.stdin.on('data', chunk => {
    buffered += chunk.length;
    while (buffered >= FRAME_BYTES) {
      buffered -= FRAME_BYTES; frames++;
      child.stdout.write(`ack\t${frames}\n`);
      if (frames === partialAfter) {
        setTimeout(() => { if (!child.killed) child.stdout.write(`partial\t${hex(partialText)}\n`); }, partialDelayMs);
      }
    }
  });
  child.stdin.on('end', () => {
    setTimeout(() => {
      if (!child.killed) { child.stdout.write(`final\t${hex(finalText)}\n`); child.emit('close', 0); }
    }, finalDelayMs);
  });
  return child;
}

export async function measureLatency({ frames = 10, ...mock } = {}) {
  const t0 = performance.now();
  const session = startTiny({ exe: 'mock', model: 'm', vad: 'v', threads: 1 }, 'ru', () => mockWorker(mock));
  await session.ready();
  const events = [];
  let firstFrameAt = null, stopAt = null, firstPartialAt = null, finalAt = null;
  const origLine = session.line.bind(session);
  session.line = line => {
    const now = performance.now();
    const kind = line.split('\t')[0];
    if (kind === 'partial' && !firstPartialAt && line.split('\t')[1]) firstPartialAt = now;
    if (kind === 'final') finalAt = now;
    origLine(line);
  };
  for (let i = 0; i < frames; i++) {
    if (i === 0) firstFrameAt = performance.now();
    await session.push(Buffer.alloc(FRAME_BYTES));
  }
  stopAt = performance.now();
  const snap = await session.finish();
  return {
    frames,
    firstNonemptyPartialMs: firstPartialAt !== null ? Number((firstPartialAt - firstFrameAt).toFixed(1)) : null,
    finalAfterStopMs: finalAt !== null ? Number((finalAt - stopAt).toFixed(1)) : null,
    totalMs: Number((performance.now() - t0).toFixed(1)),
    state: snap.state,
    text: snap.text,
  };
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const frames = Number(process.argv[2] || 10);
  const report = await measureLatency({ frames });
  console.log(JSON.stringify(report));
}
