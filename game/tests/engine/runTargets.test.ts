import test from 'node:test'
import assert from 'node:assert/strict'
import { packBoard } from '../../engine/playback.ts'
import { basics, cardAbilities, clickWindow } from '../../engine/actions.ts'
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
  let offeredToll = false
  play(run.exec!(), decision => {
    assert.notEqual(decision.options[0].pickPurpose, 'run')
    if (decision.focus === hannah && decision.options.some(o => o.answer === true)) offeredToll = true
    return next(decision)
  })
  assert.ok(offeredToll)
  assert.equal(hannah.zone, 'installed')
  assert.equal(g.runner.clicks, 0)
  assert.equal(g.flags['ran:' + cold.server], 1)
})

test('Front Company explains a prohibited event run and its pending notice can be archived', () => {
  const g = fixture()
  g.active = 'corp'
  const front = rez(g, 'front_company', 'new')
  g.active = 'runner'
  const event = add(g, 'bahia_bands')
  const action = basics(g, 'runner', []).find(o => o.card === event.uid)!
  assert.deepEqual(action.runTargets, ['hq', 'rd', 'archives'])
  let stopped = false
  play(action.exec!(), d => {
    if (d.options[0].pickPurpose === 'run') return d.options.findIndex(o => o.mode === front.server)
    assert.match(d.prompt!, /first run.*remote server/)
    assert.equal(d.options[0].label, 'Continue without running')
    const runner = g.project('runner')
    assert.match(runner.log.at(-1)!, /Server 1.*first run.*remote server/)
    assert.doesNotThrow(() => packBoard(runner))
    stopped = true
    return 0
  })
  assert.ok(stopped)
  assert.ok(!g.flags.runs)
})

test('A sole destination cannot silently swallow a run when its toll is unaffordable', () => {
  const g = fixture()
  const cold = rez(g, 'cold_site_server', 'new')
  cold.counters.power = 2
  put(g, 'palisade', cold.server)
  const event = add(g, 'bravado')
  g.runner.clicks = 2
  const action = basics(g, 'runner', []).find(o => o.card === event.uid)!
  assert.deepEqual(action.runTargets, [])
  assert.ok(action.secondary && action.playWarning)
  let stopped = false
  play(action.exec!(), d => {
    assert.equal(d.focus, event)
    assert.match(d.prompt!, /can’t pay 2 credits and 2 clicks to run Server 1/)
    stopped = true
    return 0
  })
  assert.ok(stopped)
  assert.equal(g.runner.clicks, 1)
  assert.ok(!g.flags.runs)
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

test('On the last click a second run skips a taxed remote and names the only affordable one', () => {
  for (const id of ['aircheck', 'trick_shot']) for (const free of [false, true]) {
    const g = fixture()
    const cold = rez(g, 'cold_site_server', 'new')
    cold.counters.power = 1
    const open = free && put(g, 'nico_campaign', 'new')
    const event = add(g, id)
    g.runner.clicks = 1
    const action = basics(g, 'runner', []).find(o => o.card === event.uid)!
    let offers = 0
    play(action.exec!(), d => {
      if (g.run?.phase === 'run-end' && d.focus === event) {
        offers++
        assert.equal(d.options.find(o => o.answer)?.label, 'Run Server 2')
      }
      return next(d)
    })
    assert.equal(offers, free ? 1 : 0)
    assert.equal(g.flags.runs, free ? 2 : 1)
    assert.ok(!g.flags['ran:' + cold.server])
    if (open) assert.equal(g.flags['ran:' + open.server], 1)
  }
})

test('Aircheck can fund a second run’s toll between runs. Trick Shot needs an outside payout first', () => {
  for (const mode of ['aircheck', 'trick_shot', 'bounty']) {
    const g = fixture()
    const cold = rez(g, 'cold_site_server', 'new')
    cold.counters.power = 1
    if (mode === 'bounty') {
      put(g, 'info_bounty')
      g.flags['mark:rd'] = 1
    }
    const event = add(g, mode === 'aircheck' ? mode : 'trick_shot')
    g.runner.clicks = 2
    g.runner.credits = 1
    const action = basics(g, 'runner', []).find(o => o.card === event.uid)!
    let offers = 0
    play(action.exec!(), d => {
      assert.ok(!d.options[0].trigger)
      if (d.focus === event && d.options.some(o => o.answer)) offers++
      return next(d)
    })
    const funded = mode !== 'trick_shot'
    assert.equal(offers, funded ? 2 : 0, 'Choose to run, then consent to the toll')
    assert.equal(g.flags.runs, funded ? 2 : 1)
    assert.equal(g.runner.clicks, funded ? 0 : 1)
    assert.equal(g.runner.credits, mode === 'bounty' ? 1 : 0)
  }
})

test('A run ability checks the toll after its trigger cost and warns without preventing activation', () => {
  for (const [id, server, clicks] of [
    ['stargate', 'rd', 1], ['conduit', 'rd', 1], ['baker', 'archives', 1], ['beatriz_friere_gonzalez', 'hq', 2],
  ] as const) {
    const g = fixture()
    const source = put(g, id)
    rez(g, 'cold_site_server', server).counters.power = 1
    const action = () => cardAbilities(g, 'runner', clickWindow).find(o => o.card === source.uid)
    g.runner.clicks = clicks - 1
    assert.equal(action(), undefined, 'The printed click cost is mandatory')
    g.runner.credits = 1
    g.runner.clicks = clicks
    const tooFewClicks = action()!
    assert.deepEqual(tooFewClicks.runTargets, [])
    assert.match(tooFewClicks.playWarning!, /can’t pay 1 credit and 1 click to run/)
    assert.equal(tooFewClicks.secondary, true)
    g.runner.clicks++
    const affordable = action()!
    assert.deepEqual(affordable.runTargets, [server])
    assert.equal(affordable.playWarning, undefined)
    g.runner.credits = 0
    const tooFewCredits = action()!
    assert.deepEqual(tooFewCredits.runTargets, [])
    assert.equal(tooFewCredits.playWarning, tooFewClicks.playWarning)
    assert.deepEqual(tooFewCredits.terms, affordable.terms)
    let warned = false
    play(tooFewCredits.exec!(), d => {
      assert.equal(d.prompt, tooFewCredits.playWarning)
      warned = true
      return 0
    })
    assert.ok(warned)
    assert.equal(g.runner.clicks, 1)
    assert.ok(!g.flags.runs)
    if (id === 'baker' || id === 'stargate') assert.equal(action(), undefined, 'Triggering uses the turn limit')
  }
})
