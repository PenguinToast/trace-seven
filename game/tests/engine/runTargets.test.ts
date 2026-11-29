import test from 'node:test'
import assert from 'node:assert/strict'
import { basics } from '../../engine/actions.ts'
import { add, fixture, next, options, play, put, rez } from '../rulings/rigCases.ts'

test('Red Team offers the fresh centrals, then pays for a successful run from that copy', () => {
  const g = fixture()
  const red = put(g, 'red_team')
  put(g, 'palisade', 'new')
  g.flags['ran:hq'] = 1
  const ability = options(g, red)[0]
  assert.deepEqual(ability.runTargets, ['rd', 'archives'])
  const credits = g.runner.credits
  play(ability.exec!(), decision => {
    if (decision.options[0].pickPurpose !== 'run') return next(decision)
    assert.equal(decision.focus, red)
    assert.deepEqual(decision.options.map(o => o.mode), ability.runTargets)
    return decision.options.findIndex(o => o.mode === 'archives')
  })
  assert.equal(g.runner.credits, credits + 3)
  assert.equal(red.counters.credit, 9)
  assert.deepEqual(options(g, red)[0].runTargets, ['rd'])
})

test('Only Hannah’s run ability offers the remote. Its click refund can pay a Cold Site toll', () => {
  const g = fixture()
  const hannah = put(g, 'hannah_wheels_pilintra')
  const cold = rez(g, 'cold_site_server', 'new')
  cold.counters.power = 1
  g.runner.clicks = 1
  const [run, trash] = options(g, hannah)
  assert.deepEqual(run.runTargets, [cold.server])
  assert.equal(trash.runTargets, undefined)
  play(run.exec!(), decision => {
    if (decision.options[0].pickPurpose === 'run') {
      assert.equal(decision.focus, hannah)
      return decision.options.findIndex(o => o.mode === cold.server)
    }
    return next(decision)
  })
  assert.equal(hannah.zone, 'installed')
  assert.equal(g.runner.clicks, 0)
  assert.equal(g.flags['ran:' + cold.server], 1)
})

test('Overclock pays its play cost first. Hosted credits cannot pay to start, and affordable tolls still need consent', () => {
  const g = fixture()
  const event = add(g, 'overclock')
  const cold = rez(g, 'cold_site_server', 'rd')
  cold.counters.power = 1
  const offer = () => basics(g, 'runner', []).find(o => o.card === event.uid)!
  g.runner.credits = 1
  assert.deepEqual(offer().runTargets, ['hq', 'archives'])
  g.runner.credits = 2
  g.runner.clicks = 1
  assert.deepEqual(offer().runTargets, ['hq', 'archives'])
  g.runner.clicks = 2
  const action = offer()
  assert.deepEqual(action.runTargets, ['hq', 'rd', 'archives'])
  let declined = false
  play(action.exec!(), decision => {
    assert.equal(decision.focus, event)
    if (decision.options[0].pickPurpose === 'run') return decision.options.findIndex(o => o.mode === 'rd')
    declined = true
    return decision.options.findIndex(o => o.answer === false)
  })
  assert(declined)
  assert.equal(g.runner.credits, 1)
  assert.equal(g.runner.clicks, 1)
  assert.ok(!g.flags.runs)
  assert.equal(event.zone, 'discard')
})

test('Direct Access blanks Earth Station for this run, but still pays other servers’ fees', () => {
  const g = fixture('earth_station_sea_headquarters')
  const event = add(g, 'direct_access')
  const cold = rez(g, 'cold_site_server', 'rd')
  cold.counters.power = 1
  g.runner.credits = 1
  const action = basics(g, 'runner', []).find(o => o.card === event.uid)!
  assert.deepEqual(action.runTargets, ['hq', 'archives'])
  assert.equal(g.runFee('hq'), 1)
  play(action.exec!(), d => d.options[0].pickPurpose === 'run'
    ? d.options.findIndex(o => o.mode === 'hq') : next(d))
  assert.equal(g.runner.credits, 0)
  assert.equal(g.flags['ran:hq'], 1)
  assert.equal(g.runFee('hq'), 1)
})
