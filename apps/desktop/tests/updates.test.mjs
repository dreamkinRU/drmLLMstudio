import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { dirname, resolve } from 'node:path';
import * as esbuild from 'esbuild';

const directory = dirname(fileURLToPath(import.meta.url));
const entryPoint = resolve(directory, '../src/platform/updates.ts');

// Exercise the real TypeScript implementation, without writing build artifacts,
// invoking the updater, or contacting a network service.
const compiled = await esbuild.build({
  entryPoints: [entryPoint],
  bundle: true,
  platform: 'node',
  format: 'esm',
  write: false,
  logLevel: 'silent',
});
assert.equal(compiled.outputFiles.length, 1);
const source = compiled.outputFiles[0].text;
const { updateLabel, previewPublishedLabel, installedBuildLabel } = await import(`data:text/javascript;base64,${Buffer.from(source).toString('base64')}`);

function result(downloadBytes, version = '1.2.3') {
  return { status: 'available', message: '', version, downloadBytes };
}

test('unknown size: missing field, null field, and null version', () => {
  assert.equal(updateLabel({ status: 'available', message: '', version: '1.2.3' }), '1.2.3 · объём неизвестен');
  assert.equal(updateLabel(result(null)), '1.2.3 · объём неизвестен');
  assert.equal(updateLabel(result(null, null)), 'Preview · объём неизвестен');
});

test('0 bytes uses exact Russian byte label', () => {
  assert.equal(updateLabel(result(0)), '1.2.3 · 0 Б');
});

test('1023 bytes stay in bytes', () => {
  assert.equal(updateLabel(result(1023)), '1.2.3 · 1023 Б');
});

test('1024 bytes use binary KiB, with one fractional digit', () => {
  assert.equal(updateLabel(result(1024)), '1.2.3 · 1.0 КиБ');
});

test('1048576 bytes use binary MiB, with one fractional digit', () => {
  assert.equal(updateLabel(result(1048576)), '1.2.3 · 1.0 МиБ');
});

test('empty version remains empty rather than becoming Preview', () => {
  assert.equal(updateLabel(result(1024, '')), ' · 1.0 КиБ');
});

test('Preview date includes local HH:MM and rejects invalid input', () => {
  assert.equal(previewPublishedLabel('2026-12-21T11:27:18'), '2026-12-21 11:27');
  assert.equal(previewPublishedLabel('bad'), 'Дата неизвестна');
});
test('footer prefers exact embedded tag and labels unknown local build honestly', () => {
  assert.equal(installedBuildLabel('preview-v0.1.9-531','0.1.9'),'preview-v0.1.9-531');
  assert.equal(installedBuildLabel('v0.1.9','0.1.9'),'v0.1.9');
  assert.equal(installedBuildLabel(null,'0.1.9'),'v0.1.9 · сборка не определена');
  assert.equal(installedBuildLabel(null,null),'—');
});
