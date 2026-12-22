# wikiforge: root folder

<!-- wiki-index:start -->
Back to the [[doc/index/wikiforge|repo map]].

## package

- `package-lock.json` -- It defines a wikiforge package depending on a local agent-manager dependency.
- `package.json` -- Declares a wikiforge package with a start script and a file dependency on agent-manager.

## register

- `register-am-wiki.js` -- It exports an empty object and comments explain a second registerPath for the Agent Manager Wiki tab.
- `register-propertyforager-wiki.js` -- It exports an empty object and comments explain why a distinct registerPath is needed for the PropertyForager Wiki tab.
- `register-wikiforge-wiki.js` -- It exports an empty object and comments about three registerPath entries resolving to a shared ui directory.
- `register.js` -- It exports an empty object and explains that WikiForge is a standalone service embedding tabs via agent-manager.

## other

- `.gitignore` -- Excludes node_modules, share-tokens.json, and wikilink/target/ from version control.
- `LICENSE` -- Grants MIT license to the software under Grimmethy copyright dated 2026.
- `README.md` -- WikiForge is a headless wiki service with pluggable storage, wikilink resolution, and a Rust command-line tool.
<!-- wiki-index:end -->
