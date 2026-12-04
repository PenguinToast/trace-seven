import assert from 'node:assert/strict'
import test from 'node:test'
import { atRaid, toHeadquarters } from './finish.ts'
import { supported } from '../../registry.ts'
import { cards, decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { recommend } from '../../ai.ts'
import { alternateFor, availablePresets, choiceGains, equipmentFor, guestCards, kitFor, loanPreset, openerFor, pinOnly, pinSpare, poolFor, presets, runnerFor, runnerIds, sideboardFor, validGear, validSideboard } from '../../heist/kits.ts'
import { bank, emptyCollection, firstHeist, leadFor, leadsFor, nextHeist, offers, planHeist, prepJobs, signatures, supplyFor, type Heist } from '../../heist/model.ts'
import { heistDeck, probeHost } from '../../heist/rules.ts'
import { factionOf, factions, kitCount, mastery, teams } from '../../heist/roster.ts'
import { missingBreaker } from '../../heist/lesson.ts'
import { network } from '../../heist/contacts.ts'
import { visibleGear, runnerLists } from '../../ai/simulation/priors.ts'
import { finaleTurns, prepTurns, raidCorpGoal } from '../../heist/timing.ts'
import { heistDeal, scout } from '../../heist/setup.ts'
import { add, exercise, install, start, step } from '../rulings/corpRulingsHelpers.ts'

const warehouse = firstHeist('docklands_pass', 2, 'subsidy', 'warehouse', 2)
const status = (g: Match) => g.project('runner').heist!

test('On the river only disabled systems pay cash. A stolen system still earns the card, and three misses leave a playable finale', () => {
  const outcomes = ['lost', 'off', 'stolen']
  for (const one of outcomes) for (const two of outcomes) for (const three of outcomes) {
    let h = planHeist('swift', 3, 2)
    for (const result of [one, two, three])
      h = nextHeist({ ...h, bonus: result === 'stolen' }, result === 'lost' ? undefined : offers(h)[0])
    const { setup } = heistDeal(h, 'cash-or-power')
    assert.equal(h.job, 'hq')
    const offline = [one, two, three].filter(r => r === 'off').length
    assert.equal(setup.runner!.credits, 7 + 3 * offline)
    assert.equal(h.loot.length, offline + h.caches)
    assert.deepEqual(setup.runner!.hand, [h.signature, sideboardFor(h)[0]])
    for (const card of h.loot) assert.ok(heistDeck(h).cards[card] >= 2)
  }
})

test('A heist shares one Corp list and puts its signature and latest loot in the first grip', () => {
  for (const [i, signature] of signatures.entries()) {
    const security = ([1, 2, 3] as const)[i % 3]
    let h = firstHeist(signature, security, 'subsidy', 'warehouse', i + 1)
    const first = heistDeal(h, 'one heist')
    for (;;) {
      const { corp, runner, setup } = heistDeal(h, 'one heist')
      assert.deepEqual(corp, first.corp)
      assert.equal(Object.values(runner.cards).reduce((a, b) => a + b), 30)
      const g = new Match('deal ' + h.job, corp, runner, { heist: h, setup })
      for (const id of [signature, ...h.loot.slice(-1)]) {
        assert.equal(runner.cards[id], id === 'jeitinho' ? 3 : 2)
        assert.ok(g.runner.hand.some(c => c.id === id))
      }
      assert.deepEqual(status(g).intel, [])
      if (h.job === 'hq') {
        assert.equal(g.goal, 7)
        assert.equal(g.runner.credits, 9)
        assert.ok(g.runner.hand.some(c => c.id === kitFor(h, signature).support[0]))
        const defended = g.servers.filter(s => s.ice.length && s.id !== 'remote1')
        assert.equal(defended.length, security - 1)
        assert.ok(defended.every(s => ['hq', 'rd', 'archives'].includes(s.id)))
        break
      }
      assert.equal(g.active, 'runner')
      assert.equal(g.turn, 1)
      assert.equal(g.runner.clicks, 4)
      assert.deepEqual(g.rig.map(c => c.id), h.attempt === 1 ? ['carmen', h.job === 'warehouse' ? 'makler' : 'sang_kancil'] : ['carmen'])
      h = nextHeist(h, offers(h)[0])
    }
  }
})

test('Refitting to the older pickup replaces both support cards and guarantees the focus at headquarters', () => {
  const h: Heist = { ...warehouse, edition: 2, job: 'hq', loot: ['chisel', 'conduit'], focus: 'chisel' }
  const { corp, runner, setup } = heistDeal(h, 'refit')
  for (const id of kitFor(h, h.signature).support) assert.equal(runner.cards[id], undefined)
  for (const id of [h.signature, ...h.loot, ...kitFor(h, 'chisel').support]) assert.equal(runner.cards[id], 2)
  const g = new Match('refit', corp, runner, { heist: h, setup })
  assert.deepEqual(g.runner.hand.slice(0, 3).map(c => c.id), [h.signature, 'chisel', kitFor(h, 'chisel').support[0]])
})

test('Every equipment pair starts installed alongside an unchanged signature kit and latest pickup', () => {
  const equipment = equipmentFor(warehouse)
  for (const [i, a] of equipment.entries()) {
    for (const b of equipment.slice(i + 1)) {
      if (!validGear([a, b], warehouse)) continue
      const signature = i % 2 ? 'swift' : 'jeitinho'
      const h: Heist = { ...warehouse, signature, job: 'hq', gear: [a, b], loot: ['chisel', 'conduit'] }
      const { runner, corp, setup } = heistDeal(h, 'tools')
      const g = new Match('tools', corp, runner, { heist: h, setup })
      assert.deepEqual(g.rig.map(c => c.id), h.gear)
      assert.deepEqual(g.runner.hand.slice(0, 3).map(c => c.id), [signature, 'conduit', kitFor(h, signature).support[0]])
      const spare = [...g.runner.hand, ...g.runner.deck]
      assert.equal(spare.length, 28)
      for (const id of ['carmen', 'makler', 'sang_kancil', 'mutual_favor']) assert.equal(spare.filter(c => c.id === id).length, 0)
      assert.equal(spare.filter(c => c.id === 'boomerang').length, 3)
      assert.equal(spare.filter(c => c.id === 'mayfly').length, 2)
      if (signature === 'jeitinho') assert.equal(spare.filter(c => c.id === signature).length, 3)
    }
  }
})

test('First heist pins one card, earns choices from loot, and opens the editor at debrief even after a loss', () => {
  const runner = 'criminal' as const
  const first = { ...planHeist('docklands_pass', 1, 1), runner, ...supplyFor(emptyCollection) }
  const native = runnerFor(first).breakers[0]
  assert.ok(pinOnly(first))
  assert.deepEqual(poolFor(first), ['tailgate', 'tread_lightly', 'vrcation'])
  assert.ok(!validSideboard(openerFor(first, native), first))
  const arbitrary = ['tailgate', 'tailgate', 'tailgate', 'tread_lightly', 'vrcation', 'vrcation']
  assert.ok(!validSideboard(arbitrary, first))
  const second = nextHeist(first, offers(first)[0])
  const third = nextHeist(second, offers(second)[0])
  const finale = nextHeist(third, offers(third)[0])
  const breakers = { from: 'breakers', cards: runnerFor(first).breakers }
  assert.deepEqual(choiceGains(first, second), [
    { from: 'loot', kit: 'swift', cards: ['bravado', 'concerto'] }, breakers,
  ])
  assert.deepEqual(choiceGains(first, nextHeist(first)), [breakers])
  assert.deepEqual(choiceGains(second, nextHeist(second)), [])
  assert.deepEqual(choiceGains(second, third), [
    { from: 'loot', kit: offers(second)[0], cards: kitFor(second, offers(second)[0]).support },
  ])
  const finalGains = choiceGains(third, finale)
  assert.deepEqual(finalGains.flatMap(g => g.cards), kitFor(third, offers(third)[0]).support.filter(c => !poolFor(third).includes(c)))
  for (const [h, count] of [[first, 3], [second, 8], [third, 10], [finale, 10 + finalGains.flatMap(g => g.cards).length]] as const) {
    assert.equal(poolFor(h).length, count)
    for (const id of poolFor(h)) {
      const list = openerFor(h, id)
      assert.ok(validSideboard(list, h))
      const { setup, runner: deck } = heistDeal({ ...h, sideboard: list }, 'guided-kit')
      assert.deepEqual(setup.runner!.hand, ['docklands_pass', id])
      assert.equal(Object.values(deck.cards).reduce((a, b) => a + b, 0), 30)
      assert.ok(Math.max(...Object.values(deck.cards)) <= 3)
    }
  }
  const moved = { ...second, sideboard: openerFor(second, 'bravado') }
  assert.deepEqual(openerFor(moved, native), openerFor(second, native))
  assert.ok(!validSideboard(['bravado', native, ...presets(second).signature.slice(2)], second))
  assert.ok(!poolFor(second).includes('gourmand'))
  assert.equal(equipmentFor(finale).length, 4)
  const miss = bank(emptyCollection, { heist: first, winner: 'corp', reason: 'Flatline' })
  const next = { ...planHeist('docklands_pass', 1, 2), ...supplyFor(miss), runner }
  assert.ok(!pinOnly(next))
  assert.ok(validSideboard(arbitrary, next))
  assert.ok(!poolFor(next).includes('gourmand'))
  assert.equal(bank(emptyCollection, { heist: first, winner: 'corp', reason: 'Concession', heistAbandoned: true }), emptyCollection)
})

test('Raid gains count shared stock once and distinguish alternate breakers from loot', () => {
  const first = { ...planHeist('docklands_pass', 1, 8), runner: 'criminal' as const, kitCount: 8 }
  const kit = 'tsakhia_bankhar_gantulga'
  const second = nextHeist(first, kit)
  assert.ok(poolFor(first).includes('airbladex_jsrf_ed'))
  assert.deepEqual(choiceGains(first, second), [
    { from: 'loot', kit, cards: ['no_free_lunch'] },
    { from: 'alternates', cards: ['curupira', 'cats_cradle'] },
  ])
  assert.deepEqual(choiceGains(first, second).flatMap(g => g.cards).sort(),
    poolFor(second).filter(id => !poolFor(first).includes(id)).sort())
})

test('Only banked signatures open stock, tools and presets. An early contact loan cannot supply locked tactics', () => {
  for (const runner of runnerIds) {
    let prior: string[] = []
    for (let n = 1; n <= 10; n++) {
      const records = Object.fromEntries(runnerIds.slice(0, Math.max(0, n - signatures.length))
        .flatMap(id => [[id + '/hb', 1], [id + '/nbn', 1]] as const))
      const c = { ...emptyCollection, attempts: n + 3, unlocked: signatures.slice(0, n), records }
      const first = { ...planHeist('docklands_pass', 1, n + 4), runner, ...supplyFor(c) }
      const h = toHeadquarters(first)
      const pool = poolFor(h)
      assert.ok(prior.every(card => pool.includes(card)))
      prior = pool
      assert.equal(pool.includes('overclock'), n >= 2)
      assert.equal(pool.includes('airbladex_jsrf_ed'), n >= 6)
      assert.equal(pool.includes('azimat'), n >= 4)
      assert.equal(pool.includes('creative_commission'), n >= 2)
      assert.equal(equipmentFor(h).includes('cacophony'), n >= 4)
      assert.equal(equipmentFor(h).includes('k2cp_turbine'), n >= 6)
      assert.equal(runnerFor(h).breakers.some(b => !!alternateFor(h, b)), n >= 8)
      assert.equal(runnerFor(first).breakers.some(b => !!alternateFor(first, b)), false)
      assert.equal(availablePresets(h).length, [1, 2, 2, 3, 3, 4, 4, 4, 4, 5][n - 1])
      if (n === 2) {
        const loan = { ...first, lender: 'fence' as const }
        const cards = loanPreset(loan)!.cards
        assert.equal(cards[0], 'eye_for_an_eye')
        assert.ok(validSideboard(cards, loan))
        assert.ok(!cards.includes('lie_low'))
      }
    }
  }
})

test('A new breaker fits its own ice class after raid one, with one paid spare and two free installs', () => {
  for (const runner of runnerIds) {
    const first = { ...planHeist('docklands_pass', 2, 6), runner }
    const second = nextHeist(first)
    const finale = toHeadquarters(second)
    const kit = runnerFor(finale)
    const choices = kit.breakers.filter(id => alternateFor(finale, id))
    assert.ok(choices.length)
    for (const base of choices) {
      const alt = alternateFor(finale, base)!
      const other = kit.breakers.find(id => id !== base)!
      const kind = (['barrier', 'code gate', 'sentry'] as const)[kit.breakers.indexOf(base)]
      assert.ok(!poolFor(first).includes(alt))
      assert.ok(!validSideboard([alt, ...sideboardFor(first).slice(1)], first))
      const sideboard = pinSpare(second, alt)
      assert.equal(sideboard[0], alt)
      assert.ok(validSideboard(sideboard, second))
      assert.ok(!validSideboard([alt, base, ...sideboard.slice(2)], second))
      const patched = { ...second, sideboard, sites: second.sites!.map((s, i) => i ? s :
        { ...s, system: 'probe' as const, result: 'stolen' as const }) }
      assert.equal(probeHost(patched), alt)
      const raidDeal = heistDeal(patched, 'breaker-in-grip')
      assert.deepEqual(raidDeal.setup.runner!.hand, [first.signature, alt])
      assert.ok(!raidDeal.setup.rig?.includes(alt))
      assert.equal(raidDeal.runner.cards[base], 2)
      assert.equal(raidDeal.runner.cards[alt], 1)
      const h = { ...finale, gear: [alt, 'dreamnet'], sites: patched.sites, dossier: { ice: kind } }
      assert.ok(validGear(h.gear, h))
      assert.ok(validGear([alt, other], h))
      assert.ok(!validGear([base, alt], h))
      assert.ok(!validGear([alt, alt], h))
      assert.equal(missingBreaker(h), undefined)
      assert.equal(missingBreaker({ ...h, gear: [other, 'dreamnet'] })?.id, base)
      assert.equal(missingBreaker({ ...h, gear: [other, 'dreamnet'], sideboard }), undefined)
      assert.equal(probeHost(h), alt)
      const { runner: deck, corp, setup } = heistDeal(h, 'breaker-free')
      assert.equal(Object.values(deck.cards).reduce((n, x) => n + x, 0), 30)
      assert.equal(deck.cards[base], undefined)
      assert.equal(deck.cards[alt], 1)
      const g = new Match('breaker-free', corp, deck, { heist: h, setup })
      assert.ok(g.rig.some(piece => piece.id === alt))
      const v = g.project('corp')
      const visible = visibleGear(v)
      assert.deepEqual(visible, h.gear)
      assert.ok(runnerLists(v, visible).some(list => list[alt] === 1))
    }
  }
})

test('Banking a contact after a loss adds one permanent sideboard choice on open routes, separate from loans', () => {
  const beforeBank = { ...emptyCollection, attempts: 2 }
  const intro = planHeist('docklands_pass', 1, 3)
  const courierJob = intro.sites!.find(site => site.loot === 'jeitinho')!
  const job = atRaid(intro.signature, intro.security, intro.attempt, courierJob.job)
  const end = toHeadquarters(nextHeist(job, offers(job)[0]))
  const c = bank(beforeBank, { heist: end, winner: 'corp' }, 'jeitinho')
  assert.deepEqual(supplyFor(emptyCollection), { kitCount: 1 })
  assert.deepEqual(supplyFor(c), { kitCount: 2, suppliers: ['courier'] })
  const stock = network.courier.stock
  const next = { ...planHeist('docklands_pass', 1, 4), ...supplyFor(c) }
  const before = poolFor(intro)
  assert.ok(!before.includes(stock))
  assert.ok(poolFor(next).includes(stock))
  assert.ok(!poolFor(next).includes(network.courier.card))
  const board = [stock, ...sideboardFor(next).slice(1)]
  assert.ok(validSideboard(board, next))
  assert.ok(!validSideboard([stock, ...board.slice(1)], intro))
  assert.ok(!validSideboard([stock, stock, ...board.slice(2)], next))
  const played = { ...next, sideboard: board }
  const hq = toHeadquarters(played)
  assert.deepEqual(hq.suppliers, next.suppliers)
  assert.ok(validSideboard(board, hq))
  assert.deepEqual(heistDeal(hq, 'courier-stock').setup.runner!.hand, [next.signature, stock])
  assert.equal(Object.values(heistDeck(hq).cards).reduce((sum, n) => sum + n, 0), 30)
})

test('A third pickup preserves previous loot, all Jeitinho copies and the six support slots in a 30-card deck', () => {
  for (const runner of runnerIds) {
    const first = { ...planHeist('docklands_pass', 1, 2), runner }
    const second = nextHeist(first, offers(first)[0])
    const third = nextHeist(second, offers(second)[0], undefined, 'exchange')
    // Put the alternate win condition in the last slot deliberately.
    third.sites!.find(s => s.job === third.job)!.loot = 'jeitinho'
    const base = nextHeist(third)
    const two = heistDeck(base).cards
    const h = nextHeist(third, offers(third)[0])
    const three = heistDeck(h).cards
    assert.equal(three.jeitinho, 3)
    assert.equal(three.sure_gamble, two.sure_gamble - 1)
    assert.equal(three.clean_getaway, two.clean_getaway - 1)
    assert.equal(three.daily_casts, two.daily_casts - 1)
    for (const id of [base.signature, ...base.loot, ...sideboardFor(base)]) assert.equal(three[id], two[id])
    assert.equal(Object.values(three).reduce((n, x) => n + x, 0), 30)
    assert.ok(Object.entries(three).every(([id, n]) => n > 0 && n <= cards[id].copies))
  }
})

test('Loot preserves the starting kit, including room for three assassination agendas', () => {
  for (const signature of signatures) {
    const loot = signature === 'jeitinho' ? ['wake_implant_v2a_jrj', 'chisel'] : ['jeitinho']
    const { cards } = heistDeck({ edition: 2, signature, loot })
    assert.equal(Object.values(cards).reduce((a, b) => a + b), 30)
    assert.equal(cards.jeitinho, 3)
    assert.equal(cards.daily_casts, 2)
    for (const id of kitFor({ edition: 2 }, signature).support) assert.equal(cards[id], 2)
    for (const id of loot) assert.equal(cards[id], id === 'jeitinho' ? 3 : 2)
    assert.equal(cards.side_hustle, undefined)
    assert.equal(cards.verbal_plasticity, loot.length === 1 ? 2 : undefined)
  }
  const legacy = heistDeck({ signature: 'docklands_pass', loot: ['bravado'] }).cards
  assert.equal(legacy.carpe_diem, 2)
  assert.equal(legacy.tailgate, undefined)
  assert.equal(legacy.bravado, 2)
})

// Isolate the scenario from random agenda accesses and identity abilities.
function game(heist = warehouse, heistIntel?: import('../../heist/plans.ts').IntelSetup) {
  const corp = { ...decks['starter-corp'], cards: { palisade: 40, urtica_cipher: 1 }, format: 'open' }
  const runner = { ...decks['starter-runner'], cards: { sure_gamble: 30 }, format: 'open' }
  const g = new Match('rules', corp, runner, { heist, setup: {
    heistIntel, servers: [{ id: 'remote1', root: ['urtica_cipher'] }],
  } })
  if (heist.job === 'hq') start(g)
  return g
}
function run(g: Match, server: string) {
  const a = g.project('runner').actions.find(o => o.kind === 'run' && o.server === server)!
  g.apply('runner', a.key)
  while (!g.winner) {
    const v = g.project(g.actingSeat)
    if (v.phase === 'action' || v.actions.some(o => o.mode === 'push' || o.mode === 'theft')) break
    g.apply(v.side, (v.actions.find(o => o.kind === 'continue') ?? v.actions[0]).key)
  }
}
function endTurn(g: Match) {
  const side = g.active
  while (!g.winner && g.active === side) {
    const v = g.project(g.actingSeat)
    const a = v.actions.find(o => ['credit', 'end-turn', 'continue'].includes(o.kind))
    g.apply(v.side, (a ?? v.actions[0]).key)
  }
}
function choose(g: Match, mode: 'extract' | 'push' | 'theft') {
  g.apply('runner', g.project('runner').actions.find(a => a.mode === mode)!.key)
}

test('Only a new Jeitinho kit or pickup unlocks Deep Dive. Custom pins survive the finale.', () => {
  const h = planHeist('jeitinho', 3, 2)
  const finale = toHeadquarters(h)
  assert.equal(presets(h).signature[0], 's_dobrado')
  assert.equal(presets(finale).signature[0], 'deep_dive')
  assert(!poolFor({ ...h, signature: 'swift' }).includes('deep_dive'))
  assert(poolFor({ ...h, signature: 'swift', loot: ['jeitinho'] }).includes('deep_dive'))
  const legacy = { ...h, edition: 5 } as const
  assert(!poolFor(legacy).includes('deep_dive'))
  assert(poolFor(legacy).includes('dreamnet'))
  const pinned = presets(h).signature
  assert(validSideboard(pinned, finale))
  const { setup, runner } = heistDeal({ ...finale, sideboard: pinned }, 'pin')
  assert(setup.runner!.hand!.includes('s_dobrado'))
  assert.equal(runner.cards.deep_dive, 2)
})

test('A sweep tracks empty centrals privately and saves the last click for the winning Jeitinho', () => {
  const g = game({ ...warehouse, edition: 6, job: 'hq', loot: ['jeitinho'] })
  for (let i = 0; i < 2; i++) g.move(add(g, 'jeitinho'), 'scored')
  add(g, 'jeitinho')
  add(g, 'deep_dive')
  endTurn(g)
  run(g, 'archives')
  run(g, 'rd')
  assert.deepEqual(status(g).centralRuns, ['rd', 'archives'])
  assert.equal(g.project('corp').heist!.centralRuns, undefined)
  const hint = () => recommend(g.project('runner'))!.action
  assert.equal(hint().server, 'hq')
  run(g, 'hq')
  assert.equal(hint().id, 'jeitinho')
  g.apply('runner', hint().key)
  assert.equal(hint().kind, 'end-turn')
  for (let i = 0; !g.winner && i < 12; i++) g.apply('runner', hint().key)
  assert.equal(g.reason, 'Three assassination agendas')
  assert.equal(g.runner.points, 0)
})

test('Deep Dive can take a chosen agenda after a sweep while Jeitinho scores at turn end', () => {
  const g = game({ ...warehouse, edition: 6, job: 'hq', signature: 'jeitinho' })
  install(g, 'jeitinho')
  add(g, 'deep_dive')
  endTurn(g)
  for (const id of ['hq', 'rd', 'archives']) run(g, id)
  add(g, 'send_a_message', 'deck')
  add(g, 'hedge_fund', 'deck')
  const hint = () => recommend(g.project('runner'))!.action
  assert.equal(hint().id, 'deep_dive')
  g.apply('runner', hint().key)
  assert.equal(hint().id, 'send_a_message')
  g.apply('runner', hint().key)
  assert.equal(hint().access, 'steal')
  g.apply('runner', hint().key)
  endTurn(g)
  assert(g.runner.scored.some(p => p.id === 'jeitinho'))
  assert(g.runner.points > 0)
  assert.deepEqual(status(g).centralRuns, [])
})

test('Warehouse requires Archives before HQ and offers a safe exit after the run resolves', () => {
  const g = game()
  run(g, 'hq')
  assert.equal(status(g).progress, 0)
  run(g, 'archives')
  assert.deepEqual(status(g).targets, ['hq'])
  run(g, 'hq')
  assert.equal(g.run, undefined)
  assert.equal(status(g).progress, 2)
  choose(g, 'extract')
  assert.equal(g.winner, 'runner')
  assert.equal(status(g).bonus, false)
})

test('Any completed HQ or R&D breach scouts the finale, even out of order or off the job route', () => {
  const g = game()
  assert.deepEqual(status(g).scouted, [])
  run(g, 'rd')
  run(g, 'hq')
  run(g, 'hq')
  assert.deepEqual(status(g).scouted, ['rd', 'hq'])
  assert.equal(status(g).progress, 0)
  for (const h of [{ ...warehouse, edition: 2, security: 1 } as const, { ...warehouse, edition: undefined }])
    assert.equal(status(game(h)).scouted, undefined)
})

test('Separate scouting reports reveal only probed servers and match the opening HQ deal', () => {
  for (const security of [2, 3] as const) {
    const h = { ...warehouse, security }
    const seed = 'private package'
    const scouts = scout(h, seed, ['rd'])
    assert.deepEqual(Object.keys(scouts), ['rd'])
    const second = nextHeist({ ...h, scouts }, 'chisel')
    const reports = scout(second, seed, ['hq'])
    const { setup } = heistDeal(nextHeist(second), seed)
    for (const id of ['hq', 'rd'] as const) {
      const opening = setup.servers!.find(s => s.id === id)
      assert.equal(reports[id], opening?.ice?.[0] ?? null)
    }
  }
})

test('Alarm Clock can complete a Warehouse at turn start without spending another click', () => {
  const g = game()
  run(g, 'archives')
  install(g, 'alarm_clock')
  endTurn(g)
  endTurn(g)
  for (let i = 0; i < 10; i++) {
    const v = g.project(g.actingSeat)
    if (v.actions.some(a => a.mode === 'extract')) break
    assert.notEqual(v.phase, 'action')
    const a = v.actions.find(o => o.answer || o.kind === 'continue') ?? v.actions[0]
    g.apply(v.side, a.key)
  }
  assert.equal(g.runner.clicks, 4)
  choose(g, 'extract')
  assert.equal(g.reason, 'Job complete')
})

test('Lab requires different turns, records only revealed ice, and gives first-timers an automatic exit', () => {
  const g = game(firstHeist('docklands_pass', 1, 'surveillance', 'lab', 1))
  run(g, 'rd')
  run(g, 'rd')
  assert.equal(status(g).progress, 1)
  assert.deepEqual(status(g).targets, [])
  assert.deepEqual(status(g).intel, ['palisade'])
  assert.deepEqual(g.project('corp').heist!.intel, [])
  endTurn(g)
  endTurn(g)
  run(g, 'rd')
  assert.equal(g.reason, 'Job complete')
})

test('Relay keeps the scouting report but resets a partial pair of breaches between turns', () => {
  const g = game(atRaid('swift', 2, 2, 'relay'))
  assert.deepEqual(status(g).targets, ['hq', 'rd'])
  run(g, 'hq')
  run(g, 'hq')
  assert.deepEqual(status(g).targets, ['rd'])
  assert.equal(status(g).progress, 1)
  endTurn(g)
  endTurn(g)
  assert.equal(status(g).progress, 0)
  assert.deepEqual(status(g).scouted, ['hq'])
  run(g, 'rd')
  assert.deepEqual(status(g).targets, ['hq'])
  run(g, 'hq')
  choose(g, 'push')
  assert.deepEqual(status(g).targets, ['remote1'])
  endTurn(g)
  assert.equal(g.winner, undefined)
  endTurn(g)
  endTurn(g)
  assert.equal(g.turn, 3)
  assert.equal(g.reason, 'Lockdown')
})

test('Evidence counts Runner trashes and steals, then requires local breaches even with prior reports', () => {
  const h = planHeist('swift', 2, 4, 'evidence')
  const g = game(h, { known: ['hq', 'rd'], profile: { ice: 'sentry', plan: 'assets' },
    guards: { hq: 'karuna', rd: null } })
  exercise(g.trashMany([g.corp.hand[0]], 'corp'))
  exercise(g.trashMany([g.runner.hand[0]], 'runner'))
  assert.equal(status(g).progress, 0)
  exercise(g.trashMany(g.servers.at(-1)!.root.slice(), 'runner'))
  assert.equal(status(g).progress, 1)
  add(g, 'offworld_office', 'deck')
  run(g, 'rd')
  assert.equal(status(g).progress, 2)
  choose(g, 'push')
  assert.deepEqual(status(g).targets, ['hq'])
  run(g, 'hq')
  assert.equal(g.reason, 'Bonus secured')
  assert.equal(status(g).bonus, true)
})

test('Both Evidence breaches give a payout choice unless a winning steal or an old deal already awarded the bonus', () => {
  for (const mode of ['extract', 'theft', 'winning', 'legacy'] as const) {
    const points = mode === 'winning' ? 5 : 0
    const h = planHeist('swift', 2, 4, 'evidence')
    if (mode === 'legacy') h.edition = 8
    const g = game(h, {
      known: [], profile: { ice: 'barrier', plan: 'rush' }, guards: { hq: null, rd: 'boto' },
    })
    run(g, 'hq')
    exercise(g.trashMany([g.corp.hand[0]], 'runner'))
    add(g, 'offworld_office', 'deck')
    g.runner.extraPoints = points
    run(g, 'rd')
    if (mode === 'theft' || mode === 'extract') {
      assert.deepEqual(g.project('runner').actions.map(a => a.mode), ['extract', 'theft'])
      choose(g, mode)
    }
    assert.equal(g.reason, points ? 'Agenda points' : mode === 'extract' ? 'Job complete' : 'Bonus secured')
    assert.equal(status(g).bonus, mode !== 'extract')
    assert.deepEqual(status(g).scouted, ['hq', 'rd'])
    assert.equal(status(g).scouts!.rd, 'boto')
  }
})

test('Edition 9 Evidence expires on turn three and still pays out on a last-click steal', () => {
  for (const steal of [false, true]) {
    const g = game({ ...planHeist('swift', 2, 4, 'evidence'), edition: 9 })
    while (g.turn < 3) {
      endTurn(g)
      endTurn(g)
    }
    exercise(g.trashMany([g.corp.hand[0]], 'runner'))
    while (g.runner.clicks > 1) step(g, 'credit')
    if (steal) {
      add(g, 'offworld_office', 'deck')
      run(g, 'rd')
    } else endTurn(g)
    assert.equal(g.reason, steal ? 'Job complete' : 'Lockdown')
    assert.equal(status(g).bonus, false)
  }
})

test('An extra reward requires surviving the breach after committing to the remote', () => {
  for (const lethal of [true, false]) {
    const g = game()
    run(g, 'archives')
    run(g, 'hq')
    choose(g, 'push')
    assert.deepEqual(status(g).targets, ['remote1'])
    if (lethal) g.servers.at(-1)!.root[0].counters.advancement = 4
    run(g, 'remote1')
    assert.equal(g.reason, lethal ? 'Flatline' : 'Bonus secured')
    assert.equal(status(g).bonus, !lethal)
  }
})

test('A winning steal grants the bonus only when it came from the committed server', () => {
  for (const server of ['remote1', 'rd']) {
    const g = game()
    run(g, 'archives')
    run(g, 'hq')
    choose(g, 'push')
    g.runner.extraPoints = 5
    if (server === 'rd') add(g, 'offworld_office', 'deck')
    else install(g, 'offworld_office', server)
    run(g, server)
    assert.equal(g.reason, 'Agenda points')
    assert.equal(status(g).bonus, server === 'remote1')
    // Edition five did not scout an interrupted winning R&D breach.
    assert.deepEqual(status(g).scouted, ['hq'])
  }
})

test('Lockdown loses the job even after committing to the bonus, but a last-click primary is safe', () => {
  for (const push of [false, true]) {
    const g = game()
    run(g, 'archives')
    if (push) {
      run(g, 'hq')
      choose(g, 'push')
    }
    while (g.turn < prepTurns) {
      endTurn(g)
      endTurn(g)
    }
    if (push) endTurn(g)
    else {
      while (g.runner.clicks > 1) step(g, 'credit')
      run(g, 'hq')
    }
    assert.equal(g.reason, push ? 'Lockdown' : 'Job complete')
  }
})

test('Subsidy discounts only the first ice per turn, and only at fortified headquarters', () => {
  const finale: Heist = { ...warehouse, job: 'hq' }
  for (const h of [warehouse, { ...finale, security: 1 } as const, finale]) {
    const g = game(h)
    const ice = g.corp.hand.slice(0, 2)
    exercise(g.install(ice[0], 'hq', Infinity))
    exercise(g.install(ice[1], 'rd', Infinity))
    g.corp.credits = 10
    for (const p of ice) exercise(g.rez(p))
    assert.equal(g.corp.credits, h === finale ? 6 : 4)
    endTurn(g)
    assert.equal(g.mod('rezCost', ice[0]), h === finale ? -2 : 0)
  }
})

test('Surveillance checks for a successful run at the end of each Runner turn', () => {
  const g = game({ ...warehouse, job: 'hq', rule: 'surveillance' })
  for (const breach of [false, true, false]) {
    endTurn(g)
    const before = g.corp.credits
    if (breach) run(g, 'archives')
    endTurn(g)
    assert.equal(g.corp.credits, before + (breach ? 0 : 2))
  }
})

test('Each faction can rebuild six slots across jobs while keeping its signature, loot and pinned card', () => {
  for (const runner of runnerIds) for (const signature of [...signatures, ...teams[factionOf(runner)].map(r => mastery[r])]) {
    const modern = planHeist(signature, 3, 2)
    const trials = factions.some(f => f === runner) && signatures.includes(signature)
      ? [firstHeist(signature, 3, 'surveillance', 'warehouse', 2), modern] : [modern]
    for (const trial of trials) {
      let h: Heist = { ...trial, runner }
      const kit = runnerFor(h)
      assert.ok([kit.identity, ...kit.breakers, ...kit.personal].every(id => cards[id].faction === factionOf(runner)))
      for (;;) {
        if (h.job === 'hq') h.gear = [kit.breakers[1], 'dreamnet']
        for (const ids of Object.values(presets(h))) {
          assert.ok(validSideboard(ids, h))
          const job = { ...h, sideboard: ids }
          const { runner: deck, setup } = heistDeal(job, 'presets')
          assert.equal(deck.identity, kit.identity)
          assert.equal(Object.values(deck.cards).reduce((a, b) => a + b), 30)
          assert.ok(Object.entries(deck.cards).every(([id, n]) => supported.has(id) && n > 0 && n <= cards[id].copies))
          const placed = { ...deck.cards }
          for (const id of [...setup.rig!, ...setup.runner!.hand!]) assert.ok(--placed[id] >= 0)
          assert.ok(setup.runner!.hand!.includes(ids[0]))
          assert.ok(setup.runner!.hand!.length <= 5)
        }
        if (h.job === 'hq') break
        const pick = offers(h)[0]
        h = nextHeist(h, pick)
        for (const id of kitFor(h, pick).support) assert.ok(poolFor(h).includes(id))
      }
    }
  }
  assert.ok(!validSideboard(Array(6).fill('tailgate'), warehouse))
  assert.ok(!validSideboard(presets(warehouse).signature, { ...warehouse, edition: 4 }))
})

test('Only earned plan information reaches the Runner pilot at headquarters', () => {
  const h = nextHeist(nextHeist(warehouse))
  const { corp, runner, setup } = heistDeal(h, 'intel')
  const board = (heist: Heist) => new Match('intel', corp, runner, { heist, setup })
  assert.equal(status(board(h)).plan, undefined)
  const informed = board({ ...h, dossier: { plan: 'damage' } })
  assert.equal(status(informed).plan, 'damage')
  assert.equal(informed.project('corp').heist?.plan, undefined)
})

test('A live breach reveals just its own report before the risk choice, including after a restart', () => {
  const { heistIntel } = heistDeal(warehouse, 'live reports').setup
  assert.ok(heistIntel)
  const g = game(warehouse, heistIntel)
  assert.equal(status(g).scouts, undefined)
  run(g, 'rd')
  const first = status(g)
  assert.equal(first.ice, heistIntel.profile.ice)
  assert.equal(first.plan, undefined)
  run(g, 'archives')
  run(g, 'hq')
  assert.ok(g.project('runner').actions.some(a => a.mode === 'push'))
  assert.deepEqual(first.scouts, { rd: heistIntel.guards.rd })
  assert.equal(status(g).plan, heistIntel.profile.plan)
  assert.equal(g.project('corp').heist!.plan, undefined)
  assert.equal(g.project('corp').heist!.scouts, undefined)

  const finished = { ...warehouse, dossier: heistIntel.profile, scouts: status(g).scouts }
  // Reconstructing a finished game must start with only the intel earned BEFORE it.
  assert.equal(status(game(finished, heistIntel)).plan, undefined)
  const next = nextHeist(finished)
  const known = heistDeal(next, 'live reports').setup.heistIntel
  assert.deepEqual(status(game(next, known)).scouts, finished.scouts)
})

test('Only edition 9 Headquarters locks down. A final-click steal counts before the deadline', () => {
  const finale = toHeadquarters(planHeist('docklands_pass', 1, 1))
  for (const scenario of ['late steal', 'lockdown', 'legacy', 'current']) {
    const edition = scenario === 'legacy' ? 8 : scenario === 'current' ? finale.edition : 9
    const g = game({ ...finale, edition })
    assert.equal(g.project('runner').corp.goal, 7)
    while (g.turn < finaleTurns || g.active !== 'runner') endTurn(g)
    while (g.runner.clicks > 1) step(g, 'credit')
    assert.equal(g.winner, undefined)
    if (scenario === 'lockdown') {
      endTurn(g)
      assert.equal(g.winner, 'corp')
      assert.equal(g.reason, 'Lockdown')
      continue
    }
    if (scenario !== 'late steal') {
      endTurn(g)
      endTurn(g)
      assert.equal(g.winner, undefined)
      assert.equal(g.turn, finaleTurns + 1)
    }
    g.runner.extraPoints = 5
    add(g, 'offworld_office', 'deck')
    run(g, 'rd')
    assert.equal(g.winner, 'runner')
    assert.equal(g.reason, 'Agenda points')
  }
})

test('Take time to set up, then push from the last click. Only that commitment starts the clock', () => {
  for (const outcome of ['finish', 'expire', 'corp scores', 'leave']) {
    const g = game(atRaid('swift', 2, 4, 'lab'))
    while (g.turn < 4) {
      endTurn(g)
      endTurn(g)
    }
    run(g, 'rd')
    endTurn(g)
    endTurn(g)
    assert.equal(g.turn, 5)
    assert.equal(status(g).pushDeadline, undefined)
    while (g.runner.clicks > 1) step(g, 'credit')
    run(g, 'rd')
    assert.equal(g.runner.clicks, 0)
    assert.match(g.project('runner').prompt!, /end of turn 6/)
    if (outcome === 'leave') {
      choose(g, 'extract')
      assert.equal(g.reason, 'Job complete')
      assert.equal(status(g).pushDeadline, undefined)
      continue
    }
    choose(g, 'push')
    assert.equal(status(g).pushDeadline, 6)
    assert.equal(g.project('corp').heist!.pushDeadline, 6)
    endTurn(g)
    if (outcome === 'corp scores') {
      g.corp.extraPoints = raidCorpGoal
      endTurn(g)
      assert.equal(g.winner, 'corp')
      assert.equal(g.reason, 'Agenda points')
      continue
    }
    endTurn(g)
    assert.equal(g.turn, 6)
    while (g.runner.clicks > 1) step(g, 'credit')
    if (outcome === 'finish') run(g, 'remote1')
    else endTurn(g)
    assert.equal(g.reason, outcome === 'finish' ? 'Bonus secured' : 'Lockdown')
    assert.equal(status(g).bonus, outcome === 'finish')
  }
})

test('Ordinary raid objectives race the Corp to four while Relay and old saves keep their printed limits', () => {
  for (const job of prepJobs) {
    const legacy = job !== 'exchange' && job !== 'vault'
    for (const old of legacy ? [true, false] : [false]) {
      const h = atRaid('swift', 2, 2, job)
      assert.equal(h.job, job)
      if (old) h.edition = 9
      const g = game(h)
      const race = !old && job !== 'relay'
      for (const side of ['runner', 'corp'] as const) {
        assert.equal(g.project(side).corp.goal, race ? raidCorpGoal : 7)
        assert.equal(g.project(side).runner.goal, 7)
      }
      g.corp.extraPoints = raidCorpGoal - 1
      step(g, 'credit')
      assert.equal(g.winner, undefined)
      g.corp.extraPoints++
      step(g, 'credit')
      assert.equal(g.winner, race ? 'corp' : undefined)
      if (race) assert.equal(g.reason, 'Agenda points')
    }
  }
})

test('The first Warehouse offers a real choice. Earlier deals award the bonus automatically', () => {
  const first = planHeist('docklands_pass', 1, 1)
  for (const mode of ['push', 'extract', 'legacy'] as const) {
    const h: Heist = mode === 'legacy' ? { ...first, edition: 8 } : first
    const g = game(h)
    run(g, 'archives')
    run(g, 'hq')
    if (mode !== 'legacy') {
      assert.equal(g.winner, undefined)
      choose(g, mode)
      if (mode === 'push') run(g, 'remote1')
    }
    assert.equal(g.winner, 'runner')
    const next = nextHeist({ ...h, bonus: status(g).bonus }, 'swift')
    assert.equal(next.sites![0].result, mode === 'extract' ? 'off' : 'stolen')
    assert.equal(next.caches, mode === 'extract' ? 0 : 1)
  }
})

test('A paid spare uses exactly one of six slots across raids and the finale, independently of the two free installs', () => {
  for (const runner of runnerIds) {
    const h = { ...planHeist('swift', 2, 15, 'warehouse'), runner }
    const [wall, gate, killer] = runnerFor(h).breakers
    const baseline = presets(h).denial
    const board = [gate, ...baseline.slice(1)]
    assert.equal(validSideboard(board, h), true)
    assert.equal(validSideboard(board, { ...h, edition: 13 }), false)
    const two = { ...nextHeist(h, offers(h)[0]), sideboard: baseline }
    assert.deepEqual(pinSpare(two, gate), board)
    assert.ok(validSideboard(board, two))
    assert.ok(!validSideboard([gate, wall, ...board.slice(2)], two))
    assert.ok(!validSideboard([gate, gate, ...board.slice(2)], two))
    assert.ok(!validSideboard([factionOf(runner) === 'anarch' ? 'makler' : 'buzzsaw', ...board.slice(1)], two))
    assert.equal(heistDeck({ ...two, sideboard: board }).cards[gate], 3)
    const finale = { ...toHeadquarters(nextHeist({ ...two, sideboard: board }, offers(two)[0])), gear: [wall, 'cacophony'] }
    assert.deepEqual(finale.sideboard, board)
    const { corp, runner: deck, setup } = heistDeal(finale, 'outpost-finale')
    assert.equal(Object.values(deck.cards).reduce((a, b) => a + b), 30)
    assert.equal(deck.cards[gate], 1)
    assert.equal(deck.cards[killer], undefined)
    const g = new Match('outpost-finale/hq', corp, deck, { heist: finale, setup })
    const view = g.project('runner')
    assert.ok(view.runner.hand.some(c => c.id === gate))
    assert.ok(!view.rig.some(c => c.id === gate))
    assert.ok(view.rig.some(c => c.id === wall))
    const changed = pinSpare(finale, killer)
    assert.deepEqual(changed, [killer, ...board.slice(1)])
    // Changing the rig can overlap a previously carried spare. It remains
    // a paid card in hand, separate from the copy installed for free.
    const overlap = { ...finale, gear: [gate, 'cacophony'] }
    assert.equal(heistDeck(overlap).cards[gate], 2)
    assert.ok(heistDeal(overlap, 'changed-gear').setup.runner!.hand!.includes(gate))
  }
})

test('A contract and previous loot cannot add a third guaranteed card to a pinned opener', () => {
  const m = planHeist('swift', 2, 4, 'warehouse', 'courier')
  const next = nextHeist(m, offers(m)[0], undefined, 'warehouse')
  assert.equal(next.job, 'warehouse')
  const gate = runnerFor(next).breakers[1]
  const sideboard = pinSpare(next, gate)
  const hand = heistDeal({ ...next, sideboard }, 'two-same').setup.runner!.hand!
  assert.deepEqual(hand, [next.signature, gate])
})

test('The lead changes only the opening draw, and a win always banks the starting signature', () => {
  const first = planHeist('docklands_pass', 3, 3)
  const second = nextHeist(first, offers(first)[0])
  const last = nextHeist(second, offers(second)[0])
  const finale = nextHeist(last, offers(last)[0])
  const saved = heistDeck(finale)
  const basis = sideboardFor(finale)
  assert.deepEqual(leadsFor(first), [first.signature])
  assert.deepEqual(leadsFor(finale), [first.signature, ...finale.loot])
  const legacy = { ...finale, edition: 15 as const, lead: finale.loot[0] }
  assert.deepEqual(leadsFor(legacy), [first.signature])
  assert.equal(leadFor(legacy), first.signature)
  assert.equal(leadFor({ ...finale, lead: 'missing' }), first.signature)
  for (const lead of leadsFor(finale)) {
    const h = { ...finale, lead }
    assert.equal(h.signature, first.signature)
    assert.deepEqual(heistDeck(h), saved)
    assert.deepEqual(sideboardFor(h), basis)
    assert.deepEqual(heistDeal(h, 'switching').setup.runner!.hand, [lead, basis[0]])
    const c = bank(emptyCollection, { heist: h, winner: 'runner' }, h.loot[0])
    assert.deepEqual(c.clears, { [first.signature]: 3 })
    assert.deepEqual(c.unlocked, [first.signature, h.loot[0]])
  }
})

test('A heist mulligan keeps the same two physical cards, redraws three once and consumes no actions', () => {
  for (const runner of factions) {
    const first = { ...planHeist('docklands_pass', 1, 1), runner }
    first.sideboard = pinSpare(first, runnerFor(first).breakers[0])
    const second = { ...nextHeist(first, offers(first)[0], undefined, 'lab'), lead: offers(first)[0] }
    const third = nextHeist(second, offers(second)[0])
    const finale = { ...nextHeist(third, offers(third)[0]), lead: offers(third)[0] }
    assert.equal(leadFor(third), second.lead)
    for (const h of [first, second, third, finale]) {
      const seen = new Set<string>()
      for (let i = 0; i < 8; i++) {
        const seed = 'grip/' + i
        const d = heistDeal(h, seed)
        const make = () => new Match(seed + '/' + h.job, d.corp, d.runner, { heist: h, setup: d.setup })
        const g = make()
        const choose = (m: Match, side: 'corp' | 'runner', kind: string) =>
          m.apply(side, m.project(side).actions.find(a => a.kind === kind)!.key)
        const hq = h.job === 'hq'
        if (hq) choose(g, 'corp', 'keep')
        const v = g.project('runner')
        assert.equal(v.phase, 'mulligan')
        assert.equal(v.runner.hand.length, 5)
        const anchors = v.runner.hand.slice(0, 2)
        assert.deepEqual(anchors.map(c => c.id), [leadFor(h), sideboardFor(h)[0]])
        seen.add(v.runner.hand.slice(2).map(c => c.id).join('/'))
        const supply = () => [...g.runner.deck, ...g.runner.hand, ...g.rig].filter(c => !c.id.startsWith('heist_'))
          .map(c => c.id).sort()
        const before = supply()
        assert.equal(before.length, 30)
        const rig = v.rig.map(c => c.uid)
        choose(g, 'runner', 'mulligan')
        const after = g.project('runner')
        assert.deepEqual(after.runner.hand.slice(0, 2), anchors)
        assert.equal(after.runner.hand.length, 5)
        assert.equal(after.runner.credits, v.runner.credits)
        assert.equal(after.turn, 1)
        assert.equal(after.active, hq ? 'corp' : 'runner')
        if (!hq) assert.equal(after.runner.clicks, 4)
        assert.ok(!after.actions.some(a => a.kind === 'mulligan'))
        assert.deepEqual(after.rig.map(c => c.uid), rig)
        assert.deepEqual(supply(), before)
        const kept = make()
        if (hq) choose(kept, 'corp', 'keep')
        choose(kept, 'runner', 'keep')
        assert.deepEqual(kept.project('runner').runner.hand.map(c => c.id), v.runner.hand.map(c => c.id))
      }
      assert.ok(seen.size > 1)
    }
  }
})

test('Shared loot has one common support and three faction variants. Only one extra personal card fits the sideboard', () => {
  for (const signature of signatures) {
    const kits = factions.map(runner => kitFor({ ...planHeist(signature, 1, 2), runner }, signature))
    assert.equal(new Set(kits.map(kit => kit.support[0])).size, 1)
    assert.equal(new Set(kits.map(kit => kit.support[1])).size, factions.length)
  }
  const personal = new Set<string>()
  for (const runner of runnerIds) {
    const h = { ...planHeist('swift', 1, 5), runner, kitCount: 2 }
    const { engine } = runnerFor(h)
    assert.ok(engine && supported.has(engine))
    personal.add(engine)
    const sideboard = openerFor(h, engine)
    assert.ok(validSideboard(sideboard, h))
    assert.ok(!validSideboard([engine, engine, ...sideboard.slice(2)], h))
    const { runner: deck, setup } = heistDeal({ ...h, sideboard }, 'personal')
    assert.equal(deck.cards[engine], 3)
    assert.deepEqual(setup.runner!.hand, [h.signature, engine])
  }
  assert.equal(personal.size, runnerIds.length)
})

test('Saved sideboards still fit an in-progress board and an existing collection retains its stock', () => {
  for (let n = 2; n <= 5; n++) {
    const old = { ...planHeist('docklands_pass', 1, 7), edition: 22 as const, kitCount: n }
    const stock = supplyFor({ ...emptyCollection, edition: 2, attempts: 6, unlocked: signatures.slice(0, n) })
    for (const runner of runnerIds) {
      const before = toHeadquarters({ ...old, runner })
      const after = toHeadquarters({ ...planHeist('docklands_pass', 1, 7), runner, ...stock })
      assert.ok(validSideboard(presets(before).denial, before))
      assert.ok(poolFor(before).every(card => poolFor(after).includes(card)))
      assert.ok(equipmentFor(before).every(card => equipmentFor(after).includes(card)))
      for (const [, list] of availablePresets(before)) assert.ok(validSideboard(list, after))
    }
  }
})

test('Mastery expands guest cards from teammates to any faction, inside the same six slots', () => {
  const trainees = ['criminal', 'shaper', 'loup', 'anarch', 'lat', 'sable', 'mercury', 'hoshiko']
  const campaign = (n: number) => ({ ...emptyCollection, attempts: 28, unlocked: signatures,
    records: Object.fromEntries(trainees.slice(0, n).flatMap(r => [[r + '/hb', 1], [r + '/nbn', 1]] as const)) })
  const plan = (n: number) => ({ ...planHeist('swift', 1, 29), ...supplyFor(campaign(n)), runner: 'sable' as const })
  const guest = 'penumbral_toolkit', other = 'devadatta_drone'
  assert.equal(kitCount(campaign(0)), 8)
  assert.deepEqual(guestCards(plan(0)), [])
  assert.deepEqual(guestCards(plan(3)), [])
  const teammate = plan(4)
  assert.deepEqual(guestCards(teammate), [{ id: 'criminal', card: guest }])
  assert.ok(!poolFor(plan(5)).includes(other))
  const remote = plan(6)
  assert.ok(validSideboard(openerFor(remote, other), remote))
  const both = [guest, other, ...sideboardFor(remote).slice(2)]
  assert.equal(validSideboard(both, plan(7)), false)
  const full = plan(8)
  assert.ok(validSideboard(both, full))
  assert.ok(!validSideboard([guest, guest, ...both.slice(2)], full))
  assert.ok(!validSideboard([guest, other, 'running_hot', ...both.slice(3)], full))
  const end = toHeadquarters({ ...full, sideboard: both })
  assert.ok(validSideboard(both, end))
  const { runner, setup } = heistDeal(end, 'two-guests')
  assert.equal(Object.values(runner.cards).reduce((a, b) => a + b, 0), 30)
  assert.deepEqual(setup.runner!.hand, ['swift', guest])
  for (const r of runnerIds) {
    const h = { ...full, runner: r }
    assert.equal(availablePresets(h).length, 5)
    assert.ok(!guestCards(h).some(g => g.card === runnerFor(h).engine))
    for (const { card } of guestCards(h)) {
      const list = openerFor(h, card)
      assert.ok(validSideboard(list, h))
      const deck = heistDeck({ ...h, sideboard: list })
      assert.ok(Object.values(deck.cards).every(n => n <= 3))
    }
  }
})
