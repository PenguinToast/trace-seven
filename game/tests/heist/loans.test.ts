import assert from 'node:assert/strict'
import test from 'node:test'
import { contactIds, network } from '../../heist/contacts.ts'
import { changeLender, loanPreset, sideboardFor, validSideboard } from '../../heist/kits.ts'
import { planHeist, runnerIds, signatures, type Heist } from '../../heist/model.ts'
import { heistDeck, openingGrip } from '../../heist/rules.ts'

test('Each contact preset only uses unlocked cards and preserves the deck and copy limits', () => {
  for (const contact of contactIds) for (const runner of runnerIds) for (const signature of signatures) {
    const { job, card } = network[contact]
    const first = { ...planHeist(signature, 1, 6, job, contact, true), runner }
    const locked = { ...first, lender: undefined }
    assert.equal(loanPreset(locked), undefined)
    for (const h of [first, { ...first, job: 'hq' as const, stage: 4 as const }]) {
      const selected = loanPreset(h)!.cards
      assert.ok(selected.includes(card))
      assert.ok(validSideboard(selected, h))
      assert.ok(!validSideboard(selected, locked))
      const ready = { ...h, sideboard: selected }
      assert.ok(validSideboard(changeLender(ready, undefined), { ...h, lender: undefined }))
      const counts = Object.values(heistDeck(ready).cards)
      assert.equal(counts.reduce((a, b) => a + b), 30)
      assert.ok(Math.max(...counts) <= 3)
      assert.equal(openingGrip(ready).at(-1), selected[0])
    }
  }
})

test('The Journalist suggests a faster opener during raids and preserves a manual pin until a refit', () => {
  const prep = planHeist('docklands_pass', 2, 6, 'evidence', 'journalist', true)
  const cards = loanPreset(prep)!.cards
  const finale: Heist = { ...prep, job: 'hq', stage: 4, sideboard: cards }
  assert.equal(cards[0], 'overclock')
  assert.equal(sideboardFor(finale)[0], 'overclock')
  assert.equal(loanPreset(finale)!.cards[0], 'solidarity_badge')
  assert.equal(openingGrip(finale).at(-1), 'overclock')
})

test('Dockworker borrows an available run event at Relay and opens the finale with the console', () => {
  const relay = planHeist('docklands_pass', 2, 6, 'relay', 'dockworker', true)
  assert.equal(loanPreset(relay)!.cards[0], 'tread_lightly')
  const afterFirst = { ...relay, loot: ['jeitinho'] }
  assert.equal(loanPreset(afterFirst)!.cards[0], 's_dobrado')
  assert.ok(validSideboard(loanPreset(afterFirst)!.cards, afterFirst))
  assert.equal(loanPreset({ ...relay, signature: 'chisel' })!.cards[0], 'overclock')
  assert.equal(loanPreset({ ...relay, job: 'hq' })!.cards[0], 'pennyshaver')
})

test('Losing a lender replaces only unavailable copies and keeps the selected support when possible', () => {
  const h = planHeist('docklands_pass', 2, 6, 'warehouse', 'courier', true)
  const sideboard = ['overclock', 'virtuoso', 'tailgate', 'tailgate', 'virtuoso', 'vrcation']
  assert.ok(validSideboard(sideboard, h))
  assert.equal(changeLender({ ...h, sideboard }, 'courier'), sideboard)
  const next = changeLender({ ...h, sideboard }, 'fence')
  assert.deepEqual(next, ['overclock', 'tread_lightly', 'tailgate', 'tailgate', 'tread_lightly', 'vrcation'])
  assert.ok(validSideboard(next, { ...h, lender: 'fence' }))
  const pinned = ['virtuoso', ...sideboard.slice(1)]
  const removed = changeLender({ ...h, sideboard: pinned }, undefined)
  assert.ok(validSideboard(removed, { ...h, lender: undefined }))
  assert.equal(removed[0], 'tread_lightly')
})
