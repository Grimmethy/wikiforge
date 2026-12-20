# wikiforge: root folder

<!-- wiki-index:start -->
Back to the [[doc/index/wikiforge|repo map]].

## package

- `package-lock.json` -- It defines a wikiforge package depending on a local agent-manager dependency.
- `package.json` -- It defines a private Node.js package named wikiforge with a start script, test script, and a local dependency on agent-manager.

## register

- `register-am-wiki.js` -- It exports an empty object and comments explain a second registerPath for the Agent Manager Wiki tab.
- `register-propertyforager-wiki.js` -- It exports an empty object and comments explain why a distinct registerPath is needed for the PropertyForager Wiki tab.
- `register-wikiforge-wiki.js` -- It exports an empty object and comments about three registerPath entries resolving to a shared ui directory.
- `register.js` -- It exports an empty object and explains that WikiForge is a standalone service embedding tabs via agent-manager.

## other

- `.gitignore` -- Excludes node_modules, share-tokens.json, and wikilink/target/ from version control.
- `README.md` -- WikiForge is a headless wiki service for embedding wikilinked markdown into other projects.
<!-- wiki-index:end -->
