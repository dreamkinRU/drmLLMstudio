// Dev-only manually imported local voice profile. No discovery, download or execution.
import { createHash } from 'node:crypto';
import { createReadStream } from 'node:fs';
import { readFile, realpath, stat } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';

const MiB = 1024 * 1024;
const hashPattern = /^[a-f0-9]{64}$/i;
const localPath = value => typeof value === 'string' && value.length > 0 &&
  !/^[\\/]{2}|^[a-z][a-z0-9+.-]*:\/\//i.test(value) && !value.includes('\0');
const range = (n, min, max) => Number.isInteger(n) && n >= min && n <= max;
const keys = (value, allowed) => value && typeof value === 'object' && !Array.isArray(value) &&
  Object.keys(value).every(key => allowed.includes(key));
const metadata = value => typeof value === 'string' && value.trim().length > 0 && value.length <= 512;

async function verifiedFile(base, entry, maxBytes) {
  if (!keys(entry, ['path','sha256','source','revision','license']) || !localPath(entry.path) ||
      !hashPattern.test(entry.sha256 ?? '') ||
      ![entry.source,entry.revision,entry.license].every(metadata)) throw Error('missing file identity or provenance');
  const path = await realpath(resolve(base,entry.path));
  if (!localPath(path)) throw Error('network paths unsupported');
  const before = await stat(path);
  if (!before.isFile() || !range(before.size,1,maxBytes)) throw Error('file size outside profile limit');
  const digest = createHash('sha256'); let size = 0;
  for await (const chunk of createReadStream(path)) {
    size += chunk.length;
    if (size > maxBytes || size > before.size) throw Error('file changed during verification');
    digest.update(chunk);
  }
  const after = await stat(path);
  if (size !== before.size || after.size !== before.size || after.mtimeMs !== before.mtimeMs ||
      digest.digest('hex') !== entry.sha256.toLowerCase()) throw Error('local file hash mismatch');
  return Object.freeze({path, bytes:size, sha256:entry.sha256.toLowerCase(),
    source:entry.source, revision:entry.revision, license:entry.license});
}

// Provenance is declared by the importer, not a license grant or a signed executable.
export async function loadVoiceProfile(manifestPath) {
  if (!localPath(manifestPath)) throw Error('invalid profile path');
  const path = await realpath(resolve(manifestPath));
  if (!localPath(path)) throw Error('network paths unsupported');
  const info = await stat(path);
  if (!info.isFile() || !range(info.size,1,64*1024)) throw Error('invalid profile size');
  const m = JSON.parse(await readFile(path,'utf8'));
  if (!keys(m,['schema','mode','languages','threads','maxSeconds','modelBudgetMiB','tiny','whisper']) ||
      m.schema !== 1 || !['fast','precision'].includes(m.mode) ||
      !Array.isArray(m.languages) || m.languages.length !== 2 ||
      [...m.languages].sort().join(',') !== 'en,ru' ||
      !range(m.threads,1,8) || !range(m.maxSeconds,1,60) ||
      !range(m.modelBudgetMiB,1,2048) ||
      !keys(m.tiny,['exe','model','vad']) ||
      (m.mode === 'fast' ? m.whisper !== undefined : !keys(m.whisper,['exe','model','timeoutMs']) ||
        !range(m.whisper.timeoutMs,1000,60000))) throw Error('invalid voice profile');
  const base = dirname(path), budget = m.modelBudgetMiB * MiB;
  const exe = await verifiedFile(base,m.tiny.exe,128*MiB);
  const model = await verifiedFile(base,m.tiny.model,budget);
  const vad = await verifiedFile(base,m.tiny.vad,Math.min(64*MiB,budget-model.bytes));
  let whisper;
  if (m.mode === 'precision') {
    const wexe = await verifiedFile(base,m.whisper.exe,128*MiB);
    const wmodel = await verifiedFile(base,m.whisper.model,budget-model.bytes-vad.bytes);
    whisper = Object.freeze({exe:wexe.path,model:wmodel.path,threads:m.threads,
      timeoutMs:m.whisper.timeoutMs, identities:Object.freeze({exe:wexe,model:wmodel})});
  }
  return Object.freeze({mode:m.mode,threads:m.threads,maxFrames:m.maxSeconds*50,
    exe:exe.path,model:model.path,vad:vad.path,whisper,
    identities:Object.freeze({exe,model,vad}),modelBudgetMiB:m.modelBudgetMiB});
}
