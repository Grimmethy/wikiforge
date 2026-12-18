'use strict'

/**
 * Validates a task against lane configuration limits.
 *
 * @param {Object} task - The task to validate
 * @param {number} task.promptSize - Size of the prompt in tokens
 * @param {number} task.estimatedOutputTokens - Estimated output tokens
 * @param {number} task.thinkingBudget - Thinking budget required
 * @param {Object} laneConfig - Lane configuration with limits
 * @param {number} laneConfig.maxContextWindow - Maximum context window size
 * @param {number} laneConfig.outputCap - Maximum output tokens
 * @param {number} laneConfig.thinkingBudget - Maximum thinking budget
 * @returns {{ passes: boolean, avoidanceReason?: string }}
 */
function preFlightCheck (task, laneConfig) {
  // Check prompt size against context window
  if (task.promptSize > laneConfig.maxContextWindow) {
    return {
      passes: false,
      avoidanceReason: 'Prompt size exceeds lane context window'
    }
  }

  // Check estimated output tokens against output cap
  if (task.estimatedOutputTokens > laneConfig.outputCap) {
    return {
      passes: false,
      avoidanceReason: 'Estimated output exceeds lane output cap'
    }
  }

  // Check thinking budget against lane limit
  if (task.thinkingBudget > laneConfig.thinkingBudget) {
    return {
      passes: false,
      avoidanceReason: 'Thinking budget exceeds lane limit'
    }
  }

  // All checks passed
  return { passes: true }
}

module.exports = { preFlightCheck }
