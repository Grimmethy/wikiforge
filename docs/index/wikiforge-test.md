# wikiforge: test/

<!-- wiki-index:start -->
Back to the [[doc/index/wikiforge|repo map]].

## wiki

- `test/wiki-home-gate.test.js` -- Tests isHomePipeline and task minting for wiki transcript extraction and page promotion against a home pipeline directory.
- `test/wiki-page-promote-registration.test.js` -- Tests that wiki_page_promote registers as advisoryProse so a one-word CONFIRMED verdict is not blocked.

## other

- `test/agent-manager-wiki-tab.test.js` -- Tests wikiforgeCategoryFor, wikiforgeDateFor, wikiforgeSlugify, groupIntoCategories, and renderAgentManagerWikiTab behaviors.
- `test/backlinks.test.js` -- Tests for extractOutgoingLinks, slugify, and buildBacklinkIndex functions in the backlinks module.
- `test/categories.test.js` -- Tests for categoryForPage and buildCategoryIndex functions covering explicit categories, path fallbacks, date prefixes, and sorting.
- `test/docs-plan-avoidance.test.js` -- It tests that two markdown files exist with required sections and references to code files.
- `test/git-markdown-adapter.test.js` -- Tests the GitMarkdownAdapter against a temporary git repository for CRUD operations.
- `test/journal.test.js` -- Tests for dateForSlug and buildJournal functions with assertions on date extraction and journal grouping.
- `test/pages.test.js` -- It contains Node.js tests for a pages module using a fake storage adapter.
- `test/propertyforager-wiki-tab.test.js` -- It contains Node tests stubbing globals and verifying template caching, category fetching, and renderer registration for a wiki tab module.
- `test/routes-categories-home-templates.test.js` -- Node test file verifying server endpoints for templates, categories, and home page creation.
- `test/secondbrain-tab.test.js` -- Node test file stubbing globals and asserting wikiforgeCategoryFor, wikiforgeDateFor, groupIntoCategories, and wikiforgeSlugify behavior.
- `test/server.test.js` -- Tests verify healthz endpoint, CORS headers, and OPTIONS preflight handling for the server.
- `test/share-tokens.test.js` -- It tests ShareTokenStore methods for issuing, resolving, revoking, and persisting share tokens.
- `test/templates.test.js` -- It contains Node.js tests for listTemplates, getTemplate, and renderTemplate functions.
- `test/wikiforge-wiki-tab.test.js` -- Tests for wikiforgeCategoryFor, wikiforgeDateFor, groupIntoCategories, and wikiforgeSlugify helpers.
- `test/wikilink-caller.test.js` -- The file defines a test setup function and test cases for a wikilink caller module.
<!-- wiki-index:end -->
