import assert from 'node:assert/strict'
import test from 'node:test'
import { align } from './catalog_drift.ts'

test('Follow the same action through an inserted ability and a reordered menu', () => {
  const original = ['rez', 'pass']
  assert.equal(align(['rez', 'ability', 'pass'], original, 1), 2)
  assert.equal(align(['pass', 'rez'], original, 1), 0)
  assert.equal(align(['pass'], original, 1), 0)
  assert.equal(align(['pass', 'ability'], ['pass'], 0), 0)
})

test('Never substitute by old position or silently pick between duplicates', () => {
  assert.equal(align(['rez', 'ability'], ['rez', 'pass'], 1), -1)
  assert.throws(() => align(['pass', 'pass'], ['pass'], 0))
  assert.throws(() => align(['pass'], ['pass', 'pass'], 1))
  assert.throws(() => align(['pass'], ['pass'], 1))
})
