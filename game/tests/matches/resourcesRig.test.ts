import assert from 'node:assert/strict'
import test from 'node:test'
import { move, actions, ruleAt } from './driver.ts'
import { deal, ready, installed, act, pick, run, optional, targets, endRunner, corpReady } from './resourceBoard.ts'

test('Playing hardware from grip enables Bazaar to install a second copy at full price', () => {
  for (const answer of targets) {
    const g = deal(['bazaar'], ['cyberfeeder', 'cyberfeeder'])
    act(g, 'cyberfeeder', 'play')
    pick(g, 'bazaar/install-card', answer)
    ready(g)
    assert.equal(g.runner.credits, answer === 'decline' ? 18 : 16)
    assert.equal(g.rig.length, answer === 'decline' ? 2 : 3)
  }
})

test('A stack search by Paige can trash copies without trashing the installed copy', () => {
  for (const answer of ['#zero', '#positive', '#negative']) {
    const g = deal(['paige_piper'], [], {}, 'cyberfeeder')
    const p = act(g, 'cyberfeeder', 'play')
    const stack = g.runner.deck.map(p => p.uid)
    pick(g, 'paige_piper/search-copies', answer)
    assert.equal(g.runner.deck.map(p => p.uid).join() === stack.join(), answer === '#negative')
    ready(g)
    assert.equal(p.zone, 'installed')
    assert.equal(g.runner.discard.length > 0, answer === '#positive')
  }
})

test('Cookbook can seed a freshly installed virus', () => {
  for (const answer of optional) {
    const g = deal(['cookbook'], ['conduit'])
    const p = act(g, 'conduit', 'play')
    pick(g, 'cookbook/add-virus-counter', answer)
    assert.equal(p.counters.virus ?? 0, Number(answer === 'yes'))
  }
})

for (const id of ['the_artist', 'chatterjee_university'])
  test(id + ' installs a discounted program', () => {
    const g = deal([id], ['cleaver', 'unity'], { rigPower: { [id]: 1 } })
    act(g, id, 'ability', /Install/i)
    pick(g, id + (id === 'the_artist' ? '/equipment-to-install' : '/program'), a => /Cleaver/.test(a.label))
    ready(g)
    assert.ok(installed(g, 'cleaver'))
    assert.equal(g.runner.credits, 18)
  })

test('The Back shuffles chosen trash abilities from the heap into the stack', () => {
  for (const answer of targets) {
    const g = deal(['the_back'], [], { runner: { discard: ['clone_chip'] }, rigPower: { the_back: 1 } })
    act(g, 'the_back')
    pick(g, 'the_back/heap-card-to-shuffle-into-stack', answer)
    ready(g)
    assert.equal(
      g.runner.deck.some(p => p.id === 'clone_chip'),
      answer === '#target',
    )
  }
})

test('Reclaim can install the same program it trashes as payment', () => {
  const g = deal(['reclaim'], ['cleaver'])
  act(g, 'reclaim')
  pick(g, 'reclaim/trash-grip', a => /Cleaver/.test(a.label))
  pick(g, 'reclaim/install-card', '#target')
  ready(g)
  assert.ok(installed(g, 'cleaver'))
  assert.equal(g.runner.credits, 17)
})

test('Same Old Thing plays Sure Gamble out of the heap', () => {
  const g = deal(['same_old_thing'], [], { runner: { discard: ['sure_gamble', 'easy_mark'] } })
  act(g, 'same_old_thing')
  pick(g, 'same_old_thing/event', a => /Sure Gamble/.test(a.label))
  ready(g)
  assert.equal(g.runner.credits, 24)
  assert.equal(g.runner.clicks, 2)
})

test('Rosetta pays with a program even when the search finds nothing', () => {
  for (const answer of targets) {
    const g = deal(['rosetta_2_0', 'cleaver', 'leech'], [], {}, 'unity')
    act(g, 'rosetta_2_0')
    pick(g, 'rosetta_2_0/remove', a => /Cleaver/.test(a.label))
    pick(g, 'rosetta_2_0/install-card', answer)
    ready(g)
    assert.ok(!installed(g, 'cleaver'))
    assert.equal(!!installed(g, 'unity'), answer === '#target')
  }
})

test('Tyson can add hardware to the grip or fail the search', () => {
  for (const answer of targets) {
    const g = deal(['tyson_observatory'], [], {}, 'cyberfeeder')
    act(g, 'tyson_observatory')
    pick(g, 'tyson_observatory/find-hardware', answer)
    ready(g)
    assert.equal(g.runner.clicks, 2)
    assert.equal(g.runner.hand.length, answer === '#target' ? 6 : 5)
  }
})

test('Asmund can fail the search, hold the virus, or release it on the next turn', () => {
  for (const answer of ['skip', ...targets]) {
    const id = 'asmund_pudlat',
      g = deal([], [id], {}, 'leech')
    const p = act(g, id, 'play')
    pick(g, id + '/virus-or-weapon-to-host', answer === 'skip' ? 'decline' : '#target')
    assert.equal(g.hosted(p).length, answer === 'skip' ? 0 : 1)
    endRunner(g)
    if (answer !== 'skip') pick(g, id + '/hosted-card-to-return-to-grip', answer)
    ready(g)
    assert.equal(g.runner.hand.length, answer === '#target' ? 5 : 4)
    assert.equal(p.zone, answer === 'decline' ? 'installed' : 'discard')
  }
})

test('The Supplier keeps a hosted card pending or installs it free on the next turn', () => {
  for (const answer of targets) {
    const g = deal(['the_supplier'], ['cyberfeeder', 'daily_casts'])
    act(g, 'the_supplier')
    pick(g, 'the_supplier/host-card', a => /Cyberfeeder/.test(a.label))
    endRunner(g)
    pick(g, 'the_supplier/install-card', answer)
    ready(g)
    assert.equal(installed(g, 'cyberfeeder')?.zone === 'installed', answer === '#target')
    assert.equal(g.runner.credits, 23)
  }
})

for (const id of ['paules_cafe', 'personal_workshop', 'london_library'])
  test(id + ' can host a program and act on the same copy', () => {
    const g = deal([id], ['leech', 'cleaver', 'unity'])
    const library = id === 'london_library',
      workshop = id === 'personal_workshop'
    const target = g.runner.hand.find(p => p.id === (library ? 'cleaver' : 'leech'))!
    act(g, id)
    pick(
      g,
      id + (library ? '/install-program' : workshop ? '/host-card' : '/equipment-to-host'),
      a => a.card === target.uid,
    )
    assert.ok(target.host)
    act(g, id, 'ability', library ? /install/i : /host/i)
    if (!library) pick(g, id + (workshop ? '/host-card' : '/equipment-to-host'), a => /Unity/.test(a.label))
    act(g, id, 'ability', library ? /return/i : workshop ? /power/i : /install/i)
    pick(
      g,
      id + (library ? '/return-program' : workshop ? '/spend-power' : '/hosted-card-to-install'),
      a => a.card === target.uid,
    )
    ready(g)
    assert.equal(target.zone, library ? 'hand' : 'installed')
    assert.ok(!target.host)
    if (workshop || library) {
      const unity = g.hosted(installed(g, id))[0]
      const power = unity.counters.power
      endRunner(g)
      ready(g)
      if (library) assert.equal(unity.zone, 'discard')
      if (workshop) assert.equal(unity.counters.power, power - 1)
    }
  })

test('Levy Lab lets the Runner pass on the reveal before ordering the rest', () => {
  for (const answer of targets) {
    const g = deal(['levy_advanced_research_lab'], [], {}, 'leech')
    ready(g)
    const first = g.runner.deck[0]
    act(g, 'levy_advanced_research_lab')
    pick(g, 'levy_advanced_research_lab/program', answer)
    while (ruleAt(g).endsWith('/order-stack')) move(g, actions(g)[0])
    ready(g)
    assert.equal(g.runner.hand.length, answer === '#target' ? 6 : 5)
    assert.notEqual(g.runner.deck[0], first)
  }
})

test('Rolodex can reverse the top five cards of the stack', () => {
  const g = deal([], ['rolodex'])
  ready(g)
  const before = g.runner.deck.slice(0, 5)
  act(g, 'rolodex', 'play')
  while (ruleAt(g).endsWith('/order-stack')) move(g, actions(g).at(-1)!)
  ready(g)
  assert.deepEqual(g.runner.deck.slice(0, 5), before.reverse())
})

for (const [id, q, count] of [
  ['mr_li', 'bottom-of-stack', 6],
  ['blockade_runner', 'return', 7],
  ['the_class_act', 'card-to-bottom-of-stack', 6],
] as const)
  test(id + ' returns one card to the stack', () => {
    const g = deal([id])
    ready(g)
    if (id === 'the_class_act') move(g, a => a.kind === 'draw')
    else act(g, id)
    pick(g, id + '/' + q, '#target')
    ready(g)
    assert.equal(g.runner.hand.length, count)
    assert.equal(g.runner.deck.length, 16 - count)
  })

test('Angel Arena spends a counter even if the revealed stack card stays in place', () => {
  for (const answer of optional) {
    const id = 'angel_arena',
      g = deal([], [id]),
      top = g.runner.deck[0]
    act(g, id, 'play')
    move(g, a => /^2₡/.test(a.label))
    act(g, id)
    pick(g, id + '/bottom', answer)
    assert.equal(g.runner.deck.at(answer === 'yes' ? -1 : 0), top)
    assert.equal(installed(g, id).counters.power, 1)
  }
})

test('Urban Art offers the installed non-virus Trojan when the next turn begins', () => {
  for (const answer of targets) {
    const g = deal(['urban_art_vernissage'], ['hush'], { servers: [{ id: 'rd', ice: ['ice_wall'] }] })
    const trojan = act(g, 'hush', 'play')
    endRunner(g)
    pick(g, 'urban_art_vernissage/return-trojan-to-grip', answer)
    assert.equal(trojan.zone, answer === '#target' ? 'hand' : 'installed')
    assert.equal(installed(g, 'urban_art_vernissage').counters.credit || 0, answer === '#target' ? 2 : 0)
  }
})

test('Dr Lovegood blanks a link resource for the turn', () => {
  const g = deal(['dr_lovegood', 'access_to_globalsec'])
  const target = installed(g, 'access_to_globalsec')
  pick(g, 'dr_lovegood/blank', a => a.card === target.uid)
  assert.equal(g.mod('link'), 0)
  endRunner(g)
  assert.equal(g.mod('link'), 1)
})

test('Fenris hosts the selected identity', () => {
  const g = deal([], ['dj_fenris'])
  const dj = act(g, 'dj_fenris', 'play')
  pick(g, 'dj_fenris/identity', a => /^Chaos Theory/.test(a.label))
  assert.equal(g.mod('mu'), 1)
  assert.equal(dj.zone, 'installed')
})

test('District 99 spends power to recover the selected neutral card', () => {
  const id = 'district_99',
    g = deal([id], [], { rigPower: { [id]: 3 }, runner: { discard: ['sure_gamble', 'dirty_laundry'] } })
  act(g, id)
  pick(g, id + '/grip', a => /Dirty Laundry/.test(a.label))
  assert.ok(g.runner.hand.some(p => p.id === 'dirty_laundry'))
  assert.ok(!installed(g, id).counters.power)
})

test('Breeding Ground moves a counter only onto the selected virus', () => {
  const id = 'virus_breeding_ground',
    g = deal([id, 'leech', 'leech'])
  run(g, 'archives')
  act(g, id)
  pick(g, id + '/move-counter', a => a.card === g.rig[2].uid)
  assert.deepEqual(
    g.rig.map(p => p.counters.virus || 0),
    [0, 1, 2],
  )
})

test('The Nihilist offers the Corp a veto only when the Runner spends two counters', () => {
  for (const answer of ['skip', ...optional]) {
    const id = 'the_nihilist',
      g = deal([id], ['leech'])
    act(g, 'leech', 'play')
    endRunner(g)
    pick(g, id + '/spend-virus-counters-for-draw', answer === 'skip' ? 'no' : 'yes')
    assert.equal(installed(g, id).counters.virus || 0, answer === 'skip' ? 2 : 0)
    const size = g.corp.deck.length
    if (answer !== 'skip') pick(g, id + '/trash-from-rd-to-prevent-draw', answer)
    ready(g)
    assert.equal(g.runner.hand.length, answer === 'no' ? 6 : 4)
    assert.equal(g.corp.deck.length, size - Number(answer === 'yes'))
  }
})

test('Assimilator can turn up a facedown program but must trash an event', () => {
  for (const event of [true, false]) {
    const g = deal(['assimilator', 'hunting_grounds'], [], {}, event ? 'sure_gamble' : 'cleaver')
    act(g, 'hunting_grounds')
    const card = g.rig[1]
    act(g, 'assimilator')
    pick(g, 'assimilator/faceup', a => a.card === card.uid)
    assert.equal(card.zone, event ? 'discard' : 'installed')
    assert.equal(g.rig.filter(p => !p.faceup).length, 2)
  }
})

test('The Nihilist can split its payment across two different virus sources', () => {
  const g = deal(['the_nihilist'], ['leech'])
  const leech = act(g, 'leech', 'play')
  run(g, 'archives')
  endRunner(g)
  pick(g, 'the_nihilist/spend-virus-counters-for-draw', 'yes')
  pick(g, 'the_nihilist/virus-counter-source', a => a.card === leech.uid)
  pick(g, 'the_nihilist/trash-from-rd-to-prevent-draw', 'no')
  assert.equal(installed(g, 'the_nihilist').counters.virus, 1)
  assert.equal(leech.counters.virus || 0, 0)
  assert.equal(g.runner.hand.length, 6)
})

test('Street Peddler installs the chosen copy and trashes the others', () => {
  const g = deal([], ['street_peddler'], {}, 'cleaver')
  const p = act(g, 'street_peddler', 'play')
  ready(g)
  const selected = g.hosted(p)[1]
  act(g, 'street_peddler')
  pick(g, 'street_peddler/install-hosted', a => a.card === selected.uid)
  ready(g)
  assert.equal(selected.zone, 'installed')
  assert.equal(g.runner.credits, 18)
  assert.equal(g.runner.discard.length, 3)
})

test('The Class Act draws at the end of the installation turn', () => {
  const g = deal([], ['the_class_act'])
  act(g, 'the_class_act', 'play')
  endRunner(g)
  pick(g, 'the_class_act/card-to-bottom-of-stack', '#target')
  ready(g)
  assert.equal(g.runner.hand.length, 8)
})

test('Install rewards can pay out independently of a charge from Stoneship', () => {
  const g = deal(
    ['environmental_testing', 'technical_writer', 'cybertrooper_talut', 'stoneship_chart_room'],
    ['cleaver'],
    { rigPower: { environmental_testing: 2 } },
  )
  const t = act(g, 'cleaver', 'play')
  ready(g)
  assert.equal(g.strength(t), t.card.strength! + 2)
  assert.equal(installed(g, 'environmental_testing').counters.power, 3)
  act(g, 'stoneship_chart_room', 'ability', /charge/i)
  act(g, 'technical_writer')
  ready(g)
  assert.equal(g.runner.credits, 27)
  assert.ok(!installed(g, 'environmental_testing'))
})

test('A virus install causes sabotage and makes the next purge costly', () => {
  const g = deal(['avgustina_ivanovskaya', 'fester'], ['leech'])
  ready(g)
  const top = g.corp.deck[0]
  const leech = act(g, 'leech', 'play')
  move(g, a => /R&D/.test(a.label))
  run(g, 'archives')
  endRunner(g)
  corpReady(g)
  assert.equal(top.zone, 'discard')
  assert.equal(leech.counters.virus, 1)
  const bank = g.corp.credits
  move(g, a => a.kind === 'purge')
  assert.equal(g.corp.credits, bank - 2)
  assert.ok(!leech.counters.virus)
})

test('A Connection paid for from Open Market draws on Off-Campus Apartment', () => {
  for (const spendLast of [true, false]) {
    const g = deal(['off_campus_apartment'], ['open_market', 'professional_contacts', 'film_critic'], {
      runner: { credits: 2 },
    })
    const market = act(g, 'open_market', 'play')
    const job = act(g, 'professional_contacts', 'play')
    if (!job.host) move(g, a => a.card === installed(g, 'off_campus_apartment').uid)
    ready(g)
    assert.equal(g.runner.hand.length, 4)
    assert.equal(market.counters.credit, 1)
    assert.equal(job.host, installed(g, 'off_campus_apartment'))
    if (spendLast) {
      const critic = act(g, 'film_critic', 'play')
      if (!critic.host) move(g, a => a.card === job.host!.uid)
      ready(g)
      assert.equal(g.runner.credits, 0)
      assert.equal(critic.host, job.host)
      assert.equal(g.runner.hand.length, 4)
    } else {
      endRunner(g)
      ready(g)
      assert.equal(g.runner.credits, 3)
    }
    assert.equal(market.zone, 'discard')
  }
})
