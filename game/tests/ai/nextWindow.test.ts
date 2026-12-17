import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { add, fixture, next, play, put, rez, type Answer } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

// Offworld pays for either line. With one click left, placing ice
// on R&D delays the next score by a turn.
function afterOffworld({ conduit = false, matchPoint = false, seamless = false, extraRD = [] as string[] } = {}) {
  const g = fixture()
  g.active = 'corp'
  g.turn = 4
  g.corp.clicks = 1
  g.runner.credits = 4
  const room = rez(g, 'palisade', 'new').server
  rez(g, 'palisade', 'hq')
  if (conduit) put(g, 'conduit').counters.virus = 2
  const first = put(g, 'offworld_office', room)
  first.counters.advancement = 4
  g.corp.credits = 0
  if (matchPoint) g.corp.extraPoints = g.goal - 4
  const second = add(g, 'project_ingatan')
  const ice = add(g, 'palisade')
  add(g, 'offworld_office', 'deck')
  g.corp.deck.reverse()
  const decklist: Record<string, number> = { hedge_fund: 8, offworld_office: 2, palisade: 3, project_ingatan: 1 }
  if (seamless) {
    add(g, 'seamless_launch')
    decklist.seamless_launch = 1
  }
  for (const id of extraRD) {
    add(g, id, 'deck')
    decklist[id] = (decklist[id] ?? 0) + 1
  }

  const memory: Memory = {}
  const pilot: Answer = d => {
    if (d.side !== 'corp') return next(d)
    const v = decisionView(g, d)
    v.decklist = decklist
    return v.actions.indexOf(decide(v, 'hard', memory, { sure_gamble: 8, conduit: Number(conduit) }).action)
  }
  const act = () => play(g.actionPhase('corp', g.corp), pilot)
  function nextTurn() {
    play(g.beginTurn('corp', g.corp), pilot)
    act()
  }
  act()
  assert.equal(first.zone, 'scored')
  return { g, pilot, nextTurn, room, second, ice }
}

test('After scoring Offworld, stop repeated Conduit accesses and still fund the next remote score', () => {
  const { g, pilot, nextTurn, room, ice, second } = afterOffworld({ conduit: true })
  assert.equal(ice.server, 'rd')
  assert.equal(second.zone, 'hand')
  play(g.beginTurn('runner', g.runner), pilot)
  play(g.makeRun('rd'), pilot)
  assert.ok(ice.rezzed)
  nextTurn()
  assert.equal(second.server, room)
  nextTurn()
  assert.equal(second.zone, 'scored')
})

test('Keep the faster score against single accesses or when it wins despite Conduit', () => {
  const single = afterOffworld()
  assert.equal(single.second.server, single.room)
  single.nextTurn()
  assert.equal(single.second.zone, 'scored')

  const win = afterOffworld({ conduit: true, matchPoint: true })
  assert.equal(win.second.server, win.room)
  assert.throws(win.nextTurn, () => win.g.winner === 'corp')
})

test('Score first when Seamless Launch leaves a click to defend R&D on the scoring turn', () => {
  const extraRD = ['offworld_office', 'send_a_message', 'end_of_the_line']
  const basic = afterOffworld({ extraRD })
  assert.equal(basic.ice.server, 'rd')
  assert.equal(basic.second.zone, 'hand')

  const fast = afterOffworld({ extraRD, seamless: true })
  assert.equal(fast.second.server, fast.room)
  assert.equal(fast.ice.zone, 'hand')
  fast.nextTurn()
  assert.equal(fast.second.zone, 'scored')
  assert.equal(fast.ice.server, 'rd')
  play(fast.g.beginTurn('runner', fast.g.runner), fast.pilot)
  play(fast.g.makeRun('rd'), fast.pilot)
  assert.ok(fast.ice.rezzed)
})

test('Bank before exposing Let Them Dream twice when the Runner could fetch Euler', () => {
  const g = fixture('haas_bioroid_precision_design', 'magdalene_keino_chemutai_cryptarchitect')
  g.active = 'corp'
  g.turn = 3
  g.corp.clicks = 1
  g.runner.credits = 18
  const room = rez(g, 'sleipnir', 'new').server
  put(g, 'drafter', 'hq')
  put(g, 'drafter', 'rd')
  g.move(add(g, 'melies_city_luxury_line'), 'scored', 'corp')
  g.check()
  add(g, 'let_them_dream')
  add(g, 'let_them_dream')
  add(g, 'seamless_launch')
  add(g, 'manegarm_skunkworks')
  for (let i = 0; i < 2; i++) add(g, 'midnight_3_arcology', 'deck')
  for (let i = 0; i < 8; i++) add(g, 'sure_gamble', 'deck')
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  add(g, 'self_modifying_code', 'deck')
  add(g, 'euler', 'deck')

  function lastClick(credits: number) {
    g.corp.credits = credits
    const v = decisionView(g, { side: 'corp', phase: 'action', options: [...g['basics']('corp')] })
    v.decklist = { hedge_fund: 8, sleipnir: 1, drafter: 2, melies_city_luxury_line: 1,
      let_them_dream: 2, seamless_launch: 1, manegarm_skunkworks: 1, midnight_3_arcology: 2 }
    return decide(v, 'hard', {}, { sure_gamble: 20, self_modifying_code: 1, euler: 1 }).action
  }
  // With no bank, even Seamless and two advances need a second turn.
  // Taking the credit now lets two credits and an install next turn
  // fund the same score date with only one chance to attack the remote.
  assert.equal(lastClick(0).kind, 'credit')
  const funded = lastClick(3)
  assert.equal(funded.id, 'let_them_dream')
  assert.equal(funded.server, room)
})
