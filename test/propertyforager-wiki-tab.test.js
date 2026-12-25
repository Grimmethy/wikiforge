'use strict';

// ui/propertyforager-wiki-tab.js is a browser script: it references escapeHtml/escapeAttr/
// fetchJson/renderReportMarkdown/registerPluginTabRenderer as globals defined by other
// <script> tags in agent-manager's index.html. Stub them before require() so this Node
// process's single global scope doesn't throw a ReferenceError. The stubs for fetchJson
// are overridable per test so the helper contracts can be verified in isolation.

global.escapeHtml = (s) => String(s == null ? '' : s);
global.escapeAttr = (s) => String(s == null ? '' : s);
global.fetchJson = async () => { throw new Error('not stubbed for this test'); };
global.renderReportMarkdown = (s) => String(s == null ? '' : s);
global.registerPluginTabRenderer = () => {};

const test = require('node:test');
const assert = require('node:assert/strict');
const { ensureTemplatesCached, fetchCategories } = require('../ui/propertyforager-wiki-tab.js');

test('ensureTemplatesCached: populates cache on first call', async () => {
  let fetchCallCount = 0;
  global.fetchJson = async (url) => {
    fetchCallCount++;
    if (url === 'http://localhost:7421/api/templates') {
      return [{ id: 't1', label: 'Guide', description: 'A guide template' }];
    }
    throw new Error('not stubbed for this test');
  };

  await ensureTemplatesCached('http://localhost:7421');
  assert.equal(fetchCallCount, 1);

  // Second call should NOT re-fetch because the cache is now populated.
  await ensureTemplatesCached('http://localhost:7421');
  assert.equal(fetchCallCount, 1);
});

test('ensureTemplatesCached: assigns [] on fetch error', async () => {
  global.fetchJson = async (url) => {
    if (url === 'http://localhost:7421/api/templates') {
      throw new Error('network down');
    }
    throw new Error('not stubbed for this test');
  };

  await ensureTemplatesCached('http://localhost:7421');

  let fetchCallCount = 1;
  global.fetchJson = async (url) => {
    fetchCallCount++;
    if (url === 'http://localhost:7421/api/templates') {
      return [{ id: 't2' }];
    }
    throw new Error('not stubbed');
  };
  await ensureTemplatesCached('http://localhost:7421');
  assert.equal(fetchCallCount, 1, 'should not re-fetch when cache is already populated (even with [])');
});

test('ensureTemplatesCached: does not re-fetch after cache is populated', async () => {
  let fetchCallCount = 0;
  global.fetchJson = async (url) => {
    fetchCallCount++;
    if (url === 'http://localhost:7421/api/templates') {
      return [{ id: 't3', label: 'Ref' }];
    }
    throw new Error('not stubbed');
  };

  await ensureTemplatesCached('http://localhost:7421');
  await ensureTemplatesCached('http://localhost:7421');
  await ensureTemplatesCached('http://localhost:7421');
  assert.ok(fetchCallCount <= 1, `should fetch at most once across multiple calls, got ${fetchCallCount}`);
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

test('ensureTemplatesCached: logs the swallowed fetch error via console.warn and keeps the [] fallback', async () => {
  const modulePath = require.resolve('../ui/propertyforager-wiki-tab.js');
  delete require.cache[modulePath];
  const fresh = require(modulePath);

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
    delete require.cache[modulePath];
  }

  assert.equal(warnCalls.length, 1);
  assert.equal(warnCalls[0][1], failure);
  assert.equal(fetchCallCount, 1);
});

test('ensureTemplatesCached: a successful fetch makes no console.warn or console.error call', async () => {
  const modulePath = require.resolve('../ui/propertyforager-wiki-tab.js');
  delete require.cache[modulePath];
  const fresh = require(modulePath);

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
    delete require.cache[modulePath];
  }

  assert.equal(warnCalls.length, 0);
  assert.equal(errorCalls.length, 0);
});
