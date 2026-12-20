# wikiforge: src/lane-routing/

<!-- wiki-index:start -->
Back to the [[doc/index/wikiforge|repo map]].

## assign

- `src/lane-routing/assign-lane.js` -- It exports an assignLane function that iterates tiers to assign a lane to a task, forcing the smallest tier if all fail.
- `src/lane-routing/assign-lane.test.js` -- It contains Node.js tests for the assignLane function covering lane assignment, fallbacks, custom order, and error handling.

## pre

- `src/lane-routing/pre-flight-check.js` -- It exports a function that validates a task against lane configuration limits for context window, output cap, and thinking budget.
- `src/lane-routing/pre-flight-check.test.js` -- Tests for preFlightCheck covering pass, boundary, zero, and failure scenarios for prompt size, output, and thinking budget constraints.

## other

- `src/lane-routing/config.js` -- It defines three lane tier objects with model and resource limit properties, plus a tier ordering array.
<!-- wiki-index:end -->
