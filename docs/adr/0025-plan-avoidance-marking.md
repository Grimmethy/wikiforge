# ADR-0025: Plan Avoidance Marking for Biggest Lane Failures

**Date:** 2026-12-18
**Status:** Accepted
**Context:** Resolves "plan-pass degenerate" failure where tasks loop retry the biggest lane indefinitely.

## Summary

When a task fails pre-flight on the biggest lane tier, set `task.avoidBiggestLane = true` and `task.avoidanceReason` to the specific failure reason. This prevents degenerate retry loops and routes the task to a smaller tier as a last resort.

## Decision

### Validation Checks

The pre-flight check (`src/lane-routing/pre-flight-check.js`) validates three constraints against lane configuration:

1. **Prompt size vs. context window** — `task.promptSize > laneConfig.maxContextWindow`
2. **Estimated output vs. output cap** — `task.estimatedOutputTokens > laneConfig.outputCap`
3. **Thinking budget vs. limit** — `task.thinkingBudget > laneConfig.thinkingBudget`

Each check returns a specific `avoidanceReason` string identifying which constraint was violated.

### Avoidance Marking Mechanism

The lane assignment (`src/lane-routing/assign-lane.js`) iterates tiers largest-first. When **every** tier fails:

```js
// Every tier failed — force the last (smallest) tier and record avoidance
const forcedTier = order[order.length - 1]
task.avoidBiggestLane = true
task.avoidanceReason = lastFailure.avoidanceReason
  ? lastFailure.avoidanceReason
  : 'All lanes rejected task constraints'
```

The `AVOIDANCE_FIELDS` constant (`['avoidBiggestLane', 'avoidanceReason']`) documents which task properties are mutated by the router.

### Class-vs-Instance Fix Approach

This is a **class-level** fix applied to all tasks failing on the biggest lane, not an instance-specific workaround:

- **Class fix:** Any task that fails the biggest tier gets marked to avoid it. This handles the structural problem (biggest tier has finite limits).
- **Not instance fix:** We don't try to "fix" individual tasks by adjusting their parameters or retrying with modified constraints.

The class fix is appropriate because:
1. The failure is permanent (a task's prompt/output/thinking requirements don't change mid-execution).
2. The biggest tier is the top of the hierarchy — there's no larger tier to escalate to.
3. A class fix is simpler and more predictable than instance-specific logic.

## Alternatives Considered

### Alternative 1: Drop the task on biggest-tier failure
- **Rejected:** Tasks should still be routed, not dropped. Smaller tiers can handle degraded workloads.

### Alternative 2: Instance-specific retry with modified constraints
- **Rejected:** Adds complexity without solving the root cause. The task's requirements are what they are.

### Alternative 3: Hard-cap the biggest tier and refuse
- **Rejected:** Prevents graceful degradation. Some tasks can still run on smaller tiers with reduced capacity.

## Consequences

### Positive
- Prevents degenerate retry loops on the biggest lane.
- Provides operators with specific failure reasons (prompt size, output cap, or thinking budget).
- Maintains graceful degradation — tasks still get routed, just to smaller tiers.

### Negative
- Tasks that genuinely need the biggest tier will be forced to smaller tiers, potentially with reduced quality or capability.
- The `avoidanceReason` on the task object may be misleading if it reflects the last failure (smallest tier) rather than the first (biggest tier).

### Mitigations
- Document the limitation in task routing documentation.
- Consider logging the full failure chain for operators to diagnose.

## References

- **`src/lane-routing/pre-flight-check.js`** — three validation checks (prompt size, output cap, thinking budget)
- **`src/lane-routing/assign-lane.js`** — tier iteration and avoidance field setting
- **`src/lane-routing/config.js`** — biggest tier definition with models `worker-p40` and `ornith-p40:35b`
