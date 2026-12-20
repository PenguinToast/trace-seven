import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { breakPool, spend } from '../../ai/breakDiscounts.ts'
import { iceFee, iceStrength, planBreak, price } from '../../ai/encounters.ts'
import { run } from '../../ai/runner/runs.ts'
import { serverDefense } from '../../ai/corp/defense.ts'
import { add, fixture, put, play, rez, run as encounter } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

function contest(...row: string[]) {
  const g = fixture(), prize = put(g, 'priority_requisition', 'new')
  prize.faceup = true
  const site = prize.server!
  const ice = row.map(id => rez(g, id, site))
  function see(side: 'runner' | 'corp' = 'runner') {
    const v = decisionView(g, { side, phase: 'action', options: g['clickActions'](side) })
    const x = context(v, 'hard', {})
    return { x, s: x.server(site)! }
  }
  function attack(server = site) {
    const choice = g['clickActions']('runner').find(t => t.kind === 'run' && t.server === server)!
    play(choice.exec!(), hardPilot(g, 'runner'))
  }
  return { g, prize, site, ice, see, attack }
}

test('Quetzal cannot reuse the free break and D4v1d cannot replace it on weak barriers', () => {
  const g = fixture(undefined, 'quetzal_free_spirit')
  const weak = rez(g, 'ice_wall', 'rd'), strong = rez(g, 'tollbooth', 'rd')
  const d = put(g, 'reboot_d4v1d')
  d.counters.power = 1
  const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
  const x = context(v, 'hard', {}), s = x.server('rd')!, pool = breakPool(x)
  const wall = planBreak(x, x.face(weak.uid)!, s, '', pool)
  assert.equal(wall.used[v.runner.identity.uid], 1)
  spend(pool, wall.used)
  assert.equal(planBreak(x, x.face(weak.uid)!, s, '', pool).cost, Infinity)
  assert.equal(planBreak(x, x.face(strong.uid)!, s, '', pool).used[d.uid], 1)
})

test('An unbroken RSVP allows a free steal but locks payment on inner ice and taxed agendas', () => {
  const { g, prize, see, attack } = contest('reboot_rsvp')
  g.runner.credits = 12
  const forecast = () => {
    const { x, s } = see()
    return run(x, s).prize
  }
  assert.equal(forecast(), 3)
  play(g.play(add(g, 'reboot_predictive_algorithm')))
  assert.equal(forecast(), undefined)
  put(g, 'gordian_blade')
  assert.equal(forecast(), 3)
  attack()
  assert.ok(g.runner.scored.includes(prize))

  const layered = contest('ice_wall', 'reboot_rsvp')
  put(layered.g, 'corroder')
  const { x, s } = layered.see()
  assert.equal(run(x, s).prize, undefined)
})

test('Corp forecasts bioroid strength before rez and budgets Reina only on the first rez', () => {
  const g = fixture('reboot_haas_bioroid_stronger_together', 'reina_roja_freedom_fighter')
  put(g, 'eli_1_0', 'rd')
  const v = decisionView(g, { side: 'corp', phase: 'action', options: [] })
  const x = context(v, 'hard', {}), s = x.server('rd')!, ice = s.ice[0]
  assert.equal(iceStrength(v, ice, s), 5)
  assert.equal(iceFee(x, ice, s), 4)
  assert.equal(iceFee(x, ice, s, false), 3)
})

test('Quetzal opens a barrier before Grappling Hook breaks every remaining subroutine', () => {
  const g = fixture(undefined, 'quetzal_free_spirit')
  const prize = put(g, 'priority_requisition', 'new')
  prize.faceup = true
  rez(g, 'hadrians_wall', prize.server!)
  put(g, 'grappling_hook')
  play(g['clickActions']('runner').find(t => t.kind === 'run' && t.server === prize.server)!.exec!(), hardPilot(g, 'runner'))
  assert.ok(g.runner.scored.includes(prize))
})

test('Surfer moves the barrier inward past an otherwise impassable code gate', () => {
  const { g, prize, see, attack } = contest('enigma', 'ice_wall')
  put(g, 'corroder')
  put(g, 'surfer')
  const { x, s } = see()
  assert.equal(run(x, s).prize, 3)
  const corp = see('corp')
  assert.equal(serverDefense(corp.x, corp.s, 0).stop, false)
  attack()
  assert.ok(g.runner.scored.includes(prize))
})

test('Kleshas pay once to infect each piece of ice, then break for free on later runs', () => {
  const { g, prize, ice, see, attack } = contest('ice_wall', 'enigma')
  put(g, 'reboot_moha')
  put(g, 'reboot_dvesha')
  g.runner.credits = 5
  for (const seat of ['runner', 'corp'] as const) {
    const { x, s } = see(seat)
    assert.equal(price(x, s.ice[0], s), 3)
    assert.equal(price(x, s.ice[1], s), 2)
  }
  attack()
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(g.runner.credits, 0)
  assert.deepEqual(ice.map(t => t.counters.virus), [1, 1])
  const { x, s } = see()
  assert.equal(price(x, s.ice[1], s), 0)
})

test('A spent Trailblazer can still break ice on HQ but cannot revisit a remote', () => {
  const { g, prize, see, attack } = contest('reboot_rototurret', 'reboot_rototurret')
  const b = put(g, 'reboot_trailblazer')
  rez(g, 'reboot_rototurret', 'hq')
  attack()
  assert.ok(g.runner.scored.includes(prize))
  for (const seat of ['runner', 'corp'] as const) {
    const { x, s } = see(seat), hq = x.server('hq')!
    assert.equal(price(x, s.ice[0], s), Infinity)
    assert.equal(price(x, hq.ice[0], hq), 2)
  }
  b.faceup = false
  const hidden = see('corp').x.v.rig.find(t => t.uid === b.uid)!
  assert.equal(hidden.id, undefined)
  assert.equal(hidden.blockedServers, undefined)
})

test('Walrus can pay power for a destroyer and still break barriers after the counters are gone', () => {
  const { g, prize, see, attack } = contest('ice_wall', 'reboot_rototurret')
  const b = put(g, 'reboot_walrus')
  g.runner.credits = 3
  const { x, s } = see(), pool = breakPool(x)
  const outer = planBreak(x, s.ice[1], s, '', pool)
  assert.equal(outer.used[b.uid], 2)
  spend(pool, outer.used)
  assert.equal(planBreak(x, s.ice[1], s, '', pool).cost, Infinity)
  assert.equal(planBreak(x, s.ice[0], s, '', pool).cost, 3)
  attack()
  assert.equal(b.counters.power, 0)
  assert.ok(g.runner.scored.includes(prize))
})

test('On an AP barrier Walrus saves power for a second layer only if it needs to', () => {
  for (const destroyer of [false, true]) {
    const { g, prize, see, attack } = contest(...(destroyer ? ['reboot_rototurret'] : []), 'reboot_wall_of_thorns')
    const b = put(g, 'reboot_walrus')
    g.runner.credits = 5
    const { x, s } = see()
    const outer = planBreak(x, s.ice.at(-1)!, s)
    assert.equal(outer.cost, destroyer ? 5 : 2)
    attack()
    assert.ok(g.runner.scored.includes(prize))
    assert.equal(b.counters.power, 0)
    assert.equal(g.runner.credits, destroyer ? 0 : 3)
  }
})

test('Both seats anticipate the change from Foxtrot to Blockade on an event run', () => {
  const { g, see } = contest('reboot_foxtrot')
  put(g, 'reboot_sniper')
  add(g, 'stimhack')
  const { x, s } = see()
  assert.equal(run(x, s).prize, 3)
  assert.equal(run(x, s, 'stimhack').prize, undefined)
  const corp = see('corp')
  assert.equal(serverDefense(corp.x, corp.s, 0, undefined, undefined, 'stimhack').stop, true)
})

test('Thicket consumes actual grip cards, even without a breaker', () => {
  const { g, prize, see, attack } = contest('reboot_thicket')
  add(g, 'sure_gamble')
  let view = see()
  assert.equal(planBreak(view.x, view.s.ice[0], view.s).cost, Infinity)
  add(g, 'sure_gamble')
  view = see()
  assert.equal(planBreak(view.x, view.s.ice[0], view.s).grip, 2)
  attack()
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(g.runner.hand.length, 0)
})

test('The Corp can stop an Inside Job on rez with Bouncer only before a fracter is installed', () => {
  const { g, site, see } = contest()
  put(g, 'reboot_bouncer', site)
  function defended() {
    const { x, s } = see('corp')
    return serverDefense(x, s, 20, undefined, undefined, 'inside_job').stop
  }
  assert.equal(defended(), true)
  put(g, 'corroder')
  assert.equal(defended(), false)
})

test('Hudson’s changed rows both deny the steal, so save two clicks to pass it', () => {
  const { g, prize, see, attack } = contest('reboot_hudson_1_0')
  g.runner.clicks = 2
  let view = see()
  assert.equal(run(view.x, view.s).prize, undefined)
  g.runner.clicks = 3
  view = see()
  assert.equal(run(view.x, view.s).prize, 3)
  attack()
  assert.ok(g.runner.scored.includes(prize))
})

test('Breaking Anglerfish does not prevent its encounter damage', () => {
  const { g, ice, see } = contest('reboot_anglerfish')
  put(g, 'reboot_sniper')
  const clear = see()
  assert.equal(run(clear.x, clear.s).prize, 3)
  ice[0].counters.advancement = 1
  const armed = see()
  assert.equal(run(armed.x, armed.s).prize, undefined)
})

test('Both pilots spend the same restricted breaker credits only once across two walls', () => {
  const { g, prize, see, attack } = contest('ice_wall', 'ice_wall')
  put(g, 'corroder')
  const bank = put(g, 'reboot_epiph4ny')
  g.runner.credits = 0
  bank.counters.credit = 1
  const short = see()
  assert.equal(run(short.x, short.s).prize, undefined)
  const corp = see('corp')
  assert.equal(serverDefense(corp.x, corp.s, 0).tax, 1)
  bank.counters.credit = 2
  const ready = see()
  assert.equal(run(ready.x, ready.s).prize, 3)
  attack()
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(bank.counters.credit, 0)
})

test('Tenuki can borrow a stop only from eligible rezzed ice', () => {
  const { g, ice, see } = contest('reboot_tenuki')
  rez(g, 'ice_wall', 'rd')
  rez(g, 'reboot_neural_katana', 'rd')
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  const before = see()
  assert.equal(run(before.x, before.s).prize, 3)
  rez(g, 'reboot_wall_of_thorns', 'hq')
  const after = see()
  assert.equal(run(after.x, after.s).prize, undefined)
  const r = encounter(g, ice[0])
  r.phase = 'encounter-ice'
  play(g.fireSub(ice[0], g.subs(ice[0])[0]), hardPilot(g, 'corp'))
  assert.ok(r.ended)
})
