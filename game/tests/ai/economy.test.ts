import assert from 'node:assert/strict'
import test from 'node:test'
import { choose } from '../../ai.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'

// Swap the descriptions on two modes. Submit the AI's wire key to the
// corresponding legal effect and check the actual payment and outcome.
function activate(g: ReturnType<typeof fixture>, id: string) {
  const side = g.active
  const options = g['paid'](side, 'action', true, true).filter(a => a.id === id)
  assert.equal(options.length, 2)
  const actions = options.map(({ exec, ...a }, i) => ({
    ...a, label: options[1 - i].label, key: String(i),
  }))
  const view = { ...g.project(side), decklist: undefined, decision: side, phase: 'action', actions }
  play(options[Number(choose(view, 'hard', {}))].exec!())
}

test('A tag deck cashes out Friend of a Friend for nine credits and a tag', () => {
  const g = fixture()
  const friend = put(g, 'friend_of_a_friend')
  put(g, 'manuel_lattes_de_moura')
  g.runner.credits = 1
  activate(g, friend.id)
  assert.equal(g.runner.credits, 10)
  assert.equal(g.runner.tags, 1)
  assert.ok(g.runner.discard.includes(friend))
})

test('Working Prototype spends five counters to return a resource when both payouts are available', () => {
  const g = fixture()
  const casts = put(g, 'daily_casts')
  const prototype = rez(g, 'working_prototype', 'new')
  prototype.counters.power = 5
  g.active = 'corp'
  g.corp.credits = 1
  activate(g, prototype.id)
  assert.equal(g.corp.credits, 7)
  assert.equal(prototype.counters.power, 0)
  assert.equal(g.runner.deck[0], casts)
})

test('The Corp recognizes the large payout on Vulture Fund and takes its bad publicity', () => {
  const g = fixture()
  g.active = 'corp'
  const fund = add(g, 'vulture_fund')
  g.corp.credits = 7
  const options = g['basics']('corp')
  const actions = options.map(({ exec, ...a }, i) => ({ ...a, label: '', key: String(i) }))
  const view = { ...g.project('corp'), decision: g.active, phase: 'action', actions }
  play(options[Number(choose(view, 'hard', {}))].exec!())
  assert.ok(g.corp.discard.includes(fund))
  assert.equal(g.corp.credits, 14)
  assert.equal(g.corp.badPub, 1)
})
