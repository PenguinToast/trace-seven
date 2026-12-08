import test from 'node:test'
import assert from 'node:assert/strict'
import { add, agenda, exercise, fixture, identity, install, pass, pick, run, start, step } from '../rulings/corpRulingsHelpers.ts'

test('An ordinary advance gets one receipt and a card placement credits its source without exposing the target', () => {
  const g = fixture(true)
  const card = install(g, 'offworld_office', 'new')
  start(g)
  step(g, 'advance', card)
  const op = add(g, 'seamless_launch')
  exercise(g.play(op), d => pick(d, card))
  assert.equal(card.counters.advancement, 3)
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const log = g.project(seat).log
    assert.equal(log.filter(line => line.startsWith('Corp advances')).length, 1)
    assert.deepEqual(log.filter(line => line.startsWith('Corp places')), [
      'Corp places 2 advancement counters on a facedown card · ' + op.card.title,
    ])
    assert.ok(!log.some(line => line.includes(card.card.title)))
  }
})

test('Issuaq only announces power when the scored agenda qualifies', () => {
  for (const waited of [false, true]) {
    const g = fixture(true)
    const id = identity(g, 'issuaq_adaptics_sustaining_diversity')
    const project = agenda(g, 'offworld_office')
    if (waited) g.serial++
    exercise(g.score(project))
    assert.equal(id.counters.power ?? 0, Number(waited))
    for (const seat of ['corp', 'runner', 'spectator'] as const) {
      const lines = g.project(seat).log.filter(line => line.includes('power counter'))
      assert.equal(lines.length, Number(waited))
      if (waited) assert.ok(lines[0].includes(id.card.title))
    }
  }
})

test('Padma logs an accepted charge before Environmental Testing pays out, and nothing on decline', () => {
  for (const accepted of [false, true]) {
    const g = fixture(true)
    const id = identity(g, 'captain_padma_isbister_intrepid_explorer')
    const target = install(g, 'environmental_testing')
    target.counters.power = 3
    run(g)
    g.flags['ran:rd'] = 1
    exercise(g.emit('runStart'), d => accepted ? pick(d, target) : pass(d))
    assert.equal(target.zone, accepted ? 'discard' : 'installed')
    for (const seat of ['corp', 'runner', 'spectator'] as const) {
      const log = g.project(seat).log
      const charges = log.filter(line => line.includes(id.card.title))
      assert.equal(charges.length, Number(accepted))
      if (accepted) {
        assert.ok(charges[0].includes(target.card.title))
        assert.ok(log.indexOf(charges[0]) < log.findIndex(line => line.includes('gains') && line.includes(target.card.title)))
      }
    }
  }
})
