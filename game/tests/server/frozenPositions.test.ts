import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { brotliDecompressSync } from 'node:zlib'
import { catalog } from '../../engine/effects.ts'
import { selectionKey } from '../../engine/decisionIdentity.ts'
import { coverage, inventory, observe, rejectInvalidChildren } from '../recovery/continuation.mjs'

// Only successor deltas use today's writer. Each starting position comes
// from reviewed release bytes, independently of any earlier answer here.
const bytes = readFileSync(new URL('../recovery/positions.br', import.meta.url))
const samples: unknown[] = JSON.parse(brotliDecompressSync(bytes).toString())
type Case = { ids: string[]; source: string; expected: { line?: string; covered?: string[]; settled?: unknown } }
const cases: Case[] = JSON.parse(readFileSync(new URL('../recovery/cases.json', import.meta.url), 'utf8'))
const baseline = JSON.parse(readFileSync(new URL('../recovery/coverage.json', import.meta.url), 'utf8'))

test('every registered decision, ability and mechanic has reviewed recovery coverage at its recorded level', () => {
  assert.equal(samples.length, cases.length)
  const { cards, choices, mechanics } = catalog()
  const actual = inventory(cases)
  assert.deepEqual(actual, baseline, 'Review changes in recovery coverage separately from outcome changes')
  assert.deepEqual(Object.keys(actual.decisions), [...new Set(choices.map(selectionKey))].sort())
  assert.deepEqual(Object.keys(actual.abilities), [...cards].sort())
  // Isolated AI simulations never enter a saved game.
  assert.deepEqual(Object.keys(actual.mechanics), mechanics.filter(m => m !== 'phase-analysis').sort())
  assert.deepEqual(cases.flatMap(c => c.expected.line ?? []).sort(), ['installs', 'psi', 'smc', 'trace', 'tributary', 'tyr', 'warehouse'])
  for (const id of ['tyr', 'tributary', 'self_modifying_code', 'humanoid_resources']) assert.equal(actual.abilities[id], 'history')
  for (const id of ['psi', 'trace', 'encounter', 'subroutine']) assert.equal(actual.mechanics[id], 'history')
  for (const [id, level] of Object.entries(actual.decisions)) {
    if (id.startsWith('@ice/trash-runner-card/')) assert.ok(level === 'history' || level === 'match', id)
  }
  // Any printed progress observed at a nested decision must be exercised
  // through the enclosing match, even when another sample settles it inline.
  for (const [id, level] of Object.entries(actual.abilities)) assert.notEqual(level, 'isolated', id)
  for (const [id, level] of Object.entries(actual.mechanics)) {
    // Historical Evidence offered a second chance to exit at turn end.
    if (id !== 'extraction') assert.notEqual(level, 'isolated', id)
  }
})

// Each batch must exercise the complete set of its registered owners,
// including progress which only appears after answering a nested choice.
for (let start = 0; start < cases.length; start += 24) {
  const end = Math.min(cases.length, start + 24)
  test('reject impossible, duplicated or missing owners in frozen samples ' + (start + 1) + '–' + end, { timeout: 30000 }, () => {
    const ids = cases.slice(start, end).flatMap(c => c.expected.covered ?? c.ids)
    const owners = ids.filter(id => !id.includes('/')).map(id => id.replace(/^settle:/, ''))
    assert.deepEqual(rejectInvalidChildren(samples.slice(start, end)), [...new Set(owners)].sort())
  })
}

function verify(index: number) {
  const { ids, source, expected } = cases[index]
  const label = 'sample ' + (index + 1) + ' from ' + source + ' (' + ids.join(', ') + ')'
  try {
    assert.deepEqual(coverage(samples[index]), ids, label)
    assert.deepEqual(observe(samples[index]), expected, label)
  } catch (error) {
    if (error instanceof Error) error.message = label + '\n' + error.message
    throw error
  }
}

// These groups deliberately measure different guarantees. A direct prompt
// answer or synchronous return value cannot replace a playable match fork.
const cold: number[] = [], isolated: number[] = [], settlements: number[] = []
for (const [index, { expected }] of cases.entries()) {
  if (expected.line) test('full frozen opening and delta history for ' + expected.line, { timeout: 30000 }, () => verify(index))
  else if (expected.covered) cold.push(index)
  else if ('settled' in expected) settlements.push(index)
  else isolated.push(index)
}

// Limit batch size for the per-test time limit on Bun workers.
for (const [title, indices] of Object.entries({
  'cold match forks through the next action or victory': cold,
  'isolated decisions': isolated,
  'synchronous settlement probes': settlements,
})) {
  for (let offset = 0; offset < indices.length; offset += 12) {
    const chunk = indices.slice(offset, offset + 12)
    test(title + ' ' + (offset + 1) + '–' + (offset + chunk.length), () => chunk.forEach(verify))
  }
}
