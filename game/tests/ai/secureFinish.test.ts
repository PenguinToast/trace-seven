import { reviewDecision } from '../../ai.ts'

import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

test('Build a winning room before risking a steal, waiting a turn when the rez needs funding', () => {
  for (const wall of ['palisade', 'logjam']) {
    const g = fixture('mirrormorph_endless_iteration')
    g.turn = 10
    g.corp.credits = 7
    g.corp.extraPoints = g.runner.extraPoints = 5
    g.runner.credits = 20
    put(g, 'carmen')
    add(g, 'sure_gamble')
    rez(g, 'palisade', 'hq')
    rez(g, 'palisade', 'rd')
    const list: Record<string, number> = { palisade: 2, hedge_fund: g.corp.deck.length }
    const target = 'melies_city_luxury_line'
    for (const id of [target, 'cerebral_overwriter', 'anemone', 'seamless_launch', 'end_of_the_line', wall]) {
      add(g, id)
      list[id] = (list[id] ?? 0) + 1
    }
    g['lists'].corp = list
    g.check()
    const pilot = hardPilot(g, 'corp', { carmen: 1, sure_gamble: 9 })
    const turn = (draw = true) => {
      g.active = 'corp'
      g.serial++
      g.turn++
      if (draw) play(g.draw('corp', 1))
      g.corp.clicks = 3
      play(g['actionPhase']('corp', g.corp), pilot)
      play(g['discardPhase']('corp'), pilot)
      g.active = 'runner'
      g.serial++
    }
    turn(false)
    const room = g.servers.find(s => s.id.startsWith('remote') && s.ice.some(t => t.id === wall))
    assert.ok(room)
    if (wall === 'logjam') {
      assert.equal(room.root.length, 0)
      assert.equal(g.corp.credits, 9)
      turn()
    }
    assert.ok(room.root.some(t => t.id === target))
    play(g.makeRun(room.id), pilot)
    assert.ok(room.ice.some(t => t.id === wall && t.rezzed))
    assert.throws(turn, () => g.winner === 'corp')
  }
})

test('Reject a waiting line with an open HQ or ice that would forfeit the winning points', () => {
  for (const wall of ['logjam', 'archer']) {
    const g = fixture()
    g.active = 'corp'
    g.corp.clicks = 2
    g.corp.credits = 7
    g.runner.extraPoints = 5
    g.corp.extraPoints = 3
    g.move(add(g, 'offworld_office'), 'scored', 'corp')
    put(g, wall, 'new')
    if (wall === 'archer') rez(g, 'palisade', 'hq')
    rez(g, 'palisade', 'rd')
    add(g, 'melies_city_luxury_line')
    add(g, 'seamless_launch')
    g['lists'].corp = { [wall]: 1, offworld_office: 1, melies_city_luxury_line: 1,
      seamless_launch: 1, palisade: wall === 'archer' ? 2 : 1, hedge_fund: 8 }
    g.check()
    const view = decisionView(g, { side: 'corp', phase: 'action', options: [...g['basics']('corp')] })
    const forecast = reviewDecision(view, 'hard', {}, { sure_gamble: 8 })
    assert.equal(forecast.nextScore.length, 0)
  }
})
