import { reopen } from './restore.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { add, exercise, fixture, idx, install, live, scored, step } from '../rulings/corpRulingsHelpers.ts'
import { fixture as rig, put } from '../rulings/rigCases.ts'

test('Borehole can enable Luana during turn start, but Luana can go first with existing bad publicity', () => {
  for (const initial of [0, 1]) {
    const g = fixture()
    const luana = live(g, 'luana_campos')
    const drill = live(g, 'superdeep_borehole')
    g.corp.badPub = initial
    const { credits, deck: [top] } = g.corp
    let orders = 0
    exercise(g.emit('turnStart'), d => {
      if (d.options[0].trigger) {
        orders++
        return idx(d, luana)
      }
      assert.equal(d.focus, luana)
      assert.equal(drill.counters.badPub, initial ? 6 : 5)
      return idx(d, 'Yes')
    })
    assert.equal(orders, initial)
    assert.equal(g.corp.badPub, initial)
    assert.equal(luana.counters.hostedBadPub, 1)
    assert.equal(g.corp.credits, credits + 3)
    assert.ok(g.corp.hand.includes(top))
  }
})

test('Alarm Clock waits for Rezeki to pay the HQ fee and still asks whether to run', () => {
  const g = rig('earth_station_sea_headquarters')
  const clock = put(g, 'alarm_clock')
  put(g, 'rezeki')
  g.runner.credits = 0
  let offers = 0
  exercise(g.emit('turnStart'), d => {
    assert.equal(d.focus, clock)
    assert.equal(g.runner.credits, 1)
    offers++
    return idx(d, 'No')
  })
  assert.equal(offers, 1)
  assert.equal(g.runner.credits, 1)
  assert.equal(g.run, undefined)
})

test('Alarm Clock needs the HQ click toll but charges no activation click', () => {
  const g = rig()
  const clock = put(g, 'alarm_clock')
  live(g, 'cold_site_server', 'hq').counters.power = 3
  g.runner.credits = 3
  g.runner.clicks = 2
  exercise(g.emit('turnStart'), () => assert.fail('Cannot afford the HQ click toll'))
  g.runner.clicks = 3
  let offered = false
  exercise(g.emit('turnStart'), d => {
    assert.equal(d.focus, clock)
    offered = true
    return idx(d, 'No')
  })
  assert(offered)
})

test('The first advancement from La Costa turns on Charlotte within the same window', () => {
  const g = fixture()
  const charlotte = live(g, 'charlotte_cacador')
  live(g, 'la_costa_grid', charlotte.server)
  const { credits, deck: [top] } = g.corp
  exercise(g.emit('turnStart'), d => {
    if (d.options[0].pickPurpose === 'advance') return idx(d, charlotte)
    assert.equal(d.focus, charlotte)
    assert.equal(charlotte.counters.advancement, 1)
    return idx(d, 'Yes')
  })
  assert.equal(charlotte.counters.advancement, 0)
  assert.equal(g.corp.credits, credits + 4)
  assert.ok(g.corp.hand.includes(top))
})

test('A queued order stops when La Costa makes a new choice available, including after resume', () => {
  function setup() {
    const g = fixture(true)
    const charlotte = live(g, 'charlotte_cacador')
    live(g, 'la_costa_grid', charlotte.server)
    live(g, 'clearinghouse').counters.advancement = 2
    live(g, 'csr_campaign')
    step(g, 'keep')
    step(g, 'keep')
    while (!g.project('corp').reaction?.order) step(g, 'continue')
    return g
  }
  const g = setup()
  const view = () => g.project('corp')
  assert.deepEqual(view().actions.map(a => a.id), ['la_costa_grid', 'clearinghouse', 'csr_campaign'])
  const orderKeys = view().actions.map(a => a.key)
  g.apply('corp', orderKeys[0], { orderKeys })
  const copy = reopen(g)
  assert.deepEqual(view().reaction?.queued?.map(c => c.id), ['clearinghouse', 'csr_campaign'])
  const target = view().actions.find(a => a.id === 'charlotte_cacador')!
  for (const game of [g, copy]) game.apply('corp', target.key)
  assert.deepEqual(g.frame(), copy.frame())
  assert.ok(view().reaction?.ordering)
  assert.equal(view().reaction?.queued, undefined)
  assert.deepEqual(view().actions.map(a => a.id), ['charlotte_cacador', 'clearinghouse', 'csr_campaign'])
  assert.equal(g.project('runner').actions.length, 0)
})

test('Sericulture waits for an Ingatan install and preserves its counter without a target', () => {
  for (const use of [false, true]) {
    const g = fixture()
    const silk = scored(g, 'sericulture_expansion', 1)
    const project = scored(g, 'project_ingatan', 1)
    const ice = add(g, 'palisade', 'discard')
    exercise(g.emit('turnEnd'), d => {
      assert.ok(!d.options[0].trigger)
      if (d.options[0].answer !== undefined) {
        if (d.focus === project) return idx(d, use ? 'Yes' : 'No')
        assert.equal(d.focus, silk)
        assert.equal(ice.zone, 'installed')
        return idx(d, 'Yes')
      }
      return Math.max(0, idx(d, ice))
    })
    assert.equal(silk.counters.agenda, use ? 0 : 1)
    assert.equal(project.counters.agenda, use ? 0 : 1)
    assert.equal(ice.counters.advancement ?? 0, use ? 2 : 0)
  }
})

test('Plutus waits for a payout when the only faceup transaction is unaffordable', () => {
  const g = fixture()
  const plutus = live(g, 'plutus')
  live(g, 'refuge_campaign')
  const fund = add(g, 'hedge_fund', 'discard')
  fund.faceup = true
  g.corp.credits = 3
  exercise(g.emit('turnStart'), d => {
    assert.equal(d.focus, plutus)
    assert.equal(g.corp.credits, 5)
    return idx(d, fund)
  })
  assert.equal(g.corp.credits, 9)
  assert.ok(fund.marks.removed)
})

test('A faceup operation is no Ingatan target, but manual timing still allows spending the counter', () => {
  for (const manual of [false, true]) {
    const g = fixture()
    g.manualWindows.corp = manual
    add(g, 'hedge_fund', 'discard').faceup = true
    const project = scored(g, 'project_ingatan', 1)
    exercise(g.emit('turnEnd'), d => {
      assert.equal(d.focus, project)
      return idx(d, 'Yes')
    })
    assert.equal(project.counters.agenda, manual ? 0 : 1)
  }
})

test('Hearts and Minds only moves counters from cards with a different legal destination', () => {
  const g = fixture()
  const hearts = live(g, 'hearts_and_minds')
  const agenda = install(g, 'offworld_office', 'new')
  agenda.counters.advancement = 1
  hearts.counters.advancement = 1
  exercise(g.emit('turnStart'), d => {
    if (d.options[0].pickPurpose === 'removeAdvancement') {
      assert.equal(idx(d, agenda), -1)
      return idx(d, hearts)
    }
    return idx(d, agenda)
  })
  assert.equal(hearts.counters.advancement, 0)
  assert.equal(agenda.counters.advancement, 3)
})

test('Valentina keeps Decline distinct from removing an existing tag', () => {
  for (const tags of [0, 1]) {
    const g = rig()
    g.runner.points = g.runner.extraPoints = 3
    g.runner.tags = tags
    const before = g.runner.credits
    put(g, 'valentina_ferreira_carvalho', undefined, d => {
      assert.equal(idx(d, 'Remove 1 tag') >= 0, !!tags)
      return idx(d, tags ? 'Remove 1 tag' : 'Decline')
    })
    assert.equal(g.runner.tags, 0)
    assert.equal(g.runner.credits, before + tags)
  }
})
