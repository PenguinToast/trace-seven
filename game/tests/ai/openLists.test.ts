import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { observeDecision, type Memory } from '../../ai/memory.ts'
import { ambushBuffer, centralRisk, tagDamage } from '../../ai/runner/targets.ts'
import { library } from '../../lists.ts'
import { adaptiveLevel } from '../../protocol.ts'
import { practiceOpponentList, skirmishBot } from '../../server/solo.ts'
import { add, fixture, put } from '../rulings/rigCases.ts'

test('Only the fixed Hard practice opponent gets the other registered list, separate from observations', () => {
  const match = {
    level: 2,
    seats: {
      corp: { owner: 'player', ready: true, name: 'C', deck: library['spar-hb'] },
      runner: { owner: 'AI', ready: true, name: 'R', deck: library['spar-shaper'] },
    },
  }
  assert.equal(practiceOpponentList(match, 'runner'), match.seats.corp.deck.cards)
  assert.equal(practiceOpponentList(match, 'corp'), undefined)
  assert.equal(skirmishBot({ ...match, level: adaptiveLevel }, 'runner'), true)
  for (const other of [{ chapter: 1 }, { lesson: 'firstRun' as const }, { puzzle: 'p' }, { room: 'r' }])
    assert.equal(skirmishBot({ ...match, ...other }, 'runner'), false)
  for (const other of [{ level: 0 }, { level: 1 }, { level: adaptiveLevel }, { chapter: 1 }, { puzzle: 'p' }, { room: 'r' }])
    assert.equal(practiceOpponentList({ ...match, ...other }, 'runner'), undefined)
  const g = fixture('nbn_reality_plus')
  const v = g.project('runner'), snapshot = structuredClone(v)
  const list = Object.freeze({ end_of_the_line: 1, hedge_fund: 3 })
  const m: Memory = {}
  const open = observeDecision(v, 2, m, list)
  assert.equal(tagDamage(open, 1), 4)
  assert.deepEqual(m.shown, {})
  assert.equal(tagDamage(context(v, 'hard', m), 1), 0)
  for (const level of ['easy', 'medium', 1.5] as const)
    assert.equal(context(v, level, m, list).opponent?.list, undefined)
  assert.deepEqual(v, snapshot)
  assert.ok(!JSON.stringify(m).includes('end_of_the_line'))
})

test('A single listed run event matters before the first reveal and stops mattering when spent', () => {
  const g = fixture(undefined, 'rene_loup_arcemont_party_animal')
  add(g, 'sure_gamble')
  add(g, 'sure_gamble')
  const list = { finality: 1, sure_gamble: 3 }
  const inspect = () => context(g.project('corp'), 'hard', {}, list)
  const x = inspect()
  assert.ok(Math.abs(x.strategy.repeatRD - 0.6) < 1e-9)
  assert.equal(x.strategy.multiRD, false)
  assert.equal(x.strategy.repeatHQ, 0)
  add(g, 'finality', 'discard').faceup = true
  assert.equal(inspect().strategy.repeatRD, 0)
})

test('Open lists distinguish absent and imported traps without seeing the installed card', () => {
  const g = fixture('nbn_reality_plus')
  const hidden = put(g, 'offworld_office', 'new')
  hidden.counters.advancement = 2
  function buffer(list: Record<string, number>) {
    const x = context(g.project('runner'), 'hard', {}, list)
    assert.equal(x.face(hidden.uid)?.id, undefined)
    return ambushBuffer(x, x.server(hidden.server))
  }
  const list = { offworld_office: 1, urtica_cipher: 1 }
  assert.equal(buffer(list), 4)
  const copy = add(g, 'urtica_cipher', 'discard')
  assert.equal(buffer(list), 4) // A facedown discard proves nothing.
  copy.faceup = true
  assert.equal(buffer(list), 0)
  g.corp.credits = 2
  assert.equal(buffer({ cerebral_overwriter: 1 }), 0)
  g.corp.credits++
  assert.equal(buffer({ cerebral_overwriter: 1 }), 2)
  g.move(copy, 'hand')
  assert.equal(buffer(list), 4)
})

test('Central damage depends on remaining cards, the Corp bank and whether the steal would end play', () => {
  const g = fixture('jinteki_restoring_humanity')
  function risk(list: Record<string, number>, grip: number) {
    const x = context(g.project('runner'), 'hard', {}, list)
    return centralRisk(x, x.server('rd')!, grip, '')
  }
  assert.equal(risk({ hedge_fund: 3 }, 0), undefined)
  g.corp.credits = 3
  assert.equal(risk({ byte: 1 }, 2), undefined)
  g.corp.credits++
  assert.equal(risk({ byte: 1 }, 2), 'access')
  assert.equal(risk({ fujii_asset_retrieval: 1 }, 1), 'steal')
  g.runner.extraPoints = g.project('runner').runner.goal - 1
  g.check()
  assert.equal(risk({ fujii_asset_retrieval: 1 }, 1), undefined)
  assert.equal(risk({ byte: 1 }, 2), 'access')
})
