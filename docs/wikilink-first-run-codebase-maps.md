# wikilink first real run: the codebase maps

Date of run: 2026-12-19. Binary: `wikilink` built from wikiforge master 12f93b2. The run is read-only: no page, repo or vault was changed.
Placeholders: `<repos>` is the folder that holds the original repos, `<scratch>` a scratch folder outside every repo and vault.

## Scope

Only the codebase maps: `docs/agents/codebase-map.md` of each ORIGINAL repo under `<repos>` (owner decision 2026-12-19).
The vault, skills, memory and docs folders are not in this run. FF-9 (callers) is not needed for it.

## Map files used

`ls <repos>/*/docs/agents/codebase-map.md` lists 32 files. 31 are in clones or worktrees of one repo (the folder `agent-manager-apply`,
or the `agent-manager-<topic>` and `agent-manager-hub-p<n>` folders; all share the one `agent-manager.git` remote)
and are skipped. One original is left:

| Repo | File | Lines | Bytes |
|---|---|---|---|
| agent-manager | `docs/agents/codebase-map.md` | 227 | 49783 |

So this run covers one map, not many. No other original repo has a codebase map yet.

The map was copied to `<scratch>/maps/agent-manager/codebase-map.md` (a copy, so the registry folder holds this one page and not the
other 40 pages of `docs/agents`). The repo was only read.

## Exact commands

```
cargo build --offline --manifest-path wikilink/Cargo.toml          # run through boxed.sh
B=<worktree>/wikilink/target/debug/wikilink
$B --root doc=<scratch>/maps --out <scratch>/registry.txt registry-build
$B --registry <scratch>/registry.txt --root doc=<scratch>/maps validate  > <scratch>/validate.json
$B --registry <scratch>/registry.txt --root doc=<scratch>/maps propose   > <scratch>/propose.json
$B --registry <scratch>/registry.txt --root doc=<scratch>/maps --no-text --reader none resolve doc/agent-manager/codebase-map
$B --registry <scratch>/registry.txt --root doc=<scratch>/maps backlinks --all
```

Build: finished with no error. All five commands exited 0.

## Numbers

registry-build: pages 1, slugs 1, added 1, numbered 0 (no clashes), gone 0, skipped 0, unchecked 0.
The one slug is `doc/agent-manager/codebase-map` (page `doc/agent-manager/codebase-map.md`, title "Codebase Map").

validate: links 34, resolved 0, dangling 34 (all reason `unknown-slug`), ambiguous 0, unresolved 0, unchecked 0.
The 34 links point at 23 distinct slugs: 21 `doc/...` and 2 `skill/...`.

trust: the page has no `trust:` front matter, so it reads as closed and unmarked: `trust: closed`, `marked: false`, `restricted: true`,
`row: "Codebase Map (closed)"` for `--reader none`. Counts: open 0, invite 0, closed 1 (1 unmarked).

propose (dry run, nothing saved: no `--batches`, no `--ledger`): proposals 34, proposed with a slug 0, needing a person 34,
all with basis `no-page-of-that-name`, 23 distinct names.

backlinks: `backlinks --all` gives the one slug with an empty list: no page links to the map.

## Why every link dangles

The map's last column links to pages in other folders (`doc/modules/...`, `doc/agents/...`, `skill/feature-manager`). Those folders are
outside this run, so their slugs are not in the registry. This is expected for a one-folder run, and it is the real size of the
work for the next run: 34 links to 23 targets. A check that the 21 `doc/` targets exist as files in the repo's `docs` folder
(`ls`, by path) found 20 under the exact name and the 21st, `doc/plugin_api`, only as `PLUGIN_API.md` (capitals) and the one skill file exists in the skills folder.

## What looked wrong

1. The map is the only page of its kind, so the report cannot show clashes, numbered slugs, ambiguous or unresolved bare names.
   Those paths were not exercised on real data here.
2. `doc/plugin_api` (lower case) as written in the map versus the file `PLUGIN_API.md`: whether the registry keeps the capitals
   of the file name, and whether a lookup ignores case, was NOT measured here (the docs folder is out of scope). The next run must check it before it
   calls that link fixed.
3. The slug of the map depends on where its copy sits (`doc/agent-manager/codebase-map`). A real caller needs one agreed folder and kind
   for maps; this run chose the kind `doc` and a scratch folder of copies.
4. `validate` reports no trust counts; the trust numbers above come from `resolve --reader none`. The validator card will need a trust count
   from somewhere (see below).
No defect in the wikilink crate was found, so no friction was filed from the run.

## What the next users need

- FF-11 (the validator card, counts per folder and since when): the card needs per folder: pages, links, resolved, dangling, ambiguous,
  unresolved, unchecked and the time of the run. `validate` gives all but the time (the caller keeps it) and the folder, and gives no trust count.
  For this run: one folder, 1 page, 34 links, 0 resolved, 34 dangling.
- FF-9 (callers): a caller of the registry must pass every folder whose pages are linked to, or it sees what this run saw: all links dangling.
  It must also say where the map copies live, since the slug is made from the path under the folder.
- Any run that rewrites links: 0 of 34 proposals have a slug, so `apply` has nothing to apply here until the `doc` and `skill` folders are registered.

## Principles

- P-2: no new code. This change is one document; the run used the merged crate unchanged.
- P-3: the report holds the numbers as seen, and names what was not measured (the case question, clashes on real data).
- P-16: the report names who uses it later: FF-9 (callers) and FF-11 (the validator card).
- P-18: the check is that the file exists and is not empty (`test -s`) and that the numbers re-run and match the ones above.
- P-22: no business, person or private path is named: paths are placeholders (`<repos>`, `<scratch>`).
