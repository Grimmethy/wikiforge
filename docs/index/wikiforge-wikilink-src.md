# wikiforge: wikilink/src/

<!-- wiki-index:start -->
Back to the [[doc/index/wikiforge|repo map]].

## card

- `wikilink/src/card_run.rs` -- The file defines functions and types for managing check records and card views in a Rust module.
- `wikilink/src/card_view.rs` -- It defines Rust structs and functions for building a phone link card view from check records.

## other

- `wikilink/src/batch_actions.rs` -- It defines structs and functions to run wikilink approve or change commands and handle their output.
- `wikilink/src/check_record.rs` -- It defines CheckRecord and BatchRecord structs, an enum, and a parse_check_record function for a key-value text format.
- `wikilink/src/cli.rs` -- The file defines a CLI with commands like resolve, backlinks, validate, propose, and package operations, plus an Options struct and argument parser.
- `wikilink/src/history.rs` -- It defines an append-only history file format for tracking page additions, listings, openings, and citations per profession.
- `wikilink/src/lib.rs` -- The file defines Rust types for wiki slugs, links, and a fenced code fence parser.
- `wikilink/src/link_migration.rs` -- It defines a Proposal struct and propose function that generates deterministic link migration suggestions from a validate report.
- `wikilink/src/main.rs` -- It defines a main function that invokes wikilink::cli::run with command line arguments and prints the result.
- `wikilink/src/migrate.rs` -- It defines migration batch structs, an event ledger, and functions to append, read, and analyze ledger events.
- `wikilink/src/package.rs` -- It defines Rust structs and functions for parsing, reading, writing, and locking profession package files.
- `wikilink/src/propose.rs` -- It defines a Proposal struct and propose function for generating link migration suggestions.
- `wikilink/src/record_writer.rs` -- It defines a Rust module with a Findings struct and a write_check_record function that writes folder check records to disk.
- `wikilink/src/registry_build.rs` -- The file defines a Rust module that builds a slug registry from pages under roots and saves it.
- `wikilink/src/resolver.rs` -- It defines a Rust module with structs and functions for resolving wiki links to files and detecting page ID clashes.
- `wikilink/src/trust.rs` -- Defines trust enums, a parser, a gated resolver, and a JSON serializer for access-controlled pages.
- `wikilink/src/validate.rs` -- The file defines a Rust link validator that classifies links into resolved, dangling, ambiguous, or unresolved groups and outputs a JSON report.
- `wikilink/src/vault.rs` -- It defines date helpers, a VaultError enum, a Tree struct, and functions to measure and copy a directory tree.
<!-- wiki-index:end -->
