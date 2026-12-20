'use strict';

// Asks the shared wikilink command (wikilink/src/cli.rs) who links to a space's pages, so WikiForge does not have
// to parse links itself. Every function here either answers in the old shape (array of source page slugs) or throws
// an Error whose message says why it could not; pages.js then keeps the old src/backlinks.js path.
//
// Configuration, read at call time (no defaults: unset means not configured):
//   WIKIFORGE_WIKILINK_BIN       the wikilink program
//   WIKIFORGE_WIKILINK_REGISTRY  the slug registry file the command reads
//   WIKIFORGE_WIKILINK_ROOTS     <kind>=<folder> entries, separated like PATH (":")

const fs = require('fs');
const path = require('path');
const { execFile } = require('child_process');

function readConfig(env = process.env) {
  const bin = env.WIKIFORGE_WIKILINK_BIN;
  const registry = env.WIKIFORGE_WIKILINK_REGISTRY;
  const roots = (env.WIKIFORGE_WIKILINK_ROOTS || '')
    .split(path.delimiter)
    .filter(Boolean)
    .map((entry) => {
      const eq = entry.indexOf('=');
      return { kind: entry.slice(0, eq), dir: entry.slice(eq + 1), ok: eq > 0 && eq < entry.length - 1 };
    });
  if (!bin || !registry || roots.length === 0) throw new Error('not configured');
  if (roots.some((r) => !r.ok)) throw new Error('not configured: WIKIFORGE_WIKILINK_ROOTS needs <kind>=<folder> entries');
  return { bin, registry, roots };
}

function realDir(dir) {
  try {
    return fs.realpathSync(dir);
  } catch {
    return null;
  }
}

// Returns slug -> page id (<kind>/<path under that kind's folder>) for a space stored in folder `spaceRoot`.
function pageIdMaker(spaceRoot, config) {
  const space = spaceRoot ? realDir(spaceRoot) : null;
  const holding = config.roots
    .map((r) => ({ kind: r.kind, real: realDir(r.dir) }))
    .filter((r) => space && r.real)
    .map((r) => ({ kind: r.kind, rel: path.relative(r.real, space) }))
    .filter((r) => r.rel !== '..' && !r.rel.startsWith(`..${path.sep}`) && !path.isAbsolute(r.rel))
    .sort((a, b) => a.rel.length - b.rel.length)[0]; // shortest remainder = deepest root
  if (!holding) throw new Error('space is not on disk under a configured root');
  return (slug) => [holding.kind, ...holding.rel.split(path.sep), `${slug}.md`].filter(Boolean).join('/');
}

// Runs one backlinks call and returns the parsed answer. Exit codes and the {"ok":false,"error":...} line are
// the command's own; a partial answer (something under "unreadable") counts as a failure.
function runBacklinks(config, tail, reader) {
  const args = ['--registry', config.registry];
  for (const r of config.roots) args.push('--root', `${r.kind}=${r.dir}`);
  if (reader) args.push('--reader', reader);
  args.push('backlinks', ...tail);
  return new Promise((resolve, reject) => {
    // maxBuffer: the --all answer grows with the wiki, so no size cap is set here.
    execFile(config.bin, args, { maxBuffer: Infinity }, (err, stdout) => {
      let answer = null;
      try {
        answer = JSON.parse(stdout);
      } catch {
        // handled below: no readable answer
      }
      if (answer && answer.ok === false) return reject(new Error(`command answered ${answer.error}`));
      if (err) return reject(new Error(`command failed (${err.code || err.signal})`));
      if (!answer || answer.ok !== true || !answer.backlinks) return reject(new Error('command gave no readable answer'));
      if (!Array.isArray(answer.unreadable) || answer.unreadable.length) {
        return reject(new Error('command could not read every page'));
      }
      return resolve(answer);
    });
  });
}

// The linking pages that belong to this space, as slugs, once each, in the space's own listing order.
function sourceSlugs(links, spaceSlugs, pageId) {
  if (!Array.isArray(links)) throw new Error('command gave no readable answer');
  const linking = new Set(links.map((l) => l.page));
  return spaceSlugs.filter((s) => linking.has(pageId(s)));
}

/**
 * @returns {Promise<string[]>} slugs of this space's pages that link to `slug` (empty is a valid answer)
 */
async function pageBacklinks(spaceRoot, slug, spaceSlugs, { reader } = {}) {
  const config = readConfig();
  const pageId = pageIdMaker(spaceRoot, config);
  const answer = await runBacklinks(config, ['--page', pageId(slug)], reader);
  return sourceSlugs(answer.backlinks, spaceSlugs, pageId);
}

// The registry's saved form (Registry::to_text): "S<TAB>slug<TAB>page" lines. --all is keyed by registry slug,
// so this is needed to know which key belongs to which page.
function registrySlugsByPage(file) {
  let text;
  try {
    text = fs.readFileSync(file, 'utf8');
  } catch (err) {
    throw new Error(`registry unreadable (${err.code})`);
  }
  const byPage = new Map();
  for (const line of text.split(/\r?\n/)) {
    const [record, slug, page] = line.split('\t');
    if (record === 'S') byPage.set(page, slug);
  }
  return byPage;
}

/**
 * One command call for the whole space.
 * @returns {Promise<Map<string, string[]>>} page slug -> linking slugs. A page the registry does not know has NO
 * entry (the command cannot answer for it); a known page nobody links to has an empty list.
 */
async function allBacklinks(spaceRoot, spaceSlugs, { reader } = {}) {
  const config = readConfig();
  const pageId = pageIdMaker(spaceRoot, config);
  const answer = await runBacklinks(config, ['--all'], reader);
  const registry = registrySlugsByPage(config.registry);
  const out = new Map();
  for (const slug of spaceSlugs) {
    const key = registry.get(pageId(slug));
    if (key && Object.hasOwn(answer.backlinks, key)) out.set(slug, sourceSlugs(answer.backlinks[key], spaceSlugs, pageId));
  }
  return out;
}

module.exports = { pageBacklinks, allBacklinks, readConfig };
