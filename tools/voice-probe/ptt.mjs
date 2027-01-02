// Development-only loopback PTT harness. No product IPC, no public listener.
import { createServer } from 'node:http';
import { randomBytes, createHash, timingSafeEqual } from 'node:crypto';
import { readFile, realpath, stat } from 'node:fs/promises';
import { createReadStream } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { startTiny, languages, FRAME_BYTES } from './session.mjs';
import { loadVoiceProfile } from './voice-profile.mjs';
import { startProfile } from './precision.mjs';
const root = dirname(fileURLToPath(import.meta.url));
const assets = { '/': ['ptt.html','text/html'], '/ptt-client.mjs':['ptt-client.mjs','text/javascript'], '/ptt-diagnostics.mjs':['ptt-diagnostics.mjs','text/javascript'], '/pcm-worklet.mjs':['pcm-worklet.mjs','text/javascript'] };
async function sha256(path) {
  const h = createHash('sha256');
  for await (const chunk of createReadStream(path)) h.update(chunk);
  return h.digest('hex');
}
async function configFrom(path) {
  const info = await stat(path);
  if (!info.isFile() || info.size > 64*1024) throw Error('invalid profile size');
  const m = JSON.parse(await readFile(path,'utf8'));
  if (m.schema !== undefined) return loadVoiceProfile(path);
  const config = {};
  for (const key of ['exe','model','vad']) {
    const f = m[key];
    if (!f || typeof f.path !== 'string' || !/^[a-f0-9]{64}$/i.test(f.sha256)) throw Error('missing local file identity');
    config[key] = await realpath(resolve(dirname(path),f.path));
    if (!(await stat(config[key])).isFile() || await sha256(config[key]) !== f.sha256.toLowerCase()) throw Error('local file hash mismatch');
  }
  if (!Number.isInteger(m.threads) || m.threads < 1 || m.threads > 8) throw Error('invalid thread budget');
  config.threads = m.threads;
  return config;
}
async function body(req, cap) {
  const parts = []; let n = 0;
  for await (const b of req) {
    n += b.length;
    if (n > cap) { req.destroy(); throw Error('request limit'); }
    parts.push(b);
  }
  return Buffer.concat(parts);
}
export function createLab(start, token = randomBytes(32).toString('hex')) {
  let session = null, busy = false, lease = null, expiry = null;
  const clear = () => { clearTimeout(expiry); expiry = null; };
  const cancel = () => { clear(); session?.cancel(); session = null; lease = null; };
  const renew = () => { clear(); expiry = setTimeout(cancel, 20000); expiry.unref(); };
  const server = createServer({ requestTimeout: 20000, headersTimeout: 10000 }, async (req,res) => {
    res.setHeader('Cache-Control','no-store');
    res.setHeader('X-Content-Type-Options','nosniff');
    res.setHeader('Content-Security-Policy',"default-src 'none'; script-src 'self'; connect-src 'self'; worker-src 'self'; style-src 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'");
    const send = (status,obj) => { res.writeHead(status,{'Content-Type':'application/json; charset=utf-8'});res.end(JSON.stringify(obj)); };
    const host = '127.0.0.1:' + server.address().port;
    if (req.headers.host !== host) return send(403,{error:'host denied'});
    if (req.method === 'GET' && Object.hasOwn(assets,req.url)) {
      try {
        const [file,type] = assets[req.url];
        let content = await readFile(resolve(root,file),'utf8');
        if (req.url === '/') content = content.replace('TOKEN_PLACEHOLDER',token);
        res.writeHead(200,{'Content-Type':type+'; charset=utf-8'});res.end(content);
      } catch { send(500,{error:'asset unavailable'}); }
      return;
    }
    const supplied = String(req.headers['x-voice-token']??'');
    if (req.method !== 'POST' || req.headers.origin !== 'http://'+host ||
        !(/^[a-f0-9]+$/.test(supplied)) || supplied.length !== token.length || !timingSafeEqual(Buffer.from(supplied),Buffer.from(token))) return send(403,{error:'request denied'});
    if (req.url === '/cancel') {
      if (!session || req.headers['x-voice-session'] !== lease) return send(409,{error:'no active session'});
      cancel();return send(200,{state:'cancelled',text:''});
    }
    if (!['/start','/pcm','/stop'].includes(req.url)) return send(404,{error:'unknown operation'});
    if (busy) return send(409,{error:'operation pending'});
    busy = true;
    try {
      if (req.url === '/start') {
        if (session) return send(409,{error:'session already active'});
        const lang = (await body(req,8)).toString('ascii');
        if (!languages.includes(lang)) return send(400,{error:'unsupported language'});
        const active = start(lang);session = active;lease = randomBytes(16).toString('hex');
        const result = await active.ready();
        if (session !== active) return send(409,{error:'session cancelled'});
        renew();return send(200,{...result,lease});
      }
      if (!session || req.headers['x-voice-session'] !== lease) return send(409,{error:'no active session'});
      const active = session;
      if (req.url === '/pcm') {
        const pcm = await body(req, FRAME_BYTES*10);
        if (active !== session) return send(409,{error:'session cancelled'});
        const result = await active.push(pcm);
        if (active !== session) return send(409,{error:'session cancelled'});
        renew();return send(200,result);
      }
      clear(); // finalization has its own engine deadlines; do not expire an active precision pass
      const result = await active.finish();
      if (active !== session) return send(409,{error:'session cancelled'});
      clear();session=null;lease=null;
      return send(200,result);
    } catch { cancel();send(400,{error:'voice operation failed'}); }
    finally { busy = false; }
  });
  server.on('close',cancel);
  return server;
}
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    if (process.argv.length !== 3) throw Error('usage: node ptt.mjs local-config.json');
    const config = await configFrom(resolve(process.argv[2]));
    const server = createLab(lang => config.mode ? startProfile(config,lang) : startTiny(config,lang));
    server.listen(0,'127.0.0.1',()=>console.log('Open http://127.0.0.1:'+server.address().port+' (local development harness only)'));
    process.once('SIGINT',()=>{server.close();server.closeAllConnections();});
  } catch (e) { console.error(e.message);process.exitCode=1; }
}
