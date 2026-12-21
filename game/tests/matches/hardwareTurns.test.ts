import test from 'node:test'
import assert from 'node:assert/strict'
import { add, put, rez } from '../rulings/rigCases.ts'
import { actions } from './driver.ts'
import { board, refresh, play, finish, run, endTurn, either, use } from './runnerTable.ts'

for (const [id, power, meat, core] of [
  ['airbladex_jsrf_ed', 3, 0, 0],
  ['plascrete_carapace', 4, 0, 0],
  ['poison_vial', 3, 0, 0],
  ['marrow', 0, 0, 1],
  ['brain_cage', 0, 0, 1],
  ['basilar_synthgland_2kvj', 0, 0, 2],
  ['skulljack', 0, 0, 1],
  ['ghosttongue', 0, 0, 1],
  ['hippocampic_mechanocytes', 2, 1, 0],
  ['net_ready_eyes', 0, 2, 0],
  ['titanium_ribs', 0, 2, 0],
] as const)
  test(id + ' takes the correct damage and counters upon a paid install', () => {
    const { g, e, balance } = board(id)
    const cards = Array.from({ length: 3 }, () => add(g, 'sure_gamble'))
    const choose = id === 'titanium_ribs'
    play(g, e, ...(choose ? cards.slice(0, 2) : []))
    assert.equal(g.runner.credits, balance)
    assert.equal(e.counters.power || 0, power)
    assert.equal(g.runner.core, core)
    assert.equal(g.runner.hand.length, 3 - meat - core)
    if (choose) assert.equal(g.runner.hand[0], cards[2])
    if (['marrow', 'brain_cage', 'hippocampic_mechanocytes'].includes(id))
      assert.equal(g.handSize('runner'), 7)
    if (id === 'ghosttongue') assert.equal(g.playCost(g.runner.hand[0]), 4)
    if (id === 'basilar_synthgland_2kvj') {
      endTurn(g)
      endTurn(g)
      assert.equal(g.runner.clicks, 5)
    }
  })

test('Borrowed Goods sets a tag only on an untagged Runner', () => {
  for (const n of [0, 2]) {
    const { g, e } = board('borrowed_goods')
    g.runner.tags = n
    play(g, e)
    assert.equal(g.runner.tags, n || 1)
    assert.equal(g.maxMemory(), 5)
  }
})

for (const id of ['amanuensis', 'ubax', 'vigil'])
  test(id + ' checks the relevant conditions at each turn boundary', () => {
    for (const yes of either) {
      const { g, e } = board(id)
      g.runner.tags = Number(yes)
      if (yes) for (let i = 0; i < 4; i++) add(g, 'ice_wall')
      play(g, e)
      endTurn(g)
      endTurn(g)
      assert.equal(g.runner.hand.length, Number(id === 'ubax' || (id === 'vigil' && yes)))
      assert.equal(e.counters.power || 0, Number(id === 'amanuensis' && yes))
    }
  })

for (const id of ['swift', 'touchstone'])
  test(id + ' triggers on just the first run event', () => {
    const { g, e } = board(id)
    const a = add(g, 'legwork'),
      b = add(g, 'legwork')
    play(g, e)
    play(g, a)
    play(g, b)
    assert.equal(g.runner.clicks, id === 'swift' ? 4 : 3)
    assert.equal(e.counters.credit || 0, Number(id === 'touchstone'))
  })

for (const id of ['astrolabe', 'hijacked_router'])
  test(id + ' notices each new remote on the Corp turn', () => {
    const { g, e } = board(id)
    const cards = [add(g, 'pad_campaign'), add(g, 'pad_campaign')]
    play(g, e)
    endTurn(g)
    for (const p of cards) finish(g, (o) => o.kind === 'play' && o.server === 'new' && o.card === p.uid)
    assert.equal(g.runner.hand.length, id === 'astrolabe' ? 2 : 0)
    assert.equal(g.corp.credits, id === 'hijacked_router' ? 28 : 30)
  })

test('Muresh Bodysuit prevents just one point of meat damage in the turn', () => {
  const { g, e } = board('muresh_bodysuit')
  const a = add(g, 'pan_weave'),
    b = add(g, 'net_ready_eyes')
  add(g, 'diesel')
  add(g, 'diesel')
  play(g, e)
  play(g, a)
  assert.equal(g.runner.hand.length, 3)
  play(g, b)
  assert.equal(g.runner.hand.length, 0)
})

test('Autoscripter refunds only the first program then trashes itself after failure', () => {
  const { g, e } = board('autoscripter')
  const a = add(g, 'cleaver'),
    b = add(g, 'torch')
  rez(g, 'ice_wall')
  play(g, e)
  play(g, a)
  play(g, b)
  assert.equal(g.runner.clicks, 4)
  run(g, 'hq')
  assert.equal(e.zone, 'discard')
})

test('Grimoire adds a virus counter, LLDS adds temporary strength', () => {
  const { g, e } = board('grimoire')
  const b = add(g, 'cleaver'),
    v = add(g, 'datasucker')
  put(g, 'llds_processor')
  play(g, e)
  play(g, b)
  play(g, v)
  assert.equal(v.counters.virus, 1)
  assert.equal(g.strength(b), 4)
  endTurn(g)
  assert.equal(g.strength(b), 3)
})

for (const id of ['zer0', 'sports_hopper', 'window', 'mache'])
  test(id + ' pays the correct cost and draws from the correct end of the stack', () => {
    const { g, e, balance } = board(id)
    if (id === 'zer0') add(g, 'diesel')
    play(g, e)
    if (id === 'mache') {
      e.counters.power = 3
      refresh(g)
    }
    const expected =
      id === 'window'
        ? g.runner.deck.slice(-1)
        : g.runner.deck.slice(0, id === 'sports_hopper' ? 3 : id === 'zer0' ? 2 : 1)
    finish(g, use(id))
    assert.deepEqual(new Set(g.runner.hand), new Set(expected))
    assert.equal(e.zone, id === 'sports_hopper' ? 'discard' : 'installed')
    assert.equal(g.runner.credits, balance + Number(id === 'zer0'))
    assert.equal(g.runner.clicks, ['window', 'zer0'].includes(id) ? 4 : 5)
    if (id === 'mache') assert.equal(e.counters.power, 0)
  })

test('Aniccam draws after two events are trashed simultaneously but only draws once', () => {
  const { g, e } = board('aniccam')
  add(g, 'diesel')
  add(g, 'diesel')
  const t = add(g, 'net_ready_eyes')
  play(g, e)
  play(g, t)
  assert.deepEqual(
    g.runner.hand.map((c) => c.id),
    ['sure_gamble'],
  )
})

test('Bling trashes unused hosted cards at the end of the turn', () => {
  const { g, e } = board('bling')
  const t = add(g, 'bookmark'),
    q = g.runner.deck[0]
  play(g, e)
  play(g, t, 'yes')
  assert.equal(q.host, e)
  endTurn(g)
  assert.equal(q.zone, 'discard')
  assert.equal(e.zone, 'installed')
})

test('Bookmark returns its hosted cards for either a click or its own trash cost', () => {
  for (const pay of either) {
    const { g, e } = board('bookmark')
    const t = add(g, 'sure_gamble')
    play(g, e)
    finish(g, use(e.id), t)
    assert.equal(t.host, e)
    finish(g, (o) => use(e.id)(o) && o.abilityMode === (pay ? 'retrieve' : 'trash-retrieve'))
    assert.equal(t.zone, 'hand')
    assert.equal(g.runner.clicks, pay ? 3 : 4)
    assert.equal(e.zone, pay ? 'installed' : 'discard')
  }
})

for (const id of ['flip_switch', 'forger'])
  test(id + ' trashes to remove an existing tag', () => {
    const { g, e } = board(id)
    g.runner.tags = 2
    play(g, e)
    finish(g, use(id))
    assert.equal(g.runner.tags, 1)
    assert.equal(e.zone, 'discard')
  })

test('Spy Camera trashes itself to peek privately at R&D without accessing', () => {
  const { g, e } = board('spy_camera')
  const top = add(g, 'project_atlas', 'deck')
  play(g, e)
  finish(g, (o) => use(e.id)(o) && o.abilityMode === 'look-rd')
  assert.equal(e.zone, 'discard')
  assert.equal(g.corp.deck[0], top)
  assert.deepEqual(g.project('runner').events!.find((o) => o.kind === 'look')?.ids, [top.id])
  assert.ok(!g.project('corp').events!.some((o) => o.kind === 'look' && o.ids.includes(top.id)))
  assert.equal(g.runner.clicks, 5)
})

test('The Corp can pay to trash Rotary only when the Runner is tagged', () => {
  for (const yes of either) {
    const { g, e } = board('rotary')
    g.runner.tags = Number(yes)
    play(g, e)
    endTurn(g)
    if (yes) finish(g, use(e.id))
    else assert.ok(!actions(g).some(use(e.id)))
    assert.equal(e.zone, yes ? 'discard' : 'installed')
    assert.equal(g.corp.credits, yes ? 28 : 30)
  }
})

test('Respirocytes counts an empty grip once per turn and expires on its third counter', () => {
  const { g, e } = board('respirocytes')
  add(g, 'sure_gamble')
  play(g, e)
  assert.equal(e.counters.power, 1)
  play(g, g.runner.hand[0])
  assert.equal(g.runner.hand.length, 0)
  endTurn(g)
  assert.equal(e.counters.power, 2)
  endTurn(g)
  play(g, g.runner.hand[0])
  assert.equal(e.zone, 'discard')
  assert.equal(g.runner.hand.length, 1)
})

test('Time Bomb advances at turn start and sabotages on the third start', () => {
  const { g, e } = board('time_bomb')
  refresh(g)
  run(g, 'archives')
  play(g, e)
  for (let n = 1; n <= 3; n++) {
    assert.equal(e.counters.power, n)
    endTurn(g)
    endTurn(g, ...(n === 3 ? ['decline'] : []))
  }
  assert.equal(e.zone, 'discard')
  assert.equal(g.corp.discard.length, 3)
})

for (const id of ['hermes', 'pantograph', 'marrow'])
  test(id + ' reacts during a Corp score', () => {
    const { g, e, balance } = board(id)
    const agenda = put(g, 'project_atlas', 'new'),
      a = put(g, 'ice_wall', 'hq')
    agenda.counters.advancement = 3
    const b = add(g, 'cleaver')
    play(g, e)
    endTurn(g)
    finish(g, (o) => o.kind === 'score', ...(id === 'marrow' ? ['decline'] : id === 'pantograph' ? [b] : []))
    assert.equal(g.corp.points, 2)
    if (id === 'marrow') assert.equal(g.corp.discard.length, 1)
    if (id === 'hermes') assert.equal(a.zone, 'hand')
    if (id === 'pantograph') {
      assert.equal(b.zone, 'installed')
      assert.equal(g.runner.credits, balance + 5 + 1 - 3)
    }
  })

test('Ekomind forces a memory choice when paying a card from grip', () => {
  const { g, e } = board('ekomind')
  const a = put(g, 'torch'),
    b = put(g, 'cleaver')
  const t = add(g, 'sure_gamble')
  add(g, 'sure_gamble')
  play(g, e)
  play(g, t, b)
  assert.equal(g.memory(), 1)
  assert.equal(a.zone, 'installed')
  assert.equal(b.zone, 'discard')
})

test('MemStrips keeps virus memory free without allowing a fifth normal program', () => {
  const { g, e } = board('memstrips')
  put(g, 'garrote')
  put(g, 'cleaver')
  const t = put(g, 'torch')
  const v = add(g, 'datasucker'),
    b = add(g, 'unity')
  play(g, e)
  play(g, v)
  assert.equal(g.memory(), 4)
  play(g, b, t)
  assert.equal(t.zone, 'discard')
  assert.equal(v.zone, 'installed')
  assert.equal(g.memory(), 4)
})

for (const [id, maxHand, mu] of [
  ['box_e', 7, 6],
  ['brain_chip', 7, 6],
  ['cybersolutions_mem_chip', 5, 6],
  ['llds_memory_diamond', 6, 5],
  ['t400_memory_diamond', 6, 5],
] as const)
  test(id + ' keeps one extra program and discards only to the adjusted grip limit', () => {
    const { g, e } = board(id)
    g.move(add(g, 'project_atlas'), 'scored', 'runner')
    put(g, 'garrote')
    put(g, 'cleaver')
    put(g, 'torch')
    const extra = add(g, 'unity')
    play(g, e)
    play(g, extra)
    assert.equal(g.memory(), 5)
    assert.equal(g.maxMemory(), mu)
    const grip = Array.from({ length: 8 }, () => add(g, 'sure_gamble'))
    refresh(g)
    endTurn(g, ...grip.slice(0, 8 - maxHand))
    assert.deepEqual(g.runner.hand, grip.slice(8 - maxHand).reverse())
  })

for (const id of [
  'dyson_mem_chip',
  'forger',
  'polyhistor',
  'reflection',
  'sports_hopper',
  'the_toolbox',
  'llds_memory_diamond',
])
  test(id + ' saves link credits on a tied trace', () => {
    const { g, e, balance } = board(id)
    const amount = id === 'the_toolbox' ? 2 : 3
    const hat = add(g, 'black_hat')
    for (let n = 0; n < 4; n++) add(g, 'hostile_takeover', 'deck')
    play(g, e)
    play(g, hat, 0, amount)
    run(g, 'rd')
    assert.equal(g.runner.points, 3)
    assert.equal(g.runner.credits, balance - hat.card.cost! - amount)
  })

for (const id of [
  'blackguard',
  'comet',
  'detente',
  'doppelganger',
  'heartbeat',
  'lilypad',
  'logos',
  'madani',
  'masterwork_v37',
  'maya',
  'mirror',
  'paragon',
  'sifr',
  'supercorridor',
  'turntable',
  'zamba',
])
  test(id + ' replaces a console and cannot coexist with a replacement', () => {
    const { g, e } = board(id)
    const previous = put(g, 'box_e'),
      next = add(g, 'box_e')
    play(g, e)
    assert.equal(previous.zone, 'discard')
    assert.equal(e.zone, 'installed')
    play(g, next)
    assert.equal(e.zone, 'discard')
    assert.equal(next.zone, 'installed')
    assert.equal(g.handSize('runner'), 7)
  })
