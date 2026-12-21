import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, install, live } from '../rulings/corpRulingsHelpers.ts'
import { actions } from './driver.ts'
import { opt, target, mode, label, decline, choose, answer, attack, finish, begin, branch, withCorpCard, rezRoot, use, during, start, pending } from './roots.ts'

test('Allele trades one copy from HQ for one copy from Archives', () => {
  const g = fixture(true), root = live(g, 'allele_repression')
  const from = add(g, 'ice_wall'), to = add(g, 'palisade', 'discard')
  add(g, 'ice_wall', 'discard')
  root.counters.advancement = 1
  start(g)
  use(g, root)
  answer(g, root, target(from))
  answer(g, root, target(to))
  finish(g)
  assert.deepEqual([from.zone, to.zone, root.zone], ['discard', 'hand', 'discard'])
})

test('Spin Doctor can recycle one of two targets and decline the remaining slot', () => {
  const g = fixture(true), root = live(g, 'spin_doctor')
  const chosen = add(g, 'ice_wall', 'discard'), other = add(g, 'ice_wall', 'discard')
  start(g)
  use(g, root)
  answer(g, root, target(chosen))
  if (pending(g, root, 'recycle')) answer(g, root, decline)
  finish(g)
  assert.deepEqual([chosen.zone, other.zone, root.zone], ['deck', 'discard', 'other'])
})

test('Shannon draws from the bottom, then chooses an agenda from Archives without shuffling', () => {
  const g = fixture(true), root = live(g, 'shannon_claire')
  const agenda = add(g, 'project_atlas', 'discard'), bottom = g.corp.deck.at(-1)!
  add(g, 'priority_requisition', 'discard')
  start(g)
  use(g, root, /draw/i)
  finish(g)
  assert.equal(bottom.zone, 'hand')
  const top = g.corp.deck[0].uid
  use(g, root, /trash/i)
  branch(g, root, 'archives')
  answer(g, root, a => target(agenda)(a) || decline(a))
  finish(g)
  assert.equal(g.corp.deck.at(-1), agenda)
  assert.equal(g.corp.deck[0].uid, top)
})

test('Mumbad City Hall can play Consulting Visit out of R&D', () => {
  const g = fixture(true), root = live(g, 'mumbad_city_hall')
  const op = add(g, 'consulting_visit', 'deck'), take = add(g, 'beanstalk_royalties', 'deck')
  add(g, 'ice_wall', 'deck')
  start(g)
  use(g, root)
  answer(g, root, target(op))
  assert.ok(!g.corp.deck.includes(op))
  choose(g, target(take))
  finish(g)
  assert.deepEqual([op.zone, take.zone, g.corp.credits], ['discard', 'discard', 8 - Number(op.card.cost)])
})

for (const id of ['la_costa_grid', 'cayambe_grid']) test(id + ' advances the chosen card of two only', () => {
  const g = fixture(true), root = live(g, id)
  const targetCard = install(g, id === 'la_costa_grid' ? 'project_atlas' : 'ice_wall', root.server)
  const other = install(g, id === 'la_costa_grid' ? 'perfect_recall' : 'palisade', root.server)
  begin(g)
  answer(g, root, target(targetCard))
  finish(g)
  assert.equal(targetCard.counters.advancement, 1)
  assert.equal(other.counters.advancement || 0, 0)
})

for (const id of ['mercia_b4ll4rd', 'isaac_liberdade', 'adrian_seis', 'vovo_ozetti'])
  test(id + ' moves to R&D at the end of the turn', () => {
    const g = fixture(true), root = live(g, id, 'hq'), ice = install(g, 'ice_wall', 'rd')
    while (g.corp.hand.length > 3) g.move(g.corp.hand[0], 'discard')
    const spare = add(g, 'palisade')
    start(g)
    for (let i = 0; i < 3; i++) choose(g, a => a.kind === 'credit')
    choose(g, a => a.kind === 'end-turn')
    if (id === 'mercia_b4ll4rd') answer(g, root, target(spare))
    if (actions(g).some(label(/^R&D/))) choose(g, label(/^R&D/))
    if (g.decisionState().choice.choose === 'install-replacement') choose(g, decline)
    if (id === 'isaac_liberdade') answer(g, root, target(ice))
    finish(g)
    assert.equal(root.server, 'rd')
    assert.equal(spare.zone, id === 'mercia_b4ll4rd' ? 'installed' : 'hand')
    assert.equal(ice.counters.advancement || 0, +(id === 'isaac_liberdade'))
  })

test('Adrian hides only himself on a tie and only the agenda on different bids', () => {
  for (const tie of [true, false]) {
    const g = fixture(true), root = live(g, 'adrian_seis'), agenda = install(g, 'project_atlas', root.server)
    attack(g, root)
    during(g, mode(tie ? 0 : 1))
    choose(g, mode(0))
    if (tie) during(g, a => a.access === 'steal')
    else during(g, a => a.access === 'trash')
    finish(g)
    assert.equal(root.zone, tie ? 'installed' : 'discard')
    assert.equal(g.runner.scored.includes(agenda), tie)
  }
})

test('The Corp can conceal the reverse chosen for Project Genesis at setup', () => {
  const g = withCorpCard('reboot_project_genesis')
  choose(g, a => a.id === 'reboot_cocytus')
  assert.equal(g.corp.hand.length, 5)
  assert.ok(!JSON.stringify(g.project('runner')).includes('reboot_cocytus'))
})

test('Overseer can stop paying after the first of three cards trashed from HQ', () => {
  const g = fixture(true), root = live(g, 'overseer_matrix', 'hq'), clan = install(g, 'clan_vengeance')
  clan.counters.power = 3
  g.active = 'runner'
  start(g)
  use(g, clan)
  answer(g, root, opt(true))
  branch(g, root, 'skip-trashes')
  assert.deepEqual([g.runner.tags, g.corp.credits], [1, 4])
  finish(g)
  assert.deepEqual([g.corp.hand.length, g.runner.tags, g.corp.credits], [2, 1, 4])
})

test('A sponsored rez through Quarantine System can be reversed with Test Ground', () => {
  const g = fixture(true), quarantine = live(g, 'quarantine_system'), root = live(g, 'test_ground')
  const ice = install(g, 'palisade', 'rd'), agenda = add(g, 'project_atlas')
  root.counters.advancement = 1
  g.move(agenda, 'scored')
  start(g)
  use(g, quarantine)
  if (actions(g).some(target(agenda))) choose(g, target(agenda))
  answer(g, quarantine, target(ice))
  finish(g)
  assert.ok(ice.rezzed)
  assert.deepEqual([g.corp.points, g.corp.credits], [0, 5])
  use(g, root)
  answer(g, root, target(ice))
  finish(g)
  assert.ok(!ice.rezzed && quarantine.rezzed)
})

test('Awakening Center loses the discounted bioroid at the end of the run', () => {
  const g = fixture(true), root = live(g, 'awakening_center')
  const ice = install(g, 'viktor_1_0', 'host/' + root.uid)
  attack(g, root)
  answer(g, root, target(ice))
  finish(g)
  assert.deepEqual([ice.zone, g.corp.credits, g.runner.core], ['discard', 5, 1])
})

test('Broadcast Square prevents bad publicity taken on rez', () => {
  const g = fixture(true), root = install(g, 'reality_threedee', 'new')
  live(g, 'broadcast_square')
  start(g)
  rezRoot(g, root)
  finish(g)
  assert.ok(root.rezzed)
  assert.equal(g.corp.badPub, 0)
})

test('CSR Campaign may take or pass an extra draw before the mandatory one', () => {
  for (const draw of [true, false]) {
    const g = fixture(true)
    live(g, 'csr_campaign')
    begin(g)
    choose(g, opt(draw))
    finish(g)
    assert.equal(g.corp.hand.length, draw ? 7 : 6)
  }
})
