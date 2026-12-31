// Dev-only native worker protocol; no microphone permissions or system commands here.
import { spawn } from 'node:child_process';
export const FRAME_BYTES = 640, MAX_FRAMES = 3000;
export const languages = Object.freeze(['ru', 'en']);
const decoder = new TextDecoder('utf-8', { fatal: true });
function decodeHex(value) {
  if (!/^(?:[0-9a-f]{2}){0,65536}$/.test(value)) throw Error('invalid transcript encoding');
  return decoder.decode(Buffer.from(value, 'hex'));
}
export class VoiceSession {
  constructor(child, timeoutMs = 15000) {
    this.child = child;
    this.timeoutMs = timeoutMs;
    this.state = 'starting';
    this.text = '';
    this.frames = 0;
    this.acked = 0;
    this.buffer = '';
    this.waiter = null;
    this.terminal = false;
    this.finalSeen = false;
    this.didClose = false;
    child.stdout.on('data', chunk => {
      if (this.terminal) return;
      try {
        this.buffer += chunk.toString('ascii');
        if (this.buffer.length > 262144) throw Error('protocol buffer limit');
        for (let i; (i = this.buffer.indexOf('\n')) >= 0;) {
          const line = this.buffer.slice(0, i).replace(/\r$/, '');
          this.buffer = this.buffer.slice(i + 1);
          this.line(line);
        }
      } catch { this.fail('worker protocol error'); }
    });
    child.stdin.on('error', () => this.fail('worker input failed'));
    child.once('error', () => this.fail('worker launch failed'));
    child.once('close', code => {
      this.didClose = true;
      if (this.terminal) return;
      if (code === 0 && this.state === 'finalizing' && this.finalSeen && !this.buffer) {
        this.state = 'completed'; this.terminal = true; this.resolve();
      } else this.fail('worker stopped unexpectedly');
    });
    // Do not retain or log engine diagnostics/transcripts.
    child.stderr.resume();
  }
  line(line) {
    if (this.terminal || this.finalSeen) throw Error('event after terminal');
    if (line === 'ready' && this.state === 'starting') {
      this.state = 'listening'; this.resolve(); return;
    }
    const [kind, value, ...rest] = line.split('\t');
    if (rest.length || value === undefined || !['listening','finalizing'].includes(this.state)) throw Error('invalid frame');
    if (kind === 'ack') {
      if (!/^[1-9]\d*$/.test(value) || Number(value) !== this.acked + 1 || Number(value) > this.frames) throw Error('invalid ack');
      this.acked++;
      if (this.acked === this.frames) this.resolve();
    } else if (kind === 'partial') this.text = decodeHex(value);
    else if (kind === 'final' && this.state === 'finalizing') {
      this.text = decodeHex(value); this.finalSeen = true;
    } else throw Error('unexpected event');
  }
  wait() {
    if (this.waiter || this.terminal) return Promise.reject(Error('session unavailable'));
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => this.fail('worker deadline exceeded'), this.timeoutMs);
      this.waiter = { resolve, reject, timer };
    });
  }
  resolve() { const w = this.waiter; this.waiter = null; if (w) { clearTimeout(w.timer); w.resolve(this.snapshot()); } }
  fail(message) {
    if (this.terminal) return;
    this.terminal = true; this.state = 'failed'; this.text = ''; this.error = message;
    const w = this.waiter; this.waiter = null;
    if (w) { clearTimeout(w.timer); w.reject(Error(message)); }
    this.child.kill();
  }
  async ready() { if (this.state === 'listening') return this.snapshot(); return this.wait(); }
  async push(pcm) {
    if (this.state !== 'listening' || this.waiter || !Buffer.isBuffer(pcm) || !pcm.length ||
        pcm.length % FRAME_BYTES || pcm.length > FRAME_BYTES*10 || this.frames + pcm.length / FRAME_BYTES > MAX_FRAMES) throw Error('invalid PCM or state');
    this.frames += pcm.length / FRAME_BYTES;
    const pending = this.wait();
    try { this.child.stdin.write(pcm); } catch { this.fail('worker input failed'); }
    return pending;
  }
  async finish() {
    if (this.state !== 'listening' || this.waiter || !this.frames) throw Error('invalid stop');
    this.state = 'finalizing';
    const pending = this.wait();
    try { this.child.stdin.end(); } catch { this.fail('worker input failed'); }
    return pending;
  }
  cancel() {
    if (!this.terminal) {
      this.fail('cancelled'); this.state = 'cancelled';
    }
    return this.snapshot();
  }
  snapshot() { return { state: this.state, text: this.text, frames: this.acked, ...(this.error ? {error:this.error} : {}) }; }
}
export function startTiny(config, lang, spawnFn = spawn) {
  if (!languages.includes(lang)) throw Error('unsupported language');
  const child = spawnFn(config.exe, [config.model, config.vad, lang, '--stream', String(config.threads)], { shell:false, windowsHide:true, stdio:['pipe','pipe','pipe'] });
  return new VoiceSession(child);
}
