import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { iceRole } from '../../ui/workshop/iceRoles.ts'

test('Breaker highlights distinguish prevention and conditional targets from ordinary breaks', () => {
  assert.equal(iceRole(cards.banner), 'Stop barriers ending the run')
  assert.equal(iceRole(cards.penrose), 'Code gates · Barriers on install turn')
  assert.equal(iceRole(cards.lobisomem), 'Code gates · Barriers with power counters')
  assert.equal(iceRole(cards.umbrella), 'Only code gates hosting trojans')
  assert.equal(iceRole(cards.slap_vandal), 'Host only · 1 break per encounter')
  assert.equal(iceRole(cards.tunnel_vision), 'Only ice protecting your mark')
  assert.equal(iceRole(cards.botulus), undefined)
})

test('Ice with the same subtype can have different damage or run effects', () => {
  assert.equal(iceRole(cards.anemone), 'Net damage')
  assert.equal(iceRole(cards.tyr), 'Core damage')
  assert.equal(iceRole(cards.palisade), 'End the run')
  assert.equal(iceRole(cards.grubber), 'Runner pays or run ends')
  assert.equal(iceRole(cards.lycian_multi_munition), 'Choose ice subtypes')
})
