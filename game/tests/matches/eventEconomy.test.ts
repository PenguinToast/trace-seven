import test from 'node:test'
import assert from 'node:assert/strict'
import { add, put, rez } from '../rulings/rigCases.ts'
import { whenOffered, board, refresh, play, run, endTurn, either, ask, take, success } from './runnerTable.ts'

for (const id of ['lie_low', 'lawyer_up']) {
  test(id + ' can keep one, both or neither tag', () => {
    for (const n of [0, 1, 2]) {
      const { g, e, balance } = board(id)
      g.runner.tags = 2
      play(g, e, ...(id === 'lie_low' ? ['remove-tags', whenOffered(n)] : [n]))
      assert.equal(g.runner.tags, 2 - n)
      assert.equal(g.runner.hand.length, id === 'lie_low' ? 0 : 3)
      assert.equal(g.runner.clicks, 4)
      assert.equal(g.runner.credits, balance)
    }
  })
}

for (const [id, payout] of [
  ['office_supplies', 4],
  ['wildcat_strike', 6],
  ['lie_low', 0],
] as const) {
  test(id + ' resolves only the chosen instruction', () => {
    for (const draw of payout ? either : [true]) {
      const { g, e, balance } = board(id)
      g.runner.tags = 2
      play(g, e, draw ? 'draw' : 'gain', whenOffered(2))
      assert.equal(g.runner.tags, 2)
      assert.equal(g.runner.credits, balance + (draw ? 0 : payout))
      assert.equal(g.runner.hand.length, draw ? 4 : 0)
    }
  })
}

test('Blueberry Diesel draws past a bottomed card, or leaves the order alone', () => {
  for (const yes of either) {
    const { g, e } = board('blueberry_diesel')
    const p = add(g, 'diesel', 'deck')
    const [first, second, third] = g.runner.deck
    play(g, e, take(yes, p))
    assert.deepEqual(g.runner.hand, yes ? [second, third] : [first, second])
    if (yes) assert.equal(g.runner.deck.at(-1), p)
  }
})

test('Networking pays to return only after removing one tag', () => {
  for (const yes of either) {
    const { g, e, balance } = board('networking')
    g.runner.tags = 2
    play(g, e, ask(yes))
    assert.equal(g.runner.tags, 1)
    assert.equal(e.zone, yes ? 'hand' : 'discard')
    assert.equal(g.runner.credits, balance - Number(yes))
  }
})

test('Mining Accident gives bad publicity unless the Corp pays five', () => {
  for (const yes of either) {
    const { g, e } = board('mining_accident')
    success(g)
    play(g, e, ask(yes))
    assert.equal(g.corp.badPub, yes ? 0 : 1)
    assert.equal(g.corp.credits, yes ? 25 : 30)
    assert.ok(e.marks.removed)
  }
})

for (const id of ['steelskin_scarring', 'strike_fund'])
  test(id + ' can accept or decline its trigger when trashed from grip', () => {
    for (const yes of either) {
      const { g, e, balance } = board('guinea_pig')
      const p = add(g, id)
      play(g, e, ask(yes))
      assert.equal(g.runner.hand.length, yes && id === 'steelskin_scarring' ? 2 : 0)
      assert.equal(g.runner.credits, balance + 10 + (yes && id === 'strike_fund' ? 2 : 0))
      assert.equal(p.zone, 'discard')
    }
  })

test('Carpe Diem pays even when declining the run', () => {
  for (const yes of either) {
    const { g, e, balance } = board('carpe_diem')
    play(g, e, ask(yes))
    assert.equal(g.flags.success || 0, Number(yes))
    assert.equal(g.runner.credits, balance + 4)
  }
})

test('Push Your Luck pays double only for a wrong guess', () => {
  for (const n of [0, 3, 4])
    for (const even of either) {
      const { g, e, balance } = board('push_your_luck')
      play(g, e, n, even ? 'even' : 'odd')
      assert.equal(g.runner.credits, balance + ((n % 2 === 0) === even ? -n : n))
    }
})

for (const id of ['express_delivery', 'reboot_express_delivery'])
  test(id + ' takes the selected top cards only', () => {
    const { g, e } = board(id)
    const a = add(g, 'torch', 'deck'),
      b = add(g, 'cleaver', 'deck')
    const two = id === 'reboot_express_delivery'
    play(g, e, a, ...(two ? [b] : []))
    assert.deepEqual(g.runner.hand, two ? [a, b] : [a])
    assert.equal(g.runner.deck.length, two ? 8 : 9)
  })

test('Stakeout draws a run event for free before charging for other cards', () => {
  for (const yes of either) {
    const { g, e, balance } = board('reboot_stakeout')
    const p = add(g, 'inside_job', 'deck'),
      t = add(g, 'cleaver', 'deck')
    play(g, e, take(yes, t), whenOffered('decline'))
    assert.equal(g.runner.credits, balance - Number(yes))
    assert.deepEqual(g.runner.hand, yes ? [p, t] : [p])
  }
})

test('Company Mixer bottoms and redraws exactly the cards sent back', () => {
  for (const yes of either) {
    const { g, e } = board('reboot_company_mixer')
    const p = add(g, 'cleaver')
    const [a, b] = g.runner.deck
    play(g, e, take(yes, p), whenOffered('decline'))
    if (yes) assert.equal(g.runner.deck.at(-1), p)
    assert.deepEqual(g.runner.hand, yes ? [a, b] : [p, a])
  }
})

test('Repurpose pays with three installed copies before drawing seven', () => {
  const { g, e } = board('reboot_repurpose')
  const rig = ['unity', 'cleaver', 'akamatsu_mem_chip', 'daily_casts'].map((id) => put(g, id))
  play(g, e, ...rig.slice(0, 3))
  assert.deepEqual(
    rig.map((t) => t.zone),
    ['discard', 'discard', 'discard', 'installed'],
  )
  assert.equal(g.runner.hand.length, 7)
})

test('Independent Thinking doubles draws when a directive is included', () => {
  for (const n of [0, 1, 2]) {
    const { g, e } = board('independent_thinking')
    const targets = [put(g, 'unity'), put(g, 'find_the_truth')]
    play(g, e, ...targets.slice(0, n), ...(n < 2 ? ['decline'] : []))
    assert.equal(g.rig.length, 2 - n)
    assert.equal(g.runner.hand.length, n === 2 ? 4 : n)
  }
})

test('Freelance Coding Contract pays two credits for each program surrendered', () => {
  for (const n of [0, 1, 2]) {
    const { g, e, balance } = board('freelance_coding_contract')
    const targets = [add(g, 'unity'), add(g, 'cleaver')]
    play(g, e, ...targets.slice(0, n), ...(n < 2 ? ['decline'] : []))
    assert.equal(g.runner.credits, balance + n * 2)
    assert.equal(g.runner.hand.length, 2 - n)
  }
})

test('Katorga Breakout returns one card from the heap', () => {
  const { g, e } = board('katorga_breakout')
  const p = add(g, 'diesel', 'discard')
  add(g, 'torch', 'discard')
  play(g, e, 'hq', p)
  assert.deepEqual(g.runner.hand, [p])
})

test('Labor Rights shuffles three chosen cards, then draws', () => {
  const { g, e } = board('labor_rights')
  const p = add(g, 'diesel', 'discard')
  const [a, b, c] = g.runner.deck
  play(g, e, p, a, c)
  assert.deepEqual(g.runner.discard, [b])
  assert.equal(g.runner.hand.length, 1)
  assert.ok(e.marks.removed)
})

test('Deuces Wild can pay out and draw, or remove a tag and run after exposing ice', () => {
  for (const run of either) {
    const { g, e, balance } = board('deuces_wild')
    g.runner.tags = 1
    const a = put(g, 'ice_wall', 'rd')
    put(g, 'enigma', 'hq')
    add(g, 'project_atlas')
    play(g, e, ...(run ? ['tag', 'run', whenOffered(a, 'hq')] : ['gain', 'draw']))
    assert.equal(g.runner.tags, run ? 0 : 1)
    assert.equal(g.runner.credits, balance + (run ? 0 : 3))
    assert.equal(g.runner.hand.length, run ? 0 : 2)
    assert.equal(g.runner.points, run ? 2 : 0)
    assert.equal(!!a.marks.runnerSeen, run)
  }
})

test('Making an Entrance can trash a card before reordering those that remain', () => {
  for (const yes of either) {
    const { g, e } = board('making_an_entrance')
    const [top] = g.runner.deck
    const order = g.runner.deck.slice(yes ? 1 : 0, 6).reverse()
    play(g, e, take(yes, top), whenOffered('decline', ...order))
    assert.equal(top.zone, yes ? 'discard' : 'deck')
    assert.deepEqual(g.runner.deck.slice(0, order.length), order)
  }
})

for (const [id, gain, draw, spent] of [
  ['creative_commission', 5, 0, 2],
  ['easy_mark', 3, 0, 1],
  ['build_script', 1, 2, 1],
  ['process_automation', 2, 1, 1],
  ['lucky_find', 9, 0, 2],
  ['day_job', 10, 0, 4],
  ['quality_time', 0, 5, 1],
  ['game_day', 0, 5, 2],
  ['ritual', 0, 5, 1],
  ['vrcation', 0, 4, 2],
  ['ive_had_worse', 0, 3, 1],
  ['fisk_investment_seminar', 0, 3, 1],
  ['power_nap', 4, 0, 2],
  ['exclusive_party', 2, 1, 1],
  ['calling_in_favors', 2, 0, 1],
  ['mars_for_martians', 2, 1, 1],
  ['diesel', 0, 3, 1],
  ['steelskin_scarring', 0, 3, 1],
  ['sure_gamble', 9, 0, 1],
  ['strike_fund', 4, 0, 1],
] as const)
  test(id + ' draws exactly its allotment and settles credit and click costs', () => {
    const { g, e, balance } = board(id)
    if (id === 'calling_in_favors') {
      put(g, 'professional_contacts')
      put(g, 'kati_jones')
    }
    if (id === 'mars_for_martians') {
      put(g, 'clan_vengeance')
      g.runner.tags = 2
    }
    if (id === 'power_nap' || id === 'exclusive_party') for (let n = 0; n < 2; n++) add(g, id, 'discard')
    const top = g.runner.deck.slice(0, draw)
    play(g, e)
    assert.deepEqual(new Set(g.runner.hand), new Set(top))
    assert.equal(g.corp.hand.length, id === 'fisk_investment_seminar' ? 3 : 0)
    assert.equal(g.runner.credits, balance + gain)
    assert.equal(g.runner.clicks, 6 - spent)
  })

for (const id of ['creative_commission', 'vrcation', 'ritual'])
  test(id + ' on the last click never spends a future click', () => {
    const { g, e, balance } = board(id)
    g.runner.clicks = 1
    play(g, e)
    assert.equal(g.runner.clicks, 0)
    assert.equal(g.runner.hand.length, id === 'vrcation' ? 4 : 0)
    assert.equal(g.runner.credits, balance + (id === 'creative_commission' ? 5 : 0))
    endTurn(g)
    endTurn(g)
    assert.equal(g.runner.clicks, 4)
  })

for (const id of ['sell_out', 'spec_work', 'isolation'])
  test(id + ' trades only the selected install for its payout', () => {
    const { g, e, balance } = board(id)
    const target = id === 'spec_work' ? 'cleaver' : 'daily_casts'
    const a = put(g, target),
      b = put(g, target)
    play(g, e, b)
    assert.equal(a.zone, 'installed')
    assert.equal(b.zone, 'discard')
    assert.equal(g.runner.hand.length, id === 'isolation' ? 0 : 2)
    assert.equal(g.runner.credits, balance + (id === 'isolation' ? 7 : 4))
  })

for (const id of ['amped_up', 'running_hot'])
  test(id + ' suffers core damage and adds clicks', () => {
    const { g, e } = board(id)
    const t = add(g, 'diesel')
    play(g, e)
    assert.equal(g.runner.clicks, 8)
    assert.equal(g.runner.core, 1)
    assert.equal(t.zone, 'discard')
  })

for (const id of ['levy_ar_lab_access', 'ashen_epilogue'])
  test(id + ' combines both piles and removes itself', () => {
    const { g, e } = board(id)
    add(g, 'diesel')
    add(g, 'torch', 'discard')
    add(g, 'daily_casts', 'discard')
    play(g, e)
    assert.equal(g.runner.hand.length, 5)
    assert.equal(g.runner.discard.length, 0)
    assert.equal(g.runner.deck.length, id === 'ashen_epilogue' ? 1 : 6)
    assert.ok(e.marks.removed)
  })

test('Windfall pays the install cost of the trash, even when zero', () => {
  for (const id of ['torch', 'sure_gamble']) {
    const { g, e, balance } = board('windfall')
    g.runner.deck.length = 0
    const t = add(g, id, 'deck')
    play(g, e)
    assert.equal(t.zone, 'discard')
    assert.equal(g.runner.credits, balance + (id === 'torch' ? 9 : 0))
  }
})

test('Moshing exchanges only three chosen cards for a fresh draw and credits', () => {
  const { g, e, balance } = board('moshing')
  const keep = add(g, 'diesel')
  const hand = Array.from({ length: 3 }, () => add(g, 'diesel'))
  const top = g.runner.deck.slice(0, 3)
  play(g, e, ...hand)
  assert.deepEqual(new Set(g.runner.hand), new Set([keep, ...top]))
  assert.ok(hand.every((t) => t.zone === 'discard'))
  assert.equal(g.runner.credits, balance + 3)
})

test('Harmony AR Therapy shuffles differently named cards only, or none', () => {
  for (const yes of either) {
    const { g, e } = board('harmony_ar_therapy')
    const a = add(g, 'diesel', 'discard'),
      b = add(g, 'diesel', 'discard'),
      c = add(g, 'torch', 'discard')
    play(g, e, take(yes, a), whenOffered(c, 'decline'))
    assert.equal(b.zone, 'discard')
    assert.equal(a.zone, yes ? 'deck' : 'discard')
    assert.equal(c.zone, a.zone)
    assert.ok(e.marks.removed)
  }
})

test('Inject pays for trashed programs and keeps the other cards', () => {
  const { g, e, balance } = board('inject')
  const p = add(g, 'torch', 'deck')
  const top = g.runner.deck.slice(1, 4)
  play(g, e)
  assert.equal(p.zone, 'discard')
  assert.deepEqual(new Set(g.runner.hand), new Set(top))
  assert.equal(g.runner.credits, balance + 1)
})

test('I’ve Had Worse draws three after being lost to net damage', () => {
  const { g, e } = board('ive_had_worse')
  add(g, 'diesel')
  add(g, 'torch')
  rez(g, 'neural_katana')
  refresh(g)
  run(g, 'hq')
  assert.equal(e.zone, 'discard')
  assert.equal(g.runner.hand.length, 3)
  assert.ok(g.runner.hand.every((p) => p.id === 'sure_gamble'))
})

test('Paper Tripping removes the entire tag stack', () => {
  const { g, e } = board('paper_tripping')
  g.runner.tags = 5
  play(g, e)
  assert.equal(g.runner.tags, 0)
})
