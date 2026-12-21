import assert from 'node:assert/strict'
import test from 'node:test'
import { deal, ready, installed, act, pick, run, optional, targets, endRunner } from './resourceBoard.ts'

test('Oracle May reveals the top card after each legal type prediction', () => {
  for (const type of [
    'event',
    'hardware',
    'program',
    'resource',
    'agenda',
    'asset',
    'ice',
    'operation',
    'upgrade',
    'identity',
  ]) {
    const g = deal(['oracle_may'])
    act(g, 'oracle_may')
    pick(g, 'oracle_may/type', type)
    ready(g)
    assert.equal(g.runner.credits, type === 'event' ? 22 : 20)
    assert.equal(g.runner.discard.length, type === 'event' ? 0 : 1)
    assert.equal(g.runner.hand.length, type === 'event' ? 6 : 5)
  }
})

test('Aesop can sell an installed breaker or leave it on the table', () => {
  for (const answer of targets) {
    const g = deal(['aesops_pawnshop', 'cleaver'])
    pick(g, 'aesops_pawnshop/sell', answer)
    ready(g)
    assert.equal(g.runner.credits, answer === 'decline' ? 20 : 23)
    assert.equal(g.rig.length, answer === 'decline' ? 2 : 1)
  }
})

for (const [id, question] of [
  ['lewi_guilherme', 'upkeep'],
  ['joshua_b', 'gain-click'],
  ['jackpot', 'store'],
  ['woman_in_the_red_dress', 'draw'],
  ['amelia_earhart', 'trash-to-drain-corp'],
])
  test(id + ' optional upkeep', () => {
    for (const answer of optional) {
      const yes = answer === 'yes'
      const g = deal([id], [], { rigPower: { [id]: 3 }, corp: { credits: 18 } })
      pick(g, id + '/' + question, answer)
      ready(g)
      if (id === 'lewi_guilherme') {
        assert.equal(g.runner.credits, yes ? 19 : 20)
        assert.equal(g.rig.length, yes ? 1 : 0)
      } else if (id === 'joshua_b') assert.equal(g.runner.clicks, yes ? 5 : 4)
      else if (id === 'jackpot') assert.equal(installed(g, id).counters.credit ?? 0, Number(yes))
      else if (id === 'woman_in_the_red_dress') assert.equal(g.corp.hand.length, yes ? 6 : 5)
      else {
        assert.equal(g.corp.credits, yes ? 11 : 21)
        assert.equal(g.rig.length, yes ? 0 : 1)
      }
    }
  })

test('Algo Trading investment can be withdrawn, including an empty account', () => {
  for (const amount of ['#zero', '#positive']) {
    const g = deal(['algo_trading'])
    pick(g, 'algo_trading/invest', amount)
    const credit = installed(g, 'algo_trading').counters.credit ?? 0
    assert.equal(g.runner.credits, 20 - credit)
    assert.equal(credit > 0, amount === '#positive')
    if (credit) {
      act(g, 'algo_trading')
      assert.equal(g.runner.credits, 20)
      assert.equal(g.rig.length, 0)
    }
  }
})

test('Bloo Moose removes a heap card for credits only when selected', () => {
  for (const answer of targets) {
    const g = deal(['bloo_moose'], [], { runner: { discard: ['sure_gamble'] } })
    pick(g, 'bloo_moose/remove', answer)
    assert.equal(g.runner.discard.length, answer === 'decline' ? 1 : 0)
    assert.equal(g.runner.credits, answer === 'decline' ? 20 : 22)
  }
})

for (const [id, question] of [
  ['fencer_fueno', 'pay-credits-to-keep'],
  ['mystic_maemi', 'trash-random-grip-card-to-keep'],
  ['trickster_taka', 'take-tag-to-keep'],
  ['paladin_poemu', 'installed-card-to-trash'],
])
  test(id + ' accumulates three credits before resolving upkeep', () => {
    for (const keep of [true, false]) {
      const g = deal([id, 'cleaver'], [], {}, 'sure_gamble', 'offworld_office')
      run(g, 'rd')
      run(g, 'rd')
      ready(g)
      assert.equal(installed(g, id).counters.credit, 3)
      endRunner(g)
      pick(
        g,
        id + '/' + question,
        id === 'paladin_poemu' ? a => a.card === installed(g, keep ? 'cleaver' : id).uid : keep ? 'yes' : 'no',
      )
      assert.equal(!!installed(g, id), keep)
      assert.equal(!!installed(g, 'cleaver'), !(keep && id === 'paladin_poemu'))
      assert.equal(g.runner.tags, Number(keep && id === 'trickster_taka'))
      assert.equal(g.runner.hand.length, keep && id === 'mystic_maemi' ? 4 : 5)
      assert.equal(g.runner.credits, keep && id === 'fencer_fueno' ? 21 : 22)
    }
  })

test('Karim Hamdan trades a grip program for one draw and one credit', () => {
  for (const answer of targets) {
    const g = deal(['reboot_karim_hamdan'], ['leech'])
    pick(g, 'reboot_karim_hamdan/trash', answer)
    assert.equal(g.runner.discard.length, Number(answer === '#target'))
    assert.equal(g.runner.credits, 20 + g.runner.discard.length)
    assert.equal(g.runner.hand.length, 5)
  }
})

// Many resources resolve without offering a second question. Check their
// balances at the next action after each trigger/click, including cleanup.
for (const [id, credits, clicks, hand] of [
  ['beach_party', 20, 3, 5],
  ['starlight_crusade_funding', 20, 3, 5],
  ['hard_at_work', 22, 3, 5],
  ['wyldside', 20, 3, 7],
  ['data_folding', 21, 4, 5],
  ['underworld_contact', 21, 4, 5],
  ['drug_dealer', 19, 4, 6],
  ['order_of_sol', 1, 4, 5],
  ['activist_support', 20, 4, 5],
  ['the_black_file', 20, 4, 5],
  ['stim_dealer', 20, 4, 4],
] as const)
  test(id + ' changes the opening turn state', () => {
    const g = deal([id, 'access_to_globalsec', 'access_to_globalsec'], [], {
      rigPower: { [id]: 2 },
      runner: { credits: id === 'order_of_sol' ? 0 : 20 },
    })
    ready(g)
    assert.deepEqual([g.runner.credits, g.runner.clicks, g.runner.hand.length], [credits, clicks, hand])
    if (id === 'activist_support') assert.deepEqual([g.runner.tags, g.corp.badPub], [1, 1])
    if (id === 'beach_party') assert.equal(g.handSize('runner'), 10)
    if (id === 'the_black_file') assert.ok(!installed(g, id))
    if (id === 'stim_dealer') assert.equal(g.runner.core, 1)
  })

test('Beth responds differently at each credit threshold', () => {
  for (const balance of [5, 10, 15]) {
    const g = deal(['beth_kilrain_chang'], [], { corp: { credits: balance } })
    ready(g)
    assert.deepEqual(
      [g.runner.credits, g.runner.hand.length, g.runner.clicks],
      [balance === 5 ? 21 : 20, balance === 10 ? 6 : 5, balance === 15 ? 5 : 4],
    )
  }
})

for (const [id, credits, clicks, hand] of [
  ['duggars', 20, 0, 15],
  ['all_nighter', 20, 5, 5],
  ['professional_contacts', 21, 3, 6],
  ['rent_rioters', 29, 1, 5],
  ['tri_maf_contact', 22, 3, 5],
  ['fall_guy', 22, 4, 5],
  ['the_artist', 22, 3, 5],
  ['hannah_wheels_pilintra', 20, 5, 5],
] as const)
  test(id + ' pays the printed click cost and grants its reward', () => {
    const g = deal([id])
    act(g, id)
    assert.deepEqual([g.runner.credits, g.runner.clicks, g.runner.hand.length], [credits, clicks, hand])
  })

for (const [id, credits, hosted, clicks, hand] of [
  ['armitage_codebusting', 21, 10, 2, 4],
  ['liberated_account', 18, 12, 2, 4],
  ['rogue_trading', 26, 12, 1, 4],
  ['dr_nuka_vrolyck', 19, 1, 2, 7],
  ['telework_contract', 22, 6, 2, 4],
] as const)
  test(id + ' loads counters on install and spends them on use', () => {
    const g = deal([], [id])
    const card = act(g, id, 'play')
    act(g, id)
    assert.deepEqual([g.runner.credits, g.runner.clicks, g.runner.hand.length], [credits, clicks, hand])
    assert.equal(card.counters.credit || card.counters.power, hosted)
    assert.equal(g.runner.tags, Number(id === 'rogue_trading'))
  })

for (const [id, credits, hosted, hand] of [
  ['daily_casts', 22, 6, 4],
  ['earthrise_hotel', 19, 2, 6],
  ['crowdfunding', 24, 2, 4],
  ['open_market', 22, 5, 4],
  ['zona_sul_shipping', 21, 1, 4],
] as const)
  test(id + ' receives its first turn payment after install', () => {
    const g = deal([], [id])
    const card = act(g, id, 'play')
    endRunner(g)
    ready(g)
    assert.deepEqual([g.runner.credits, g.runner.hand.length], [credits, hand])
    assert.equal(card.counters.credit || card.counters.power, hosted)
    if (id === 'zona_sul_shipping') {
      act(g, id)
      assert.equal(g.runner.credits, 22)
    }
  })

test('Banked credits wait a turn for Kati and pay gradually for Smartware', () => {
  const g = deal(['kati_jones', 'smartware_distributor'])
  const kati = act(g, 'kati_jones')
  act(g, 'smartware_distributor')
  assert.equal(kati.counters.credit, 3)
  assert.equal(g.runner.credits, 20)
  endRunner(g)
  act(g, 'kati_jones', 'ability', /take/i)
  assert.equal(g.runner.credits, 26)
  assert.equal(installed(g, 'smartware_distributor').counters.credit, 2)
})

test('Juli refunds the first banked click but not the second', () => {
  const g = deal(['temple_of_the_liberated_mind', 'chatterjee_university'], ['juli_moreira_lee'])
  const juli = act(g, 'juli_moreira_lee', 'play')
  act(g, 'temple_of_the_liberated_mind')
  act(g, 'chatterjee_university')
  assert.equal(g.runner.clicks, 2)
  assert.equal(juli.counters.power, 3)
  act(g, 'temple_of_the_liberated_mind', 'ability', /gain/i)
  assert.equal(g.runner.clicks, 3)
  assert.equal(installed(g, 'chatterjee_university').counters.power, 1)
})

test('Spending down to zero trashes Dadiana and deals meat damage', () => {
  const g = deal(['emptied_mind'], ['dadiana_chacon', 'theophilius_bagbiter'], { runner: { credits: 1 } })
  const dadiana = act(g, 'dadiana_chacon', 'play')
  endRunner(g)
  ready(g)
  assert.equal(g.runner.credits, 5)
  act(g, 'theophilius_bagbiter', 'play')
  ready(g)
  assert.equal(dadiana.zone, 'discard')
  assert.equal(g.runner.hand.length, 0)
  assert.equal(g.runner.credits, 0)
  endRunner(g)
  ready(g)
  assert.equal(g.runner.clicks, 5)
})

test('Tagging a Runner with Rogue Trading immediately takes down Rachel and Zona Sul', () => {
  const g = deal(['zona_sul_shipping'], ['rachel_beckman', 'rogue_trading', 'data_leak_reversal'])
  act(g, 'rachel_beckman', 'play')
  act(g, 'rogue_trading', 'play')
  endRunner(g)
  ready(g)
  assert.equal(g.runner.clicks, 5)
  run(g, 'archives')
  act(g, 'data_leak_reversal', 'play')
  act(g, 'rogue_trading')
  const top = g.corp.deck[0]
  act(g, 'data_leak_reversal')
  assert.equal(g.runner.tags, 1)
  assert.ok(!installed(g, 'zona_sul_shipping'))
  assert.ok(!installed(g, 'rachel_beckman'))
  assert.equal(top.zone, 'discard')
})

test('Friend of a Friend’s larger payout takes a tag and the smaller removes it', () => {
  const g = deal(['friend_of_a_friend', 'friend_of_a_friend', 'tech_trader', 'wasteland'])
  act(g, 'friend_of_a_friend', 'ability', /9/)
  ready(g)
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.credits, 31)
  act(g, 'friend_of_a_friend')
  ready(g)
  assert.equal(g.runner.tags, 0)
  assert.equal(g.runner.credits, 37)
})

test('No Free Lunch can turn one copy into money and another into tag removal', () => {
  const g = deal(['no_free_lunch', 'no_free_lunch'], ['jarogniew_mercs'])
  act(g, 'jarogniew_mercs', 'play')
  act(g, 'no_free_lunch', 'ability', /gain/i)
  act(g, 'no_free_lunch', 'ability', /remove/i)
  assert.equal(g.runner.credits, 23)
  assert.equal(g.runner.tags, 0)
  assert.equal(g.runner.clicks, 3)
})

test('Algo can earn interest on the deposit that brings the balance to six', () => {
  const g = deal(['algo_trading'])
  pick(g, 'algo_trading/invest', a => a.mode === 3)
  endRunner(g)
  pick(g, 'algo_trading/invest', a => a.mode === 3)
  ready(g)
  assert.equal(installed(g, 'algo_trading').counters.credit, 8)
  assert.equal(g.runner.credits, 18)
})

test('Side Hustle accrues across turns and cashes out on the fifth run', () => {
  const g = deal([], ['side_hustle'])
  const job = act(g, 'side_hustle', 'play')
  for (let i = 0; i < 3; i++) run(g, 'archives')
  assert.equal(job.counters.credit, 4)
  endRunner(g)
  for (let i = 0; i < 2; i++) run(g, 'archives')
  ready(g)
  assert.equal(job.zone, 'discard')
  assert.equal(g.runner.credits, 24)
  assert.equal(g.runner.hand.length, 5)
})

for (const id of ['rolodex', 'tri_maf_contact'])
  test(id + ' sale to Aesop still pays its trash penalty', () => {
    const g = deal(['aesops_pawnshop', id])
    const top = g.runner.deck[0]
    pick(g, 'aesops_pawnshop/sell', '#target')
    ready(g)
    assert.equal(g.runner.credits, 23)
    assert.equal(top.zone, id === 'rolodex' ? 'discard' : 'deck')
    assert.equal(g.runner.hand.length, id === 'rolodex' ? 5 : 2)
    assert.equal(g.runner.discard.length, 4)
  })
