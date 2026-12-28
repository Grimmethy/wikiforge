'use strict';

// Golden + fetch-count tests for renderAgentManagerWikiTab. The module registers its
// renderer via registerPluginTabRenderer, so each test reloads the module fresh and
// captures the renderer. fetchJson and document are stubbed; no live server is reached.

global.escapeHtml = (s) => String(s == null ? '' : s);
global.escapeAttr = (s) => String(s == null ? '' : s);
global.renderReportMarkdown = (s) => String(s == null ? '' : s);
global.location = { hostname: 'localhost' };

const test = require('node:test');
const assert = require('node:assert/strict');
const path = require('node:path');
const MODULE = path.join(__dirname, '..', 'ui', 'agent-manager-wiki-tab.js');

const BASE = 'http://localhost:7421';
const CATEGORIES = [{ category: 'Concepts', pages: [{ slug: 'Concepts/a', title: 'Page A', fields: {}, backlinks: [] }] }];
const TEMPLATES = [{ id: 'guide', label: 'Guide', description: 'A guide' }];

function loadRenderer() {
  delete require.cache[require.resolve(MODULE)];
  let captured = null;
  global.registerPluginTabRenderer = (name, fn) => { captured = fn; };
  require(MODULE);
  global.registerPluginTabRenderer = () => {};
  return captured;
}

function installEnv(fetchImpl) {
  const main = { innerHTML: '', querySelectorAll: () => [], querySelector: () => null };
  global.document = { getElementById: (id) => (id === 'main' ? main : null) };
  const calls = [];
  global.fetchJson = async (url) => {
    calls.push(url);
    return fetchImpl(url);
  };
  return { main, calls };
}

function fixtureFetch(url) {
  if (url === `${BASE}/api/templates`) return TEMPLATES;
  if (url === `${BASE}/api/spaces/agent-manager/categories`) return CATEGORIES;
  throw new Error('unexpected url ' + url);
}

function categoriesFailFetch(url) {
  if (url === `${BASE}/api/templates`) return TEMPLATES;
  if (url === `${BASE}/api/spaces/agent-manager/categories`) throw new Error('boom');
  throw new Error('unexpected url ' + url);
}

test('golden: renders main.innerHTML from a fixed fixture', async () => {
  const render = loadRenderer();
  const { main } = installEnv(fixtureFetch);
  await render();
  assert.equal(main.innerHTML, GOLDEN_HTML);
});

test('golden: category fetch failure writes the fallback markup and returns', async () => {
  const render = loadRenderer();
  const { main } = installEnv(categoriesFailFetch);
  await render();
  assert.equal(main.innerHTML, FALLBACK_HTML);
});

test('fetch count: templates fetched once, categories fetched each render', async () => {
  const render = loadRenderer();
  const { calls } = installEnv(fixtureFetch);
  await render();
  await render();
  assert.deepEqual(calls, [
    `${BASE}/api/templates`,
    `${BASE}/api/spaces/agent-manager/categories`,
    `${BASE}/api/spaces/agent-manager/categories`,
  ]);
});

test('fetch count: category failure still fetches templates once and no sidebar request follows', async () => {
  const render = loadRenderer();
  const { calls } = installEnv(categoriesFailFetch);
  await render();
  assert.deepEqual(calls, [
    `${BASE}/api/templates`,
    `${BASE}/api/spaces/agent-manager/categories`,
  ]);
});

const GOLDEN_HTML = '\n' +
  '      <div class="wikiforge-layout" style="display:flex;gap:16px;align-items:flex-start">\n' +
  '        <div style="flex:0 0 280px;max-height:calc(100vh - 160px);overflow:auto"><div class="wikiforge-sidebar"><div class="wikiforge-home-link"><a href="#" data-wikiforge-slug="home">🏠 Home</a></div><button type="button" data-wikiforge-new-page>+ New page</button><details class="wikiforge-category" data-wikiforge-toggle-key="cat:Concepts">\n' +
  '          <summary>Concepts (1)</summary>\n' +
  '          <ul class="wikiforge-page-list"><li><a href="#" data-wikiforge-slug="Concepts/a">Page A</a></li></ul>\n' +
  '        </details></div></div>\n' +
  '        <div style="flex:1;max-height:calc(100vh - 160px);overflow:auto"><div class="wikiforge-page-detail"><em>Select a page from the sidebar.</em></div></div>\n' +
  '      </div>';
const FALLBACK_HTML = '<div class="wikiforge-layout"><h3>Agent Manager Wiki</h3>\n' +
  '        <p>Could not reach WikiForge at <code>http://localhost:7421</code>: boom</p>\n' +
  '        <p>Start it with: <code>scripts/start.sh</code> from the wikiforge repo.</p></div>';
