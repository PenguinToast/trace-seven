import test from 'node:test'
import assert from 'node:assert/strict'
import { add, put, rez } from '../rulings/rigCases.ts'
import { actions, move } from './driver.ts'
import { board, refresh, play, finish, run, endTurn, either, use } from './runnerTable.ts'

test('Flame-out pays for a hosted program and trashes it at the end of that turn only', () => {
  for (const pay of either) {
    const { g, e, balance } = board('flame_out')
    const b = add(g, 'cleaver')
    rez(g, 'ice_wall')
    play(g, e)
    play(g, b, e)
    assert.equal(b.host, e)
    run(g, 'hq', ...(pay ? ['dynamic-ability'] : []))
    assert.equal(g.runner.credits, balance - 3)
    assert.equal(e.counters.credit, pay ? 8 : 9)
    endTurn(g)
    assert.equal(b.zone, pay ? 'discard' : 'installed')
  }
})

test('Removing a second NetChip invalidates the host of a two-memory program and trashes Q-Coherence Chip', () => {
  const { g, e } = board('q_coherence_chip')
  const a = put(g, 'netchip'),
    b = put(g, 'netchip')
  const t = add(g, 'garrote'),
    u = add(g, 'independent_thinking')
  play(g, e)
  play(g, t, a)
  assert.equal(t.host, a)
  assert.equal(g.memory(), 0)
  play(g, u, b, 'decline')
  assert.equal(b.zone, 'discard')
  assert.equal(a.zone, 'installed')
  assert.equal(t.zone, 'discard')
  assert.equal(e.zone, 'discard')
})

test('Converting its hosted breaker to an AI causes Dinosaurus to trash it and the attachment', () => {
  const { g, e } = board('dinosaurus')
  const b = add(g, 'cleaver'),
    a = add(g, 'adjusted_matrix')
  play(g, e)
  play(g, b, e)
  assert.equal(g.memory(), 0)
  assert.equal(g.strength(b), 5)
  play(g, a)
  assert.equal(e.zone, 'installed')
  assert.equal(a.zone, 'discard')
  assert.equal(b.zone, 'discard')
})

test('GameDragon Pro can switch hosts next turn and preserve a boost between encounters', () => {
  const { g, e } = board('gamedragon_pro')
  const a = put(g, 'torch'),
    b = put(g, 'corroder')
  rez(g, 'hadrians_wall')
  rez(g, 'hadrians_wall')
  play(g, e, a)
  endTurn(g)
  endTurn(g, b)
  assert.equal(e.host, b)
  assert.equal(g.strength(b), 3)
  const balance = g.runner.credits
  run(g, 'hq', 'dynamic-ability', 'dynamic-ability')
  assert.equal(g.runner.credits, balance - 8)
  assert.equal(g.strength(b), 3)
})

test('Keiko pays once on installation or spending from a companion', () => {
  const { g, e, balance } = board('keiko')
  const a = add(g, 'trickster_taka')
  put(g, 'cleaver')
  rez(g, 'ice_wall')
  play(g, e)
  play(g, a)
  assert.equal(g.runner.credits, balance - a.card.cost! + 1)
  endTurn(g)
  endTurn(g)
  const before = a.counters.credit
  g.runner.credits = 0
  refresh(g)
  run(g, 'hq', 'dynamic-ability')
  assert.equal(a.counters.credit, before - 1)
  assert.equal(g.runner.credits, 1)
})

test('Adjusted Matrix lets an off-type fracter break for a click', () => {
  const { g, e, balance } = board('adjusted_matrix')
  const p = put(g, 'cleaver')
  rez(g, 'lotus_field')
  play(g, e)
  run(g, 'hq', use(p.id), use(p.id))
  assert.equal(g.runner.clicks, 3)
  assert.equal(g.runner.credits, balance - 2)
  assert.ok(g.flags.success)
})

test('Dedicated Processor boosts the host enough to break a high-strength barrier for fewer credits', () => {
  const { g, e, balance } = board('dedicated_processor')
  const p = put(g, 'cleaver')
  rez(g, 'hadrians_wall')
  play(g, e)
  run(g, 'hq', use(p.id), 'dynamic-ability')
  assert.equal(g.runner.credits, balance - 3)
  assert.ok(g.flags.success)
})

for (const [id, breaker, ice, gross, discount] of [
  ['dyson_fractal_generator', 'cleaver', 'ice_wall', 1, 1],
  ['silencer', 'garrote', 'rototurret', 2, 1],
  ['lockpick', 'torch', 'enigma', 2, 1],
  ['cyberfeeder', 'torch', 'enigma', 2, 1],
  ['the_toolbox', 'torch', 'enigma', 2, 2],
  ['lockpick', 'cleaver', 'ice_wall', 1, 0],
  ['dyson_fractal_generator', 'garrote', 'rototurret', 2, 0],
  ['silencer', 'torch', 'enigma', 2, 0],
] as const)
  test(id + ' uses only eligible recurring credits to break with ' + breaker, () => {
    const { g, e, balance } = board(id)
    put(g, breaker)
    rez(g, ice)
    play(g, e)
    for (const n of [1, 2]) {
      run(g, 'hq', 'dynamic-ability')
      assert.equal(g.runner.credits, balance - n * gross + discount)
    }
    endTurn(g)
    endTurn(g)
    const before = g.runner.credits
    run(g, 'hq', 'dynamic-ability')
    assert.equal(g.runner.credits, before - gross + discount)
  })

for (const id of ['cybsoft_macrodrive', 'cyberfeeder', 'dzmz_optimizer'])
  test(id + ' discounts only eligible installs', () => {
    const { g, e, balance } = board(id)
    const a = add(g, 'cleaver'),
      b = add(g, 'datasucker')
    play(g, e)
    play(g, a)
    assert.equal(g.runner.credits, balance - (id === 'cyberfeeder' ? 3 : 2))
    play(g, b)
    assert.equal(g.runner.credits, balance - 3)
  })

for (const id of ['prepaid_voicepad', 'public_terminal'])
  test(id + ' pays for eligible events only once before refilling', () => {
    const { g, e, balance } = board(id)
    const a = add(g, 'sure_gamble'),
      b = add(g, 'dirty_laundry')
    play(g, e)
    play(g, a)
    assert.equal(g.runner.credits, balance + (id === 'public_terminal' ? 4 : 5))
    play(g, b, 'hq')
    assert.equal(g.runner.credits, balance + 8)
  })

test('Māui grants credits per ice on HQ and cannot pay for runs on other servers', () => {
  const { g, e, balance } = board('maui')
  put(g, 'torch')
  put(g, 'ice_wall', 'hq')
  rez(g, 'enigma')
  rez(g, 'enigma', 'rd')
  play(g, e)
  run(g, 'rd', 'dynamic-ability')
  assert.equal(g.runner.credits, balance - 2)
  run(g, 'hq', 'dynamic-ability')
  assert.equal(g.runner.credits, balance - 2)
})

test('Methuselah exchanges a hardware card for two spendable run credits', () => {
  const { g, e, balance } = board('methuselah')
  const t = add(g, 'grimoire')
  put(g, 'torch')
  rez(g, 'enigma')
  play(g, e)
  run(g, 'hq', t, 'dynamic-ability')
  assert.equal(g.runner.credits, balance)
  assert.equal(t.zone, 'discard')
  assert.equal(e.counters.credit, 0)
})

test('Omni-Drive frees memory and pays for its host alone', () => {
  for (const host of either) {
    const { g, e, balance } = board('omni_drive')
    const b = add(g, 'cleaver')
    put(g, 'torch')
    rez(g, 'ice_wall')
    rez(g, 'enigma')
    play(g, e)
    play(g, b, host ? e : 'decline')
    assert.equal(g.memory(), host ? 1 : 2)
    run(g, 'hq', 'dynamic-ability', 'dynamic-ability')
    assert.equal(g.runner.credits, balance - (host ? 5 : 6))
  }
})

test('Personal Touch applies only to the selected breaker when paying for breaks', () => {
  const { g, e, balance } = board('the_personal_touch')
  const b = put(g, 'corroder'),
    c = put(g, 'torch')
  rez(g, 'wall_of_static')
  play(g, e, b)
  assert.equal(g.strength(c), 4)
  run(g, 'hq', 'dynamic-ability')
  assert.equal(g.runner.credits, balance - 1)
})

test('Patchwork before Moshing can only use a trash that leaves the additional cost payable', () => {
  for (const accept of either) {
    const { g, e, balance } = board('patchwork')
    const m = add(g, 'moshing'),
      s = add(g, 'steelskin_scarring'),
      a = add(g, 'diesel')
    const top = g.runner.deck.slice(0, 2)
    play(g, e)
    play(g, m, accept ? 'yes' : 'no', ...(accept ? [a, ...top.slice(0, 1)] : []))
    assert.equal(s.zone, 'discard')
    assert.equal(m.zone, accept ? 'discard' : 'hand')
    assert.equal(g.runner.credits, balance + (accept ? 3 : 0))
    assert.equal(a.zone, accept ? 'discard' : 'hand')
    assert.equal(g.runner.hand.length, accept ? 3 : 2)
  }
})

test('Patchwork plus Strike Fund can pay for Sure Gamble even with only one credit', () => {
  for (const accept of either) {
    const { g, e } = board('patchwork')
    const a = add(g, 'sure_gamble'),
      s = add(g, 'strike_fund')
    play(g, e)
    g.runner.credits = 1
    play(g, a, accept ? 'yes' : 'no')
    assert.equal(s.zone, 'discard')
    assert.equal(a.zone, accept ? 'discard' : 'hand')
    assert.equal(g.runner.credits, accept ? 9 : 1)
  }
})

test('Keiko’s companion income makes a run toll affordable only before its first use', () => {
  for (const pay of either) {
    const { g, e } = board('chastushka')
    const companion = put(g, 'mystic_maemi')
    put(g, 'keiko')
    rez(g, 'cold_site_server', 'hq').counters.power = 1
    companion.counters.credit = 3
    g.runner.credits = 0
    refresh(g)
    const destinations = () => actions(g).find((o) => o.card === e.uid)?.runTargets
    assert.deepEqual(destinations(), [])
    // This next-turn fixture has the same cash and companions, but
    // hasn't yet spent or installed a Companion. Drawing the event
    // should immediately quote HQ as affordable.
    delete g.flags.companion
    const drawn = add(g, e.id, 'deck')
    refresh(g)
    move(g, (a) => a.kind === 'draw')
    assert.deepEqual(actions(g).find((o) => o.card === drawn.uid)?.runTargets, ['hq'])
    play(g, drawn, pay ? 'yes' : 'no')
    assert.equal(!!g.flags['ran:hq'], pay)
    assert.equal(g.corp.discard.length, pay ? 4 : 0)
    assert.equal(g.runner.credits, pay ? 0 : 1)
    assert.equal(companion.counters.credit, 0)
  }
})

test('Cleaver’s suggested payment preserves stealth for Mu Safecracker but the Runner can override it', () => {
  for (const preserve of either) {
    const { g, e, balance } = board('mu_safecracker')
    const t = put(g, 'ghost_runner')
    put(g, 'cleaver')
    rez(g, 'ice_wall', 'rd')
    t.counters.credit = 2
    add(g, 'hostile_takeover', 'deck')
    add(g, 'hostile_takeover', 'deck')
    play(g, e)
    move(g, (a) => a.kind === 'run' && a.server === 'rd')
    move(g, (a) => a.kind === 'dynamic-ability')
    const ghost = g.project('runner').funding!.sources.find((s) => s.uid === t.uid)!
    assert.equal(ghost.suggested, 0)
    finish(g, ...(preserve ? ['#zero', 'yes'] : ['#positive']))
    assert.equal(g.runner.points, preserve ? 2 : 1)
    assert.equal(g.runner.credits, balance - Number(preserve))
    assert.equal(t.zone, preserve ? 'discard' : 'installed')
  }
})

for (const id of ['dedicated_processor', 'gamedragon_pro'])
  test(id + ' checks gained AI before hosting and preserves earlier recordings', () => {
    for (const legacy of either) {
      const { g, e } = board(id)
      if (legacy) g.timingVersion = 10
      const a = put(g, 'corroder'),
        t = put(g, 'adjusted_matrix')
      const b = put(g, 'cleaver'),
        hidden = put(g, 'torch')
      hidden.faceup = false
      refresh(g)
      assert.equal(t.host, a)
      assert.ok(g.subtype(a, 'ai'))
      const expected = legacy ? [a.uid, b.uid].sort() : [b.uid]
      const offer = actions(g).find((o) => o.card === e.uid)!
      if (id === 'dedicated_processor') assert.deepEqual(offer.rigHosts?.map((h) => h.uid).sort(), expected)
      move(g, offer)
      if (legacy || id === 'gamedragon_pro') {
        assert.deepEqual(
          actions(g)
            .filter((a) => a.kind === 'select')
            .map((o) => o.card)
            .sort(),
          expected,
        )
        finish(g, legacy ? a : b)
      }
      assert.equal(e.host, legacy ? a : b)
    }
  })
