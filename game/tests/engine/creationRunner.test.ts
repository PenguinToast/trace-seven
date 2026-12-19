import test from 'node:test'
import assert from 'node:assert/strict'
import { deckStats, decks, cards } from '../../catalog.ts'
import { link } from '../../engine/cards/shared/events.ts'
import { add, activate, exercise, fixture, identity, install, pass, pick, run, use } from '../rulings/corpRulingsHelpers.ts'

function runner() {
  const g = fixture()
  g.serial = 7
  g.active = 'runner'
  g.runner.credits = 30
  g.runner.clicks = 4
  g.runner.hand = []
  g.corp.hand = []
  g.corp.deck = []
  for (let i = 0; i < 10; i++) add(g, 'hedge_fund', 'deck')
  identity(g, 'exile_streethawk')
  return g
}

test('Professor exempts one copy per imported program but still pays for hardware', () => {
  const deck = { ...decks['starter-runner'], identity: 'the_professor_keeper_of_knowledge',
    cards: { corroder: 1, datasucker: 2, cyberfeeder: 1, magnum_opus: 3 } }
  assert.equal(deckStats(deck).influence, cards.datasucker.influence! + cards.cyberfeeder.influence!)
})

test('Exile draws on Scavenge reinstall and Clone Chip, not initial install from hand', () => {
  const g = runner()
  const chip = install(g, 'clone_chip')
  const scavenge = add(g, 'scavenge')
  assert.equal(g.canPlay(scavenge), false)
  const opus = install(g, 'magnum_opus')
  assert.equal(g.runner.hand.length, 1)
  exercise(g.play(scavenge), d => pick(d, opus))
  assert.equal(opus.zone, 'installed')
  assert.equal(g.runner.credits, 30)
  assert.equal(g.runner.hand.length, 1)
  const other = add(g, 'datasucker', 'discard')
  use(g, chip, d => pick(d, other))
  assert.equal(chip.zone, 'discard')
  assert.equal(other.zone, 'installed')
  assert.equal(g.runner.hand.length, 2)
})

test('Freelance sells two programs. Same Old Thing replays Levy and stays in the reshuffled stack', () => {
  const g = runner()
  const thing = install(g, 'same_old_thing')
  const levy = add(g, 'levy_ar_lab_access', 'discard')
  const a = add(g, 'magnum_opus'), b = add(g, 'cloak')
  const contract = add(g, 'freelance_coding_contract')
  exercise(g.play(contract), d => pick(d, a, b))
  assert.equal(g.runner.credits, 34 - contract.card.cost!)
  use(g, thing, d => pick(d, levy))
  assert.equal(g.runner.clicks, 2)
  assert.equal(levy.marks.removed, 1)
  assert.equal(g.runner.hand.length, 5)
  for (const t of [a, b, thing, contract]) assert.ok(['deck', 'hand'].includes(t.zone))
})

test('Monolith installs three at a discount. Omni-drive frees memory, and credits track each use', () => {
  const g = runner()
  const contacts = install(g, 'professional_contacts')
  const linkBefore = link(g)
  install(g, 'borrowed_satellite')
  assert.equal(link(g), linkBefore + 1)
  assert.equal(g.handSize('runner'), 6)
  use(g, contacts)
  assert.equal(g.runner.hand.length, 1)
  assert.equal(g.runner.credits, 31)
  const opus = add(g, 'magnum_opus'), cloak = add(g, 'cloak'), paricia = add(g, 'paricia')
  exercise(g.install(add(g, 'monolith'), undefined, Infinity), d => pick(d, opus, cloak, paricia))
  assert.equal(g.runner.credits, 30)
  assert.equal(g.maxMemory(), 7)
  assert.ok([opus, cloak, paricia].every(p => p.zone === 'installed'))
  const drive = install(g, 'omni_drive')
  const breaker = add(g, 'corroder')
  exercise(g.install(breaker), d => pick(d, drive))
  assert.equal(breaker.host, drive)
  assert.equal(g.memory(), 4)
  assert.equal(g.money('runner', 'ability', breaker), g.runner.credits + 2)
  assert.equal(g.money('runner', 'stealth', breaker), 1)
  const asset = add(g, 'pad_campaign'), upgrade = add(g, 'ash_2x3zb9cy')
  assert.equal(g.money('runner', 'trash', asset), g.runner.credits + 2)
  assert.equal(g.money('runner', 'trash', upgrade), g.runner.credits)
})

test('Sahasrara and Ice Analyzer pay only for programs. Kit affects the first ice for one run', () => {
  const g = runner()
  identity(g, 'rielle_kit_peddler_transhuman')
  const analyzer = install(g, 'ice_analyzer')
  install(g, 'sahasrara')
  const wall = install(g, 'ice_wall', 'rd')
  activate(g, wall)
  assert.equal(analyzer.counters.credit, 1)
  g.runner.credits = 0
  const program = add(g, 'corroder')
  assert.equal(g.money('runner', 'install', program), 3)
  assert.equal(g.money('runner', 'install', add(g, 'monolith')), 0)
  run(g).ice = wall
  g.flags.encounters = 1
  exercise(g.emit('encounter', wall), pass)
  assert.ok(g.subtype(wall, 'code gate'))
  run(g).ice = wall
  g.flags.encounters = 2
  exercise(g.emit('encounter', wall), pass)
  assert.equal(g.subtype(wall, 'code gate'), false)
})

test('Dirty Laundry pays out on success, Chakana and The Source stack then lose their modifiers independently', () => {
  const g = runner()
  const virus = install(g, 'chakana')
  const source = install(g, 'the_source')
  const agenda = add(g, 'hostile_takeover')
  for (let i = 0; i < 2; i++) exercise(g.makeRun('rd'), pass)
  assert.equal(g.mod('advancement', agenda), 1)
  exercise(g.play(add(g, 'dirty_laundry')), d => d.options.some(o => o.mode === 'rd') ? pick(d, 'R&D') : pass(d))
  assert.equal(g.runner.credits, 33)
  assert.equal(virus.counters.virus, 3)
  assert.equal(g.mod('advancement', agenda), 2)
  assert.equal(g.mod('stealCost', agenda), 3)
  exercise(g.emit('score', agenda))
  assert.equal(source.zone, 'discard')
  assert.equal(g.mod('advancement', agenda), 1)
})

test('Escher swaps across servers without changing rez state. Romp removes at most three counters from the attacked server', () => {
  const g = runner()
  const wall = install(g, 'ice_wall', 'rd'), outer = install(g, 'ice_wall', 'archives')
  activate(g, outer)
  let swapped = false
  exercise(g.play(add(g, 'escher')), d => {
    if (d.options.some(o => o.card === wall.uid)) return swapped ? pick(d, 'Done') : pick(d, wall)
    if (d.options.some(o => o.card === outer.uid)) { swapped = true; return pick(d, outer) }
    return pass(d)
  })
  assert.equal(outer.server, 'rd')
  assert.ok(outer.rezzed)
  assert.equal(wall.server, 'archives')
  wall.counters.advancement = 5
  exercise(g.play(add(g, 'exploratory_romp')), d => {
    if (d.options.some(o => o.mode === 'archives')) return pick(d, 'Archives')
    if (d.side === 'runner' && d.options.some(o => o.card === wall.uid)) return pick(d, wall)
    if (d.options.some(o => o.mode === 3)) return d.options.length - 1
    return pass(d)
  })
  assert.equal(wall.counters.advancement, 2)
})
