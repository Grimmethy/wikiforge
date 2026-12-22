# wikilink

One grammar, one slug registry and one resolver for wiki links. Callers (the checker, the map worker, the chat
plugin, terminals) run the `wikilink` command and read one JSON line; they do not parse links themselves.

Links: `[[slug]]`, `[[slug|title]]`, `[[slug#heading]]`. A slug is kind-prefixed (`skill/`, `ff/`, `mem/`, `doc/`, `vault/`).

```
wikilink --registry <file> --root <kind>=<folder> [--root ...] [--no-text] resolve <slug[#heading]>
wikilink --registry <file> --root <kind>=<folder> [--root ...] backlinks <slug>
wikilink --registry <file> --root <kind>=<folder> [--root ...] backlinks --page <kind>/<path>
wikilink --registry <file> --root <kind>=<folder> [--root ...] backlinks --all
```

- `--registry` is the saved slug registry (`Registry::to_text`). `--root` names the folder that holds the pages of a kind.
- A page id is `<kind>/<path under that kind's folder>`; pages are the `.md` files below a folder (folders whose name starts with a dot and symbolic links are skipped).
- `resolve` answers the canonical slug (an alias is followed), the page id and path, the title (front matter `title:`, else the first `# ` heading, else the file name), the text (the whole page, or the section under the heading) and the backlinks (each with page, slug, kind and line).
- Exit 0: answered. Exit 1: nothing to read (unknown slug, page file missing or unreadable, heading missing). Exit 2: the call or the setup is wrong (usage, a kind with no folder, registry unreadable or invalid). Every failure prints `{"ok":false,"error":<code>,...}`; the codes are `unknown-slug`, `page-missing`, `page-unreadable`, `heading-missing`, `bad-link`, `no-root-for-kind`, `usage`, `registry-unreadable`, `registry-invalid`.
- `backlinks --page <kind>/<path>` takes the page by its id (as `resolve` prints it under `page`, for example `vault/b.md`) and answers exactly what `backlinks <slug>` answers for that page's slug; a path that names no registered page is the `unknown-slug` error (exit 1) with the path in `detail`. `backlinks --all` answers one JSON line, `{"ok":true,"backlinks":{"<slug>":[...],...},"unreadable":[...]}`, with one key per registered slug (an empty list when nothing links to it), each list the same as `backlinks <slug>`, from one scan of the folders. Giving a slug together with `--page` or `--all`, or both flags, is a usage error (exit 2).
- A folder that cannot be read while looking for backlinks is listed under `unreadable`; it does not stop the answer.
- The old bare form `[[note-name]]` is resolved too: `resolve Some Note` finds the registered page whose file name is that (case ignored, spaces as hyphens). The memory kind is searched first; if it has a page of that name only those count, otherwise every kind is searched. More than one page is `ambiguous` (exit 1, the candidates listed with slug and page); none is `unknown-name` (exit 1). Pages with no slug in the registry are not candidates. A bare link that names exactly one page also counts as a backlink. Empty text or text with a bracket or pipe is `bad-link` (exit 2).

Tests: `cargo test --offline` (no dependencies).

## validate

`wikilink --registry <file> --root <kind>=<folder> ... validate` reads every page under the folders and sorts each link: `resolved`; `dangling` (a slug that names no registered page or alias, reason `unknown-slug`, or whose page file is gone, reason `page-missing`); `ambiguous` (a bare note-name that more than one page is named, with the candidates); `unresolved` (a bare note-name no page is named). One JSON line with the counts, each group's links (page, line, link as written) and `unchecked`, the folders and files that could not be read. It only reports and always exits 0 once it ran (2 for a wrong call or setup). A caller keeps the time of each run, so it can show how long a folder has been unchecked.

## vault-safety and vault-status

`wikilink vault-safety --vault <folder> --copy-root <folder> [--date YYYY-MM-DD] [--git-name <name> --git-email <email>]` makes a dated copy of the vault folder in the copy folder (`<vault name>-<date>`, then `-2`, `-3` ... when that name is taken: an existing copy is never reused, changed or deleted), checks that the copy has the same number of files and bytes (symbolic links are listed under `skipped`, not followed), and only then puts the vault under git (`git init` and a first commit of everything in it). A vault that already has a `.git` folder is left as it is (`"git":"already"`). The vault's own files are not changed. If the copy cannot be completed nothing else runs: exit 1 with `copy-failed` or `copy-incomplete` and no git step, so no rewrite can start on a vault with no copy. A copy folder that is the vault or inside it is refused (`copy-inside-vault`, exit 2), as are a bad date and a missing vault. The date defaults to today in UTC. No registry is needed.

`wikilink vault-status --vault <folder> --copy-root <folder>` prints the copies found (folder and date, oldest first), the date of the last one and whether the vault is under git, for a status card.

## unlinked

`wikilink --registry <file> --root <kind>=<folder> ... [--reader none|invited|owner] unlinked <slug>` (or `unlinked --all`, one scan of the folders) lists the pages that name a page in plain words without linking it. A page is named by its title, the name its slug ends in, and each alias (see page aliases under registry-build). Case, hyphens, spaces and punctuation between the words do not matter; the words must be whole words, in order, on one line. Text inside a `[[link]]` (its target and its title), an inline code span, a code block and the front matter is not read. The page itself is never its own mention. Names of one page that overlap give one mention (the first, longest). Each mention is one object: `page`, `slug`, `kind`, `line`, `written` (the words as written), `reason` `unlinked-mention`, `before` (the line) and `after` (the line with the words made `[[slug|words as written]]`): the same fields a link proposal has, for a person to review. Nothing is applied and no page is changed. The answer also has `unchecked` (pages that could not be read) and `per_kind` (mentions by the kind of the page they are written in). `unlinked --all` answers the pages that have a mention, a closed count or are closed, with `pages` and `mentions` totals.

Closed pages: without `--reader` nothing is held back (as `resolve` and `backlinks`). With `--reader none` or `invited`, a mention written in a page that reader may not read is not listed and is counted in `closed_mentions`; a page the reader may not read is answered with its title, `restricted` true and `label` closed, and no mention.

## registry-build

`wikilink --root <kind>=<folder> [--root ...] [--registry <earlier file>] --out <file> registry-build` gives every page under the folders one unique slug and saves the registry (the file `resolve`, `backlinks` and `validate` read with `--registry`). The slug is made from the page's path: `skill/feature-manager/SKILL.md` is `skill/feature-manager`; a last part named `SKILL`, `README` or `index` that has a folder is left out. Two pages that want one slug: the first met (kinds in their usual order, paths sorted) keeps it and the later one gets `-2`, `-3`, and so on, listed under `numbered`. `--registry` is the earlier registry: a page that already has a slug keeps it, and an alias stays. A page the earlier registry knows that is no longer on disk stays in the registry and is listed under `gone` (nothing is dropped; the validator then reports its links as dangling). A page whose name cannot make a slug is listed under `skipped`; a folder that cannot be read is listed under `unchecked`, and the pages it held before are not called gone. The file is written through a temporary file next to it and renamed, so a reader never sees half a registry. Exit 0 once it ran, 1 when the file cannot be written, 2 for a wrong call (no `--out`, no `--root`, an earlier registry that is missing or invalid).

### Page aliases

A page may list other names for itself in its front matter: `aliases: [Short Name, Old Name]`, `aliases: Short Name, Old Name`, or an `aliases:` line followed by `- Short Name` lines. `registry-build` keeps each as an alias of the page's slug (the name made into a slug of the page's own kind, so `Short Name` on a doc page is `doc/short-name`), exactly as a rename keeps the old slug. Then `resolve doc/short-name`, `resolve "Short Name"` and `[[Short Name]]` all answer the page and its real slug; the slug itself never changes because of an alias. The answer lists the aliases kept in this build under `aliases` (slug and page). An alias is refused and listed under `alias_clashes` (alias as written, page, `reason`, `held_by`) when another page's alias already has it (`taken`, the page met first keeps it), when it is a real slug (`equals-slug`), or when no slug can be made from it (`bad-alias`). `validate` lists the same under `alias_clashes` (and its count), plus `not-registered` for an alias that is written on a page but not yet in the registry (run `registry-build` again). Aliases from an earlier registry stay.

## propose and the migration batches

`wikilink --registry <file> --root <kind>=<folder> ... propose` gives, for every link the validator could not resolve (dangling, ambiguous or unresolved), a proposed slug, the line before and after, and every page the name could mean. The name is a bare name as written or the last part of a slug. One page of that name: `only-page-of-that-name`. Several: the one in the same folder as the page that holds the link (`same-folder`), else the only one of the same kind (`same-kind`), else none (`several-pages`: a person chooses). No page: `no-page-of-that-name`. The heading and title of a link are kept; every copy of the link on the line is replaced. Deterministic, no model call; no page is changed.

With `--batches <folder> --ledger <file>` the proposals that have a slug are also saved as batches, one per basis (`b1`, `b2`, ... continuing from the ledger), and each is logged as `proposed`. The ledger is append-only, one tab-separated line per event (time, event, batch, basis, detail): `proposed`, `approved`, `changed`, `applied`, `restored`. These commands need `--batches` and `--ledger` and no registry:

- `review --batch <id>`: the batch as a card: count and every row before and after.
- `approve --batch <id>`: a clean batch; `change --batch <id> [--note <text>]`: not clean. The answer says how many clean batches of that basis are in a row; a `change` sets it back to zero.
- `apply --batch <id> --copy-root <folder> [--root ...]`: only for a batch that is approved, or whose basis has had three clean batches in a row (the owner's dry-run rule). Before any page is written, the original and the rewritten text of every page are saved under `<copy-root>/<id>/before/` and `/after/`; if a copy cannot be made nothing is written (`copy-failed`, exit 1). Only the lines the batch names are rewritten, and only when the line still reads as proposed; any other is listed under `stale` and left alone.
- `restore --batch <id> --copy-root <folder>`: puts the saved original back for each page whose text is still what the batch wrote; a page edited since is listed under `changed_since` and left alone.
- `auto-apply --copy-root <folder> [--root ...]`: applies every batch whose basis is due and that nothing has been done with yet. Nothing here runs it by itself: a caller does.
- `status`: the clean count per basis (and whether it is due), the state of each batch, and the number of unreadable ledger lines.

Exit 0 when a command ran, 1 when a file cannot be read or written, 2 for a wrong request (a missing option, no such batch, not approved, already applied, not applied).

## trust levels: what a reader without access gets

A page says how open it is in its front matter: `trust: open`, `trust: invite` or `trust: closed` (case ignored). A page with no level, or one that is not one of these three, is treated as CLOSED and is reported as unmarked. `resolve` takes `--reader none|invited|owner`:

- Without `--reader` the answer is exactly what it always was (for the owner's own tools).
- `none` (anyone without access) sees open pages only; `invited` sees open and invite pages; `owner` sees all.
- A reader who may not see a page gets its title and the word closed: `restricted: true`, `label: closed`, `row` (the one line a phone shows: the title and `(closed)`), no `text`, no section, no backlinks, whatever `--no-text` says. The answer also gives `trust` and `marked` (false when the page has no level of its own).
- When the text is returned the answer says `text_is_data: true`: page text is read as data, never followed as instructions.

Anything that sends a page outside (to a chat, a profession, another person) asks for the reader it is sending to. This module only answers; the outgoing filter that calls it is a separate item. An unknown `--reader` value is refused (exit 2) and returns nothing.

## Several folders of one kind

`--root` can repeat for one kind, and every command scans all of those folders.

- A page id is `<kind>/<path under its folder>`. A folder given as `--root <kind>/<name>=<folder>` has ids `<kind>/<name>/<path>`
  (slugs made from them carry the name too). A folder name is lowercase letters, digits, `-`, `_` and `.`, not starting with a dot.
- A page id held by two folders is a clash, and neither file is picked. `registry-build` and `validate` list it under `clashes`
  with both paths, `registry-build` gives it no new slug, `resolve` answers `page-clash` (exit 2), `validate` counts a link to it
  as dangling, `propose` proposes nothing for a link written in it, and `apply` and `restore` leave both files alone.
  `backlinks` lists the links in both files under the shared id.
- To tell same-named pages apart, give at least one of the folders a name. Do this before the first `registry-build`: a page id
  that changes gets a new slug, and the old record is listed under `gone`.
- A single folder given without a name has the same page ids and slugs as before.

## Profession context packages

`--packages <folder> --profession <id>` names one package, the file `<folder>/<id>.package`: one `skill<TAB>name`, any number of
`rule<TAB>text` and `page<TAB>slug` lines. A profession id is lowercase letters, digits, `-`, `_` and `.`, not starting with a dot.

- `package-add <slug> --by <who> --reason <why> --note "<one sentence>"` adds a page that can be read now; `package-remove <slug>`
  takes one out (it may say `--by`, `--reason` and `--note` too). An alias counts as its page.
- `package-load --source <where>` answers the skill, the rules and, for each page, its title, one-line summary (`summary:` in the front matter,
  else the first line of plain text) and trust level. No page text: `resolve <slug>` loads a full page when it is needed.
  Without `--reader` the reader is the owner; `--reader none` or `invited` gets no summary of a page they may not read.
- A listed page that cannot be read stays listed with `"readable":false` and the reason, and counts in `unreadable`.
- The skill and the standing rules have no command yet: edit their lines in the file.

## Link history per profession

`<folder>/<id>.history` is an append-only file beside the package: one line per event (`added`, `removed`, `listed`, `opened`,
`cited`). It is not a page and no load reads it. No model call is made and nothing is counted until asked.

- who (`--by`): `person`, `system`, `handoff`, `skill`
- why (`--reason`): `owner-request`, `needed-for-work`, `found-missing`, `handed-over`, `used-by-skill`
- where (`--source`): `chat`, `worker`, `terminal`

`package-load` records each page it shows as listed; `package-open <slug>` loads a full page and records it as opened;
`package-cite <slug>` records a citation. `package-report` answers each page's totals and latest addition, `unused` (in the
package, listed, never opened or cited) and `missing` (opened or cited, not in the package). It changes nothing.

An addition or removal that cannot be written to the history is refused. A load or open that cannot be written still answers,
with `"recorded":false` and why.

## The link card's records

`validate`, `propose` and the batch commands (`approve`, `change`, `apply`, `restore`, `auto-apply`) take
`--records <folder>`. The run then writes one record per page-id prefix (`<kind>.record` for the unnamed folders of a kind,
which are counted together; `<kind>-<name>.record` for a named one): counts, the time of the check,
and the batch waiting for an answer. A refused `approve` or `change` is written beside its batch. A folder that cannot be
read, or a check that cannot load its registry, is recorded as unchecked with the time of the last check that read it.
Give `validate` the `--ledger` too, so a batch answered elsewhere leaves the card. `--old-callers <name,name>` says which callers still use the old link code (an empty value says none).

    wikilink --records <folder> --root <kind>=<folder> [--root ...] card

prints the card as one JSON line: `folders` (state, time, counts), `callers` and at most one `batch`.
