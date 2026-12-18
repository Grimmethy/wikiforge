'use strict'

const { test } = require('node:test')
const assert = require('node:assert/strict')
const { assignLane } = require('./assign-lane')

test('assignLane: returns biggest lane when preFlightCheck passes', () => {
  const task = { promptSize: 1000, estimatedOutputTokens: 500, thinkingBudget: 100 }
  const result = assignLane(task)
  assert.equal(result.lane, 'biggest')
  assert.equal(result.avoided, false)
})

test('assignLane: falls back to smallest when biggest and standard both fail', () => {
  const task = { promptSize: 1000, estimatedOutputTokens: 9000, thinkingBudget: 3000 }
  const result = assignLane(task)
  assert.equal(result.lane, 'smallest')
  assert.equal(result.avoided, true)
  assert.equal(task.avoidBiggestLane, true)
  assert.equal(task.avoidanceReason, 'Estimated output exceeds lane output cap')
})

test('assignLane: preserves avoidanceReason from check result', () => {
  const task = { promptSize: 200000, estimatedOutputTokens: 500, thinkingBudget: 100 }
  const result = assignLane(task)
  assert.equal(result.lane, 'smallest')
  assert.equal(task.avoidanceReason, 'Prompt size exceeds lane context window')
})

test('assignLane: accepts custom tierOrder', () => {
  const task = { promptSize: 1000, estimatedOutputTokens: 500, thinkingBudget: 100 }
  const result = assignLane(task, { tierOrder: ['smallest', 'standard', 'biggest'] })
  assert.equal(result.lane, 'smallest')
  assert.equal(result.avoided, false)
})

test('assignLane: falls back to default order when tierOrder is empty', () => {
  const task = { promptSize: 1000, estimatedOutputTokens: 500, thinkingBudget: 100 }
  const result = assignLane(task, { tierOrder: [] })
  assert.equal(result.lane, 'biggest')
  assert.equal(result.avoided, false)
})

test('assignLane: throws on unknown tier in custom order', () => {
  const task = { promptSize: 1000, estimatedOutputTokens: 500, thinkingBudget: 100 }
  assert.throws(
    () => assignLane(task, { tierOrder: ['nonexistent'] }),
    /Unknown tier: nonexistent/
  )
})
