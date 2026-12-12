import assert from 'node:assert/strict'
import test from 'node:test'
import { decide } from '../../ai.ts'
import type { Decision } from '../../engine/api.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

function table() {
  const g = fixture()
  g.corp.credits = 10
  g.runner.credits = 1
  const list: Record<string, number> = { sure_gamble: 3, fermenter: 3, leech: 2 }
  function respond(d: Decision) {
    if (d.side !== 'corp') return next(d)
    const v = decisionView(g, d)
    const choice = decide(v, 'hard', {}, list)
    assert.ok(!choice.genericYes, d.prompt)
    return v.actions.indexOf(choice.action)
  }
  function action() {
    g.active = 'corp'
    g.corp.clicks = 3
    const options = [...g['basics']('corp')]
    return options[respond({ side: 'corp', phase: 'action', options })]
  }
  return { g, respond, action, list }
}

test('A purge can deny a large cash-out, but one growing counter or a rich Runner can wait', () => {
  const { g, action } = table()
  const f = put(g, 'fermenter')
  assert.notEqual(action().kind, 'purge')
  f.counters.virus = 4
  assert.equal(action().kind, 'purge')
  g.runner.credits = 12
  assert.notEqual(action().kind, 'purge')
  g.runner.credits = 1
  const agenda = put(g, 'offworld_office', 'new')
  agenda.counters.advancement = 1
  assert.equal(action().kind, 'advance')
})

test('Deny the smaller payout when it would fund a winning steal through otherwise unaffordable ice', () => {
  const { g, action, list } = table()
  list.marjanah = 1
  // Marjanah needs six credits. Cashing out after the turn-start
  // counter supplies six, while a purged Fermenter supplies only two.
  rez(g, 'maskirovka', 'hq')
  put(g, 'marjanah')
  put(g, 'fermenter').counters.virus = 2
  add(g, 'offworld_office')
  g.runner.credits = 0
  assert.notEqual(action().kind, 'purge')
  g.runner.extraPoints = g.goal - 2
  g.check()
  assert.equal(action().kind, 'purge')
  rez(g, 'pharos', 'hq')
  assert.notEqual(action().kind, 'purge')
})

test('Close a winning route with ice when the same cash-out would regrow after every purge', () => {
  const { g, action, list } = table()
  list.marjanah = 1
  rez(g, 'maskirovka', 'hq')
  put(g, 'marjanah')
  put(g, 'fermenter').counters.virus = 1
  g.runner.credits = 0
  g.runner.extraPoints = g.goal - 2
  add(g, 'offworld_office')
  const ice = add(g, 'afshar')
  g.check()
  // One credit to install, three to rez. If it stays offline the
  // Runner can still cash out, pay six to pass and steal from HQ.
  g.corp.credits = ice.card.cost!
  assert.equal(action().kind, 'purge')
  g.corp.credits++
  const guard = action()
  assert.equal(guard.card, ice.uid)
  assert.equal(guard.server, 'hq')
})

test('Medium can restore a scoring remote with a purge, but changes plans if the counters come right back', () => {
  const { g } = table()
  g.active = 'corp'
  g.corp.clicks = 3
  g.corp.credits = 20
  rez(g, 'palisade', 'new')
  const breaker = put(g, 'audrey_v2')
  breaker.counters.virus = 6
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  for (let i = 0; i < 3; i++) add(g, 'offworld_office')
  const memory = {}
  const act = () => decide(decisionView(g, { side: 'corp', phase: 'action', options: g['basics']('corp') }),
    'medium', memory).action.kind
  assert.equal(act(), 'purge')
  g.turn++
  assert.notEqual(act(), 'purge')
  breaker.counters.virus = 0
  assert.equal(act(), 'play')
})

test('A growing Botulus still breaks a single subroutine next turn. Audrey loses the break', () => {
  for (const id of ['botulus', 'audrey_v2']) {
    const { g, action, list } = table()
    list[id] = 1
    rez(g, 'palisade', 'hq')
    put(g, id).counters.virus = 4
    add(g, 'sure_gamble')
    add(g, 'offworld_office')
    g.runner.extraPoints = g.goal - 2
    g.check()
    assert.equal(action().kind === 'purge', id === 'audrey_v2', id)
  }
})

test('Mavirus acts before a payout or a recurring derez, without waiting for a run', () => {
  for (const id of ['fermenter', 'tranquilizer']) {
    const { g, respond, list } = table()
    list[id] = 2
    const ice = rez(g, 'pharos', 'rd')
    const target = put(g, id)
    target.counters.virus = id === 'fermenter' ? 3 : 2
    const grid = put(g, 'mavirus', 'hq')
    play(g.window(id === 'fermenter' ? 'response' : 'start-window'), respond)
    assert.equal(grid.zone, 'discard', id)
    assert.equal(target.counters.virus, 0)
    assert.equal(g.corp.credits, 7)
    if (id === 'tranquilizer') {
      play(g.emit('turnStart'))
      assert.ok(ice.rezzed)
    }
  }
})

test('Mavirus keeps the rez money for HQ and takes a free purge on access', () => {
  const { g, respond } = table()
  const ice = put(g, 'pharos', 'hq')
  add(g, 'offworld_office')
  const grid = put(g, 'mavirus', 'rd')
  const cash = put(g, 'fermenter')
  cash.counters.virus = 3
  g.corp.credits = ice.card.cost!
  play(g.window('response'), respond)
  assert.equal(grid.rezzed, false)
  assert.equal(cash.counters.virus, 3)
  g.runner.credits = 15
  play(g.access(grid), respond)
  assert.equal(cash.counters.virus, 0)
  assert.equal(g.corp.credits, ice.card.cost)
})

test('A scored Cyberdex Sandbox can buy a purge on an empty board only once per turn', () => {
  const { g, action, respond } = table()
  g.move(add(g, 'cyberdex_sandbox'), 'scored')
  g.corp.credits = 2
  const first = action()
  assert.equal(first.kind, 'purge')
  play(first.exec!(), respond)
  assert.equal(g.corp.credits, 6)
  assert.notEqual(action().kind, 'purge')
})

test('Heliamphora can make a free purge dangerous. Removing selected counters leaves HQ intact', () => {
  const { g, action, respond, list } = table()
  list.heliamphora = 1
  const plant = put(g, 'heliamphora')
  const cash = put(g, 'fermenter')
  cash.counters.virus = 3
  const leech = put(g, 'leech')
  leech.counters.virus = 6
  const agenda = add(g, 'offworld_office')
  const clear = add(g, 'business_as_usual')
  play(g.access(add(g, 'mavirus', 'deck')), respond)
  assert.equal(cash.counters.virus, 3)
  const selected = action()
  assert.equal(selected.card, clear.uid)
  play(selected.exec!(), respond)
  assert.equal(cash.counters.virus ?? 0, 0)
  assert.equal(leech.counters.virus, 6)
  assert.equal(agenda.zone, 'hand')
  assert.equal(plant.zone, 'installed')
})
