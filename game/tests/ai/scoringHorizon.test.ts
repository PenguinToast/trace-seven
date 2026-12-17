import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, reviewDecision, type Memory } from '../../ai.ts'
import { cardAbilities } from '../../engine/actions.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

test('After carrying two agendas, score the one that pays for the winning follow-up before the last draw', () => {
  const g = fixture()
  g.active = 'corp'
  g.turn = 4
  g.corp.clicks = 3
  g.corp.extraPoints = g.goal - 5
  g.check()
  rez(g, 'palisade', 'hq')
  rez(g, 'palisade', 'rd')
  put(g, 'palisade', 'new')
  const office = add(g, 'offworld_office')
  const message = add(g, 'send_a_message')
  g.corp.deck.length = 3
  const memory = { hqFlood: { turn: 3, count: 1, points: g.corp.points } }
  function assess(cash: number) {
    g.corp.credits = cash
    const v = decisionView(g, { side: 'corp', phase: 'action', options: [...g['basics']('corp')] })
    const review = reviewDecision(v, 2, memory, { sure_gamble: 3 })
    assert.equal(memory.hqFlood.count, 1)
    assert.equal(review.selected.action.key, decide(v, 2, structuredClone(memory), { sure_gamble: 3 }).action.key)
    return review
  }
  const poor = assess(8)
  assert.equal(poor.selected.action.card, office.uid)
  const sequence = poor.scoring.find(s => s.action === poor.selected.action.key)!
  assert.deepEqual(sequence.windows.map(w => [w.agenda.id, w.score]), [['offworld_office', 1], ['send_a_message', 3]])
  assert.equal(assess(11).selected.action.card, message.uid)
})

test('Fill another protected room to score Méliès from HQ with Flood and Nanomanagement next turn', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 3
  rez(g, 'pharos', 'hq')
  for (let i = 0; i < 4; i++) {
    const room = rez(g, 'palisade', 'new').server
    if (i < 2) rez(g, 'nico_campaign', room)
  }
  const asset = add(g, 'tiered_subscription')
  const agenda = add(g, 'melies_city_luxury_line')
  add(g, 'flood_the_market')
  add(g, 'nanomanagement')
  g.corp.credits = 9
  const memory: Memory = {}
  function act() {
    const options = [...g['basics']('corp'), ...cardAbilities(g, 'corp', { phase: 'action', rez: true, score: true })]
    const pilot = (d: Parameters<typeof decisionView>[1]) => {
      const v = decisionView(g, d)
      v.decklist = { nico_campaign: 2, fully_operational: 3, nanomanagement: 1, flood_the_market: 2, tiered_subscription: 1,
        melies_city_luxury_line: 3, palisade: 4, pharos: 1 }
      return v.actions.indexOf(decide(v, 2, memory, { sure_gamble: 3 }).action)
    }
    const a = options[pilot({ phase: 'action', side: 'corp', options })]
    play(a.exec!(), pilot)
    return a
  }
  assert.equal(act().id, asset.id)
  for (let i = 0; i < 6 && g.corp.clicks; i++) act()
  assert.ok(g.corp.hand.includes(agenda))
  g.turn++
  g.serial += 2
  g.corp.clicks = 3
  for (let i = 0; i < 8 && !g.corp.points; i++) act()
  assert.equal(g.corp.points, 3)
})

test('An optional HQ shuffle keeps the funded winning pair behind ice and returns the duplicate', () => {
  const g = fixture()
  const stolen = add(g, 'next_big_thing')
  play(g.access(stolen))
  g.active = 'corp'
  g.corp.clicks = 1
  g.corp.extraPoints = g.goal - 5
  g.check()
  rez(g, 'palisade', 'hq')
  rez(g, 'palisade', 'new')
  add(g, 'offworld_office')
  add(g, 'offworld_office')
  add(g, 'send_a_message')
  play(g['actionPhase']('corp', g.corp), hardPilot(g, 'corp', { sure_gamble: 8 }))
  assert.equal(stolen.counters.agenda ?? 0, 0)
  assert.deepEqual(g.corp.hand.filter(f => f.card.type === 'agenda').map(f => f.id).sort(),
    ['offworld_office', 'send_a_message'])
})
