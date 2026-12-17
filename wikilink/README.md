# wikilink

One grammar, one slug registry and one resolver for wiki links. Callers (the checker, the map worker, the chat
plugin, terminals) run the `wikilink` command and read one JSON line; they do not parse links themselves.

Links: `[[slug]]`, `[[slug|title]]`, `[[slug#heading]]`. A slug is kind-prefixed (`skill/`, `ff/`, `mem/`, `doc/`, `vault/`).

```
wikilink --registry <file> --root <kind>=<folder> [--root ...] [--no-text] resolve <slug[#heading]>
wikilink --registry <file> --root <kind>=<folder> [--root ...] backlinks <slug>
```

- `--registry` is the saved slug registry (`Registry::to_text`). `--root` names the folder that holds the pages of a kind.
- A page id is `<kind>/<path under that kind's folder>`; pages are the `.md` files below a folder (folders whose name starts with a dot and symbolic links are skipped).
- `resolve` answers the canonical slug (an alias is followed), the page id and path, the title (front matter `title:`, else the first `# ` heading, else the file name), the text (the whole page, or the section under the heading) and the backlinks (each with page, slug, kind and line).
- Exit 0: answered. Exit 1: nothing to read (unknown slug, page file missing or unreadable, heading missing). Exit 2: the call or the setup is wrong (usage, a kind with no folder, registry unreadable or invalid). Every failure prints `{"ok":false,"error":<code>,...}`; the codes are `unknown-slug`, `page-missing`, `page-unreadable`, `heading-missing`, `bad-link`, `no-root-for-kind`, `usage`, `registry-unreadable`, `registry-invalid`.
- A folder that cannot be read while looking for backlinks is listed under `unreadable`; it does not stop the answer.
- The old bare form `[[note-name]]` is resolved too: `resolve Some Note` finds the registered page whose file name is that (case ignored, spaces as hyphens). The memory kind is searched first; if it has a page of that name only those count, otherwise every kind is searched. More than one page is `ambiguous` (exit 1, the candidates listed with slug and page); none is `unknown-name` (exit 1). Pages with no slug in the registry are not candidates. A bare link that names exactly one page also counts as a backlink. Empty text or text with a bracket or pipe is `bad-link` (exit 2).

Tests: `cargo test --offline` (no dependencies).

## validate

`wikilink --registry <file> --root <kind>=<folder> ... validate` reads every page under the folders and sorts each link: `resolved`; `dangling` (a slug that names no registered page or alias, reason `unknown-slug`, or whose page file is gone, reason `page-missing`); `ambiguous` (a bare note-name that more than one page is named, with the candidates); `unresolved` (a bare note-name no page is named). One JSON line with the counts, each group's links (page, line, link as written) and `unchecked`, the folders and files that could not be read. It only reports and always exits 0 once it ran (2 for a wrong call or setup). A caller keeps the time of each run, so it can show how long a folder has been unchecked.

## vault-safety and vault-status

`wikilink vault-safety --vault <folder> --copy-root <folder> [--date YYYY-MM-DD] [--git-name <name> --git-email <email>]` makes a dated copy of the vault folder in the copy folder (`<vault name>-<date>`, then `-2`, `-3` ... when that name is taken: an existing copy is never reused, changed or deleted), checks that the copy has the same number of files and bytes (symbolic links are listed under `skipped`, not followed), and only then puts the vault under git (`git init` and a first commit of everything in it). A vault that already has a `.git` folder is left as it is (`"git":"already"`). The vault's own files are not changed. If the copy cannot be completed nothing else runs: exit 1 with `copy-failed` or `copy-incomplete` and no git step, so no rewrite can start on a vault with no copy. A copy folder that is the vault or inside it is refused (`copy-inside-vault`, exit 2), as are a bad date and a missing vault. The date defaults to today in UTC. No registry is needed.

`wikilink vault-status --vault <folder> --copy-root <folder>` prints the copies found (folder and date, oldest first), the date of the last one and whether the vault is under git, for a status card.

## registry-build

`wikilink --root <kind>=<folder> [--root ...] [--registry <earlier file>] --out <file> registry-build` gives every page under the folders one unique slug and saves the registry (the file `resolve`, `backlinks` and `validate` read with `--registry`). The slug is made from the page's path: `skill/feature-manager/SKILL.md` is `skill/feature-manager`; a last part named `SKILL`, `README` or `index` that has a folder is left out. Two pages that want one slug: the first met (kinds in their usual order, paths sorted) keeps it and the later one gets `-2`, `-3`, and so on, listed under `numbered`. `--registry` is the earlier registry: a page that already has a slug keeps it, and an alias stays. A page the earlier registry knows that is no longer on disk stays in the registry and is listed under `gone` (nothing is dropped; the validator then reports its links as dangling). A page whose name cannot make a slug is listed under `skipped`; a folder that cannot be read is listed under `unchecked`, and the pages it held before are not called gone. The file is written through a temporary file next to it and renamed, so a reader never sees half a registry. Exit 0 once it ran, 1 when the file cannot be written, 2 for a wrong call (no `--out`, no `--root`, an earlier registry that is missing or invalid).

