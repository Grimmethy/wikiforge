'use strict';

// ui/wikiforge-wiki-tab.js is the WikiForge Wiki space's dashboard tab. Its pure helpers
// are exported via the Node-only module.exports guard; the browser-only parts need
// globals stubbed before the module loads (same approach as
// test/agent-manager-wiki-tab.test.js).

global.escapeHtml = (s) => String(s == null ? '' : s);
global.escapeAttr = (s) => String(s == null ? '' : s);
global.fetchJson = async () => { throw new Error('not stubbed for this test'); };
global.renderReportMarkdown = (s) => String(s == null ? '' : s);
global.registerPluginTabRenderer = () => {};

const test = require('node:test');
const assert = require('node:assert/strict');
const { groupIntoCategories, wikiforgeCategoryFor, wikiforgeDateFor, wikiforgeSlugify } = require('../ui/wikiforge-wiki-tab.js');

test('wikiforgeCategoryFor: an explicit category wins and is trimmed', () => {
  assert.equal(wikiforgeCategoryFor({ slug: 'x', fields: { category: '  Ops  ' } }), 'Ops');
});

test('wikiforgeCategoryFor: a whitespace-only category falls through to the folder rule', () => {
  assert.equal(wikiforgeCategoryFor({ slug: 'docs/x', fields: { category: '   ' } }), 'docs');
});

test('wikiforgeCategoryFor: the top-level folder is used for a nested slug', () => {
  assert.equal(wikiforgeCategoryFor({ slug: 'docs/x', fields: {} }), 'docs');
  assert.equal(wikiforgeCategoryFor({ slug: 'a/b/c', fields: {} }), 'a');
});

test('wikiforgeCategoryFor: a leading slash (slashIdx 0) does not use the folder rule', () => {
  assert.equal(wikiforgeCategoryFor({ slug: '/x', fields: {} }), 'Uncategorized');
});

test('wikiforgeCategoryFor: a date-prefixed slug with no folder is Journal', () => {
  assert.equal(wikiforgeCategoryFor({ slug: '2026-03-04-note', fields: {} }), 'Journal');
});

test('wikiforgeCategoryFor: a date-prefixed slug inside a folder uses the folder', () => {
  assert.equal(wikiforgeCategoryFor({ slug: 'Pipeline/2026-03-04', fields: {} }), 'Pipeline');
});

test('wikiforgeCategoryFor: no signal at all is Uncategorized', () => {
  assert.equal(wikiforgeCategoryFor({ slug: 'note', fields: {} }), 'Uncategorized');
});

test('wikiforgeDateFor: extracts the date at the start of a slug', () => {
  assert.equal(wikiforgeDateFor('2026-03-04-note'), '2026-03-04');
});

test('wikiforgeDateFor: extracts the date after a slash', () => {
  assert.equal(wikiforgeDateFor('docs/2026-03-04'), '2026-03-04');
});

test('wikiforgeDateFor: a date embedded mid-word does not match', () => {
  assert.equal(wikiforgeDateFor('x2026-03-04'), null);
});

test('wikiforgeDateFor: no date returns null', () => {
  assert.equal(wikiforgeDateFor('no-date-here'), null);
});

test('groupIntoCategories: Uncategorized is always last, even if it sorts earlier alphabetically', () => {
  const pages = [
    { slug: 'Zeta/a', fields: {} },
    { slug: 'no-signal', fields: {} },
  ];
  const grouped = groupIntoCategories(pages);
  assert.deepEqual(grouped.map((g) => g.category), ['Zeta', 'Uncategorized']);
});

test('groupIntoCategories: other categories sort by localeCompare', () => {
  const pages = [
    { slug: 'Pipeline/a', fields: {} },
    { slug: 'Concepts/b', fields: {} },
    { slug: 'no-signal', fields: {} },
  ];
  const grouped = groupIntoCategories(pages);
  assert.deepEqual(grouped.map((g) => g.category), ['Concepts', 'Pipeline', 'Uncategorized']);
});

test('wikiforgeSlugify: lowercases, hyphenates non-alphanumeric runs, and strips edge dashes', () => {
  assert.equal(wikiforgeSlugify('Hello World!'), 'hello-world');
});

test('wikiforgeSlugify: collapses runs and strips leading and trailing dashes', () => {
  assert.equal(wikiforgeSlugify('  --A  B--  '), 'a-b');
});
