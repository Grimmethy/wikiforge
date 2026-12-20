'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { execFileSync } = require('child_process');
const { registerSpace, _clearAllSpaces } = require('../src/spaces');
const { GitMarkdownAdapter } = require('../src/storage/git-markdown-adapter');
const pages = require('../src/pages');

const VARS = ['WIKIFORGE_WIKILINK_BIN', 'WIKIFORGE_WIKILINK_REGISTRY', 'WIKIFORGE_WIKILINK_ROOTS'];

// A vault folder holding the space in vault/notes, a registry, and a stub command that records its arguments and
// prints whatever the test put in answer.json. The page bodies link a -> b, so the OLD code answers b: ['a'].
function setup(t, { answer, exit = 0, spaceDir = 'notes' } = {}) {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'wikilink-caller-'));
  const vault = path.join(tmp, 'vault');
  const space = path.join(vault, spaceDir);
  fs.mkdirSync(path.join(space, 'sub'), { recursive: true });
  fs.writeFileSync(path.join(space, 'a.md'), 'see [[b]]');
  fs.writeFileSync(path.join(space, 'b.md'), 'plain');
  fs.writeFileSync(path.join(space, 'sub', 'c.md'), 'plain');
  const registry = path.join(tmp, 'registry.tsv');
  const id = (p) => path.posix.join('vault', spaceDir, p);
  fs.writeFileSync(registry, `S\tvault/a\t${id('a.md')}\nS\tvault/bee\t${id('b.md')}\nS\tvault/cee\t${id('sub/c.md')}\n`);
  const bin = path.join(tmp, 'stub');
  fs.writeFileSync(
    bin,
    `#!${process.execPath}
const fs = require('fs');
fs.appendFileSync(${JSON.stringify(path.join(tmp, 'calls'))}, JSON.stringify(process.argv.slice(2)) + '\\n');
process.stdout.write(fs.readFileSync(${JSON.stringify(path.join(tmp, 'answer.json'))}, 'utf8'));
process.exit(${exit});
`,
    { mode: 0o755 },
  );
  fs.writeFileSync(path.join(tmp, 'answer.json'), typeof answer === 'string' ? answer : JSON.stringify(answer || {}));

  const before = VARS.map((v) => process.env[v]);
  process.env.WIKIFORGE_WIKILINK_BIN = bin;
  process.env.WIKIFORGE_WIKILINK_REGISTRY = registry;
  process.env.WIKIFORGE_WIKILINK_ROOTS = `vault=${vault}`;
  const log = t.mock.method(console, 'error', () => {});
  _clearAllSpaces();
  registerSpace('s', new GitMarkdownAdapter(space));
  t.after(() => {
    VARS.forEach((v, i) => (before[i] === undefined ? delete process.env[v] : (process.env[v] = before[i])));
    fs.rmSync(tmp, { recursive: true, force: true });
  });
  return {
    tmp,
    vault,
    space,
    registry,
    id,
    lines: () => log.mock.calls.map((c) => String(c.arguments[0])),
    calls: () =>
      fs.existsSync(path.join(tmp, 'calls'))
        ? fs.readFileSync(path.join(tmp, 'calls'), 'utf8').trim().split('\n').map((l) => JSON.parse(l))
        : [],
  };
}

const link = (page) => ({ page, slug: null, kind: 'vault', line: 1 });
const ok = (backlinks, unreadable = []) => ({ ok: true, backlinks, unreadable });
const byId = (list) => Object.fromEntries(list.map((p) => [p.slug, p.backlinks]));

test('page: the command answer replaces the old one, as space slugs, once each, in listing order', async (t) => {
  const s = setup(t, {
    answer: ok([link('vault/notes/sub/c.md'), link('vault/notes/a.md'), link('vault/notes/a.md'), link('vault/elsewhere.md')]),
  });
  const page = await pages.getPageWithBacklinks('s', 'b');
  assert.deepEqual(page.backlinks, ['a', 'sub/c']);
  assert.deepEqual(s.calls(), [
    ['--registry', s.registry, '--root', `vault=${s.vault}`, 'backlinks', '--page', 'vault/notes/b.md'],
  ]);
  assert.deepEqual(s.lines(), []);
});

test('page: an empty list from the command is an answer, not a failure', async (t) => {
  const s = setup(t, { answer: ok([]) });
  assert.deepEqual((await pages.getPageWithBacklinks('s', 'b')).backlinks, []);
  assert.deepEqual(s.lines(), []);
});

test('page: a reader given by the caller is passed on', async (t) => {
  const s = setup(t, { answer: ok([]) });
  await pages.getPageWithBacklinks('s', 'b', { reader: 'none' });
  await pages.listPagesWithBacklinks('s', { reader: 'invited' });
  assert.deepEqual(s.calls().map((c) => c[c.indexOf('--reader') + 1]), ['none', 'invited']);
});

test('list: one --all call, keyed back to pages through the registry', async (t) => {
  const s = setup(t, {
    answer: ok({ 'vault/a': [link('vault/notes/b.md')], 'vault/bee': [], 'vault/cee': [link('vault/notes/a.md')] }),
  });
  assert.deepEqual(byId(await pages.listPagesWithBacklinks('s')), { a: ['b'], b: [], 'sub/c': ['a'] });
  assert.equal(s.calls().length, 1);
  assert.deepEqual(s.calls()[0].slice(-2), ['backlinks', '--all']);
  assert.deepEqual(s.lines(), []);
});

test('list: a page the registry does not know keeps the old answer, with one line', async (t) => {
  const s = setup(t, { answer: ok({ 'vault/a': [] }) });
  fs.writeFileSync(s.registry, `S\tvault/a\t${s.id('a.md')}\n`);
  assert.deepEqual(byId(await pages.listPagesWithBacklinks('s')), { a: [], b: ['a'], 'sub/c': [] });
  assert.deepEqual(s.lines(), ['backlinks fallback: space=s list: 2 page(s) not in the registry']);
});

const failures = [
  ['the command says ok:false', { answer: { ok: false, error: 'unknown-slug' }, exit: 1 }, 'command answered unknown-slug'],
  ['the command exits non-zero with no answer', { answer: 'boom', exit: 3 }, 'command failed (3)'],
  ['a non-zero exit beside a good-looking answer', { answer: ok({}), exit: 1 }, 'command failed (1)'],
  ['the answer is not JSON', { answer: 'boom' }, 'command gave no readable answer'],
  ['the answer has no backlinks', { answer: { ok: true, unreadable: [] } }, 'command gave no readable answer'],
  ['something could not be read', { answer: ok([], ['/x']) }, 'command could not read every page'],
  ['the answer is not marked ok', { answer: { backlinks: [], unreadable: [] } }, 'command gave no readable answer'],
];

for (const [name, options, reason] of failures) {
  test(`fallback when ${name}: old answer and one line, for a page and for the list`, async (t) => {
    const s = setup(t, options);
    assert.deepEqual((await pages.getPageWithBacklinks('s', 'b')).backlinks, ['a']);
    assert.deepEqual(s.lines(), [`backlinks fallback: space=s page=b: ${reason}`]);
    assert.deepEqual(byId(await pages.listPagesWithBacklinks('s')).b, ['a']);
    assert.deepEqual(s.lines().slice(1), [`backlinks fallback: space=s list: ${reason}`]);
  });
}

async function assertOldWithout(t, change, reason) {
  const s = setup(t, { answer: ok([]) });
  change(s);
  assert.deepEqual((await pages.getPageWithBacklinks('s', 'b')).backlinks, ['a']);
  assert.deepEqual(byId(await pages.listPagesWithBacklinks('s')).b, ['a']);
  assert.equal(s.lines().length, 2);
  assert.ok(s.lines().every((l) => l.startsWith('backlinks fallback: ') && l.includes(reason)), s.lines().join('\n'));
  assert.deepEqual(s.calls(), []);
}

for (const name of VARS) {
  test(`fallback when ${name} is unset: not configured, command not run`, async (t) => {
    await assertOldWithout(t, () => delete process.env[name], 'not configured');
  });
}

test('fallback when a root entry has no kind', async (t) => {
  await assertOldWithout(t, (s) => (process.env.WIKIFORGE_WIKILINK_ROOTS = s.vault), '<kind>=<folder>');
});

test('fallback when the space is not under a configured root (a sibling with a longer name does not count)', async (t) => {
  await assertOldWithout(
    t,
    (s) => {
      fs.mkdirSync(path.join(s.tmp, 'vau'));
      process.env.WIKIFORGE_WIKILINK_ROOTS = `vault=${path.join(s.tmp, 'vau')}${path.delimiter}doc=${path.join(s.space, 'sub')}`;
    },
    'not on disk under a configured root',
  );
});

test('fallback when the program is missing', async (t) => {
  const s = setup(t, {});
  process.env.WIKIFORGE_WIKILINK_BIN = path.join(s.tmp, 'no-such-program');
  assert.deepEqual((await pages.getPageWithBacklinks('s', 'b')).backlinks, ['a']);
  assert.deepEqual(s.lines(), ['backlinks fallback: space=s page=b: command failed (ENOENT)']);
});

test('page ids: the deepest configured root wins, and a symlinked root is followed', async (t) => {
  const s = setup(t, { answer: ok([]) });
  const alias = path.join(s.tmp, 'alias');
  fs.symlinkSync(s.space, alias);
  process.env.WIKIFORGE_WIKILINK_ROOTS = [`vault=${s.vault}`, `doc=${alias}`].join(path.delimiter);
  await pages.getPageWithBacklinks('s', 'sub/c');
  assert.equal(s.calls()[0].at(-1), 'doc/sub/c.md');
});

// Against the real command, when it has been built (cargo build in wikilink/).
const REAL = path.join(__dirname, '..', 'wikilink', 'target', 'debug', 'wikilink');

test('real command: page and list answers on a temp folder', { skip: !fs.existsSync(REAL) && 'wikilink is not built' }, async (t) => {
  const s = setup(t, {});
  fs.writeFileSync(path.join(s.space, 'a.md'), 'see [[b]] and [[b]]');
  fs.writeFileSync(path.join(s.space, 'sub', 'c.md'), 'also [[vault/notes/b]]');
  execFileSync(REAL, ['--root', `vault=${s.vault}`, '--out', s.registry, 'registry-build']);
  process.env.WIKIFORGE_WIKILINK_BIN = REAL;
  assert.deepEqual((await pages.getPageWithBacklinks('s', 'b')).backlinks, ['a', 'sub/c']);
  assert.deepEqual(byId(await pages.listPagesWithBacklinks('s')), { a: [], b: ['a', 'sub/c'], 'sub/c': [] });
  assert.deepEqual(s.lines(), []);
});
