import assert from 'node:assert/strict'
import test from 'node:test'
import { add, agenda, exercise, fixture, identity, install, live, pick, run, start, step, use } from '../rulings/corpRulingsHelpers.ts'

test('Making News can boost SEA Source without money left in the pool', () => {
  const g = fixture()
  const nbn = identity(g, 'nbn_making_news')
  nbn.counters.credit = 2
  const op = add(g, 'sea_source')
  g.corp.credits = op.card.cost!
  g.flags.lastSuccess = 1
  g.runner.credits = 4
  assert.equal(g.money('corp'), g.corp.credits)
  exercise(g.play(op), d => d.options.length - 1)
  assert.equal(nbn.counters.credit, 0)
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.credits, 0)
})

test('Beta Test installs two ice for free and trashes the leftover card', () => {
  const g = fixture()
  const abt = agenda(g, 'accelerated_beta_test')
  const other = add(g, 'snare', 'deck')
  const first = add(g, 'archer', 'deck')
  const second = add(g, 'palisade', 'deck')
  g.corp.credits = 0
  exercise(g.score(abt), d => pick(d, 'Yes', first.rezzed ? second : first, 'Decline'))
  assert.equal(other.zone, 'discard')
  assert.ok(first.rezzed && second.rezzed)
  assert.ok(g.corp.scored.includes(abt))
})

test('Zaibatsu Loyalty can rez during exposure and pay without trashing itself', () => {
  const g = fixture()
  const source = install(g, 'zaibatsu_loyalty', 'new')
  const trap = install(g, 'project_junebug', 'new')
  g.corp.credits = 6
  exercise(g.emit('beforeExpose', trap), d => pick(d, 'Yes', /Pay 1/))
  assert.ok(source.rezzed)
  assert.ok(trap.marks.preventExpose)
  assert.equal(g.corp.credits, 5 - source.card.cost!)
})

test('Trashing Red Herrings during access preserves its fee on this server for the run', () => {
  const g = fixture()
  const upgrade = live(g, 'red_herrings', 'rd')
  const target = add(g, 'breaking_news', 'deck')
  const hq = add(g, 'hostile_takeover')
  run(g)
  exercise(g.access(upgrade), d => pick(d, /Trash/))
  assert.equal(upgrade.zone, 'discard')
  assert.equal(g.mod('stealCost', target), 5)
  assert.equal(g.mod('stealCost', hq), 0)
  g.run = undefined
  assert.equal(g.mod('stealCost', target), 0)
})

test('AstroScript and SanSan combine to score Breaking News with one counter', () => {
  const g = fixture()
  const astro = agenda(g, 'astroscript_pilot_program')
  exercise(g.score(astro))
  const grid = live(g, 'sansan_city_grid')
  const news = install(g, 'breaking_news', grid.server)
  use(g, astro, d => pick(d, news))
  assert.equal(news.counters.advancement, 1)
  assert.equal(g.advancement(news), 1)
  exercise(g.score(news))
  assert.equal(g.runner.tags, 2)
  exercise(g.emit('turnEnd'))
  assert.equal(g.runner.tags, 0)
})

test('Engineering the Future rewards only the first MirrorMorph install, and installed campaigns pay over time', () => {
  const g = fixture()
  identity(g, 'haas_bioroid_engineering_the_future')
  const pad = add(g, 'pad_campaign')
  const adonis = add(g, 'adonis_campaign')
  const station = add(g, 'research_station')
  const op = add(g, 'shipment_from_mirrormorph')
  g.corp.credits = 6
  exercise(g.play(op), d => pick(d, 'New remote', pad, adonis, station))
  assert.equal(g.corp.credits, 7 - op.card.cost!)
  assert.equal(station.server, 'hq')
  for (const card of [pad, adonis, station]) exercise(g.rez(card, Infinity))
  assert.equal(g.handSize('corp'), 7)
  g.active = 'corp'
  const initial = g.corp.credits
  for (let i = 0; i < 4; i++) exercise(g.emit('turnStart'))
  assert.equal(g.corp.credits, initial + 16)
  assert.equal(adonis.zone, 'discard')
  const archived = add(g, 'archived_memories')
  exercise(g.play(archived), d => pick(d, adonis))
  assert.equal(adonis.zone, 'hand')
})

test('Tagged punishment and the variable cost of Psychographics depend on current tags', () => {
  const g = fixture()
  g.corp.credits = 12
  for (let i = 0; i < 6; i++) add(g, 'sure_gamble')
  const grip = g.runner.hand.length
  const burn = add(g, 'scorched_earth')
  const close = add(g, 'closed_accounts')
  assert.ok(!g.canPlay(burn) && !g.canPlay(close))
  const ghost = install(g, 'ghost_branch', 'new')
  ghost.counters.advancement = 3
  exercise(g.access(ghost), d => pick(d, 'Yes', 'Decline'))
  exercise(g.play(close))
  assert.equal(g.runner.credits, 0)
  const target = install(g, 'private_security_force', 'new')
  const before = g.corp.credits
  exercise(g.play(add(g, 'psychographics')), d => d.prompt?.includes('many') ? d.options.length - 1 : pick(d, target))
  assert.equal(g.corp.credits, before - 3)
  assert.equal(g.runner.tags, 3)
  assert.equal(target.counters.advancement, 3)
  target.counters.advancement++
  exercise(g.score(target))
  g.corp.clicks = 1
  use(g, target)
  exercise(g.play(burn))
  assert.equal(g.runner.hand.length, grip - 5)
})

test('Kaguya advances distinct traps, which charge before damaging or trashing', () => {
  const g = fixture()
  const bug = install(g, 'project_junebug', 'new')
  const trap = install(g, 'aggressive_secretary', 'new')
  const program = install(g, 'cleaver')
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  exercise(g.play(add(g, 'shipment_from_kaguya')), d => pick(d, bug, trap))
  assert.equal(bug.counters.advancement, 1)
  assert.equal(trap.counters.advancement, 1)
  g.corp.credits = 3
  const grip = g.runner.hand.length
  for (const asset of [bug, trap]) exercise(g.access(asset), d => pick(d, 'Yes', program, 'Decline'))
  assert.equal(g.corp.credits, 0)
  assert.equal(program.zone, 'discard')
  assert.equal(g.runner.hand.length, grip - 2)
})

test('Hostile Takeover unlocks Aggressive Negotiation, and a scored Posted Bounty can be forfeited', () => {
  const g = fixture()
  identity(g, 'weyland_consortium_building_a_better_world')
  const op = add(g, 'aggressive_negotiation')
  const money = add(g, 'beanstalk_royalties', 'deck')
  const hostile = agenda(g, 'hostile_takeover')
  assert.ok(!g.canPlay(op))
  const initial = g.corp.credits
  exercise(g.score(hostile))
  assert.equal(g.corp.credits, initial + 7)
  exercise(g.play(op), d => pick(d, money))
  assert.equal(money.zone, 'hand')
  exercise(g.play(money))
  assert.equal(g.corp.credits, initial + 11 - op.card.cost!)
  const bounty = agenda(g, 'posted_bounty')
  exercise(g.score(bounty), d => pick(d, 'Yes'))
  assert.equal(g.corp.badPub, 2)
  assert.equal(g.runner.tags, 1)
  assert.ok(!g.corp.scored.includes(bounty))
})

test('Only ice at the protected server benefits from local rez discounts and boosts', () => {
  const g = fixture()
  const outer = install(g, 'palisade', 'hq')
  const other = install(g, 'palisade', 'rd')
  live(g, 'akitaro_watanabe', 'hq')
  live(g, 'experiential_data', 'hq')
  const boost = live(g, 'corporate_troubleshooter', 'hq')
  const initial = g.corp.credits
  exercise(g.rez(outer))
  assert.equal(g.corp.credits, initial - outer.card.cost! + 2)
  exercise(g.score(agenda(g, 'priority_requisition')), d => pick(d, other))
  assert.ok(other.rezzed)
  use(g, boost, d => d.prompt?.includes('how many') ? 2 : pick(d, outer))
  assert.equal(g.strength(outer), g.strength(other) + 3)
  assert.equal(boost.zone, 'discard')
  g.serial++
  assert.equal(g.strength(outer), g.strength(other) + 1)
  g.corp.clicks = 1
  use(g, live(g, 'security_subcontract'), d => pick(d, outer))
  assert.equal(outer.zone, 'discard')
  assert.equal(g.corp.credits, initial - outer.card.cost! + 4)
})

test('Personal Evolution, Nisei and Neural EMP reward a score followed by a failed run', () => {
  const g = fixture()
  identity(g, 'jinteki_personal_evolution')
  add(g, 'sure_gamble')
  add(g, 'sure_gamble')
  const grip = g.runner.hand.length
  const nisei = agenda(g, 'nisei_mk_ii')
  exercise(g.score(nisei))
  assert.equal(g.runner.hand.length, grip - 1)
  const r = run(g)
  use(g, nisei)
  assert.ok(r.ended)
  assert.equal(nisei.counters.agenda, 0)
  g.run = undefined
  const emp = add(g, 'neural_emp')
  assert.ok(!g.canPlay(emp))
  g.flags.lastRuns = 1
  exercise(g.play(emp))
  assert.equal(g.runner.hand.length, grip - 2)
})

test('An accessed Snare in Archives cannot fire, but one in R&D can', () => {
  const g = fixture()
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  const grip = g.runner.hand.length
  g.corp.credits = 4
  exercise(g.access(add(g, 'snare', 'discard')))
  assert.equal(g.runner.tags, 0)
  exercise(g.access(add(g, 'snare', 'deck')), d => pick(d, 'Yes'))
  assert.equal(g.corp.credits, 0)
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.hand.length, grip - 3)
})

test('Precognition and Anonymous Tip can find Biotic Labor for a Melange activation', () => {
  const g = fixture()
  const mine = live(g, 'melange_mining_corp')
  const biotic = add(g, 'biotic_labor', 'deck')
  for (let i = 0; i < 4; i++) add(g, 'pad_campaign', 'deck')
  exercise(g.play(add(g, 'precognition')), d => pick(d, biotic))
  assert.equal(g.corp.deck[0], biotic)
  exercise(g.play(add(g, 'anonymous_tip')))
  assert.equal(biotic.zone, 'hand')
  g.corp.clicks = 1
  g.corp.credits = 4
  exercise(g.play(biotic))
  use(g, mine)
  assert.equal(g.corp.clicks, 0)
  assert.equal(g.corp.credits, 7)
})

test('On the Corp turn, Beta Test installs for free while Mirrormorph pays to stack another ice', () => {
  const g = fixture()
  const beta = agenda(g, 'accelerated_beta_test')
  const mirror = add(g, 'shipment_from_mirrormorph')
  const next = add(g, 'ice_wall')
  start(g)
  add(g, 'hedge_fund', 'deck')
  add(g, 'hedge_fund', 'deck')
  const first = add(g, 'ice_wall', 'deck')
  const choose = (key: string) => {
    const v = g.project('corp')
    const option = v.actions.find(o => o.card === key || o.label.startsWith(key))
    assert.ok(option, key + ' / ' + v.actions.map(o => o.label).join(', '))
    g.apply('corp', option.key)
  }
  step(g, 'score', beta)
  choose('Yes')
  choose(first.uid)
  choose('HQ')
  assert.equal(first.server, 'hq')
  assert.equal(first.rezzed, true)
  const before = g.corp.credits
  step(g, 'play', mirror)
  choose(next.uid)
  choose('HQ')
  choose('Decline')
  assert.equal(next.server, 'hq')
  assert.equal(next.rezzed, false)
  assert.equal(g.corp.credits, before - 1 - mirror.card.cost!)
})

test('Decoy interrupts Breaking News and leaves only one incoming tag', () => {
  const g = fixture()
  const news = agenda(g, 'breaking_news')
  const decoy = install(g, 'decoy')
  start(g)
  step(g, 'score', news)
  const v = g.project('runner')
  g.apply('runner', v.actions.find(o => o.label === 'Trash this card')!.key)
  assert.equal(decoy.zone, 'discard')
  assert.equal(g.runner.tags, 1)
})
