import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { createReadStream } from 'node:fs';
import { mkdtemp, readFile, rm, stat } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { performance } from 'node:perf_hooks';

export function words(text) {
  return text.normalize('NFKC').toLowerCase().match(/[\p{L}\p{M}\p{N}]+/gu) ?? [];
}
export function score(reference, hypothesis) {
  const a = words(reference), b = words(hypothesis);
  if (a.length > 20000 || b.length > 20000 || a.length * b.length > 4e6) {
    throw new Error('Reference/hypothesis exceeds benchmark scoring budget');
  }
  let row = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i++) {
    const next = [i];
    for (let j = 1; j <= b.length; j++) {
      next[j] = Math.min(row[j] + 1, next[j - 1] + 1, row[j - 1] + Number(a[i - 1] !== b[j - 1]));
    }
    row = next;
  }
  const edits = row[b.length];
  return { referenceWords: a.length, hypothesisWords: b.length, edits, wer: a.length ? edits / a.length : null };
}
// Prefix-only fixtures do not have a complete reference. Never report WER for them.
export function evaluateReference(sample, hypothesis) {
  if (typeof sample.reference === 'string' && sample.referencePrefix === undefined) {
    return { referenceKind: 'full', ...score(sample.reference, hypothesis) };
  }
  if (sample.reference === undefined && typeof sample.referencePrefix === 'string') {
    const expected = words(sample.referencePrefix), actual = words(hypothesis);
    if (!expected.length) throw new Error('Empty reference prefix');
    const prefix = score(expected.join(' '), actual.slice(0, expected.length).join(' '));
    return { referenceKind: 'prefix-only', referenceWords: null, hypothesisWords: actual.length,
      edits: null, wer: null, prefixWords: expected.length, prefixEdits: prefix.edits,
      prefixExact: prefix.edits === 0 };
  }
  throw new Error('Specify exactly one full reference or referencePrefix');
}
export function tinyTiming(stderr) {
  const match = stderr.match(/^engine=tinyasr .*?model_load_ms=(\d+) first_partial_compute_ms=(none|\d+) finish_compute_ms=(\d+) compute_s=([\d.]+) rtf=([\d.]+)$/m);
  return match ? { modelLoadMs: Number(match[1]), firstPartialComputeMs: match[2] === 'none' ? null : Number(match[2]),
    finishComputeMs: Number(match[3]), computeSeconds: Number(match[4]), computeRtf: Number(match[5]) } : null;
}
export function duration(buffer) {
  if (buffer.length < 12 || buffer.toString('ascii', 0, 4) !== 'RIFF' ||
      buffer.toString('ascii', 8, 12) !== 'WAVE' || buffer.readUInt32LE(4) + 8 !== buffer.length) {
    throw new Error('Invalid RIFF/WAVE length');
  }
  let fmt = false, data;
  for (let p = 12; p < buffer.length;) {
    if (p + 8 > buffer.length) throw new Error('Truncated WAV chunk header');
    const tag = buffer.toString('ascii', p, p + 4), size = buffer.readUInt32LE(p + 4);
    const start = p + 8, end = start + size, next = end + size % 2;
    if (next > buffer.length) throw new Error('Truncated WAV chunk');
    if (tag === 'fmt ') {
      if (fmt || size < 16 || buffer.readUInt16LE(start) !== 1 ||
          buffer.readUInt16LE(start + 2) !== 1 || buffer.readUInt32LE(start + 4) !== 16000 ||
          buffer.readUInt32LE(start + 8) !== 32000 || buffer.readUInt16LE(start + 12) !== 2 ||
          buffer.readUInt16LE(start + 14) !== 16) throw new Error('Expected PCM16 mono 16 kHz');
      fmt = true;
    } else if (tag === 'data') {
      if (data !== undefined || !size || size % 2) throw new Error('Invalid data chunk');
      data = size;
    }
    p = next;
  }
  if (!fmt || data === undefined) throw new Error('Missing WAV format/data');
  return data / 32000;
}
async function hash(path) {
  const digest = createHash('sha256');
  for await (const chunk of createReadStream(path)) digest.update(chunk);
  return digest.digest('hex');
}
export function run(exe, args, timeoutMs = 180000) {
  return new Promise((resolveRun, reject) => {
    const start = performance.now(), stdout = [], stderr = [];
    let size = 0, failure;
    const child = spawn(exe, args, { shell: false, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
    const timer = setTimeout(() => { failure = new Error('Engine timed out'); child.kill(); }, timeoutMs);
    function collect(target, data) {
      size += data.length;
      if (size > 2 * 1024 * 1024) {
        failure = new Error('Engine output exceeded 2 MiB limit');
        child.kill();
      } else target.push(data);
    }
    child.stdout.on('data', data => collect(stdout, data));
    child.stderr.on('data', data => collect(stderr, data));
    child.once('error', err => { clearTimeout(timer); reject(err); });
    child.once('close', (code, signal) => {
      clearTimeout(timer);
      if (failure) return reject(failure);
      if (code !== 0) return reject(new Error('Engine failed: exit=' + code + ' signal=' + signal));
      resolveRun({ stdout: Buffer.concat(stdout).toString('utf8'), stderr: Buffer.concat(stderr).toString('utf8'), elapsedMs: performance.now() - start });
    });
  });
}
export async function compare(manifestPath) {
  const location = resolve(manifestPath);
  const m = JSON.parse(await readFile(location, 'utf8'));
  const base = dirname(location);
  const path = value => {
    if (typeof value !== 'string' || !value) throw new Error('Missing manifest path');
    return resolve(base, value);
  };
  if (!['cpu', 'vulkan'].includes(m.whisperMode) || !Number.isInteger(m.threads) ||
      m.threads < 1 || m.threads > 8 || !Array.isArray(m.samples) ||
      !m.samples.length || m.samples.length > 100) throw new Error('Invalid manifest options');
  const tinyExe = path(m.tinyExe), whisperExe = path(m.whisperExe);
  const vad = path(m.vad), whisperModel = path(m.whisperModel);
  const fingerprints = { tinyExe: await hash(tinyExe), whisperExe: await hash(whisperExe), vad: await hash(vad), whisperModel: await hash(whisperModel) };
  const rows = [], ids = new Set(), tmp = await mkdtemp(join(tmpdir(), 'drm-voice-'));
  try {
    for (const sample of m.samples) {
      if (!/^[a-zA-Z0-9_-]{1,64}$/.test(sample.id) || ids.has(sample.id) ||
          !/^[a-zA-Z]{2,3}(-[a-zA-Z0-9]{2,12})?$/.test(sample.lang) ||
          !((typeof sample.reference === 'string') !== (typeof sample.referencePrefix === 'string'))) throw new Error('Invalid/duplicate sample');
      evaluateReference(sample, '');
      ids.add(sample.id);
      const wav = path(sample.wav), tinyModel = path(sample.tinyModel);
      if ((await stat(wav)).size > 32 * 1024 * 1024) throw new Error('WAV exceeds probe limit');
      const raw = await readFile(wav);
      const seconds = duration(raw);
      const tiny = await run(tinyExe, [tinyModel, vad, sample.lang, wav, String(m.threads)]);
      const output = join(tmp, sample.id);
      const args = ['-m', whisperModel, '-f', wav, '-l', sample.lang, '-t', String(m.threads), '-otxt', '-of', output, '-nt'];
      if (m.whisperMode === 'cpu') args.push('-ng');
      const whisper = await run(whisperExe, args);
      const transcript = await readFile(output + '.txt', 'utf8');
      const metrics = (result, text) => ({ ...evaluateReference(sample, text), wallMs: result.elapsedMs, endToEndRtf: result.elapsedMs / (seconds * 1000) });
      rows.push({ id: sample.id, lang: sample.lang, audioSeconds: seconds,
        wavSha256: await hash(wav), tinyModelSha256: await hash(tinyModel),
        tinyasr: { ...metrics(tiny, tiny.stdout), compute: tinyTiming(tiny.stderr) }, whisper: metrics(whisper, transcript) });
    }
  } finally { await rm(tmp, { recursive: true, force: true }); }
  return { schema: 2, threads: m.threads, whisperModeRequested: m.whisperMode,
    whisperBackendVerified: false, timing: 'cold-process wall time incl. model load and output',
    fingerprints, rows };
}
if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  if (process.argv.length !== 3) {
    console.error('usage: node benchmark.mjs manifest.json'); process.exitCode = 2;
  } else {
    try { console.log(JSON.stringify(await compare(process.argv[2]), null, 2)); }
    catch (error) { console.error(error.message); process.exitCode = 1; }
  }
}
