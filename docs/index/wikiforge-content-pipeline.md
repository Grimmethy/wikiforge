# wikiforge: content-pipeline/

<!-- wiki-index:start -->
Back to the [[doc/index/wikiforge|repo map]].

## wiki

- `content-pipeline/wiki-page-promote.js` -- Defines a task source that publishes vetted wiki page candidates as markdown files or flags them for issues.
- `content-pipeline/wiki-transcript-extract.js` -- It defines functions to queue wiki transcript extraction tasks and apply their approved drafts to a candidates document.

## other

- `content-pipeline/candidate-block.js` -- Parses page blocks from a wiki candidates document, corrects slug dates, and appends valid blocks.
- `content-pipeline/coverage-store.js` -- A module providing functions to read, check, and update a coverage.json file tracking transcript processing status.
- `content-pipeline/home-gate.js` -- It exports an isHomePipeline function that checks if the current pipeline directory matches a space's home pipeline directory.
- `content-pipeline/prompts.js` -- The file defines privacy and grounding rules plus two prompt functions for extracting wiki content from coaching call transcripts.
- `content-pipeline/register.js` -- It registers transcript extraction and page promotion sources, dispatching wiki content apply calls to the appropriate handler.
- `content-pipeline/spaces.json` -- A JSON object mapping propertyforager to a label, pipeline directory, content repository root, source pool, and eight categories.
<!-- wiki-index:end -->
