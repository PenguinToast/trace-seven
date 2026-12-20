import assert from 'node:assert/strict'
import test from 'node:test'
import { rebootMetadata } from '../../bench/rebootMetadata.ts'
import { runnerRedraw, runnerStyle } from '../../ai/decks.ts'
import { scout } from '../../ai/opponent.ts'
import { remainingDeck } from '../../ai/remaining.ts'
import { traceBoostNeeded } from '../../ai/trace.ts'
import { flip } from '../../engine/cards/reboot/flip.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

test('A flipped piece accounts for its front in both seats without spending an extra copy on an outside upgrade', () => {
  const g = fixture('reboot_iris_capital_trading_tomorrow')
  play(g.startWithUpgrade('reboot_consolidation'))
  const ice = rez(g, 'reboot_foxtrot')
  flip(g, ice, 'reboot_blockade')
  add(g, 'reboot_foxtrot', 'deck')
  const list = { hedge_fund: 8, reboot_foxtrot: 2 }
  const corp = decisionView(g, { side: 'corp', phase: 'action', options: [] })
  assert.deepEqual(remainingDeck({ ...corp, decklist: list }), { hedge_fund: 8, reboot_foxtrot: 1 })
  assert.equal(remainingDeck({ ...corp, decklist: { ...list, reboot_blockade: 1 } }), undefined)
  const runner = decisionView(g, { side: 'runner', phase: 'action', options: [] })
  assert.ok(runner.servers.some(s => s.ice.some(t => t.id === 'reboot_blockade')))
  assert.equal(scout(runner, {}, list)!.possible('reboot_foxtrot'), 1)
  assert.equal(scout(runner)!.possible('reboot_blockade'), 0)
})

test('The trace budget counts live Reboot link and trace credits, excluding blanked sources', () => {
  const g = fixture('reboot_nbn_making_news', 'reboot_noise_hacker_extraordinaire')
  put(g, 'reboot_borrowed_satellite')
  put(g, 'reboot_dyson_mem_chip')
  put(g, 'reboot_power_tap')
  const dish = rez(g, 'reboot_primary_transmission_dish', 'new')
  g.corp.identity.counters.credit = 2
  dish.counters.credit = 3
  g.runner.credits = 7
  const v = decisionView(g, { side: 'corp', phase: 'action', options: [] })
  // Link 2, pool 7, trigger 1. Base 3 and five recurring credits
  // leave three pool credits to strictly exceed the Runner's ten.
  assert.equal(traceBoostNeeded(v, 3), 3)
  v.corp.identity.suppressed = { source: 'test', until: 'run' }
  assert.equal(traceBoostNeeded(v, 3), 5)
  v.rig.find(t => t.id === 'reboot_power_tap')!.suppressed = { source: 'test', until: 'run' }
  assert.equal(traceBoostNeeded(v, 3), 4)
})

test('Reboot engines inform the opening hand and deck strategy with exact list IDs', () => {
  const g = fixture(undefined, 'reboot_noise_hacker_extraordinaire')
  add(g, 'reboot_armitage_codebusting')
  const v = decisionView(g, { side: 'runner', phase: 'mulligan', options: [] })
  v.decklist = { reboot_blackat: 1, reboot_armitage_codebusting: 2 }
  assert.equal(runnerRedraw(v), false)
  assert.equal(runnerStyle(v).stealth, true)
  assert.equal(runnerStyle(v).sabotage, true)
  v.decklist = { corroder: 1 }
  assert.equal(runnerStyle(v).stealth, false)
})

test('Reboot gameplay effects and both sides of a flip supply public planning inputs', () => {
  const rows = Array.from(rebootMetadata())
  const legal = new Set(rows.filter(r => r.kind !== 'reverse').map(r => r.id))
  for (const { id, hints, kind } of rows) {
    if (hints.front) assert.ok(kind === 'reverse' && legal.has(hints.front), id)
    if (hints.outsideDeck) assert.ok(kind === 'reverse' && !hints.front, id)
  }
})
