'use strict'

/**
 * Lane tier definitions.
 *
 * Each tier specifies the models it can route to and the resource limits
 * that apply. The `biggest` tier includes the large local models
 * (worker-p40, ornith-p40:35b) and has the highest limits.
 */
const LANE_TIERS = {
  biggest: {
    name: 'biggest',
    models: [
      { name: 'worker-p40', provider: 'local' },
      { name: 'ornith-p40:35b', provider: 'local' }
    ],
    maxContextWindow: 131072,
    outputCap: 8192,
    thinkingBudget: 4096
  },
  standard: {
    name: 'standard',
    models: [
      { name: 'default-model', provider: 'local' }
    ],
    maxContextWindow: 65536,
    outputCap: 4096,
    thinkingBudget: 2048
  },
  smallest: {
    name: 'smallest',
    models: [
      { name: 'small-model', provider: 'local' }
    ],
    maxContextWindow: 32768,
    outputCap: 2048,
    thinkingBudget: 1024
  }
}

/**
 * Default iteration order: largest first so we try to use the biggest
 * lane that fits, falling back to smaller tiers on pre-flight failure.
 */
const TIER_ORDER = ['biggest', 'standard', 'smallest']

module.exports = { LANE_TIERS, TIER_ORDER }
