import assert from 'node:assert/strict'
import test from 'node:test'
import { add, agenda, exercise, fixture, install, live, pass, pick, run, scored, start, step } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

test('NEXT Level Clearance counts only selected rezzed NEXT ice and can advance a non-advanceable card', () => {
  const g = fixture()
  start(g)
  const a = live(g, 'next_bronze', 'rd')
  const b = live(g, 'next_silver', 'hq')
  const hidden = install(g, 'next_silver', 'rd')
  const other = live(g, 'enigma', 'archives')
  g.corp.credits = 6
  exercise(g.play(add(g, 'reboot_next_level_clearance')), pass)
  assert.ok(a.rezzed && b.rezzed && !other.counters.advancement)
  exercise(g.play(add(g, 'reboot_next_level_clearance')), d => {
    if (d.options.some(o => o.card === b.uid)) {
      assert.ok(!d.options.some(o => o.card === hidden.uid || o.card === other.uid))
    }
    return pick(d, a, b, other)
  })
  assert.equal(a.zone, 'discard')
  assert.equal(b.zone, 'discard')
  assert.equal(hidden.zone, 'installed')
  assert.equal(other.counters.advancement, 2)
})

test('Due Diligence checks both play restrictions and pays for Carrington Flare before removing it', () => {
  const g = fixture()
  start(g)
  const op = add(g, 'reboot_due_diligence')
  const flare = add(g, 'reboot_carrington_flare', 'deck')
  g.corp.credits = 8
  assert.equal(g.canPlay(op), false)
  assert.equal(g.canPlay(flare), false)
  g.runner.tags = 1
  g.flags.lastRuns = 1
  const grip = g.runner.hand.length
  exercise(g.play(add(g, 'reboot_due_diligence')), pass)
  assert.equal(g.corp.credits, 7)
  assert.equal(flare.zone, 'deck')
  g.corp.credits = 8
  exercise(g.play(op), d => pick(d, flare))
  assert.equal(g.corp.credits, 0)
  assert.equal(g.runner.hand.length, grip - 2)
  assert.equal(flare.marks.removed, 1)
})

test('Dark Pool can cross its strength and end-the-run thresholds by playing Natural Monopoly', () => {
  const g = fixture()
  start(g)
  const ice = live(g, 'reboot_dark_pool', 'rd')
  const op = add(g, 'reboot_natural_monopoly', 'deck')
  const r = run(g)
  r.ice = ice
  g.corp.credits = 14
  const [tutor, end] = g.subs(ice)
  assert.equal(g.strength(ice), 3)
  exercise(g.fireSub(ice, end))
  assert.ok(!r.ended)
  const deck = g.corp.deck.slice()
  exercise(g.fireSub(ice, tutor), pass)
  assert.deepEqual(g.corp.deck, deck)
  exercise(g.fireSub(ice, tutor), d => pick(d, 'Yes', 'Shuffle only'))
  assert.equal(op.zone, 'deck')
  assert.equal(g.corp.credits, 14)
  exercise(g.fireSub(ice, tutor), d => pick(d, op, 'Yes'))
  assert.equal(op.zone, 'discard')
  assert.equal(g.corp.credits, 20)
  assert.equal(g.strength(ice), 4)
  exercise(g.fireSub(ice, end))
  assert.ok(r.ended)
})

test('Microtransactions subtracts the grip after its payout and Retrospective counts each agenda title once', () => {
  const g = fixture()
  start(g)
  g.corp.credits = 10
  const grip = g.runner.hand.length
  exercise(g.play(add(g, 'reboot_microtransactions')))
  assert.equal(g.corp.credits, 17 - grip)
  scored(g, 'hostile_takeover')
  scored(g, 'hostile_takeover')
  scored(g, 'false_lead')
  exercise(g.play(add(g, 'reboot_retrospective')))
  assert.equal(g.corp.credits, 22 - grip)
})

test('Double Down ends the action phase and counts every advancement before the agenda left its server', () => {
  const g = fixture()
  start(g)
  const current = add(g, 'reboot_double_down')
  exercise(g.play(current))
  assert.ok(g.flags.terminal)
  assert.equal(current.zone, 'other')
  const t = agenda(g, 'false_lead')
  t.counters.advancement = 5
  g.runner.credits = 2
  const before = g.corp.credits
  exercise(g.score(t))
  assert.equal(current.zone, 'discard')
  assert.equal(g.runner.credits, 0)
  assert.equal(g.corp.credits, before + 5)
})

test('Rate Hike lets the Corp pay for a tutor or forces a loss when the bid exceeds Corp funds', () => {
  const g = fixture()
  start(g)
  const card = add(g, 'enigma', 'deck')
  g.corp.credits = 3
  g.runner.credits = 1
  exercise(g.play(add(g, 'reboot_rate_hike')), d => d.side === 'runner' ? 2 : pick(d, /Runner loses/))
  assert.equal(g.runner.credits, 0)
  assert.equal(g.corp.credits, 3)
  assert.equal(card.zone, 'deck')
  exercise(g.play(add(g, 'reboot_rate_hike')), d =>
    d.side === 'runner' ? 2 : pick(d, card, /Add a card to HQ/))
  assert.equal(g.corp.credits, 1)
  assert.equal(card.zone, 'hand')
  g.runner.credits = 4
  exercise(g.play(add(g, 'reboot_rate_hike')), d => d.side === 'runner' ? 3 : 0)
  assert.equal(g.corp.credits, 1)
  assert.equal(g.runner.credits, 1)
})

test('An empty Runner pool can still deny Rate Hike or set a price of zero for a free search', () => {
  let g = fixture()
  start(g)
  const op = add(g, 'reboot_rate_hike')
  const card = add(g, 'enigma', 'deck')
  step(g, 'credit')
  g.runner.credits = 0
  const budget = g.corp.credits
  step(g, 'play', op)
  const offers = g.project('runner').actions
  const deny = offers.find(a => a.amountOffer?.preferred)!
  assert.equal(deny.mode, budget + 1)
  assert.equal(offers[0].mode, 0)
  const restored = reopen(g)
  g.apply('runner', deny.key)
  assert.equal(g.runner.credits, 0)
  assert.equal(g.corp.credits, budget)
  assert.equal(op.zone, 'discard')
  assert.equal(card.zone, 'deck')

  g = restored
  g.apply('runner', offers[0].key)
  g.apply('corp', g.project('corp').actions.find(a => a.answer)!.key)
  g.apply('corp', g.project('corp').actions.find(a => a.card === card.uid)!.key)
  assert.equal(g.corp.credits, budget)
  assert.equal(g.corp.hand.at(-1)?.id, card.id)
})

test('Crunch Time can search Archives without shuffling R&D and excludes expensive ice', () => {
  const g = fixture()
  start(g)
  const ice = add(g, 'enigma', 'discard')
  const expensive = add(g, 'janus_1_0', 'discard')
  const before = g.corp.deck.slice()
  exercise(g.play(add(g, 'reboot_crunch_time')), d => {
    assert.ok(!d.options.some(o => o.card === expensive.uid))
    return pick(d, 'Archives', ice)
  })
  assert.equal(ice.zone, 'hand')
  assert.deepEqual(g.corp.deck, before)
  const wall = add(g, 'ice_wall', 'deck')
  exercise(g.play(add(g, 'reboot_crunch_time')), pass)
  assert.equal(g.corp.deck.length, before.length + 1)
  exercise(g.play(add(g, 'reboot_crunch_time')), d => pick(d, 'R&D', wall))
  assert.equal(wall.zone, 'hand')
})

test('Mise en Place resumes its second distinct mode after reordering R&D', () => {
  let g = fixture()
  start(g)
  const op = add(g, 'reboot_mise_en_place')
  const t = add(g, 'enigma', 'deck')
  add(g, 'next_silver', 'deck')
  step(g, 'credit')
  step(g, 'play', op)
  function choose(mode: string) {
    const a = g.project('corp').actions.find(o => o.mode === mode)
    assert.ok(a, mode)
    g.apply('corp', a.key)
  }
  choose('arrange')
  g = reopen(g)
  g.apply('corp', g.project('corp').actions.find(o => o.card === t.uid)!.key)
  g.apply('corp', g.project('corp').actions[0].key)
  assert.equal(g.corp.deck[0].id, t.id)
  assert.ok(!g.project('corp').actions.some(o => o.mode === 'arrange'))
  choose('draw')
  g = reopen(g)
  const drawn = g.corp.hand.find(p => p.id === t.id)
  assert.ok(drawn)
  g.apply('corp', g.project('corp').actions.find(a => a.card === drawn.uid)!.key)
  assert.ok(g.corp.deck.includes(drawn))
  assert.ok(g.corp.discard.some(p => p.id === op.id))
})

test('Mise en Place can reinstall expensive ice at a different server and pay a credit to purge', () => {
  const g = fixture()
  start(g)
  const ice = live(g, 'janus_1_0', 'rd')
  const virus = install(g, 'datasucker')
  virus.counters.virus = 3
  g.corp.credits = 1
  exercise(g.play(add(g, 'reboot_mise_en_place')), d => {
    const mode = d.options.findIndex(o => o.mode === 'reinstall' || o.mode === 'purge')
    return mode >= 0 ? mode : pick(d, ice, 'HQ')
  })
  assert.ok(ice.rezzed)
  assert.equal(ice.server, 'hq')
  assert.equal(g.corp.credits, 0)
  assert.equal(virus.counters.virus, 0)
})
