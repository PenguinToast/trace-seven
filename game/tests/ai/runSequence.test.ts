import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

function offers(g: ReturnType<typeof fixture>, list: Record<string, number>) {
  const memory: Memory = {}
  const runner = hardPilot(g, 'runner', list, memory)
  return () => {
    const options = g['clickActions']('runner')
    const v = decisionView(g, { side: 'runner', phase: 'action', options })
    const pick = decide(v, 'hard', memory, list)
    const act = (guard = true) => play(options[v.actions.indexOf(pick.action)].exec!(), d => {
      if (d.side === 'runner') return runner(d)
      const i = d.options.findIndex(o => o.kind === 'rez')
      return guard && i >= 0 ? i : next(d)
    })
    return { pick, act }
  }
}

test('Hard passes movement priority after the attacked remote disappears, even with a prize elsewhere', () => {
  const g = fixture()
  const doctor = rez(g, 'spin_doctor', 'new')
  const server = doctor.server!
  put(g, 'project_atlas', 'new').rememberInstalled()
  add(g, 'hedge_fund', 'discard')
  g.manualWindows.corp = g.manualWindows.runner = true
  const runner = hardPilot(g, 'runner', { spin_doctor: 1, project_atlas: 1, hedge_fund: 9 })
  let passed = false
  play(g.makeRun(server), d => {
    g.check()
    if (d.window === 'movement' && d.side === 'corp') {
      const use = d.options.findIndex(a => a.kind === 'ability' && a.card === doctor.uid)
      if (use >= 0) return use
    }
    if (d.window === 'movement' && d.side === 'runner' && !g.servers.some(s => s.id === server)) {
      assert.equal(g.run?.server, server)
      const i = runner(d)
      assert.equal(d.options[i].kind, 'continue')
      passed = true
      return i
    }
    return next(d)
  })
  assert.ok(passed)
  assert.equal(g.run, undefined)
  assert.ok(!g.flags['success:' + server])
})

test('Whizzard uses Dirty Laundry on the last click and pays for the trash with recurring credits', () => {
  const g = fixture(undefined, 'reboot_whizzard_master_gamer')
  const target = rez(g, 'reboot_jackson_howard', 'new')
  const event = add(g, 'dirty_laundry')
  g.runner.identity.counters.credit = 3
  g.runner.credits = 4
  g.runner.clicks = 1
  const { pick, act } = offers(g, { hedge_fund: 8, reboot_jackson_howard: 1 })()
  assert.equal(pick.action.card, event.uid)
  assert.equal(pick.breachServer, target.server)
  act()
  assert.equal(target.zone, 'discard')
  assert.equal(g.runner.identity.counters.credit, 1)
  assert.equal(g.runner.credits, 7)
})

test('Use Overclock to save two credits on an affordable, undefended Wall to Wall trash', () => {
  const g = fixture()
  const target = rez(g, 'wall_to_wall', 'new')
  const event = add(g, 'overclock')
  g.runner.deck.length = 0
  g.runner.credits = 6
  g.runner.clicks = 1
  const { pick, act } = offers(g, { hedge_fund: 8, wall_to_wall: 1 })()
  assert.equal(pick.action.card, event.uid)
  act()
  assert.equal(target.zone, 'discard')
  assert.equal(g.runner.credits, 5)
})

test('Finish Clean Getaway and trash Regolith instead of jacking out to run again with Overclock', () => {
  const g = fixture()
  const target = rez(g, 'regolith_mining_license', 'new')
  const event = add(g, 'clean_getaway')
  const backup = add(g, 'overclock')
  g.runner.credits = 9
  g.runner.clicks = 3
  const { pick, act } = offers(g, { hedge_fund: 8, regolith_mining_license: 1 })()
  assert.equal(pick.action.card, event.uid)
  act()
  assert.equal(target.zone, 'discard')
  assert.equal(backup.zone, 'hand')
  assert.equal(g.runner.clicks, 2)
  assert.equal(g.runner.credits, 9) // Pay 3, gain 6 on success, pay 3 to trash.
})

test('Two breakers need four shared virus counters for the winning steal, even when different ice uses each one', () => {
  for (const clicks of [2, 3]) {
    const g = fixture(undefined, 'kate_mac_mccaffrey_digital_tinker')
    const prize = put(g, 'project_atlas', 'new')
    prize.rememberInstalled()
    rez(g, 'guard', prize.server)
    rez(g, 'bastion', prize.server)
    const a = put(g, 'yusuf'), b = put(g, 'musaazi')
    g.runner.extraPoints = g.goal - 2
    g.runner.deck.length = 0
    g.runner.credits = 0
    g.runner.clicks = clicks
    g.check()
    const offer = offers(g, { project_atlas: 1, guard: 1, bastion: 1, hedge_fund: 8 })
    if (clicks === 2) {
      assert.equal(offer().pick.itinerary, undefined)
      continue
    }
    for (const n of [2, 4]) {
      const first = offer()
      assert.equal(first.pick.action.kind, 'run')
      assert.notEqual(first.pick.action.server, prize.server)
      first.act()
      assert.equal(a.counters.virus + b.counters.virus, n)
    }
    assert.throws(offer().act, () => g.winner === 'runner')
  }
})

test('Charge a fixed-strength decoder twice while preserving the entire Reboot steal fee', () => {
  const g = fixture(undefined, 'kate_mac_mccaffrey_digital_tinker')
  const prize = put(g, 'reboot_napd_contract', 'new')
  prize.rememberInstalled()
  rez(g, 'reboot_rainbow', prize.server)
  put(g, 'reboot_yog_0')
  const charge = put(g, 'datasucker')
  g.runner.extraPoints = g.goal - 2
  g.runner.deck.length = 0
  g.runner.credits = 2
  g.runner.clicks = 3
  g.check()
  const list = { reboot_napd_contract: 1, reboot_rainbow: 1, hedge_fund: 8 }
  assert.equal(offers(g, list)().pick.itinerary, undefined)
  g.runner.credits = 3
  const offer = offers(g, list)
  for (const n of [1, 2]) {
    offer().act()
    assert.equal(charge.counters.virus, n)
    assert.equal(g.runner.credits, 3)
  }
  assert.throws(offer().act, () => g.winner === 'runner')
})

// HQ is empty. Passing the outer ice earns two credits, but reaching
// Tollbooth with four credits would leave too little for the winning steal.
function passForIncome(outer = 'enigma', corp?: string) {
  const g = fixture(corp, outer === 'ice_wall' ? 'quetzal_free_spirit' : 'kate_mac_mccaffrey_digital_tinker')
  const prize = put(g, 'napd_contract', 'new')
  prize.rememberInstalled()
  rez(g, 'tollbooth')
  const host = rez(g, outer)
  put(g, 'kyuban', undefined, d => d.options.findIndex(o => o.card === host.uid))
  if (outer === 'enigma') put(g, 'yog_0')
  g.runner.extraPoints = g.goal - 2
  g.runner.deck.length = 0
  g.runner.credits = 2
  g.runner.clicks = 2
  g.check()
  const list = { napd_contract: 1, [outer]: 1, tollbooth: 1, hedge_fund: 8 }
  return { g, prize, list, offer: offers(g, list) }
}

test('Pass for income and jack out before the toll to pay for the winning steal elsewhere', () => {
  const { g, prize, offer } = passForIncome()
  const first = offer()
  assert.equal(first.pick.action.server, 'hq')
  assert.equal(first.pick.itinerary?.server, prize.server)
  assert.equal(first.pick.itinerary?.visits, 2)
  first.act()
  assert.equal(g.runner.clicks, 1)
  assert.equal(g.runner.credits, 4)
  const finish = offer()
  assert.equal(finish.pick.action.server, prize.server)
  assert.throws(finish.act, () => g.winner === 'runner')
})

test('Take an affordable winning steal immediately even if a detour could refund the entire fee', () => {
  const { g, prize, offer } = passForIncome()
  put(g, 'au_revoir')
  put(g, 'au_revoir')
  g.runner.credits = 4
  g.runner.clicks = 4
  // Kyuban and both copies of Au Revoir pay four per trip to empty HQ.
  const first = offer()
  assert.equal(first.pick.action.server, prize.server)
  assert.throws(first.act, () => g.winner === 'runner')
})

function twoPrizes(second = 'project_atlas') {
  const g = fixture('weyland_consortium_building_a_better_world')
  const roots = ['project_atlas', second].map(id => {
    const root = put(g, id, 'new')
    root.rememberInstalled()
    put(g, 'ice_wall', root.server!)
    return root
  })
  const list: Record<string, number> = { hedge_fund: 8, ice_wall: 2, project_atlas: 1 }
  list[second] = (list[second] ?? 0) + 1
  g.runner.extraPoints = g.goal - 2
  g.runner.deck.length = 0
  g.runner.credits = 2
  g.runner.clicks = 2
  g.corp.credits = 1
  g.check()
  return { g, roots, list, offer: offers(g, list) }
}

test('If one rez blocks a winning steal, take the other prize from behind the unfunded wall', () => {
  for (const guard of [true, false]) {
    const { g, offer, roots } = twoPrizes()
    const first = offer(), site = first.pick.action.server
    assert.ok(roots.some(t => t.server === site))
    if (!guard) {
      assert.throws(() => first.act(false), () => g.winner === 'runner')
      continue
    }
    first.act()
    assert.equal(g.corp.credits, 0)
    const second = offer()
    assert.equal(second.pick.action.server, roots.find(t => t.server !== site)!.server)
    assert.throws(second.act, () => g.winner === 'runner')
  }
  const defended = twoPrizes()
  defended.g.corp.credits++
  assert.equal(defended.offer().pick.itinerary, undefined)
})

test('Keep enough time, cards and credits for a damaging access after the first rez', () => {
  const { g, roots, list, offer } = twoPrizes('fetal_ai')
  const host = rez(g, 'enigma', roots[0].server!)
  put(g, 'kyuban', undefined, d => d.options.findIndex(o => o.card === host.uid))
  put(g, 'yog_0')
  list.enigma = 1
  add(g, 'sure_gamble')
  add(g, 'sure_gamble', 'deck')
  g.runner.credits = 0
  // With only two clicks there isn't time to draw for access damage.
  assert.equal(offers(g, list)().pick.itinerary, undefined)
  g.runner.clicks = 3
  const runs: string[] = []
  assert.throws(() => {
    for (let i = 0; i < 3; i++) {
      const trip = offer()
      if (trip.pick.action.kind === 'run') runs.push(trip.pick.action.server!)
      // The Corp won't spend its only credit on a card the Runner
      // can't afford to steal. Force the rez at the Atlas first.
      trip.act(trip.pick.action.server === roots[0].server)
    }
  }, () => g.winner === 'runner')
  assert.deepEqual(runs, roots.map(t => t.server))
  assert.equal(g.runner.credits, 0)
  assert.equal(g.runner.hand.length, 0)
})

test('Pay the HQ toll on both trips and collect jack-out income to clear a final ice wall', () => {
  function taxed(withJackIncome: boolean) {
    const table = passForIncome('enigma', 'earth_station_sea_headquarters')
    const { g, prize, list } = table
    rez(g, 'ice_wall', prize.server!)
    list.ice_wall = 1
    put(g, 'corroder')
    if (withJackIncome) put(g, 'au_revoir')
    g.runner.credits = withJackIncome ? 1 : 2
    g.runner.clicks = 3
    return table
  }
  const { g, offer } = taxed(true)
  // Each trip costs one, earns two on passage and one on exit.
  for (const cash of [3, 5]) {
    const trip = offer()
    assert.equal(trip.pick.action.server, 'hq')
    trip.act()
    assert.equal(g.runner.credits, cash)
  }
  assert.throws(offer().act, () => g.winner === 'runner')
  // Without the exit payment, even with an extra starting credit,
  // repeated passes leave the Runner one short of the steal fee.
  assert.equal(taxed(false).offer().pick.itinerary, undefined)
})

test('Two passes can fund the same steal only if the outer ice can be broken twice', () => {
  const { g, offer } = passForIncome()
  g.runner.credits = 0
  g.runner.clicks = 3
  for (const cash of [2, 4]) {
    const first = offer()
    assert.equal(first.pick.action.server, 'hq')
    first.act()
    assert.equal(g.runner.credits, cash)
  }
  assert.throws(offer().act, () => g.winner === 'runner')

  const once = passForIncome('ice_wall')
  once.g.runner.credits = 0
  once.g.runner.clicks = 3
  assert.equal(once.offer().pick.itinerary, undefined)
})
