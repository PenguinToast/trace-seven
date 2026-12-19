import assert from 'node:assert/strict'
import test from 'node:test'
import {
  add,
  exercise,
  fixture,
  identity,
  install,
  live,
  pass,
  pick,
  run,
  scored,
  start,
  step,
  use,
} from '../rulings/corpRulingsHelpers.ts'
import { type Piece } from '../../engine/api.ts'
import { def } from '../../engine/pieces.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'

function finish(g: ReturnType<typeof fixture>, ...picks: (Piece | string)[]) {
  for (let i = 0; i < 20; i++) {
    const v = g.project(g.project('corp').decision)
    if (v.phase === 'action' || v.actions.length === 0) break
    const choice = picks
      .map(q => v.actions.find(a => (typeof q === 'string' ? a.server === q || a.label === q : a.card === q.uid)))
      .find(Boolean)
    g.apply(v.side, (choice ?? v.actions[0]).key)
  }
}
test('Quarantine forfeits an agenda, Jemison advances one target, then the Corp rezzes discounted ice', () => {
  const g = fixture()
  identity(g, 'jemison_astronautics_sacrifice_audacity_success')
  const x = live(g, 'quarantine_system'),
    a = install(g, 'ice_wall', 'rd'),
    b = install(g, 'eli_1_0', 'hq')
  const agenda = scored(g, 'hostile_takeover')
  scored(g, 'project_atlas')
  start(g)
  const credits = g.corp.credits
  step(g, 'ability', x)
  finish(g, agenda, a, b)
  assert.equal(a.counters.advancement, 2)
  assert.equal(b.rezzed, true)
  assert.equal(g.corp.credits, credits - 1)
})
test('Oberth adds a counter to the first advance, Success advances repeatedly and Sacrifice converts publicity', () => {
  const g = fixture()
  g.corp.clicks = 3
  g.corp.credits = 20
  const first = scored(g, 'hostile_takeover')
  scored(g, 'project_atlas')
  scored(g, 'hostile_takeover')
  const up = install(g, 'oberth_protocol', 'rd'),
    a = install(g, 'ice_wall', 'rd')
  install(g, 'ice_wall', 'hq')
  exercise(g.rez(up), d => pick(d, first))
  const h = g.corp.scored.find(q => q.id === 'hostile_takeover')!
  exercise(g.play(add(g, 'success')), d => pick(d, h, a))
  assert.equal(a.counters.advancement, 3)
  const atlas = g.corp.scored[0]
  scored(g, 'hostile_takeover')
  g.corp.badPub = 3
  const credits = g.corp.credits,
    p = add(g, 'sacrifice')
  exercise(g.play(p), d => pick(d, atlas))
  assert.equal(g.corp.badPub, 1)
  assert.equal(g.corp.credits, credits + 2 - (p.card.cost ?? 0))
})
test('Shipment and Audacity place counters; Couriers consolidates and Mass Commercialization counts advanced cards', () => {
  const g = fixture(),
    a = install(g, 'ice_wall', 'rd'),
    b = install(g, 'hostile_takeover', 'new')
  g.corp.credits = 30
  g.corp.clicks = 3
  g.turn = 2
  exercise(g.play(add(g, 'shipment_from_tennin')), d => pick(d, a))
  exercise(g.play(add(g, 'audacity')), d => pick(d, b))
  assert.equal(g.corp.hand.length, 0)
  assert.equal(a.counters.advancement, 2)
  assert.equal(b.counters.advancement, 2)
  const op = add(g, 'mass_commercialization'),
    before = g.corp.credits
  exercise(g.play(op))
  assert.equal(g.corp.credits, before + 4 - (op.card.cost ?? 0))
  exercise(g.play(add(g, 'red_planet_couriers')), d => pick(d, b))
  assert.equal(b.counters.advancement, 4)
})
test('Replanting installs twice for free and Construction advances a new remote ice', () => {
  const g = fixture()
  const a = live(g, 'pad_campaign'),
    b = add(g, 'ice_wall')
  install(g, 'pad_campaign', 'new')
  const op = add(g, 'replanting')
  start(g)
  step(g, 'play', op)
  finish(g, a, b, 'new')
  assert.equal(a.zone, 'installed')
  assert.equal(b.zone, 'installed')
  const t = add(g, 'eli_1_0')
  add(g, 'ice_wall')
  g.corp.clicks = 3
  exercise(g.play(add(g, 'priority_construction')), d => pick(d, t, /New/))
  assert.equal(t.counters.advancement, 3)
})
test('Open Forum after mandatory draw and Bamboo Dome reorder the deck', () => {
  const g = fixture(),
    b = live(g, 'bamboo_dome', 'rd')
  live(g, 'open_forum')
  const a = g.corp.hand[0],
    top = g.corp.deck[0]
  exercise(g.emit('afterMandatoryDraw'), d => pick(d, a))
  assert.equal(g.corp.deck[0], a)
  assert.equal(top.zone, 'hand')
  const second = g.corp.deck[1],
    third = g.corp.deck[2]
  g.corp.clicks = 3
  use(g, b, d => pick(d, second, third))
  assert.equal(second.zone, 'hand')
  assert.equal(g.corp.deck[0], third)
})
test('Defense Construct lifts only facedown cards and Whampoa puts a discarded card on the bottom', () => {
  const g = fixture(),
    x = live(g, 'defense_construct', 'archives'),
    w = live(g, 'whampoa_reclamation')
  const a = add(g, 'ice_wall', 'discard'),
    b = add(g, 'ice_wall', 'discard')
  a.faceup = b.faceup = false
  x.counters.advancement = 1
  run(g).server = 'archives'
  use(g, x, d => pick(d, a))
  assert.equal(a.zone, 'hand')
  assert.equal(b.zone, 'discard')
  use(g, w, d => pick(d, a))
  assert.equal(g.corp.deck.at(-1), a)
})
test('Rover, Phillips, Synth DNA and Fractal trigger at the right break and pass windows', () => {
  const g = fixture(),
    a = live(g, 'neural_katana', 'rd')
  live(g, 'ice_wall', 'hq')
  live(g, 'synth_dna_modification')
  live(g, 'henry_phillips', 'rd')
  live(g, 'fractal_threat_matrix', 'rd')
  const p = add(g, 'rover_algorithm')
  exercise(g.play(p), d => pick(d, a))
  g.runner.tags = 1
  const r = run(g)
  r.ice = a
  r.subs = g.subs(a).map(s => new EncounterRow(s))
  const before = g.runner.deck.length,
    h = g.runner.hand.length,
    c = g.corp.credits
  exercise(g.breakSubs(a, 1, true))
  assert.equal(g.runner.deck.length, before - 2)
  assert.equal(g.runner.hand.length, h - 1)
  assert.equal(g.corp.credits, c + 2)
  exercise(g.emit('passIce', a))
  assert.equal(g.mod('strength', a), 1)
})
test('Jam prevents both installs and Helheim only strengthens protecting ice until the run ends', () => {
  const g = fixture(),
    x = live(g, 'signal_jamming', 'rd'),
    h = live(g, 'helheim_servers', 'rd')
  const a = live(g, 'ice_wall', 'rd'),
    b = add(g, 'pad_campaign'),
    r = add(g, 'daily_casts')
  const strength = g.strength(a)
  run(g)
  use(g, h)
  assert.equal(g.strength(a), strength + 2)
  use(g, x)
  assert.notEqual(g.canInstall(b), true)
  assert.equal(g.canInstall(r), false)
  g.run = undefined
  assert.equal(g.strength(a), strength)
})
test('AgInfusion spends ice once to redirect; Khondi can fund defending ice and Traffic rewards rez', () => {
  const g = fixture(),
    p = identity(g, 'aginfusion_new_miracles_for_a_new_world')
  install(g, 'pad_campaign', 'new')
  const a = install(g, 'ice_wall', 'rd'),
    b = install(g, 'ice_wall', 'hq')
  const k = live(g, 'khondi_plaza', 'hq')
  live(g, 'traffic_analyzer', 'hq')
  const r = run(g)
  r.ice = a
  r.phase = 'approach-ice'
  use(g, p, d => pick(d, 'HQ'))
  assert.equal(a.zone, 'discard')
  assert.equal(r.server, 'hq')
  g.corp.credits = 0
  exercise(g.rez(b))
  assert.equal(k.counters.credit, 0)
  assert.equal(g.corp.credits, 1)
})
test('Ben persists after access trash and requires two net damage to steal', () => {
  const g = fixture(),
    p = live(g, 'ben_musashi', 'rd')
  run(g)
  exercise(g.access(p), d => pick(d, /Trash/))
  const agenda = add(g, 'hostile_takeover', 'deck'),
    before = g.runner.hand.length
  exercise(g.access(agenda), d => pick(d, /Steal/))
  assert.equal(agenda.zone, 'scored')
  assert.equal(g.runner.hand.length, before - 2)
})
test('MCA Informant gives an additional tag until the Runner pays to trash its host', () => {
  const g = fixture(),
    a = install(g, 'personal_workshop'),
    b = install(g, 'kati_jones')
  install(g, 'professional_contacts')
  const p = add(g, 'mca_informant')
  exercise(g.play(p), d => pick(d, b))
  assert.equal(g.mod('additionalTags'), 1)
  g.active = 'runner'
  g.runner.clicks = 3
  const action = def(p).abilities!(g, p, 'runner', 'action')[0]
  exercise(action.exec!())
  assert.equal(b.zone, 'discard')
  assert.equal(a.zone, 'installed')
  assert.equal(g.mod('additionalTags'), 0)
})
test('NRDB 266 · Austerity and Load Testing drain clicks, shortages can be refused and Clyde takes the stack top', () => {
  const g = fixture(),
    a = live(g, 'mca_austerity_policy')
  live(g, 'clyde_van_rite')
  g.corp.clicks = 3
  g.corp.credits = 30
  a.counters.power = 2
  use(g, a)
  exercise(g.play(add(g, 'load_testing')))
  assert.equal(g.runner.identity.marks.lostClicks, 2)
  assert.equal(a.counters.power, 3)
  const beforeCash = g.corp.clicks
  use(g, a)
  assert.equal(g.corp.clicks, beforeCash + 3)
  const before = g.corp.clicks
  exercise(g.play(add(g, 'o_shortage')), pass)
  assert.equal(g.corp.clicks, before + 2)
  const top = g.runner.deck[0]
  exercise(g.emit('turnStart'), pass)
  assert.equal(top.zone, 'discard')
})
test('NRDB 258 · Warroid triggers on its own removal and Reporting pays each side for remaining and surrendered cards', () => {
  const g = fixture()
  const a = live(g, 'warroid_tracker', 'hq')
  const access = install(g, 'access_to_globalsec'), casts = install(g, 'daily_casts')
  const connection = install(g, 'kati_jones'), hardware = install(g, 'clone_chip')
  exercise(g.trashMany([a], 'runner'), d => pick(d, casts, hardware))
  assert.deepEqual(new Set(g.rig), new Set([access, connection]))
  assert.ok(g.runner.discard.includes(casts) && g.runner.discard.includes(hardware))
  const q = g.rig[0],
    start = g.runner.credits,
    corp = g.corp.credits
  const report = add(g, 'biased_reporting')
  exercise(g.play(report), d => pick(d, q, /Done|Decline|Stop/))
  assert.equal(g.runner.credits, start + 1)
  assert.equal(g.corp.credits, corp - report.card.cost! + 2)
  assert.equal(g.rig.length, 1)
})
test('Restore rezzes a card from Archives and removes duplicate copies', () => {
  const g = fixture(),
    a = add(g, 'pad_campaign', 'discard'),
    b = add(g, 'pad_campaign', 'discard')
  const op = add(g, 'restore')
  start(g)
  g.corp.credits = 12
  step(g, 'play', op)
  finish(g, a, 'new')
  assert.equal(a.rezzed, true)
  assert.ok(b.marks.removed)
})
test('Work Crew installs in the window after an operation and Transparency rewards advancing its host', () => {
  const g = fixture(),
    p = live(g, 'bioroid_work_crew'),
    a = install(g, 'hostile_takeover', 'new')
  install(g, 'hostile_takeover', 'new')
  const x = add(g, 'ice_wall')
  exercise(g.play(add(g, 'transparency_initiative')), d => pick(d, a))
  use(g, p, d => pick(d, x, /R&D/))
  assert.equal(x.zone, 'installed')
  assert.equal(g.subtype(a, 'public'), true)
  const n = g.corp.credits
  exercise(g.emit('advance', a))
  assert.equal(g.corp.credits, n + 1)
})
test('Brownout increases play costs, CPC pays once, Alpha doubles tags and Analytics reacts to removal', () => {
  const g = fixture()
  live(g, 'cpc_generator')
  live(g, 'net_analytics')
  g.corp.clicks = 3
  g.corp.credits = 20
  exercise(g.play(add(g, 'rolling_brownout')))
  const op = add(g, 'threat_level_alpha')
  assert.equal(g.mod('playCost', op), 1)
  g.runner.tags = 3
  exercise(g.play(op))
  assert.equal(g.runner.tags, 6)
  const money = g.corp.credits
  for (let i = 0; i < 2; i++) exercise(g.emit('basicCredit', g.runner.identity))
  assert.equal(g.corp.credits, money + 1)
  const count = g.corp.hand.length
  exercise(g.removeTags(2), d => pick(d, 'Yes'))
  assert.equal(g.corp.hand.length, count + 1)
})
test('Breached Dome trashes the stack top after dealing meat damage', () => {
  const g = fixture(),
    a = add(g, 'breached_dome', 'deck')
  const top = g.runner.deck[0],
    hand = g.runner.hand.length
  exercise(g.access(a), pass)
  assert.equal(g.runner.hand.length, hand - 1)
  assert.equal(top.zone, 'discard')
})
test('NRDB 358 · Skorpios can decline removal, then select a single card from a simultaneous batch', () => {
  const g = fixture()
  identity(g, 'skorpios_defense_systems_persuasive_power')
  const a = g.runner.hand[0],
    b = g.runner.deck[0],
    c = install(g, 'daily_casts')
  exercise(g.trash(a), pass)
  exercise(g.trashMany([b, c], 'corp'), d => pick(d, c))
  assert.equal(a.zone, 'discard')
  assert.equal(b.zone, 'discard')
  assert.ok(c.marks.removed)
  const t = g.runner.deck[0]
  exercise(g.trash(t))
  assert.equal(t.zone, 'discard')
})
test('Seidr triggers once when Bellamy takes a click during a run', () => {
  const g = fixture()
  identity(g, 'seidr_laboratories_destiny_defined')
  const q = add(g, 'ice_wall', 'discard'),
    t = add(g, 'ice_wall', 'discard')
  const ice = live(g, 'ice_wall', 'rd')
  live(g, 'mason_bellamy', 'rd')
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  r.subs[0].broken = true
  g.runner.clicks = 3
  for (let i = 0; i < 2; i++) {
    exercise(g.emit('encounterEnd', ice), d => pick(d, q))
    exercise(g.payments.settle(g), d => pick(d, q))
  }
  assert.equal(g.corp.deck[0], q)
  assert.equal(t.zone, 'discard')
  assert.equal(g.runner.clicks, 1)
})
test('NRDB 214 · Estelle accumulates remote root installs and Marilyn can recycle after its final payout', () => {
  const g = fixture()
  const x = live(g, 'estelle_moon')
  const m = live(g, 'marilyn_campaign')
  install(g, 'ice_wall', 'hq')
  install(g, 'hostile_takeover', 'new')
  install(g, 'pad_campaign', 'new')
  assert.equal(x.counters.power, 3)
  const money = g.corp.credits,
    hand = g.corp.hand.length
  use(g, x)
  assert.equal(g.corp.credits, money + 6)
  assert.equal(g.corp.hand.length, hand + 3)
  for (let i = 0; i < 4; i++) exercise(g.emit('turnStart'), d => pick(d, 'Yes'))
  assert.equal(m.zone, 'deck')
  assert.equal(g.corp.credits, money + 14)
})
test('Lynn gives a tag that triggers Stone and Black Clearance buys a jack out', () => {
  const g = fixture()
  live(g, 'mr_stone')
  live(g, 'k_p_lynn', 'rd')
  const b = live(g, 'black_level_clearance', 'rd')
  const r = run(g),
    size = g.runner.hand.length,
    c = g.corp.credits
  exercise(g.emit('passAllIce'))
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.hand.length, size - 1)
  exercise(g.emit('success'), d => pick(d, /Jack out/))
  assert.equal(r.ended, true)
  assert.equal(g.corp.credits, c + 5)
  assert.equal(b.zone, 'discard')
})
test('Investment accumulates capital, the Factory yields cards but costs publicity and Honeyfarm drains a credit', () => {
  const g = fixture(),
    x = live(g, 'long_term_investment'),
    f = live(g, 'illegal_arms_factory')
  g.corp.clicks = 3
  const c = g.corp.credits
  for (let i = 0; i < 4; i++) exercise(g.emit('turnStart'))
  use(g, x, d => pick(d, '3'))
  assert.equal(g.corp.credits, c + 7)
  assert.equal(x.counters.credit, 5)
  exercise(g.trashMany([f], 'runner'))
  assert.equal(g.corp.badPub, 1)
  const n = g.runner.credits
  exercise(g.access(add(g, 'honeyfarm', 'deck')), pass)
  assert.equal(g.runner.credits, n - 1)
})
test('Ultraviolet Clearance installs after drawing, IPO ends the action phase and Hunter-Seeker retaliates', () => {
  const g = fixture()
  const op = add(g, 'ultraviolet_clearance'),
    card = add(g, 'ice_wall')
  g.corp.credits = 20
  start(g)
  step(g, 'play', op)
  finish(g, card, 'rd')
  assert.equal(card.zone, 'installed')
  g.corp.clicks = 3
  g.flags.lastSteal = 1
  const q = install(g, 'daily_casts')
  exercise(g.play(add(g, 'hunter_seeker')), d => pick(d, q))
  assert.equal(q.zone, 'discard')
  const c = g.corp.credits,
    p = add(g, 'ipo')
  exercise(g.play(p))
  assert.equal(g.corp.credits, c + 13 - (p.card.cost ?? 0))
})

test('NRDB 244 248 · Shipment needs a previous Runner turn; advances on Runner cards also contribute to commercialization', () => {
  const g = fixture(),
    op = add(g, 'shipment_from_tennin'),
    runner = install(g, 'daily_casts')
  g.turn = 1
  assert.ok(def(op).playRestriction!(g, op))
  g.turn = 2
  exercise(g.play(op), d => pick(d, runner))
  assert.equal(runner.counters.advancement, 2)
  const credits = g.corp.credits,
    p = add(g, 'mass_commercialization')
  exercise(g.play(p))
  assert.equal(g.corp.credits, credits + 2 - (p.card.cost ?? 0))
})
test('NRDB 1403 · Skorpios removes a damaged copy of I’ve Had Worse before its heap ability can draw', () => {
  const g = fixture(),
    id = identity(g, 'skorpios_defense_systems_persuasive_power')
  for (const p of [...g.runner.hand]) g.move(p, 'deck')
  const card = add(g, 'ive_had_worse')
  exercise(g.damage(1, 'meat', id), d => pick(d, card))
  assert.ok(card.marks.removed)
  assert.equal(g.runner.hand.length, 0)
})
test('NRDB 88 · Fall Guy cannot interrupt a trash cost paid to prevent Financial Collapse', () => {
  const g = fixture()
  const asset = install(g, 'daily_casts'),
    x = install(g, 'fall_guy'),
    op = add(g, 'financial_collapse')
  g.runner.credits = 7
  start(g)
  step(g, 'play', op)
  finish(g, asset)
  assert.equal(x.zone, 'installed')
  assert.equal(asset.zone, 'discard')
  assert.equal(g.runner.credits, 7)
})
test('SYNC can trash without credits on the reverse and pay full price if desired', () => {
  for (const price of [0, 2]) {
    const g = fixture(),
      id = identity(g, 'sync_everything_everywhere'),
      target = install(g, 'daily_casts')
    g.runner.tags = 1
    id.marks.face = 1
    g.corp.credits = price
    start(g)
    const v = g.project('corp')
    const choice = v.actions.find(q => q.kind === 'trash-resource' && q.card === target.uid && q.creditCost === price)
    assert.ok(choice)
    g.apply('corp', choice.key)
    assert.equal(target.zone, 'discard')
    assert.equal(g.corp.credits, 0)
  }
})
test('NRDB 229 · AgInfusion passes the outermost unrezzed ice without another rez window', () => {
  const g = fixture(),
    id = identity(g, 'aginfusion_new_miracles_for_a_new_world')
  const a = install(g, 'ice_wall', 'rd'),
    b = install(g, 'ice_wall', 'hq')
  g.active = 'runner'
  g.runner.clicks = 3
  exercise(g.makeRun('rd'), d => {
    assert.ok(!d.options.some(o => o.kind === 'rez' && o.card === b.uid))
    if (d.side === 'corp' && d.options.some(o => o.id === id.id)) return pick(d, id)
    if (d.side === 'corp' && d.options.some(o => o.label === 'HQ')) return pick(d, 'HQ')
    return pass(d)
  })
  assert.equal(a.zone, 'discard')
  assert.equal(g.flags['success:hq'], 1)
})
test('NRDB 40 · SYNC BRE reduces the whole breach and lets the Runner omit a root or a pile card', () => {
  for (const server of ['rd', 'archives', 'new']) {
    const g = fixture(),
      u = install(g, 'prisec', server)
    const t =
      server === 'new'
        ? install(g, 'hostile_takeover', u.server!)
        : add(g, 'hostile_takeover', server === 'rd' ? 'deck' : 'discard')
    const r = run(g)
    r.flags.accessPenalty = 1
    r.server = u.server!
    exercise(g.breach(r.server), d => (d.side === 'runner' ? pick(d, t, /Next card|Steal/) : pass(d)))
    assert.ok(g.runner.scored.includes(t))
    assert.equal(r.accessed, 1)
  }
})

test('Ben counts Obokata’s printed steal cost but does not make on-steal damage an additional cost', () => {
  const g = fixture()
  live(g, 'ben_musashi', 'rd')
  run(g)
  const obokata = add(g, 'obokata_protocol', 'deck')
  assert.equal(g.runner.hand.length, 5)
  exercise(g.access(obokata), pass)
  assert.equal(obokata.zone, 'deck')
  add(g, 'sure_gamble')
  exercise(g.access(obokata), d => pick(d, /Steal/))
  assert.equal(obokata.zone, 'scored')
  assert.equal(g.runner.hand.length, 0)
  add(g, 'sure_gamble')
  add(g, 'sure_gamble')
  const fujii = add(g, 'fujii_asset_retrieval', 'deck')
  let offered = false
  exercise(g.access(fujii), d => {
    if (d.options.some(o => o.access === 'steal')) {
      offered = true
      return d.options.findIndex(o => o.access === 'leave')
    }
    return pass(d)
  })
  assert.ok(offered)
})

test('NRDB 218 · Jacking out to one Black Level Clearance leaves a second copy installed without another reward', () => {
  const g = fixture()
  const copies = [live(g, 'black_level_clearance', 'rd'), live(g, 'black_level_clearance', 'rd')]
  const r = run(g), money = g.corp.credits, hq = g.corp.hand.length
  exercise(g.emit('success'), d => pick(d, 'Jack out'))
  assert.ok(r.ended)
  assert.equal(g.corp.credits, money + 5)
  assert.equal(g.corp.hand.length, hq + 1)
  assert.deepEqual(copies.map(p => p.zone).sort(), ['discard', 'installed'])
})
