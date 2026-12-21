import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, install, live } from '../rulings/corpRulingsHelpers.ts'
import { actions, ruleAt } from './driver.ts'
import { opt, target, mode, label, decline, choose, proceed, answer, finish, begin, branch, use, start, pending } from './roots.ts'

for (const [id, prize] of [['executive_boot_camp', 'pad_campaign'], ['executive_search_firm', 'jackson_howard'],
  ['levy_university', 'tithe'], ['lily_lockwell', 'hedge_fund'], ['shannon_claire', 'project_atlas'],
  ['mumbad_city_hall', 'museum_of_history']]) test(id + ' search moves the chosen card to its printed destination', () => {
  for (const take of [true, false]) {
    const g = fixture(true), root = live(g, id)
    g.runner.tags = 1
    const archived = add(g, 'project_atlas', 'discard')
    const p = add(g, prize, 'deck'), marker = add(g, prize, 'deck')
    add(g, 'ice_wall', 'deck')
    begin(g)
    if (ruleAt(g).startsWith('executive_boot_camp/rez')) choose(g, decline)
    const old = marker.uid, size = g.corp.deck.length
    use(g, root, id === 'shannon_claire' ? /Trash/ : /./)
    if (id === 'shannon_claire') {
      branch(g, root, 'rd')
      assert.equal(archived.zone, 'discard')
    }
    answer(g, root, take ? target(p) : decline)
    if (id === 'mumbad_city_hall' && actions(g).some(label(/^New remote/))) choose(g, label(/New remote/))
    finish(g)
    assert.notEqual(marker.uid, old)
    if (!take) {
      assert.equal(g.corp.deck.length, size)
      assert.equal(p.zone, 'deck')
      assert.ok(!g.project('runner').events!.some(e => e.kind === 'reveal'))
    } else if (id === 'shannon_claire') assert.equal(g.corp.deck.at(-1), p)
    else if (id === 'lily_lockwell') assert.equal(g.corp.deck[0], p)
    else assert.equal(p.zone, id === 'mumbad_city_hall' ? 'installed' : 'hand')
  }
})

test('Alexa Belsky protects one random HQ card per complete pair of credits', () => {
  for (const paid of [0, 1, 3, 12]) {
    const g = fixture(true), root = live(g, 'alexa_belsky')
    g.runner.credits = 14
    start(g)
    const original = [...g.corp.hand]
    use(g, root)
    answer(g, root, mode(paid))
    finish(g)
    assert.equal(g.runner.credits, 14 - paid)
    assert.equal(g.corp.hand.length, Math.floor(paid / 2))
    assert.ok(original.every(p => g.corp.deck.includes(p) || g.corp.hand.includes(p)))
    assert.equal(root.zone, 'discard')
  }
})

for (const id of ['roughneck_repair_squad', 'sealed_vault', 'long_term_investment']) test(id + ' pays for the ability even if the optional benefit is declined', () => {
  for (const n of [0, 2]) {
    const g = fixture(true), root = live(g, id)
    g.corp.badPub = 1
    root.counters.credit = 8
    start(g)
    const before = root.counters.credit
    if (id === 'sealed_vault') {
      use(g, root, /Place/)
      answer(g, root, mode(n))
      assert.deepEqual([g.corp.credits, root.counters.credit], [4 - n, before + n])
    }
    use(g, root, /click/)
    answer(g, root, id === 'roughneck_repair_squad' ? opt(n > 0) : mode(n))
    if (id === 'roughneck_repair_squad') assert.deepEqual([g.corp.clicks, g.corp.credits, g.corp.badPub], [0, 11, +!n])
    else assert.deepEqual([g.corp.clicks, g.corp.credits, root.counters.credit],
      id === 'sealed_vault' ? [2, 4, before] : [2, 5 + n, before - n])
  }
})

for (const id of ['it_department', 'corporate_troubleshooter', 'security_subcontract', 'tenma_line',
  'isabel_mcguire', 'mumbad_construction_co', 'elizas_toybox']) test(id + ' targets the chosen installed ice', () => {
  for (const amount of id === 'corporate_troubleshooter' ? [2, 0] : [2]) {
    const g = fixture(true), root = live(g, id)
    const make = id === 'elizas_toybox' ? install : live
    const first = make(g, 'tithe', root.server), ice = make(g, 'tithe', root.server)
    const far = make(g, 'palisade', 'hq')
    root.counters.power = 2
    start(g)
    use(g, root, id === 'it_department' ? /boost/i : /./)
    answer(g, root, target(ice))
    if (id === 'corporate_troubleshooter') answer(g, root, mode(amount))
    if (id === 'tenma_line') answer(g, root, target(far))
    if (id === 'it_department' || id === 'corporate_troubleshooter')
      assert.equal(g.strength(ice), g.strength(first) + amount)
    if (id === 'it_department') {
      use(g, root)
      finish(g)
      assert.equal(g.strength(ice), g.strength(first) + amount + 1)
    }
    if (id === 'security_subcontract') assert.deepEqual([ice.zone, g.corp.credits], ['discard', 9])
    if (id === 'tenma_line') assert.deepEqual([ice.server, far.server], ['hq', root.server])
    if (id === 'isabel_mcguire') assert.equal(ice.zone, 'hand')
    if (id === 'mumbad_construction_co') assert.equal(ice.counters.advancement, 1)
    if (id === 'elizas_toybox') assert.deepEqual([!!ice.rezzed, !!first.rezzed, g.corp.credits], [true, false, 5])
  }
})

for (const id of ['pad_factory', 'vladisibirsk_city_grid', 'the_holo_man', 'calibration_testing', 'hype_machine', 'reconstruction_contract'])
  test(id + ' advances a chosen root card while leaving a neighboring target alone', () => {
    for (const amount of id === 'reconstruction_contract' ? [2, 0] : [id === 'the_holo_man' ? 3 : id === 'vladisibirsk_city_grid' ? 2 : 1]) {
      const g = fixture(true), root = live(g, id)
      const p = install(g, 'project_atlas', root.card.type === 'asset' ? 'new' : root.server)
      const next = install(g, 'defense_construct', p.server)
      root.counters.advancement = 2
      begin(g)
      if (id === 'the_holo_man' && ruleAt(g) !== '/action') choose(g, decline)
      finish(g)
      use(g, root)
      answer(g, root, target(p))
      if (id === 'reconstruction_contract') answer(g, root, mode(amount))
      finish(g)
      assert.equal(p.counters.advancement || 0, amount)
      assert.ok(!next.counters.advancement)
    }
  })

for (const id of ['contract_killer', 'elizabeth_mills', 'working_prototype']) test(id + ' removes the chosen resource only', () => {
  const g = fixture(true), root = live(g, id)
  const resource = id === 'elizabeth_mills' ? 'open_market' : 'smartware_distributor'
  const selected = install(g, resource), other = install(g, resource)
  root.counters.power = 5
  root.counters.advancement = 2
  start(g)
  use(g, root, id === 'working_prototype' ? /Gain 6/ : /./)
  if (id === 'contract_killer') {
    branch(g, root, 'trash')
    assert.equal(g.runner.hand.length, 5)
  }
  answer(g, root, target(selected))
  finish(g)
  if (id === 'working_prototype') assert.equal(g.runner.deck[0], selected)
  else assert.ok(g.runner.discard.includes(selected))
  assert.equal(other.zone, 'installed')
})

for (const id of ['bryan_stinson', 'drudge_work', 'lady_liberty', 'lakshmi_smartfabrics', 'mark_yale', 'quarantine_system'])
  test(id + ' consumes the exact selected card or counter', () => {
    const g = fixture(true), root = live(g, id)
    const transaction = id === 'bryan_stinson'
    const [keep, take] = [0, 1].map(() => add(g, transaction ? 'hedge_fund' : 'project_atlas', transaction ? 'discard' : 'hand'))
    if (id === 'mark_yale' || id === 'quarantine_system') {
      for (const p of [keep, take]) {
        g.addToScore(p, 'corp')
        p.counters.agenda = 1
      }
      install(g, 'palisade', 'rd')
    }
    root.counters.power = id === 'lady_liberty' ? 1 : 2
    start(g)
    use(g, root, id === 'mark_yale' ? /agenda/i : /./)
    answer(g, root, target(take))
    if (id === 'quarantine_system') {
      answer(g, root, decline)
      assert.deepEqual([g.corp.points, g.corp.scored.includes(keep)], [2, true])
      assert.ok(!g.installed('corp').some(p => p.card.type === 'ice' && p.rezzed))
    }
    if (transaction) assert.deepEqual([keep.zone, g.corp.credits], ['discard', 14])
    if (id === 'mark_yale') assert.deepEqual([take.counters.agenda || 0, keep.counters.agenda, g.corp.credits], [0, 1, 8])
    if (id === 'lakshmi_smartfabrics') assert.ok(g.flags['lockSteal:project_atlas'] && !root.counters.power)
    if (id === 'drudge_work') assert.deepEqual([take.zone, keep.zone, g.corp.credits], ['deck', 'hand', 7])
    if (id === 'lady_liberty') assert.deepEqual([take.zone, keep.zone, g.corp.points], ['scored', 'hand', 2])
  })

for (const id of ['advanced_assembly_lines', 'worlds_plaza', 'bioroid_work_crew', 'humanoid_resources'])
  test(id + ' installs the chosen card from HQ', () => {
    for (const play of id === 'humanoid_resources' ? [true, false] : [false]) {
      const g = fixture(true), root = live(g, id)
      const hedge = add(g, 'hedge_fund'), pad = add(g, 'pad_campaign')
      add(g, 'pad_campaign')
      start(g)
      if (id === 'bioroid_work_crew') choose(g, a => a.kind === 'play' && a.card === hedge.uid)
      use(g, root)
      answer(g, root, target(pad))
      if (actions(g).some(label(/^New remote/))) choose(g, label(/^New remote/))
      if (id === 'humanoid_resources') {
        assert.equal(pad.zone, 'installed')
        const size = g.corp.hand.length
        answer(g, root, decline)
        if (actions(g).some(label(/^New remote/))) choose(g, label(/^New remote/))
        assert.equal(g.corp.hand.length, size)
        answer(g, root, play ? target(hedge) : decline)
        assert.equal(g.corp.credits, play ? 13 : 9)
      }
      assert.equal(pad.zone, 'installed')
      assert.equal(root.zone, id === 'worlds_plaza' ? 'installed' : 'discard')
      if (id === 'worlds_plaza') assert.ok(pad.host === root && pad.rezzed)
    }
  })

test('Whampoa Reclamation pays with one HQ card to bottom another from Archives', () => {
  const g = fixture(true), root = live(g, 'whampoa_reclamation')
  const bottom = add(g, 'hedge_fund', 'discard'), cost = g.corp.hand[0]
  start(g)
  use(g, root)
  answer(g, root, target(cost))
  answer(g, root, target(bottom))
  assert.ok(g.corp.discard.includes(cost))
  assert.equal(g.corp.deck.at(-1), bottom)
})

test('Bamboo Dome privately takes one revealed card and orders the other two', () => {
  const g = fixture(true), root = live(g, 'bamboo_dome', 'rd')
  start(g)
  const [first, take, top] = g.corp.deck
  use(g, root)
  answer(g, root, target(take))
  answer(g, root, target(top))
  assert.ok(g.corp.hand.includes(take))
  assert.deepEqual(g.corp.deck.slice(0, 2), [top, first])
})

test('Jackson Howard can recycle one of several copies and stop there', () => {
  const g = fixture(true), root = live(g, 'jackson_howard')
  const keep = add(g, 'ice_wall', 'discard'), recycle = add(g, 'ice_wall', 'discard')
  start(g)
  use(g, root, /Remove/)
  answer(g, root, target(recycle))
  if (pending(g, root, 'recycle')) answer(g, root, decline)
  assert.deepEqual([keep.zone, recycle.zone], ['discard', 'deck'])
})

test('Moon Pool distinguishes agendas from other facedown cards when awarding advancement', () => {
  for (const result of ['skip', 'recycle', 'advance']) {
    const g = fixture(true), root = live(g, 'moon_pool')
    const wall = install(g, 'ice_wall', 'rd')
    const agenda = add(g, 'project_atlas'), bin = add(g, 'hedge_fund', 'discard')
    bin.faceup = false
    start(g)
    const original = [...g.corp.hand]
    use(g, root)
    answer(g, root, target(agenda))
    if (pending(g, root, 'trash-from-hand')) answer(g, root, decline)
    assert.equal(agenda.zone, 'discard')
    answer(g, root, result === 'skip' ? decline : target(agenda))
    if (pending(g, root, 'select-cards'))
      answer(g, root, result === 'skip' ? decline : target(bin))
    if (pending(g, root, 'card-to-advance')) answer(g, root, result === 'advance' ? target(wall) : decline)
    finish(g)
    assert.deepEqual(g.corp.hand, original.filter(p => p !== agenda))
    assert.equal(wall.counters.advancement || 0, +(result === 'advance'))
    assert.equal(g.corp.discard.includes(agenda), result === 'skip')
    assert.equal(g.corp.discard.includes(bin), result === 'skip')
  }
})

test('Bioroid Work Crew opens after a free operation too and expires on the next click or pass', () => {
  for (const split of [true, false]) {
    const g = fixture(true), crew = live(g, 'bioroid_work_crew')
    const plutus = live(g, 'plutus'), op = add(g, 'hedge_fund', 'discard')
    begin(g)
    answer(g, plutus, target(op))
    if (split) g.apply('corp', 'stop/response/always')
    assert.ok(actions(g).some(target(crew)))
    choose(g, a => a.kind === (split ? 'continue' : 'credit'))
    proceed(g)
    assert.ok(!actions(g).some(target(crew)))
    assert.equal(g.corp.credits, split ? 9 : 10)
    assert.equal(g.corp.clicks, split ? 3 : 2)
  }
})
