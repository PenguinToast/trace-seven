import assert from 'node:assert/strict'
import test from 'node:test'
import { visiblePrintings } from '../../matchPrintings.ts'
import { collectReplayPrintings } from '../../engine/replayPrintings.ts'
import type { View } from '../../types.ts'
import disclosures from './printDisclosures.json' with { type: 'json' }

test('reopening a replay preserves exactly the printings disclosed to that viewer', () => {
  for (const { view, expected } of disclosures.cases) {
    const header: { printings?: Record<string, string> } = {}
    const visit = collectReplayPrintings(disclosures.pins, header)!
    visit(view as Partial<View>)
    assert.deepEqual(header.printings ?? {}, expected)
    assert.equal(visit(view as Partial<View>), 0)
  }
})

test('only physical disclosures carry pins across transfers, access and return to hiding', () => {
  const printings = { hedge_fund: '01110', sure_gamble: '01050', matryoshka: '33094/2' }
  // Naming an arbitrary card or clicking a hint cannot probe a hidden deck.
  const guesses = {
    prompt: 'Sure Gamble',
    choices: [{ id: 'sure_gamble', source: 's', effect: 'Protection' }],
    servers: [{ id: 'hq', label: 'HQ', ice: [{ uid: 'slot' }], root: [] }],
  }
  assert.deepEqual(visiblePrintings(printings, guesses), {})
  assert.deepEqual(visiblePrintings(printings, {
    ...guesses, focus: { uid: 'access', seenId: 'hedge_fund' },
    rig: [{ uid: 'host', hosted: [{ uid: 'copy', id: 'matryoshka' }] }],
    events: [{ at: 0, kind: 'reveal', side: 'runner', ids: ['sure_gamble'] }],
  }), printings)
  assert.equal(visiblePrintings(undefined, guesses), undefined)
})
