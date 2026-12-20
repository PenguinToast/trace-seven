import test from 'node:test'
import assert from 'node:assert/strict'
import { context } from '../../ai/context.ts'
import { serverDefense } from '../../ai/corp/defense.ts'
import { breakDrain, price } from '../../ai/encounters.ts'
import { routeOdds, run } from '../../ai/runner/runs.ts'
import { skip } from '../../ai/shared.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

test('Little Engine can fund an inner layer but its stops must be affordable first', () => {
  for (const enough of [true, false]) {
    const g = fixture()
    rez(g, 'ice_wall', 'hq')
    const engine = rez(g, 'reboot_little_engine', 'hq')
    const prize = add(g, 'offworld_office', 'hand')
    put(g, 'gordian_blade')
    put(g, 'corroder')
    const before = context(g.project('runner'), 'hard', {})
    const stops = price(before, before.face(engine.uid)!, before.server('hq')!)
    g.runner.credits = stops - Number(!enough)
    const x = context(g.project('runner'), 'hard', {})
    assert.equal(run(x, x.server('hq')!) !== skip, enough)
    assert.equal(routeOdds(x, x.server('hq')!)?.costs[0]?.cash, enough ? stops : undefined)
    play(g.makeRun('hq'), hardPilot(g, 'runner'))
    assert.equal(g.runner.scored.includes(prize), enough)
  }
})

test('Buzzsaw pays once per Afshar, but on HQ the first credit loss fires before the next break', () => {
  for (const [site, credits, badPub, reachable] of [
    ['hq', 2, 0, false], ['hq', 3, 0, false], ['hq', 4, 0, true],
    ['hq', 0, 2, true], ['rd', 2, 0, true],
  ] as const) {
    const g = fixture()
    rez(g, 'afshar', site)
    rez(g, 'afshar', site)
    const prize = add(g, 'offworld_office', site === 'hq' ? 'hand' : 'deck')
    put(g, 'buzzsaw')
    g.runner.credits = credits
    g.corp.badPub = badPub
    const list = { afshar: 2, offworld_office: 3 }
    const corp = context(g.project('corp'), 'hard', {})
    const guard = serverDefense(corp, corp.server(site)!, 0)
    assert.equal(guard.toll, site === 'hq' && !badPub ? 4 : 2)
    assert.equal(guard.tax <= credits + badPub, reachable)
    for (const difficulty of ['easy', 'medium', 'hard'] as const) {
      const x = context(g.project('runner'), difficulty, {}, list)
      assert.equal(run(x, x.server(site)!) !== skip, reachable, site + ' ' + credits + ' ' + difficulty)
    }
    // Force even the unfunded runs and compare with the engine.
    play(g.makeRun(site), hardPilot(g, 'runner', list))
    assert.equal(g.runner.scored.includes(prize), reachable)
    assert.equal(g.runner.credits, 0)
  }
})

test('The Corp separates funds needed to pass the last ice from cash lost before access', () => {
  const g = fixture()
  put(g, 'buzzsaw')
  rez(g, 'afshar')
  put(g, 'afshar', 'hq')
  g.runner.credits = 5
  const x = context(g.project('corp'), 'hard', {})
  const site = x.server('hq')!
  const one = serverDefense(x, site, 0)
  assert.equal(one.toll, 1)
  assert.equal(one.tax, 3)
  const both = serverDefense(x, site, 3)
  assert.equal(both.toll, 4)
  assert.equal(both.tax, 5)
})

test('Whitespace checks the cash left after the loss, including Fermenter income available next turn', () => {
  const g = fixture()
  const prize = add(g, 'offworld_office')
  rez(g, 'whitespace')
  const fermenter = put(g, 'fermenter')
  g.active = 'corp'
  g.runner.credits = 2
  const forecast = () => {
    const x = context(g.project('corp'), 'hard', {})
    return serverDefense(x, x.server('hq')!, 0)
  }
  fermenter.counters.virus = 1
  assert.ok(forecast().stop)
  fermenter.counters.virus = 2 // Gains one next turn. Cash out for six and click for two.
  assert.equal(forecast().stop, false)
  assert.equal(forecast().tax, 3)
  rez(g, 'whitespace')
  assert.ok(forecast().stop)
  g.active = 'runner'
  g.corp.badPub = 3
  for (const cash of [12, 13]) {
    g.runner.credits = cash
    const x = context(g.project('runner'), 'hard', {})
    assert.equal(run(x, x.server('hq')!) === skip, cash < 13)
    assert.equal(forecast().stop, cash < 13)
    play(g.makeRun('hq'), hardPilot(g, 'runner'))
    assert.equal(g.runner.scored.includes(prize), cash >= 13)
    assert.equal(g.runner.credits, cash - 6)
  }
})

test('Diviner can only miss an odd-cost grip if the Runner keeps an even-cost card or breaks it', () => {
  const g = fixture()
  rez(g, 'diviner', 'hq')
  add(g, 'offworld_office')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  const canRun = (via = '') => {
    const x = context(decisionView(g, { side: 'runner', phase: 'action', options: g['basics']('runner') }), 'hard', {})
    return run(x, x.server('hq')!, via) !== skip
  }
  assert.equal(canRun(), false)
  add(g, 'jailbreak')
  assert.equal(canRun(), true)
  assert.equal(canRun('jailbreak'), false)
  put(g, 'buzzsaw')
  assert.equal(canRun('jailbreak'), true)
})

test('A breaker for inner ice must survive the Corp returning a card to the grip', () => {
  for (const [outer, tags, credits, reachable] of [
    ['f2p', 1, 5, false], ['f2p', 0, 1, false],
    ['f2p', 0, 3, true], ['f2p', 0, 5, true], ['lethe', 1, 5, false],
  ] as const) {
    const g = fixture(undefined, 'sebastiao_souza_pessoa_activist_organizer')
    rez(g, 'ping', 'hq')
    rez(g, outer, 'hq')
    put(g, 'rising_tide')
    // Taking a tag for this ability would disable F2P's own break.
    if (!tags && credits === 3) put(g, 'arruaceiras_crew')
    const prize = add(g, 'offworld_office')
    g.runner.tags = tags
    g.runner.credits = credits
    const list = { ping: 1, [outer]: 1, offworld_office: 1 }
    const x = context(g.project('runner'), 'hard', {}, list)
    assert.equal(run(x, x.server('hq')!) !== skip, reachable)
    play(g.makeRun('hq'), hardPilot(g, 'runner', list))
    assert.equal(g.runner.scored.includes(prize), reachable)
  }
})

test('Advanced Akhet allows one printed break and an extra granted one, with no Runner credit loss', () => {
  const g = fixture()
  rez(g, 'akhet').counters.advancement = 3
  const prize = add(g, 'offworld_office')
  put(g, 'principia')
  put(g, 'stick_and_poke')
  g.runner.credits = 6
  const choose = hardPilot(g, 'runner')
  let first = true
  play(g.makeRun('hq'), d => {
    if (first && d.side === 'runner' && d.phase === 'encounter-ice') {
      first = false
      const x = context(decisionView(g, d), 'hard', {}), s = x.server('hq')!
      assert.equal(price(x, s.ice[0], s), 6) // Two pumps and two single breaks.
      assert.equal(breakDrain(s.ice[0], s), 0)
    }
    return choose(d)
  })
  assert.equal(first, false)
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(g.runner.credits, 0)
})

test('A first-success draw can cover an ambush after paying Semak-samun’s damage toll', () => {
  for (const dreamnet of [false, true]) {
    const g = fixture()
    const trap = put(g, 'urtica_cipher', 'new')
    trap.counters.advancement = 1
    const site = trap.server!
    rez(g, 'semak_samun', site)
    if (dreamnet) put(g, 'dreamnet')
    for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
    const list = { urtica_cipher: 1, semak_samun: 1, offworld_office: 3 }
    const x = context(g.project('runner'), 'hard', {}, list)
    assert.equal(run(x, x.server(site)!) !== skip, dreamnet)
    play(g.makeRun(site), hardPilot(g, 'runner', list))
    assert.equal(g.runner.hand.length, dreamnet ? 0 : 5)
    const accessed = g.project('runner').events?.some(e => e.kind === 'run' && e.access?.id === trap.id)
    assert.equal(accessed, dreamnet)
    // Once its identity is known, paying to clear this ambush buys nothing.
    assert.equal(trap.zone, 'installed')
  }
})

test('Losses on an unbroken outer layer and between successive paid breaks can each stop the run', () => {
  for (const [outer, breaker, needed] of [
    ['virtual_service_agent', 'cleaver', 2], // Lose one outside, break both Gold Farmer subs in a batch.
    ['virtual_service_agent', 'marjanah', 6], // Lose one outside and one between two 2-credit activations.
    ['gold_farmer', 'cleaver', 4], // Break once outside, lose two, break once inside.
  ] as const) {
    for (const credits of [needed - 1, needed]) {
      const g = fixture()
      rez(g, 'gold_farmer')
      rez(g, outer)
      const prize = add(g, 'offworld_office')
      put(g, breaker)
      g.runner.credits = credits
      const x = context(g.project('runner'), 'hard', {})
      assert.equal(run(x, x.server('hq')!) !== skip, credits === needed)
      const corp = context(g.project('corp'), 'hard', {})
      assert.equal(serverDefense(corp, corp.server('hq')!, 0).toll, needed)
      play(g.makeRun('hq'), hardPilot(g, 'runner'))
      assert.equal(g.runner.scored.includes(prize), credits === needed)
    }
  }
})

test('A run started by Debbie can spend her last credit to finish a Leech-assisted break', () => {
  const g = fixture()
  rez(g, 'maskirovka')
  const prize = add(g, 'offworld_office')
  put(g, 'curupira')
  const leech = put(g, 'leech')
  leech.counters.virus = 3
  const debbie = put(g, 'debbie_downtown_moreira')
  debbie.counters.credit = 1
  g.runner.credits = 1
  const choose = hardPilot(g, 'runner', { maskirovka: 3, offworld_office: 3 })
  play(g.makeRun('hq'), choose)
  assert.equal(leech.counters.virus, 3)
  assert.equal(debbie.counters.credit, 1)
  assert.equal(g.runner.credits, 1)
  play(g.makeRun('hq', debbie), choose)
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(debbie.counters.credit ?? 0, 0)
  assert.equal(g.runner.credits, 0)
})

test('Price the drain before the break, but preserve hosted credits and ignore spent advancements', () => {
  const g = fixture()
  const prize = put(g, 'offworld_office', 'new')
  prize.faceup = true
  const ice = rez(g, 'mestnichestvo', prize.server)
  put(g, 'unity')
  function reachable(via = '') {
    const x = context(g.project('runner'), 'hard', {}, { mestnichestvo: 3, offworld_office: 3 })
    return run(x, x.server(prize.server!)!, via).prize === 2
  }
  ice.counters.advancement = 1
  g.runner.credits = 5
  const corp = context(g.project('corp'), 'hard', {})
  assert.equal(serverDefense(corp, corp.server(prize.server!)!, 0).toll, 8)
  assert.equal(reachable(), false)
  g.runner.credits = 8
  assert.equal(reachable(), true)
  g.runner.credits = 1
  assert.equal(reachable('overclock'), true)
  g.runner.credits = 5
  ice.counters.advancement = 0
  assert.equal(reachable(), true)
})

test('Gain the missing credit before taking a blind access with a global steal fee', () => {
  const g = fixture()
  const fee = rez(g, 'magistrate_revontulet', 'new')
  rez(g, 'maskirovka', fee.server)
  rez(g, 'maskirovka', 'rd')
  const prize = add(g, 'next_big_thing')
  g.runner.credits = 2
  g.runner.clicks = 2
  g.runner.extraPoints = g.goal - 3
  for (let i = 0; i < 5; i++) add(g, 'unity')
  g.check()
  const choose = hardPilot(g, 'runner', { next_big_thing: 3, magistrate_revontulet: 3, maskirovka: 3 })
  const act = () => {
    const options = g['basics']('runner')
    return options[choose({ side: 'runner', phase: 'action', options })]
  }
  assert.equal(act().kind, 'credit')
  g.runner.credits++
  g.runner.clicks--
  assert.equal(act().server, 'hq')
  assert.throws(() => play(g.makeRun('hq'), choose), () => g.winner === 'runner')
  assert.ok(g.runner.scored.includes(prize))
})

test('Buy extra HQ accesses only if the steal fee still fits, including run credits', () => {
  for (const extra of [0, 1]) {
    const g = fixture()
    rez(g, 'magistrate_revontulet', 'new')
    const cup = put(g, 'cupellation')
    g.host(cup, add(g, 'hedge_fund'))
    put(g, 'cezve').counters.credit = extra
    for (let i = 0; i < 3; i++) add(g, 'next_big_thing')
    g.runner.credits = 3
    const choose = hardPilot(g, 'runner', { next_big_thing: 3, magistrate_revontulet: 3 })
    play(g.makeRun('hq'), choose)
    assert.equal(cup.zone, extra ? 'discard' : 'installed')
    assert.equal(g.runner.scored.length, 1)
  }
})

test('A spent strength reduction or a trashed Crew cannot open another layer', () => {
  const g = fixture()
  add(g, 'hedge_fund')
  put(g, 'arruaceiras_crew')
  rez(g, 'afshar')
  const quote = (spent = false, strength?: number) => {
    const x = context(g.project('runner'), 'medium', {})
    const s = x.server('hq')!
    if (spent) x.v.rig[0].turnLimits![0].used = true
    if (strength !== undefined) s.ice[0].strength = strength
    return run(x, s)
  }
  assert.notEqual(quote(), skip)
  assert.equal(quote(true), skip)
  assert.notEqual(quote(true, 0), skip)
  rez(g, 'afshar')
  assert.equal(quote(), skip)
  put(g, 'arruaceiras_crew')
  assert.notEqual(quote(), skip)
})
