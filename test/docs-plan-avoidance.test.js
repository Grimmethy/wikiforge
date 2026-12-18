'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const path = require('path');

const DOCS_ROOT = path.join(__dirname, '..', 'docs');

test('investigation doc exists and has required sections', () => {
  const filePath = path.join(DOCS_ROOT, 'investigation', 'plan-pass-degenerate-analysis.md');
  assert.ok(fs.existsSync(filePath), 'plan-pass-degenerate-analysis.md must exist');

  const content = fs.readFileSync(filePath, 'utf8');

  // Verify required section headers exist
  assert.match(content, /## Failure Pattern/, 'Must have Failure Pattern section');
  assert.match(content, /## Root Cause/, 'Must have Root Cause section');
  assert.match(content, /## Solution/, 'Must have Solution section');

  // Verify it references the actual code files
  assert.match(content, /src\/lane-routing\/pre-flight-check\.js/, 'Must reference pre-flight-check.js');
  assert.match(content, /src\/lane-routing\/assign-lane\.js/, 'Must reference assign-lane.js');
  assert.match(content, /src\/lane-routing\/config\.js/, 'Must reference config.js');
});

test('ADR doc exists and has required sections', () => {
  const filePath = path.join(DOCS_ROOT, 'adr', '0025-plan-avoidance-marking.md');
  assert.ok(fs.existsSync(filePath), '0025-plan-avoidance-marking.md must exist');

  const content = fs.readFileSync(filePath, 'utf8');

  // Verify required section headers exist
  assert.match(content, /## Validation Checks/, 'Must have Validation Checks section');
  assert.match(content, /## Avoidance Marking Mechanism/, 'Must have Avoidance Marking Mechanism section');
  assert.match(content, /## Class-vs-Instance Fix Approach/, 'Must have Class-vs-Instance Fix Approach section');

  // Verify it references the actual code files
  assert.match(content, /pre-flight-check\.js/, 'Must reference pre-flight-check.js');
  assert.match(content, /assign-lane\.js/, 'Must reference assign-lane.js');
  assert.match(content, /config\.js/, 'Must reference config.js');

  // Verify it documents the three validation checks
  assert.match(content, /prompt size/i, 'Must document prompt size check');
  assert.match(content, /output cap/i, 'Must document output cap check');
  assert.match(content, /thinking budget/i, 'Must document thinking budget check');

  // Verify it mentions the avoidance fields
  assert.match(content, /avoidBiggestLane/, 'Must mention avoidBiggestLane field');
  assert.match(content, /avoidanceReason/, 'Must mention avoidanceReason field');
});

test('ADR documents the AVOIDANCE_FIELDS constant', () => {
  const filePath = path.join(DOCS_ROOT, 'adr', '0025-plan-avoidance-marking.md');
  const content = fs.readFileSync(filePath, 'utf8');

  // Verify it mentions the constant name
  assert.match(content, /AVOIDANCE_FIELDS/, 'Must mention AVOIDANCE_FIELDS constant');
});

test('Investigation doc documents the degenerate loop problem', () => {
  const filePath = path.join(DOCS_ROOT, 'investigation', 'plan-pass-degenerate-analysis.md');
  const content = fs.readFileSync(filePath, 'utf8');

  // Verify it explains the degenerate loop
  assert.match(content, /degenerate/i, 'Must mention degenerate loop');
  assert.match(content, /retry loop/i, 'Must mention retry loop');
  assert.match(content, /biggest lane/i, 'Must mention biggest lane');
});

test('ADR documents alternatives considered', () => {
  const filePath = path.join(DOCS_ROOT, 'adr', '0025-plan-avoidance-marking.md');
  const content = fs.readFileSync(filePath, 'utf8');

  // Verify it has alternatives section
  assert.match(content, /## Alternatives Considered/, 'Must have Alternatives Considered section');

  // Verify it mentions rejected alternatives
  assert.match(content, /Alternative 1/, 'Must mention Alternative 1');
  assert.match(content, /Alternative 2/, 'Must mention Alternative 2');
  assert.match(content, /Alternative 3/, 'Must mention Alternative 3');
});
