import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { auditConfig, contrast, exportConfig, fresh, importConfig, validateSkin } from '../runtime.mjs';

const path = fileURLToPath(new URL('../themes/palette.drmskin', import.meta.url));
const raw = await readFile(path, 'utf8');
const profile = JSON.parse(raw);
const semantic = ['text', 'muted', 'accent', 'ok', 'warn', 'error'];

test('Cyber Grid is a standalone Desktop v1 drmskin file', () => {
  assert.deepEqual(Object.keys(profile).sort(), ['format', 'skin', 'version']);
  assert.equal(profile.format, 'drmskin');
  assert.equal(profile.version, 1);
  assert.equal(profile.skin.name, 'Cyber Grid');
  assert.equal(profile.skin.scheme, 'custom');
  assert.deepEqual(validateSkin(profile.skin), profile.skin);
});

test('dark surfaces and violet accent', () => {
  assert.equal(profile.skin.palette.bg, '#080b19');
  assert.equal(profile.skin.palette.panel, '#17162d');
  assert.equal(profile.skin.palette.accent, '#bf9fff');
  assert.equal(profile.skin.motion, false);
});

test('every semantic color passes the native contrast audit on both surfaces', () => {
  const config = importConfig(raw, fresh());
  assert.deepEqual(auditConfig(config), []);
  for (const surface of ['bg', 'panel']) {
    for (const color of semantic) {
      assert.ok(
        contrast(config.skin.palette[color], config.skin.palette[surface]) >= 4.5,
        `${color} on ${surface} must have contrast >= 4.5`,
      );
    }
  }
});

test('import preserves other user settings and exports the same skin without loss', () => {
  const current = fresh();
  current.workspace.profile = 'diagnostics';
  current.notifications.minimum = 'warning';
  const imported = importConfig(raw, current);
  assert.equal(imported.workspace.profile, current.workspace.profile);
  assert.deepEqual(imported.notifications, current.notifications);
  assert.deepEqual(imported.skin, profile.skin);
  assert.deepEqual(JSON.parse(exportConfig(imported, 'skin')), profile);
});

test('exported skin reimports without any palette or typography changes', () => {
  const first = importConfig(raw, fresh());
  const second = importConfig(exportConfig(first, 'skin'), fresh());
  assert.deepEqual(second.skin, first.skin);
});
