import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, install, live } from '../rulings/corpRulingsHelpers.ts'
import { opt, target, mode, label, decline, choose, proceed, answer, attack, finish, branch, withCorpCard, during, start, pending } from './roots.ts'

for (const [id, pass, end, cost] of [
  ['giordano_memorial_field', 'yes', 'no', 2], ['k_p_lynn', 'tag', 'end', 0],
  ['manegarm_skunkworks', 'pay', 'end', 5], ['cayambe_grid', 'yes', 'no', 2],
  ['black_level_clearance', 'core', 'jack', 0], ['reboot_rasmin_bridger', 'pay', 'resolve', 1],
] as const) test(id + ' preserves the decision between paying and leaving the server', () => {
  for (const result of id === 'manegarm_skunkworks' ? [pass, end, 'click'] : [pass, end]) {
    const g = fixture(true), root = live(g, id)
    if (id === 'giordano_memorial_field') g.addToScore(add(g, 'hostile_takeover'), 'runner')
    install(g, 'ice_wall', root.server).counters.advancement = 1
    attack(g, root)
    branch(g, root, result)
    finish(g)
    assert.equal(g.runner.credits, 5 - (result === pass ? cost : 0))
    assert.equal(g.runner.tags, +(result === 'tag'))
    assert.equal(g.runner.core, +(result === 'core'))
    assert.equal(g.runner.clicks, result === 'click' ? 1 : 3)
    assert.equal(g.project('runner').log.includes('Access ' + root.card.title), result !== end)
    if (result === 'jack') assert.deepEqual([root.zone, g.corp.credits, g.corp.hand.length], ['discard', 10, 6])
  }
})

test('Anoetic Void ends the run after paying exactly two credits and two HQ cards', () => {
  for (const fire of [true, false]) {
    const g = fixture(true), root = live(g, 'anoetic_void'), cost = g.corp.hand.slice(0, 2)
    attack(g, root)
    answer(g, root, opt(fire))
    assert.equal(g.corp.credits, fire ? 3 : 5)
    if (fire) for (const p of cost) answer(g, root, target(p))
    finish(g)
    assert.equal(g.corp.credits, fire ? 3 : 5)
    for (const p of cost) assert.equal(g.corp.discard.includes(p), fire)
    assert.equal(!!g.flags.success, !fire)
  }
})

for (const id of ['ganked', 'the_twins', 'code_replicator', 'letheia_nisei', 'midori', 'mitra_aman'])
  test(id + ' preserves repeated, swapped and declined ice encounters', () => {
    const retreat = ['code_replicator', 'letheia_nisei', 'midori'].includes(id)
    for (const result of ['skip', 'use', ...(retreat ? ['jack'] : id === 'mitra_aman' ? ['credits'] : [])]) {
      const g = fixture(true), root = live(g, id)
      const ice = live(g, 'tithe', root.server), copy = add(g, 'tithe')
      attack(g, root)
      if (id === 'letheia_nisei') {
        while (!g.project(g.actingSeat).psiBid) choose(g, a => a.kind === 'continue')
        choose(g, mode(1))
        choose(g, mode(0))
      }
      if (['mitra_aman', 'letheia_nisei', 'code_replicator'].includes(id)) answer(g, root, opt(result !== 'skip'))
      if (['ganked', 'the_twins', 'midori'].includes(id) || id === 'mitra_aman' && pending(g, root, 'replacement-ice'))
        answer(g, root, result === 'skip' || result === 'credits' ? decline : target(id === 'ganked' ? ice : copy))
      if (retreat && pending(g, root, 'jack-out')) answer(g, root, opt(result === 'jack'))
      finish(g)
      if (id === 'midori') assert.equal(!!g.flags.success, result !== 'jack')
      const swap = ['midori', 'mitra_aman'].includes(id) && ['use', 'jack'].includes(result)
      assert.equal(ice.zone, swap ? 'hand' : 'installed')
      assert.equal(g.runner.hand.length, swap ? 5 : result === 'use' ? 3 : 4)
      assert.equal(g.corp.discard.includes(copy), result === 'use' && id === 'the_twins')
      assert.equal(root.zone === 'discard', !['midori', 'the_twins'].includes(id) && result !== 'skip')
    }
  })

for (const id of ['nanisivik_grid', 'zato_city_grid']) test(id + ' resolves only the selected printed subroutine', () => {
  for (const sub of [-1, 0, 1]) {
    const g = fixture(true), root = live(g, id)
    const zato = id === 'zato_city_grid'
    const ice = zato ? live(g, 'tithe', root.server) : add(g, 'tithe', 'discard')
    if (!zato) ice.faceup = false
    attack(g, root)
    if (!zato) answer(g, root, sub === -1 ? decline : target(ice))
    if (zato || pending(g, root, 'subroutine-to-fire')) branch(g, root, sub > 0 ? '#positive' : '#zero')
    if (zato) answer(g, root, opt(sub !== -1))
    finish(g)
    assert.equal(g.corp.credits, 5 + +(sub === 1 || sub === -1 && zato))
    assert.equal(g.runner.hand.length, 5 - +(sub === 0 || sub === -1 && zato))
    if (zato) assert.equal(ice.zone === 'discard', sub !== -1)
    else assert.equal(!!ice.faceup, sub !== -1)
  }
})

test('Daruma trades a selected root card for a card from HQ and offers to jack out', () => {
  for (const result of ['skip', 'continue', 'jack']) {
    const g = fixture(true), root = live(g, 'daruma')
    const old = install(g, 'pad_campaign', root.server), replacement = add(g, 'hostile_takeover')
    install(g, 'defense_construct', root.server)
    attack(g, root)
    answer(g, root, opt(result !== 'skip'))
    if (pending(g, root, 'root')) {
      answer(g, root, target(old))
      answer(g, root, target(replacement))
      answer(g, root, opt(result === 'jack'))
    }
    assert.equal(old.zone, result === 'skip' ? 'installed' : 'hand')
    assert.equal(replacement.zone, result === 'skip' ? 'hand' : 'installed')
    assert.equal(!!g.run, result !== 'jack')
    if (result === 'skip') {
      proceed(g)
      assert.ok(g.run?.successful)
    }
  }
})

test('Nihongai Grid may decline the look, keep the order, or swap a specific pair', () => {
  for (const result of ['skip', 'look', 'swap']) {
    const g = fixture(true), root = live(g, 'nihongai_grid')
    const rd = g.corp.deck[2], hq = g.corp.hand[0]
    attack(g, root)
    answer(g, root, opt(result !== 'skip'))
    if (pending(g, root, 'rd')) answer(g, root, result === 'look' ? decline : target(rd))
    if (pending(g, root, 'hq')) answer(g, root, target(hq))
    finish(g)
    assert.equal(g.corp.deck[2], result === 'swap' ? hq : rd)
    assert.ok(g.corp.hand.includes(result === 'swap' ? rd : hq))
  }
})

test('The Sisters can hide an unrezzed card atop R&D before the breach', () => {
  for (const hide of [true, false]) {
    const g = fixture(true), root = live(g, 'reboot_the_sisters')
    const p = install(g, 'project_atlas', root.server)
    attack(g, root)
    answer(g, root, hide ? target(p) : decline)
    assert.equal(g.corp.deck[0] === p, hide)
    assert.equal(p.zone, hide ? 'deck' : 'installed')
  }
})

for (const id of ['anson_rose', 'brasilia_government_grid']) test(id + ' can strengthen ice when rezzed during a run', () => {
  for (const yes of [true, false]) {
    const g = fixture(true), root = live(g, id)
    root.counters.advancement = 2
    const far = live(g, 'tithe', 'hq'), ice = install(g, 'ice_wall', root.server)
    attack(g, root)
    during(g, a => a.kind === 'rez' && a.card === ice.uid)
    answer(g, root, id === 'anson_rose' ? mode(2 * +yes) : yes ? target(far) : decline)
    assert.equal(g.strength(ice), 1 + (yes ? id === 'anson_rose' ? 2 : 3 : 0))
    assert.equal(!!far.rezzed, !yes || id === 'anson_rose')
  }
})

test('Awakening Center may decline to interrupt this run with a hosted bioroid', () => {
  const g = fixture(true), root = live(g, 'awakening_center')
  const ice = install(g, 'viktor_1_0', 'host/' + root.uid)
  attack(g, root)
  answer(g, root, decline)
  finish(g)
  assert.ok(ice.host === root && !ice.rezzed)
  assert.ok(g.flags.success)
})

test('Mumbad City Grid can exchange the just-passed ice or leave the order unchanged', () => {
  for (const swap of [true, false]) {
    const g = fixture(true), root = live(g, 'mumbad_city_grid')
    const inner = live(g, 'tithe', root.server), outer = live(g, 'tithe', root.server)
    attack(g, root)
    answer(g, root, swap ? target(inner) : decline)
    assert.equal(g.servers.find(s => s.id === root.server)!.ice[0], swap ? outer : inner)
  }
})

for (const id of ['mercia_b4ll4rd', 'isaac_liberdade']) test(id + ' can decline to add ice or counters at turn end', () => {
  const g = fixture(true), root = live(g, id, 'hq')
  const ice = install(g, 'ice_wall', 'rd')
  while (g.corp.hand.length > 3) g.move(g.corp.hand[0], 'discard')
  const spare = add(g, 'ice_wall')
  start(g)
  for (let i = 0; i < 3; i++) choose(g, a => a.kind === 'credit')
  choose(g, a => a.kind === 'end-turn')
  if (id === 'isaac_liberdade') choose(g, label(/^R&D/))
  answer(g, root, decline)
  proceed(g)
  assert.equal(g.active, 'runner')
  assert.equal(g.corp.hand.length, 5)
  assert.equal(spare.zone, 'hand')
  assert.equal(root.server, id === 'isaac_liberdade' ? 'rd' : 'hq')
  assert.ok(!ice.counters.advancement)
})

test('Port Anson requires an installed program before a jack out completes', () => {
  const g = fixture(true), root = live(g, 'port_anson_grid')
  const keep = install(g, 'cleaver'), lost = install(g, 'cleaver')
  attack(g, root)
  during(g, a => a.kind === 'jack-out')
  answer(g, root, target(lost))
  finish(g)
  assert.deepEqual([keep.zone, lost.zone], ['installed', 'discard'])
})

for (const id of ['keegan_lane', 'defense_construct', 'helheim_servers', 'perfect_recall'])
  test(id + ' selects a copy in a Corp paid window during the run', () => {
    for (const card of id === 'perfect_recall' ? ['pad_campaign', 'project_atlas'] : ['pad_campaign']) {
      const g = fixture(true), root = live(g, id, 'archives')
      const pick = add(g, card), old = add(g, 'ice_wall', 'discard')
      old.faceup = add(g, 'palisade', 'discard').faceup = false
      root.counters.advancement = 1
      const ice = live(g, 'tithe', 'archives')
      live(g, 'tithe', 'archives')
      const rig = install(g, 'cleaver')
      install(g, 'leech')
      g.runner.tags = 1
      g.apply('corp', 'stop/approach-ice/always')
      attack(g, root)
      during(g, a => a.kind === 'ability' && a.card === root.uid)
      if (id === 'keegan_lane') {
        answer(g, root, target(rig))
        assert.deepEqual([rig.zone, root.zone, g.runner.tags], ['discard', 'discard', 0])
      } else if (id === 'defense_construct') {
        answer(g, root, target(old))
        assert.equal(old.zone, 'hand')
      } else if (id === 'perfect_recall') {
        answer(g, root, target(pick))
        assert.equal(g.run?.protectedTitles?.get(card), root.id)
      } else {
        const strength = g.strength(ice)
        answer(g, root, target(pick))
        assert.deepEqual([pick.zone, g.strength(ice)], ['discard', strength + 2])
      }
    }
  })

test('Tyr’s Hand may stay unrezzed, allow a paid break or protect either chosen arrow', () => {
  for (const result of ['skip', 'allow', 'block', 'first']) {
    const g = fixture(true), root = install(g, 'tyrs_hand', 'new')
    live(g, 'viktor_1_0', root.server)
    attack(g, root)
    during(g, a => a.kind === 'runner-ability')
    const index = result === 'first' ? 0 : 1, blocked = result === 'first' || result === 'block'
    choose(g, a => a.subIndex === index)
    answer(g, root, opt(result !== 'skip'))
    assert.equal(!!root.rezzed, result !== 'skip')
    if (result !== 'skip') branch(g, root, blocked ? index ? '#positive' : '#zero' : 'decline')
    assert.equal(g.runner.clicks, 2)
    assert.equal(g.run!.subs[index].broken, !blocked)
    assert.equal(root.zone === 'discard', blocked)
  }
})

test('Will-o’-the-Wisp can bottom the selected breaker that paid during this run', () => {
  for (const spend of [true, false]) {
    const g = withCorpCard('will_o_the_wisp')
    const root = live(g, 'will_o_the_wisp')
    const pair = [install(g, 'corroder'), install(g, 'cleaver')]
    for (let i = 0; i < 2; i++) live(g, 'ice_wall', root.server)
    attack(g, root)
    for (const breaker of pair)
      during(g, a => !!a.breakQuote && a.card === breaker.uid)
    answer(g, root, opt(spend))
    assert.equal(root.zone === 'discard', spend)
    if (spend) answer(g, root, target(pair[0]))
    finish(g)
    assert.equal(g.runner.deck.at(-1) === pair[0], spend)
    assert.equal(pair[1].zone, 'installed')
    assert.equal(root.zone === 'discard', spend)
  }
})

test('Marcus Batty keeps its activation source separate from the ice supplying the arrow', () => {
  for (const index of [0, 1]) {
    const g = fixture(true), root = live(g, 'marcus_batty', 'archives')
    const ice = live(g, 'tithe', 'archives')
    live(g, 'ice_wall', 'archives')
    g.apply('corp', 'stop/approach-ice/always')
    attack(g, root)
    during(g, a => a.kind === 'ability' && a.card === root.uid)
    choose(g, mode(1))
    choose(g, mode(0))
    answer(g, root, target(ice))
    const credits = g.corp.credits
    choose(g, mode(index))
    assert.deepEqual([root.zone, ice.zone], ['discard', 'installed'])
    assert.deepEqual([g.runner.hand.length, g.corp.credits], [4 + index, credits + index])
  }
})
