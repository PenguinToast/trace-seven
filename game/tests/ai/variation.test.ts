import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { varyPlay } from '../../ai/variation.ts'
import { fixture, put } from '../rulings/rigCases.ts'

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
