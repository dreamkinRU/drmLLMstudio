import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { fresh, importConfig, exportConfig, auditConfig, contrast } from '../runtime.mjs';
import { validateSkin } from '../skin/engine.mjs';

const themeFile = new URL('../themes/terminal.drmskin', import.meta.url);
const skinText = await readFile(fileURLToPath(themeFile), 'utf8');
const document = JSON.parse(skinText);
const semanticForegrounds = ['text', 'muted', 'accent', 'ok', 'warn', 'error'];
const backgrounds = ['bg', 'panel'];

test('Terminal Classic is a complete declarative Desktop v1 skin', () => {
  assert.deepEqual(Object.keys(document).sort(), ['format', 'skin', 'version']);
  assert.equal(document.format, 'drmskin');
  assert.equal(document.version, 1);
  assert.deepEqual(validateSkin(document.skin), document.skin);
  assert.equal(document.skin.name, 'Terminal Classic');
  assert.equal(document.skin.scheme, 'custom');
  assert.equal(document.skin.font, 'mono');
  assert.equal(document.skin.motion, false);
});

test('dark terminal palette uses a green accent and passes every semantic contrast pair', () => {
  const { palette } = document.skin;
  assert.equal(palette.accent, '#79ef8e');
  for (const background of backgrounds) {
    const bg = palette[background];
    assert.match(bg, /^#[0-9a-f]{6}$/i);
    // Dark backgrounds must have low luminance and work with high-contrast bright text.
    assert.ok(contrast(bg, '#ffffff') > 12, `${background} must remain dark`);
    for (const foreground of semanticForegrounds) {
      const ratio = contrast(palette[foreground], bg);
      assert.ok(ratio >= 4.5, `${foreground} on ${background}: contrast ${ratio}`);
    }
  }
  const config = importConfig(skinText, fresh());
  assert.deepEqual(auditConfig(config), []);
});

test('Desktop v1 skin import/export preserves every field without mutating defaults', () => {
  const defaults = fresh();
  const before = structuredClone(defaults);
  const imported = importConfig(skinText, defaults);
  assert.deepEqual(imported.skin, document.skin);
  assert.deepEqual(defaults, before);
  const exported = exportConfig(imported, 'skin');
  assert.deepEqual(JSON.parse(exported), document);
  assert.deepEqual(importConfig(exported, defaults), imported);
  assert.equal(exportConfig(importConfig(exported, defaults), 'skin'), exported);
});
