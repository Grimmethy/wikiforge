# wikiforge: wikilink/tests/

<!-- wiki-index:start -->
Back to the [[doc/index/wikiforge|repo map]].

## bare

- `wikilink/tests/bare.rs` -- The file contains Rust test functions for wikilink's bare link resolution, including key normalization, ambiguity detection, and backlink scanning.
- `wikilink/tests/bare_dated.rs` -- It contains Rust tests for wikilink's bare index lookup and proposal validation.

## card

- `wikilink/tests/card_run.rs` -- It contains Rust tests for wikilink card run functionality including validate, propose, and batch commands.
- `wikilink/tests/card_view.rs` -- Tests for card view model logic and check record serialization including batch refusal handling.

## multi

- `wikilink/tests/multi_root.rs` -- Tests for wikilink multi-root registry building, clash detection, and resolution.
- `wikilink/tests/multi_root_cli.rs` -- A Rust test that verifies CLI handling of two document roots with a page name clash.

## other

- `wikilink/tests/aliases.rs` -- It contains Rust tests for parsing front matter aliases, building a registry with aliases, and resolving links by alias.
- `wikilink/tests/batch_actions.rs` -- Tests for the Approve and Change actions in the wikilink batch actions module.
- `wikilink/tests/check_record.rs` -- It contains Rust tests for parsing and reading check records, covering valid, malformed, and missing-field cases.
- `wikilink/tests/cli.rs` -- It contains Rust test functions for the wikilink CLI covering resolve, backlinks, error codes, and binary execution.
- `wikilink/tests/code_skip.rs` -- A Rust test file verifying that wikilink ignores links inside code spans and fenced blocks.
- `wikilink/tests/history.rs` -- Tests for wikilink history module covering event recording, validation, and error handling.
- `wikilink/tests/migrate.rs` -- It contains Rust tests for batch creation, persistence, ledger handling, and application logic.
- `wikilink/tests/package.rs` -- A Rust test file defining test cases for wikilink package operations using a World helper.
- `wikilink/tests/propose.rs` -- It defines Rust tests for wikilink proposal logic and a partial test function.
- `wikilink/tests/record_writer.rs` -- It contains Rust tests for a check record writer function with various scenarios.
- `wikilink/tests/registry_build.rs` -- It contains Rust tests for wikilink registry build functions including slug naming, page handling, and conflict resolution.
- `wikilink/tests/resolver.rs` -- A Rust test file defining fixtures and assertions for wikilink resolver functions.
- `wikilink/tests/trust.rs` -- The file contains Rust tests for trust resolution, reader access control, and CLI gating in the wikilink project.
- `wikilink/tests/unlinked.rs` -- It contains Rust tests for the wikilink unlinked module.
- `wikilink/tests/validate.rs` -- The file contains Rust tests for a wikilink validator covering link resolution, JSON output, and CLI behavior.
- `wikilink/tests/vault.rs` -- It contains Rust tests for a vault backup function including date validation, copy creation, and error handling.
<!-- wiki-index:end -->
