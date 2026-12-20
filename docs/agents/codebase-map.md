# Codebase Map

Where each file of wikiforge is, and what it is for. Written once by the wiki index from git's file list; add or correct
rows by hand. The last column of each table, Context, holds wiki links only.

## Section 1 — root folder

| File | What it is for | Context |
|---|---|---|
| `package-lock.json` | It defines a wikiforge package depending on a local agent-manager dependency. | [[doc/index/wikiforge-root]] |
| `package.json` | It defines a private Node.js package named wikiforge with a start script, test script, and a local dependency on agent-manager. | [[doc/index/wikiforge-root]] |
| `register-am-wiki.js` | It exports an empty object and comments explain a second registerPath for the Agent Manager Wiki tab. | [[doc/index/wikiforge-root]] |
| `register-propertyforager-wiki.js` | It exports an empty object and comments explain why a distinct registerPath is needed for the PropertyForager Wiki tab. | [[doc/index/wikiforge-root]] |
| `register-wikiforge-wiki.js` | It exports an empty object and comments about three registerPath entries resolving to a shared ui directory. | [[doc/index/wikiforge-root]] |
| `register.js` | It exports an empty object and explains that WikiForge is a standalone service embedding tabs via agent-manager. | [[doc/index/wikiforge-root]] |
| `.gitignore` | Excludes node_modules, share-tokens.json, and wikilink/target/ from version control. | [[doc/index/wikiforge-root]] |
| `README.md` | WikiForge is a headless wiki service for embedding wikilinked markdown into other projects. | [[doc/index/wikiforge-root]] |

## Section 2 — `Docs/`

| File | What it is for | Context |
|---|---|---|
| `Docs/FUNCTION_LENGTH_CANDIDATES.md` | Lists function length decomposition candidates with code snippets, problems, solutions, and benefits. | [[doc/index/wikiforge-docs]] |
| `Docs/OBSERVABILITY_FIX_CANDIDATES.md` | Lists four observability fix candidates with code snippets, problems, solutions, and benefits. | [[doc/index/wikiforge-docs]] |

## Section 3 — `content-pipeline/`

| File | What it is for | Context |
|---|---|---|
| `content-pipeline/wiki-page-promote.js` | Defines a task source that publishes vetted wiki page candidates as markdown files or flags them for issues. | [[doc/index/wikiforge-content-pipeline]] |
| `content-pipeline/wiki-transcript-extract.js` | It defines functions to queue wiki transcript extraction tasks and apply their approved drafts to a candidates document. | [[doc/index/wikiforge-content-pipeline]] |
| `content-pipeline/candidate-block.js` | Parses page blocks from a wiki candidates document, corrects slug dates, and appends valid blocks. | [[doc/index/wikiforge-content-pipeline]] |
| `content-pipeline/coverage-store.js` | A module providing functions to read, check, and update a coverage.json file tracking transcript processing status. | [[doc/index/wikiforge-content-pipeline]] |
| `content-pipeline/home-gate.js` | It exports an isHomePipeline function that checks if the current pipeline directory matches a space's home pipeline directory. | [[doc/index/wikiforge-content-pipeline]] |
| `content-pipeline/prompts.js` | The file defines privacy and grounding rules plus two prompt functions for extracting wiki content from coaching call transcripts. | [[doc/index/wikiforge-content-pipeline]] |
| `content-pipeline/register.js` | It registers transcript extraction and page promotion sources, dispatching wiki content apply calls to the appropriate handler. | [[doc/index/wikiforge-content-pipeline]] |
| `content-pipeline/spaces.json` | A JSON object mapping propertyforager to a label, pipeline directory, content repository root, source pool, and eight categories. | [[doc/index/wikiforge-content-pipeline]] |

## Section 4 — `docs/`

| File | What it is for | Context |
|---|---|---|
| `docs/ADAPTER_API.md` | It defines the StorageAdapter interface with five methods, rules for implementation, and testing guidelines. | [[doc/index/wikiforge-docs-2]] |
| `docs/wikilink-first-run-codebase-maps.md` | The file documents a wikilink first run on a codebase map, including commands, numbers, and issues. | [[doc/index/wikiforge-docs-2]] |

## Section 5 — `docs/adr/`

| File | What it is for | Context |
|---|---|---|
| `docs/adr/0025-plan-avoidance-marking.md` | The file describes marking tasks to avoid the biggest lane tier when pre-flight validation fails on all tiers. | [[doc/index/wikiforge-docs-adr]] |

## Section 6 — `docs/investigation/`

| File | What it is for | Context |
|---|---|---|
| `docs/investigation/plan-pass-degenerate-analysis.md` | A plan-pass degenerate failure analysis documenting a root cause and solution for biggest lane retry loops. | [[doc/index/wikiforge-docs-investigation]] |

## Section 7 — `scripts/`

| File | What it is for | Context |
|---|---|---|
| `scripts/start.sh` | It is a bash script that starts WikiForge as a background Node.js process with PID and log file management. | [[doc/index/wikiforge-scripts]] |

## Section 8 — `src/`

| File | What it is for | Context |
|---|---|---|
| `src/backlinks.js` | Defines wikilink parsing and backlink index functions exported from a Node module. | [[doc/index/wikiforge-src]] |
| `src/categories.js` | It exports functions and a constant that categorize pages by explicit field, path segment, date prefix, or Uncategorized. | [[doc/index/wikiforge-src]] |
| `src/journal.js` | It exports dateForSlug and buildJournal functions that group pages by ISO date prefixes in their slugs. | [[doc/index/wikiforge-src]] |
| `src/pages.js` | It exports page management functions that combine storage adapters with backlink indexing and template rendering. | [[doc/index/wikiforge-src]] |
| `src/server.js` | It requires modules, defines functions to register spaces and create an HTTP server, and exports them. | [[doc/index/wikiforge-src]] |
| `src/share-tokens.js` | It defines a ShareTokenStore class with methods to issue, resolve, and revoke share tokens persisted to a JSON file. | [[doc/index/wikiforge-src]] |
| `src/spaces.js` | It defines functions to register, retrieve, list, and clear spaces using an in-memory Map. | [[doc/index/wikiforge-src]] |
| `src/templates.js` | Defines four page templates with markdown bodies and exports functions to list, get, and render them. | [[doc/index/wikiforge-src]] |
| `src/wikilink-caller.js` | It exports pageBacklinks and allBacklinks functions that query an external wikilink CLI for backlink data. | [[doc/index/wikiforge-src]] |

## Section 9 — `src/lane-routing/`

| File | What it is for | Context |
|---|---|---|
| `src/lane-routing/assign-lane.js` | It exports an assignLane function that iterates tiers to assign a lane to a task, forcing the smallest tier if all fail. | [[doc/index/wikiforge-src-lane-routing]] |
| `src/lane-routing/assign-lane.test.js` | It contains Node.js tests for the assignLane function covering lane assignment, fallbacks, custom order, and error handling. | [[doc/index/wikiforge-src-lane-routing]] |
| `src/lane-routing/pre-flight-check.js` | It exports a function that validates a task against lane configuration limits for context window, output cap, and thinking budget. | [[doc/index/wikiforge-src-lane-routing]] |
| `src/lane-routing/pre-flight-check.test.js` | Tests for preFlightCheck covering pass, boundary, zero, and failure scenarios for prompt size, output, and thinking budget constraints. | [[doc/index/wikiforge-src-lane-routing]] |
| `src/lane-routing/config.js` | It defines three lane tier objects with model and resource limit properties, plus a tier ordering array. | [[doc/index/wikiforge-src-lane-routing]] |

## Section 10 — `src/routes/`

| File | What it is for | Context |
|---|---|---|
| `src/routes/pages.js` | Defines three route handlers for listing, creating, updating, and deleting pages in a spaces API. | [[doc/index/wikiforge-src-routes]] |
| `src/routes/public.js` | Defines a function that handles GET requests for public API endpoints using share tokens to retrieve pages with backlinks. | [[doc/index/wikiforge-src-routes]] |
| `src/routes/spaces.js` | Exports a function that responds with JSON listing spaces when the request path is /api/spaces and the method is GET. | [[doc/index/wikiforge-src-routes]] |
| `src/routes/templates.js` | Exports a function that handles GET requests to /api/templates by responding with a JSON list of templates. | [[doc/index/wikiforge-src-routes]] |

## Section 11 — `src/storage/`

| File | What it is for | Context |
|---|---|---|
| `src/storage/git-markdown-adapter.js` | It defines a GitMarkdownAdapter class that reads and writes markdown files as wiki pages with optional git integration. | [[doc/index/wikiforge-src-storage]] |
| `src/storage/storage-adapter.js` | It defines a StorageAdapter class with five unimplemented methods and exports it. | [[doc/index/wikiforge-src-storage]] |

## Section 12 — `test/`

| File | What it is for | Context |
|---|---|---|
| `test/wiki-home-gate.test.js` | Tests isHomePipeline and task minting for wiki transcript extraction and page promotion against a home pipeline directory. | [[doc/index/wikiforge-test]] |
| `test/wiki-page-promote-registration.test.js` | Tests that wiki_page_promote registers as advisoryProse so a one-word CONFIRMED verdict is not blocked. | [[doc/index/wikiforge-test]] |
| `test/agent-manager-wiki-tab.test.js` | Tests wikiforgeCategoryFor, wikiforgeDateFor, groupIntoCategories, and wikiforgeSlugify functions. | [[doc/index/wikiforge-test]] |
| `test/backlinks.test.js` | Tests for extractOutgoingLinks, slugify, and buildBacklinkIndex functions in the backlinks module. | [[doc/index/wikiforge-test]] |
| `test/categories.test.js` | Tests for categoryForPage and buildCategoryIndex functions covering explicit categories, path fallbacks, date prefixes, and sorting. | [[doc/index/wikiforge-test]] |
| `test/docs-plan-avoidance.test.js` | It tests that two markdown files exist with required sections and references to code files. | [[doc/index/wikiforge-test]] |
| `test/git-markdown-adapter.test.js` | Tests GitMarkdownAdapter against a real git repo, verifying list, read, write, delete, revisions, and non-git fallback. | [[doc/index/wikiforge-test]] |
| `test/journal.test.js` | Tests for dateForSlug and buildJournal functions with assertions on date extraction and journal grouping. | [[doc/index/wikiforge-test]] |
| `test/pages.test.js` | It contains Node.js tests for a pages module using a fake storage adapter. | [[doc/index/wikiforge-test]] |
| `test/routes-categories-home-templates.test.js` | Node test file verifying server endpoints for templates, categories, and home page creation. | [[doc/index/wikiforge-test]] |
| `test/secondbrain-tab.test.js` | Node test file stubbing globals and asserting wikiforgeCategoryFor, wikiforgeDateFor, groupIntoCategories, and wikiforgeSlugify behavior. | [[doc/index/wikiforge-test]] |
| `test/server.test.js` | Tests verify healthz endpoint, CORS headers, and OPTIONS preflight handling for the server. | [[doc/index/wikiforge-test]] |
| `test/share-tokens.test.js` | It tests ShareTokenStore methods for issuing, resolving, revoking, and persisting share tokens. | [[doc/index/wikiforge-test]] |
| `test/templates.test.js` | It contains Node.js tests for listTemplates, getTemplate, and renderTemplate functions. | [[doc/index/wikiforge-test]] |
| `test/wikilink-caller.test.js` | The file defines a test setup function and test cases for a wikilink caller module. | [[doc/index/wikiforge-test]] |

## Section 13 — `ui/`

| File | What it is for | Context |
|---|---|---|
| `ui/agent-manager-wiki-tab.js` | A JavaScript IIFE defining a WikiForge dashboard tab for the agent-manager space with sidebar rendering and category grouping logic. | [[doc/index/wikiforge-ui]] |
| `ui/propertyforager-wiki-tab.js` | A JavaScript IIFE that renders a WikiForge dashboard tab for the PropertyForager space. | [[doc/index/wikiforge-ui]] |
| `ui/secondbrain-tab.js` | A JavaScript IIFE implementing a SecondBrain dashboard tab that renders WikiForge data natively with category grouping and date-based Journal organization. | [[doc/index/wikiforge-ui]] |
| `ui/wikiforge-wiki-tab.js` | A JavaScript IIFE that renders WikiForge wiki data natively in a dashboard tab with categories and journal grouping. | [[doc/index/wikiforge-ui]] |

## Section 14 — `wikilink/`

| File | What it is for | Context |
|---|---|---|
| `wikilink/Cargo.lock` | It declares a generated Cargo lock file for the wikilink package at version 0.1.0. | [[doc/index/wikiforge-wikilink]] |
| `wikilink/Cargo.toml` | It defines a Rust package named wikilink version 0.1.0 with a description of wiki-link grammar, kind-prefixed unique slugs and a slug registry. | [[doc/index/wikiforge-wikilink]] |
| `wikilink/README.md` | A CLI tool with commands to resolve wiki links, validate them, build registries, and manage vault backups. | [[doc/index/wikiforge-wikilink]] |

## Section 15 — `wikilink/src/`

| File | What it is for | Context |
|---|---|---|
| `wikilink/src/card_run.rs` | The file defines functions and types for managing check records and card views in a Rust module. | [[doc/index/wikiforge-wikilink-src]] |
| `wikilink/src/card_view.rs` | It defines Rust structs and functions for building a phone link card view from check records. | [[doc/index/wikiforge-wikilink-src]] |
| `wikilink/src/batch_actions.rs` | It defines structs and functions to run wikilink approve or change commands and handle their output. | [[doc/index/wikiforge-wikilink-src]] |
| `wikilink/src/check_record.rs` | It defines CheckRecord and BatchRecord structs, an enum, and a parse_check_record function for a key-value text format. | [[doc/index/wikiforge-wikilink-src]] |
| `wikilink/src/cli.rs` | The file defines a CLI with commands like resolve, backlinks, validate, propose, and package operations, plus an Options struct and argument parser. | [[doc/index/wikiforge-wikilink-src]] |
| `wikilink/src/history.rs` | It defines an append-only history file format for tracking page additions, listings, openings, and citations per profession. | [[doc/index/wikiforge-wikilink-src]] |
| `wikilink/src/lib.rs` | The file defines Rust types for wiki slugs, links, and a fenced code fence parser. | [[doc/index/wikiforge-wikilink-src]] |
| `wikilink/src/link_migration.rs` | It defines a Proposal struct and propose function that generates deterministic link migration suggestions from a validate report. | [[doc/index/wikiforge-wikilink-src]] |
| `wikilink/src/main.rs` | It defines a main function that invokes wikilink::cli::run with command line arguments and prints the result. | [[doc/index/wikiforge-wikilink-src]] |
| `wikilink/src/migrate.rs` | It defines migration batch structs, an event ledger, and functions to append, read, and analyze ledger events. | [[doc/index/wikiforge-wikilink-src]] |
| `wikilink/src/package.rs` | It defines Rust structs and functions for parsing, reading, writing, and locking profession package files. | [[doc/index/wikiforge-wikilink-src]] |
| `wikilink/src/propose.rs` | It defines a Proposal struct and propose function for generating link migration suggestions. | [[doc/index/wikiforge-wikilink-src]] |
| `wikilink/src/record_writer.rs` | It defines a Rust module with a Findings struct and a write_check_record function that writes folder check records to disk. | [[doc/index/wikiforge-wikilink-src]] |
| `wikilink/src/registry_build.rs` | The file defines a Rust module that builds a slug registry from pages under roots and saves it. | [[doc/index/wikiforge-wikilink-src]] |
| `wikilink/src/resolver.rs` | It defines a Rust module with structs and functions for resolving wiki links to files and detecting page ID clashes. | [[doc/index/wikiforge-wikilink-src]] |
| `wikilink/src/trust.rs` | Defines trust enums, a parser, a gated resolver, and a JSON serializer for access-controlled pages. | [[doc/index/wikiforge-wikilink-src]] |
| `wikilink/src/validate.rs` | The file defines a Rust link validator that classifies links into resolved, dangling, ambiguous, or unresolved groups and outputs a JSON report. | [[doc/index/wikiforge-wikilink-src]] |
| `wikilink/src/vault.rs` | It defines date helpers, a VaultError enum, a Tree struct, and functions to measure and copy a directory tree. | [[doc/index/wikiforge-wikilink-src]] |

## Section 16 — `wikilink/tests/`

| File | What it is for | Context |
|---|---|---|
| `wikilink/tests/bare.rs` | The file contains Rust test functions for wikilink's bare link resolution, including key normalization, ambiguity detection, and backlink scanning. | [[doc/index/wikiforge-wikilink-tests]] |
| `wikilink/tests/bare_dated.rs` | It contains Rust tests for wikilink's bare index lookup and proposal validation. | [[doc/index/wikiforge-wikilink-tests]] |
| `wikilink/tests/card_run.rs` | It contains Rust tests for wikilink card run functionality including validate, propose, and batch commands. | [[doc/index/wikiforge-wikilink-tests]] |
| `wikilink/tests/card_view.rs` | Tests for card view model logic and check record serialization including batch refusal handling. | [[doc/index/wikiforge-wikilink-tests]] |
| `wikilink/tests/multi_root.rs` | Tests for wikilink multi-root registry building, clash detection, and resolution. | [[doc/index/wikiforge-wikilink-tests]] |
| `wikilink/tests/multi_root_cli.rs` | A Rust test that verifies CLI handling of two document roots with a page name clash. | [[doc/index/wikiforge-wikilink-tests]] |
| `wikilink/tests/batch_actions.rs` | Tests for the Approve and Change actions in the wikilink batch actions module. | [[doc/index/wikiforge-wikilink-tests]] |
| `wikilink/tests/check_record.rs` | It contains Rust tests for parsing and reading check records, covering valid, malformed, and missing-field cases. | [[doc/index/wikiforge-wikilink-tests]] |
| `wikilink/tests/cli.rs` | It contains Rust test functions for the wikilink CLI covering resolve, backlinks, error codes, and binary execution. | [[doc/index/wikiforge-wikilink-tests]] |
| `wikilink/tests/code_skip.rs` | A Rust test file verifying that wikilink ignores links inside code spans and fenced blocks. | [[doc/index/wikiforge-wikilink-tests]] |
| `wikilink/tests/history.rs` | Tests for wikilink history module covering event recording, validation, and error handling. | [[doc/index/wikiforge-wikilink-tests]] |
| `wikilink/tests/migrate.rs` | It contains Rust test code for a wikilink migration module. | [[doc/index/wikiforge-wikilink-tests]] |
| `wikilink/tests/package.rs` | A Rust test file defining test cases for wikilink package operations using a World helper. | [[doc/index/wikiforge-wikilink-tests]] |
| `wikilink/tests/propose.rs` | It defines Rust tests for wikilink proposal logic and a partial test function. | [[doc/index/wikiforge-wikilink-tests]] |
| `wikilink/tests/record_writer.rs` | It contains Rust tests for a check record writer function with various scenarios. | [[doc/index/wikiforge-wikilink-tests]] |
| `wikilink/tests/registry_build.rs` | It contains Rust tests for wikilink registry build functions including slug naming, page handling, and conflict resolution. | [[doc/index/wikiforge-wikilink-tests]] |
| `wikilink/tests/resolver.rs` | A Rust test file defining fixtures and assertions for wikilink resolver functions. | [[doc/index/wikiforge-wikilink-tests]] |
| `wikilink/tests/trust.rs` | The file contains Rust tests for trust resolution, reader access control, and CLI gating in the wikilink project. | [[doc/index/wikiforge-wikilink-tests]] |
| `wikilink/tests/validate.rs` | A Rust test file defining fixtures and assertions for a wikilink validator covering resolved, dangling, ambiguous, and unresolved links. | [[doc/index/wikiforge-wikilink-tests]] |
| `wikilink/tests/vault.rs` | It contains Rust tests for a vault backup function including date validation, copy creation, and error handling. | [[doc/index/wikiforge-wikilink-tests]] |

## Section 17 — `wikilink/tests/common/`

| File | What it is for | Context |
|---|---|---|
| `wikilink/tests/common/mod.rs` | A Rust struct creating a temporary directory with file writing and automatic cleanup on drop. | [[doc/index/wikiforge-wikilink-tests-common]] |
