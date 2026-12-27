# wikiforge: wikilink/src/

<!-- wiki-index:start -->
Back to the [[doc/index/wikiforge|repo map]].

## card

- `wikilink/src/card_run.rs` -- The file defines functions and types for managing check records and card views in a Rust module.
- `wikilink/src/card_view.rs` -- It defines Rust structs and functions for building a phone link card view from check records.

## other

- `wikilink/src/batch_actions.rs` -- It defines structs and functions to run wikilink approve or change commands and handle their output.
- `wikilink/src/check_record.rs` -- It defines CheckRecord and BatchRecord structs, an enum, and a parse_check_record function for a key-value text format.
- `wikilink/src/cli.rs` -- It defines a CLI with commands like resolve, backlinks, validate, propose, package-add, and package-remove, plus an Options struct and parse function.
- `wikilink/src/history.rs` -- It defines an append-only history file format for tracking page additions, listings, openings, and citations per profession.
- `wikilink/src/lib.rs` -- The file defines Rust types for wiki-link parsing including Slug, Kind, Target, and Link structs with associated parsing logic.
- `wikilink/src/link_migration.rs` -- It defines a Proposal struct and propose function that generates deterministic link migration suggestions from a validate report.
- `wikilink/src/main.rs` -- It defines a main function that invokes wikilink::cli::run with command line arguments and prints the result.
- `wikilink/src/migrate.rs` -- It defines migration batch structs, an event ledger, and functions to append, read, and analyze ledger events.
- `wikilink/src/package.rs` -- It defines Rust structs and functions for parsing, reading, writing, and locking profession package files.
- `wikilink/src/propose.rs` -- It defines a Proposal struct and propose function for generating link migration suggestions.
- `wikilink/src/record_writer.rs` -- It defines a Rust module with a Findings struct and a write_check_record function that writes folder check records to disk.
- `wikilink/src/registry_build.rs` -- It defines structs and functions for building a slug registry from pages under roots.
- `wikilink/src/resolver.rs` -- It defines a shared resolver that turns links into page titles and text, plus Roots, Located, and utility functions.
- `wikilink/src/trust.rs` -- Defines trust enums, a parser, a gated resolver, and a JSON serializer for access-controlled pages.
- `wikilink/src/unlinked.rs` -- It defines structs and functions for finding unlinked mentions of pages in plain text.
- `wikilink/src/validate.rs` -- The file defines a Rust link validator that classifies links as resolved, dangling, ambiguous, or unresolved and outputs a JSON report.
- `wikilink/src/vault.rs` -- It defines date helpers, a VaultError enum, a Tree struct, and functions to measure and copy a directory tree.
<!-- wiki-index:end -->
