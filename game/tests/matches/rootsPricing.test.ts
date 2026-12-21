import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, install, live } from '../rulings/corpRulingsHelpers.ts'
import { actions, move } from './driver.ts'
import { target, mode, decline, choose, attack, finish, start, during } from './roots.ts'

for (const [id, amount] of [['dedicated_server', 2], ['mumba_temple', 2], ['the_root', 3]] as const)
  test(id + ' recurring credits can pay the entire rez with an empty pool', () => {
    const g = fixture(true), card = install(g, id, 'new'), ice = install(g, 'ice_wall', card.server)
    g.corp.credits = Number(card.card.cost)
    g.apply('corp', 'stop/approach-ice/always')
    attack(g, card)
    during(g, a => a.kind === 'rez' && a.card === card.uid)
    assert.equal(card.counters.credit, amount)
    assert.equal(g.money('corp', 'rez', ice), amount)
    during(g, a => a.kind === 'rez' && a.card === ice.uid)
    finish(g)
    assert.deepEqual([g.corp.credits, card.counters.credit, ice.rezzed], [0, amount - 1, true])
  })

for (const id of ['net_police', 'primary_transmission_dish']) test(id + ' can fund an otherwise losing trace', () => {
  const g = fixture(true), source = install(g, id, 'new')
  install(g, 'access_to_globalsec')
  const trap = install(g, 'forced_connection', 'new')
  install(g, 'tithe', trap.server)
  g.apply('corp', 'stop/approach-ice/always')
  g.corp.credits = Number(source.card.cost)
  attack(g, trap)
  during(g, a => a.kind === 'rez' && a.card === source.uid)
  assert.equal(source.counters.credit, id === 'net_police' ? 1 : 3)
  assert.equal(g.money('corp', 'trace', trap), source.counters.credit)
  during(g, mode(1))
  choose(g, mode(2))
  finish(g)
  assert.deepEqual([g.runner.tags, g.corp.credits, source.counters.credit], [2, 0, id === 'net_police' ? 0 : 2])
})

for (const id of ['watchdog', 'brain_taping_warehouse']) test(id + ' discounts a bioroid rez at approach', () => {
  const g = fixture(true), root = live(g, id), ice = install(g, 'eli_1_0', root.server)
  g.runner.tags = 2
  attack(g, root)
  during(g, a => a.kind === 'rez' && a.card === ice.uid)
  finish(g)
  assert.equal(g.corp.credits, id === 'watchdog' ? 4 : 5)
  assert.ok(ice.rezzed)
})

test('A stacked RecStudio and Encryption Protocol charge for both hosted cards', () => {
  const g = fixture(true), root = live(g, 'full_immersion_recstudio')
  live(g, 'encryption_protocol')
  g.runner.credits = 20
  g.move(g.corp.hand[0], 'discard')
  const pad = add(g, 'pad_campaign'), agenda = add(g, 'project_atlas')
  start(g)
  for (const card of [pad, agenda]) {
    const host = actions(g).find(a => a.card === card.uid && a.server === 'host/' + root.uid)
    assert.ok(host)
    move(g, host)
  }
  assert.ok(pad.host === root && agenda.host === root)
  choose(g, a => a.kind === 'credit')
  choose(g, a => a.kind === 'end-turn')
  finish(g)
  choose(g, a => a.kind === 'run' && a.server === root.server)
  during(g, a => a.access === 'trash')
  finish(g)
  assert.deepEqual([g.runner.credits, pad.zone, agenda.zone], [20 - Number(root.card.trash) - 7, 'discard', 'discard'])
})

test('Docklands taxes only the first Runner install of the turn', () => {
  const g = fixture(true), root = live(g, 'docklands_crackdown')
  root.counters.power = 2
  const first = add(g, 'leech'), second = add(g, 'mimic')
  g.active = 'runner'
  g.runner.credits = 12
  start(g)
  choose(g, target(first))
  assert.equal(g.runner.credits, 10 - Number(first.card.cost))
  choose(g, target(second))
  finish(g)
  assert.equal(g.runner.credits, 10 - Number(first.card.cost) - Number(second.card.cost))
})

test('Sandburg adds two boosts to the cost of breaking Ice Wall with Corroder at fifteen credits', () => {
  const g = fixture(true), root = live(g, 'sandburg'), ice = live(g, 'ice_wall', root.server)
  const breaker = install(g, 'corroder')
  g.corp.credits = 15
  attack(g, root)
  while (!actions(g).some(a => a.breakQuote)) choose(g, a => a.kind === 'continue')
  const offer = actions(g).find(a => a.card === breaker.uid && !!a.breakQuote)!
  assert.equal(offer.breakQuote!.boost, 2)
  move(g, offer, { breakPlan: { ice: ice.uid, subs: [0] } })
  finish(g)
  assert.deepEqual([g.strength(ice), g.runner.credits], [4, 2])
})

test('Cybersand pays the install tax on the second ice from its reserve', () => {
  const g = fixture(true), root = live(g, 'cybersand_harvester')
  live(g, 'ice_wall', 'hq')
  const second = add(g, 'palisade')
  g.corp.credits = 0
  start(g)
  assert.equal(root.counters.credit, 2)
  assert.equal(g.money('corp', 'install', second), 2)
  choose(g, a => a.card === second.uid && a.server === 'hq')
  choose(g, decline)
  finish(g)
  assert.deepEqual([second.server, root.counters.credit, g.corp.credits], ['hq', 1, 0])
})

test('Lady Liberty replaces an existing region without removing nonregions', () => {
  const g = fixture(true), grid = live(g, 'hokusai_grid')
  const other = live(g, 'perfect_recall', grid.server), card = add(g, 'lady_liberty')
  start(g)
  choose(g, a => a.card === card.uid && a.server === grid.server)
  if (g.decisionState().choice.choose === 'install-replacement') choose(g, decline)
  finish(g)
  assert.deepEqual([card.zone, grid.zone, other.zone], ['installed', 'discard', 'installed'])
})

for (const id of ['plutus', 'corporate_town', 'ibrahim_salem'])
  test(id + ' cannot be rezzed when its additional cost cannot be paid', () => {
    const g = fixture(true), root = install(g, id, 'new')
    g.corp.credits = 20
    while (g.corp.hand.length > 1) g.move(g.corp.hand[0], 'discard')
    start(g)
    assert.ok(!actions(g).some(target(root)))
    assert.equal(g.corp.hand.length, 2)
    choose(g, a => a.kind === 'draw')
    finish(g)
    assert.equal(actions(g).some(target(root)), id === 'plutus')
  })
