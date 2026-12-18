# Plan-Pass Degenerate Failure Analysis

**Date:** 2026-12-18
**Status:** Resolved

## Failure Pattern

A draft attempt hit "plan-pass degenerate" on the biggest lane (`worker-p40` running `ornith-p40:35b`). The key symptom:

> A task failed pre-flight on the biggest tier, but there is **no larger tier** to fall back to. The task was not marked to avoid the biggest lane, so the retry loop would attempt it again — and again — until the system gave up.

This is distinct from normal lane avoidance, which moves a task off a smaller lane to a larger one. Here the problem is at the top of the hierarchy.

## Root Cause

The root cause is a **systemic constraint violation**, not a routing flaw:

1. **Prompt size exceeds context window** — The task's prompt is larger than `maxContextWindow` (131072 tokens) on the biggest tier.
2. **Estimated output exceeds output cap** — The task's estimated output tokens exceed `outputCap` (8192) on the biggest tier.
3. **Thinking budget exceeds limit** — The task's thinking budget exceeds `thinkingBudget` (4096) on the biggest tier.

When any of these checks fail on the biggest tier, the task genuinely cannot fit. Falling back to a smaller tier is a graceful degradation, but **retrying the biggest tier is a degenerate loop** — it will fail the same way every time.

### Code Reference

**`src/lane-routing/pre-flight-check.js`** — the three validation checks:
```js
// Check prompt size against context window
if (task.promptSize > laneConfig.maxContextWindow) { ... }

// Check estimated output tokens against output cap
if (task.estimatedOutputTokens > laneConfig.outputCap) { ... }

// Check thinking budget against lane limit
if (task.thinkingBudget > laneConfig.thinkingBudget) { ... }
```

**`src/lane-routing/config.js`** — biggest tier definition:
```js
biggest: {
  models: [{ name: 'worker-p40', provider: 'local' }, { name: 'ornith-p40:35b', provider: 'local' }],
  maxContextWindow: 131072,
  outputCap: 8192,
  thinkingBudget: 4096
}
```

**`src/lane-routing/assign-lane.js`** — the fallback mechanism:
```js
// Every tier failed — force the last (smallest) tier and record avoidance
const forcedTier = order[order.length - 1]
task.avoidBiggestLane = true
task.avoidanceReason = lastFailure.avoidanceReason
```

## Solution

When the biggest tier fails pre-flight, set `task.avoidBiggestLane = true` and `task.avoidanceReason` to the specific failure reason. This prevents the retry loop from targeting the biggest lane again.

### Why This Works

- The avoidance fields are set **once** on first failure, not on every iteration.
- The reason is preserved from the actual pre-flight check, so operators can see *why* (prompt size, output cap, or thinking budget).
- The task still gets routed to the smallest available tier as a last resort, rather than being dropped.

### Class-vs-Instance Fix

This is a **class-level** fix, not an instance-level one. It handles *any* task that fails on the biggest lane, regardless of why:

- Class fix: "If any task fails the biggest tier, mark it to avoid the biggest tier."
- Instance fix (what we don't do): "If this specific task fails, retry with a smaller tier."

The class fix is appropriate because the failure mode is structural — the biggest tier has finite limits, and exceeding them is a permanent constraint violation, not a transient error.

## Related Design Decisions

See [docs/adr/0025-plan-avoidance-marking.md](../adr/0025-plan-avoidance-marking.md) for the design rationale and trade-offs.
