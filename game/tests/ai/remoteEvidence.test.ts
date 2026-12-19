import assert from 'node:assert/strict'
import test from 'node:test'
import { eventCursor } from '../../engine/eventWindow.ts'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { assessRemote } from '../../ai/remoteBelief.ts'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

test('Challenge an old unadvanced card when Flood the Market could score the winning points', () => {
  const g = fixture()
  const prize = put(g, 'send_a_message', rez(g, 'tatu_bola', 'new').server)
  rez(g, 'nico_campaign', rez(g, 'pharos', 'new').server)
  const third = rez(g, 'nico_campaign', rez(g, 'pharos', 'new').server)
  put(g, 'gauss')
  add(g, 'gauss')
  add(g, 'gauss')
  g.turn = 6
  g.runner.clicks = 1
  g.runner.credits = 12
  const list = { flood_the_market: 1, seamless_launch: 1, nico_campaign: 3, send_a_message: 3, regolith_mining_license: 3 }
  function choose(short: number) {
    g.corp.extraPoints = g.goal - short
    g.check()
    const v = decisionView(g, { phase: 'action', side: 'runner', options: [...g['basics']('runner')] })
    const x = context(v, 'hard', { seen: { [prize.uid]: 1 } }, list)
    return rank(x)!.action.server
  }
  assert.notEqual(choose(4), prize.server)
  assert.equal(choose(3), prize.server)
  // Flood spends two clicks, so the ordinary advance alone falls short.
  const launch = add(g, 'seamless_launch', 'discard')
  launch.faceup = true
  assert.notEqual(choose(3), prize.server)
  launch.faceup = false
  const flood = add(g, 'flood_the_market', 'discard')
  flood.faceup = true
  assert.notEqual(choose(3), prize.server)
  flood.faceup = false
  // An empty server contributes nothing to the operation.
  g.move(third, 'discard')
  assert.notEqual(choose(3), prize.server)
})

test('Preserve the credits for a known Fujii steal when Charlotte can explain the advancement', () => {
  const g = fixture()
  const hidden = put(g, 'send_a_message', rez(g, 'tatu_bola', 'new').server)
  hidden.counters.advancement = 1
  const top = add(g, 'fujii_asset_retrieval', 'deck')
  rez(g, 'pharos', 'rd')
  put(g, 'gauss')
  g.runner.clicks = 2
  g.runner.credits = 5
  for (let i = 0; i < 5; i++) add(g, i < 3 ? 'sure_gamble' : 'gauss')
  const list = { charlotte_cacador: 3, nico_campaign: 3, send_a_message: 3, fujii_asset_retrieval: 3 }
  function choose() {
    const v = decisionView(g, { phase: 'action', side: 'runner', options: [...g['basics']('runner')] })
    const x = context(v, 'hard', { success: true, revealed: {
      side: 'runner', top: [top.id], size: v.corp.deck, handSize: 0, cursor: eventCursor(v),
    } }, list)
    const read = assessRemote(v, x.server(hidden.server)!, x.m.seen, x.opponent)
    return { server: rank(x)!.action.server, alternatives: read.advanceableAlternatives }
  }
  // Spending even one credit first leaves too little to break all of Pharos.
  assert.deepEqual(choose(), { server: 'rd', alternatives: 3 })
  for (let i = 0; i < 3; i++) add(g, 'charlotte_cacador', 'discard').faceup = true
  assert.deepEqual(choose(), { server: hidden.server, alternatives: 0 })
})
