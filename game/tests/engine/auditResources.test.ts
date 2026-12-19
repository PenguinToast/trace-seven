import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { registry } from '../../registry.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import {
  add, board, exercise, fixture, identity, install, live, pass, pick, run, scored, start, step, use, yes,
} from '../rulings/legacyBoardHelpers.ts'

test('The Source charges before theft and goes away afterward. Human First pays on both theft and scoring', () => {
  const g = board()
  const source = install(g, 'the_source')
  install(g, 'human_first')
  const inHand = add(g, 'hostile_takeover')
  g.runner.credits = 2
  exercise(g.access(inHand), pass)
  assert.equal(inHand.zone, 'hand')
  assert.equal(source.zone, 'installed')
  g.runner.credits++
  exercise(g.access(inHand), d => pick(d, /Steal/i))
  assert.ok(g.runner.scored.includes(inHand))
  assert.equal(g.runner.credits, 1)
  assert.equal(source.zone, 'discard')

  g.active = 'corp'
  const agenda = install(g, 'offworld_office', 'new')
  agenda.counters.advancement = 4
  exercise(g.score(agenda))
  assert.ok(g.corp.scored.includes(agenda))
  assert.equal(g.runner.credits, 3)
})

test('Motivation privately shows one stack card. Woman in the Red Dress reveals the R&D top even if the Corp declines the draw', () => {
  const g = board()
  install(g, 'motivation')
  install(g, 'woman_in_the_red_dress')
  const hidden = add(g, 'corroder', 'deck')
  const top = add(g, 'biotic_labor', 'deck')
  exercise(g.emit('turnStart'), d => d.side === 'runner' ? yes(d) : pass(d))
  assert.equal(g.runner.deck[0], hidden)
  assert.equal(g.corp.deck[0], top)
  for (const side of ['runner', 'corp'] as const) {
    const log = g.project(side).log.join(' ')
    assert.ok(log.includes(top.card.title))
    assert.equal(log.includes(hidden.card.title), side === 'runner')
  }
})

test('Flint pays for an expose by leaving play, without rezzing the target', () => {
  const g = board()
  const target = install(g, 'heimdall_1_0', 'hq')
  const flint = install(g, 'raymond_flint')
  assert.ok(!g.project('runner').log.join(' ').includes(target.card.title))
  use(g, flint, d => pick(d, target))
  assert.equal(flint.zone, 'discard')
  assert.ok(!target.rezzed)
  assert.ok(g.project('runner').log.join(' ').includes(target.card.title))
})

test('Kasi String becomes a point when charged to four by Daeg, outside a run', () => {
  const g = board()
  const k = install(g, 'kasi_string')
  install(g, 'daeg_first_net_cat')
  k.counters.power = 3
  const agenda = add(g, 'hostile_takeover')
  exercise(g.access(agenda), d => pick(d, k))
  assert.ok(g.runner.scored.includes(agenda))
  assert.ok(g.runner.scored.includes(k))
  assert.equal(g.runner.points, 2)
})

test('Beckman allots a click. She and Zona Sul cannot stay installed while tagged, even with no tag tokens', () => {
  const g = board()
  const rachel = install(g, 'rachel_beckman')
  exercise(g.beginTurn('runner', g.runner), pass)
  assert.equal(g.runner.clicks, 5)
  const zona = install(g, 'zona_sul_shipping')
  install(g, 'paparazzi')
  assert.equal(g.runner.tags, 0)
  assert.equal(rachel.zone, 'discard')
  assert.equal(zona.zone, 'discard')
  exercise(g.beginTurn('runner', g.runner), pass)
  assert.equal(g.runner.clicks, 4)
  for (const id of [rachel.id, zona.id]) assert.equal(install(g, id).zone, 'discard')
})

test('Acme can trash a resource just by an outer ice encounter. An inactive resource waits until its ability returns', () => {
  const g = board()
  identity(g, 'acme_consulting_the_truth_you_need')
  const zona = install(g, 'zona_sul_shipping')
  live(g, 'ice_wall', 'rd')
  exercise(g.makeRun('rd'), pass)
  assert.equal(zona.zone, 'discard')
  assert.equal(g.runner.tags, 0)

  const rachel = install(g, 'rachel_beckman')
  rachel.marks.muted = 1
  exercise(g.tag(1))
  assert.equal(rachel.zone, 'installed')
  delete rachel.marks.muted
  exercise(g.window('start-window'), pass)
  assert.equal(rachel.zone, 'discard')
})

test('Manuel grants a second R&D access while tagged by MCA Informant, with no physical tags', () => {
  const g = board()
  install(g, 'manuel_lattes_de_moura')
  const connection = install(g, 'kati_jones')
  g.active = 'corp'
  exercise(g.play(add(g, 'mca_informant')), d => pick(d, connection))
  assert.equal(g.runner.tags, 0)
  g.active = 'runner'
  const second = add(g, 'hostile_takeover', 'deck')
  add(g, 'hedge_fund', 'deck')
  exercise(g.makeRun('rd'), pass)
  assert.ok(g.runner.scored.includes(second))
})

test('Chrome Parlor protects the installation of cybernetics, not later damage', () => {
  const g = board()
  const card = add(g, 'sure_gamble')
  install(g, 'chrome_parlor')
  install(g, 'brain_cage')
  assert.equal(g.runner.core, 0)
  assert.equal(card.zone, 'hand')
  exercise(g.damage(1, 'core'))
  assert.equal(g.runner.core, 1)
  assert.equal(card.zone, 'discard')
})

for (const [id, damage, hits, remaining, zone, price] of [
  ['bio_modeled_network', 'net', 3, 1, 'discard', 0],
  ['biometric_spoofing', 'core', 3, 1, 'discard', 0],
  ['caldera', 'core', 3, 1, 'installed', 6],
  ['crash_space', 'meat', 4, 1, 'discard', 0],
  ['jarogniew_mercs', 'meat', 5, 1, 'discard', 0],
  ['paparazzi', 'meat', 3, 0, 'installed', 0],
  ['guru_davinder', 'net', 3, 0, 'installed', 4],
] as const) test(`${id} protects against ${damage} damage up to its limit and pays its own cost`, () => {
  const g = board()
  const p = install(g, id)
  for (let i = 0; i < hits; i++) add(g, 'sure_gamble')
  g.runner.credits = 6
  exercise(g.damage(hits, damage), d => {
    const amount = d.options.findIndex(o => o.terms?.prevention?.amount === hits - remaining)
    return amount >= 0 ? amount : yes(d)
  })
  assert.equal(g.runner.hand.length, hits - remaining)
  assert.equal(g.runner.core, damage === 'core' ? remaining : 0)
  assert.equal(p.zone, zone)
  assert.equal(g.runner.credits, 6 - price)
})

test('Citadel and Clone trash the whole grip and prevent all meat damage', () => {
  for (const id of ['citadel_sanctuary', 'sacrificial_clone']) {
    const g = board()
    const p = install(g, id)
    const physical = [install(g, 'akamatsu_mem_chip'), install(g, 'scrubber')]
    const retained = [install(g, 'ice_carver'), install(g, 'corroder')]
    g.runner.tags = 2
    for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
    exercise(g.damage(3, 'meat'), yes)
    assert.equal(p.zone, 'discard')
    assert.equal(g.runner.hand.length, 0)
    assert.equal(g.winner, undefined)
    const clone = id === 'sacrificial_clone'
    assert.equal(g.runner.credits, clone ? 0 : 30)
    assert.equal(g.runner.tags, clone ? 0 : 2)
    assert.ok(physical.every(t => t.zone === (clone ? 'discard' : 'installed')))
    assert.ok(retained.every(t => t.zone === 'installed'))
  }
})

test('A paid interrupt can become affordable mid-damage. Tech Trader funds Caldera after Biometric Spoofing', () => {
  const g = board()
  install(g, 'tech_trader')
  const mask = install(g, 'biometric_spoofing')
  install(g, 'caldera')
  g.runner.credits = 2
  add(g, 'sure_gamble')
  exercise(g.damage(3, 'net'), d => Math.max(0, d.options.findIndex(o => !!o.terms?.prevention?.amount)))
  assert.equal(mask.zone, 'discard')
  assert.equal(g.runner.credits, 0)
  assert.equal(g.runner.hand.length, 1)
})

test('After The Cleaners adds damage on the Corp’s priority, Jarogniew can spend additional counters', () => {
  const g = board()
  const mercs = install(g, 'jarogniew_mercs')
  scored(g, 'the_cleaners')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  let count = 0
  exercise(g.damage(2, 'meat', add(g, 'scorched_earth')), d => {
    const amount = ++count === 1 ? 1 : 2
    const index = d.options.findIndex(o => o.terms?.prevention?.amount === amount)
    assert.ok(index >= 0)
    return index
  })
  assert.equal(mercs.counters.power, 1)
  assert.equal(g.runner.hand.length, 3)
})

test('An agenda taken during access pays Jackpot! and Aaron also collects on a Corp score', () => {
  const g = board()
  const bank = install(g, 'jackpot'), aaron = install(g, 'aaron_marron')
  exercise(g.emit('turnStart'), yes)
  const stolen = add(g, 'hostile_takeover')
  exercise(g.access(stolen), d => pick(d, '1'))
  assert.ok(g.runner.scored.includes(stolen))
  assert.equal(bank.zone, 'discard')
  assert.equal(g.runner.credits, 31)
  assert.equal(aaron.counters.power, 2)
  const another = install(g, 'hostile_takeover', 'new')
  another.counters.advancement = 2
  exercise(g.score(another))
  assert.equal(aaron.counters.power, 4)
})

test('Dadiana pays below six and trashes herself for three meat if installed with no credits left', () => {
  const g = board()
  const p = install(g, 'dadiana_chacon')
  g.runner.credits = 5
  exercise(g.emit('turnStart'))
  assert.equal(g.runner.credits, 6)
  exercise(g.emit('turnStart'))
  assert.equal(g.runner.credits, 6)
  exercise(g.trash(p))
  const next = add(g, 'dadiana_chacon')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  g.runner.credits = next.card.cost!
  exercise(g.install(next))
  assert.equal(next.zone, 'discard')
  assert.equal(g.runner.hand.length, 0)
})

test('Order of Sol can match an empty pool as each turn starts but pays just once in the same turn', () => {
  const g = board()
  install(g, 'order_of_sol')
  g.runner.credits = 0
  exercise(g.emit('turnStart'))
  assert.equal(g.runner.credits, 1)
  exercise(g.fund('runner', 1))
  assert.equal(g.runner.credits, 0)
  g.active = 'corp'
  exercise(g.beginTurn('corp', g.corp), pass)
  assert.equal(g.runner.credits, 1)
})

test('Ghost Runner can finish a run payment with no credits in the pool and then leaves play', () => {
  const g = board()
  const p = install(g, 'ghost_runner')
  g.runner.credits = 0
  assert.equal(g.money('runner'), 0)
  run(g)
  exercise(g.fund('runner', 3))
  assert.equal(g.runner.credits, 0)
  assert.equal(p.zone, 'discard')
})

test('Archives powers Crypt, but Slums cannot pay the trash cost of a card already in Archives', () => {
  const g = board()
  const crypt = install(g, 'crypt')
  const p = add(g, 'pad_campaign', 'discard')
  install(g, 'salsette_slums')
  exercise(g.makeRun('archives'), d => {
    if (d.focus === crypt) return yes(d)
    assert.ok(!d.options.some(o => o.accessSource === 'salsette_slums'))
    return pass(d)
  })
  assert.equal(crypt.counters.virus, 1)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.credits, 30)
})

test('Wasteland pays on the first self-trash only. Technical Writer and Friend of a Friend still pay fully', () => {
  const g = board()
  install(g, 'wasteland')
  const t = install(g, 'technical_writer')
  install(g, 'corroder')
  install(g, 'security_chip')
  const friend = install(g, 'friend_of_a_friend')
  use(g, t)
  assert.equal(t.zone, 'discard')
  assert.equal(g.runner.credits, 33)
  use(g, friend, pass, 1)
  assert.equal(friend.zone, 'discard')
  assert.equal(g.runner.credits, 42)
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.clicks, 2)
})
for (const [id, type, damage, left] of [
  ['biometric_spoofing', 'core', 3, 3],
  ['airbladex_jsrf_ed', 'net', 4, 3],
  ['feedback_filter', 'core', 3, 3],
  ['monolith', 'core', 2, 3],
  ['ramujan_reliant_550_bmi', 'core', 2, 3],
  ['plascrete_carapace', 'meat', 4, 3],
  ['recon_drone', 'net', 4, 3],
  ['bio_modeled_network', 'net', 4, 2],
  ['sacrificial_clone', 'meat', 4, 0],
  ['crash_space', 'meat', 4, 3],
  ['citadel_sanctuary', 'meat', 4, 0],
] as const) test(`Jesminder and Thunder can install ${id} during a damage interrupt after Heartbeat trashes Muertos`, () => {
  const g = board('jesminder_sareen_girl_behind_the_curtain')
  const muertos = install(g, 'muertos_gang_member')
  install(g, 'heartbeat')
  install(g, 'thunder_art_gallery')
  const trap = id === 'recon_drone' ? install(g, 'project_junebug', 'new') : undefined
  if (trap) trap.counters.advancement = 2
  const ping = install(g, 'ping', trap?.server ?? 'rd')
  const program = id === 'monolith' ? add(g, 'cloak') : undefined
  const protector = add(g, id)
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  run(g).server = ping.server!
  exercise(trap ? g.access(trap) : g.damage(damage, type), d => {
    if (d.phase === 'access' && d.side === 'runner' && d.focus === trap) return pass(d)
    if (d.focus === protector) {
      const prevent = d.options.findIndex(o => o.terms?.prevention?.amount === damage - 1)
      if (prevent >= 0) return prevent
    }
    const target = d.options.findIndex(o => [muertos.uid, ping.uid, protector.uid].includes(o.card!))
    if (target >= 0) return target
    return yes(d)
  })
  assert.ok(ping.rezzed)
  assert.equal(g.runner.tags, 0)
  assert.equal(protector.zone, id === 'plascrete_carapace' || program ? 'installed' : 'discard')
  if (id === 'plascrete_carapace') assert.equal(protector.counters.power, 1)
  if (id === 'recon_drone') assert.equal(g.runner.credits, 30 - Math.max(0, protector.card.cost! - 1) - 3)
  assert.equal(g.runner.hand.length, left)
  assert.equal(g.runner.core, 0)
})

test('Heartbeat can trash again when The Cleaners increases damage and priority returns', () => {
  const g = board()
  const beat = install(g, 'heartbeat')
  const pair = [install(g, 'daily_casts'), install(g, 'daily_casts')]
  scored(g, 'the_cleaners')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  exercise(g.damage(2, 'meat', add(g, 'scorched_earth')), d => {
    const target = pair.find(t => t.zone === 'installed')
    if (!target) return pass(d)
    return d.options.some(o => o.card === target.uid) ? pick(d, target) : yes(d)
  })
  assert.ok(pair.every(t => t.zone === 'discard'))
  assert.equal(beat.zone, 'installed')
  assert.equal(g.runner.hand.length, 2)
})

test('Each link connection meets Globalsec’s threshold and discounts installing Jak', () => {
  for (const id of ['the_helpful_ai', 'maxwell_james', 'the_archivist']) {
    const g = board()
    const clearance = add(g, 'globalsec_security_clearance')
    assert.ok(!g.canInstall(clearance))
    install(g, id)
    assert.ok(g.canInstall(clearance))
    const jak = add(g, 'jak_sinclair')
    exercise(g.install(jak), pass)
    assert.equal(jak.zone, 'installed')
    assert.equal(g.runner.credits, 29)
  }
})

test('Jak’s free opening run cannot use Corroder. A subsequent ordinary run can', () => {
  const g = board()
  const jak = install(g, 'jak_sinclair')
  const breaker = install(g, 'corroder')
  live(g, 'ice_wall', 'hq')
  exercise(g.emit('turnStart'), d => {
    if (d.focus === jak) return d.options.some(o => o.answer) ? yes(d) : pick(d, 'HQ')
    assert.ok(!d.options.some(o => o.card === breaker.uid && o.exec))
    return pass(d)
  })
  assert.ok(!g.flags['success:hq'])
  exercise(g.makeRun('hq'), d => {
    const i = d.options.findIndex(o => /Fully break/.test(o.label))
    return i >= 0 ? i : pass(d)
  })
  assert.equal(g.flags['success:hq'], 1)
})

test('Always Be Running spends two clicks to break one chosen subroutine once each turn', () => {
  const g = board()
  const directive = install(g, 'always_be_running')
  const ice = live(g, 'eli_1_0', 'rd')
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(row => new EncounterRow(row))
  const options = () => registry[directive.id].abilities!(g, directive, 'runner', 'encounter-ice')
  g.runner.clicks = 1
  assert.ok(options().every(o => !o.exec))
  g.runner.clicks = 4
  exercise(options()[0].exec!())
  assert.equal(r.subs.filter(s => s.broken).length, 1)
  assert.equal(g.runner.clicks, 2)
  assert.ok(options().every(o => !o.exec))
})

test('Tyson spends two clicks to put revealed hardware, but no programs, in the grip', () => {
  const g = board()
  const tutor = install(g, 'tyson_observatory')
  const hw = add(g, 'comet', 'deck')
  const program = add(g, 'corroder', 'deck')
  use(g, tutor, d => {
    assert.ok(!d.options.some(o => o.card === program.uid))
    return pick(d, hw)
  })
  assert.equal(g.runner.clicks, 2)
  assert.equal(hw.zone, 'hand')
  assert.ok(g.project('corp').log.join(' ').includes(hw.card.title))
})

test('Political Operative can only be installed after HQ success', () => {
  const g = board()
  const p = add(g, 'political_operative')
  exercise(g.makeRun('rd'), pass)
  assert.ok(!g.canInstall(p))
  exercise(g.makeRun('hq'), pass)
  assert.ok(g.canInstall(p))
  exercise(g.install(p))
  assert.equal(p.zone, 'installed')
})

test('Keros misses the first Runner derez if it happened before Keros entered play', () => {
  const list = decks['starter-runner']
  const g = new Match('late Keros', decks['starter-corp'], {
    ...list, cards: { ...list.cards, keros_mcintyre: 1 },
  })
  g.active = 'runner'
  g.serial = 5
  g.runner.credits = 10
  const wall = live(g, 'ice_wall', 'hq')
  g.flags['success:hq'] = 1
  exercise(g.play(add(g, 'emergency_shutdown')))
  assert.ok(!wall.rezzed)
  const keros = [...g.runner.hand, ...g.runner.deck].find(t => t.id === 'keros_mcintyre')!
  exercise(g.install(keros, undefined, Infinity), pass)
  exercise(g.rez(wall, Infinity))
  exercise(g.play(add(g, 'emergency_shutdown')))
  assert.ok(!wall.rezzed)
  assert.equal(g.runner.credits, 10)
})

test('Slums pays a trash cost with Scrubber and Paricia, but cannot use credits for trashing installed cards', () => {
  const g = board()
  const p = install(g, 'pad_campaign', 'new')
  install(g, 'salsette_slums')
  install(g, 'miss_bones')
  g.runner.credits = 0
  exercise(g.access(p), d => {
    assert.ok(!d.options.some(o => o.accessSource === 'salsette_slums'))
    return pass(d)
  })
  const credits = [install(g, 'scrubber'), install(g, 'paricia')]
  exercise(g.access(p), d => pick(d, /Remove from game/))
  assert.ok(p.marks.removed)
  assert.ok(credits.every(t => !t.counters.credit))
})

test('Virtual Tour must be trashed. Neutralize All Threats takes precedence when the Runner can pay', () => {
  for (const forced of [false, true]) {
    const g = board()
    install(g, 'salsette_slums')
    const imp = install(g, 'imp')
    if (forced) install(g, 'neutralize_all_threats')
    const p = install(g, 'mumbad_virtual_tour', 'new')
    exercise(g.access(p), d => {
      assert.ok(!d.options.some(o => o.accessSource === 'salsette_slums'))
      const useImp = d.options.findIndex(o => o.accessSource === 'imp')
      if (forced) assert.equal(useImp, -1)
      return useImp >= 0 ? useImp : pass(d)
    })
    assert.equal(p.zone, 'discard')
    assert.equal(g.runner.credits, forced ? 25 : 30)
    assert.equal(imp.counters.virus, forced ? 2 : 1)
  }
})

test('Oracle May reveals and trashes a wrong prediction without gaining credits', () => {
  const g = board()
  const oracle = install(g, 'oracle_may')
  const top = add(g, 'corroder', 'deck')
  use(g, oracle, d => pick(d, 'Event'))
  assert.equal(g.runner.credits, 30)
  assert.equal(top.zone, 'discard')
  assert.ok(g.project('corp').log.join(' ').includes(top.card.title))
  assert.ok(!registry[oracle.id].abilities!(g, oracle, 'runner', 'action').some(o => o.exec))
})

test('Net Mercur can draw a card instead of banking a credit, but only on the first stealth spend of the run', () => {
  const g = board('ele_smoke_scovak_cynosure_of_the_net')
  const b = install(g, 'corroder')
  const net = install(g, 'net_mercur')
  const top = add(g, 'sure_gamble', 'deck')
  run(g)
  g.runner.identity.counters.credit = 1
  exercise(g.fund('runner', 1, { purpose: 'stealth', target: b }), d => pick(d, 'Draw 1 card'))
  exercise(g.payments.settle(g), d => pick(d, 'Draw 1 card'))
  assert.ok(g.runner.hand.includes(top))
  assert.ok(!net.counters.credit)
  g.runner.identity.counters.credit = 1
  exercise(g.fund('runner', 1, { purpose: 'stealth', target: b }), d => pick(d, 'Draw 1 card'))
  exercise(g.payments.settle(g), pass)
  assert.equal(g.runner.hand.length, 1)
  assert.ok(!net.counters.credit)
})

test('A combined action menu distinguishes banking, taking, hosting, installing and gaining a click', () => {
  const g = fixture()
  const kati = install(g, 'kati_jones')
  const library = install(g, 'london_library')
  const temple = install(g, 'temple_of_the_liberated_mind')
  const workshop = install(g, 'personal_workshop')
  const university = install(g, 'chatterjee_university')
  kati.counters.credit = 3
  temple.counters.power = 1
  start(g)
  for (let i = 0; i < 3; i++) step(g, 'credit')
  const program = add(g, 'corroder')
  const other = add(g, 'gordian_blade')
  step(g, 'end-turn')
  while (g.project('corp').decision === 'corp') step(g, 'select')
  while (g.project('runner').phase !== 'action') step(g, 'continue')

  function act(source: typeof kati, mode: string) {
    const actions = g.project('runner').actions.filter(o => o.card === source.uid)
    const action = actions.find(o => o.abilityMode === mode)
    assert.ok(action, mode)
    assert.equal(new Set(actions.map(o => o.key)).size, actions.length)
    g.apply('runner', action.key)
  }
  const credits = g.runner.credits
  act(kati, 'take')
  assert.equal(g.runner.credits, credits + 3)
  act(temple, 'gain-click')
  assert.equal(g.runner.clicks, 4)
  act(workshop, 'host')
  step(g, 'select', program)
  act(workshop, 'remove-power')
  assert.equal(program.counters.power, 1)
  act(university, 'power')
  assert.equal(university.counters.power, 1)
  act(library, 'install-grip')
  if (g.project('runner').actions.some(a => a.kind === 'select' && a.card === other.uid)) step(g, 'select', other)
  assert.ok(g.hosted(library).includes(other))
  act(library, 'return')
  if (g.project('runner').actions.some(a => a.kind === 'select' && a.card === other.uid)) step(g, 'select', other)
  assert.ok(g.runner.hand.includes(other))
})

test('The Crew weakens Palisade for Baklan, whose derez pays out Keros', () => {
  const g = board()
  const crew = install(g, 'arruaceiras_crew')
  const baklan = install(g, 'baklan_bochkin')
  install(g, 'keros_mcintyre')
  const ice = live(g, 'palisade', 'rd')
  run(g).ice = ice
  baklan.counters.power = 1
  const weaken = registry[crew.id].abilities!(g, crew, 'runner', 'encounter-ice')
    .find(a => a.abilityMode === 'weaken')
  if (weaken?.exec) exercise(weaken.exec())
  assert.equal(g.strength(ice), 0)
  assert.equal(g.runner.tags, 1)
  const [derez] = registry[baklan.id].abilities!(g, baklan, 'runner', 'encounter-ice')
  if (derez?.exec) exercise(derez.exec())
  assert.equal(ice.rezzed, false)
  assert.equal(baklan.zone, 'discard')
  assert.equal(g.runner.tags, 2)
  assert.equal(g.runner.credits, 32)
})
