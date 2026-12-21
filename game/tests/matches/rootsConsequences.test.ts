import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, install, live } from '../rulings/corpRulingsHelpers.ts'
import { actions } from './driver.ts'
import { target, mode, label, choose, proceed, attack, finish, withCorpCard, during, start } from './roots.ts'

for (const [id, damage, tags, loss, gain] of [
  ['esca', 0, 0, 1, 0], ['shock', 1, 0, 0, 0], ['breached_dome', 1, 0, 0, 0], ['chekist_scion', 0, 4, 0, 0], ['false_flag', 0, 1, 0, 0],
  ['gene_splicer', 3, 0, 0, 0], ['urtica_cipher', 5, 0, 0, 0], ['honeyfarm', 0, 0, 1, 0],
  ['product_placement', 0, 0, 0, 2], ['forced_connection', 0, 2, 0, 0],
] as const) test(id + ' fires on access even though the Corp leaves it unrezzed', () => {
  const g = fixture(true), root = install(g, id, 'new'), top = g.runner.deck[0]
  if (['chekist_scion', 'false_flag', 'gene_splicer', 'urtica_cipher'].includes(id)) root.counters.advancement = 3
  attack(g, root)
  finish(g)
  assert.deepEqual([g.runner.hand.length, g.runner.tags, g.runner.credits, g.corp.credits],
    [5 - damage, tags, 5 - loss, 5 + gain])
  if (id === 'breached_dome') assert.ok(g.runner.discard.includes(top))
})

for (const id of ['chairman_hiro', 'director_haas', 'the_board', 'victoria_jenkins'])
  test(id + ' enters the Runner score area when trashed during access', () => {
    const g = fixture(true), root = install(g, id, 'new')
    g.runner.credits = 15
    attack(g, root)
    during(g, a => a.access === 'trash')
    finish(g)
    assert.ok(g.runner.scored.includes(root))
    assert.equal(g.runner.points, 2)
    assert.equal(g.runner.credits, 15 - Number(root.card.trash))
  })

for (const [id, damage, bp, gain, click, tags] of [
  ['hostile_architecture', 2, 0, 0, 0, 0], ['hostile_infrastructure', 1, 0, 0, 0, 0],
  ['illegal_arms_factory', 0, 1, 0, 0, 0], ['ronald_five', 0, 0, 0, 1, 0],
  ['public_access_plaza', 0, 0, 0, 0, 1], ['yakov_erikovich_avdakov', 0, 0, 2, 0, 0],
] as const) test(id + ' responds to its own trash during access', () => {
  const g = fixture(true), root = live(g, id)
  g.runner.credits = 15
  if (id === 'public_access_plaza') g.move(add(g, 'project_atlas'), 'scored')
  attack(g, root)
  during(g, a => a.access === 'trash')
  finish(g)
  assert.equal(root.zone, 'discard')
  assert.deepEqual([g.runner.hand.length, g.corp.badPub, g.corp.credits, g.runner.clicks, g.runner.tags],
    [5 - damage, bp, 5 + gain, 3 - click, tags])
})

for (const [id, damage, gain] of [
  ['tiered_subscription', 0, 1], ['dedicated_response_team', 2, 0],
  ['hokusai_grid', 1, 0], ['drone_screen', 1, 0], ['manta_grid', 0, 0], ['embolus', 0, 0],
] as const) test(id + ' resolves on a successful run without a trash', () => {
  const g = fixture(true), root = live(g, id)
  g.runner.tags = 1
  if (id === 'embolus') root.counters.power = 2
  attack(g, root)
  finish(g)
  assert.deepEqual([g.runner.hand.length, g.corp.credits], [5 - damage, 5 + gain])
  if (id === 'manta_grid') assert.equal(g.flags.nextClicks, 1)
  if (id === 'embolus') assert.equal(root.counters.power, 1)
})

test('Psychic Field fires on both a physical access and an exposure from Infiltration', () => {
  for (const expose of [true, false]) {
    const g = fixture(true), root = install(g, 'psychic_field', 'new')
    if (expose) {
      const event = add(g, 'infiltration')
      g.active = 'runner'
      start(g)
      choose(g, target(event))
      choose(g, label(/expose/i))
      assert.equal(g.runner.credits, 5)
      if (actions(g).some(target(root))) choose(g, target(root))
    } else attack(g, root)
    during(g, mode(1))
    choose(g, mode(0))
    finish(g)
    assert.equal(g.runner.hand.length, 0)
  }
})

test('Caprice stops a steal, and both secret-bid observers see the different bids', () => {
  const g = fixture(true), root = live(g, 'caprice_nisei')
  const agenda = install(g, 'project_atlas', root.server)
  live(g, 'fumiko_yamamori')
  live(g, 'hyoubu_research_facility')
  attack(g, root)
  during(g, mode(2))
  choose(g, mode(0))
  choose(g, label(/Hyoubu/))
  finish(g)
  assert.equal(g.corp.credits, 5)
  assert.equal(g.runner.hand.length, 4)
  assert.equal(agenda.zone, 'installed')
})

test('Ash protects an unrezzed agenda through a successful trace', () => {
  const g = fixture(true), root = live(g, 'ash_2x3zb9cy')
  const agenda = install(g, 'project_atlas', root.server)
  attack(g, root)
  finish(g)
  assert.equal(agenda.zone, 'installed')
})

test('Bernice tags the runner on success and trashes herself on losing the trace', () => {
  for (const boost of [0, 5]) {
    const g = fixture(true), root = live(g, 'bernice_mai')
    live(g, 'aryabhata_tech')
    live(g, 'chilo_city_grid', root.server)
    attack(g, root)
    during(g, mode(0))
    choose(g, mode(boost))
    if (!boost) { choose(g, label(/ChiLo/)); choose(g, target(root)) }
    proceed(g)
    if (actions(g).some(target(root))) choose(g, target(root))
    finish(g)
    assert.deepEqual([g.runner.tags, g.runner.credits, g.corp.credits, root.zone],
      boost ? [0, 0, 5, 'discard'] : [2, 4, 6, 'installed'])
  }
})
test('Sundew keeps its income unless the first click runs its own server', () => {
  for (const own of [true, false]) {
    const g = withCorpCard('sundew'), root = live(g, 'sundew'), pad = install(g, 'pad_campaign', 'new')
    attack(g, own ? root : pad)
    finish(g)
    assert.equal(g.corp.credits, own ? 5 : 7)
  }
})
