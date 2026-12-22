import assert from 'node:assert/strict'
import test from 'node:test'
import { move } from './driver.ts'
import { deal, until, ready, installed, act, pick, run, targets, endRunner, paid } from './resourceBoard.ts'

test('Valentina can cash in or remove a tag at threat 3', () => {
  for (const answer of ['decline', 'gain', 'remove-tag']) {
    const id = 'valentina_ferreira_carvalho',
      g = deal([], [id, 'jarogniew_mercs'], { corp: { scoredAgenda: 'bellona' } })
    act(g, 'jarogniew_mercs', 'play')
    act(g, id, 'play')
    pick(g, id + '/gain-credits-or-remove-tag', answer)
    ready(g)
    assert.equal(g.runner.tags, Number(answer !== 'remove-tag'))
    assert.equal(g.runner.credits, answer === 'decline' ? 18 : answer === 'gain' ? 20 : 19)
  }
})

// End-to-end interrupt fixtures. A real ambush supplies both effects, so
// using a prevention must still resume the rest of that same access.
function ambush(id: string, trap = 'snare') {
  const g = deal([id], [], { servers: [{ id: 'remote1', root: [trap] }], rigPower: { jarogniew_mercs: 2 } })
  run(g, 'remote1')
  pick(g, trap + '/spring-trap', 'yes')
  return g
}

for (const [id, question, saveHand, cost] of [
  ['biometric_spoofing', 'prevent', 4, 0],
  ['bio_modeled_network', 'prevent-net', 4, 0],
  ['sacrificial_clone', 'prevent-all', 0, 20],
  ['guru_davinder', 'keep', 5, 4],
  ['caldera', 'prevent-net-core', 3, 3],
  ['decoy', 'prevent-tag', 2, 0],
  ['new_angeles_city_hall', 'prevent-tags', 2, 2],
] as const)
  test(id + ' can respond while Snare! resolves', () => {
    for (const yes of [true, false]) {
      const g = ambush(id)
      const amount = id === 'caldera' || id === 'new_angeles_city_hall'
      pick(g, id + '/' + question, amount ? a => a.mode === Number(yes) : yes ? 'yes' : 'no')
      ready(g)
      assert.equal(g.runner.hand.length, yes ? saveHand : id === 'guru_davinder' ? 5 : 2)
      assert.equal(g.runner.credits, 20 - (yes ? cost : 0))
      assert.equal(g.runner.tags, Number(!yes || !['sacrificial_clone', 'decoy', 'new_angeles_city_hall'].includes(id)))
      assert.equal(!!installed(g, id), amount || (id === 'guru_davinder' ? yes : !yes))
    }
  })

test('No One Home can pass or choose to prevent either effect of Snare! or Byte!', () => {
  for (const trap of ['snare', 'byte']) for (const effect of ['pass', 'prevent-tag', 'prevent-net']) {
    const g = ambush('no_one_home', trap)
    pick(g, 'no_one_home/prevent', effect === 'pass' ? 'no' : 'yes')
    assert.equal(g.project('corp').traceBid?.base, effect === 'pass' ? undefined : 0)
    if (effect !== 'pass') {
      move(g, a => a.mode === 0)
      move(g, a => a.mode === 0)
      pick(g, 'no_one_home/effect', effect === 'prevent-tag' ? 'yes' : 'no')
    }
    ready(g)
    assert.equal(g.runner.tags, effect === 'prevent-tag' ? 0 : 1)
    assert.equal(g.runner.hand.length, effect === 'prevent-net' ? 5 : 2)
    assert.equal(g.rig.length, effect === 'pass' ? 1 : 0)
  }
})

for (const id of ['citadel_sanctuary', 'jarogniew_mercs', 'crash_space'])
  test(id + ' answers the meat damage from Prisec independently of the tag', () => {
    for (const yes of [true, false]) {
      const g = ambush(id, 'prisec')
      pick(g, id + '/prevent-meat', id === 'citadel_sanctuary' ? (yes ? 'yes' : 'no') : yes ? '#positive' : '#zero')
      ready(g)
      assert.equal(g.runner.tags, 1)
      assert.equal(g.runner.hand.length, yes ? (id === 'citadel_sanctuary' ? 0 : 5) : 4)
      if (id === 'jarogniew_mercs') assert.equal(installed(g, id).counters.power, yes ? 1 : 2)
      else assert.equal(!!installed(g, id), !yes)
    }
  })

test('Removing a tag offers a discounted install from Thunder Art Gallery', () => {
  for (const answer of targets) {
    const g = deal(['thunder_art_gallery'], ['jarogniew_mercs', 'cleaver'])
    act(g, 'jarogniew_mercs', 'play')
    ready(g)
    move(g, a => /Remove.*tag/.test(a.label))
    pick(g, 'thunder_art_gallery/install-card', answer)
    assert.equal(g.runner.tags, 0)
    assert.equal(g.runner.credits, answer === '#target' ? 16 : 18)
    assert.equal(!!installed(g, 'cleaver'), answer === '#target')
  }
})

test('An empty grip at turn end unloads the chosen Bug Out Bag investment', () => {
  const g = deal([], ['bug_out_bag'], { servers: [{ id: 'remote1', root: ['snare'] }] })
  const bag = act(g, 'bug_out_bag', 'play')
  move(g, a => /^3₡/.test(a.label))
  act(g, 'sure_gamble', 'play')
  run(g, 'remote1')
  pick(g, 'snare/spring-trap', 'yes')
  assert.equal(g.runner.hand.length, 0)
  ready(g)
  endRunner(g)
  assert.equal(g.runner.hand.length, 3)
  assert.equal(bag.zone, 'discard')
})

test('An end-turn Citadel trace can remove the tag from Joshua B', () => {
  const g = deal(['joshua_b', 'citadel_sanctuary'])
  pick(g, 'joshua_b/gain-click', 'yes')
  endRunner(g)
  pick(g, 'joshua_b/gain-click', 'no')
  endRunner(g)
  until(g, () => g.decisionState().choice.choose === 'bid')
  assert.equal(g.runner.tags, 1)
  move(g, a => a.mode === 0)
  move(g, a => a.mode === 1)
  assert.equal(g.runner.tags, 0)
})

test('A Prisec hit funds Clan Vengeance, Frank, First Responders and Synthetic Blood', () => {
  const g = deal(['clan_vengeance', 'officer_frank', 'first_responders', 'synthetic_blood'], [], {
    servers: [{ id: 'remote1', root: ['prisec'] }],
  })
  run(g, 'remote1')
  pick(g, 'prisec/spring-trap', 'yes')
  ready(g)
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.hand.length, 5)
  assert.equal(installed(g, 'clan_vengeance').counters.power, 1)
  act(g, 'first_responders')
  act(g, 'officer_frank')
  act(g, 'clan_vengeance')
  ready(g)
  assert.equal(g.corp.hand.length, 2)
  assert.equal(g.runner.hand.length, 6)
  assert.equal(g.runner.credits, 17)
})

test('Paparazzi prevents Prisec’s meat damage without avoiding its tag', () => {
  const g = ambush('paparazzi', 'prisec')
  ready(g)
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.hand.length, 5)
})

test('Passing on net prevention leaves Vanadis available after the subroutine', () => {
  const g = deal(['no_one_home', 'salvaged_vanadis_armory', 'safety_first'], [], {
    servers: [{ id: 'rd', ice: ['neural_katana'] }],
    corp: { readyIce: 'rd' },
  })
  run(g, 'rd')
  pick(g, 'no_one_home/prevent', 'no')
  const size = g.corp.deck.length
  paid(g, 'salvaged_vanadis_armory')
  ready(g)
  assert.equal(g.corp.deck.length, size - 3)
  assert.equal(g.runner.hand.length, 2)
  endRunner(g)
  ready(g)
  assert.equal(g.runner.hand.length, 3)
})

test('Avoiding a tag with Decoy also triggers Thunder Art Gallery', () => {
  const g = deal(['thunder_art_gallery', 'decoy'], ['jarogniew_mercs', 'cleaver'])
  act(g, 'jarogniew_mercs', 'play')
  pick(g, 'decoy/prevent-tag', 'yes')
  pick(g, 'thunder_art_gallery/install-card', '#target')
  assert.equal(g.runner.tags, 0)
  assert.ok(installed(g, 'cleaver'))
  assert.equal(g.runner.credits, 18)
})
