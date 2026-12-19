import { reopen } from './restore.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { registry } from '../../registry.ts'
import { installFee } from '../../engine/installPlan.ts'
import { link } from '../../engine/cards/shared/events.ts'
import { add, activate, exercise, fixture, identity, install, pass, pick, run, start, step, use } from '../rulings/corpRulingsHelpers.ts'
import type { Decision } from '../../engine/api.ts'

function runner() {
  const g = fixture()
  g.serial = 7
  g.active = 'runner'
  g.runner.credits = 30
  g.runner.clicks = 4
  g.corp.hand = []
  g.corp.deck = []
  for (let i = 0; i < 10; i++) add(g, 'hedge_fund', 'deck')
  return g
}
const approve = (d: Decision) => {
  const i = d.options.findIndex(o => o.answer === true)
  return i >= 0 ? i : pass(d)
}

test('Noise mills on installation while Grimoire supplies the counter that destroys a rezzed host', () => {
  const g = runner()
  identity(g, 'noise_hacker_extraordinaire')
  install(g, 'grimoire')
  const feeder = install(g, 'cyberfeeder')
  const ice = install(g, 'ice_wall', 'hq')
  const parasite = add(g, 'parasite')
  assert.equal(g.canInstall(parasite), false)
  activate(g, ice)
  const top = g.corp.deck[0]
  assert.equal(g.money('runner', 'install', parasite), g.runner.credits + 1)
  exercise(g.install(parasite), pass)
  assert.equal(feeder.counters.credit, 0)
  assert.equal(top.zone, 'discard')
  assert.equal(ice.zone, 'discard')
  assert.equal(parasite.zone, 'discard')
})

test('Djinn capacity, host removal, virus search and Déjà Vu recovery', () => {
  const g = runner()
  const djinn = install(g, 'djinn')
  const medium = add(g, 'medium', 'deck')
  use(g, djinn, d => pick(d, medium))
  assert.equal(medium.zone, 'hand')
  const ds = add(g, 'datasucker')
  const omni = add(g, 'magnum_opus')
  for (const t of [medium, ds, omni]) exercise(g.install(t), d => pick(d, djinn))
  assert.equal(medium.host, djinn)
  assert.equal(ds.host, djinn)
  assert.equal(omni.host, undefined)
  assert.equal(g.memory(), 3)
  exercise(g.trash(djinn))
  exercise(g.play(add(g, 'deja_vu')), d => pick(d, medium, ds))
  assert.equal(medium.zone, 'hand')
  assert.equal(ds.zone, 'hand')
  assert.equal(g.memory(), 2)
})

test('Kate and Modded stack discounts; attachment, console credit and turn-long ice type', () => {
  const g = runner()
  identity(g, 'kate_mac_mccaffrey_digital_tinker')
  const breaker = add(g, 'gordian_blade', 'deck')
  const touch = add(g, 'the_personal_touch')
  assert.equal(g.canInstall(touch), false)
  exercise(g.play(add(g, 'special_order')), d => pick(d, breaker))
  assert.equal(breaker.zone, 'hand')
  const before = g.runner.credits
  exercise(g.play(add(g, 'modded')), d => pick(d, breaker))
  assert.equal(g.runner.credits, before)
  assert.equal(installFee(g, touch), touch.card.cost)
  exercise(g.install(touch), pass)
  assert.equal(touch.host, breaker)
  assert.equal(g.strength(breaker), breaker.card.strength! + 1)
  install(g, 'the_toolbox')
  assert.equal(g.money('runner', 'ability', breaker), g.runner.credits + 2)
  const wall = install(g, 'ice_wall', 'hq')
  exercise(g.play(add(g, 'tinkering')), pass)
  activate(g, wall)
  assert.ok(g.subtype(wall, 'code gate'))
  g.serial++
  assert.equal(g.subtype(wall, 'code gate'), false)
})

test('Account Siphon drains only available credits, replaces HQ access, pays Gabriel and allows a Decoy', () => {
  const g = runner()
  identity(g, 'gabriel_santiago_consummate_professional')
  install(g, 'desperado')
  const decoy = install(g, 'decoy')
  g.corp.credits = 3
  exercise(g.play(add(g, 'account_siphon')), d => d.options[0].mode === 'breach' ? 1 : approve(d))
  assert.equal(g.runner.credits, 39)
  assert.equal(g.corp.credits, 0)
  assert.equal(g.runner.tags, 1)
  assert.equal(decoy.zone, 'discard')
  assert.equal(g.flags['breach:hq'], undefined)
})

test('Sneakdoor declares success on HQ so HQ virus and Gabriel pay, even behind HQ ice', () => {
  const g = runner()
  identity(g, 'gabriel_santiago_consummate_professional')
  activate(g, install(g, 'ice_wall', 'hq'))
  const sneak = install(g, 'sneakdoor_beta')
  const nerve = install(g, 'nerve_agent')
  install(g, 'hq_interface')
  use(g, sneak)
  assert.equal(g.flags['success:hq'], 1)
  assert.equal(g.flags['breach:hq'], 1)
  assert.equal(g.flags['success:archives'], undefined)
  assert.equal(nerve.counters.virus, 1)
  assert.equal(g.runner.credits, 32)
})

test('The Maker’s Eye combines with R&D Interface and Medium without spending virus counters', () => {
  const g = runner()
  const medium = install(g, 'medium')
  medium.counters.virus = 2
  install(g, 'r_d_interface')
  let count = 0
  exercise(g.play(add(g, 'the_makers_eye')), d => {
    if (d.focus === medium) return 2
    count = Math.max(count, g.run?.accessed ?? 0)
    return pass(d)
  })
  assert.equal(medium.counters.virus, 3)
  assert.equal(count, 6)
})

test('First net hit, recurring tag removal and trash prevention of meat damage', () => {
  const g = runner()
  install(g, 'net_shield')
  const crash = install(g, 'crash_space')
  g.runner.credits = 1
  const hand = g.runner.hand.length
  exercise(g.damage(2, 'net'), approve)
  assert.equal(g.runner.hand.length, hand - 1)
  g.gain('runner', 1)
  exercise(g.damage(1, 'net'), approve)
  assert.equal(g.runner.hand.length, hand - 2)
  assert.equal(g.money('runner', 'removeTag'), 3)
  exercise(g.fund('runner', 2, { reason: 'removeTag' }), pass)
  assert.equal(g.runner.credits, 1)
  exercise(g.damage(3, 'meat'), d => d.options.length - 1)
  assert.equal(crash.zone, 'discard')
  assert.equal(g.runner.hand.length, hand - 2)
})

test('Rabbit Hole and historical memory hardware support link-based income', () => {
  const g = runner()
  identity(g, 'chaos_theory_wunderkind')
  install(g, 'dyson_mem_chip')
  install(g, 'akamatsu_mem_chip')
  install(g, 'access_to_globalsec')
  const second = add(g, 'rabbit_hole', 'deck')
  exercise(g.install(add(g, 'rabbit_hole')), d =>
    d.options.some(o => o.card === second.uid) ? pick(d, second) : approve(d))
  assert.equal(link(g), 4)
  assert.equal(g.maxMemory(), 7)
  const underworld = install(g, 'underworld_contact')
  const before = g.runner.credits
  exercise(registry[underworld.id].on!.turnStart(g, underworld))
  assert.equal(g.runner.credits, before + 1)
})

test('Ice Carver applies only in encounters and Inside Job bypasses only the first wall', () => {
  const g = runner()
  install(g, 'ice_carver')
  const wall = install(g, 'ice_wall', 'hq')
  activate(g, wall)
  run(g).ice = wall
  assert.equal(g.strength(wall), 0)
  g.run = undefined
  assert.equal(g.strength(wall), 1)
  const hq = (d: Decision) => d.options.some(o => o.mode === 'hq')
    ? d.options.findIndex(o => o.mode === 'hq') : pass(d)
  exercise(g.play(add(g, 'inside_job')), hq)
  assert.equal(g.flags['success:hq'], 1)
  activate(g, install(g, 'ice_wall', 'hq'))
  exercise(g.play(add(g, 'inside_job')), hq)
  assert.equal(g.flags['success:hq'], 1)
})

test('Sacrificial Construct can protect two targets in a simultaneous trash, but cannot prevent Aesop’s cost', () => {
  const g = runner()
  const a = install(g, 'sacrificial_construct')
  const b = install(g, 'sacrificial_construct')
  const program = install(g, 'magnum_opus')
  const hardware = install(g, 'akamatsu_mem_chip')
  const resource = install(g, 'decoy')
  exercise(g.trashMany([program, hardware, resource], 'corp'), d => pick(d, program, hardware))
  assert.deepEqual([a.zone, b.zone, resource.zone], ['discard', 'discard', 'discard'])
  assert.deepEqual([program.zone, hardware.zone], ['installed', 'installed'])
  const third = install(g, a.id)
  const shop = install(g, 'aesops_pawnshop')
  const before = g.runner.credits
  exercise(registry[shop.id].on!.turnStart(g, shop), d => pick(d, program))
  assert.equal(program.zone, 'discard')
  assert.equal(third.zone, 'installed')
  assert.equal(g.runner.credits, before + 3)
})

test('Bank Job replaces a remote breach for the selected amount and trashes itself only when empty', () => {
  const g = runner()
  const bank = install(g, 'bank_job')
  const asset = install(g, 'pad_campaign', 'new')
  for (const amount of [3, 5]) exercise(g.makeRun(asset.server!), d =>
    d.options[0].mode === 'breach' ? d.options.findIndex(o => o.mode === amount) : pass(d))
  assert.equal(g.flags['breach:' + asset.server], undefined)
  assert.equal(g.runner.credits, 38)
  assert.equal(bank.zone, 'discard')
})

test('Stimhack funds run payments, expires its remainder and deals core damage. Demolition Run can trash operations', () => {
  const g = runner()
  const route = (d: Decision) => d.options.findIndex(o => o.mode === 'rd')
  const event = add(g, 'stimhack')
  const asset = add(g, 'pad_campaign', 'deck')
  exercise(g.play(event), d => {
    if (route(d) >= 0) return route(d)
    const trash = d.options.findIndex(o => o.access === 'trash')
    return trash < 0 ? pass(d) : trash
  })
  assert.equal(asset.zone, 'discard')
  assert.equal(g.runner.core, 1)
  assert.equal(g.runner.credits, 30)
  assert.equal(g.money('runner', 'trash'), 30)
  const top = g.corp.deck[0]
  exercise(g.play(add(g, 'demolition_run')), d => {
    if (route(d) >= 0) return route(d)
    const trash = d.options.findIndex(o => o.access === 'trash')
    return trash < 0 ? pass(d) : trash
  })
  assert.equal(top.zone, 'discard')
})

test('Exposure, forced rez and emergency shutdown keep an ice visible without permanently rezzing it', () => {
  const g = runner()
  const wall = install(g, 'ice_wall', 'hq')
  install(g, 'xanadu')
  const decoder = install(g, 'lemuria_codecracker')
  const shut = add(g, 'emergency_shutdown')
  assert.equal(g.canPlay(shut), false)
  g.flags['success:hq'] = 1
  use(g, decoder)
  assert.equal(wall.marks.runnerSeen, 1)
  const before = g.corp.credits
  exercise(g.play(add(g, 'forged_activation_orders')), approve)
  assert.equal(wall.rezzed, true)
  assert.equal(g.corp.credits, before - 2)
  exercise(g.play(shut))
  assert.equal(wall.rezzed, false)
  g.corp.credits = 0
  exercise(g.play(add(g, 'forged_activation_orders')))
  assert.equal(wall.zone, 'discard')
})

test('Data Dealer forfeits a stolen agenda without triggering the Corp’s forfeit reward', () => {
  const g = runner()
  const card = add(g, 'greenmail')
  g.addToScore(card, 'runner')
  const dealer = install(g, 'data_dealer')
  const corp = g.corp.credits
  use(g, dealer)
  assert.equal(g.runner.scored.length, 0)
  assert.equal(card.marks.removed, 1)
  assert.equal(g.runner.credits, 39)
  assert.equal(g.corp.credits, corp)
})

test('Historical income includes restricted recurring funds and finite cashouts', () => {
  const g = runner()
  install(g, 'inside_man')
  install(g, 'scrubber')
  const chip = add(g, 'akamatsu_mem_chip')
  assert.equal(g.money('runner', 'install', chip), 32)
  assert.equal(g.money('runner', 'trash'), 32)
  assert.equal(g.money('runner'), 30)
  exercise(g.play(add(g, 'easy_mark')))
  exercise(g.play(add(g, 'infiltration')))
  use(g, install(g, 'magnum_opus'))
  for (const [id, n] of [['armitage_codebusting', 6], ['liberated_account', 4]] as const) {
    const resource = install(g, id)
    g.runner.clicks = n
    for (let i = 0; i < n; i++) use(g, resource)
    assert.equal(resource.zone, 'discard')
  }
  assert.equal(g.runner.credits, 65)
})

test('Draw events, expanded grip and Wyldside use normal draw and click rules', () => {
  const g = runner()
  install(g, 'public_sympathy')
  const wyld = install(g, 'wyldside')
  const hand = g.runner.hand.length
  exercise(g.play(add(g, 'diesel')))
  exercise(g.play(add(g, 'quality_time')))
  const clicks = g.runner.clicks
  exercise(registry[wyld.id].on!.turnStart(g, wyld))
  assert.equal(g.runner.clicks, clicks - 1)
  assert.equal(g.runner.hand.length, hand + 10)
  assert.equal(g.handSize('runner'), 7)
})

test('A suspended trash interrupt survives restoration and permits both answers', () => {
  const g = fixture(true)
  g.active = 'runner'
  const protect = install(g, 'sacrificial_construct')
  const program = install(g, 'magnum_opus')
  activate(g, install(g, 'rototurret', 'hq'))
  start(g)
  const route = g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')
  assert.ok(route)
  g.apply('runner', route.key)
  for (let i = 0; g.decisionState().choice.choose !== 'prevent-rig-trash'; i++) {
    assert.ok(i < 30)
    const v = g.project(g.project('runner').decision)
    const next = v.actions.find(a => a.card === program.uid) ??
      v.actions.find(a => /^(Pass|Continue|Approach)/.test(a.label)) ?? v.actions[0]
    g.apply(v.side, next.key)
  }
  const restored = reopen(g)
  assert.deepEqual(restored.project('runner'), g.project('runner'))
  const choices = g.project('runner').actions
  g.apply('runner', choices.find(a => a.card === program.uid)!.key)
  restored.apply('runner', choices.find(a => a.mode === 'decline')!.key)
  assert.equal(protect.zone, 'discard')
  assert.equal(program.zone, 'installed')
  assert.ok(restored.runner.discard.some(p => p.uid === program.uid))
  assert.ok(restored.rig.some(p => p.uid === protect.uid))
})

test('Andromeda redraws nine and Whizzard refreshes only trash credits', () => {
  const g = fixture()
  identity(g, 'andromeda_dispossessed_ristie')
  step(g, 'keep')
  step(g, 'mulligan')
  assert.equal(g.runner.hand.length, 9)
  const h = runner()
  const id = identity(h, 'whizzard_master_gamer')
  const scent = install(h, 'pheromones')
  exercise(h.makeRun('hq'), pass)
  exercise(h.beginTurn('runner', h.runner), pass)
  assert.equal(id.counters.credit, 3)
  assert.equal(h.money('runner', 'trash'), h.runner.credits + 3)
  assert.equal(scent.counters.credit, 1)
  run(h).server = 'hq'
  assert.equal(h.money('runner'), h.runner.credits + 1)
})

test('Personal Workshop releases a hosted program without paying again; Dinosaurus waives its memory and Helpful AI adds turn strength', () => {
  const g = runner()
  const shop = install(g, 'personal_workshop')
  const dino = install(g, 'dinosaurus')
  const ai = install(g, 'the_helpful_ai')
  const breaker = add(g, 'corroder')
  use(g, shop, d => pick(d, breaker))
  assert.equal(breaker.host, shop)
  assert.equal(breaker.counters.power, 2)
  exercise(g.emit('turnStart'), pass)
  use(g, shop, d => pick(d, dino), 1)
  assert.equal(g.runner.credits, 29)
  assert.equal(breaker.host, dino)
  assert.equal(g.memory(), 0)
  use(g, ai)
  assert.equal(g.strength(breaker), breaker.card.strength! + 4)
  g.serial++
  assert.equal(g.strength(breaker), breaker.card.strength! + 2)
})

test('NRDB 569 · Test Run returns only the original install, while Retrieval Run recovers a program permanently', () => {
  for (const reinstall of [false, true]) {
    const g = runner()
    const program = add(g, 'magnum_opus', 'discard')
    exercise(g.play(add(g, 'test_run')), d => pick(d, program, 'Heap'))
    assert.equal(program.zone, 'installed')
    if (reinstall) {
      exercise(g.trash(program))
      exercise(g.play(add(g, 'retrieval_run')), d => d.options.some(o => o.card === program.uid) ? pick(d, program) : pass(d))
      assert.equal(g.flags['breach:archives'], undefined)
    }
    exercise(g.emit('turnEnd'), pass)
    assert.equal(program.zone, reinstall ? 'installed' : 'deck')
    if (!reinstall) assert.equal(g.runner.deck[0], program)
  }
})

test('Imp gains virus counters from Surge and spends only once even on multiaccess', () => {
  const g = runner()
  const event = add(g, 'surge')
  assert.equal(g.canPlay(event), false)
  const virus = install(g, 'imp')
  exercise(g.play(event))
  assert.equal(virus.counters.virus, 4)
  const top = g.corp.deck.slice(0, 3)
  exercise(g.play(add(g, 'the_makers_eye')), d => {
    const i = d.options.findIndex(o => o.access === 'trash')
    return i >= 0 ? i : pass(d)
  })
  assert.equal(virus.counters.virus, 3)
  assert.deepEqual(top.map(t => t.zone), ['discard', 'deck', 'deck'])
})

test('Delayed tag remains after Joshua leaves; networking and city hall handle tags, theft enables Kraken', () => {
  const g = runner()
  const josh = install(g, 'joshua_b')
  const hall = install(g, 'new_angeles_city_hall')
  exercise(g.emit('turnStart'), approve)
  exercise(g.trash(josh))
  exercise(g.emit('turnEnd'), pass)
  assert.equal(g.runner.tags, 1)
  const net = add(g, 'networking')
  exercise(g.play(net), approve)
  assert.equal(net.zone, 'hand')
  exercise(g.tag(2), d => d.options.length - 1)
  assert.equal(g.runner.tags, 0)
  const kraken = add(g, 'kraken')
  assert.equal(g.canPlay(kraken), false)
  const wall = install(g, 'ice_wall', 'rd')
  const agenda = add(g, 'greenmail', 'hand')
  exercise(g.makeRun('hq'), pass)
  assert.equal(agenda.zone, 'scored')
  assert.equal(hall.zone, 'discard')
  exercise(g.play(kraken), d => pick(d, 'R&D', wall))
  assert.equal(wall.zone, 'discard')
})

test('Recurring trace funds, trace interrupts and successful-trace damage during a run', () => {
  const g = runner()
  install(g, 'spinal_modem')
  install(g, 'compromised_employee')
  const disrupter = install(g, 'disrupter')
  const ice = install(g, 'hunter', 'hq')
  activate(g, ice)
  assert.equal(g.money('runner', 'trace'), 32)
  run(g).ice = ice
  exercise(g.fireSub(ice, g.subs(ice)[0]), approve)
  assert.equal(disrupter.zone, 'discard')
  assert.equal(g.runner.core, 0)
  exercise(g.fireSub(ice, g.subs(ice)[0]), pass)
  assert.equal(g.runner.core, 1)
})

test('Kati and All-nighter account for clicks; Mr. Li and Replicator move only matching cards', () => {
  const g = runner()
  const kati = install(g, 'kati_jones')
  use(g, kati)
  assert.equal(registry[kati.id].abilities!(g, kati, 'runner', 'action').length, 0)
  g.serial++
  use(g, kati, pass, 1)
  assert.equal(g.runner.credits, 33)
  use(g, install(g, 'all_nighter'))
  assert.equal(g.runner.clicks, 3)
  const li = install(g, 'mr_li')
  const [top, next] = g.runner.deck
  use(g, li, d => pick(d, next))
  assert.equal(top.zone, 'hand')
  assert.equal(g.runner.deck.at(-1), next)
  const copy = add(g, 'replicator', 'deck')
  exercise(g.install(add(g, 'replicator')), d => d.options.some(o => o.card === copy.uid) ? pick(d, copy) : approve(d))
  assert.equal(copy.zone, 'hand')
})

test('Vamp drains HQ, Data Leak mills and Notoriety converts after all three centrals', () => {
  const g = runner()
  const leak = add(g, 'data_leak_reversal')
  const notoriety = add(g, 'notoriety')
  assert.equal(g.canInstall(leak), false)
  g.corp.credits = 3
  exercise(g.play(add(g, 'vamp')), d => d.options[0].mode === 'breach' ? 5 : pass(d))
  assert.equal(g.corp.credits, 0)
  assert.equal(g.runner.tags, 1)
  exercise(g.install(leak))
  const top = g.corp.deck[0]
  use(g, leak)
  assert.equal(top.zone, 'discard')
  assert.equal(g.canPlay(notoriety), false)
  const thought = install(g, 'deep_thought')
  thought.counters.virus = 2
  install(g, 'doppelganger')
  exercise(g.makeRun('rd'), d => d.options.some(o => o.mode === 'archives') ?
    d.options.findIndex(o => o.mode === 'archives') : approve(d))
  assert.equal(thought.counters.virus, 3)
  exercise(g.emit('turnStart'), approve)
  exercise(g.play(notoriety))
  assert.equal(notoriety.zone, 'scored')
  g.check()
  assert.equal(g.runner.points, 1)
})

test('Exposure of multiple ice, Snitch jack out, and stacking additional rez cost', () => {
  const g = runner()
  const wall = install(g, 'ice_wall', 'hq')
  const other = install(g, 'ice_wall', 'rd')
  exercise(g.play(add(g, 'satellite_uplink')), d => pick(d, wall, other))
  assert.equal(wall.marks.runnerSeen, 1)
  assert.equal(other.marks.runnerSeen, 1)
  install(g, 'snitch')
  exercise(g.makeRun('hq'), approve)
  assert.equal(g.flags['success:hq'], undefined)
  for (let i = 0; i < 2; i++) use(g, install(g, 'cortez_chip'), d => pick(d, wall))
  g.corp.credits = 5
  exercise(g.rez(wall, 10))
  assert.equal(g.corp.credits, 1)
  assert.ok(wall.rezzed)
})

test('Feedback breaks the remaining subroutine, allowing Crescentus to derez; Indexing changes only the top five', () => {
  const g = runner()
  install(g, 'e3_feedback_implants')
  const crescentus = install(g, 'crescentus')
  const ice = install(g, 'rototurret', 'hq')
  activate(g, ice)
  install(g, 'mimic')
  exercise(g.makeRun('hq'), d => d.phase === 'encounter-ice' ? pick(d, /^Break 1/, crescentus) : approve(d))
  assert.equal(ice.rezzed, false)
  assert.equal(crescentus.zone, 'discard')
  assert.equal(g.runner.credits, 28)
  assert.equal(g.flags['success:hq'], 1)
  const top = g.corp.deck.slice(0, 6)
  exercise(g.play(add(g, 'indexing')), d => d.pickGroup ? d.options.length - 1 : approve(d))
  assert.equal(g.flags['breach:rd'], undefined)
  assert.deepEqual(g.corp.deck.slice(0, 6), [...top.slice(0, 5).reverse(), top[5]])
})

test('Infiltration exposes without rezzing or gaining credits and Nerve Agent adds an optional HQ access', () => {
  const g = runner()
  const wall = install(g, 'ice_wall', 'rd')
  const before = g.runner.credits
  exercise(g.play(add(g, 'infiltration')), d => pick(d, wall, 'Expose'))
  assert.equal(g.runner.credits, before)
  assert.ok(!wall.rezzed && !wall.faceup)
  const virus = install(g, 'nerve_agent')
  add(g, 'hedge_fund')
  add(g, 'hedge_fund')
  exercise(g.makeRun('hq'), pass)
  let accessed = 0
  exercise(g.makeRun('hq'), d => {
    if (d.focus === virus) return 1
    accessed = Math.max(accessed, g.run?.accessed ?? 0)
    return pass(d)
  })
  assert.equal(accessed, 2)
  assert.equal(virus.counters.virus, 2)
})

test('Plascrete spends some counters on one hit and exhausts the rest on a second hit', () => {
  const g = runner(), armor = install(g, 'plascrete_carapace')
  const hand = g.runner.hand.length
  exercise(g.damage(3, 'meat'), d => d.focus === armor && armor.counters.power === 4 ? 2 : 0)
  assert.equal(armor.counters.power, 2)
  assert.equal(g.runner.hand.length, hand - 1)
  exercise(g.damage(2, 'meat'), d => d.focus === armor ? 2 : 0)
  assert.equal(armor.zone, 'discard')
  assert.equal(g.runner.hand.length, hand - 1)
})
