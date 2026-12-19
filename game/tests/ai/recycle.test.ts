import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { recoverStack } from '../../ai/runner/recycle.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

function exhausted(id: string) {
  const g = fixture('jinteki_potential_unleashed')
  g.runner.deck = []
  for (let i = 0; i < 12; i++) add(g, 'sure_gamble', 'discard')
  add(g, id, 'discard')
  return g
}

function forecast(g: ReturnType<typeof fixture>) {
  const v = decisionView(g, { side: 'runner', phase: 'action', options: g['clickActions']('runner') })
  return recoverStack(context(v, 'hard', {}, {}), { action: { kind: '', key: '', label: '' }, score: 0, reason: '' }).sequence
}

test('Either reset can be funded and returned from the heap or replayed through a new install', () => {
  for (const id of ['levy_ar_lab_access', 'ashen_epilogue']) for (const route of ['deja_vu', 'same_old_thing']) {
    const g = exhausted(id)
    const replay = route === 'same_old_thing'
    const payout = replay ? 'armitage_codebusting' : 'easy_mark'
    if (replay) put(g, payout)
    else add(g, payout)
    add(g, route)
    g.runner.credits = replay ? 3 : 4
    g.runner.clicks = replay ? 4 : 3
    g.runner.credits--
    assert.equal(forecast(g), undefined)
    g.runner.credits++
    const line = forecast(g)!
    assert.ok(line.includes(payout) && line.includes(route))
    assert.equal(line.at(-1), id)
    play(g['actionPhase']('runner', g.runner), hardPilot(g, 'runner', {}))
    assert.equal(g.runner.hand.length, 5)
    assert.ok(g.runner.deck.length > 0)
    assert.equal(g.runner.credits, 0)
  }
})

test('The Runner preserves its last replay when the heap is locked or no draws remain', () => {
  for (const constraint of ['blacklist', 'genetics_pavilion']) {
    const g = exhausted('levy_ar_lab_access')
    const old = put(g, 'same_old_thing')
    rez(g, constraint, 'new')
    if (constraint === 'genetics_pavilion') {
      add(g, 'sure_gamble', 'deck')
      add(g, 'sure_gamble', 'deck')
      play(g.draw('runner', 2))
    }
    g.runner.credits = 5
    g.runner.clicks = 2
    assert.equal(forecast(g), undefined)
    play(g['actionPhase']('runner', g.runner), hardPilot(g, 'runner', {}))
    assert.equal(old.zone, 'installed')
  }
})

test('Two nearly empty payouts can fund a replay, but neither can be counted twice', () => {
  const g = exhausted('levy_ar_lab_access')
  put(g, 'same_old_thing')
  const first = put(g, 'armitage_codebusting')
  first.counters.credit = 2
  g.runner.credits = 1
  g.runner.clicks = 4
  assert.equal(forecast(g), undefined)
  const second = put(g, 'armitage_codebusting')
  second.counters.credit = 2
  g.runner.credits = 1
  assert.deepEqual(forecast(g), [first.id, second.id, 'same_old_thing', 'levy_ar_lab_access'])
  play(g['actionPhase']('runner', g.runner), hardPilot(g, 'runner', {}))
  assert.equal(g.runner.hand.length, 5)
  assert.equal(g.runner.credits, 0)
})

test('The last multi-card draw can supply both heap recovery and its missing funding', () => {
  const g = exhausted('levy_ar_lab_access')
  add(g, 'diesel')
  add(g, 'sure_gamble', 'deck')
  add(g, 'easy_mark', 'deck')
  add(g, 'deja_vu', 'deck')
  g.runner.credits = 4
  g.runner.clicks = 4
  const list = { levy_ar_lab_access: 1, diesel: 1, sure_gamble: 13, easy_mark: 1, deja_vu: 1 }
  const v = decisionView(g, { side: 'runner', phase: 'action', options: g['clickActions']('runner') })
  v.decklist = list
  const pick = recoverStack(context(v, 'hard', {}, {}), { action: v.actions[0], score: 0, reason: '' })
  assert.equal(pick.action.id, 'diesel')
  assert.equal(pick.dig?.probability, 1)
  assert.ok(pick.dig?.sets?.some(set => set.includes('easy_mark') && set.includes('deja_vu')))
  const memory: Memory = {}
  play(g['actionPhase']('runner', g.runner), d => {
    if (d.side !== 'runner') return next(d)
    const live = decisionView(g, d)
    live.decklist = list
    return live.actions.indexOf(decide(live, 'hard', memory, {}).action)
  })
  assert.equal(g.runner.hand.length, 5)
  assert.ok(g.runner.deck.length > 3)
})
