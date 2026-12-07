import assert from 'node:assert/strict'
import test from 'node:test'
import { choose } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { agendaRoom } from '../../ai/corp/scoring.ts'
import { skip } from '../../ai/shared.ts'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'

function scoringWindow() {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 3
  g.corp.credits = 12
  g.runner.credits = 3
  const layer = put(g, 'bran_1_0', 'new')
  const site = layer.server!
  const agenda = add(g, 'send_a_message')
  add(g, 'offworld_office')
  for (let i = 0; i < 3; i++) {
    add(g, 'hedge_fund')
    add(g, 'sure_gamble')
  }
  g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
  return { g, site, agenda, rezCost: layer.card.cost! }
}

const pressure = { sure_gamble: 8, tailgate: 3 }

test('A likely HQ multiaccess opens a narrow scoring window until the last listed copy is gone', () => {
  const { g, site, agenda } = scoringWindow()
  function commits(list: Record<string, number>) {
    const v = g.project('corp')
    const key = choose(v, 'hard', {}, list)
    const play = v.actions.find(a => a.key === key)!
    return play.card === agenda.uid && play.server === site
  }
  assert.equal(commits({ sure_gamble: 11 }), false)
  assert.equal(commits(pressure), true)
  g.runner.deck.splice(0, 3)
  for (let i = 0; i < 3; i++) g.move(add(g, 'tailgate', 'deck'), 'discard')
  assert.equal(commits(pressure), false)
})

test('The Corp can only split a flooded HQ into a costlier, funded remote without offering the winning steal', () => {
  const { g, site, agenda, rezCost } = scoringWindow()
  function commits(id = agenda.uid) {
    const x = context(g.project('corp'), 'hard', {}, pressure)
    return agendaRoom(x, x.server(site)!, x.face(id)!) !== skip
  }
  g.corp.credits = 4 + rezCost
  assert.equal(commits(), false)
  g.corp.credits = 5 + rezCost
  assert.equal(commits(), true)
  assert.equal(commits(g.corp.hand.find(t => t.id === 'offworld_office')!.uid), false)
  const launch = add(g, 'seamless_launch')
  assert.equal(commits(), false)
  g.move(launch, 'discard')
  g.runner.credits = 5
  assert.equal(commits(), false)
  g.runner.credits = 3
  const ice = rez(g, 'palisade', 'hq')
  assert.equal(commits(), false)
  g.move(ice, 'discard')
  assert.equal(commits(), true)
  g.addToScore(add(g, 'send_a_message'), 'runner')
  g.check()
  assert.equal(commits(), false)
})
