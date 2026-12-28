import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { readFile } from 'node:fs/promises';
import { build } from 'esbuild';
import { fresh, importConfig } from '../../../packages/visual/runtime.mjs';

const { outputFiles } = await build({
  entryPoints: [fileURLToPath(new URL('../src/visual/SkinProfiles.tsx', import.meta.url))],
  bundle: true, platform: 'node', format: 'esm', write: false,
  loader: { '.drmskin': 'text' },
});
const { sameSkin, meterFraction } = await import(
  'data:text/javascript;base64,' + Buffer.from(outputFiles[0].contents).toString('base64')
);
const profiles = await Promise.all(['palette', 'terminal'].map(async name =>
  importConfig(await readFile(new URL('../../../packages/visual/themes/' + name + '.drmskin', import.meta.url), 'utf8'), fresh()).skin
));

test('live meter fractions clamp valid usage and keep unknown values empty', () => {
  assert.equal(meterFraction(0), 0);
  assert.equal(meterFraction(0.42), 0.42);
  assert.equal(meterFraction(2), 1);
  assert.equal(meterFraction(-1), null);
  assert.equal(meterFraction(Number.NaN), null);
  assert.equal(meterFraction(undefined), null);
});

test('both profiles select their exact skin and reject the other', () => {
  for (const skin of profiles) assert.equal(sameSkin(skin, structuredClone(skin)), true);
  assert.equal(sameSkin(profiles[0], profiles[1]), false);
});

test('object and palette key order do not affect selection', () => {
  for (const skin of profiles) {
    const reordered = Object.fromEntries(Object.entries(skin).reverse());
    reordered.palette = Object.fromEntries(Object.entries(skin.palette).reverse());
    assert.equal(sameSkin(skin, reordered), true);
  }
});

test('each typography, density, motion, name and scheme field must match', () => {
  for (const skin of profiles) {
    const changes = {
      name: skin.name + ' edited',
      scheme: 'industrial',
      font: skin.font === 'mono' ? 'system' : 'mono',
      fontSize: skin.fontSize + 1,
      density: skin.density === 'compact' ? 'comfortable' : 'compact',
      motion: !skin.motion,
    };
    for (const [key, value] of Object.entries(changes)) {
      assert.equal(sameSkin(skin, { ...skin, [key]: value }), false, key);
    }
  }
});

test('every semantic palette entry is required and restore restores selection', () => {
  for (const skin of profiles) {
    for (const key of Object.keys(skin.palette)) {
      const updated = structuredClone(skin);
      updated.palette[key] = skin.palette[key] === '#ffffff' ? '#000000' : '#ffffff';
      assert.equal(sameSkin(skin, updated), false, key);
      updated.palette[key] = skin.palette[key];
      assert.equal(sameSkin(skin, updated), true, key);
    }
    const incomplete = structuredClone(skin);
    delete incomplete.palette.accent;
    assert.equal(sameSkin(skin, incomplete), false);
  }
});
