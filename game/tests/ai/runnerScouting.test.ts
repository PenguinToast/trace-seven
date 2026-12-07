import test from 'node:test'
import assert from 'node:assert/strict'
import { choose, type Difficulty } from '../../ai.ts'
import { observeDecision } from '../../ai/memory.ts'
import { rank } from '../../ai/policy.ts'
import { tagDamage } from '../../ai/runner/targets.ts'
import { add, fixture, next, play, put } from '../rulings/rigCases.ts'

function position(g: ReturnType<typeof fixture>, seen: string) {
  const options = [...g['basics']('runner'), ...g['paid']('runner', 'action', false, false)]
  g['current'] = { side: 'runner', phase: 'action', options }
  const v = g.project('runner')
  return observeDecision(v, 'hard', { shown: { [seen]: 1 } })
}

test('A tagged Runner who saw Retribution still takes Orbital Superiority with Deep Dive', () => {
  const g = fixture('nbn_reality_plus')
  g.runner.tags = 1
  g.runner.clicks = 1
  for (const server of ['rd', 'hq', 'archives']) g.flags['success:' + server] = 1
  const agenda = add(g, 'orbital_superiority', 'deck')
  add(g, 'palisade', 'deck')
  add(g, 'vrcation')
  add(g, 'echelon')
  add(g, 'deep_dive')
  const dive = g['basics']('runner').find(a => a.id === 'deep_dive')!
  const memory = { shown: { retribution: 1 } }
  play(dive.exec!(), d => {
    if (d.side === 'corp') return next(d)
    g['current'] = d
    const x = observeDecision(g.project('runner'), 'hard', memory)
    const choice = rank(x)!.action
    return x.v.actions.indexOf(choice)
  })
  assert.ok(g.runner.scored.includes(agenda))
})

test('Hard budgets one hit from the observed operation and caps damage per tag', () => {
  const g = fixture('nbn_reality_plus')
  assert.equal(tagDamage(position(g, 'retribution'), 3), 0)
  assert.equal(tagDamage(position(g, 'hypoxia'), 3), 1)
  const mind = position(g, 'mindscaping')
  assert.equal(tagDamage(mind, 1), 1)
  assert.equal(tagDamage(mind, 5), 3)
  const line = position(g, 'end_of_the_line')
  assert.equal(tagDamage(line, 0), 0)
  assert.equal(tagDamage(line, 2), 4)
})

test('Use a profitable tag removal unless spending the last click still leaves a lethal tag', () => {
  const g = fixture('nbn_reality_plus')
  put(g, 'friend_of_a_friend')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  g.runner.credits = 0
  g.runner.clicks = 1
  g.runner.tags = 1
  assert.equal(rank(position(g, 'end_of_the_line'))!.action.abilityMode, 'remove-tag')
  g.runner.tags = 2
  assert.equal(rank(position(g, 'end_of_the_line'))!.action.kind, 'draw')
})

test('Give up a companion instead of taking an upkeep tag after the last click', () => {
  function upkeep(level: Difficulty, tags = 0, list?: Record<string, number>) {
    const g = fixture()
    for (let i = 0; i < (tags ? 5 : 3); i++) add(g, 'sure_gamble')
    const taka = put(g, 'trickster_taka')
    taka.counters.credit = 3
    g.runner.tags = tags
    g.runner.clicks = 0
    play(g.emit('turnEnd'), d => {
      if (d.side !== 'runner') return next(d)
      const previous = g['current']
      g['current'] = d
      const v = g.project('runner')
      g['current'] = previous
      const key = choose(v, level, {}, list)
      return v.actions.findIndex(a => a.key === key)
    })
    assert.equal(taka.zone, 'discard')
    assert.equal(g.runner.tags, tags)
  }
  upkeep('hard', 0, { end_of_the_line: 1 })
  upkeep('hard', 1, { end_of_the_line: 2 })
  upkeep('hard', 0, { hedge_fund: 3 })
  for (const level of ['easy', 'medium', 'hard'] as const) upkeep(level)
})
