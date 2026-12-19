import assert from 'node:assert/strict'
import test from 'node:test'
import { registry } from '../../registry.ts'
import { add, agenda, exercise, fixture, identity, install, live, pick, run, use } from '../rulings/corpRulingsHelpers.ts'

test('Atlas, Beale, Vitruvius and Braintrust count counters above three even under SanSan', () => {
  for (const id of ['project_atlas', 'project_beale', 'project_vitruvius', 'braintrust']) {
    const g = fixture()
    const grid = live(g, 'sansan_city_grid')
    const target = agenda(g, id, grid.server)
    assert.equal(g.advancement(target), 2)
    target.counters.advancement = 6
    exercise(g.score(target))
    if (id === 'project_beale' || id === 'braintrust') {
      assert.equal(target.counters.agenda, 1)
      if (id === 'project_beale') assert.equal(g.corp.points, 3)
      else assert.equal(g.mod('rezCost', install(g, 'palisade', 'hq')), -1)
    } else {
      assert.equal(target.counters.agenda, 3)
      const op = add(g, 'green_level_clearance', id === 'project_atlas' ? 'deck' : 'discard')
      use(g, target, d => pick(d, op))
      assert.equal(op.zone, 'hand')
      assert.equal(target.counters.agenda, 2)
    }
  }
})

test('Chilo tags only after a successful trace, Bernice trashes on failure and Ash blocks other accesses', () => {
  const g = fixture()
  live(g, 'chilo_city_grid', 'rd')
  const bernice = live(g, 'bernice_mai', 'rd')
  const r = run(g)
  g.corp.credits = 0
  g.runner.credits = 5
  exercise(g.emit('success'), d => d.options.length - 1)
  assert.equal(bernice.zone, 'discard')
  assert.equal(g.runner.tags, 0)
  const ash = live(g, 'ash_2x3zb9cy', 'rd')
  exercise(g.emit('success'))
  assert.equal(g.runner.tags, 1)
  assert.equal(r.flags['only:' + ash.uid], 1)
})

test('Oversight rezzes Archer for free, stays attached and trashes the ice when fully broken', () => {
  const g = fixture()
  const ice = install(g, 'archer', 'rd')
  const op = add(g, 'oversight_ai')
  exercise(g.play(op))
  assert.ok(ice.rezzed)
  assert.equal(op.host, ice)
  const r = run(g)
  r.ice = ice
  exercise(g.emit('fullBreak'))
  assert.equal(op.zone, 'discard')
  assert.equal(ice.zone, 'discard')
})

test('Midori trades the approached ice with HQ once and lets the Runner jack out', () => {
  const g = fixture()
  const outer = live(g, 'ice_wall', 'rd')
  const next = add(g, 'archer')
  live(g, 'midori', 'rd')
  const r = run(g)
  r.phase = 'approach-ice'
  r.ice = outer
  exercise(g.emit('approachIce', outer), d => pick(d, next, 'No'))
  assert.equal(outer.zone, 'hand')
  assert.equal(next.zone, 'installed')
  assert.ok(!next.rezzed)
  assert.equal(r.ice, next)
  exercise(g.emit('approachIce', next))
  assert.equal(r.ice, next)
})

test('Sunset preserves ice counters and hosts for Commercialization and Trick of Light', () => {
  const g = fixture()
  const wall = install(g, 'ice_wall', 'hq')
  wall.counters.advancement = 3
  const newInside = install(g, 'archer', 'hq')
  const ronin = live(g, 'ronin')
  ronin.counters.advancement = 2
  exercise(g.play(add(g, 'sunset')), d => pick(d, 'HQ', newInside))
  assert.equal(g.servers.find(s => s.id === 'hq')!.ice[0], newInside)
  const credits = g.corp.credits
  exercise(g.play(add(g, 'commercialization')), d => pick(d, wall))
  assert.equal(g.corp.credits, credits + 3)
  exercise(g.play(add(g, 'trick_of_light')), d => pick(d, ronin, wall, '2'))
  assert.equal(wall.counters.advancement, 1)
  assert.equal(ronin.counters.advancement, 4)
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  const grip = g.runner.hand.length
  g.corp.clicks = 1
  use(g, ronin)
  assert.equal(ronin.zone, 'discard')
  assert.equal(g.runner.hand.length, grip - 3)
})

test('Ice and site-specific recurring credits combine without funding unrelated actions', () => {
  const g = fixture()
  const id = identity(g, 'weyland_consortium_because_we_built_it')
  id.counters.credit = 1
  live(g, 'simone_diego', 'rd')
  const server = live(g, 'dedicated_server')
  const wall = install(g, 'ice_wall', 'rd')
  g.corp.credits = 0
  assert.equal(g.money('corp', 'advance', wall), 3)
  assert.equal(g.money('corp', 'rez', wall), 2)
  assert.equal(g.money('corp'), 0)
  exercise(g.rez(wall))
  assert.equal(server.counters.credit, 1)
  live(g, 'amazon_industrial_zone', 'hq')
  const other = add(g, 'ice_wall')
  exercise(g.install(other, 'hq'), d => pick(d, /Pay 0/))
  assert.equal(g.money('corp', 'advance', other), 1)
  assert.ok(other.rezzed)
})

test('Central runs unlock Replicating Perfection, while Ruhr still taxes clicks and Hokusai deals damage', () => {
  const g = fixture()
  const id = identity(g, 'jinteki_replicating_perfection')
  const ruhr = live(g, 'ruhr_valley')
  const restriction = registry[id.id].runRestriction!
  assert.ok(restriction(g, id, ruhr.server!))
  g.flags['ran:rd'] = 1
  assert.ok(!restriction(g, id, ruhr.server!))
  assert.equal(registry[ruhr.id].runClicks!(g, ruhr, ruhr.server!), 1)
  live(g, 'hokusai_grid', 'rd')
  live(g, 'dedicated_response_team')
  const r = run(g)
  r.successful = true
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  const grip = g.runner.hand.length
  exercise(g.emit('success'))
  g.runner.tags = 1
  exercise(g.emit('runEnd'))
  assert.equal(g.runner.hand.length, grip - 3)
})

test('Net Police scales with link, and trace margins control hardware targets and tags', () => {
  const g = fixture()
  const access = install(g, 'access_to_globalsec')
  const police = live(g, 'net_police')
  assert.equal(police.counters.credit, 1)
  const expensive = install(g, 'grimoire')
  const cheap = install(g, 'akamatsu_mem_chip')
  g.flags.lastSuccess = g.flags.lastSteal = 1
  g.corp.credits = 20
  g.runner.credits = 0
  exercise(g.play(add(g, 'power_grid_overload')))
  assert.equal(cheap.zone, 'discard')
  assert.equal(expensive.zone, 'installed')
  exercise(g.play(add(g, 'midseason_replacements')))
  assert.equal(g.runner.tags, 5)
  exercise(g.play(add(g, 'foxfire')))
  assert.equal(access.zone, 'discard')
})

test('Restructured Datapool unlocks Big Brother and Freelancer, which trashes at most two resources', () => {
  const g = fixture()
  const pool = agenda(g, 'restructured_datapool')
  exercise(g.score(pool))
  const runner = Array.from({ length: 3 }, () => install(g, 'armitage_codebusting'))
  g.corp.clicks = 1
  g.runner.credits = 0
  use(g, pool)
  exercise(g.play(add(g, 'big_brother')))
  assert.equal(g.runner.tags, 3)
  exercise(g.play(add(g, 'freelancer')), d => pick(d, runner[0], runner[1]))
  assert.equal(runner.filter(p => p.zone === 'discard').length, 2)
})

test('NRDB 1283 · Fetal AI charges two credits from Archives. Encryption protects only installed cards, and Edge of World counts inactive ice too', () => {
  const g = fixture()
  identity(g, 'haas_bioroid_stronger_together')
  const edge = install(g, 'edge_of_world', 'new')
  const viktor = live(g, 'viktor_1_0', edge.server)
  install(g, 'ice_wall', edge.server)
  assert.equal(g.strength(viktor), viktor.card.strength! + 1)
  live(g, 'encryption_protocol')
  assert.equal(g.mod('trashCost', edge), 1)
  assert.equal(g.mod('trashCost', add(g, 'edge_of_world')), 0)
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  g.corp.credits = 3
  exercise(g.access(edge), d => pick(d, 'Yes', 'Decline'))
  assert.equal(g.runner.core, 2)
  const fetal = add(g, 'fetal_ai', 'deck')
  const grip = g.runner.hand.length
  g.runner.credits = 1
  exercise(g.access(fetal))
  assert.equal(g.runner.hand.length, grip - 2)
  assert.equal(fetal.zone, 'deck')
  g.move(fetal, 'discard')
  g.runner.credits = 2
  exercise(g.access(fetal), d => pick(d, /Steal/))
  assert.equal(g.runner.hand.length, grip - 2)
  assert.equal(g.runner.credits, 0)
  assert.ok(g.runner.scored.includes(fetal))
})

test('Campaigns pay from reserves, and Corporate War checks actual pool credits on scoring', () => {
  const g = fixture()
  const marked = live(g, 'marked_accounts')
  const contracts = live(g, 'private_contracts')
  const eve = live(g, 'eve_campaign')
  g.active = 'corp'
  g.corp.clicks = 3
  g.corp.credits = 1
  use(g, marked)
  use(g, contracts)
  exercise(g.emit('turnStart'))
  assert.deepEqual([g.corp.credits, marked.counters.credit, contracts.counters.credit, eve.counters.credit], [6, 2, 12, 14])
  exercise(g.score(agenda(g, 'corporate_war')))
  assert.equal(g.corp.credits, 0)
  g.corp.credits = 7
  exercise(g.score(agenda(g, 'corporate_war')))
  assert.equal(g.corp.credits, 14)
})

test('Executive Retreat cycles the entire hand and consumes a click and agenda counter to redraw', () => {
  const g = fixture()
  identity(g, 'nbn_the_world_is_yours')
  assert.equal(g.handSize('corp'), 6)
  const rework = add(g, 'rework')
  const returned = add(g, 'corporate_war')
  exercise(g.play(rework), d => pick(d, returned))
  assert.equal(returned.zone, 'deck')
  const retreat = agenda(g, 'executive_retreat')
  exercise(g.score(retreat))
  assert.equal(g.corp.hand.length, 0)
  g.corp.clicks = 2
  use(g, retreat)
  assert.equal(g.corp.clicks, 1)
  assert.equal(g.corp.hand.length, 5)
  assert.equal(retreat.counters.agenda, 0)
  const credits = g.corp.credits
  exercise(g.play(add(g, 'green_level_clearance')))
  assert.equal(g.corp.credits, credits + 2)
  assert.equal(g.corp.hand.length, 6)
})

test('Mandatory Upgrades supports two Government Contracts activations per turn', () => {
  const g = fixture()
  exercise(g.score(agenda(g, 'mandatory_upgrades')))
  const contracts = agenda(g, 'government_contracts')
  exercise(g.score(contracts))
  g.corp.clicks = 3 + g.mod('clicks', g.corp.identity, 'corp')
  g.corp.credits = 0
  use(g, contracts)
  use(g, contracts)
  assert.equal(g.corp.clicks, 0)
  assert.equal(g.corp.credits, 8)
})
