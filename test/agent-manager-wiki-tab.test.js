'use strict';

// ui/agent-manager-wiki-tab.js is secondbrain-tab.js's sibling (see that file's own
// header comment for why they're two separate files rather than one shared module).
// Same stubbing approach as test/secondbrain-tab.test.js.

global.escapeHtml = (s) => String(s == null ? '' : s);
global.escapeAttr = (s) => String(s == null ? '' : s);
global.fetchJson = async () => { throw new Error('not stubbed for this test'); };
global.renderReportMarkdown = (s) => String(s == null ? '' : s);
global.registerPluginTabRenderer = () => {};

const test = require('node:test');
const assert = require('node:assert/strict');
const { groupIntoCategories, wikiforgeCategoryFor, wikiforgeDateFor, wikiforgeSlugify } = require('../ui/agent-manager-wiki-tab.js');

test('wikiforgeCategoryFor: mirrors src/categories.js exactly -- explicit field wins', () => {
  assert.equal(wikiforgeCategoryFor({ slug: 'x', fields: { category: 'Special' } }), 'Special');
});

test('wikiforgeCategoryFor: falls back to the top-level folder', () => {
  assert.equal(wikiforgeCategoryFor({ slug: 'Pipeline/a', fields: {} }), 'Pipeline');
});

test('wikiforgeCategoryFor: bare date-prefixed slug is Journal', () => {
  assert.equal(wikiforgeCategoryFor({ slug: '2026-09-26-x', fields: {} }), 'Journal');
});

test('wikiforgeCategoryFor: no signal at all is Uncategorized', () => {
  assert.equal(wikiforgeCategoryFor({ slug: 'note', fields: {} }), 'Uncategorized');
});

test('wikiforgeDateFor: extracts the date from a nested or bare slug', () => {
  assert.equal(wikiforgeDateFor('Journal/2026-09-26-x'), '2026-09-26');
  assert.equal(wikiforgeDateFor('no-date-here'), null);
});

test('groupIntoCategories: groups and sorts, Uncategorized always last', () => {
  const pages = [
    { slug: 'Pipeline/a', fields: {} },
    { slug: 'Concepts/b', fields: {} },
    { slug: 'no-signal', fields: {} },
  ];
  const grouped = groupIntoCategories(pages);
  assert.deepEqual(grouped.map((g) => g.category), ['Concepts', 'Pipeline', 'Uncategorized']);
});

test('groupIntoCategories: Uncategorized stays last even when a category sorts after it', () => {
  const pages = [
    { slug: 'no-signal', fields: {} },
    { slug: 'Zebra/z', fields: {} },
    { slug: 'Concepts/b', fields: {} },
  ];
  const grouped = groupIntoCategories(pages);
  assert.deepEqual(grouped.map((g) => g.category), ['Concepts', 'Zebra', 'Uncategorized']);
});

test('wikiforgeCategoryFor: a date that is not a leading prefix is not Journal', () => {
  assert.equal(wikiforgeCategoryFor({ slug: 'note-2026-09-26', fields: {} }), 'Uncategorized');
});

test('wikiforgeDateFor: a date embedded mid-segment is not extracted', () => {
  assert.equal(wikiforgeDateFor('note-2026-09-26'), null);
});

test('wikiforgeSlugify: matches the vault-friendly slug shape (lowercase, hyphenated, trimmed)', () => {
  assert.equal(wikiforgeSlugify('  My New Guide!! '), 'my-new-guide');
});

test('renderAgentManagerWikiTab: re-renders when another tab took over #main, and still skips when unchanged', async () => {
  const fs = require('node:fs');
  const path = require('node:path');
  const vm = require('node:vm');
  const src = fs.readFileSync(path.join(__dirname, '..', 'ui', 'agent-manager-wiki-tab.js'), 'utf8');
  const main = {
    innerHTML: '',
    querySelector(sel) {
      if (!sel.startsWith('.wikiforge-layout')) return null;
      const m = /data-wikiforge-tab="([^"]+)"/.exec(sel);
      if (m) return this.innerHTML.includes(`data-wikiforge-tab="${m[1]}"`) ? {} : null;
      return this.innerHTML.includes('wikiforge-layout') ? {} : null;
    },
    querySelectorAll() { return []; },
  };
  const sandbox = {
    console,
    location: { hostname: 'localhost' },
    document: { getElementById: (id) => (id === 'main' ? main : null) },
    escapeHtml: (s) => String(s == null ? '' : s),
    escapeAttr: (s) => String(s == null ? '' : s),
    renderReportMarkdown: (s) => String(s == null ? '' : s),
    registerPluginTabRenderer: (id, fn) => { sandbox.renderer = fn; },
    fetchJson: async (url) => {
      if (url.endsWith('/categories')) return [{ category: 'Pipeline', pages: [{ slug: 'Pipeline/a', title: 'A', fields: {} }] }];
      if (url.endsWith('/templates')) return [];
      throw new Error('unexpected ' + url);
    },
  };
  vm.createContext(sandbox);
  vm.runInContext(src, sandbox);
  const render = sandbox.renderer;
  assert.equal(typeof render, 'function');

  await render();
  assert.ok(main.innerHTML.includes('wikiforge-sidebar'));

  // Same tab, nothing changed: the cached key still skips the re-render.
  main.innerHTML += '<!--sentinel-->';
  await render();
  assert.ok(main.innerHTML.includes('<!--sentinel-->'), 'unchanged state must still skip');

  // Another tab (SecondBrain) takes over #main, then the user comes back.
  main.innerHTML = '<div class="wikiforge-layout" data-wikiforge-tab="secondbrain"><h3>SecondBrain</h3></div>';
  await render();
  assert.ok(main.innerHTML.includes('wikiforge-sidebar'), 'returning must re-render this tab');
  assert.ok(!main.innerHTML.includes('SecondBrain'), 'no stale content from the other tab');
});
