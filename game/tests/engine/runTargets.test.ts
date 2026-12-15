import test from 'node:test'
import assert from 'node:assert/strict'
import { cardMention, cardName, english } from '../../engine/messages.ts'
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

test('A prohibited sole server has no executable run choice and the event can finish', () => {
  const g = fixture()
  g.active = 'corp'
  const front = rez(g, 'front_company', 'new')
  put(g, 'palisade', front.server)
  g.active = 'runner'
  const event = add(g, 'bravado')
  const action = basics(g, 'runner', []).find(o => o.card === event.uid)!
  assert.deepEqual(action.runTargets, [])
  assert.match(action.playWarning!, /first run.*remote server/)
  assert.deepEqual(cardMention(action.playWarningMessage, front.card), cardName(front))
  let stopped = false
  play(action.exec!(), d => {
    const reason = d.prohibitedRuns![front.server!]
    assert.match(english(reason), /first run.*remote server/)
    assert.deepEqual(cardMention(reason, front.card), cardName(front))
    assert.equal(d.options.length, 1)
    assert.equal(d.options[0].label, 'Continue without running')
    stopped = true
    return 0
  })
  assert.ok(stopped)
  assert.ok(!g.flags.runs)
  assert.equal(event.zone, 'discard')
})

test('A run warning names only the public tolls contributing to the shortfall', () => {
  const g = fixture('earth_station_sea_headquarters')
  const hq = g.corp.identity
  const cold = rez(g, 'cold_site_server', 'hq')
  cold.counters.power = 1
  rez(g, 'cold_site_server', 'hq').counters.power = 1
  const hidden = put(g, 'reduced_service', 'hq')
  hidden.counters.power = 2
  const event = add(g, 'chastushka')
  const offer = () => basics(g, 'runner', []).find(o => o.card === event.uid)!
  const hqRun = basics(g, 'runner', []).find(o => o.kind === 'run' && o.server === 'hq')!
  const tolls = english(hqRun.costExplanation!).split('\n')
  assert.deepEqual(tolls.sort(), [hq.card.title + ' +1₡', cold.card.title + ' +2[click] + 2₡'].sort())
  // The event costs 3 credits and a click. HQ costs 3 credits and 2 clicks.
  g.runner.credits = 6
  g.runner.clicks = 2
  const clicks = offer()
  assert.match(clicks.playWarning!, /1\[click\] short/)
  assert.deepEqual(cardMention(clicks.playWarningMessage, cold.card), cardName(cold))
  assert.equal(cardMention(clicks.playWarningMessage, hq.card), undefined, 'Earth Station only charges credits')

  g.runner.credits = 4
  const both = offer()
  assert.match(both.playWarning!, /1\[click\] \+ 2₡ short/)
  assert.deepEqual(cardMention(both.playWarningMessage, hq.card), cardName(hq))
  assert.deepEqual(cardMention(both.playWarningMessage, cold.card), cardName(cold))
  assert.equal(both.playWarning!.split(cold.card.title).length, 2, 'Two copies taxing both currencies name one title')
  assert.equal(cardMention(both.playWarningMessage, hidden.card), undefined)
  assert.ok(!both.playWarning!.includes(hidden.card.title))
  assert.ok(!JSON.stringify(both.playWarningMessage).includes(hidden.uid))
})

test('The picker warns about a missing click and the refusal names both tolls with the active identity face', () => {
  const g = fixture('earth_station_sea_headquarters')
  const earth = g.corp.identity
  earth.marks.face = 1
  const cold = rez(g, 'cold_site_server', 'new')
  cold.counters.power = 1
  const event = add(g, 'overclock')
  g.runner.clicks = 1
  g.runner.credits = 8
  const offer = basics(g, 'runner', []).find(o => o.card === event.uid)!
  assert.ok(!offer.runTargets!.includes(cold.server!))
  let checked = false
  play(offer.exec!(), d => {
    if (d.options[0].pickPurpose === 'run') {
      const i = d.options.findIndex(o => o.mode === cold.server)
      const warning = d.options[i].playWarningMessage!
      assert.deepEqual(cardMention(warning, cold.card), cardName(cold))
      assert.equal(cardMention(warning, earth.card), undefined, 'Only short a click')
      return i
    }
    assert.deepEqual(cardMention(d.promptMessage, earth.card), cardName(earth))
    assert.deepEqual(cardMention(d.promptMessage, cold.card), cardName(cold))
    checked = true
    return next(d)
  })
  assert.ok(checked)
  const refusal = g.project('runner').logMessages!.find(e => e.raw.includes('can’t pay'))
  assert.deepEqual(cardMention(refusal?.message, earth.card), cardName(earth))
  assert.deepEqual(cardMention(refusal?.message, cold.card), cardName(cold))
})

test('Choosing pool credits over an event-only source changes the server quote after payment', () => {
  const g = fixture()
  const maemi = put(g, 'mystic_maemi')
  maemi.counters.credit = 1
  const event = add(g, 'overclock')
  rez(g, 'cold_site_server', 'rd').counters.power = 1
  g.runner.credits = 1
  g.manualFunding.runner = true
  const action = basics(g, 'runner', []).find(o => o.card === event.uid)!
  assert.ok(action.runTargets?.includes('rd'))
  let checked = false
  play(action.exec!(), d => {
    if (d.funding) {
      const source = d.funding.sources.find(s => s.assigned === undefined)!
      return d.options.findIndex(o => o.mode === (source.kind === 'pool' ? 1 : 0))
    }
    if (d.options[0].pickPurpose !== 'run') return next(d)
    checked = true
    assert.match(d.options.find(o => o.mode === 'rd')!.playWarning!, /1₡ short/)
    return d.options.findIndex(o => o.mode === 'rd')
  })
  assert.ok(checked)
  assert.ok(!g.flags.runs)
  assert.equal(maemi.counters.credit, 1)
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
    assert.match(tooFewClicks.playWarning!, /1\[click\] short/)
    assert.ok(tooFewClicks.playWarning!.includes(`spend ${clicks}[click]`))
    const limited = id === 'baker' || id === 'stargate'
    assert.equal(tooFewClicks.playWarning!.includes('again this turn'), limited)
    assert.equal(tooFewClicks.secondary, true)
    g.runner.clicks++
    const affordable = action()!
    assert.deepEqual(affordable.runTargets, [server])
    assert.equal(affordable.playWarning, undefined)
    g.runner.credits = 0
    const tooFewCredits = action()!
    assert.deepEqual(tooFewCredits.runTargets, [])
    assert.match(tooFewCredits.playWarning!, /1₡ short/)
    assert.equal(tooFewCredits.label, affordable.label)
    assert.deepEqual(tooFewCredits.terms, affordable.terms)
    let warned = false
    play(tooFewCredits.exec!(), d => {
      assert.match(d.prompt!, /can’t pay 1 credit and 1 click to run/)
      warned = true
      return 0
    })
    assert.ok(warned)
    assert.equal(g.runner.clicks, 1)
    assert.ok(!g.flags.runs)
    if (limited) assert.equal(action(), undefined, 'Triggering uses the turn limit')
  }
})

test('Swift can refund the last click before a run toll, only on the first Run event', () => {
  const g = fixture()
  put(g, 'swift')
  const event = add(g, 'chastushka')
  rez(g, 'cold_site_server', 'hq').counters.power = 1
  g.runner.credits = 4
  g.runner.clicks = 1
  const offer = () => basics(g, 'runner', []).find(o => o.card === event.uid)!
  g.flags.playedRunEvent = 1
  assert.deepEqual(offer().runTargets, [])
  g.flags.playedRunEvent = 0
  const action = offer()
  assert.deepEqual(action.runTargets, ['hq'])
  assert.equal(action.playWarning, undefined)
  play(action.exec!())
  assert.equal(g.flags['ran:hq'], 1)
  assert.equal(g.runner.clicks, 0)
  assert.equal(g.runner.credits, 0)
})

test('Event-only credits can preserve pool credits for a toll, but cannot pay the toll themselves', () => {
  const g = fixture()
  const maemi = put(g, 'mystic_maemi')
  const event = add(g, 'chastushka')
  rez(g, 'cold_site_server', 'hq').counters.power = 1
  const offer = () => basics(g, 'runner', []).find(o => o.card === event.uid)!
  g.runner.clicks = 2
  g.runner.credits = 0
  maemi.counters.credit = 4
  assert.deepEqual(offer().runTargets, [])
  maemi.counters.credit = 1
  g.runner.credits = 3
  const action = offer()
  assert.deepEqual(action.runTargets, ['hq'])
  assert.equal(action.playWarning, undefined)
  play(action.exec!())
  assert.equal(g.flags['ran:hq'], 1)
  assert.equal(maemi.counters.credit, 0)
  assert.equal(g.runner.credits, 0)
})

test('Keiko can fund a run toll with the first Companion payment for an event', () => {
  const g = fixture()
  put(g, 'mystic_maemi').counters.credit = 3
  put(g, 'keiko')
  const event = add(g, 'chastushka')
  rez(g, 'cold_site_server', 'hq').counters.power = 1
  g.runner.credits = 0
  g.runner.clicks = 2
  const offer = () => basics(g, 'runner', []).find(o => o.card === event.uid)!
  assert.deepEqual(offer().runTargets, [], 'Installing the Companion already counted this turn')
  g.flags.companion = 0
  const action = offer()
  assert.deepEqual(action.runTargets, ['hq'])
  play(action.exec!())
  assert.equal(g.flags['ran:hq'], 1)
  assert.equal(g.runner.credits, 0)
})

test('Dangerous runs warn before any cost is paid and never offer server drops', () => {
  for (const [id, server, extra] of [
    ['eru_ayase_pessoa', 'archives', 'Take 1 tag'],
    ['finality', 'rd', '1 core damage'],
    ['light_the_fire', 'new', 'Trash this card + 1 core damage'],
  ]) {
    const g = fixture()
    const event = id === 'finality'
    const p = event ? add(g, id) : put(g, id)
    add(g, 'sure_gamble')
    rez(g, 'cold_site_server', server).counters.power = 1
    const action = () => (event ? basics(g, 'runner', []) : cardAbilities(g, 'runner', clickWindow))
      .find(o => o.card === p.uid)
    g.runner.clicks = 2
    const affordable = action()!
    assert.equal(affordable.runTargets, undefined)
    assert.equal(affordable.playWarning, undefined)
    g.runner.clicks = 1
    const warned = action()!
    assert.deepEqual(warned.runTargets, [])
    assert.ok(warned.secondary)
    assert.match(warned.playWarning!, /1\[click\] short/)
    assert.ok(warned.playWarning!.includes(extra))
    assert.equal(warned.playWarning!.includes('again this turn'), id === 'eru_ayase_pessoa')
    assert.equal(warned.label, affordable.label)
    assert.equal(g.runner.tags + g.runner.core, 0)
    assert.equal(p.zone, event ? 'hand' : 'installed')
    play(warned.exec!())
    assert.equal(g.runner.clicks, 0)
    assert.ok(!g.flags.runs)
    if (id === 'eru_ayase_pessoa') {
      assert.equal(g.runner.tags, 1)
      g.runner.clicks++
      assert.equal(action(), undefined)
    } else {
      assert.equal(g.runner.core, 1)
      assert.equal(p.zone, 'discard')
    }
  }
})
