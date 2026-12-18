'use strict'

const { preFlightCheck } = require('./pre-flight-check')
const { LANE_TIERS, TIER_ORDER } = require('./config')

/**
 * Fields on the task object that the pre-flight check mutates when a lane
 * is rejected. Used by callers to know which properties to inspect after
 * a routing decision.
 */
const AVOIDANCE_FIELDS = ['avoidBiggestLane', 'avoidanceReason']

/**
 * Assign a lane to a task by iterating tiers from largest to smallest,
 * calling preFlightCheck against each tier's config. The first tier whose
 * config passes the check is selected. If every tier fails, the smallest
 * tier is forced as a last resort and avoidance fields are set.
 *
 * @param {Object} task - The task to route. Mutated with avoidance fields
 *   when the biggest lane is rejected.
 * @param {Object} [opts]
 * @param {string[]} [opts.tierOrder] - Override iteration order (largest
 *   first). Defaults to TIER_ORDER.
 * @returns {{ lane: string, avoided: boolean, reason?: string }}
 */
function assignLane (task, opts) {
  const order = (opts && opts.tierOrder && opts.tierOrder.length > 0)
    ? opts.tierOrder
    : TIER_ORDER

  // Validate that every tier in the order is known
  for (const tier of order) {
    if (!(tier in LANE_TIERS)) {
      throw new Error(`Unknown tier: ${tier}`)
    }
  }

  let lastFailure = null

  for (const tier of order) {
    const tierConfig = LANE_TIERS[tier]
    const result = preFlightCheck(task, tierConfig)

    if (result.passes) {
      return { lane: tier, avoided: false }
    }

    lastFailure = result
  }

  // Every tier failed — force the last (smallest) tier and record avoidance
  const forcedTier = order[order.length - 1]
  task.avoidBiggestLane = true
  task.avoidanceReason = lastFailure && lastFailure.avoidanceReason
    ? lastFailure.avoidanceReason
    : 'All lanes rejected task constraints'

  return {
    lane: forcedTier,
    avoided: true,
    reason: task.avoidanceReason
  }
}

module.exports = { assignLane, AVOIDANCE_FIELDS }
