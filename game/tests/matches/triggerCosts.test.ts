import test from 'node:test'
import assert from 'node:assert/strict'
import { fixture, install, live } from '../rulings/corpRulingsHelpers.ts'
import { actions, move, reopen } from './driver.ts'
import { answer, card, choose, hq, installed, table } from './rigBoard.ts'
import { begin, finish, target } from './roots.ts'

function runnerStart(credits: number, ...rig: string[]) {
  const g = table(['algernon', ...rig], { active: 'corp', credits, identity: 'adam_compulsive_hacker' })
  return choose(g, a => a.kind === 'credit', a => a.kind === 'end-turn')
}

test('Drug Dealer can leave too little for Algernon, even in a scheduled order', () => {
  const g = runnerStart(2, 'drug_dealer')
  const orderKeys = ['drug_dealer', 'algernon'].map(id => actions(g).find(card(id))!.key)
  move(g, orderKeys[0], { orderKeys })
  finish(g)
  assert.equal(g.runner.credits, 1)
  assert.equal(g.runner.clicks, 4)
  assert.equal(installed(g, 'algernon').marks.used, undefined)
})

test('Algernon can go first, or accept or decline after Drug Dealer leaves exactly two credits', () => {
  const first = choose(runnerStart(2, 'drug_dealer'), card('algernon'), answer(true))
  finish(first)
  assert.equal(first.runner.credits, 0)
  assert.equal(first.runner.clicks, 5)

  const start = move(runnerStart(3, 'drug_dealer'), card('drug_dealer'))
  assert.equal(start.runner.credits, 2)
  for (const buy of [true, false]) {
    const g = move(reopen(start), answer(buy))
    finish(g)
    assert.equal(g.runner.credits, buy ? 0 : 2)
    assert.equal(g.runner.clicks, buy ? 5 : 4)
  }
})

test('Rezeki can enable Algernon in the same turn-start window', () => {
  const g = runnerStart(1, 'rezeki')
  assert.equal(g.runner.credits, 2)
  move(g, answer(true))
  finish(g)
  assert.equal(g.runner.credits, 0)
  assert.equal(g.runner.clicks, 5)
})

test('Algernon respects the spending restrictions on Multithreader and Spinal Modem', () => {
  for (const source of ['multithreader', 'spinal_modem']) {
    const g = move(runnerStart(2, 'drug_dealer', source), card('drug_dealer'))
    const usable = source === 'multithreader'
    if (usable) move(g, answer(true))
    finish(g)
    assert.equal(g.runner.credits, 1)
    assert.equal(installed(g, source).counters.credit, usable ? 0 : 2)
    assert.equal(g.runner.clicks, usable ? 5 : 4)
  }
})

test('An older game saved on an unaffordable Algernon offer can still decline', () => {
  const old = move(runnerStart(3, 'drug_dealer'), card('drug_dealer'))
  // Recreate the old decision boundary with only one credit remaining.
  old.runner.credits = 1
  const g = reopen(old)
  assert.deepEqual(actions(g).map(a => a.answer), [false])
  move(g, answer(false))
  finish(g)
  assert.equal(g.runner.credits, 1)
  assert.equal(g.runner.clicks, 4)
})

test('Early Premiere spends the last credit before Embolus can buy a power counter', () => {
  const g = fixture(true), embolus = live(g, 'embolus', 'hq')
  const premiere = live(g, 'early_premiere'), agenda = install(g, 'hostile_takeover', 'new')
  g.corp.credits = 1
  begin(g)
  choose(g, target(premiere), target(agenda))
  finish(g)
  assert.equal(agenda.counters.advancement, 1)
  assert.ok(!embolus.counters.power)
  assert.equal(g.corp.credits, 0)
  assert.equal(g.corp.hand.length, 6)
})

test('PAD Campaign can fund Embolus before the mandatory draw', () => {
  const g = fixture(true), embolus = live(g, 'embolus', 'hq')
  live(g, 'pad_campaign')
  g.corp.credits = 0
  begin(g)
  assert.equal(g.corp.hand.length, 5)
  move(g, answer(true))
  finish(g)
  assert.equal(embolus.counters.power, 1)
  assert.equal(g.corp.credits, 0)
  assert.equal(g.corp.hand.length, 6)
})

test('Laamb and Engolo cannot both buy a subtype with the same two credits', () => {
  for (const first of ['laamb', 'engolo']) {
    const g = table(['laamb', 'engolo'], { ice: ['rototurret'], credits: 2 })
    choose(g, hq, card(first), answer(true))
    assert.equal(g.decisionState().choice.choose, 'paid-ability')
    assert.equal(g.runner.credits, 0)
    const ice = g.servers[0].ice[0]
    assert.equal(g.subtype(ice, 'barrier'), first === 'laamb')
    assert.equal(g.subtype(ice, 'code gate'), first === 'engolo')
    for (const p of g.rig) assert.equal(p.marks.painted === g.serial, p.id === first)
  }
})
