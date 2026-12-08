import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { brotliDecompressSync } from 'node:zlib'
import { catalog } from '../../engine/effects.ts'
import { selectionKey } from '../../engine/decisionIdentity.ts'
import { coverage, observe } from '../recovery/continuation.mjs'

// Read the release candidate bytes as written. No call to deal(), to the
// archive writer or to a synthetic scenario can repair an incompatible save.
// Reviewed expectations live outside the bytes so a prospective rule change
// can update its outcomes without replacing the original interrupted game.
const bytes = readFileSync(new URL('../recovery/positions.br', import.meta.url))
const samples: unknown[] = JSON.parse(brotliDecompressSync(bytes).toString())
type Case = { ids: string[]; source: string; expected: { line?: string } }
const cases: Case[] = JSON.parse(readFileSync(new URL('../recovery/cases.json', import.meta.url), 'utf8'))

test('frozen saves and separate settlement probes cover the entire installed rules catalog', () => {
  assert.equal(samples.length, cases.length)
  const { cards, choices, mechanics } = catalog()
  const ids = cases.flatMap(c => c.ids)
  const decisions = new Set(ids.filter(id => !id.startsWith('settle:')))
  const owners = new Set(ids.map(id => id.replace(/^settle:/, '')))
  for (const choice of choices.map(selectionKey)) assert.ok(decisions.has(choice), 'Missing frozen decision ' + choice)
  for (const card of cards) assert.ok(owners.has(card), 'Missing printed rule ' + card)
  // Isolated AI simulations never enter a saved game.
  for (const name of mechanics) if (name !== 'phase-analysis') assert.ok(owners.has('@' + name), 'Missing mechanic ' + name)
  for (const name of ['tyr', 'tributary', 'humanoid_resources', 'world_tree', '@psi', '@trace', '@mission', '@extraction', '@subroutine-break'])
    assert.ok(decisions.has(name), 'Missing nested decision for ' + name)
  assert.deepEqual(cases.flatMap(c => c.expected.line ?? []).sort(), ['installs', 'psi', 'trace', 'warehouse'])
})

// Keep the chunks small for the per-test time limit on Bun workers.
for (let start = 0; start < cases.length; start += 25) {
  const end = Math.min(start + 25, cases.length)
  test('continue frozen v3 samples ' + (start + 1) + '–' + end, () => {
    for (let i = start; i < end; i++) {
      const { ids, source, expected } = cases[i]
      const label = 'sample ' + (i + 1) + ' from ' + source + ' (' + ids.join(', ') + ')'
      try {
        assert.deepEqual(coverage(samples[i]), ids, label)
        assert.deepEqual(observe(samples[i]), expected, label)
      } catch (error) {
        if (error instanceof Error) error.message = label + '\n' + error.message
        throw error
      }
    }
  })
}
