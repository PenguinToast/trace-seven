import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, install, live } from '../rulings/corpRulingsHelpers.ts'
import { actions, ruleAt } from './driver.ts'
import { opt, target, mode, label, decline, choose, answer, finish, begin, branch, pending } from './roots.ts'

for (const [id, credit, draw, damage, trash] of [
  ['rashida_jaheem', 3, 3, 0, true], ['reaper_function', 0, 0, 2, true], ['clearinghouse', 0, 0, 2, true],
  ['charlotte_cacador', 4, 1, 0, false], ['idiosyncresis', 6, 0, 0, true], ['luana_campos', 3, 1, 0, false],
  ['embolus', -1, 0, 0, false], ['sensie_actors_union', 0, 2, 0, false], ['siu', 0, 0, 0, true],
  ['kuwinda_k4h1u3', 0, 0, 1, true], ['personalized_portal', 3, 0, 0, false],
] as const) test(id + ' turn-start choice resolves before exactly one mandatory draw', () => {
  for (const accept of [true, false]) {
    const g = fixture(true), root = live(g, id), bottom = g.corp.hand[0]
    g.corp.badPub = 1
    if (['clearinghouse', 'idiosyncresis', 'charlotte_cacador'].includes(id)) root.counters.advancement = 2
    if (id === 'kuwinda_k4h1u3') root.counters.power = 2
    begin(g)
    answer(g, root, opt(accept))
    if (id === 'sensie_actors_union' && pending(g, root, 'return')) answer(g, root, target(bottom))
    finish(g)
    assert.equal(g.corp.credits, 5 + (accept ? credit : 0))
    assert.equal(g.corp.hand.length, 6 + (accept ? draw : 0))
    assert.equal(g.runner.hand.length, 5 + +(id === 'personalized_portal') - (accept ? damage : 0))
    assert.equal(root.zone, accept && trash ? 'discard' : 'installed')
    if (id === 'idiosyncresis') assert.equal(g.runner.credits, accept ? 1 : 5)
    if (id === 'siu') assert.equal(g.runner.tags, +accept)
    if (id === 'embolus') assert.equal(root.counters.power || 0, +accept)
    if (id === 'luana_campos') assert.equal(g.corp.badPub, +!accept)
    if (id === 'sensie_actors_union') assert.equal(g.corp.deck.at(-1) === bottom, accept)
  }
})

for (const id of ['clone_suffrage_movement', 'plutus', 'museum_of_history', 'corporate_town',
  'svyatogor_excavator', 'early_premiere', 'executive_boot_camp', 'api_s_keeper_isobel']) {
  test(id + ' may decline or use the selected turn-start target', () => {
    for (const use of [true, false]) {
      const g = fixture(true), root = live(g, id)
      const op = add(g, 'hedge_fund', 'discard'), ramp = install(g, 'project_junebug', 'new')
      const pad = install(g, 'pad_campaign', 'new'), rig = install(g, 'daily_casts')
      ramp.counters.advancement = 1
      const pick = id === 'corporate_town' ? rig : id === 'executive_boot_camp' ? pad :
        ['svyatogor_excavator', 'early_premiere', 'api_s_keeper_isobel'].includes(id) ? ramp : op
      begin(g)
      answer(g, root, use ? target(pick) : decline)
      finish(g)
      assert.equal(g.corp.discard.includes(op), !use || pick !== op)
      assert.equal(rig.zone === 'discard', use && id === 'corporate_town')
      assert.equal(ramp.zone === 'discard', use && id === 'svyatogor_excavator')
      if (id === 'executive_boot_camp') assert.ok(!ramp.rezzed)
      assert.equal(!!pad.rezzed, use && id === 'executive_boot_camp')
      if (id === 'early_premiere' || id === 'api_s_keeper_isobel')
        assert.equal(ramp.counters.advancement || 0, 1 + (use ? id === 'early_premiere' ? 1 : -1 : 0))
      if (id === 'clone_suffrage_movement') assert.equal(g.corp.hand.includes(op), use)
      if (id === 'plutus') assert.equal(g.corp.credits, use ? 9 : 5)
    }
  })
}

for (const id of ['gaslight', 'tech_startup']) test(id + ' may skip, search without finding, or take a selected card', () => {
  for (const result of ['skip', 'fail', 'take']) {
    const g = fixture(true), root = live(g, id)
    const take = add(g, id === 'tech_startup' ? 'pad_campaign' : 'hedge_fund', 'deck')
    const top = g.corp.deck[2], old = top.uid, size = g.corp.deck.length
    begin(g)
    answer(g, root, opt(result !== 'skip'))
    assert.equal(root.zone === 'installed', result === 'skip')
    if (result !== 'skip') answer(g, root, result === 'fail' ? decline : target(take))
    if (result === 'take' && id === 'tech_startup' && actions(g).some(label(/^New remote/))) choose(g, label(/New remote/))
    finish(g)
    assert.equal(root.zone === 'installed', result === 'skip')
    assert.equal(top.uid === old, result === 'skip')
    assert.equal(g.corp.deck.length, size - 1 - +(result === 'take'))
    if (result === 'take') assert.equal(take.zone, id === 'gaslight' ? 'hand' : 'installed')
  }
})

test('Balanced Coverage and Ibrahim Salem keep the chosen card type through a private look', () => {
  for (const id of ['balanced_coverage', 'ibrahim_salem']) {
    const predict = id === 'balanced_coverage'
    for (const type of ['agenda', 'asset', 'event', 'hardware', 'ice', 'identity', 'operation', 'program', 'resource', 'upgrade',
      ...(predict ? ['decline', 'no-reveal'] : [])]) {
      const g = fixture(true), root = live(g, id)
      for (const p of [...g.runner.hand]) g.move(p, 'discard')
      const victim = add(g, 'sure_gamble')
      add(g, 'diesel')
      const top = add(g, 'hedge_fund', 'deck')
      begin(g)
      answer(g, root, type === 'decline' ? decline : label(new RegExp('^' + (type === 'no-reveal' ? 'operation' : type) + '$', 'i')))
      if (predict && pending(g, root, 'reveal-for-credits')) answer(g, root, opt(type !== 'no-reveal'))
      if (!predict && pending(g, root, 'target')) answer(g, root, a => a.label === victim.card.title)
      finish(g)
      assert.ok(g.corp.hand.includes(top))
      assert.equal(g.corp.credits, predict && type === 'operation' ? 7 : 5)
      assert.equal(g.runner.discard.includes(victim), !predict && type === 'event')
    }
  }
})

for (const id of ['clyde_van_rite', 'kala_ghoda_real_tv']) test(id + ' can decide whether to touch the top of the stack', () => {
  for (const accept of [true, false]) {
    const g = fixture(true), root = live(g, id), top = g.runner.deck[0]
    begin(g)
    answer(g, root, opt(accept))
    finish(g)
    if (id === 'clyde_van_rite') {
      assert.equal(g.runner.credits, 5 - +accept)
      assert.equal(top.zone, accept ? 'deck' : 'discard')
    } else {
      assert.equal(g.runner.deck[0], top)
      for (const seat of ['runner', 'corp'] as const)
        assert.equal(g.project(seat).log.some(s => /^Top of stack/.test(s)), accept && seat === 'corp')
    }
  }
})

test('Cohort Guidance Program preserves both exclusive costs and the option to decline', () => {
  for (const result of ['decline', 'trash-hq', 'reveal-archives']) {
    const g = fixture(true), root = live(g, 'cohort_guidance_program')
    const old = add(g, 'ice_wall', 'discard')
    old.faceup = false
    install(g, 'project_junebug', 'new')
    begin(g)
    branch(g, root, result)
    if (pending(g, root, 'place-advancement')) answer(g, root, target(root))
    finish(g)
    assert.equal(g.corp.credits, result === 'trash-hq' ? 7 : 5)
    assert.equal(g.corp.hand.length, 6)
    assert.equal(!!old.faceup, result === 'reveal-archives')
    assert.equal(root.counters.advancement || 0, +(result === 'reveal-archives'))
  }
})

for (const id of ['hearts_and_minds', 'constellation_protocol', 'reboot_constellation_protocol'])
  test(id + ' remembers each end of a transfer between installed ice', () => {
    for (const amount of id.startsWith('reboot') ? [-1, 0, 3] : [-1, 1]) {
      const g = fixture(true), root = live(g, id)
      const from = install(g, 'ice_wall', 'hq'), to = install(g, 'ice_wall', 'rd')
      install(g, 'ice_wall', 'archives')
      from.counters.advancement = 3
      begin(g)
      answer(g, root, amount < 0 ? decline : target(from))
      if (pending(g, root, 'to') || pending(g, root, 'advancement-destination')) answer(g, root, target(to))
      if (pending(g, root, 'amount')) answer(g, root, mode(amount < 0 ? 1 : amount))
      if (id === 'hearts_and_minds') answer(g, root, amount < 0 ? decline : target(to))
      finish(g)
      assert.equal(from.counters.advancement, 3 - Math.max(amount, 0))
      assert.equal(to.counters.advancement || 0, amount < 0 ? 0 : amount + +(id === 'hearts_and_minds'))
    }
  })

test('Wall to Wall can stop early, return to HQ or chain three different benefits', () => {
  for (const result of ['done', 'return', 'draw']) {
    const g = fixture(true), root = live(g, 'wall_to_wall'), ice = install(g, 'ice_wall', 'rd')
    install(g, 'ice_wall', 'hq')
    begin(g)
    branch(g, root, result)
    if (result === 'draw') {
      branch(g, root, 'gain')
      branch(g, root, 'advance')
    }
    if (pending(g, root, 'ice-to-advance')) answer(g, root, target(ice))
    if (ruleAt(g).includes('card-mode')) branch(g, root, 'done')
    finish(g)
    assert.equal(root.zone, result === 'return' ? 'hand' : 'installed')
    assert.equal(g.corp.credits, result === 'draw' ? 6 : 5)
    assert.equal(ice.counters.advancement || 0, +(result === 'draw'))
    assert.equal(g.corp.hand.length, result === 'done' ? 6 : 7)
  }
})

test('Federal Fundraising draws from the order the Corp committed', () => {
  for (const yes of [true, false]) {
    const g = fixture(true), root = live(g, 'federal_fundraising')
    const top = g.corp.deck.slice(0, 3)
    begin(g)
    answer(g, root, opt(yes))
    if (pending(g, root, 'arrange-rd')) for (const p of [top[2], top[1]]) answer(g, root, target(p))
    answer(g, root, opt(yes))
    finish(g)
    assert.equal(g.corp.hand.length, yes ? 7 : 6)
    assert.ok(g.corp.hand.includes(top[yes ? 2 : 0]))
    assert.equal(g.corp.deck[0], top[yes ? 0 : 1])
  }
})

for (const id of ['reboot_recycling_plant', 'reboot_kampala_city_grid', 'rex_campaign', 'marilyn_campaign',
  'c_i_fund', 'warm_reception']) test(id + ' keeps its turn-start transfer and the choice of destination', () => {
  for (const yes of [true, false]) {
    const g = fixture(true), bin = g.corp.hand[0]
    const root = id === 'reboot_kampala_city_grid' ? add(g, id, 'discard') : live(g, id)
    const wall = live(g, 'ice_wall', 'rd')
    g.runner.tags = g.corp.badPub = 1
    if (id === 'rex_campaign') root.counters.power = 1
    if (id === 'marilyn_campaign') root.counters.credit = 2
    begin(g)
    if (id === 'warm_reception') choose(g, decline)
    if (id === 'rex_campaign') branch(g, root, yes ? 'credits' : 'badPub')
    else if (id === 'c_i_fund') answer(g, root, mode(yes ? 1 : 0))
    else if (id === 'reboot_recycling_plant' || id === 'warm_reception')
      answer(g, root, yes ? target(id === 'warm_reception' ? wall : bin) : decline)
    else answer(g, root, opt(yes))
    finish(g)
    if (id === 'reboot_kampala_city_grid') assert.equal(root.zone, yes ? 'hand' : 'discard')
    if (id === 'reboot_recycling_plant') assert.deepEqual([bin.zone, g.corp.credits], yes ? ['discard', 6] : ['hand', 5])
    if (id === 'rex_campaign') assert.deepEqual([g.corp.credits, g.corp.badPub, root.zone], [yes ? 10 : 5, +yes, 'discard'])
    if (id === 'marilyn_campaign') assert.equal(g.corp.discard.includes(root), !yes)
    if (id === 'warm_reception') assert.deepEqual([!!wall.rezzed, !!root.rezzed], [!yes, !yes])
    if (id === 'c_i_fund') assert.equal(g.corp.credits, 5 - +yes)
  }
})
