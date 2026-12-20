import { reopen } from './restore.ts'
import { semanticIds } from '../../engine/choices.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { registry } from '../../registry.ts'
import { playableHand } from '../../engine/actions.ts'
import { installFee } from '../../engine/installPlan.ts'
import { unusedMemory } from '../../engine/memory.ts'
import { pointTotal } from '../../engine/playerStats.ts'
import { rezCost } from '../../engine/rez.ts'
import {
  add,
  activate,
  exercise,
  fixture,
  identity,
  install,
  run,
  pass,
  pick,
  use,
  start,
  step,
} from '../rulings/corpRulingsHelpers.ts'

test('Molotov taxes the rez, then flips on the host until it leaves play', () => {
  const g = fixture(),
    wall = install(g, 'ice_wall', 'rd'),
    p = install(g, 'reboot_molotov')
  assert.equal(rezCost(g, wall), 3)
  activate(g, wall)
  assert.equal(p.id, 'reboot_blaze')
  assert.equal(p.host, wall)
  assert.equal(g.strength(wall), 0)
  assert.equal(g.memory(), 0)
  const breaker = install(g, 'corroder')
  const r = run(g)
  r.ice = wall
  assert.ok(g.sources('runner', 'ability', breaker).includes(p))
  exercise(g.trash(wall))
  assert.equal(p.zone, 'discard')
  assert.equal(p.id, 'reboot_molotov')
})

test('Negative Space accommodates ordinary programs and delays the Processor flip until memory is full', () => {
  const g = fixture(),
    p = install(g, 'reboot_subsidized_processor')
  install(g, 'reboot_negative_space')
  assert.equal(installFee(g, add(g, 'corroder')), 1)
  for (let n = 0; n < 4; n++) install(g, 'corroder')
  assert.equal(g.memory(), 4)
  assert.equal(unusedMemory(g), 2)
  assert.equal(p.id, 'reboot_subsidized_processor')
  install(g, 'reboot_hype')
  install(g, 'reboot_hype')
  assert.equal(p.id, 'reboot_borrowed_storage')
  assert.equal(g.maxMemory(), 7)
  assert.equal(installFee(g, add(g, 'corroder')), 2)
})

test('Sonia can install Shaper programs from the heap and charges her additional cost after discounts', () => {
  const g = fixture(),
    id = identity(g, 'reboot_sonia_nahar_steadfast_salvager')
  install(g, 'reboot_chronicle')
  const p = add(g, 'reboot_hype', 'discard'),
    other = add(g, 'corroder', 'discard')
  assert.ok(playableHand(g, 'runner').includes(p))
  assert.ok(!playableHand(g, 'runner').includes(other))
  const n = g.runner.credits
  exercise(g.install(p), pass)
  assert.equal(g.runner.credits, n - 1)
  assert.equal(p.id, 'reboot_hope')
  assert.equal(id.counters.power, 1)
  const r = run(g)
  r.flags['breaching:rd'] = 1
  assert.equal(g.mod('access'), 1)
  exercise(g.emit('steal'))
  assert.equal(p.id, 'reboot_hype')
  assert.equal(p.zone, 'discard')
  assert.equal(installFee(g, p, 10), 0) // Chronicle reduces the total, including the extra cost.
  const chronicle = g.rig.find(t => t.id === 'reboot_chronicle')!
  exercise(g.trash(chronicle))
  assert.equal(installFee(g, p, 10), 1)
  exercise(g.play(add(g, 'modded')), d => pick(d, p))
  assert.equal(p.id, 'reboot_hope')
  assert.equal(id.counters.power, 2)
})

test('The Horde and Termite require trashing even an agenda on the marked access', () => {
  for (const termite of [true, false]) {
    const g = fixture()
    start(g)
    const id = identity(g, 'reboot_the_horde_defiant_disenfrancistos')
    if (termite) install(g, 'reboot_termite')
    else id.counters.power = 4
    const t = add(g, 'offworld_office', 'deck')
    exercise(g.makeRun('rd'), pass)
    assert.equal(t.zone, 'discard')
    assert.equal(id.counters.power, termite ? 1 : 5)
    assert.equal(g.runner.scored.length, 0)
  }
})

test('Human Rights Riot counts the first central access trash and Glee counts every Corp trash during that run', () => {
  const g = fixture()
  start(g)
  install(g, 'reboot_human_rights_riot')
  install(g, 'reboot_glee')
  install(g, 'reboot_termite')
  const n = g.runner.credits
  add(g, 'ice_wall', 'deck')
  add(g, 'ice_wall', 'deck')
  const chosen = g.corp.hand.at(-1)!
  exercise(g.makeRun('rd'), d => d.options.some(o => o.card === chosen.uid) ? pick(d, chosen) : pass(d))
  assert.equal(chosen.zone, 'discard')
  assert.equal(g.runner.credits, n + 3)
  exercise(g.makeRun('rd'), pass)
  assert.equal(g.runner.credits, n + 4)
})

test('Refragmenter waits until run end to bottom the card even after spending its last counter', () => {
  const g = fixture()
  start(g)
  const p = install(g, 'reboot_refragmenter'),
    t = add(g, 'ice_wall', 'deck')
  p.counters.power = 1
  const n = g.runner.hand.length
  exercise(g.makeRun('rd'), pass)
  assert.equal(p.counters.power, 1)
  assert.equal(g.corp.deck[0], t)
  assert.equal(g.runner.hand.length, n)
  exercise(g.makeRun('rd'), d => (d.focus === p ? pick(d, 'Yes') : pass(d)))
  assert.equal(g.corp.deck.at(-1), t)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.hand.length, n + 2)
})

test('Repeated Refragmenter accesses can settle in reverse order using distinct choices', () => {
  const g = fixture()
  start(g)
  install(g, 'r_d_interface')
  const p = install(g, 'reboot_refragmenter')
  const second = add(g, 'ice_wall', 'deck'), first = add(g, 'hedge_fund', 'deck')
  let ordered = false
  exercise(g.makeRun('rd'), d => {
    if (d.focus === p) return pick(d, 'Yes')
    const copies = d.options.filter(o => o.trigger === 'runEnd' && o.card === p.uid)
    if (copies.length !== 2) return pass(d)
    const ids = semanticIds(d)
    assert.deepEqual(semanticIds({ ...d, options: d.options.toReversed() }), ids.toReversed())
    ordered = true
    return d.options.indexOf(copies[1])
  })
  assert.ok(ordered)
  assert.deepEqual(g.corp.deck.slice(-2), [second, first])
})

test('P4inappl3 trashes the cheap ice on a central run and jacks out after core damage', () => {
  const g = fixture()
  start(g)
  const t = install(g, 'ice_wall', 'rd'),
    p = install(g, 'reboot_p4inappl3')
  const r = run(g)
  activate(g, t)
  assert.equal(p.zone, 'discard')
  assert.equal(t.zone, 'discard')
  assert.equal(g.runner.core, 1)
  assert.equal(r.ended, true)
})

test('Stim Graft expires its credits, deals core damage and removes one power counter', () => {
  const g = fixture()
  start(g)
  const p = install(g, 'reboot_stim_graft')
  g.runner.clicks = 4
  use(g, p, d => pick(d, /Archives/, /Pass priority|Continue/))
  assert.equal(g.flags['success:archives'], 1)
  assert.equal(g.runner.core, 1)
  assert.equal(p.counters.power, 5)
  assert.equal(p.counters.credit, 0)
})

for (const server of ['hq', 'rd', 'archives']) test('Calling Card runs ' + server + ' after it trashes itself', () => {
  const g = fixture()
  start(g)
  const p = add(g, 'reboot_calling_card')
  exercise(g.install(p, undefined, Infinity), d =>
    d.options.findIndex(o => o.pickPurpose === 'targetServer' && o.mode === server))
  const n = g.runner.credits
  for (let i = 0; i < 3; i++) exercise(registry[p.id].on!.turnStart(g, p), pass)
  assert.equal(g.flags['success:' + server], 1)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.credits, n + 6)
})

test('Synaptic Remodulator counts clicks paid and clicks lost during the run, not the cost of starting it', () => {
  const g = fixture()
  start(g)
  const p = install(g, 'reboot_synaptic_remodulator')
  g.runner.clicks = 5
  g.spendClicks('runner', 1, p)
  const r = run(g)
  g.spendClicks('runner', 1, p)
  g.changeClicks('runner', -2)
  r.successful = true
  const n = g.runner.credits
  exercise(g.emit('runEnd'))
  assert.equal(g.runner.credits, n + 3)
})

test('Lab Rat and Trojan Stable deplete differently, including a purge of hosted viruses', () => {
  const g = fixture(),
    lab = install(g, 'reboot_lab_rat'),
    trojan = install(g, 'reboot_trojan_stable')
  g.active = 'runner'
  const n = g.runner.credits
  assert.equal(g.handSize('runner'), 0)
  exercise(g.emit('turnStart'))
  assert.equal(g.runner.credits, n + 5)
  trojan.counters.virus = 0
  for (let i = 0; i < 4; i++) exercise(g.emit('turnStart'))
  assert.equal(g.runner.credits, n + 13)
  assert.equal(lab.zone, 'discard')
  assert.equal(trojan.zone, 'installed')
  assert.equal(g.handSize('runner'), 5)
})

test('The Horde counts HQ and R&D together and repeats a chosen effect on the sixth counter', () => {
  for (const effect of [1, 2, 3, 4, 5]) {
    const g = fixture()
    start(g)
    const p = identity(g, 'reboot_the_horde_defiant_disenfrancistos')
    p.counters.power = 5
    const top = add(g, 'ice_wall', 'deck')
    const { credits, clicks, hand: { length } } = g.runner
    const corp = g.corp.credits
    exercise(g.makeRun('rd'), d => d.focus === p ? effect - 1 : pass(d))
    assert.equal(g.runner.credits, credits + (effect === 1 ? 2 : 0))
    assert.equal(g.runner.hand.length, length + (effect === 2 ? 1 : effect === 3 ? -1 : 0))
    assert.equal(g.runner.clicks, clicks + (effect === 3 ? 1 : 0))
    assert.equal(g.corp.credits, corp - (effect === 4 ? 1 : 0))
    assert.equal(top.zone, effect === 5 ? 'discard' : 'deck')
    assert.equal(p.counters.power, 0)
    exercise(g.makeRun('hq'), pass)
    assert.equal(p.counters.power, 0)
  }
})

test('Neutralizing Agent names a design and converts three access trashes into a point', () => {
  const g = fixture()
  start(g)
  const p = add(g, 'reboot_neutralizing_agent')
  exercise(g.install(p, undefined, Infinity), d =>
    Math.max(
      0,
      d.options.findIndex(o => o.id === 'diviner'),
    ),
  )
  install(g, 'reboot_snikr')
  for (let i = 0; i < 3; i++) {
    const t = add(g, 'diviner', 'deck')
    exercise(g.makeRun('rd'), d =>
      d.options.some(o => o.accessSource === p.id) ? d.options.findIndex(o => o.accessSource === p.id) : pass(d),
    )
    assert.equal(t.zone, 'discard')
  }
  g.runner.clicks = 1
  use(g, p)
  assert.equal(p.zone, 'scored')
  assert.equal(pointTotal(g, g.runner), 1)
  g.active = 'runner'
  const hand = g.runner.hand.length
  exercise(g.emit('turnEnd'))
  assert.equal(g.runner.hand.length, hand + 1)
})

test('Bagbiter blocks connections, adds access, and loses pool credits without draining Elysium', () => {
  const g = fixture()
  start(g)
  identity(g, 'reboot_dionysus_bagbiter_luxe_larcenist')
  assert.ok(!g.canInstall(add(g, 'kati_jones'), Infinity))
  g.addToScore(add(g, 'offworld_office'), 'runner')
  const p = install(g, 'reboot_elysium')
  assert.equal(p.counters.credit, 1)
  assert.equal(g.maxMemory(), 6)
  const t = add(g, 'offworld_office', 'deck')
  add(g, 'ice_wall', 'deck')
  exercise(g.makeRun('rd'), pass)
  assert.equal(t.zone, 'scored')
  assert.equal(g.runner.credits, 0)
  assert.equal(p.counters.credit, 1)
})

test('Furnace spends an installed card on extra access and Hype pays on the resulting steal', () => {
  const g = fixture()
  start(g)
  const p = install(g, 'reboot_furnace'),
    hype = install(g, 'reboot_hype'),
    q = install(g, 'corroder')
  add(g, 'offworld_office', 'deck')
  add(g, 'ice_wall', 'deck')
  const n = g.runner.credits,
    hand = g.runner.hand.length
  exercise(g.makeRun('rd'), pass)
  assert.equal(q.zone, 'installed')
  assert.equal(g.runner.scored.length, 0)
  exercise(g.makeRun('rd'), d => (d.focus === p ? pick(d, q) : pass(d)))
  assert.equal(q.zone, 'discard')
  assert.equal(hype.zone, 'discard')
  assert.equal(g.runner.credits, n + 5)
  assert.equal(g.runner.hand.length, hand + 3)
})

test('Cartographer trades income for draws as power counters decline, with a three-click minimum', () => {
  const g = fixture()
  start(g)
  const p = install(g, 'reboot_cartographer')
  const n = g.runner.credits,
    hand = g.runner.hand.length
  for (let i = 0; i < 4; i++) {
    g.runner.clicks = 2
    assert.equal(registry[p.id].abilities!(g, p, 'runner', 'action').length, 0)
    g.runner.clicks = 3
    use(g, p)
    assert.equal(g.runner.clicks, 0)
  }
  assert.equal(g.runner.credits, n + 14)
  assert.equal(g.runner.hand.length, hand + 10)
  assert.equal(p.zone, 'discard')
})

test('Karim exchanges a program for a draw and a credit, and ZDNet restricts withdrawals', () => {
  const g = fixture()
  start(g)
  g.active = 'runner'
  const karim = install(g, 'reboot_karim_hamdan'),
    zd = install(g, 'reboot_zdnet_access')
  const t = add(g, 'corroder')
  const n = g.runner.credits,
    hand = g.runner.hand.length
  exercise(g.emit('turnStart'), pass)
  assert.equal(t.zone, 'hand')
  assert.equal(g.runner.credits, n)
  exercise(g.emit('turnStart'), d => (d.focus === karim ? pick(d, t) : pass(d)))
  assert.equal(t.zone, 'discard')
  assert.equal(g.runner.hand.length, hand)
  assert.equal(g.runner.credits, n + 1)
  g.runner.clicks = 4
  assert.equal(registry[zd.id].abilities!(g, zd, 'runner', 'action').length, 0)
  g.flags['success:archives'] = 1
  use(g, zd)
  assert.equal(g.runner.credits, n + 4)
  assert.equal(zd.counters.credit, 12)
  assert.equal(registry[zd.id].abilities!(g, zd, 'runner', 'action').length, 0)
})

test('The Horde trashes the next accessed ambush before its intrinsic ability on a Runner turn', () => {
  const g = fixture()
  g.active = 'runner'
  start(g)
  const p = identity(g, 'reboot_the_horde_defiant_disenfrancistos')
  p.counters.power = 4
  const t = add(g, 'shock', 'deck')
  const hand = g.runner.hand.length
  exercise(g.makeRun('rd'), pass)
  assert.equal(t.zone, 'discard')
  assert.equal(g.runner.hand.length, hand)
})

test('Bad Times can use restricted MU and transfers the penalty if its source leaves', () => {
  const g = fixture(),
    p = install(g, 'reboot_negative_space')
  g.runner.tags = 1
  exercise(g.play(add(g, 'bad_times')), d => pick(d, /Negative Space.*2/))
  assert.equal(g.flags.utilityMemoryPenalty, 2)
  assert.equal(g.maxMemory(), 4)
  exercise(g.trash(p))
  assert.equal(g.maxMemory(), 2)
})

test('GyroDrive discounts the first-click run and keeps that price when the access reopens', () => {
  let g = fixture()
  g.active = 'runner'
  start(g)
  install(g, 'reboot_gyrodrive_soles')
  add(g, 'pad_campaign', 'deck')
  const n = g.runner.credits
  g.apply('runner', g.project('runner').actions.find(o => o.kind === 'run' && o.server === 'rd')!.key)
  for (let i = 0; i < 12 && g.run; i++) {
    const seat = g.actingSeat,
      actions = g.project(seat).actions
    const use = actions.find(o => o.access === 'trash') ?? actions.find(o => o.kind === 'continue') ?? actions[0]
    g.apply(seat, use.key)
    g = reopen(g)
  }
  assert.equal(g.runner.credits, n - 2)
  assert.equal(g.corp.discard.at(-1)?.id, 'pad_campaign')
  run(g)
  assert.equal(g.mod('trashCost'), 0)
})

test('Tithonium prevents Molotov from hosting even as it flips', () => {
  const g = fixture(), wall = install(g, 'tithonium', 'rd'), p = install(g, 'reboot_molotov')
  activate(g, wall)
  assert.equal(p.id, 'reboot_blaze')
  assert.ok(!p.host)
  assert.equal(g.strength(wall), wall.card.strength)
})

test('Neutralizing Agent counts a trash even if the Corp shuffles the card into R&D after reopening', () => {
  let g = fixture()
  g.active = 'runner'
  start(g)
  const t = install(g, 'marilyn_campaign', 'new')
  activate(g, t)
  const p = add(g, 'reboot_neutralizing_agent')
  exercise(g.install(p, undefined, Infinity), d => d.options.findIndex(o => o.id === t.id))
  step(g, 'credit')
  g.apply('runner', g.project('runner').actions.find(o => o.kind === 'run' && o.server === t.server)!.key)
  g.apply('runner', g.project('runner').actions.find(o => o.kind === 'continue')!.key)
  g.apply('runner', g.project('runner').actions.find(o => o.accessSource === p.id)!.key)
  g = reopen(g)
  g.apply('corp', g.project('corp').actions.find(o => o.label === 'Yes')!.key)
  assert.ok(g.corp.deck.some(q => q.id === t.id))
  assert.equal(g.rig.find(q => q.uid === p.uid)!.counters.power, 1)
})
