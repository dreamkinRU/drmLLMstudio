import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { readFile } from 'node:fs/promises';
import { build } from 'esbuild';
import { renderToStaticMarkup } from 'react-dom/server';
import React from 'react';
import { fresh, importConfig } from '../../../packages/visual/runtime.mjs';
import { emptyOverrides } from '../../../packages/visual/foundation.mjs';
import { skinProfiles } from '../../../packages/visual/skin/profiles.mjs';

// Bundle the real component; the bundle re-exports its own React copy so the
// hooks shim below can drive Settings directly. Elements are cross-instance
// compatible (Symbol.for), so the test-side react-dom/server renders them.
async function bundle(rel) {
  const source = new URL('../src/visual/' + rel, import.meta.url);
  const { outputFiles } = await build({
    stdin: {
      contents: await readFile(source, 'utf8') +
        '\nimport React from "react";\nexport { React };',
      resolveDir: fileURLToPath(new URL('../src/visual/', import.meta.url)),
      sourcefile: rel,
      loader: rel.endsWith('.tsx') ? 'tsx' : 'ts',
    },
    bundle: true, platform: 'node', format: 'esm', write: false,
    loader: { '.drmskin': 'text', '.css': 'empty' },
    nodePaths: [fileURLToPath(new URL('../node_modules/', import.meta.url))],
  });
  return import('data:text/javascript;base64,' + Buffer.from(outputFiles[0].contents).toString('base64'));
}

const profilesMod = await bundle('SkinProfiles.tsx');
const settingsMod = await bundle('Settings.tsx');
const { SkinProfiles, sameSkin } = profilesMod;
const RDS = { renderToStaticMarkup };

const themes = await Promise.all(['palette', 'terminal'].map(async name =>
  importConfig(await readFile(new URL('../../../packages/visual/themes/' + name + '.drmskin', import.meta.url), 'utf8'), fresh()).skin
));
function baseConfig() {
  return structuredClone({ ...fresh(), skin: structuredClone(themes[0]) });
}

function pressed(markup) {
  return [...markup.matchAll(/aria-pressed="(true|false)"/g)].map(m => m[1]);
}

test('aria-pressed is true only for the fully matching skin profile', () => {
  for (const skin of themes) {
    const draft = { ...fresh(), skin: structuredClone(skin) };
    const html = RDS.renderToStaticMarkup(React.createElement(SkinProfiles, { draft, choose: () => {} }));
    const states = pressed(html);
    assert.equal(states.length, skinProfiles.length);
    assert.deepEqual(states, skinProfiles.map(profile => String(sameSkin(profile.skin, skin))));
  }
});

test('every skin field participates in aria-pressed: font, fontSize, motion, density, name, scheme, palette', () => {
  const draft = { ...fresh(), skin: structuredClone(themes[0]) };
  const html = RDS.renderToStaticMarkup(React.createElement(SkinProfiles, { draft, choose: () => {} }));
  assert.deepEqual(pressed(html), skinProfiles.map(profile => String(sameSkin(profile.skin, draft.skin))));
  const changes = {
    font: themes[0].font === 'mono' ? 'system' : 'mono',
    fontSize: themes[0].fontSize + 1,
    motion: !themes[0].motion,
    density: themes[0].density === 'compact' ? 'comfortable' : 'compact',
    name: themes[0].name + ' x',
    scheme: 'industrial',
  };
  for (const [key, value] of Object.entries(changes)) {
    const altered = { ...fresh(), skin: { ...structuredClone(themes[0]), [key]: value } };
    assert.equal(sameSkin(themes[0], altered.skin), false, key);
    const out = RDS.renderToStaticMarkup(React.createElement(SkinProfiles, { draft: altered, choose: () => {} }));
    assert.deepEqual(pressed(out), skinProfiles.map(profile => String(sameSkin(profile.skin, altered.skin))), key);
  }
  const paletteChange = structuredClone(themes[0]);
  paletteChange.palette.accent = '#000000';
  const out = RDS.renderToStaticMarkup(React.createElement(SkinProfiles, { draft: { ...fresh(), skin: paletteChange }, choose: () => {} }));
  assert.deepEqual(pressed(out), skinProfiles.map(profile => String(sameSkin(profile.skin, paletteChange))), 'palette');
});

function findButtons(node, out = []) {
  if (!node || typeof node !== 'object') return out;
  if (node.type === 'button') out.push(node);
  const children = node.props?.children;
  for (const child of Array.isArray(children) ? children : [children]) findButtons(child, out);
  return out;
}

function renderSettingsTree(canRestore, spies) {
  const internals = settingsMod.React.__CLIENT_INTERNALS_DO_NOT_USE_OR_WARN_USERS_THEY_CANNOT_UPGRADE;
  const prev = internals.H;
  internals.H = { useState: init => [typeof init === 'function' ? init() : init, () => {}], useMemo: fn => fn() };
  try {
    const props = {
      overrides: emptyOverrides(), setOverrides: () => {}, activeOverrides: emptyOverrides(), tab: 'appearance', setTab: () => {},
      draft: baseConfig(), setDraft: () => {}, active: baseConfig(), findings: [], audit: () => {},
      message: '', setMessage: () => {}, restore: spies.restore, canRestore, reset: spies.reset,
      measuring: false, benchmark: null, measure: () => {},
    };
    return settingsMod.Settings(props);
  } finally {
    internals.H = prev;
  }
}

test('Restore button is disabled exactly when canRestore is false', () => {
  const noop = () => {};
  for (const canRestore of [false, true]) {
    const tree = renderSettingsTree(canRestore, { restore: noop, reset: noop });
    const restore = findButtons(tree).find(b =>
      JSON.stringify(b.props.children).includes('Вернуть предыдущую конфигурацию'));
    assert.ok(restore, 'restore button found');
    assert.equal(Boolean(restore.props.disabled), !canRestore);
  }
});

test('clicking Restore calls only restore, never reset', () => {
  const calls = { restore: 0, reset: 0 };
  const tree = renderSettingsTree(true, { restore: () => calls.restore++, reset: () => calls.reset++ });
  const restore = findButtons(tree).find(b =>
    JSON.stringify(b.props.children).includes('Вернуть предыдущую конфигурацию'));
  assert.ok(restore);
  restore.props.onClick();
  assert.deepEqual(calls, { restore: 1, reset: 0 });
});

test('markup smoke: skin cards render with aria-pressed, no WebView2 involved', () => {
  const html = renderToStaticMarkup(React.createElement(SkinProfiles, { draft: baseConfig(), choose: () => {} }));
  assert.equal((html.match(/skin-card/g) || []).length, skinProfiles.length);
  assert.match(html, /aria-pressed="true"/);
  const tree = renderSettingsTree(false, { restore: () => {}, reset: () => {} });
  const labels = findButtons(tree).map(b => JSON.stringify(b.props.children)).join(' ');
  assert.match(labels, /Вернуть предыдущую конфигурацию/);
});
