'use strict'

const { test } = require('node:test')
const assert = require('node:assert/strict')
const { preFlightCheck } = require('./pre-flight-check')

test('preFlightCheck: passes when all constraints are within limits', () => {
  const task = { promptSize: 1000, estimatedOutputTokens: 500, thinkingBudget: 100 }
  const laneConfig = { maxContextWindow: 4096, outputCap: 1000, thinkingBudget: 200 }
  const result = preFlightCheck(task, laneConfig)
  assert.equal(result.passes, true)
  assert.equal(result.avoidanceReason, undefined)
})

test('preFlightCheck: passes at exact boundary values', () => {
  const task = { promptSize: 4096, estimatedOutputTokens: 500, thinkingBudget: 100 }
  const laneConfig = { maxContextWindow: 4096, outputCap: 1000, thinkingBudget: 200 }
  const result = preFlightCheck(task, laneConfig)
  assert.equal(result.passes, true)
})

test('preFlightCheck: passes when all values are zero', () => {
  const task = { promptSize: 0, estimatedOutputTokens: 0, thinkingBudget: 0 }
  const laneConfig = { maxContextWindow: 4096, outputCap: 1000, thinkingBudget: 200 }
  const result = preFlightCheck(task, laneConfig)
  assert.equal(result.passes, true)
})

test('preFlightCheck: fails when prompt exceeds context window', () => {
  const task = { promptSize: 5000, estimatedOutputTokens: 500, thinkingBudget: 100 }
  const laneConfig = { maxContextWindow: 4096, outputCap: 1000, thinkingBudget: 200 }
  const result = preFlightCheck(task, laneConfig)
  assert.equal(result.passes, false)
  assert.equal(result.avoidanceReason, 'Prompt size exceeds lane context window')
})

test('preFlightCheck: fails when output exceeds cap', () => {
  const task = { promptSize: 1000, estimatedOutputTokens: 1500, thinkingBudget: 100 }
  const laneConfig = { maxContextWindow: 4096, outputCap: 1000, thinkingBudget: 200 }
  const result = preFlightCheck(task, laneConfig)
  assert.equal(result.passes, false)
  assert.equal(result.avoidanceReason, 'Estimated output exceeds lane output cap')
})

test('preFlightCheck: fails when thinking budget is exceeded', () => {
  const task = { promptSize: 1000, estimatedOutputTokens: 500, thinkingBudget: 300 }
  const laneConfig = { maxContextWindow: 4096, outputCap: 1000, thinkingBudget: 200 }
  const result = preFlightCheck(task, laneConfig)
  assert.equal(result.passes, false)
  assert.equal(result.avoidanceReason, 'Thinking budget exceeds lane limit')
})

test('preFlightCheck: fails on multiple constraint violations returning first reason', () => {
  const task = { promptSize: 5000, estimatedOutputTokens: 1500, thinkingBudget: 100 }
  const laneConfig = { maxContextWindow: 4096, outputCap: 1000, thinkingBudget: 200 }
  const result = preFlightCheck(task, laneConfig)
  assert.equal(result.passes, false)
  assert.equal(result.avoidanceReason, 'Prompt size exceeds lane context window')
})

test('preFlightCheck: fails on all three violations returning first reason', () => {
  const task = { promptSize: 5000, estimatedOutputTokens: 1500, thinkingBudget: 300 }
  const laneConfig = { maxContextWindow: 4096, outputCap: 1000, thinkingBudget: 200 }
  const result = preFlightCheck(task, laneConfig)
  assert.equal(result.passes, false)
  assert.equal(result.avoidanceReason, 'Prompt size exceeds lane context window')
})
