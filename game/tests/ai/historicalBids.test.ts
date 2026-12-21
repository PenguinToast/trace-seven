import assert from 'node:assert/strict'
import test from 'node:test'
import { decide } from '../../ai.ts'
import { traceBoostNeeded } from '../../ai/trace.ts'
import { psi, resolveTrace } from '../../engine/cards/shared/events.ts'
import { add, fixture, play, put, rez, run } from '../rulings/rigCases.ts'
import { scored } from '../rulings/corpRulingsHelpers.ts'
import { decisionView, hardPilot } from './pilot.ts'

test('SEA Source counts link and both recurring pools, forces the tag by one and saves the follow-up money', () => {
  const g = fixture('nbn_making_news', 'kate_mac_mccaffrey_digital_tinker')
  g.corp.identity.counters.credit = 2
  put(g, 'compromised_employee').counters.credit = 1
  g.runner.credits = 4
  g.corp.credits = 5
  const op = add(g, 'sea_source')
  assert.equal(traceBoostNeeded(g.project('corp'), 3), 2)
  play(resolveTrace({ print: op.id }, 3)(g, op), d => hardPilot(g, d.side)(d))
  assert.equal(g.corp.credits, 3)
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.credits, 4)
})

test('The Runner evades lethal Punitive Counterstrike at a tie and keeps the rest of the bank', () => {
  const g = fixture(undefined, 'kate_mac_mccaffrey_digital_tinker')
  const op = add(g, 'punitive_counterstrike')
  g.flags.lastStolenPoints = 3
  g.runner.credits = 10
  play(resolveTrace({ print: op.id }, 5)(g, op), d => d.side === 'corp' ? 3 : hardPilot(g, 'runner')(d))
  assert.equal(g.runner.credits, 3)
  assert.ok(!g.winner)
})

test('An access trace spends the run purse first and cannot use spare trace credits for a paid steal', () => {
  // Kate needs three credits to tie. The employee pays part of the
  // bid only if the bad publicity credits run out first.
  for (const [badPub, cash, bid] of [[1, 5, 3], [4, 3, 3], [4, 2, 0]]) {
    const g = fixture('weyland_consortium_building_a_better_world', 'kate_mac_mccaffrey_digital_tinker')
    const agenda = put(g, 'napd_contract', 'new')
    agenda.counters.advancement = 2
    const shield = rez(g, 'ash_2x3zb9cy', agenda.server!)
    put(g, 'compromised_employee').counters.credit = 1
    g.corp.badPub = badPub
    g.corp.credits = 0
    g.runner.credits = cash
    g.runner.clicks = 0
    const pilot = hardPilot(g, 'runner', { hedge_fund: 8, napd_contract: 1, ash_2x3zb9cy: 1 })
    const bids: number[] = []
    play(g.makeRun(agenda.server!), d => {
      const i = pilot(d)
      if (d.traceBid && d.side === 'runner') bids.push(Number(d.options[i].mode))
      return i
    })
    assert.deepEqual(bids, [bid])
    assert.equal(g.runner.scored.includes(agenda), !!bid)
    assert.equal(shield.zone, bid ? 'installed' : 'discard')
  }
})

test('A reversed trace counts the Quarantine refund before it chooses the first safe tie', () => {
  const g = fixture()
  scored(g, 'net_quarantine')
  play(g.play(add(g, 'surveillance_sweep')))
  run(g)
  const source = add(g, 'sea_source')
  g.corp.credits = 0
  g.runner.credits = 7
  play(resolveTrace({ print: source.id }, 2)(g, source), d => hardPilot(g, d.side)(d))
  assert.equal(g.runner.tags, 0)
  assert.equal(g.runner.credits, 4)
  assert.equal(g.corp.credits, 1)
})

test('Gemini can land damage at strength five even against an unbeatable link', () => {
  const g = fixture()
  const ice = rez(g, 'gemini')
  run(g, ice)
  g.runner.credits = 20
  add(g, 'diesel')
  g.corp.credits = 4
  play(resolveTrace({ print: ice.id, arrow: 1 }, 2)(g, ice), d => hardPilot(g, d.side)(d))
  assert.equal(g.corp.credits, 1)
  assert.equal(g.runner.hand.length, 0)
  assert.ok(!g.winner)
})

test('The Corp forces a miss on The Future Perfect against a one-credit Runner', () => {
  const g = fixture()
  const card = add(g, 'the_future_perfect')
  g.runner.credits = 1
  g.runner.extraPoints = g.goal - 3
  g.check()
  run(g)
  play(psi(card.id)(g, card), d => {
    const v = decisionView(g, d)
    const a = decide(v, 'hard', {}, undefined, true, 0.3).action
    if (d.side === 'corp' && v.psiBid) assert.equal(a.mode, 2)
    return v.actions.indexOf(a)
  })
  assert.equal(card.marks.failedPsi, 1)
})

test('Mind Game redirects a penniless Runner away from agendas even when every central can redirect again', () => {
  const g = fixture('nisei_division_the_next_generation')
  for (const server of ['hq', 'rd', 'archives']) rez(g, 'mind_game', server)
  add(g, 'nisei_mk_ii')
  g.runner.credits = 0
  g.corp.credits = 9
  const bids: unknown[] = []
  play(g.makeRun('hq'), d => {
    const v = decisionView(g, d)
    const a = decide(v, 'hard', {}, undefined, true, 0.3).action
    if (d.side === 'corp' && v.psiBid) {
      assert.ok(bids.length < 2)
      bids.push([v.run?.server, a.mode])
    }
    return v.actions.indexOf(a)
  })
  assert.deepEqual(bids, [['hq', 1], ['archives', 0]])
  assert.equal(g.runner.scored.length, 0)
})

test('Ark Lockdown names a recoverable breaker in the heap even if the menu spans the whole pool', () => {
  const g = fixture()
  const target = add(g, 'corroder', 'discard')
  target.faceup = true
  play(g.play(add(g, 'ark_lockdown')), hardPilot(g, 'corp'))
  assert.ok(!g.runner.discard.includes(target))
})

test('Reclamation names recoverable Archives cards instead of unavailable designs', () => {
  const g = fixture()
  g.corp.clicks = 3
  g.corp.credits = 6
  const first = add(g, 'hedge_fund', 'discard')
  const second = add(g, 'hedge_fund', 'discard')
  play(g.play(add(g, 'reclamation_order')), hardPilot(g, 'corp'))
  assert.equal(first.zone, 'hand')
  assert.equal(second.zone, 'hand')
})
