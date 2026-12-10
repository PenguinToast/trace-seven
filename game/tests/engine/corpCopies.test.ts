import assert from 'node:assert/strict'
import test from 'node:test'
import type { Decision } from '../../engine/api.ts'
import { add, agenda, exercise, fixture, install, live, pass, scored, start, step } from '../rulings/corpRulingsHelpers.ts'

function repeated(d: Decision, use = false) {
  assert.deepEqual(d.options.map(o => o.answer ?? o.mode), [true, 'skip-window'])
  return use ? 0 : 1
}

test('A Divested Trust decline covers one steal. The Corp can still forfeit a copy on the next steal.', () => {
  const g = fixture()
  const first = agenda(g, 'divested_trust')
  const second = agenda(g, 'divested_trust')
  exercise(g.score(first))
  exercise(g.score(second))
  const money = g.corp.credits
  const stolen = add(g, 'offworld_office', 'discard')
  let questions = 0
  exercise(g.access(stolen), d => {
    if (d.side === 'runner') return d.options.findIndex(o => o.access === 'steal')
    questions++
    return repeated(d)
  })
  assert.equal(questions, 1)
  assert.deepEqual(g.runner.scored, [stolen])
  assert.deepEqual(g.corp.scored, [first, second])
  const recovered = add(g, 'offworld_office', 'discard')
  exercise(g.access(recovered), d => d.side === 'runner' ? d.options.findIndex(o => o.access === 'steal') : repeated(d, true))
  assert.deepEqual(g.runner.scored, [stolen])
  assert.deepEqual(g.corp.scored, [second])
  assert.ok(g.corp.hand.includes(recovered))
  assert.equal(g.corp.credits, money + 5)
})

test('Same-title agenda counters must match, even with another pending run-start effect', () => {
  for (const extra of [0, 1]) {
    const g = fixture(true)
    g.active = 'runner'
    const first = scored(g, 'lightning_laboratory', 1)
    const second = scored(g, 'lightning_laboratory', 1 + extra)
    scored(g, 'stegodon_mk_iv')
    live(g, 'palisade', 'rd')
    install(g, 'tithe', 'hq')
    start(g)
    g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
    const view = g.project('corp')
    assert.equal(view.actions.filter(a => a.trigger).length, 3)
    assert.deepEqual(view.interchangeable, extra ? undefined : [[first.uid, second.uid]])
    for (const seat of ['runner', 'omni', 'spectator'] as const) assert.equal(g.project(seat).interchangeable, undefined)
  }
})

test('The Corp chooses which remote loses its Nihilo Agent first', () => {
  const g = fixture()
  const first = live(g, 'nihilo_agent')
  const second = live(g, 'nihilo_agent')
  first.counters.power = second.counters.power = 1
  let ordered = false
  exercise(g.emit('turnEnd'), d => {
    if (!d.options[0].trigger) return pass(d)
    ordered = true
    return d.options.findIndex(o => o.card === second.uid)
  })
  assert(ordered)
  assert.deepEqual(g.corp.discard, [second, first])
})

test('Only rezzed copies in the same root share an order button, and both still gain power', () => {
  const g = fixture()
  const card = agenda(g, 'offworld_office')
  scored(g, 'salvo_testing')
  const first = live(g, 'perfect_recall', card.server)
  const second = live(g, 'perfect_recall', card.server)
  const hidden = install(g, 'perfect_recall', card.server)
  start(g)
  step(g, 'score', card)
  step(g, 'choice', card)
  assert.deepEqual(g.project('corp').interchangeable, [[first.uid, second.uid]])
  const runner = g.project('runner')
  assert.equal(runner.interchangeable, undefined)
  assert.equal(runner.servers.flatMap(s => s.root).find(f => f.uid === hidden.uid)!.id, undefined)
  step(g, 'choice', second)
  step(g, 'choice', first)
  assert.equal(first.counters.power, 2)
  assert.equal(second.counters.power, 2)
  assert.equal(hidden.counters.power, undefined)
})

test('On scoring a second Salvo the Corp can do zero, one or two core damage', () => {
  for (const damage of [0, 1, 2]) {
    const g = fixture()
    g.goal = 7
    exercise(g.score(agenda(g, 'salvo_testing')), pass)
    let questions = 0
    exercise(g.score(agenda(g, 'salvo_testing')), d => {
      assert.equal(d.focus?.id, 'salvo_testing')
      if (++questions === 1) return repeated(d, damage > 0)
      assert.deepEqual(d.options.map(o => o.answer), [true, false])
      return d.options.findIndex(o => o.answer === (damage === 2))
    })
    assert.equal(g.corp.points, 6)
    assert.equal(questions, damage ? 2 : 1)
    assert.equal(g.runner.core, damage)
  }
})

test('Declining repeated Laboratory and dividend offers preserves every agenda counter', () => {
  for (const name of ['lightning_laboratory', 'project_ingatan', 'sericulture_expansion', 'embedded_reporting', 'off_the_books']) {
    const g = fixture()
    const copies = [scored(g, name, 1), scored(g, name, 1)]
    install(g, 'tithe', 'hq')
    add(g, 'palisade', 'discard')
    const running = name === 'lightning_laboratory'
    g.active = running ? 'runner' : 'corp'
    let questions = 0
    exercise(running ? g.makeRun('hq') : g.emit('turnEnd'), d => {
      if (d.focus?.id !== name) return pass(d)
      questions++
      return repeated(d)
    })
    assert.equal(questions, 1, name)
    assert.deepEqual(copies.map(p => p.counters.agenda), [1, 1])
  }
})

test('Spending one dividend leaves both remaining copies available to skip after choosing a target', () => {
  const g = fixture()
  g.goal = 7
  const copies = Array.from({ length: 3 }, () => scored(g, 'sericulture_expansion', 1))
  const target = install(g, 'tithe', 'hq')
  install(g, 'palisade', 'rd')
  let offers = 0
  exercise(g.emit('turnEnd'), d => {
    if (d.options[0].pickPurpose === 'advance') return d.options.findIndex(o => o.card === target.uid)
    return repeated(d, ++offers === 1)
  })
  assert.equal(offers, 2)
  assert.equal(target.counters.advancement, 2)
  assert.deepEqual(copies.map(p => p.counters.agenda), [0, 1, 1])
})
