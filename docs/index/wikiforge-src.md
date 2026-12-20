# wikiforge: src/

<!-- wiki-index:start -->
Back to the [[doc/index/wikiforge|repo map]].

## files

- `src/backlinks.js` -- Defines wikilink parsing and backlink index functions exported from a Node module.
- `src/categories.js` -- It exports functions and a constant that categorize pages by explicit field, path segment, date prefix, or Uncategorized.
- `src/journal.js` -- It exports dateForSlug and buildJournal functions that group pages by ISO date prefixes in their slugs.
- `src/pages.js` -- It exports page management functions that combine storage adapters with backlink indexing and template rendering.
- `src/server.js` -- It requires modules, defines functions to register spaces and create an HTTP server, and exports them.
- `src/share-tokens.js` -- It defines a ShareTokenStore class with methods to issue, resolve, and revoke share tokens persisted to a JSON file.
- `src/spaces.js` -- It defines functions to register, retrieve, list, and clear spaces using an in-memory Map.
- `src/templates.js` -- Defines four page templates with markdown bodies and exports functions to list, get, and render them.
- `src/wikilink-caller.js` -- It exports pageBacklinks and allBacklinks functions that query an external wikilink CLI for backlink data.
<!-- wiki-index:end -->
