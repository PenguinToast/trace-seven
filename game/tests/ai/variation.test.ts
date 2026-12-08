import assert from 'node:assert/strict'
import test from 'node:test'
import { choose } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { varyPlay } from '../../ai/variation.ts'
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

test('Closed-list Skirmish pilots vary tied runs without changing unseeded or scripted play', () => {
  const g = fixture()
  const servers = [put(g, 'offworld_office', 'new').server, put(g, 'spin_doctor', 'new').server]
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  const options = [...g['basics']('runner')].filter(a => a.kind === 'run' && servers.includes(a.server))
  g['current'] = { side: 'runner', phase: 'action', options }
  const v = g.project('runner')
  for (const tier of [0, 0.5, 1, 1.5, 2]) {
    const pick = (roll?: number, practice = true) => choose(v, tier, {}, undefined, practice, roll)
    assert.notEqual(pick(0), pick(0.99))
    assert.equal(pick(), pick(0))
    assert.equal(pick(0, false), pick(0.99, false))
  }
})
