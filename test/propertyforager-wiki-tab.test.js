'use strict';

// ui/propertyforager-wiki-tab.js is a browser script: it references escapeHtml/escapeAttr/
// fetchJson/renderReportMarkdown/registerPluginTabRenderer as globals defined by other
// <script> tags in agent-manager's index.html. Stub them before require() so this Node
// process's single global scope doesn't throw a ReferenceError. The stubs for fetchJson
// are overridable per test so the helper contracts can be verified in isolation.
//
// The UI file keeps its template cache at module scope, so every test that depends on an
// empty or populated cache loads a fresh copy of the module (require.cache removal).
// registerPluginTabRenderer is captured on load so the real render function, which
// builds its base URL through the non-exported wikiforgeBaseUrl() helper, can be driven
// through the module's own registration path without adding an export.

global.escapeHtml = (s) => String(s == null ? '' : s);
global.escapeAttr = (s) => String(s == null ? '' : s);
global.fetchJson = async () => { throw new Error('not stubbed for this test'); };
global.renderReportMarkdown = (s) => String(s == null ? '' : s);
global.registerPluginTabRenderer = () => {};

const test = require('node:test');
const assert = require('node:assert/strict');
const modulePath = require.resolve('../ui/propertyforager-wiki-tab.js');

// Load a fresh copy of the UI module. If onRegister is given, it receives the renderer
// that the module passes to registerPluginTabRenderer during load.
function loadFresh(onRegister) {
  delete require.cache[modulePath];
  global.registerPluginTabRenderer = onRegister || (() => {});
  try {
    return require(modulePath);
  } finally {
    global.registerPluginTabRenderer = () => {};
    delete require.cache[modulePath];
  }
}

const { ensureTemplatesCached, fetchCategories } = loadFresh();

test('ensureTemplatesCached: populates cache on first call', async () => {
  const fresh = loadFresh();
  let fetchCallCount = 0;
  global.fetchJson = async (url) => {
    fetchCallCount++;
    if (url === 'http://localhost:7421/api/templates') {
      return [{ id: 't1', label: 'Guide', description: 'A guide template' }];
    }
    throw new Error('not stubbed for this test');
  };

  await fresh.ensureTemplatesCached('http://localhost:7421');
  assert.equal(fetchCallCount, 1);

  // Second call should NOT re-fetch because the cache is now populated.
  await fresh.ensureTemplatesCached('http://localhost:7421');
  assert.equal(fetchCallCount, 1);
});

test('ensureTemplatesCached: assigns [] on fetch error and does not re-fetch', async () => {
  const fresh = loadFresh();
  let fetchCallCount = 0;
  global.fetchJson = async (url) => {
    fetchCallCount++;
    if (url === 'http://localhost:7421/api/templates') {
      throw new Error('network down');
    }
    throw new Error('not stubbed for this test');
  };

  await fresh.ensureTemplatesCached('http://localhost:7421');
  assert.equal(fetchCallCount, 1);

  // The failed fetch must have left the [] fallback in the cache, so no second fetch.
  await fresh.ensureTemplatesCached('http://localhost:7421');
  assert.equal(fetchCallCount, 1, 'should not re-fetch when cache is already populated (even with [])');
});

test('ensureTemplatesCached: does not re-fetch after cache is populated', async () => {
  const fresh = loadFresh();
  let fetchCallCount = 0;
  global.fetchJson = async (url) => {
    fetchCallCount++;
    if (url === 'http://localhost:7421/api/templates') {
      return [{ id: 't3', label: 'Ref' }];
    }
    throw new Error('not stubbed');
  };

  await fresh.ensureTemplatesCached('http://localhost:7421');
  await fresh.ensureTemplatesCached('http://localhost:7421');
  await fresh.ensureTemplatesCached('http://localhost:7421');
  assert.equal(fetchCallCount, 1, `should fetch exactly once across multiple calls, got ${fetchCallCount}`);
});

test('fetchCategories: returns the awaited fetchJson result', async () => {
  const expectedCategories = [
    { category: 'Guides', pages: [{ slug: 'g1' }] },
    { category: 'Reference', pages: [] },
  ];
  global.fetchJson = async (url) => {
    if (url === 'http://localhost:7421/api/spaces/propertyforager/categories') {
      return expectedCategories;
    }
    throw new Error('not stubbed for this test');
  };

  const result = await fetchCategories('http://localhost:7421');
  assert.deepEqual(result, expectedCategories);
});

test('fetchCategories: propagates errors from fetchJson', async () => {
  global.fetchJson = async (url) => {
    if (url === 'http://localhost:7421/api/spaces/propertyforager/categories') {
      throw new Error('boom');
    }
    throw new Error('not stubbed');
  };

  await assert.rejects(
    () => fetchCategories('http://localhost:7421'),
    { message: 'boom' },
  );
});

test('fetchCategories: uses the correct URL with WIKIFORGE_SPACE_ID', async () => {
  let capturedUrl = null;
  global.fetchJson = async (url) => {
    capturedUrl = url;
    return [];
  };

  await fetchCategories('http://localhost:7421');
  assert.equal(capturedUrl, 'http://localhost:7421/api/spaces/propertyforager/categories');
});

// Drives the real render function (captured through registerPluginTabRenderer) with a
// stubbed document and location. The base URL it fetches from is built inside
// wikiforgeBaseUrl(), which is not exported, so these assertions pin the exact
// 'http://<hostname>:7421' shape the UI actually uses.
async function renderWithHostname(hostname) {
  let render = null;
  const fresh = loadFresh((id, fn) => { render = fn; });
  assert.equal(typeof render, 'function', 'render function must be registered');

  const urls = [];
  global.fetchJson = async (url) => {
    urls.push(url);
    if (url.endsWith('/api/templates')) return [];
    if (url.endsWith('/categories')) return [];
    throw new Error('unexpected url ' + url);
  };
  const main = { innerHTML: '', querySelectorAll: () => [], querySelector: () => null };
  global.document = { getElementById: () => main };
  global.location = { hostname };
  try {
    await render();
  } finally {
    delete global.document;
    delete global.location;
  }
  void fresh;
  return urls;
}

test('render: builds the WikiForge base URL as http://<hostname>:7421 for localhost', async () => {
  const urls = await renderWithHostname('localhost');
  assert.ok(urls.includes('http://localhost:7421/api/templates'), `got ${JSON.stringify(urls)}`);
  assert.ok(
    urls.includes('http://localhost:7421/api/spaces/propertyforager/categories'),
    `got ${JSON.stringify(urls)}`,
  );
});

test('render: uses the browser hostname with port 7421 for a non-localhost host', async () => {
  const urls = await renderWithHostname('wiki.internal');
  assert.ok(urls.includes('http://wiki.internal:7421/api/templates'), `got ${JSON.stringify(urls)}`);
  assert.ok(
    urls.includes('http://wiki.internal:7421/api/spaces/propertyforager/categories'),
    `got ${JSON.stringify(urls)}`,
  );
});

test('ensureTemplatesCached: logs the swallowed fetch error via console.warn and keeps the [] fallback', async () => {
  const fresh = loadFresh();

  const originalWarn = console.warn;
  const warnCalls = [];
  console.warn = (...args) => warnCalls.push(args);
  const failure = new Error('network down');
  let fetchCallCount = 0;
  global.fetchJson = async () => {
    fetchCallCount++;
    throw failure;
  };
  try {
    await fresh.ensureTemplatesCached('http://localhost:7421');
    // Fallback [] is truthy, so the next call must not re-fetch.
    await fresh.ensureTemplatesCached('http://localhost:7421');
  } finally {
    console.warn = originalWarn;
  }

  assert.equal(warnCalls.length, 1);
  assert.equal(warnCalls[0][1], failure);
  assert.equal(fetchCallCount, 1);
});

test('ensureTemplatesCached: a successful fetch makes no console.warn or console.error call', async () => {
  const fresh = loadFresh();

  const originalWarn = console.warn;
  const originalError = console.error;
  const warnCalls = [];
  const errorCalls = [];
  console.warn = (...args) => warnCalls.push(args);
  console.error = (...args) => errorCalls.push(args);
  global.fetchJson = async (url) => {
    if (url === 'http://localhost:7421/api/templates') {
      return [{ id: 't9', label: 'Guide' }];
    }
    throw new Error('not stubbed for this test');
  };
  try {
    await fresh.ensureTemplatesCached('http://localhost:7421');
  } finally {
    console.warn = originalWarn;
    console.error = originalError;
  }

  assert.equal(warnCalls.length, 0);
  assert.equal(errorCalls.length, 0);
});

test('render: categories error writes the original panel markup via renderCategoriesError', async () => {
  let render = null;
  loadFresh((id, fn) => { render = fn; });
  const main = { innerHTML: '', querySelectorAll: () => [], querySelector: () => null };
  global.document = { getElementById: () => main };
  global.location = { hostname: 'localhost' };
  global.fetchJson = async (url) => {
    if (url.endsWith('/api/templates')) return [];
    if (url.endsWith('/categories')) throw new Error('boom');
    throw new Error('unexpected url ' + url);
  };
  try {
    await render();
  } finally {
    delete global.document;
    delete global.location;
  }
  assert.equal(
    main.innerHTML,
    '<div class="wikiforge-layout"><h3>PropertyForager Wiki</h3>\n' +
    '        <p>Could not reach WikiForge at <code>http://localhost:7421</code>: boom</p>\n' +
    '        <p>Start it with: <code>scripts/start.sh</code> from the wikiforge repo.</p></div>',
  );
});

test('render: second call with unchanged state returns early without rewriting the panel', async () => {
  let render = null;
  loadFresh((id, fn) => { render = fn; });
  let writes = 0;
  let html = '';
  const main = {
    get innerHTML() { return html; },
    set innerHTML(v) { writes++; html = v; },
    querySelectorAll: () => [],
    querySelector: (sel) => (sel === '.wikiforge-layout' && html.includes('wikiforge-layout') ? {} : null),
  };
  global.document = { getElementById: () => main };
  global.location = { hostname: 'localhost' };
  global.fetchJson = async (url) => {
    if (url.endsWith('/api/templates')) return [];
    if (url.endsWith('/categories')) return [{ category: 'Guides', pages: [{ slug: 'g1' }] }];
    throw new Error('unexpected url ' + url);
  };
  try {
    await render();
    assert.equal(writes, 1);
    await render();
    assert.equal(writes, 1, `unchanged key should return early, got ${writes} writes`);
  } finally {
    delete global.document;
    delete global.location;
  }
});

test('computeRenderKey: re-renders only when the page total across categories changes', async () => {
  let render = null;
  loadFresh((id, fn) => { render = fn; });
  let writes = 0;
  let html = '';
  let cats = [{ category: 'A', pages: [{ slug: 'a1' }, { slug: 'a2' }] }, { category: 'B', pages: [{ slug: 'b1' }] }];
  const main = {
    get innerHTML() { return html; },
    set innerHTML(v) { writes++; html = v; },
    querySelectorAll: () => [],
    querySelector: (sel) => (sel === '.wikiforge-layout' && html.includes('wikiforge-layout') ? {} : null),
  };
  global.document = { getElementById: () => main };
  global.location = { hostname: 'localhost' };
  global.fetchJson = async (url) => {
    if (url.endsWith('/api/templates')) return [];
    if (url.endsWith('/categories')) return cats;
    throw new Error('unexpected url ' + url);
  };
  try {
    await render();
    assert.equal(writes, 1);
    cats = [{ category: 'A', pages: [{ slug: 'a1' }] }, { category: 'B', pages: [{ slug: 'b1' }, { slug: 'b2' }] }];
    await render();
    assert.equal(writes, 1, 'same 3-page total across categories should keep the key and return early');
    cats = [{ category: 'A', pages: [{ slug: 'a1' }, { slug: 'a2' }, { slug: 'a3' }, { slug: 'a4' }] }, { category: 'B', pages: [{ slug: 'b1' }] }];
    await render();
    assert.equal(writes, 2, 'a 5-page total should change the key and re-render');
  } finally {
    delete global.document;
    delete global.location;
  }
});
