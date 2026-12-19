import test from 'node:test'
import assert from 'node:assert/strict'
import { agenda, board, exercise, install, pick, run, start, step, use } from '../rulings/legacyBoardHelpers.ts'
import { reopen } from './restore.ts'
import { semanticIds } from '../../engine/choices.ts'
import { swapIce } from '../../engine/cards/shared/ice.ts'

for (const id of ['lightning_laboratory', 'sensor_net_activation']) {
  for (const forfeit of [false, true]) {
    test(id + ' resolves both temporary rezzes ' + (forfeit ? 'even after forfeiture' : 'from the score area'), () => {
      const g = board()
      g.active = 'corp'
      const p = agenda(g, id)
      exercise(g.score(p))
      exercise(g.score(agenda(g, 'genetic_resequencing')), d => pick(d, p))
      assert.equal(p.counters.agenda, 2)
      const sensor = id === 'sensor_net_activation'
      const one = install(g, 'heimdall_1_0', 'rd')
      const two = install(g, sensor ? 'ash_2x3zb9cy' : 'viktor_1_0', 'hq')
      const cost = install(g, 'oberth_protocol', 'new')
      g.active = 'runner'
      start(g)
      for (const target of (forfeit ? [two, one] : [one, two])) {
        if (sensor) use(g, p, d => pick(d, target))
        else {
          run(g).server = target.server!
          exercise(g.emit('runStart'), d => pick(d, 'Yes', target))
          g.run = undefined
        }
        assert.ok(target.rezzed)
      }
      assert.equal(p.counters.agenda, 0)
      if (forfeit) {
        exercise(g.rez(cost), d => pick(d, p))
        assert.ok(!g.corp.scored.includes(p))
      }
      g.runner.clicks = 1
      step(g, 'credit')
      step(g, 'end-turn')
      const events = g.project('corp').actions.filter(o => o.trigger === 'turnEnd')
      assert.equal(events.length, 2)
      assert.notEqual(events[0].triggerText, events[1].triggerText)
      const orderKeys = events.map(o => o.key).reverse()
      for (const match of [reopen(g), g]) {
        match.apply('corp', orderKeys[0], { orderKeys })
        const derezzes = match.project('corp').log.filter(line => line.startsWith('Corp derezzes'))
        assert.equal(derezzes.length, 2)
        assert.ok(derezzes[0].includes((forfeit ? one : two).card.title))
        assert.ok(!match.installed('corp').find(t => t.uid === one.uid)!.rezzed)
        assert.ok(!match.installed('corp').find(t => t.uid === two.uid)!.rezzed)
      }
    })
  }
}

test('Repeated Laboratory uses on one server still give the Corp two distinct timing choices', () => {
  const g = board(), p = agenda(g, 'lightning_laboratory')
  exercise(g.score(p))
  exercise(g.score(agenda(g, 'genetic_resequencing')), d => pick(d, p))
  const ice = Array.from({ length: 4 }, () => install(g, 'ice_wall', 'rd'))
  for (let i = 0; i < 2; ++i) {
    run(g)
    exercise(g.emit('runStart'))
    g.run = undefined
  }
  assert.ok(ice.every(t => t.rezzed))
  g.manualWindows.corp = true
  let ordered = false
  exercise(g.emit('turnEnd'), d => {
    if (d.options[0].trigger === 'turnEnd') {
      assert.equal(new Set(semanticIds(d)).size, 2)
      ordered = true
      return 1
    }
    return 0
  })
  assert.ok(ordered)
  assert.ok(ice.every(t => !t.rezzed))
  assert.ok(!g.project('corp').corp.scored.find(t => t.uid === p.uid)!.scoreEffect)
})

test('A temporary rez from Sensor Net expires on the original installation only', () => {
  const g = board(), p = agenda(g, 'sensor_net_activation')
  exercise(g.score(p))
  const ice = install(g, 'heimdall_1_0', 'hq')
  use(g, p, d => pick(d, ice))
  assert.ok(ice.rezzed)
  exercise(g.uninstall(ice, 'hand'))
  exercise(g.install(ice, 'hq'))
  exercise(g.rez(ice))
  exercise(g.emit('turnEnd'))
  assert.ok(ice.rezzed)
})

test('After ice swap servers, Sensor Net follows the bioroid and Laboratory follows the server', () => {
  for (const sensor of [false, true]) {
    const g = board(), p = agenda(g, sensor ? 'sensor_net_activation' : 'lightning_laboratory')
    exercise(g.score(p))
    const marked = install(g, 'heimdall_1_0', 'rd'), other = install(g, 'ice_wall', 'hq')
    exercise(g.rez(other))
    if (sensor) use(g, p)
    else {
      run(g)
      exercise(g.emit('runStart'))
      g.run = undefined
    }
    assert.ok(marked.rezzed)
    swapIce(g, marked, other, 'runner')
    assert.equal(marked.server, 'hq')
    exercise(g.emit('turnEnd'))
    assert.equal(marked.rezzed, !sensor)
    assert.equal(other.rezzed, sensor)
  }
})

test('A pool 6 game restores its original temporary rez without introducing an order picker', () => {
  for (const id of ['sensor_net_activation', 'lightning_laboratory']) {
    const g = board()
    Object.assign(g, { cardPoolVersion: 6 })
    const p = agenda(g, id), ice = install(g, 'heimdall_1_0', 'rd')
    exercise(g.score(p))
    start(g)
    if (id === 'sensor_net_activation') use(g, p)
    else {
      run(g)
      exercise(g.emit('runStart'))
      g.run = undefined
    }
    assert.ok(ice.rezzed)
    g.runner.clicks = 1
    step(g, 'credit')
    const restored = reopen(g)
    step(restored, 'end-turn')
    assert.ok(!restored.installed('corp').find(t => t.uid === ice.uid)!.rezzed)
  }
})
