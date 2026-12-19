import assert from 'node:assert/strict'
import test from 'node:test'
import { choose } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { varyPlay } from '../../ai/variation.ts'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import * as L from '../../engine/logMessages.ts'
import { policyRoll } from '../../policyRoll.ts'
import { start, step } from '../rulings/corpRulingsHelpers.ts'
import { add, fixture, put } from '../rulings/rigCases.ts'

function option(server: string, score: number, id?: string, card?: string) {
  const action = { key: [server, card].join('/'), kind: id ? 'play' : 'run', label: '', server, id, card }
  return { score, reason: '', action }
}

test('Extra copies of the same ice do not skew a tie or invite an unrelated install', () => {
  const x = context(fixture().project('corp'), 'hard', {}, { sure_gamble: 3 })
  const best = option('hq', 6, 'palisade', 'a')
  const other = option('rd', 6, 'palisade', 'a')
  const menu = [best, option('hq', 6, 'palisade', 'b'), other, option('new', 6, 'offworld_office'),
    option('archives', 5.6, 'tithe')]
  assert.equal(varyPlay(x, best, menu, 0.49), best)
  assert.equal(varyPlay(x, best, menu, 0.51), other)
  assert.equal(varyPlay(x, best, menu, 0.99), other)
  const urgent = option('hq', 20, 'palisade')
  assert.equal(varyPlay(x, urgent, [other, option('rd', 20, 'tithe')], 0.99), urgent)
})

test('A speculative run may switch between unknown roots, never away from a remembered or advanced target', () => {
  const g = fixture()
  const a = put(g, 'offworld_office', 'new'), b = put(g, 'spin_doctor', 'new')
  const first = option(a.server!, 5), other = option(b.server!, 4.8)
  const pick = (roll: number, knownRoots = {}) => {
    const x = context(g.project('runner'), 'hard', { knownRoots }, { offworld_office: 1, spin_doctor: 1 })
    return varyPlay(x, first, [first, option('rd', 5), other], roll)
  }
  assert.equal(pick(0.6), first)
  assert.equal(pick(0.99), other)
  assert.equal(pick(0.99, { [a.uid]: a.id }), first)
  a.counters.advancement = 1
  assert.equal(pick(0.99), first)
})

function tiedRemotes() {
  const g = fixture()
  const servers = [put(g, 'offworld_office', 'new').server, put(g, 'spin_doctor', 'new').server]
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  const options = [...g['basics']('runner')].filter(a => a.kind === 'run' && servers.includes(a.server))
  g['current'] = { side: 'runner', phase: 'action', options }
  return g
}

test('Closed-list Skirmish pilots vary tied runs without changing unseeded or scripted play', () => {
  const g = tiedRemotes()
  const v = g.project('runner')
  for (const tier of [0, 0.5, 1, 1.5, 2]) {
    const pick = (roll?: number, practice = true) => choose(v, tier, {}, undefined, practice, roll)
    assert.notEqual(pick(0), pick(0.99))
    assert.equal(pick(), pick(0))
    assert.equal(pick(0, false), pick(0.99, false))
  }
})

test('Extra events, private captions and a reissued menu preserve the sampled run', () => {
  const g = tiedRemotes()
  function sample() {
    const v = g.project('runner')
    const roll = policyRoll('rig-rulings', v, g.decisionNumber)
    const key = choose(v, 'hard', {}, undefined, true, roll)
    return { roll, key, server: v.actions.find(a => a.key === key)!.server, count: v.eventCount }
  }
  const before = sample()
  assert.ok(before.roll !== undefined)
  g.log(L.runner(L.msg('Pass priority')), 'runner')
  g.effect('system', L.runner(L.msg('Pass priority')))
  g.reissueMenu('another-build')
  const after = sample()
  assert.notEqual(after.key, before.key)
  assert.notEqual(after.count, before.count)
  assert.equal(after.roll, before.roll)
  assert.equal(after.server, before.server)
})

test('Manual windows, a hold and a response stop cannot reroll the Corp’s choice of central to protect', () => {
  const seed = 'offers2'
  function sample(g: Match) {
    const v = g.project('corp')
    const roll = policyRoll(seed, v, g.decisionNumber)
    assert.ok(roll !== undefined)
    const key = choose(v, 'hard', {}, undefined, true, roll)
    const { kind, id, server } = v.actions.find(a => a.key === key)!
    return { key, choice: { roll, kind, id, server } }
  }
  const smart = new Match(seed, decks['starter-corp'], decks['starter-runner'])
  start(smart)
  const v = smart.project('corp')
  const target = (roll: number) => {
    const key = choose(v, 'hard', {}, undefined, true, roll)
    return v.actions.find(a => a.key === key)!.server
  }
  assert.notEqual(target(0), target(0.99))
  const first = sample(smart)
  smart.apply('corp', first.key)
  const second = sample(smart)
  assert.notEqual(first.choice.roll, second.choice.roll)

  for (const control of ['windows', 'hold', 'stop/response/always']) {
    const g = new Match(seed, decks['starter-corp'], decks['starter-runner'])
    start(g)
    const stale = sample(g).key
    const seat = control === 'windows' ? 'corp' : 'runner'
    g.apply(seat, control)
    assert.equal(g.project(seat).phase, 'response')
    step(g, 'continue')
    const current = sample(g)
    assert.deepEqual(current.choice, first.choice)
    assert.throws(() => g.apply('corp', stale))
    g.apply('corp', current.key)
    if (control !== 'hold') step(g, 'continue')
    assert.deepEqual(sample(g).choice, second.choice)
  }
})
