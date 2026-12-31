// ps1-lint.test.mjs — CI gate: every .ps1 fixture in tools/voice-probe must parse
// under Windows PowerShell 5.1 (no PS7-only syntax), every .cmd must be pure ASCII.
// Catches on CI what otherwise only fails on the owner's machine (ParserError).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import { lintPs1, isAscii } from './ps1-lint.mjs';

const here = dirname(fileURLToPath(import.meta.url));

test('ps1 fixtures contain no PowerShell 7+ only syntax (PS 5.1 parse-safe)', () => {
  const ps1Files = readdirSync(here).filter(f => f.endsWith('.ps1'));
  assert.ok(ps1Files.length > 0, 'no .ps1 fixtures found next to this test');
  const all = [];
  for (const f of ps1Files) {
    const src = readFileSync(join(here, f), 'utf8');
    all.push(...lintPs1(src, f));
  }
  assert.deepEqual(all, [], 'PS7-only syntax found (breaks PS 5.1 parser):\n' +
    all.map(v => `  ${v.file}:${v.line}:${v.col} token ${v.token}  | ${v.snippet}`).join('\n'));
});

test('cmd launchers are pure ASCII', () => {
  const cmdFiles = readdirSync(here).filter(f => f.endsWith('.cmd'));
  for (const f of cmdFiles) {
    const buf = readFileSync(join(here, f));
    assert.ok(isAscii(buf), `${f} is not pure ASCII (cmd must stay ASCII-only)`);
  }
});
